//! Lossless JSON formatting and a cached, foldable response document.
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fmt,
    ops::Range,
};

const MAX_PREVIEW_LINE_BYTES: usize = 16_384;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    String,
    Number,
    Literal,
    Template,
    Open,
    Close,
    Colon,
    Comma,
    Space,
    Invalid,
}

#[derive(Debug)]
pub struct Token {
    pub range: Range<usize>,
    pub kind: Kind,
}

/// Token boundaries are always UTF-8 boundaries, including while the user types invalid JSON.
pub fn tokens(code: &str) -> Vec<Token> {
    let bytes = code.as_bytes();
    let mut result = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let kind = match bytes[i] {
            b'"' => {
                i += 1;
                while i < bytes.len() {
                    let ch = code[i..].chars().next().unwrap();
                    i += ch.len_utf8();
                    if ch == '\\' {
                        if let Some(escaped) = code[i..].chars().next() {
                            i += escaped.len_utf8();
                        }
                    } else if ch == '"' {
                        break;
                    }
                }
                Kind::String
            }
            b'{' if bytes.get(i + 1) == Some(&b'{') => {
                i += 2;
                if let Some(end) = code[i..].find("}}") {
                    i += end + 2;
                }
                Kind::Template
            }
            b'{' | b'[' => {
                i += 1;
                Kind::Open
            }
            b'}' | b']' => {
                i += 1;
                Kind::Close
            }
            b':' => {
                i += 1;
                Kind::Colon
            }
            b',' => {
                i += 1;
                Kind::Comma
            }
            b'-' | b'0'..=b'9' => {
                i += 1;
                while i < bytes.len()
                    && matches!(bytes[i], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
                {
                    i += 1;
                }
                Kind::Number
            }
            b't' | b'f' | b'n' => {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                if matches!(&code[start..i], "true" | "false" | "null") {
                    Kind::Literal
                } else {
                    Kind::Invalid
                }
            }
            b' ' | b'\t' | b'\r' | b'\n' => {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                Kind::Space
            }
            _ => {
                i += code[i..].chars().next().unwrap().len_utf8();
                Kind::Invalid
            }
        };
        result.push(Token {
            range: start..i,
            kind,
        });
    }
    result
}

pub fn validate(code: &str, allow_templates: bool) -> Result<(), JsonError> {
    let mut skeleton;
    let input = if allow_templates && code.contains("{{") {
        skeleton = code.to_owned();
        // Reverse replacement keeps token offsets stable. Inside-string templates remain strings.
        for token in tokens(code)
            .into_iter()
            .rev()
            .filter(|t| t.kind == Kind::Template)
        {
            let original = &code[token.range.clone()];
            if original.ends_with("}}") && !original[2..original.len() - 2].trim().is_empty() {
                // Pad with whitespace so subsequent diagnostic columns and lines remain useful.
                let mut replacement = "null".to_owned();
                replacement.extend(
                    original.as_bytes()[4..]
                        .iter()
                        .map(|b| if *b == b'\n' { '\n' } else { ' ' }),
                );
                skeleton.replace_range(token.range, &replacement);
            }
        }
        &skeleton
    } else {
        code
    };
    serde_json::from_str::<serde::de::IgnoredAny>(input)
        .map(|_| ())
        .map_err(|error| {
            let message = error.to_string();
            JsonError {
                line: error.line(),
                column: error.column(),
                message: message
                    .split(" at line ")
                    .next()
                    .unwrap_or(&message)
                    .to_owned(),
            }
        })
}

