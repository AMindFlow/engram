use crate::Result;

pub const ALLOWED_KINDS: &[&str] = &[
    "core",
    "taste",
    "capability",
    "craft",
    "project",
    "note",
    "atom",
    "draft",
    "brief",
];
pub const ALLOWED_CATEGORIES: &[&str] = &["feedback", "taste", "pitfall", "env", "decision"];
pub const ALLOWED_AUTHORITIES: &[&str] = &["user-confirmed", "agent-inferred"];
pub const ALLOWED_STATUSES: &[&str] = &[
    "active",
    "paused",
    "archived",
    "superseded",
    "pending-review",
    "accepted",
    "draft",
];
pub const ALLOWED_PROJECT_TYPES: &[&str] = &["repo", "infra"];

const KNOWN_KEYS: &[&str] = &[
    "id",
    "kind",
    "category",
    "authority",
    "scope",
    "summary",
    "read_when",
    "facets",
    "status",
    "doc_language",
    "created",
    "updated",
    "source",
    "type",
    "match",
    "requires_cap",
    "applies",
    "constraints",
    "requires_local",
    "visual_ref",
    "incorporates",
    "supersedes",
    "promoted_to",
    "tags",
];

const LIST_KEYS: &[&str] = &[
    "read_when",
    "facets",
    "match",
    "requires_cap",
    "applies",
    "constraints",
    "incorporates",
    "supersedes",
    "tags",
];

#[derive(Debug, Clone, Default)]
pub struct DocMeta {
    pub id: Option<String>,
    pub kind: Option<String>,
    pub category: Option<String>,
    pub authority: Option<String>,
    pub scope: Option<String>,
    pub summary: Option<String>,
    pub read_when: Vec<String>,
    pub facets: Vec<String>,
    pub status: Option<String>,
    pub doc_language: Option<String>,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub source: Option<String>,
    pub doc_type: Option<String>,
    pub match_rules: Vec<String>,
    pub requires_cap: Vec<String>,
    pub applies: Vec<String>,
    pub constraints: Vec<String>,
    pub requires_local: bool,
    pub visual_ref: Option<String>,
    pub incorporates: Vec<String>,
    pub supersedes: Vec<String>,
    pub promoted_to: Option<String>,
    pub tags: Vec<String>,
    pub raw_keys: Vec<String>,
    pub unknown_keys: Vec<String>,
}

impl DocMeta {
    pub fn is_inactive(&self) -> bool {
        matches!(self.status.as_deref(), Some("superseded" | "archived"))
    }
}

