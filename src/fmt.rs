//! Conservative Pawift source formatter.
//!
//! Normalizes line endings and trailing whitespace, indents code by brace
//! nesting with two spaces, and leaves multi-line string literals, raw string
//! literals, and block-comment interiors untouched.

const INDENT: &str = "  ";

pub fn format_source(src: &str) -> String {
    if src.is_empty() {
        return String::new();
    }
    let normalized = src.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len() + 16);
    let mut depth: i32 = 0;
    let mut in_block_comment = false;
    let mut in_triple = false;
    let mut in_pas_block = false;
    let mut raw_close_hashes: Option<usize> = None;

    // Drop the trailing empty element produced by a final newline; we add the
    // final newline back once at the end.
    let mut lines: Vec<&str> = normalized.split('\n').collect();
    if normalized.ends_with('\n') {
        lines.pop();
    }

    for line in lines {
        if let Some(hashes) = raw_close_hashes {
            out.push_str(line);
            out.push('\n');
            let close: String = format!("\"{}", "#".repeat(hashes));
            if line.contains(&close) {
                raw_close_hashes = None;
                // Fall back to normal formatting on later lines; the closing
                // line itself is preserved verbatim to keep string bytes.
            }
            continue;
        }
        if in_triple {
            out.push_str(line);
            out.push('\n');
            if line.matches("\"\"\"").count() % 2 == 1 {
                in_triple = false;
            }
            continue;
        }
        if in_block_comment {
            out.push_str(line.trim_end());
            out.push('\n');
            if line.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        if in_pas_block {
            let trimmed = line.trim();
            if trimmed.starts_with('}') {
                let indent = INDENT.repeat(depth.max(0) as usize);
                out.push_str(&indent);
                out.push_str(trimmed);
                out.push('\n');
                in_pas_block = false;
            } else {
                out.push_str(line.trim_end());
                out.push('\n');
            }
            continue;
        }

        let trimmed_end = line.trim_end();
        // Multi-line raw string literal opener: one or more '#' followed by '"'
        // outside of ordinary strings/comments, with no closer on this line.
        if let Some((hashes, after_open)) = find_raw_open(trimmed_end) {
            let close: String = format!("\"{}", "#".repeat(hashes));
            if !trimmed_end[after_open..].contains(&close) {
                let indent = INDENT.repeat(depth.max(0) as usize);
                let content = trimmed_end.trim_start();
                out.push_str(&indent);
                out.push_str(content);
                out.push('\n');
                raw_close_hashes = Some(hashes);
                continue;
            }
        }
        let triple_count = count_triple_quotes(trimmed_end);
        if triple_count > 0 {
            // Preserve the literal-bearing line verbatim (only normalize line
            // endings) so string bytes and indentation remain intact.
            out.push_str(line);
            out.push('\n');
            if triple_count % 2 == 1 {
                in_triple = true;
            }
            continue;
        }

        let trimmed = trimmed_end.trim();
        if trimmed.is_empty() {
            out.push('\n');
            continue;
        }

        let leading_closes = leading_close_delims(trimmed);
        let indent_level = (depth - leading_closes).max(0) as usize;
        let indent = INDENT.repeat(indent_level);
        out.push_str(&indent);
        out.push_str(trimmed);
        out.push('\n');

        if is_pas_block_opener(trimmed) {
            in_pas_block = true;
            continue;
        }
        let (opens, closes, comment_open) = scan_nesting(trimmed);
        depth = (depth + opens - closes).max(0);
        if comment_open {
            in_block_comment = true;
        }
    }

    // Trim trailing blank lines and guarantee a single final newline.
    while out.ends_with("\n\n") {
        out.pop();
    }
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn is_pas_block_opener(trimmed: &str) -> bool {
    let is_pas = trimmed == "@pas"
        || trimmed.starts_with("@pas ")
        || trimmed.starts_with("@pas{")
        || trimmed.starts_with("@pas\t");
    if !is_pas {
        return false;
    }
    let opens = trimmed.matches('{').count();
    let closes = trimmed.matches('}').count();
    opens > closes
}

fn leading_close_delims(trimmed: &str) -> i32 {
    let mut count = 0i32;
    for ch in trimmed.chars() {
        if matches!(ch, '}' | ']' | ')') {
            count += 1;
        } else {
            break;
        }
    }
    count
}

/// Scan a single code line (already stripped of leading/trailing spaces) for
/// nestable delimiters outside strings and comments. Returns
/// `(opens, closes, opens_block_comment)`.
fn scan_nesting(line: &str) -> (i32, i32, bool) {
    let mut opens = 0i32;
    let mut closes = 0i32;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut in_string = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => {
                in_string = true;
                i += 1;
            }
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'/' => {
                break;
            }
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'*' => {
                if let Some(rel) = line[i + 2..].find("*/") {
                    i = i + 2 + rel + 2;
                    continue;
                }
                return (opens, closes, true);
            }
            b'#' => {
                let start = i;
                while i < bytes.len() && bytes[i] == b'#' {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'"' {
                    let hashes = i - start;
                    i += 1;
                    let close = format!("\"{}", "#".repeat(hashes));
                    if let Some(rel) = line[i..].find(&close) {
                        i += rel + close.len();
                    } else {
                        break;
                    }
                }
            }
            b'{' | b'[' | b'(' => {
                opens += 1;
                i += 1;
            }
            b'}' | b']' | b')' => {
                closes += 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    (opens, closes, false)
}

fn count_triple_quotes(line: &str) -> usize {
    // Only count occurrences outside // comments; this is conservative.
    let code = line.split("//").next().unwrap_or(line);
    code.matches("\"\"\"").count()
}

fn find_raw_open(line: &str) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut in_string = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_string = true;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            break;
        }
        if b == b'#' {
            let start = i;
            while i < bytes.len() && bytes[i] == b'#' {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'"' {
                return Some((i - start, i + 1));
            }
        } else {
            i += 1;
        }
    }
    None
}
