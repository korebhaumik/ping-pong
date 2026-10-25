//! Parse a single cURL command as data. Never invoke a shell or read referenced files.
use crate::model::{AuthKind, BodyKind, Pair, Request};

pub fn is_command(text: &str) -> bool {
    text.split_whitespace()
        .next()
        .is_some_and(|word| word == "curl" || word.ends_with("/curl") || word == "curl.exe")
}

pub fn parse(input: &str) -> Result<Request, String> {
    if input.len() > 4 * 1024 * 1024 {
        return Err("The cURL command exceeds 4 MB.".into());
    }
    if input.contains('\0') {
        return Err("cURL input cannot contain null bytes.".into());
    }
    let words = words(input)?;
    if words.first().is_none_or(|word| !is_command(word)) {
        return Err("Paste a command beginning with curl.".into());
    }
    let mut request = Request {
        name: "Imported cURL request".into(),
        headers: Vec::new(),
        ..Request::default()
    };
    let mut method = None;
    let mut data = Vec::new();
    let mut json = false;
    let mut get = false;
    let mut positional = false;
    let mut i = 1;
    while i < words.len() {
        let word = &words[i];
        i += 1;
        if word == "--" {
            positional = true;
            continue;
        }
        if positional || !word.starts_with('-') {
            if !request.url.is_empty() {
                return Err("Import one URL at a time.".into());
            }
            request.url = word.clone();
            continue;
        }
        let (flag, inline) = if word.starts_with("--") {
            word.split_once('=')
                .map_or((word.as_str(), None), |(k, v)| (k, Some(v)))
        } else if word.len() > 2
            && word
                .get(..2)
                .is_some_and(|prefix| ["-X", "-H", "-d", "-u", "-b", "-A", "-e"].contains(&prefix))
        {
            (&word[..2], Some(&word[2..]))
        } else {
            (word.as_str(), None)
        };
        let takes_value = matches!(
            flag,
            "-X" | "--request"
                | "-H"
                | "--header"
                | "-d"
                | "--data"
                | "--data-raw"
                | "--data-binary"
                | "--data-ascii"
                | "--data-urlencode"
                | "--json"
                | "--url"
                | "-u"
                | "--user"
                | "--oauth2-bearer"
                | "-b"
                | "--cookie"
                | "-A"
                | "--user-agent"
                | "-e"
                | "--referer"
                | "--max-redirs"
                | "--max-time"
                | "--connect-timeout"
        );
        let value = if takes_value {
            if let Some(v) = inline {
                v.to_owned()
            } else {
                let v = words
                    .get(i)
                    .ok_or_else(|| format!("{flag} needs a value."))?
                    .clone();
                i += 1;
                v
            }
        } else {
            String::new()
        };
        match flag {
            "-X" | "--request" => method = Some(value.to_ascii_uppercase()),
            "--url" => {
                if !request.url.is_empty() {
                    return Err("Import one URL at a time.".into());
                }
                request.url = value;
            }
            "-H" | "--header" => {
                let (key, value) = value
                    .split_once(':')
                    .ok_or("Headers must use Name: Value syntax.")?;
                if key.trim().is_empty() {
                    return Err("A header name is empty.".into());
                }
                request
                    .headers
                    .push(Pair::new(key.trim(), value.trim_start()));
            }
            "-d" | "--data" | "--data-ascii" | "--data-binary" | "--data-raw" | "--json"
            | "--data-urlencode" => {
                if flag != "--data-raw" && value.starts_with('@') {
                    return Err(
                        "File and stdin bodies cannot be pasted. Use an inline body.".into(),
                    );
                }
                if flag == "--json" {
                    json = true;
                }
                if flag == "--data-urlencode" {
                    let (key, value) = value
                        .split_once('=')
                        .ok_or("Use --data-urlencode name=value; file inputs are not supported.")?;
                    let mut url = reqwest::Url::parse("https://example.invalid")
                        .map_err(|e| e.to_string())?;
                    url.query_pairs_mut().append_pair(key, value);
                    data.push(url.query().unwrap_or_default().to_owned());
                } else {
                    data.push(value);
                }
            }
            "-u" | "--user" => {
                let (user, password) = value
                    .split_once(':')
                    .ok_or("Include both username and password with --user user:password.")?;
                request.auth.kind = AuthKind::Basic;
                request.auth.username = user.into();
                request.auth.password = password.into();
            }
            "--oauth2-bearer" => {
                request.auth.kind = AuthKind::Bearer;
                request.auth.token = value;
            }
            "-b" | "--cookie" => {
                if !value.contains('=') {
                    return Err("Cookie files cannot be imported. Paste inline cookies.".into());
                }
                request.headers.push(Pair::new("Cookie", &value));
            }
            "-A" | "--user-agent" => request.headers.push(Pair::new("User-Agent", &value)),
            "-e" | "--referer" => request.headers.push(Pair::new("Referer", &value)),
            "-I" | "--head" => method = Some("HEAD".into()),
            "-G" | "--get" => get = true,
            "--max-redirs" | "--max-time" | "--connect-timeout" => {
                let expected = match flag {
                    "--max-redirs" => "5",
                    "--max-time" => "30",
                    _ => "10",
                };
                if value != expected {
                    return Err(format!(
                        "{flag} {value} differs from PingPong's default ({expected}); per-request transport settings are not supported."
                    ));
                }
            }
            "--location" | "--compressed" | "--globoff" | "--silent" | "--show-error"
            | "--verbose" | "--include" | "--fail" => {}
            f if inline.is_none()
                && f.starts_with('-')
                && !f.starts_with("--")
                && f[1..].chars().all(|c| "LsSvigf".contains(c)) => {}
            _ => {
                return Err(format!(
                    "Unsupported cURL option: {flag}. The current request has not been changed."
                ));
            }
        }
    }
    if request.url.trim().is_empty() {
        return Err("The cURL command needs a URL.".into());
    }
    if let Some(value) = &method {
        reqwest::Method::from_bytes(value.as_bytes()).map_err(|_| "Invalid HTTP method.")?;
    }
    request.method = method.unwrap_or_else(|| {
        if get || data.is_empty() {
            "GET"
        } else {
            "POST"
        }
        .into()
    });
    if !data.is_empty() {
        let body = data.join(if json { "" } else { "&" });
        if get {
            let (base, fragment) = request
                .url
                .split_once('#')
                .map_or((request.url.as_str(), None), |(base, fragment)| {
                    (base, Some(fragment))
                });
            request.url = format!(
                "{base}{}{body}{}",
                if base.contains('?') { "&" } else { "?" },
                fragment.map_or(String::new(), |f| format!("#{f}"))
            );
        } else {
            if json {
                for (key, value) in [
                    ("Content-Type", "application/json"),
                    ("Accept", "application/json"),
                ] {
                    if !request
                        .headers
                        .iter()
                        .any(|h| h.key.eq_ignore_ascii_case(key))
                    {
                        request.headers.push(Pair::new(key, value));
                    }
                }
            } else if !request
                .headers
                .iter()
                .any(|h| h.key.eq_ignore_ascii_case("Content-Type"))
            {
                request.headers.push(Pair::new(
                    "Content-Type",
                    "application/x-www-form-urlencoded",
                ));
            }
            request.body_kind = if !body.trim().is_empty()
                && (json
                    || request.headers.iter().any(|h| {
                        h.key.eq_ignore_ascii_case("Content-Type") && h.value.contains("json")
                    })) {
                BodyKind::Json
            } else {
                BodyKind::Text
            };
            request.body = body;
        }
    }
    request.sync_params_from_url();
    request.headers.push(Pair::default());
    Ok(request)
}