pub fn parse(content: &str, max_lines: usize) -> Result<(DocMeta, usize)> {
    let lines: Vec<&str> = content.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    if lines.first().copied() != Some("---") {
        return Err("line 1: missing YAML frontmatter opening '---'".into());
    }
    let Some(end_idx) = (1..lines.len()).find(|&i| lines[i] == "---") else {
        return Err("line 1: unclosed YAML frontmatter (missing closing '---')".into());
    };
    let header_lines = end_idx + 1;
    if header_lines > max_lines {
        return Err(format!(
            "line {header_lines}: frontmatter exceeds {max_lines}-line limit"
        ));
    }

    let mut meta = DocMeta::default();
    let mut current_list_key: Option<String> = None;

    for (idx, line) in lines.iter().enumerate().take(end_idx).skip(1) {
        let line_no = idx + 1;
        if line.trim().is_empty() {
            continue;
        }
        if line
            .chars()
            .take_while(|c| c.is_whitespace())
            .any(|c| c == '\t')
        {
            return Err(format!(
                "line {line_no}: tab indentation is forbidden in YAML frontmatter"
            ));
        }

        let is_list_entry = current_list_key.is_some()
            && line.trim_start_matches(' ').starts_with('-')
            && {
                let after = &line.trim_start_matches(' ')[1..];
                after.is_empty() || after.starts_with(char::is_whitespace)
            };

        let is_top_level_key = !line.starts_with(' ') && !is_list_entry;
        if is_top_level_key {
            let (key, raw_rest) = parse_key_line(line)
                .ok_or_else(|| format!("line {line_no}: malformed YAML frontmatter line"))?;
            let rest = strip_unquoted_comment(raw_rest);
            if meta.raw_keys.iter().any(|k| k == key) {
                return Err(format!("line {line_no}: duplicate frontmatter key '{key}'"));
            }
            meta.raw_keys.push(key.to_string());
            if !KNOWN_KEYS.contains(&key) {
                meta.unknown_keys.push(key.to_string());
            }

            if LIST_KEYS.contains(&key) {
                current_list_key = Some(key.to_string());
                if !rest.is_empty() {
                    if rest.starts_with('[') {
                        let items = parse_inline_list(rest)
                            .map_err(|e| format!("line {line_no}: invalid '{key}' list ({e})"))?;
                        set_list_field(&mut meta, key, items);
                    } else if is_block_scalar(rest) {
                        return Err(format!(
                            "line {line_no}: block scalars are forbidden for '{key}'"
                        ));
                    } else {
                        let val = unquote_yaml_scalar(rest)
                            .map_err(|e| format!("line {line_no}: invalid '{key}' value ({e})"))?;
                        if !val.is_empty() {
                            push_list_item(&mut meta, key, val);
                        }
                    }
                }
            } else {
                current_list_key = None;
                if is_block_scalar(rest) {
                    return Err(format!(
                        "line {line_no}: block scalars are forbidden for '{key}'"
                    ));
                }
                let val = if rest.is_empty() {
                    String::new()
                } else {
                    unquote_yaml_scalar(rest)
                        .map_err(|e| format!("line {line_no}: invalid '{key}' value ({e})"))?
                };
                if key == "requires_local" {
                    meta.requires_local = match val.as_str() {
                        "true" => true,
                        "false" | "" => false,
                        other => {
                            return Err(format!(
                                "line {line_no}: 'requires_local' must be true or false (got '{other}')"
                            ))
                        }
                    };
                } else {
                    set_scalar_field(&mut meta, key, val);
                }
            }
            continue;
        }

        if let Some(ref key) = current_list_key {
            let trimmed = line.trim_start_matches(' ');
            let Some(after) = trimmed.strip_prefix('-') else {
                return Err(format!(
                    "line {line_no}: expected list entry '- item' for '{key}'"
                ));
            };
            if !after.is_empty() && !after.starts_with(char::is_whitespace) {
                return Err(format!(
                    "line {line_no}: expected whitespace after '-' for '{key}'"
                ));
            }
            let raw_item = strip_unquoted_comment(after.trim());
            if raw_item.is_empty() || is_block_scalar(raw_item) {
                return Err(format!(
                    "line {line_no}: '{key}' list item must be a non-empty single-line scalar"
                ));
            }
            let val = unquote_yaml_scalar(raw_item)
                .map_err(|e| format!("line {line_no}: invalid '{key}' item ({e})"))?;
            if val.is_empty() {
                return Err(format!("line {line_no}: empty '{key}' list item"));
            }
            push_list_item(&mut meta, key, val);
        } else {
            return Err(format!(
                "line {line_no}: unexpected indented or multiline line in frontmatter"
            ));
        }
    }

    Ok((meta, header_lines))
}

fn set_scalar_field(meta: &mut DocMeta, key: &str, val: String) {
    let opt = if val.is_empty() { None } else { Some(val) };
    match key {
        "id" => meta.id = opt,
        "kind" => meta.kind = opt,
        "category" => meta.category = opt,
        "authority" => meta.authority = opt,
        "scope" => meta.scope = opt,
        "summary" => meta.summary = opt,
        "status" => meta.status = opt,
        "doc_language" => meta.doc_language = opt,
        "created" => meta.created = opt,
        "updated" => meta.updated = opt,
        "source" => meta.source = opt,
        "type" => meta.doc_type = opt,
        "visual_ref" => meta.visual_ref = opt,
        "promoted_to" => meta.promoted_to = opt,
        _ => {}
    }
}

fn set_list_field(meta: &mut DocMeta, key: &str, items: Vec<String>) {
    match key {
        "read_when" => meta.read_when = items,
        "facets" => meta.facets = items,
        "match" => meta.match_rules = items,
        "requires_cap" => meta.requires_cap = items,
        "applies" => meta.applies = items,
        "constraints" => meta.constraints = items,
        "incorporates" => meta.incorporates = items,
        "supersedes" => meta.supersedes = items,
        "tags" => meta.tags = items,
        _ => {}
    }
}

fn push_list_item(meta: &mut DocMeta, key: &str, item: String) {
    match key {
        "read_when" => meta.read_when.push(item),
        "facets" => meta.facets.push(item),
        "match" => meta.match_rules.push(item),
        "requires_cap" => meta.requires_cap.push(item),
        "applies" => meta.applies.push(item),
        "constraints" => meta.constraints.push(item),
        "incorporates" => meta.incorporates.push(item),
        "supersedes" => meta.supersedes.push(item),
        "tags" => meta.tags.push(item),
        _ => {}
    }
}

