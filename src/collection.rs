//! Portable collection documents. Parse completely before changing a workspace.
use crate::model::{
    AuthKind, Authorization, BodyKind, Collection, KeyLocation, Pair, Request, Workspace,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const MAX_IMPORT_BYTES: usize = 8 * 1024 * 1024;
const POSTMAN_SCHEMA: &str = "https://schema.postman.com/json/collection/v2.1.0/collection.json";

#[derive(Serialize, Deserialize)]
pub struct Document {
    format: String,
    version: u32,
    pub name: String,
    #[serde(default)]
    pub variables: Vec<Pair>,
    pub requests: Vec<Request>,
}

pub fn export(workspace: &Workspace, id: Option<u64>, postman: bool) -> Result<String, String> {
    let collection = id.and_then(|id| workspace.collections.iter().find(|c| c.id == id));
    if id.is_some() && collection.is_none() {
        return Err("This collection no longer exists.".into());
    }
    let name = workspace.collection_name(id);
    let requests: Vec<_> = workspace
        .requests
        .iter()
        .filter(|r| r.collection_id == id)
        .cloned()
        .map(|mut r| {
            r.id = 0;
            r.collection_id = None;
            r
        })
        .collect();
    let variables = collection.map_or_else(Vec::new, |c| c.variables.clone());
    let value = if postman {
        json!({"info":{"name":name,"schema":POSTMAN_SCHEMA}, "variable": variables.iter().filter(|p|!p.key.is_empty()).map(|p| json!({"key":p.key,"value":p.value,"disabled":!p.enabled,"description":p.description})).collect::<Vec<_>>(),
        "item":requests.iter().map(|r| {
            let auth = match r.auth.kind {
                AuthKind::None => json!({"type":"noauth"}),
                AuthKind::Bearer => json!({"type":"bearer","bearer":[{"key":"token","value":r.auth.token,"type":"string"}]}),
                AuthKind::Basic => json!({"type":"basic","basic":[{"key":"username","value":r.auth.username,"type":"string"},{"key":"password","value":r.auth.password,"type":"string"}]}),
                AuthKind::ApiKey => json!({"type":"apikey","apikey":[{"key":"key","value":r.auth.key,"type":"string"},{"key":"value","value":r.auth.value,"type":"string"},{"key":"in","value":if r.auth.location==KeyLocation::Header {"header"} else {"query"},"type":"string"}]}),
            };
            let mut request = json!({"method":r.method,"url":{"raw":r.url,"query":r.params.iter().filter(|p|!p.key.is_empty()).map(|p|json!({"key":p.key,"value":p.value,"disabled":!p.enabled,"description":p.description})).collect::<Vec<_>>()},"header":r.headers.iter().filter(|p|!p.key.is_empty()).map(|p|json!({"key":p.key,"value":p.value,"disabled":!p.enabled,"description":p.description})).collect::<Vec<_>>(),"auth":auth});
            if r.body_kind != BodyKind::None { request["body"] = json!({"mode":"raw","raw":r.body,"options":{"raw":{"language":if r.body_kind==BodyKind::Json {"json"} else {"text"}}}}); }
            json!({"name":r.name,"request":request})
        }).collect::<Vec<_>>()})
    } else {
        serde_json::to_value(Document {
            format: "pingpong".into(),
            version: 1,
            name: name.into(),
            variables,
            requests,
        })
        .map_err(|e| e.to_string())?
    };
    let output = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    if output.len() > MAX_IMPORT_BYTES {
        return Err("This collection exceeds the 8 MB export limit.".into());
    }
    Ok(output)
}

pub fn parse(input: &str) -> Result<Document, String> {
    if input.len() > MAX_IMPORT_BYTES {
        return Err("Collection files must be 8 MB or smaller.".into());
    }
    let value: Value = serde_json::from_str(input.trim_start_matches("\u{feff}"))
        .map_err(|e| format!("Invalid collection JSON: {e}"))?;
    let document = if value.get("format").is_some() {
        let document: Document = serde_json::from_value(value)
            .map_err(|e| format!("Invalid PingPong collection: {e}"))?;
        if document.format != "pingpong" || document.version != 1 {
            return Err("Unsupported PingPong collection format/version.".into());
        }
        document
    } else if value
        .pointer("/info/schema")
        .and_then(Value::as_str)
        .is_some_and(|s| {
            s.contains("collection") && (s.contains("/v2.1.0/") || s.contains("/v2.0.0/"))
        })
    {
        let mut requests = Vec::new();
        read_items(&value["item"], value.get("auth"), "", &mut requests, 0)?;
        Document {
            format: "pingpong".into(),
            version: 1,
            name: string(&value["info"]["name"]),
            variables: pairs(value.get("variable"))?,
            requests,
        }
    } else {
        return Err(
            "Choose a PingPong collection or Postman v2.0/v2.1 collection JSON file.".into(),
        );
    };
    if document.name.trim().is_empty() {
        return Err("The collection needs a name.".into());
    }
    if document.requests.len() > 10_000 {
        return Err("A collection can contain at most 10,000 requests.".into());
    }
    crate::template::validate(&document.variables)?;
    for request in &document.requests {
        reqwest::Method::from_bytes(request.method.as_bytes())
            .map_err(|_| format!("Invalid method in {}.", request.name))?;
    }
    Ok(document)
}

pub fn import(workspace: &mut Workspace, document: Document) -> Result<(u64, usize), String> {
    let mut name = document.name.trim().to_owned();
    let mut suffix = 2;
    while workspace
        .collections
        .iter()
        .any(|c| c.name.eq_ignore_ascii_case(&name))
    {
        name = format!("{} ({suffix})", document.name.trim());
        suffix += 1;
    }
    let count = document.requests.len();
    let id = workspace.next_collection_id;
    let next_collection_id = id.checked_add(1).ok_or("Collection IDs are exhausted.")?;
    let next_id = workspace
        .next_id
        .checked_add(count as u64)
        .ok_or("Request IDs are exhausted.")?;
    let requests = document
        .requests
        .into_iter()
        .enumerate()
        .map(|(i, mut r)| {
            r.id = workspace.next_id + i as u64;
            r.collection_id = Some(id);
            r
        })
        .collect::<Vec<_>>();
    workspace.collections.push(Collection {
        id,
        name,
        variables: document.variables,
    });
    workspace.requests.extend(requests);
    workspace.next_id = next_id;
    workspace.next_collection_id = next_collection_id;
    Ok((id, count))
}

fn string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}
fn pairs(value: Option<&Value>) -> Result<Vec<Pair>, String> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    value
        .as_array()
        .ok_or("Expected a list of key/value entries.")?
        .iter()
        .map(|v| {
            let key = v["key"]
                .as_str()
                .ok_or("A key/value entry is missing its key.")?;
            Ok(Pair {
                enabled: !v["disabled"].as_bool().unwrap_or(false),
                key: key.into(),
                value: string(&v["value"]),
                description: v["description"]
                    .as_str()
                    .or_else(|| v["description"]["content"].as_str())
                    .unwrap_or_default()
                    .into(),
            })
        })
        .collect()
}
fn auth(value: Option<&Value>) -> Result<Authorization, String> {
    let Some(value) = value else {
        return Ok(Authorization::default());
    };
    let kind = value["type"].as_str().unwrap_or("noauth");
    let get = |key: &str| {
        value[kind]
            .as_array()
            .and_then(|a| a.iter().find(|v| v["key"] == key))
            .map_or(String::new(), |v| string(&v["value"]))
    };
    let mut a = Authorization::default();
    match kind {
        "noauth" => {}
        "bearer" => {
            a.kind = AuthKind::Bearer;
            a.token = get("token");
        }
        "basic" => {
            a.kind = AuthKind::Basic;
            a.username = get("username");
            a.password = get("password");
        }
        "apikey" => {
            a.kind = AuthKind::ApiKey;
            a.key = get("key");
            a.value = get("value");
            a.location = if get("in") == "query" {
                KeyLocation::Query
            } else {
                KeyLocation::Header
            };
        }
        _ => return Err(format!("Unsupported authorization type: {kind}.")),
    }
    Ok(a)
}
fn postman_url(value: &Value) -> Result<String, String> {
    if let Some(variables) = value.get("variable").and_then(Value::as_array)
        && !variables.is_empty()
    {
        return Err("Request-level path variables are not supported. Use collection {{variables}} in the URL instead.".into());
    }
    if let Some(raw) = value.as_str().or_else(|| value["raw"].as_str()) {
        return Ok(raw.into());
    }
    let join = |value: &Value, separator: &str| {
        value.as_str().map(str::to_owned).or_else(|| {
            value.as_array().map(|items| {
                items
                    .iter()
                    .map(|item| {
                        item.as_str()
                            .or_else(|| item["value"].as_str())
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>()
                    .join(separator)
            })
        })
    };
    let host = join(&value["host"], ".")
        .filter(|v| !v.is_empty())
        .ok_or("Each request needs a URL string, url.raw, or URL host.")?;
    let protocol = value["protocol"].as_str().unwrap_or("https");
    let path = join(&value["path"], "/").unwrap_or_default();
    let port = value["port"]
        .as_str()
        .filter(|p| !p.is_empty())
        .map(|p| format!(":{p}"))
        .unwrap_or_default();
    let fragment = value["hash"]
        .as_str()
        .map(|h| format!("#{h}"))
        .unwrap_or_default();
    Ok(format!(
        "{protocol}://{host}{port}/{}{fragment}",
        path.trim_start_matches('/')
    ))
}

fn read_items(
    items: &Value,
    inherited: Option<&Value>,
    prefix: &str,
    requests: &mut Vec<Request>,
    depth: usize,
) -> Result<(), String> {
    if depth > 32 {
        return Err("Collection folders are nested too deeply.".into());
    }
    for item in items.as_array().ok_or("Collection items must be a list.")? {
        let name = format!(
            "{prefix}{}",
            item["name"].as_str().unwrap_or("Untitled request")
        );
        if item.get("item").is_some() {
            read_items(
                &item["item"],
                item.get("auth").filter(|a| !a.is_null()).or(inherited),
                &format!("{name} / "),
                requests,
                depth + 1,
            )?;
            continue;
        }
        let request = &item["request"];
        let mut r = Request {
            name,
            headers: Vec::new(),
            ..Request::default()
        };
        r.auth = auth(inherited)?;
        if let Some(url) = request.as_str() {
            r.url = url.into();
        } else {
            r.method = request["method"].as_str().unwrap_or("GET").into();
            r.url = postman_url(&request["url"])?;
            r.auth = auth(request.get("auth").filter(|a| !a.is_null()).or(inherited))?;
            r.headers = pairs(request.get("header"))?;
            if let Some(body) = request.get("body")
                && !body.is_null()
                && !body["disabled"].as_bool().unwrap_or(false)
            {
                if body["mode"].as_str() != Some("raw") {
                    return Err(format!(
                        "{} uses an unsupported body mode. Only raw JSON/text bodies can be imported.",
                        r.name
                    ));
                }
                r.body = body["raw"].as_str().unwrap_or_default().into();
                r.body_kind = if body
                    .pointer("/options/raw/language")
                    .and_then(Value::as_str)
                    == Some("json")
                {
                    BodyKind::Json
                } else {
                    BodyKind::Text
                };
            }
        }
        r.sync_params_from_url();
        if let Some(query) = request.pointer("/url/query") {
            r.params = pairs(Some(query))?;
            r.params.push(Pair::default());
        }
        r.headers.push(Pair::default());
        requests.push(r);
        if requests.len() > 10_000 {
            return Err("A collection can contain at most 10,000 requests.".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_round_trip_preserves_templates_and_scopes_without_overwriting_drafts() {
        let mut w = Workspace::default();
        let id = w.save_collection(None, "API").unwrap();
        w.move_request(1, Some(id));
        w.collections[0].variables = vec![Pair::new("host", "https://example.com")];
        w.requests[0].url = "{{host}}/a".into();
        w.draft.body = "unsaved".into();
        let draft = w.draft.clone();
        let text = export(&w, Some(id), false).unwrap();
        let (new, count) = import(&mut w, parse(&text).unwrap()).unwrap();
        assert_eq!(count, 1);
        assert_ne!(new, id);
        assert_eq!(w.collections[1].name, "API (2)");
        assert_eq!(w.draft, draft);
        assert_eq!(w.requests.last().unwrap().url, "{{host}}/a");
        assert_eq!(w.collections[1].variables, w.collections[0].variables);
    }
    #[test]
    fn postman_export_and_nested_import_keep_auth_disabled_rows_and_raw_json() {
        let mut w = Workspace::default();
        w.requests[0].auth.kind = AuthKind::Bearer;
        w.requests[0].auth.token = "{{token}}".into();
        w.requests[0].headers[0].enabled = false;
        let exported = export(&w, None, true).unwrap();
        let d = parse(&exported).unwrap();
        assert_eq!(d.requests[0].auth, w.requests[0].auth);
        assert!(!d.requests[0].headers[0].enabled);
        assert_eq!(d.requests[1].body, w.requests[1].body);
        let input = json!({"info":{"name":"API","schema":POSTMAN_SCHEMA},"auth":{"type":"bearer","bearer":[{"key":"token","value":"{{token}}"}]},"item":[{"name":"Folder","item":[{"name":"Get","request":{"method":"GET","url":"https://example.com"}}]}]});
        let d = parse(&input.to_string()).unwrap();
        assert_eq!(d.requests[0].name, "Folder / Get");
        assert_eq!(d.requests[0].auth.token, "{{token}}");
        let structured = json!({"info":{"name":"Structured","schema":"https://schema.postman.com/collection/json/v2.1.0/draft-07/collection.json"},"item":[{"name":"Get","request":{"method":"GET","url":{"protocol":"https","host":["api","example","com"],"path":["posts"],"query":[{"key":"q","value":"{{term}}","disabled":true}]}}}]});
        let document = parse(&structured.to_string()).unwrap();
        assert_eq!(document.requests[0].url, "https://api.example.com/posts");
        assert_eq!(document.requests[0].params[0].value, "{{term}}");
        assert!(!document.requests[0].params[0].enabled);
    }
    #[test]
    fn rejects_bad_versions_and_unsupported_payloads_before_import() {
        for input in [
            "{}",
            r#"{"format":"pingpong","version":2,"name":"x","requests":[]}"#,
        ] {
            assert!(parse(input).is_err());
        }
        assert!(parse(&" ".repeat(MAX_IMPORT_BYTES + 1)).is_err());
        let mut workspace = Workspace::default();
        workspace.requests.push(Request::default());
        let document = parse(&export(&workspace, None, false).unwrap()).unwrap();
        assert!(
            document.requests.last().unwrap().url.is_empty(),
            "Unfinished saved requests must round-trip too"
        );
    }
}
