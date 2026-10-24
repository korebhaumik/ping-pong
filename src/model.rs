use reqwest::{Method, Url, blocking::Client, header};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::Read,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_HISTORY: usize = 50;

#[derive(Clone, Copy, Debug)]
pub enum RequestPlacement {
    End,
    Before(u64),
    After(u64),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pair {
    pub enabled: bool,
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub description: String,
}

impl Default for Pair {
    fn default() -> Self {
        Self {
            enabled: true,
            key: String::new(),
            value: String::new(),
            description: String::new(),
        }
    }
}

impl Pair {
    pub fn new(key: &str, value: &str) -> Self {
        Self {
            enabled: true,
            key: key.into(),
            value: value.into(),
            description: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum BodyKind {
    #[default]
    None,
    Json,
    Text,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum AuthKind {
    #[default]
    None,
    Bearer,
    Basic,
    ApiKey,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum KeyLocation {
    #[default]
    Header,
    Query,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Authorization {
    pub kind: AuthKind,
    pub token: String,
    pub username: String,
    pub password: String,
    pub key: String,
    pub value: String,
    pub location: KeyLocation,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Request {
    pub id: u64,
    pub name: String,
    pub method: String,
    pub url: String,
    pub params: Vec<Pair>,
    pub headers: Vec<Pair>,
    pub body_kind: BodyKind,
    pub body: String,
    pub auth: Authorization,
    pub collection_id: Option<u64>,
}

impl Default for Request {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Untitled request".into(),
            method: "GET".into(),
            url: String::new(),
            params: vec![Pair::default()],
            headers: vec![Pair::new("Accept", "application/json"), Pair::default()],
            body_kind: BodyKind::None,
            body: String::new(),
            auth: Authorization::default(),
            collection_id: None,
        }
    }
}

impl Request {
    pub fn to_curl(&self, client: &Client) -> Result<String, String> {
        let request = self.build(client)?;
        let quote = crate::template::shell_quote;
        let mut parts = vec![
            "curl --location --max-redirs 5 --max-time 30 --connect-timeout 10 --compressed"
                .to_string(),
        ];
        if request.method() == Method::HEAD {
            parts.push("--head".into());
        } else {
            parts.push(format!("--request {}", quote(request.method().as_str())));
        }
        parts.push(format!("--url {}", quote(request.url().as_str())));
        for (key, value) in request.headers() {
            let value = value
                .to_str()
                .map_err(|_| "A header cannot be represented as text in cURL.".to_string())?;
            parts.push(format!("--header {}", quote(&format!("{key}: {value}"))));
        }
        if let Some(body) = request.body().and_then(|body| body.as_bytes()) {
            let body = std::str::from_utf8(body)
                .map_err(|_| "Only text request bodies can be copied as cURL.".to_string())?;
            if body.contains('\0') {
                return Err(
                    "A request containing a null byte cannot be copied as a shell command.".into(),
                );
            }
            parts.push(format!("--data-raw {}", quote(body)));
        }
        Ok(parts.join(" \\\n  "))
    }

    pub fn prepared_url(&self) -> Result<Url, String> {
        let input = self.url.trim();
        if input.is_empty() {
            return Err("Add a URL to send your request.".into());
        }
        let url = if input.contains("://") {
            input.into()
        } else {
            format!("https://{input}")
        };
        let mut url = Url::parse(&url).map_err(|e| format!("Check your URL: {e}"))?;
        if !["http", "https"].contains(&url.scheme()) || url.host_str().is_none() {
            return Err("Use an HTTP or HTTPS URL with a valid host.".into());
        }
        let params: Vec<_> = self
            .params
            .iter()
            .filter(|p| p.enabled && !p.key.trim().is_empty())
            .collect();
        let existing: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(key, _)| !self.params.iter().any(|p| p.key.trim() == key.as_ref()))
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        if !self.params.is_empty() {
            url.set_query(None);
            let mut query = url.query_pairs_mut();
            for (key, value) in existing {
                query.append_pair(&key, &value);
            }
            for pair in params {
                query.append_pair(pair.key.trim(), &pair.value);
            }
            drop(query);
            if url.query() == Some("") {
                url.set_query(None);
            }
        }
        if self.auth.kind == AuthKind::ApiKey && self.auth.location == KeyLocation::Query {
            if self.auth.key.trim().is_empty() {
                return Err("Add an API key name in Authorization.".into());
            }
            let existing: Vec<_> = url
                .query_pairs()
                .filter(|(key, _)| key != self.auth.key.trim())
                .map(|(key, value)| (key.into_owned(), value.into_owned()))
                .collect();
            url.set_query(None);
            let mut query = url.query_pairs_mut();
            for (key, value) in existing {
                query.append_pair(&key, &value);
            }
            query.append_pair(self.auth.key.trim(), &self.auth.value);
        }
        Ok(url)
    }

    pub fn sync_params_from_url(&mut self) {
        let query = self
            .url
            .split_once('?')
            .map(|(_, query)| query.split('#').next().unwrap_or_default())
            .unwrap_or_default();
        let Ok(url) = Url::parse(&format!("https://placeholder.invalid/?{query}")) else {
            return;
        };
        let mut params: Vec<_> = url
            .query_pairs()
            .map(|(key, value)| {
                let mut pair = Pair::new(&key, &value);
                if let Some(old) = self.params.iter().find(|p| p.key == key) {
                    pair.description = old.description.clone();
                }
                pair
            })
            .collect();
        params.push(Pair::default());
        self.params = params;
    }

    pub fn sync_url_from_params(&mut self) {
        let input = self.url.trim();
        if input.is_empty() {
            return;
        }
        let (base, fragment) = input
            .split_once('#')
            .map_or((input, None), |(base, fragment)| (base, Some(fragment)));
        let fragment = fragment.map(str::to_string);
        let base = base.split('?').next().unwrap_or_default().to_string();
        let mut url = Url::parse("https://placeholder.invalid").expect("static URL");
        for pair in self
            .params
            .iter()
            .filter(|p| p.enabled && !p.key.trim().is_empty())
        {
            url.query_pairs_mut()
                .append_pair(pair.key.trim(), &pair.value);
        }
        let mut query = url.query().unwrap_or_default().to_string();
        // Restore template tokens after percent-encoding normal query values.
        while let Some(start) = query.find("%7B%7B") {
            let Some(end) = query[start..].find("%7D%7D").map(|end| start + end + 6) else {
                break;
            };
            let encoded = &query[start..end];
            let parsed = Url::parse(&format!("https://placeholder.invalid/?v={encoded}"))
                .expect("encoded query");
            let decoded = parsed
                .query_pairs()
                .next()
                .map(|(_, value)| value.into_owned())
                .unwrap_or_default();
            query.replace_range(start..end, &decoded);
        }
        self.url = base;
        if !query.is_empty() {
            self.url.push('?');
            self.url.push_str(&query);
        }
        if let Some(fragment) = fragment {
            self.url.push('#');
            self.url.push_str(&fragment);
        }
    }

    pub fn build(&self, client: &Client) -> Result<reqwest::blocking::Request, String> {
        let url = self.prepared_url()?;
        let method = Method::from_bytes(self.method.as_bytes())
            .map_err(|e| format!("Invalid method: {e}"))?;
        let mut headers = header::HeaderMap::new();
        for pair in self
            .headers
            .iter()
            .filter(|p| p.enabled && !p.key.trim().is_empty())
        {
            let name = header::HeaderName::from_bytes(pair.key.trim().as_bytes())
                .map_err(|_| format!("Invalid header name: {}", pair.key))?;
            let value = header::HeaderValue::from_str(&pair.value)
                .map_err(|_| format!("Invalid value for header: {}", pair.key))?;
            headers.append(name, value);
        }
        let has_body = self.body_kind != BodyKind::None
            && (self.body_kind != BodyKind::Json || !self.body.trim().is_empty());
        if has_body && !headers.contains_key(header::CONTENT_TYPE) {
            headers.insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static(match self.body_kind {
                    BodyKind::Json => "application/json",
                    _ => "text/plain; charset=utf-8",
                }),
            );
        }
        if has_body && self.body_kind == BodyKind::Json {
            crate::json::validate(&self.body, false)
                .map_err(|e| format!("Your JSON body needs a quick fix: {e}"))?;
        }
        if matches!(self.auth.kind, AuthKind::Bearer | AuthKind::Basic) {
            headers.remove(header::AUTHORIZATION);
        } else if self.auth.kind == AuthKind::ApiKey && self.auth.location == KeyLocation::Header {
            headers.remove(self.auth.key.trim());
        }
        let mut builder = client.request(method, url).headers(headers);
        match self.auth.kind {
            AuthKind::None => {}
            AuthKind::Bearer => {
                if self.auth.token.trim().is_empty() {
                    return Err("Add a bearer token in Authorization.".into());
                }
                let mut value =
                    header::HeaderValue::from_str(&format!("Bearer {}", self.auth.token.trim()))
                        .map_err(|_| "The bearer token contains invalid characters.".to_string())?;
                value.set_sensitive(true);
                builder = builder.header(header::AUTHORIZATION, value);
            }
            AuthKind::Basic => {
                builder = builder.basic_auth(&self.auth.username, Some(&self.auth.password))
            }
            AuthKind::ApiKey if self.auth.location == KeyLocation::Header => {
                let key = header::HeaderName::from_bytes(self.auth.key.trim().as_bytes())
                    .map_err(|_| "Add a valid API key header name in Authorization.".to_string())?;
                let mut value = header::HeaderValue::from_str(&self.auth.value)
                    .map_err(|_| "The API key contains invalid header characters.".to_string())?;
                value.set_sensitive(true);
                builder = builder.header(key, value);
            }
            AuthKind::ApiKey => {}
        }
        if has_body {
            builder = builder.body(self.body.clone());
        }
        builder
            .build()
            .map_err(|e| format!("Could not prepare request: {e}"))
    }
}

#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub elapsed_ms: u64,
    pub size: usize,
    pub truncated: bool,
    pub binary: bool,
    pub final_url: String,
    pub redirected: bool,
}

impl Response {
    pub fn pretty_body(&self) -> String {
        crate::json::format(&self.body, false).unwrap_or_else(|_| self.body.clone())
    }
}

pub fn http_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent(concat!("PingPong/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("Could not start the HTTP client: {e}"))
}

/// Execute an already validated request. Preparation happens once, before the worker starts.
pub fn execute(client: &Client, prepared: reqwest::blocking::Request) -> Result<Response, String> {
    let requested_url = prepared.url().clone();
    let start = Instant::now();
    let response = client.execute(prepared).map_err(request_error)?;
    let status = response.status();
    let final_url = response.url().to_string();
    let redirected = response.url() != &requested_url;
    let headers = response
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.to_string(),
                v.to_str().unwrap_or("[non-text value]").to_string(),
            )
        })
        .collect();
    let mut bytes = Vec::new();
    response
        .take((MAX_RESPONSE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Could not read the response: {e}"))?;
    let truncated = bytes.len() > MAX_RESPONSE_BYTES;
    bytes.truncate(MAX_RESPONSE_BYTES);
    let size = bytes.len();
    let text = if bytes.contains(&0) {
        None
    } else {
        String::from_utf8(bytes).ok()
    };
    let binary = text.is_none();
    let mut body = text.unwrap_or_else(|| {
        "This response contains binary data. Text preview is unavailable.".into()
    });
    // read_to_end can grow beyond the retained limit; do not keep that spare
    // allocation alive for the lifetime of the displayed response.
    body.shrink_to_fit();
    Ok(Response {
        status: status.as_u16(),
        reason: status.canonical_reason().unwrap_or("").into(),
        headers,
        body,
        elapsed_ms: start.elapsed().as_millis() as u64,
        size,
        truncated,
        binary,
        final_url,
        redirected,
    })
}

fn request_error(error: reqwest::Error) -> String {
    use std::error::Error;
    let summary = if error.is_timeout() {
        "The request timed out. Check the URL or try again."
    } else if error.is_connect() {
        "Could not connect to the server."
    } else if error.is_redirect() {
        "The server redirected the request too many times."
    } else {
        "The request failed."
    };
    let mut details = Vec::new();
    let mut source: Option<&dyn Error> = Some(&error);
    while let Some(cause) = source {
        let detail = cause.to_string();
        if !details.contains(&detail) {
            details.push(detail);
        }
        source = cause.source();
    }
    format!("{summary}\n{}", details.join("\n"))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub request: Request,
    pub status: Option<u16>,
    pub timestamp: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Collection {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub variables: Vec<Pair>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspace {
    pub requests: Vec<Request>,
    pub draft: Request,
    pub selected: Option<u64>,
    pub history: Vec<HistoryEntry>,
    pub next_id: u64,
    pub collections: Vec<Collection>,
    pub variables: Vec<Pair>,
    pub next_collection_id: u64,
}

impl Default for Workspace {
    fn default() -> Self {
        let first = Request {
            id: 1,
            name: "Get a post".into(),
            url: "https://jsonplaceholder.typicode.com/posts/1".into(),
            ..Request::default()
        };
        let second = Request {
            id: 2, name: "Create a post".into(), method: "POST".into(),
            url: "https://jsonplaceholder.typicode.com/posts".into(),
            body_kind: BodyKind::Json,
            body: "{\n  \"title\": \"Hello, PingPong\",\n  \"body\": \"A little request goes a long way.\",\n  \"userId\": 1\n}".into(),
            ..Request::default()
        };
        let third = Request {
            id: 3,
            name: "Echo a request".into(),
            url: "https://httpbin.org/get".into(),
            params: vec![Pair::new("hello", "world"), Pair::default()],
            ..Request::default()
        };
        Self {
            draft: first.clone(),
            requests: vec![first, second, third],
            selected: Some(1),
            history: Vec::new(),
            next_id: 4,
            collections: Vec::new(),
            variables: Vec::new(),
            next_collection_id: 1,
        }
    }
}

impl Workspace {
    pub fn collection_name(&self, id: Option<u64>) -> &str {
        id.and_then(|id| self.collections.iter().find(|c| c.id == id))
            .map_or("Unfiled", |c| c.name.as_str())
    }

    pub fn save_collection(&mut self, id: Option<u64>, name: &str) -> Result<u64, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Give your collection a name.".into());
        }
        if self
            .collections
            .iter()
            .any(|c| Some(c.id) != id && c.name.eq_ignore_ascii_case(name))
        {
            return Err("A collection with that name already exists.".into());
        }
        if let Some(id) = id {
            let collection = self
                .collections
                .iter_mut()
                .find(|c| c.id == id)
                .ok_or("This collection no longer exists.")?;
            collection.name = name.into();
            Ok(id)
        } else {
            let id = self.next_collection_id;
            self.next_collection_id += 1;
            self.collections.push(Collection {
                id,
                name: name.into(),
                variables: Vec::new(),
            });
            Ok(id)
        }
    }

    pub fn remove_collection(&mut self, id: u64) {
        self.collections.retain(|c| c.id != id);
        for request in self
            .requests
            .iter_mut()
            .chain(std::iter::once(&mut self.draft))
            .chain(self.history.iter_mut().map(|entry| &mut entry.request))
        {
            if request.collection_id == Some(id) {
                request.collection_id = None;
            }
        }
    }

    pub fn move_request(&mut self, id: u64, collection: Option<u64>) {
        if collection.is_some_and(|id| !self.collections.iter().any(|c| c.id == id)) {
            return;
        }
        if let Some(request) = self.requests.iter_mut().find(|r| r.id == id) {
            request.collection_id = collection;
        }
        if self.selected == Some(id) {
            self.draft.collection_id = collection;
        }
    }

    pub fn reorder_request(
        &mut self,
        id: u64,
        collection: Option<u64>,
        placement: RequestPlacement,
    ) -> bool {
        if collection.is_some_and(|id| !self.collections.iter().any(|c| c.id == id)) {
            return false;
        }
        let Some(source) = self.requests.iter().position(|r| r.id == id) else {
            return false;
        };
        let insertion = match placement {
            RequestPlacement::Before(anchor) | RequestPlacement::After(anchor) => {
                if anchor == id {
                    return false;
                }
                let Some(index) = self
                    .requests
                    .iter()
                    .position(|r| r.id == anchor && r.collection_id == collection)
                else {
                    return false;
                };
                index + usize::from(matches!(placement, RequestPlacement::After(_)))
            }
            RequestPlacement::End => self
                .requests
                .iter()
                .rposition(|r| r.collection_id == collection)
                .map_or(self.requests.len(), |i| i + 1),
        };
        let insertion = insertion - usize::from(source < insertion);
        if source == insertion && self.requests[source].collection_id == collection {
            return false;
        }
        let mut request = self.requests.remove(source);
        request.collection_id = collection;
        self.requests.insert(insertion, request);
        if self.selected == Some(id) {
            self.draft.collection_id = collection;
        }
        true
    }

    pub fn resolve_request(&self, request: &Request) -> Result<Request, String> {
        crate::template::validate(&self.variables)?;
        let mut values = HashMap::new();
        for pair in self
            .variables
            .iter()
            .filter(|p| p.enabled && !p.key.trim().is_empty())
        {
            values.insert(pair.key.trim().to_string(), pair.value.clone());
        }
        if let Some(collection) = request
            .collection_id
            .and_then(|id| self.collections.iter().find(|c| c.id == id))
        {
            crate::template::validate(&collection.variables)?;
            for pair in collection
                .variables
                .iter()
                .filter(|p| p.enabled && !p.key.trim().is_empty())
            {
                values.insert(pair.key.trim().to_string(), pair.value.clone());
            }
        }
        let render = |value: &str| crate::template::render(value, &values);
        let mut resolved = request.clone();
        resolved.url = render(&request.url)?;
        for pair in resolved
            .params
            .iter_mut()
            .chain(&mut resolved.headers)
            .filter(|p| p.enabled && !p.key.trim().is_empty())
        {
            pair.key = render(&pair.key)?;
            pair.value = render(&pair.value)?;
        }
        if resolved.body_kind != BodyKind::None {
            resolved.body = render(&resolved.body)?;
        }
        match resolved.auth.kind {
            AuthKind::None => {}
            AuthKind::Bearer => resolved.auth.token = render(&resolved.auth.token)?,
            AuthKind::Basic => {
                resolved.auth.username = render(&resolved.auth.username)?;
                resolved.auth.password = render(&resolved.auth.password)?;
            }
            AuthKind::ApiKey => {
                resolved.auth.key = render(&resolved.auth.key)?;
                resolved.auth.value = render(&resolved.auth.value)?;
            }
        }
        Ok(resolved)
    }

    pub fn dirty(&self) -> bool {
        self.selected
            .and_then(|id| self.requests.iter().find(|r| r.id == id))
            .map_or_else(
                || self.draft != Request::default(),
                |saved| saved != &self.draft,
            )
    }

    pub fn save_draft(&mut self) {
        if self.draft.name.trim().is_empty() {
            self.draft.name = "Untitled request".into();
        }
        if let Some(saved) = self
            .selected
            .and_then(|id| self.requests.iter_mut().find(|r| r.id == id))
        {
            *saved = self.draft.clone();
        } else {
            self.draft.id = self.next_id;
            self.next_id += 1;
            self.selected = Some(self.draft.id);
            self.requests.push(self.draft.clone());
        }
    }

    pub fn record(&mut self, request: Request, status: Option<u16>) {
        self.history.insert(
            0,
            HistoryEntry {
                request,
                status,
                timestamp: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            },
        );
        self.history.truncate(MAX_HISTORY);
    }
}

pub fn format_size(size: usize) -> String {
    if size < 1024 {
        format!("{size} B")
    } else if size < 1024 * 1024 {
        format!("{:.1} KB", size as f64 / 1024.0)
    } else {
        format!("{:.1} MB", size as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Exercise the same prepare-once boundary used by the application.
    fn execute(client: &Client, request: &Request) -> Result<Response, String> {
        super::execute(client, request.build(client)?)
    }

    #[test]
    #[ignore = "Requires internet access to the sample HTTPS endpoint"]
    fn live_https_sample_connects_with_certificate_verification() {
        let request = Request {
            url: "https://jsonplaceholder.typicode.com/posts/1".into(),
            ..Request::default()
        };
        let response =
            execute(&http_client().unwrap(), &request).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(response.status, 200);
        assert!(crate::json::validate(&response.body, false).is_ok());
    }

    #[test]
    fn connection_errors_include_the_underlying_cause() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        drop(listener);
        let request = Request {
            url,
            ..Request::default()
        };
        let client = Client::builder().no_proxy().build().unwrap();
        let error = execute(&client, &request).unwrap_err();
        assert!(error.contains("Could not connect to the server."));
        assert!(error.to_ascii_lowercase().contains("refused"), "{error}");
    }
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    #[test]
    fn reordering_requests_moves_between_collections_and_preserves_unsaved_edits() {
        let mut workspace = Workspace::default();
        let collection = workspace.save_collection(None, "Payments").unwrap();
        workspace.draft.body = "unsaved edit".into();
        assert!(workspace.reorder_request(3, None, RequestPlacement::Before(1)));
        assert_eq!(
            workspace.requests.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![3, 1, 2]
        );
        assert!(workspace.reorder_request(1, Some(collection), RequestPlacement::End));
        assert_eq!(workspace.draft.collection_id, Some(collection));
        assert_eq!(workspace.draft.body, "unsaved edit");
        assert!(workspace.reorder_request(2, Some(collection), RequestPlacement::Before(1)));
        assert!(workspace.reorder_request(1, None, RequestPlacement::After(3)));
        assert_eq!(
            workspace.requests.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![3, 1, 2]
        );
        assert_eq!(workspace.requests[2].collection_id, Some(collection));
        assert_eq!(workspace.draft.collection_id, None);
        let before = workspace.requests.clone();
        assert!(!workspace.reorder_request(3, None, RequestPlacement::Before(2)));
        assert!(!workspace.reorder_request(3, Some(9999), RequestPlacement::End));
        assert!(!workspace.reorder_request(3, None, RequestPlacement::After(3)));
        assert_eq!(workspace.requests, before);
        let restored: Workspace =
            serde_json::from_str(&serde_json::to_string(&workspace).unwrap()).unwrap();
        assert_eq!(restored.requests, workspace.requests);
        assert_eq!(restored.draft.body, "unsaved edit");
    }

    #[test]
    fn collections_preserve_requests_and_unsaved_edits() {
        let mut workspace = Workspace::default();
        let id = workspace.save_collection(None, " Payments ").unwrap();
        assert_eq!(workspace.collection_name(Some(id)), "Payments");
        assert!(workspace.save_collection(None, "payments").is_err());
        assert!(workspace.save_collection(None, " ").is_err());
        workspace.draft.body = "unsaved edits".into();
        workspace.move_request(1, Some(id));
        assert_eq!(workspace.requests[0].collection_id, Some(id));
        assert_eq!(workspace.draft.collection_id, Some(id));
        assert_eq!(workspace.draft.body, "unsaved edits");
        assert!(workspace.dirty());
        workspace.save_collection(Some(id), "Payments v2").unwrap();
        workspace.record(workspace.draft.clone(), Some(200));
        workspace.remove_collection(id);
        assert_eq!(workspace.requests.len(), 3);
        assert_eq!(workspace.draft.collection_id, None);
        assert_eq!(workspace.requests[0].collection_id, None);
        assert_eq!(workspace.history[0].request.collection_id, None);
        assert_eq!(workspace.draft.body, "unsaved edits");
    }

    #[test]
    fn scoped_variables_resolve_all_request_fields_without_changing_the_template() {
        let mut workspace = Workspace {
            variables: vec![
                Pair::new("host", "https://example.com"),
                Pair::new("base_url", "{{host}}/v1"),
                Pair::new("token", "global"),
                Pair::new("limit", "10"),
            ],
            ..Workspace::default()
        };
        let id = workspace.save_collection(None, "API").unwrap();
        workspace.collections[0].variables = vec![Pair::new("token", "collection-token")];
        let source = Request {
            url: "{{base_url}}/posts".into(),
            collection_id: Some(id),
            method: "POST".into(),
            params: vec![Pair::new("limit", "{{limit}}")],
            headers: vec![
                Pair::new("X-Token", "{{token}}"),
                Pair {
                    enabled: false,
                    ..Pair::new("Ignore", "{{undefined}}")
                },
            ],
            body_kind: BodyKind::Json,
            body: "{\"token\":\"{{token}}\"}".into(),
            auth: Authorization {
                kind: AuthKind::Bearer,
                token: "{{token}}".into(),
                ..Authorization::default()
            },
            ..Request::default()
        };
        let resolved = workspace.resolve_request(&source).unwrap();
        assert_eq!(
            resolved.prepared_url().unwrap().as_str(),
            "https://example.com/v1/posts?limit=10"
        );
        assert_eq!(resolved.headers[0].value, "collection-token");
        assert_eq!(resolved.auth.token, "collection-token");
        assert_eq!(resolved.body, "{\"token\":\"collection-token\"}");
        assert_eq!(source.auth.token, "{{token}}");
        assert_eq!(source.url, "{{base_url}}/posts");
        workspace.collections[0].variables[0].enabled = false;
        assert_eq!(
            workspace.resolve_request(&source).unwrap().auth.token,
            "global"
        );
        workspace.variables.push(Pair::new("host", "duplicate"));
        assert!(workspace.resolve_request(&source).is_err());
    }

    #[test]
    fn variable_failures_are_actionable_and_template_urls_stay_editable() {
        let mut workspace = Workspace::default();
        let mut request = Request {
            url: "{{base_url}}/search?limit={{ limit }}#results".into(),
            ..Request::default()
        };
        assert!(
            workspace
                .resolve_request(&request)
                .unwrap_err()
                .contains("base_url")
        );
        request.sync_params_from_url();
        assert_eq!(request.params[0].value, "{{ limit }}");
        request.params[0].key = "count".into();
        request.sync_url_from_params();
        assert_eq!(request.url, "{{base_url}}/search?count={{ limit }}#results");
        workspace.variables = vec![
            Pair::new("base_url", "{{other}}"),
            Pair::new("other", "{{base_url}}"),
        ];
        assert!(
            workspace
                .resolve_request(&request)
                .unwrap_err()
                .contains("circular")
        );
        workspace.variables = vec![Pair::new("bad name", "value")];
        assert!(crate::template::validate(&workspace.variables).is_err());
    }

    #[test]
    fn collections_and_variables_round_trip_and_old_workspaces_migrate() {
        let mut workspace = Workspace::default();
        let id = workspace.save_collection(None, "Example").unwrap();
        workspace.move_request(1, Some(id));
        workspace.variables = vec![Pair::new("base_url", "https://example.com")];
        workspace.collections[0].variables = vec![Pair::new("version", "v2")];
        let serialized = serde_json::to_string(&workspace).unwrap();
        let restored: Workspace = serde_json::from_str(&serialized).unwrap();
        assert_eq!(
            restored.collection_name(restored.requests[0].collection_id),
            "Example"
        );
        assert_eq!(restored.variables[0].value, "https://example.com");
        assert_eq!(restored.collections[0].variables[0].value, "v2");
        let mut legacy = serde_json::to_value(Workspace::default()).unwrap();
        for key in ["collections", "variables", "next_collection_id"] {
            legacy.as_object_mut().unwrap().remove(key);
        }
        let restored: Workspace = serde_json::from_value(legacy).unwrap();
        assert_eq!(restored.requests.len(), 3);
        assert!(restored.collections.is_empty());
        assert!(restored.variables.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn curl_exports_a_real_request_without_shell_interpreting_its_content() {
        let body = "literal 'quotes', $(printf injected), `printf injected`, and\nnewlines";
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let expected_body = body.to_string();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut buffer = [0; 4096];
            let end = loop {
                let n = stream.read(&mut buffer).unwrap();
                assert_ne!(n, 0);
                bytes.extend_from_slice(&buffer[..n]);
                if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n")
                    && bytes.len() >= end + 4 + expected_body.len()
                {
                    break end;
                }
            };
            let headers = String::from_utf8_lossy(&bytes[..end]).to_lowercase();
            assert!(headers.starts_with("post /echo?q=a+b http/1.1"));
            assert!(headers.contains("authorization: bearer test-token"));
            assert_eq!(&bytes[end + 4..], expected_body.as_bytes());
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK")
                .unwrap();
        });
        let request = Request {
            url: format!("http://{addr}/echo"),
            method: "POST".into(),
            params: vec![Pair::new("q", "a b")],
            body_kind: BodyKind::Text,
            body: body.into(),
            auth: Authorization {
                kind: AuthKind::Bearer,
                token: "test-token".into(),
                ..Authorization::default()
            },
            ..Request::default()
        };
        let command = request.to_curl(&http_client().unwrap()).unwrap();
        let result = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(&command)
            .output()
            .unwrap();
        server.join().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, b"OK");
        assert!(
            Request {
                method: "HEAD".into(),
                body_kind: BodyKind::None,
                ..request
            }
            .to_curl(&http_client().unwrap())
            .unwrap()
            .contains("--head")
        );
    }

    #[test]
    fn authorization_modes_replace_matching_headers_and_validate_values() {
        let client = http_client().unwrap();
        let mut request = Request {
            url: "https://example.com".into(),
            headers: vec![Pair::new("Authorization", "old")],
            ..Request::default()
        };
        request.auth.kind = AuthKind::Bearer;
        request.auth.token = "test-token".into();
        let built = request.build(&client).unwrap();
        assert_eq!(built.headers()[header::AUTHORIZATION], "Bearer test-token");
        assert_eq!(
            built
                .headers()
                .get_all(header::AUTHORIZATION)
                .iter()
                .count(),
            1
        );
        assert!(built.headers()[header::AUTHORIZATION].is_sensitive());
        request.auth.kind = AuthKind::Basic;
        request.auth.username = "user".into();
        request.auth.password = "pass".into();
        assert_eq!(
            request.build(&client).unwrap().headers()[header::AUTHORIZATION],
            "Basic dXNlcjpwYXNz"
        );
        request.auth.kind = AuthKind::ApiKey;
        request.auth.key = "X-API-Key".into();
        request.auth.value = "new-key".into();
        request.headers.push(Pair::new("X-API-Key", "old-key"));
        let built = request.build(&client).unwrap();
        assert_eq!(built.headers()["x-api-key"], "new-key");
        assert_eq!(built.headers().get_all("x-api-key").iter().count(), 1);
        request.auth.kind = AuthKind::Bearer;
        request.auth.token = "invalid\nvalue".into();
        assert!(request.build(&client).is_err());
        request.auth.token.clear();
        assert!(request.build(&client).is_err());
    }

    #[test]
    fn api_key_query_is_encoded_once_and_replaces_an_existing_key() {
        let mut request = Request {
            url: "https://example.com?api_key=old&other=yes".into(),
            ..Request::default()
        };
        request.auth = Authorization {
            kind: AuthKind::ApiKey,
            key: "api_key".into(),
            value: "a & b".into(),
            location: KeyLocation::Query,
            ..Authorization::default()
        };
        let url = request.prepared_url().unwrap();
        let pairs: Vec<_> = url.query_pairs().collect();
        assert_eq!(pairs.iter().filter(|(key, _)| key == "api_key").count(), 1);
        assert!(
            pairs
                .iter()
                .any(|(key, value)| key == "api_key" && value == "a & b")
        );
        assert!(url.as_str().contains("api_key=a+%26+b"));
    }

    #[test]
    fn editing_params_and_url_stays_in_sync_without_duplicates() {
        let mut request = Request {
            url: "https://example.com/search?query=AAPL&tag=a&tag=b".into(),
            ..Request::default()
        };
        request.sync_params_from_url();
        assert_eq!(request.params[0].key, "query");
        assert_eq!(request.params[0].value, "AAPL");
        assert_eq!(request.prepared_url().unwrap().query_pairs().count(), 3);
        request.params[0].key = "symbol".into();
        request.params[0].value = "hello world".into();
        request.params[1].enabled = false;
        request.sync_url_from_params();
        assert_eq!(
            request.url,
            "https://example.com/search?symbol=hello+world&tag=b"
        );
        assert_eq!(request.prepared_url().unwrap().as_str(), request.url);
        request.params.clear();
        request.sync_url_from_params();
        assert_eq!(request.url, "https://example.com/search");
    }

    #[test]
    fn old_saved_requests_load_with_no_auth_and_empty_descriptions() {
        let request: Request = serde_json::from_str(
            r#"{"url":"https://example.com","params":[{"enabled":true,"key":"q","value":"rust"}]}"#,
        )
        .unwrap();
        assert_eq!(request.auth.kind, AuthKind::None);
        assert_eq!(request.params[0].description, "");
    }

    #[test]
    fn query_preserves_existing_and_encodes_enabled_values() {
        let req = Request {
            url: "https://example.com/api?existing=yes".into(),
            params: vec![
                Pair::new("q", "hello & world"),
                Pair {
                    enabled: false,
                    ..Pair::new("skip", "x")
                },
            ],
            ..Request::default()
        };
        assert_eq!(
            req.prepared_url().unwrap().as_str(),
            "https://example.com/api?existing=yes&q=hello+%26+world"
        );
        assert!(
            Request {
                url: "file:///etc/hosts".into(),
                ..req
            }
            .prepared_url()
            .is_err()
        );
    }

    #[test]
    fn empty_json_editor_sends_no_body_and_nonempty_json_is_still_validated() {
        let client = http_client().unwrap();
        let mut request = Request {
            url: "https://example.com/items".into(),
            body_kind: BodyKind::Json,
            ..Request::default()
        };
        for body in ["", " \n\t "] {
            request.body = body.into();
            let built = request.build(&client).unwrap();
            assert!(built.body().is_none());
            assert!(!built.headers().contains_key(header::CONTENT_TYPE));
            assert!(!request.to_curl(&client).unwrap().contains("--data-raw"));
        }
        request.body = "{}".into();
        let built = request.build(&client).unwrap();
        assert_eq!(built.body().unwrap().as_bytes().unwrap(), b"{}");
        assert_eq!(built.headers()[header::CONTENT_TYPE], "application/json");
        request.body = "{".into();
        assert!(request.build(&client).unwrap_err().contains("JSON"));
    }

    #[test]
    fn json_and_headers_are_validated_before_sending() {
        let client = http_client().unwrap();
        let mut req = Request {
            url: "https://example.com".into(),
            body_kind: BodyKind::Json,
            body: "{".into(),
            ..Request::default()
        };
        assert!(req.build(&client).unwrap_err().contains("JSON"));
        req.body = "{\"ok\":true}".into();
        req.headers = vec![Pair::new("content-type", "application/custom+json")];
        assert_eq!(
            req.build(&client).unwrap().headers()["content-type"],
            "application/custom+json"
        );
        req.headers.push(Pair::new("bad\nheader", "value"));
        assert!(req.build(&client).is_err());
    }

    #[test]
    fn sends_real_http_and_keeps_error_status_as_a_response() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut data = Vec::new();
            let mut buf = [0; 4096];
            loop {
                let n = stream.read(&mut buf).unwrap();
                data.extend_from_slice(&buf[..n]);
                let complete = data
                    .windows(4)
                    .position(|w| w == b"\r\n\r\n")
                    .is_some_and(|end| data.len() >= end + 4 + b"{\"hello\":\"world\"}".len());
                if n == 0 || complete {
                    break;
                }
            }
            let received = String::from_utf8_lossy(&data);
            assert!(received.starts_with("POST /echo?q=rust HTTP/1.1"));
            assert!(received.contains("x-pingpong: test"));
            assert!(received.contains("content-type: application/json"));
            assert!(received.ends_with("{\"hello\":\"world\"}"));
            let body = "{\"message\":\"received\"}";
            write!(stream, "HTTP/1.1 422 Unprocessable Entity\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
        });
        let req = Request {
            method: "POST".into(),
            url: format!("http://{addr}/echo"),
            params: vec![Pair::new("q", "rust")],
            headers: vec![Pair::new("X-PingPong", "test")],
            body_kind: BodyKind::Json,
            body: "{\"hello\":\"world\"}".into(),
            ..Request::default()
        };
        let result = execute(&http_client().unwrap(), &req).unwrap();
        server.join().unwrap();
        assert_eq!(result.status, 422);
        assert_eq!(result.body, "{\"message\":\"received\"}");
        assert!(result.pretty_body().contains("\n  \"message\""));
        assert!(!result.binary);
    }