fn parse_key_line(line: &str) -> Option<(&str, &str)> {
    let colon = line.find(':')?;
    let key = &line[..colon];
    if key.is_empty()
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    let rest = &line[colon + 1..];
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some((key, rest.trim_start()))
    } else {
        None
    }
}

fn is_block_scalar(raw: &str) -> bool {
    let mut chars = raw.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if first != '|' && first != '>' {
        return false;
    }
    let rest = chars.as_str();
    let rest = rest
        .strip_prefix('+')
        .or_else(|| rest.strip_prefix('-'))
        .unwrap_or(rest);
    rest.is_empty() || rest.chars().all(|c| c.is_ascii_digit())
}

fn strip_unquoted_comment(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        if ch == b'\\' && in_double && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if ch == b'\'' && !in_double {
            if in_single && i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                i += 2;
                continue;
            }
            in_single = !in_single;
        } else if ch == b'"' && !in_single {
            in_double = !in_double;
        } else if ch == b'#' && !in_single && !in_double {
            if i == 0 || bytes[i - 1].is_ascii_whitespace() {
                return raw[..i].trim_end();
            }
        }
        i += 1;
    }
    raw.trim()
}

fn unquote_yaml_scalar(raw: &str) -> std::result::Result<String, &'static str> {
    let text = raw.trim();
    if text.is_empty() {
        return Ok(String::new());
    }
    if text.starts_with('"') {
        let mut out = String::new();
        let mut chars = text.chars();
        chars.next();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                let next = chars.next().ok_or("unclosed escape sequence")?;
                match next {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'u' => {
                        let mut hex = String::with_capacity(4);
                        for _ in 0..4 {
                            hex.push(chars.next().ok_or("truncated \\u escape")?);
                        }
                        let code = u32::from_str_radix(&hex, 16)
                            .map_err(|_| "invalid \\u hex escape")?;
                        let ch = char::from_u32(code).ok_or("invalid Unicode scalar in \\u escape")?;
                        out.push(ch);
                    }
                    _ => return Err("unsupported escape sequence in double-quoted scalar"),
                }
                continue;
            }
            if ch == '"' {
                if chars.next().is_some() {
                    return Err("unexpected trailing content after closing quote");
                }
                return Ok(out);
            }
            out.push(ch);
        }
        return Err("unclosed double quote");
    }
    if text.starts_with('\'') {
        let mut out = String::new();
        let mut chars = text.chars().peekable();
        chars.next();
        while let Some(ch) = chars.next() {
            if ch == '\'' {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                    out.push('\'');
                    continue;
                }
                if chars.next().is_some() {
                    return Err("unexpected trailing content after closing quote");
                }
                return Ok(out);
            }
            out.push(ch);
        }
        return Err("unclosed single quote");
    }
    Ok(text.to_string())
}

fn parse_inline_list(raw: &str) -> std::result::Result<Vec<String>, &'static str> {
    let text = raw.trim();
    if !(text.starts_with('[') && text.ends_with(']')) {
        return Err("expected [...] inline list");
    }
    let inner = text[1..text.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let mut buf = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && in_double {
            buf.push(ch);
            if let Some(next) = chars.next() {
                buf.push(next);
            }
            continue;
        }
        if ch == '\'' && !in_double {
            if in_single && chars.peek() == Some(&'\'') {
                buf.push(ch);
                buf.push(chars.next().unwrap());
                continue;
            }
            in_single = !in_single;
            buf.push(ch);
        } else if ch == '"' && !in_single {
            in_double = !in_double;
            buf.push(ch);
        } else if ch == ',' && !in_single && !in_double {
            let val = unquote_yaml_scalar(&buf)?;
            items.push(val);
            buf.clear();
        } else {
            buf.push(ch);
        }
    }
    if in_single || in_double {
        return Err("unclosed quote in inline list");
    }
    items.push(unquote_yaml_scalar(&buf)?);
    Ok(items)
}

pub fn quote_yaml_scalar(value: &str) -> String {
    let needs_quotes = value.is_empty()
        || value.starts_with(char::is_whitespace)
        || value.ends_with(char::is_whitespace)
        || matches!(value, "true" | "false" | "null" | "~" | "yes" | "no")
        || value.parse::<f64>().is_ok()
        || value.contains('#')
        || value.contains(':')
        || value.contains(',')
        || value.contains('\'')
        || value.contains('"')
        || value.contains('\\')
        || value.starts_with(['[', ']', '{', '}', ',', '&', '*', '!', '|', '>', '%', '@', '`', '-']);
    if !needs_quotes {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