fn words(input: &str) -> Result<Vec<String>, String> {
    let mut chars = input.chars().peekable();
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut active = false;
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') | (Some('\0'), '\'') => quote = None,
            (Some('\''), _) => word.push(c),
            (_, '\\') => {
                let next = chars
                    .next()
                    .ok_or("The command ends with an incomplete escape.")?;
                if quote == Some('\0') {
                    word.push(match next {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        '\\' => '\\',
                        '\'' => '\'',
                        '"' => '"',
                        'x' | 'u' | 'U' => {
                            let count = match next {
                                'x' => 2,
                                'u' => 4,
                                _ => 8,
                            };
                            let hex = chars.by_ref().take(count).collect::<String>();
                            let number = u32::from_str_radix(&hex, 16)
                                .map_err(|_| "Invalid hex escape in cURL string.")?;
                            if hex.len() != count || number == 0 {
                                return Err("Invalid or null escape in cURL string.".into());
                            }
                            char::from_u32(number)
                                .ok_or("Invalid Unicode escape in cURL string.")?
                        }
                        _ => return Err(format!("Unsupported cURL string escape: \\{next}")),
                    });
                    continue;
                }
                if next != '\n' {
                    active = true;
                    if quote == Some('"') && !"$`\"\\".contains(next) {
                        word.push('\\');
                    }
                    word.push(next);
                }
            }
            (None, '\'' | '"') => {
                quote = Some(c);
                active = true;
            }
            (None, ';' | '|' | '&' | '<' | '>') => {
                return Err("Paste one cURL command without shell operators.".into());
            }
            (None, '$') if chars.peek() == Some(&'\'') => {
                chars.next();
                quote = Some('\0');
                active = true;
            }
            (None, '$' | '`') | (Some('"'), '$' | '`') => {
                return Err(
                    "Shell expansion is not executed. Use literal values or {{variables}}.".into(),
                );
            }
            (None, c) if c.is_whitespace() => {
                if active {
                    words.push(std::mem::take(&mut word));
                    active = false;
                }
            }
            _ => {
                word.push(c);
                active = true;
            }
        }
    }
    if quote.is_some() {
        return Err("A quoted value is missing its closing quote.".into());
    }
    if active {
        words.push(word);
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_quotes_headers_auth_json_and_continuations() {
        let r = parse("curl -XPOST 'https://example.com/{{path}}?a=1' \\\n-H 'Content-Type: application/json' -H 'X-Test: a:b' --data-raw '{\"name\":\"O'\\''Brien\"}' -u 'user:pass:word'").unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.body, "{\"name\":\"O'Brien\"}");
        assert_eq!(r.auth.password, "pass:word");
        assert_eq!(r.params[0].key, "a");
        assert_eq!(r.body_kind, BodyKind::Json);
    }
    #[test]
    fn preserves_literal_shell_text_and_rejects_execution_or_unsupported_flags() {
        let r = parse("curl 'https://example.com' --data-raw '$(touch /tmp/nope); @file'").unwrap();
        assert!(r.body.contains("$(touch"));
        for command in [
            "curl https://example.com | sh",
            "curl https://example.com -d @file",
            "curl https://example.com -k",
            "curl https://a.test https://b.test",
            "curl \"$HOME\"",
            "curl 'broken",
        ] {
            assert!(parse(command).is_err(), "{command}");
        }
    }
    #[test]
    fn get_encoded_data_and_empty_body() {
        let r = parse("curl -G https://example.com/path#anchor --data-urlencode 'q=two words'")
            .unwrap();
        assert_eq!(r.method, "GET");
        assert!(r.url.contains("q=two+words#anchor"));
        assert_eq!(r.body_kind, BodyKind::None);
        let r = parse("curl https://example.com -d ''").unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.body_kind, BodyKind::Text);
    }
    #[test]
    fn browser_ansi_quotes_and_unicode_flags_are_safe() {
        let request =
            parse("curl 'https://example.com' --data-raw $'first\\nlast\\u0021'").unwrap();
        assert_eq!(request.body, "first\nlast!");
        assert!(parse("curl https://example.com -é").is_err());
        assert!(parse("curl https://example.com --data-raw $'\\x00'").is_err());
    }
    #[test]
    fn exported_commands_round_trip() {
        let client = crate::model::http_client().unwrap();
        let r = Request {
            url: "https://example.com/a?a=1".into(),
            method: "POST".into(),
            body_kind: BodyKind::Json,
            body: r#"{"text":"it's $literal"}"#.into(),
            ..Request::default()
        };
        let parsed = parse(&r.to_curl(&client).unwrap()).unwrap();
        assert_eq!(parsed.body, r.body);
        assert_eq!(parsed.prepared_url().unwrap(), r.prepared_url().unwrap());
    }
}
