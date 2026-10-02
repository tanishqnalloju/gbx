//! JSON trailer extraction for LLM-managed memory/context.
//!
//! Assistant replies may end with a JSON object carrying `memory` and/or `context`
//! string fields. The trailer is stripped from user-visible output and merged into
//! in-memory session state (trailer-only; not persisted to `.gbx/sessions/`).

use serde_json::Value;

/// Fields present in a trailer. `None` = key omitted (leave prior value).
/// `Some("")` clears; `Some(non_empty)` replaces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrailerUpdate {
    pub memory: Option<String>,
    pub context: Option<String>,
}

impl TrailerUpdate {
    pub fn is_empty(&self) -> bool {
        self.memory.is_none() && self.context.is_none()
    }
}

/// Result of stripping a trailing memory/context JSON object from assistant text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedTrailer {
    /// User-visible prose with the trailer removed (trailing whitespace trimmed).
    pub prose: String,
    pub update: TrailerUpdate,
}

/// Parse + strip a trailing `{memory, context}` JSON object from `text`.
///
/// Accepts:
/// - Standard JSON: `{"memory":"…","context":"…"}`
/// - Unquoted keys (LLM/JS style): `{memory:"…", context:"…"}`
/// - Optional markdown code fence around the JSON (` ```json … ``` `)
/// - Trailing whitespace / newlines
///
/// Picks the **last** object at the end of the string that contains at least one
/// of the keys `memory` / `context` with a string value.
pub fn extract_trailer(text: &str) -> ExtractedTrailer {
    let trimmed = text.trim_end();
    if trimmed.is_empty() {
        return ExtractedTrailer {
            prose: String::new(),
            update: TrailerUpdate::default(),
        };
    }

    if let Some((before, update)) = try_extract_fenced(trimmed) {
        return ExtractedTrailer {
            prose: before.trim_end().to_string(),
            update,
        };
    }

    if let Some((before, update)) = try_extract_bare(trimmed) {
        return ExtractedTrailer {
            prose: before.trim_end().to_string(),
            update,
        };
    }

    ExtractedTrailer {
        prose: trimmed.to_string(),
        update: TrailerUpdate::default(),
    }
}

fn try_extract_fenced(text: &str) -> Option<(String, TrailerUpdate)> {
    // Match trailing ```[lang]\n...\n```
    let close = text.rfind("```")?;
    let after_close = text[close + 3..].trim();
    if !after_close.is_empty() {
        return None;
    }
    let before_close = &text[..close];
    let open = before_close.rfind("```")?;
    let mut inner = &before_close[open + 3..];
    // Optional language tag on first line
    if let Some(nl) = inner.find('\n') {
        let first = inner[..nl].trim();
        if first.is_empty()
            || first
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            inner = &inner[nl + 1..];
        }
    }
    let inner = inner.trim();
    let update = parse_trailer_object(inner)?;
    let before = text[..open].to_string();
    Some((before, update))
}

fn try_extract_bare(text: &str) -> Option<(String, TrailerUpdate)> {
    let bytes = text.as_bytes();
    let mut i = bytes.len();
    while i > 0 {
        i -= 1;
        if bytes[i] != b'{' {
            continue;
        }
        // Candidate must be a suffix (only trailing whitespace after the object —
        // already trim_end'd). Try parse from this `{` to end.
        let candidate = &text[i..];
        if let Some(update) = parse_trailer_object(candidate) {
            let before = text[..i].to_string();
            return Some((before, update));
        }
    }
    None
}

fn parse_trailer_object(s: &str) -> Option<TrailerUpdate> {
    let s = s.trim();
    if !s.starts_with('{') || !s.ends_with('}') {
        return None;
    }
    let value = parse_lenient_object(s)?;
    let obj = value.as_object()?;

    let mut update = TrailerUpdate::default();
    let mut saw = false;

    if let Some(v) = obj.get("memory") {
        if let Some(st) = v.as_str() {
            update.memory = Some(st.to_string());
            saw = true;
        } else if v.is_null() {
            update.memory = Some(String::new());
            saw = true;
        } else {
            return None;
        }
    }
    if let Some(v) = obj.get("context") {
        if let Some(st) = v.as_str() {
            update.context = Some(st.to_string());
            saw = true;
        } else if v.is_null() {
            update.context = Some(String::new());
            saw = true;
        } else {
            return None;
        }
    }

    if !saw {
        return None;
    }
    Some(update)
}