/// Retain literal spelling, field order, duplicate fields and arbitrary-precision numbers.
pub fn format(code: &str, allow_templates: bool) -> Result<String, JsonError> {
    validate(code, allow_templates)?;
    let tokens: Vec<_> = tokens(code)
        .into_iter()
        .filter(|t| t.kind != Kind::Space)
        .collect();
    let mut out = String::with_capacity(code.len());
    let mut depth: usize = 0;
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', depth * 2));
    };
    for (index, token) in tokens.iter().enumerate() {
        let value = &code[token.range.clone()];
        match token.kind {
            Kind::Open => {
                out.push_str(value);
                depth += 1;
                if depth > 256 {
                    return Err(JsonError {
                        line: 1,
                        column: token.range.start + 1,
                        message: "Formatting supports up to 256 nested levels".into(),
                    });
                }
                if tokens.get(index + 1).is_some_and(|t| t.kind != Kind::Close) {
                    newline(&mut out, depth);
                }
            }
            Kind::Close => {
                depth = depth.saturating_sub(1);
                if index > 0 && tokens[index - 1].kind != Kind::Open {
                    newline(&mut out, depth);
                }
                out.push_str(value);
            }
            Kind::Comma => {
                out.push(',');
                newline(&mut out, depth);
            }
            Kind::Colon => out.push_str(": "),
            _ => out.push_str(value),
        }
        if out.len() > 8 * 1024 * 1024 {
            return Err(JsonError {
                line: 1,
                column: 1,
                message: "Formatted preview exceeds 8 MB; use Raw to inspect this body".into(),
            });
        }
    }
    Ok(out)
}

#[derive(Default)]
pub struct CodeDocument {
    text: String,
    json: bool,
    lines: Vec<Range<usize>>,
    folds: BTreeMap<usize, usize>,
    collapsed: BTreeSet<usize>,
    pub visible: Vec<usize>,
    pub revision: u64,
}

