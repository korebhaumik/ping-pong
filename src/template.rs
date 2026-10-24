use crate::model::Pair;
use std::collections::{HashMap, HashSet};

pub fn validate(rows: &[Pair]) -> Result<(), String> {
    let mut keys = HashSet::new();
    for (index, row) in rows.iter().enumerate().filter(|(_, row)| row.enabled) {
        let key = row.key.trim();
        if key.is_empty() && row.value.is_empty() {
            continue;
        }
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
        {
            return Err(format!(
                "Row {} needs a name using letters, numbers, dots, dashes, or underscores.",
                index + 1
            ));
        }
        if !keys.insert(key) {
            return Err(format!(
                "The variable \"{key}\" appears more than once in this scope."
            ));
        }
    }
    Ok(())
}

pub fn render(input: &str, values: &HashMap<String, String>) -> Result<String, String> {
    expand(input, values, &mut Vec::new())
}

fn expand(
    input: &str,
    values: &HashMap<String, String>,
    stack: &mut Vec<String>,
) -> Result<String, String> {
    let mut result = String::new();
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        result.push_str(&rest[..start]);
        let token = &rest[start + 2..];
        let Some(end) = token.find("}}") else {
            return Err("A variable reference is missing its closing }}.".into());
        };
        let name = token[..end].trim();
        if stack.len() >= 16 || stack.iter().any(|key| key == name) {
            return Err(format!(
                "The variable \"{name}\" contains a circular or overly deep reference."
            ));
        }
        let value = values.get(name).ok_or_else(|| {
            format!("Variable \"{name}\" is not defined. Open Variables to add it.")
        })?;
        stack.push(name.into());
        let value = expand(value, values, stack)?;
        stack.pop();
        if result.len().saturating_add(value.len()) > 4 * 1024 * 1024 {
            return Err("Expanded variables exceed the 4 MB limit.".into());
        }
        result.push_str(&value);
        rest = &token[end + 2..];
    }
    result.push_str(rest);
    Ok(result)
}

pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