/// Parse JSON object, tolerating unquoted identifier keys and single-quoted strings.
fn parse_lenient_object(s: &str) -> Option<Value> {
    if let Ok(v) = serde_json::from_str::<Value>(s) {
        if v.is_object() {
            return Some(v);
        }
        return None;
    }
    let normalized = normalize_js_object_literal(s);
    let v: Value = serde_json::from_str(&normalized).ok()?;
    if v.is_object() {
        Some(v)
    } else {
        None
    }
}

/// Normalize a JS-ish object literal toward JSON: quote bare keys, double-quote strings.
fn normalize_js_object_literal(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 16);
    let mut i = 0;
    let mut in_string = false;
    let mut string_delim = '"';
    let mut escape = false;

    while i < chars.len() {
        let c = chars[i];

        if in_string {
            if escape {
                out.push(c);
                escape = false;
                i += 1;
                continue;
            }
            if c == '\\' {
                out.push(c);
                escape = true;
                i += 1;
                continue;
            }
            if c == string_delim {
                out.push('"');
                in_string = false;
                i += 1;
                continue;
            }
            // Escape raw double quotes when original string used single quotes.
            if c == '"' && string_delim == '\'' {
                out.push('\\');
                out.push('"');
                i += 1;
                continue;
            }
            out.push(c);
            i += 1;
            continue;
        }

        if c == '"' || c == '\'' {
            in_string = true;
            string_delim = c;
            out.push('"');
            i += 1;
            continue;
        }

        // Bare key: identifier followed by optional whitespace and `:`
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && chars[j] == ':' {
                out.push('"');
                for ch in &chars[start..i] {
                    out.push(*ch);
                }
                out.push('"');
                continue;
            }
            for ch in &chars[start..i] {
                out.push(*ch);
            }
            continue;
        }

        out.push(c);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_json_trailer() {
        let text = "Hello world.\n{\"memory\":\"m1\",\"context\":\"c1\"}";
        let ex = extract_trailer(text);
        assert_eq!(ex.prose, "Hello world.");
        assert_eq!(ex.update.memory.as_deref(), Some("m1"));
        assert_eq!(ex.update.context.as_deref(), Some("c1"));
    }

    #[test]
    fn unquoted_keys() {
        let text = "Prose\n{memory:\"keep\", context:\"ctx\"}\n";
        let ex = extract_trailer(text);
        assert_eq!(ex.prose, "Prose");
        assert_eq!(ex.update.memory.as_deref(), Some("keep"));
        assert_eq!(ex.update.context.as_deref(), Some("ctx"));
    }

    #[test]
    fn fenced_json() {
        let text = "Answer here.\n\n```json\n{\"memory\":\"fenced\",\"context\":\"\"}\n```\n";
        let ex = extract_trailer(text);
        assert_eq!(ex.prose, "Answer here.");
        assert_eq!(ex.update.memory.as_deref(), Some("fenced"));
        assert_eq!(ex.update.context.as_deref(), Some(""));
    }

    #[test]
    fn memory_only_omits_context() {
        let text = "Hi\n{\"memory\":\"only\"}";
        let ex = extract_trailer(text);
        assert_eq!(ex.prose, "Hi");
        assert_eq!(ex.update.memory.as_deref(), Some("only"));
        assert!(ex.update.context.is_none());
    }

    #[test]
    fn no_trailer_leaves_text() {
        let text = "Just prose with {not: json} inside.";
        let ex = extract_trailer(text);
        assert_eq!(ex.prose, text);
        assert!(ex.update.is_empty());
    }

    #[test]
    fn last_object_wins() {
        let text = "See {\"memory\":\"old\"} mid.\n{\"memory\":\"new\",\"context\":\"c\"}";
        let ex = extract_trailer(text);
        assert!(ex.prose.contains("old"));
        assert_eq!(ex.update.memory.as_deref(), Some("new"));
        assert_eq!(ex.update.context.as_deref(), Some("c"));
    }

    #[test]
    fn trailing_whitespace_tolerated() {
        let text = "Ok\n{\"context\":\"x\"}  \n\n";
        let ex = extract_trailer(text);
        assert_eq!(ex.prose, "Ok");
        assert_eq!(ex.update.context.as_deref(), Some("x"));
        assert!(ex.update.memory.is_none());
    }

    #[test]
    fn single_quoted_values() {
        let text = "Yep\n{memory: 'single', context: 'q'}";
        let ex = extract_trailer(text);
        assert_eq!(ex.prose, "Yep");
        assert_eq!(ex.update.memory.as_deref(), Some("single"));
        assert_eq!(ex.update.context.as_deref(), Some("q"));
    }
}