impl CodeDocument {
    pub fn update(&mut self, text: &str, json: bool) {
        if self.text == text && self.json == json {
            return;
        }
        self.text = text.to_owned();
        self.json = json;
        self.lines.clear();
        self.folds.clear();
        self.collapsed.clear();
        let mut start = 0;
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                self.lines.push(start..i);
                start = i + 1;
            }
        }
        self.lines.push(start..text.len());
        if json {
            let mut stack = Vec::new();
            for token in tokens(text) {
                if token.kind == Kind::Open {
                    stack.push(token.range.start);
                }
                if token.kind == Kind::Close
                    && let Some(open) = stack.pop()
                {
                    let first = self
                        .lines
                        .partition_point(|r| r.start <= open)
                        .saturating_sub(1);
                    let last = self
                        .lines
                        .partition_point(|r| r.start <= token.range.start)
                        .saturating_sub(1);
                    if last > first {
                        self.folds.insert(first, last);
                    }
                }
            }
        }
        self.rebuild_visible();
    }

    pub fn is_json(&self) -> bool {
        self.json
    }
    pub fn fold_end(&self, line: usize) -> Option<usize> {
        self.folds.get(&line).copied()
    }
    pub fn is_collapsed(&self, line: usize) -> bool {
        self.collapsed.contains(&line)
    }
    pub fn toggle(&mut self, line: usize) {
        if self.folds.contains_key(&line) {
            if !self.collapsed.remove(&line) {
                self.collapsed.insert(line);
            }
            self.rebuild_visible();
        }
    }
    pub fn collapse_all(&mut self) {
        self.collapsed = self.folds.keys().copied().collect();
        self.rebuild_visible();
    }
    pub fn expand_all(&mut self) {
        self.collapsed.clear();
        self.rebuild_visible();
    }
    fn rebuild_visible(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.visible.clear();
        let mut i = 0;
        while i < self.lines.len() {
            self.visible.push(i);
            i = if self.is_collapsed(i) {
                self.folds[&i] + 1
            } else {
                i + 1
            };
        }
    }
    pub fn line(&self, index: usize) -> &str {
        self.text[self.lines[index].clone()].trim_end_matches('\r')
    }
    pub fn display_line(&self, index: usize) -> Cow<'_, str> {
        if self.is_collapsed(index) {
            Cow::Owned(format!(
                "{} … {}",
                self.line(index),
                self.line(self.folds[&index]).trim_start()
            ))
        } else {
            Cow::Borrowed(self.line(index))
        }
    }

    /// Limit rendering work without changing the source used by Copy or Raw.
    pub fn preview_line(&self, index: usize) -> Cow<'_, str> {
        let value = self.display_line(index);
        if value.len() <= MAX_PREVIEW_LINE_BYTES {
            return value;
        }
        let mut end = MAX_PREVIEW_LINE_BYTES;
        while !value.is_char_boundary(end) {
            end -= 1;
        }
        Cow::Owned(format!(
            "{} … [line preview clipped; copy for full content]",
            &value[..end]
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_borrows_short_lines_and_clips_utf8_without_changing_source() {
        let source = format!("short\n{}é🏓end", "x".repeat(MAX_PREVIEW_LINE_BYTES - 1));
        let mut document = CodeDocument::default();
        document.update(&source, false);
        assert!(matches!(document.preview_line(0), Cow::Borrowed("short")));
        let preview = document.preview_line(1);
        assert!(preview.starts_with(&"x".repeat(MAX_PREVIEW_LINE_BYTES - 1)));
        assert!(preview.ends_with(" … [line preview clipped; copy for full content]"));
        assert!(!preview.contains('�'));
        assert!(document.line(1).ends_with("é🏓end"));

        document.update("{\n  \"items\": [\n    1\n  ]\n}", true);
        document.toggle(1);
        assert_eq!(document.preview_line(1), "  \"items\": [ … ]");
        document.expand_all();
        assert!(matches!(document.preview_line(1), Cow::Borrowed(_)));
    }
    #[test]
    fn formatting_preserves_order_duplicate_members_and_numeric_literals() {
        let input = r#"{"z":123456789012345678901234567890,"a":1e400,"z":-0.00e+02,"s":"\u0061","empty":[]}"#;
        let pretty = format(input, false).unwrap();
        assert_eq!(
            pretty,
            "{\n  \"z\": 123456789012345678901234567890,\n  \"a\": 1e400,\n  \"z\": -0.00e+02,\n  \"s\": \"\\u0061\",\n  \"empty\": []\n}"
        );
        assert_eq!(format(&pretty, false).unwrap(), pretty);
    }
    #[test]
    fn templates_format_before_resolution_and_errors_have_locations() {
        let input = r#"{"limit":{{limit}},"token":"{{token}}","enabled":true}"#;
        assert!(validate(input, false).is_err());
        assert!(
            format(input, true)
                .unwrap()
                .contains("\"limit\": {{limit}}")
        );
        let error = validate("{\n  \"bad\": true,\n}", false).unwrap_err();
        assert_eq!(error.line, 3);
        assert_eq!(error.column, 1);
        assert!(!error.message.is_empty());
        assert!(validate(r#"{"x": {{}}}"#, true).is_err());
    }
    #[test]
    fn unicode_and_incomplete_escapes_always_have_safe_token_boundaries() {
        for input in [
            r#"{"日本語":"é🌿", "x":"\é"}"#,
            "\"\\",
            "\"\\🌿",
            "ñ",
            "{{é}}",
        ] {
            for token in tokens(input) {
                assert!(input.get(token.range).is_some());
            }
        }
    }
    #[test]
    fn nested_folding_ignores_braces_in_strings_and_restores_lines() {
        let mut doc = CodeDocument::default();
        let input = "{\n  \"items\": [\n    {\n      \"text\": \"} [ \\\"\"\n    }\n  ]\n}";
        doc.update(input, true);
        assert_eq!(doc.fold_end(0), Some(6));
        assert_eq!(doc.fold_end(1), Some(5));
        doc.toggle(1);
        assert_eq!(doc.visible, vec![0, 1, 6]);
        assert!(doc.display_line(1).contains("[ … ]"));
        doc.collapse_all();
        assert_eq!(doc.visible, vec![0]);
        doc.expand_all();
        assert_eq!(doc.visible.len(), 7);
        assert_eq!(doc.text, input);
    }
}