    fn serve_bytes(body: Vec<u8>) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request).unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            let _ = stream.write_all(&body);
        });
        (url, server)
    }

    #[test]
    fn large_responses_are_capped_and_marked() {
        let (url, server) = serve_bytes(vec![b'x'; MAX_RESPONSE_BYTES + 50]);
        let response = execute(
            &http_client().unwrap(),
            &Request {
                url,
                ..Request::default()
            },
        )
        .unwrap();
        server.join().unwrap();
        assert!(response.truncated);
        assert_eq!(response.size, MAX_RESPONSE_BYTES);
        assert_eq!(response.body.len(), MAX_RESPONSE_BYTES);
    }

    #[test]
    fn binary_responses_have_a_clear_text_notice() {
        for bytes in [vec![0x89, b'P', b'N', b'G', 0, 0xff], vec![0xff], vec![0]] {
            let size = bytes.len();
            let (url, server) = serve_bytes(bytes);
            let response = execute(
                &http_client().unwrap(),
                &Request {
                    url,
                    ..Request::default()
                },
            )
            .unwrap();
            server.join().unwrap();
            assert!(response.binary);
            assert_eq!(response.size, size);
            assert!(response.body.contains("binary data"));
        }
    }

    #[test]
    fn redirects_are_tracked_against_the_prepared_request() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            for response in [
                "HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut buffer = [0; 4096];
                assert!(stream.read(&mut buffer).unwrap() > 0);
                stream.write_all(response.as_bytes()).unwrap();
            }
        });
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let response = execute(
            &client,
            &Request {
                url: format!("{base_url}/start"),
                ..Request::default()
            },
        )
        .unwrap();
        server.join().unwrap();
        assert!(response.redirected);
        assert_eq!(response.final_url, format!("{base_url}/final"));
        assert_eq!(response.body, "OK");

        let (url, server) = serve_bytes("café 🏓".as_bytes().to_vec());
        let response = execute(
            &client,
            &Request {
                url,
                ..Request::default()
            },
        )
        .unwrap();
        server.join().unwrap();
        assert!(!response.redirected);
        assert!(!response.binary);
        assert_eq!(response.body, "café 🏓");
        assert_eq!(response.size, "café 🏓".len());
    }

    #[test]
    fn saving_and_history_do_not_overwrite_other_requests() {
        let mut state = Workspace::default();
        state.draft.name = "Changed".into();
        assert!(state.dirty());
        state.save_draft();
        assert!(!state.dirty());
        assert_eq!(state.requests.len(), 3);
        state.selected = None;
        state.draft = Request::default();
        state.save_draft();
        assert_eq!(state.requests.len(), 4);
        for _ in 0..60 {
            state.record(state.draft.clone(), Some(200));
        }
        assert_eq!(state.history.len(), MAX_HISTORY);
        let restored: Workspace =
            serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        assert_eq!(restored.draft, state.draft);
    }
}
