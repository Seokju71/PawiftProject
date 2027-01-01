//! Minimal Language Server Protocol (stdio) implementation for Pawift.
//!
//! Provides live diagnostics (via the real multi-unit typechecker), hover,
//! completion, go-to-definition, document symbols, and full-document
//! formatting. Uses only the Rust standard library and a small JSON codec,
//! matching the project's zero-dependency policy.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use pawift::multiunit;

// ---------------------------------------------------------------------------
// JSON subset
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

fn jstr(s: impl Into<String>) -> Json {
    Json::Str(s.into())
}
fn jnum(n: i64) -> Json {
    Json::Num(n as f64)
}
fn jbool(b: bool) -> Json {
    Json::Bool(b)
}

impl Json {
    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Num(n) => Some(*n as i64),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
    fn to_json_string(&self) -> String {
        let mut out = String::new();
        self.write_json(&mut out);
        out
    }
    fn write_json(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => {
                if n.fract() == 0.0 && n.is_finite() && n.abs() < 1e15 {
                    out.push_str(&format!("{}", *n as i64));
                } else {
                    out.push_str(&format!("{}", n));
                }
            }
            Json::Str(s) => {
                out.push('"');
                for ch in s.chars() {
                    match ch {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        '\r' => out.push_str("\\r"),
                        '\t' => out.push_str("\\t"),
                        c if (c as u32) < 0x20 => {
                            out.push_str(&format!("\\u{:04x}", c as u32));
                        }
                        c => out.push(c),
                    }
                }
                out.push('"');
            }
            Json::Arr(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_json(out);
                }
                out.push(']');
            }
            Json::Obj(items) => {
                out.push('{');
                for (i, (k, v)) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    jstr(k.clone()).write_json(out);
                    out.push(':');
                    v.write_json(out);
                }
                out.push('}');
            }
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }
    fn parse(mut self) -> Result<Json, String> {
        self.skip_ws();
        let v = self.parse_value()?;
        self.skip_ws();
        Ok(v)
    }
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }
    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return Err("unexpected eof".into());
        }
        match self.bytes[self.pos] {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(Json::Str),
            b't' => {
                self.expect_lit("true")?;
                Ok(Json::Bool(true))
            }
            b'f' => {
                self.expect_lit("false")?;
                Ok(Json::Bool(false))
            }
            b'n' => {
                self.expect_lit("null")?;
                Ok(Json::Null)
            }
            b'-' | b'0'..=b'9' => self.parse_number(),
            other => Err(format!("unexpected byte {}", other)),
        }
    }
    fn expect_lit(&mut self, lit: &str) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(lit.as_bytes()) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("expected {lit}"))
        }
    }
    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'-' | b'+' | b'0'..=b'9' | b'.' | b'e' | b'E' => self.pos += 1,
                _ => break,
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "bad number")?;
        let n: f64 = s.parse().map_err(|_| format!("bad number '{s}'"))?;
        Ok(Json::Num(n))
    }
    fn parse_string(&mut self) -> Result<String, String> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err("expected string".into());
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                if self.pos >= self.bytes.len() {
                    return Err("bad escape".into());
                }
                let esc = self.bytes[self.pos];
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.bytes.get(self.pos) == Some(&b'\\')
                                && self.bytes.get(self.pos + 1) == Some(&b'u')
                            {
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                let combined =
                                    0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                if let Some(ch) = char::from_u32(combined) {
                                    out.push(ch);
                                } else {
                                    out.push('\u{FFFD}');
                                }
                            } else {
                                out.push('\u{FFFD}');
                            }
                        } else if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        } else {
                            out.push('\u{FFFD}');
                        }
                    }
                    _ => return Err("unknown escape".into()),
                }
            } else {
                // Copy one UTF-8 scalar directly.
                let s = std::str::from_utf8(&self.bytes[self.pos..]).map_err(|_| "bad utf8")?;
                let ch = s.chars().next().ok_or("eof in string")?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("unterminated string".into())
    }
    fn parse_hex4(&mut self) -> Result<u32, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("short unicode escape".into());
        }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|_| "bad unicode escape")?;
        let v = u32::from_str_radix(s, 16).map_err(|_| "bad unicode escape")?;
        self.pos += 4;
        Ok(v)
    }
    fn parse_array(&mut self) -> Result<Json, String> {
        self.pos += 1; // [
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                _ => return Err("expected ',' or ']'".into()),
            }
        }
    }
    fn parse_object(&mut self) -> Result<Json, String> {
        self.pos += 1; // {
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Ok(Json::Obj(items));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return Err("expected ':'".into());
            }
            self.pos += 1;
            let val = self.parse_value()?;
            items.push((key, val));
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(items));
                }
                _ => return Err("expected ',' or '}'".into()),
            }
        }
    }
}

fn parse_json(s: &str) -> Result<Json, String> {
    JsonParser::new(s).parse()
}

// ---------------------------------------------------------------------------
// Framing and main loop
// ---------------------------------------------------------------------------

fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<String>> {
    let mut content_len: Option<usize> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            content_len = rest.trim().parse().ok();
        }
    }
    let Some(len) = content_len else {
        return Ok(None);
    };
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn write_message<W: Write>(out: &mut W, value: &Json) -> io::Result<()> {
    let body = value.to_json_string();
    write!(out, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    out.flush()
}

/// Run the LSP server over stdin/stdout. Returns the process exit code.
pub fn run(include_dirs: Vec<PathBuf>) -> i32 {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = io::BufWriter::new(stdout.lock());
    let mut server = Server {
        docs: HashMap::new(),
        include_dirs,
        shutdown: false,
    };
    loop {
        let msg = match read_message(&mut reader) {
            Ok(Some(m)) => m,
            Ok(None) => break,
            Err(_) => break,
        };
        let json = match parse_json(&msg) {
            Ok(j) => j,
            Err(_) => continue,
        };
        let method = json
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let id = json.get("id").cloned();
        let params = json.get("params").cloned().unwrap_or(Json::Null);
        if method == "exit" {
            return if server.shutdown { 0 } else { 1 };
        }
        let result = server.handle(&method, &params, &mut writer);
        if let Some(id) = id {
            let resp = match result {
                Ok(res) => Json::obj(vec![
                    ("jsonrpc", jstr("2.0")),
                    ("id", id),
                    ("result", res),
                ]),
                Err((code, message)) => Json::obj(vec![
                    ("jsonrpc", jstr("2.0")),
                    ("id", id),
                    (
                        "error",
                        Json::obj(vec![("code", jnum(code)), ("message", jstr(message))]),
                    ),
                ]),
            };
            if write_message(&mut writer, &resp).is_err() {
                break;
            }
        }
    }
    0
}

// ---------------------------------------------------------------------------
// Document model and helpers
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Doc {
    uri: String,
    text: String,
    path: Option<PathBuf>,
    version: i64,
}

impl Doc {
    fn unit_name(&self) -> Option<String> {
        if let Some(p) = &self.path {
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                return Some(stem.to_string());
            }
        }
        let last = self.uri.rsplit('/').next()?;
        let stem = last.split('.').next()?;
        if stem.is_empty() {
            None
        } else {
            Some(stem.to_string())
        }
    }
}

struct Server {
    docs: HashMap<String, Doc>,
    include_dirs: Vec<PathBuf>,
    shutdown: bool,
}

fn range_json(sl: u32, sc: u32, el: u32, ec: u32) -> Json {
    Json::obj(vec![
        (
            "start",
            Json::obj(vec![("line", jnum(sl as i64)), ("character", jnum(sc as i64))]),
        ),
        (
            "end",
            Json::obj(vec![("line", jnum(el as i64)), ("character", jnum(ec as i64))]),
        ),
    ])
}

fn offset_to_pos(text: &str, off: usize) -> (u32, u32) {
    let mut line = 0u32;
    let mut col = 0u32;
    let mut idx = 0usize;
    for ch in text.chars() {
        if idx >= off {
            break;
        }
        idx += ch.len_utf8();
        match ch {
            '\n' => {
                line += 1;
                col = 0;
            }
            '\r' => {}
            other => col += other.len_utf16() as u32,
        }
    }
    (line, col)
}

fn pos_to_offset(text: &str, target_line: u32, target_char: u32) -> usize {
    let mut line = 0u32;
    let mut line_start = 0usize;
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            if line == target_line {
                return char_col_to_offset(&text[line_start..i], target_char) + line_start;
            }
            line += 1;
            line_start = i + 1;
        }
    }
    if line == target_line {
        return char_col_to_offset(&text[line_start..], target_char) + line_start;
    }
    text.len()
}

fn char_col_to_offset(line: &str, target_char: u32) -> usize {
    let mut col = 0u32;
    for (i, ch) in line.char_indices() {
        if col >= target_char {
            return i;
        }
        col += ch.len_utf16() as u32;
    }
    line.len()
}

fn span_range(text: &str, lo: usize, hi: usize) -> Json {
    let hi = hi.max(lo);
    let (sl, sc) = offset_to_pos(text, lo);
    let (el, ec) = offset_to_pos(text, hi);
    range_json(sl, sc, el, ec)
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    Some(PathBuf::from(percent_decode(rest)))
}

fn path_to_uri(path: &Path) -> String {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let s = abs.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file://");
    for b in s.bytes() {
        if b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':')
        {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn find_unit_file(unit: &str, from: &Path, include_dirs: &[PathBuf]) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(parent) = from.parent() {
        if !parent.as_os_str().is_empty() {
            dirs.push(parent.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if !dirs.contains(&cwd) {
            dirs.push(cwd);
        }
    }
    for d in include_dirs {
        if !dirs.contains(d) {
            dirs.push(d.clone());
        }
    }
    for dir in dirs {
        let p = dir.join(format!("{unit}.sw"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn parse_imports(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("import ") else {
            continue;
        };
        let body = rest.split(';').next().unwrap_or(rest);
        for part in body.split(',') {
            let m = part.trim();
            if !m.is_empty() {
                out.push(m.to_string());
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Source symbol scanning
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeclKind {
    Module,
    Func,
    Method,
    Struct,
    Enum,
    Interface,
    Extension,
    Const,
    Var,
    TypeAlias,
}

impl DeclKind {
    fn symbol_kind(self) -> i64 {
        match self {
            DeclKind::Module => 2,
            DeclKind::Func => 12,
            DeclKind::Method => 6,
            DeclKind::Struct => 23,
            DeclKind::Enum => 10,
            DeclKind::Interface | DeclKind::Extension => 11,
            DeclKind::Const => 14,
            DeclKind::Var => 13,
            DeclKind::TypeAlias => 26,
        }
    }
    fn completion_kind(self) -> i64 {
        match self {
            DeclKind::Func | DeclKind::Method => 3,
            DeclKind::Struct => 22,
            DeclKind::Enum => 13,
            DeclKind::Interface | DeclKind::Extension => 8,
            DeclKind::Const => 21,
            DeclKind::Var => 6,
            DeclKind::Module => 9,
            DeclKind::TypeAlias => 25,
        }
    }
}

#[derive(Clone)]
struct DeclInfo {
    name: String,
    kind: DeclKind,
    sig: String,
    doc: String,
    name_lo: usize,
    name_hi: usize,
    line_lo: usize,
    line_hi: usize,
    is_local: bool,
}

fn lines_with_offsets(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end_matches('\n').trim_end_matches('\r');
        out.push((offset, line));
        offset += raw.len();
    }
    if !text.ends_with('\n') && !text.is_empty() {
        // handled by split_inclusive; nothing else to do
    }
    out
}

fn scan_declarations(text: &str) -> Vec<DeclInfo> {
    let lines = lines_with_offsets(text);
    let mut out = Vec::new();
    let mut in_block_comment = false;
    for (idx, (line_start, raw)) in lines.iter().enumerate() {
        let trimmed = raw.trim();
        if in_block_comment {
            if trimmed.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        if trimmed.starts_with("/*") {
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        let mut t = trimmed;
        // Strip leading modifiers that can share a line with `func`.
        for prefix in ["pub ", "inline ", "realtime ", "cold ", "mutating "] {
            if let Some(rest) = t.strip_prefix(prefix) {
                t = rest.trim_start();
            }
        }
        let kw_match: Option<(&str, DeclKind, bool)> = if let Some(rest) = strip_kw(t, "func") {
            let is_method = indent > 0;
            Some((
                rest,
                if is_method {
                    DeclKind::Method
                } else {
                    DeclKind::Func
                },
                is_method,
            ))
        } else if let Some(rest) = strip_kw(t, "struct") {
            Some((rest, DeclKind::Struct, indent > 0))
        } else if let Some(rest) = strip_kw(t, "enum") {
            Some((rest, DeclKind::Enum, indent > 0))
        } else if let Some(rest) = strip_kw(t, "interface") {
            Some((rest, DeclKind::Interface, indent > 0))
        } else if let Some(rest) = strip_kw(t, "extension") {
            Some((rest, DeclKind::Extension, false))
        } else if let Some(rest) = strip_kw(t, "const") {
            Some((rest, DeclKind::Const, indent > 0))
        } else if let Some(rest) = strip_kw(t, "var") {
            Some((rest, DeclKind::Var, indent > 0))
        } else if let Some(rest) = strip_kw(t, "let") {
            Some((rest, DeclKind::Var, indent > 0))
        } else if let Some(rest) = strip_kw(t, "typealias") {
            Some((rest, DeclKind::TypeAlias, indent > 0))
        } else if let Some(rest) = strip_kw(t, "module") {
            Some((rest, DeclKind::Module, false))
        } else {
            None
        };
        let Some((rest, kind, is_local)) = kw_match else {
            continue;
        };
        let rest_off_in_trimmed = trimmed.len() - rest.len();
        let name_start_rel = rest_off_in_trimmed + (rest.len() - rest.trim_start().len());
        let rest_trim = rest.trim_start();
        let name_len: usize = rest_trim
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .map(|c| c.len_utf8())
            .sum();
        if name_len == 0 {
            continue;
        }
        let name = rest_trim[..name_len].to_string();
        let name_lo = line_start + name_start_rel;
        let name_hi = name_lo + name_len;
        let line_lo = *line_start;
        let line_hi = line_start + raw.len();
        // Collect contiguous `//` comment lines immediately above.
        let mut doc_lines: Vec<&str> = Vec::new();
        let mut j = idx;
        while j > 0 {
            j -= 1;
            let above = lines[j].1.trim();
            if let Some(comment) = above.strip_prefix("//") {
                doc_lines.push(comment.trim());
            } else if above.starts_with('@') {
                continue;
            } else {
                break;
            }
        }
        doc_lines.reverse();
        out.push(DeclInfo {
            name,
            kind,
            sig: trimmed.to_string(),
            doc: doc_lines.join("\n"),
            name_lo,
            name_hi,
            line_lo,
            line_hi,
            is_local,
        });
    }
    out
}

fn strip_kw<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(kw)?;
    let first = rest.chars().next()?;
    if first.is_whitespace() {
        Some(rest)
    } else {
        None
    }
}

fn find_decl_in<'a>(decls: &'a [DeclInfo], name: &str) -> Option<&'a DeclInfo> {
    decls.iter().find(|d| d.name == name)
}

fn word_at(text: &str, offset: usize) -> Option<(String, usize, usize)> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut pos = offset.min(bytes.len());
    if pos == bytes.len() || !is_ident(bytes[pos]) {
        if pos > 0 && is_ident(bytes[pos - 1]) {
            pos -= 1;
        } else {
            return None;
        }
    }
    let mut lo = pos;
    while lo > 0 && is_ident(bytes[lo - 1]) {
        lo -= 1;
    }
    let mut hi = pos + 1;
    while hi < bytes.len() && is_ident(bytes[hi]) {
        hi += 1;
    }
    if lo > 0 && bytes[lo - 1] == b'@' {
        lo -= 1;
    }
    // Ensure UTF-8 boundaries (identifier chars are ASCII by construction).
    Some((text[lo..hi].to_string(), lo, hi))
}

struct ProjectSymbol {
    uri: String,
    src: String,
    decl: DeclInfo,
}

impl Server {
    fn primary_root_path(doc: &Doc) -> PathBuf {
        if let Some(p) = &doc.path {
            p.clone()
        } else {
            PathBuf::from(format!(
                "{}.sw",
                doc.unit_name().unwrap_or_else(|| "main".to_string())
            ))
        }
    }

    fn symbol_in_project(&self, doc: &Doc, name: &str) -> Option<ProjectSymbol> {
        let decls = scan_declarations(&doc.text);
        if let Some(decl) = find_decl_in(&decls, name) {
            return Some(ProjectSymbol {
                uri: doc.uri.clone(),
                src: doc.text.clone(),
                decl: decl.clone(),
            });
        }
        let base_path = Self::primary_root_path(doc);
        for unit in parse_imports(&doc.text) {
            if let Some(path) = find_unit_file(&unit, &base_path, &self.include_dirs) {
                let src = std::fs::read_to_string(&path).unwrap_or_default();
                let decls = scan_declarations(&src);
                if let Some(decl) = find_decl_in(&decls, name) {
                    return Some(ProjectSymbol {
                        uri: path_to_uri(&path),
                        src,
                        decl: decl.clone(),
                    });
                }
            }
        }
        None
    }

    fn hover_markdown(&self, doc: &Doc, word: &str) -> Option<String> {
        if let Some(md) = builtin_hover(word) {
            return Some(md.to_string());
        }
        let sym = self.symbol_in_project(doc, word)?;
        let mut out = format!("```pawift\n{}\n```", sym.decl.sig);
        if !sym.decl.doc.is_empty() {
            out.push_str("\n\n");
            out.push_str(&sym.decl.doc);
        }
        Some(out)
    }

    fn diagnostics_for_all(&self, primary_uri: &str, out: &mut impl Write) -> io::Result<()> {
        let Some(primary) = self.docs.get(primary_uri) else {
            return Ok(());
        };
        let root_path = Self::primary_root_path(primary);
        let mut overrides: HashMap<String, String> = HashMap::new();
        for d in self.docs.values() {
            if let Some(u) = d.unit_name() {
                overrides.insert(u, d.text.clone());
            }
        }
        let compiled =
            multiunit::compile_project_with_overrides(&root_path, &self.include_dirs, &overrides, false);
        let mut unit_uris: HashMap<String, String> = HashMap::new();
        for d in self.docs.values() {
            if let Some(u) = d.unit_name() {
                unit_uris.entry(u).or_insert_with(|| d.uri.clone());
            }
        }
        let mut by_uri: BTreeMap<String, Vec<Json>> = BTreeMap::new();
        for (unit, diag) in &compiled.diags {
            let uri = if let Some(u) = unit_uris.get(unit) {
                u.clone()
            } else if let Some(path) = find_unit_file(unit, &root_path, &self.include_dirs) {
                path_to_uri(&path)
            } else {
                continue;
            };
            let src = overrides
                .get(unit)
                .cloned()
                .or_else(|| {
                    find_unit_file(unit, &root_path, &self.include_dirs)
                        .and_then(|p| std::fs::read_to_string(p).ok())
                })
                .unwrap_or_default();
            let range = span_range(&src, diag.span.lo as usize, diag.span.hi as usize);
            let severity = match diag.severity {
                pawift::diag::Severity::Error => 1,
                pawift::diag::Severity::Warning => 2,
            };
            let item = Json::obj(vec![
                ("range", range),
                ("severity", jnum(severity)),
                ("code", jstr(diag.code)),
                ("source", jstr("pawift")),
                ("message", jstr(diag.message.clone())),
            ]);
            by_uri.entry(uri).or_default().push(item);
        }
        // Always publish (clears stale diagnostics) for all open documents.
        let mut sent: HashSet<String> = HashSet::new();
        for d in self.docs.values() {
            let list = by_uri.get(&d.uri).cloned().unwrap_or_default();
            let note = Json::obj(vec![
                ("jsonrpc", jstr("2.0")),
                ("method", jstr("textDocument/publishDiagnostics")),
                (
                    "params",
                    Json::obj(vec![
                        ("uri", jstr(d.uri.clone())),
                        ("diagnostics", Json::Arr(list)),
                    ]),
                ),
            ]);
            write_message(out, &note)?;
            sent.insert(d.uri.clone());
        }
        for (uri, list) in by_uri {
            if sent.contains(&uri) {
                continue;
            }
            let note = Json::obj(vec![
                ("jsonrpc", jstr("2.0")),
                ("method", jstr("textDocument/publishDiagnostics")),
                (
                    "params",
                    Json::obj(vec![
                        ("uri", jstr(uri)),
                        ("diagnostics", Json::Arr(list)),
                    ]),
                ),
            ]);
            write_message(out, &note)?;
        }
        Ok(())
    }

    fn handle(
        &mut self,
        method: &str,
        params: &Json,
        out: &mut impl Write,
    ) -> Result<Json, (i64, String)> {
        match method {
            "initialize" => Ok(initialize_result()),
            "initialized" => Ok(Json::Null),
            "shutdown" => {
                self.shutdown = true;
                Ok(Json::Null)
            }
            "textDocument/didOpen" => {
                let Some(td) = params.get("textDocument") else {
                    return Ok(Json::Null);
                };
                let uri = td
                    .get("uri")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let text = td
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let version = td.get("version").and_then(|v| v.as_i64()).unwrap_or(0);
                let path = uri_to_path(&uri);
                self.docs.insert(
                    uri.clone(),
                    Doc {
                        uri: uri.clone(),
                        text,
                        path,
                        version,
                    },
                );
                let _ = self.diagnostics_for_all(&uri, out);
                Ok(Json::Null)
            }
            "textDocument/didChange" => {
                let Some(uri) = params
                    .get("textDocument")
                    .and_then(|td| td.get("uri"))
                    .and_then(|v| v.as_str())
                else {
                    return Ok(Json::Null);
                };
                let uri = uri.to_string();
                let version = params
                    .get("textDocument")
                    .and_then(|td| td.get("version"))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                if let Some(changes) = params.get("contentChanges").and_then(|v| v.as_arr()) {
                    if let Some(last) = changes.last() {
                        if let Some(text) = last.get("text").and_then(|v| v.as_str()) {
                            if let Some(doc) = self.docs.get_mut(&uri) {
                                doc.text = text.to_string();
                                doc.version = version;
                            }
                        }
                    }
                }
                let _ = self.diagnostics_for_all(&uri, out);
                Ok(Json::Null)
            }
            "textDocument/didSave" => {
                let Some(uri) = params
                    .get("textDocument")
                    .and_then(|td| td.get("uri"))
                    .and_then(|v| v.as_str())
                else {
                    return Ok(Json::Null);
                };
                let uri = uri.to_string();
                if let Some(text) = params.get("text").and_then(|v| v.as_str()) {
                    if let Some(doc) = self.docs.get_mut(&uri) {
                        doc.text = text.to_string();
                    }
                }
                let _ = self.diagnostics_for_all(&uri, out);
                Ok(Json::Null)
            }
            "textDocument/didClose" => {
                let Some(uri) = params
                    .get("textDocument")
                    .and_then(|td| td.get("uri"))
                    .and_then(|v| v.as_str())
                else {
                    return Ok(Json::Null);
                };
                let uri = uri.to_string();
                self.docs.remove(&uri);
                let note = Json::obj(vec![
                    ("jsonrpc", jstr("2.0")),
                    ("method", jstr("textDocument/publishDiagnostics")),
                    (
                        "params",
                        Json::obj(vec![
                            ("uri", jstr(uri)),
                            ("diagnostics", Json::Arr(Vec::new())),
                        ]),
                    ),
                ]);
                let _ = write_message(out, &note);
                Ok(Json::Null)
            }
            "textDocument/hover" => Ok(self.handle_hover(params)),
            "textDocument/completion" => Ok(self.handle_completion(params)),
            "textDocument/definition" => Ok(self.handle_definition(params)),
            "textDocument/documentSymbol" => Ok(self.handle_document_symbols(params)),
            "textDocument/formatting" => Ok(self.handle_formatting(params)),
            _ => Ok(Json::Null),
        }
    }

    fn handle_hover(&self, params: &Json) -> Json {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(|v| v.as_str())
        else {
            return Json::Null;
        };
        let Some(doc) = self.docs.get(uri) else {
            return Json::Null;
        };
        let Some(pos) = params.get("position") else {
            return Json::Null;
        };
        let line = pos.get("line").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
        let character = pos.get("character").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
        let offset = pos_to_offset(&doc.text, line, character);
        let Some((word, lo, hi)) = word_at(&doc.text, offset) else {
            return Json::Null;
        };
        let Some(md) = self.hover_markdown(doc, &word) else {
            return Json::Null;
        };
        Json::obj(vec![
            (
                "contents",
                Json::obj(vec![("kind", jstr("markdown")), ("value", jstr(md))]),
            ),
            ("range", span_range(&doc.text, lo, hi)),
        ])
    }

    fn handle_completion(&self, params: &Json) -> Json {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(|v| v.as_str())
        else {
            return Json::obj(vec![("isIncomplete", jbool(false)), ("items", Json::Arr(vec![]))]);
        };
        let Some(doc) = self.docs.get(uri) else {
            return Json::obj(vec![("isIncomplete", jbool(false)), ("items", Json::Arr(vec![]))]);
        };
        let mut items: Vec<Json> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut push = |label: String, kind: i64, detail: String, seen: &mut HashSet<String>| {
            if seen.insert(label.clone()) {
                items.push(Json::obj(vec![
                    ("label", jstr(label)),
                    ("kind", jnum(kind)),
                    ("detail", jstr(detail)),
                ]));
            }
        };
        for kw in KEYWORDS {
            push(kw.to_string(), 14, "keyword".into(), &mut seen);
        }
        for at in ATTRIBUTES {
            push(at.to_string(), 14, "attribute".into(), &mut seen);
        }
        for ty in TYPES {
            push(ty.to_string(), 25, "type".into(), &mut seen);
        }
        for f in BUILTINS {
            push(f.to_string(), 3, "builtin".into(), &mut seen);
        }
        for m in MODULES {
            push(m.to_string(), 9, "module".into(), &mut seen);
        }
        for d in parse_imports(&doc.text) {
            push(d, 9, "imported module".into(), &mut seen);
        }
        for decl in scan_declarations(&doc.text) {
            push(decl.name.clone(), decl.kind.completion_kind(), decl.kind.detail(), &mut seen);
        }
        // Identifiers appearing in the current document (locals, params, fields).
        let bytes = doc.text.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                if i - start >= 2 {
                    let word = &doc.text[start..i];
                    if !word.starts_with('_') {
                        push(word.to_string(), 1, "identifier".into(), &mut seen);
                    }
                }
            } else {
                i += 1;
            }
        }
        Json::obj(vec![("isIncomplete", jbool(false)), ("items", Json::Arr(items))])
    }

    fn handle_definition(&self, params: &Json) -> Json {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(|v| v.as_str())
        else {
            return Json::Null;
        };
        let Some(doc) = self.docs.get(uri) else {
            return Json::Null;
        };
        let Some(pos) = params.get("position") else {
            return Json::Null;
        };
        let line = pos.get("line").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
        let character = pos.get("character").and_then(|v| v.as_i64()).unwrap_or(0) as u32;
        let offset = pos_to_offset(&doc.text, line, character);
        let Some((word, _, _)) = word_at(&doc.text, offset) else {
            return Json::Null;
        };
        let Some(sym) = self.symbol_in_project(doc, &word) else {
            return Json::Null;
        };
        Json::obj(vec![
            ("uri", jstr(sym.uri)),
            (
                "range",
                span_range(&sym.src, sym.decl.name_lo, sym.decl.name_hi),
            ),
        ])
    }

    fn handle_document_symbols(&self, params: &Json) -> Json {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(|v| v.as_str())
        else {
            return Json::Arr(vec![]);
        };
        let Some(doc) = self.docs.get(uri) else {
            return Json::Arr(vec![]);
        };
        let mut out = Vec::new();
        for decl in scan_declarations(&doc.text) {
            if decl.is_local && decl.kind == DeclKind::Var {
                continue;
            }
            let range = span_range(&doc.text, decl.line_lo, decl.line_hi);
            out.push(Json::obj(vec![
                ("name", jstr(decl.name)),
                ("kind", jnum(decl.kind.symbol_kind())),
                ("detail", jstr(decl.sig)),
                (
                    "location",
                    Json::obj(vec![
                        ("uri", jstr(doc.uri.clone())),
                        ("range", range),
                    ]),
                ),
            ]));
        }
        Json::Arr(out)
    }

    fn handle_formatting(&self, params: &Json) -> Json {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|td| td.get("uri"))
            .and_then(|v| v.as_str())
        else {
            return Json::Arr(vec![]);
        };
        let Some(doc) = self.docs.get(uri) else {
            return Json::Arr(vec![]);
        };
        let formatted = pawift::fmt::format_source(&doc.text);
        if formatted == doc.text {
            return Json::Arr(vec![]);
        }
        let (el, ec) = offset_to_pos(&doc.text, doc.text.len());
        let edit = Json::obj(vec![
            ("range", range_json(0, 0, el, ec)),
            ("newText", jstr(formatted)),
        ]);
        Json::Arr(vec![edit])
    }
}

impl DeclKind {
    fn detail(self) -> String {
        match self {
            DeclKind::Module => "module".into(),
            DeclKind::Func => "function".into(),
            DeclKind::Method => "method".into(),
            DeclKind::Struct => "struct".into(),
            DeclKind::Enum => "enum".into(),
            DeclKind::Interface => "interface".into(),
            DeclKind::Extension => "extension".into(),
            DeclKind::Const => "const".into(),
            DeclKind::Var => "variable".into(),
            DeclKind::TypeAlias => "typealias".into(),
        }
    }
}

fn initialize_result() -> Json {
    Json::obj(vec![
        (
            "capabilities",
            Json::obj(vec![
                (
                    "textDocumentSync",
                    Json::obj(vec![
                        ("openClose", jbool(true)),
                        ("change", jnum(1)),
                        ("save", Json::obj(vec![("includeText", jbool(false))])),
                    ]),
                ),
                ("hoverProvider", jbool(true)),
                (
                    "completionProvider",
                    Json::obj(vec![
                        ("resolveProvider", jbool(false)),
                        ("triggerCharacters", Json::Arr(vec![jstr("."), jstr("@"), jstr(":")])),
                    ]),
                ),
                ("definitionProvider", jbool(true)),
                ("documentSymbolProvider", jbool(true)),
                ("documentFormattingProvider", jbool(true)),
                (
                    "workspace",
                    Json::obj(vec![(
                        "workspaceFolders",
                        Json::obj(vec![
                            ("supported", jbool(true)),
                            ("changeNotifications", jbool(false)),
                        ]),
                    )]),
                ),
            ]),
        ),
        (
            "serverInfo",
            Json::obj(vec![
                ("name", jstr("pawift-lsp")),
                ("version", jstr("0.1.0")),
            ]),
        ),
    ])
}

// ---------------------------------------------------------------------------
// Static completion / hover tables
// ---------------------------------------------------------------------------

const KEYWORDS: &[&str] = &[
    "module", "import", "typealias", "const", "var", "let", "func", "fn", "struct", "enum",
    "interface", "extension", "if", "else", "while", "for", "in", "match", "return", "break",
    "continue", "defer", "mutating", "inout", "dyn", "unsafe", "as", "true", "false", "none",
];

const ATTRIBUTES: &[&str] = &[
    "@realtime", "@cold", "@pub", "@inline", "@opaque", "@send", "@sync", "@shared",
    "@thread_local", "@align", "@extern", "@export", "@effect", "@pas", "@pas_uses",
    "@pas_effect", "@intrinsic", "@cfg",
];

const TYPES: &[&str] = &[
    "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "f32", "f64", "bool", "void",
    "String", "Span", "Result", "Ptr", "MutPtr", "Arena", "Numeric", "Integer", "SignedInt",
    "UnsignedInt", "Float", "Send", "Sync",
];

const BUILTINS: &[&str] = &[
    "some", "ok", "err", "min", "max", "clamp", "fma", "bitcast", "copy", "null_ptr",
    "span_from_raw", "enable_ftz_daz", "thread_id", "rt_trap", "idiv", "print", "println",
    "eprint", "eprintln", "heap_alloc", "heap_free", "heap_check_access",
];

const MODULES: &[&str] = &[
    "env", "fs", "io", "math", "params", "process", "rand", "str", "sync", "test", "time",
    "vec", "map", "fixed_map", "fixed_str", "heap",
];

fn builtin_hover(word: &str) -> Option<&'static str> {
    match word {
        "@realtime" => Some("**@realtime** — Zero-allocation / zero-exception static boundary. Forbids `Alloc`, `StringOp`, `Exception`, `Io`, `Blocking`, `Syscall`, `Lock`, non-realtime calls, `dyn I` calls, and function pointers (`E0301`)."),
        "@cold" => Some("**@cold** — Documentation marker for non-realtime code; effects are still inferred and checked normally."),
        "@pub" => Some("**@pub** — Export a top-level item (or method) across units."),
        "@opaque" => Some("**@opaque** — Struct fields and struct-literal construction are private to the defining unit (`E0442`). Other units may name, pass, return, and call methods on the type. `@opaque struct Handle;` declares a bodyless FFI handle."),
        "@send" => Some("**@send** — Trust marker: the struct is safe to move across threads (`Send`)."),
        "@sync" => Some("**@sync** — Trust marker: the struct is safe to share across threads (`Sync`); `@shared` globals of this type are allowed."),
        "@shared" => Some("**@shared** — Shared global. Its type must be `Sync` (`E0454`); direct access from `@realtime` is restricted (`E0453`) unless it is a `@sync` struct."),
        "@thread_local" => Some("**@thread_local** — Thread-owned global; readable/writable from `@realtime`."),
        "@pas" => Some("**@pas { ... }** — Inline Free Pascal escape hatch. The compiler trusts its semantics (trust boundary); `@realtime` blocks are additionally token-scanned."),
        "@pas_effect" => Some("**@pas_effect(...)** — Declare effects of a `@pas` block so `@realtime` callers are checked (`E0301`/`E0450`)."),
        "@extern" => Some("**@extern(name: ..., lib: ..., cc: cdecl)** — External C ABI declaration; requires `@effect(...)`."),
        "@export" => Some("**@export(name: ..., cc: cdecl)** — Export a C ABI symbol; requires `@effect(...)`."),
        "@effect" => Some("**@effect(none | alloc | stringop | exception | io | blocking | syscall | lock)** — Effect contract for `@extern`/`@export`/`@intrinsic`."),
        "@intrinsic" => Some("**@intrinsic(\"...\")** — Bodyless standard-library intrinsic declaration; requires `@effect(...)`."),
        "@cfg" => Some("**@cfg(os/arch: \"...\")** — Conditionally include a top-level declaration for the target platform."),
        "@inline" => Some("**@inline** — Request inlining in the emitted Pascal."),
        "@align" => Some("**@align(16|32)** — Set struct/global alignment."),
        "@pas_uses" => Some("**@pas_uses(\"Unit\", ...)** — Inject Pascal `uses` entries; supports `cond:Unit`."),
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" => Some("**Integer primitive**. `i32` is the default index/count type."),
        "f32" | "f64" => Some("**Floating-point primitive**. Literals require an explicit suffix like `1.0f32`."),
        "bool" => Some("**bool** — `true` / `false`."),
        "String" => Some("**String** — Heap-managed UTF-8 text (Track B). Reads as `Span<u8>` via `.bytes()`; `Send` but not `Sync`."),
        "Span" => Some("**Span<T>** — Non-owning contiguous view `{Ptr, Len}`. Cannot escape or be stored in fields/returns (`E0418`)."),
        "Result" => Some("**Result<T, E>** — `ok(v)` / `err(e)` with exhaustive `match` and `?` propagation."),
        "Ptr" | "MutPtr" => Some("**Raw pointer** — Requires `unsafe` to dereference; prefer `Span<T>` or references."),
        "Arena" => Some("**Arena** — Scratch bump allocator; 16-byte aligned; `claim()` transfers ownership across threads."),
        "Numeric" | "Integer" | "SignedInt" | "UnsignedInt" | "Float" | "Send" | "Sync" => Some("**Generic constraint** for type parameters."),
        "func" => Some("**func** — Function/method declaration keyword."),
        "struct" => Some("**struct** — Aggregate with named fields and methods."),
        "enum" => Some("**enum** — Tagged union; payload variants are matched exhaustively."),
        "interface" => Some("**interface** — Nominal method contract for `dyn I` dispatch."),
        "extension" => Some("**extension** — Add methods to a concrete type."),
        "match" => Some("**match** — Exhaustive pattern matching (`ok(let v)`, `err(let e)`, enum variants)."),
        "if" | "else" | "while" | "for" | "return" => Some("Pawift control-flow keyword."),
        "some" | "none" | "ok" | "err" => Some("**Builtin constructor** for `T?` / `Result<T, E>`."),
        "idiv" => Some("**idiv(a, b)** — Integer division (`div`); `/` is float-only."),
        "println" | "print" => Some("**print/println** — Track B stdout output (`Io`; forbidden in `@realtime`)."),
        "eprint" | "eprintln" => Some("**eprint/eprintln** — Track B stderr output (`Io`; forbidden in `@realtime`)."),
        "rt_trap" => Some("**rt_trap()** — Halt immediately with exit code 1 (used by guards/asserts)."),
        "thread_id" => Some("**thread_id()** — Current OS thread identifier (TLS anchor address)."),
        "bitcast" => Some("**bitcast<T>(x)** — Reinterpret equal-size scalar bits."),
        "copy" => Some("**copy(&dst, src)** — Explicit overlap-safe in-place copy."),
        "clamp" | "min" | "max" => Some("**Numeric builtin** (`@realtime` safe)."),
        "fma" => Some("**fma(a, b, c)** — Fused multiply-add (requires AVX2 target)."),
        "span_from_raw" => Some("**span_from_raw(ptr, len)** — Build `Span<T>` from raw pointer + length (`unsafe`)."),
        "heap_alloc" => Some("**heap_alloc<T>()** — Allocate zeroed heap storage as `MutPtr<T>` (`Alloc`; requires `unsafe` to dereference)."),
        "heap_free" => Some("**heap_free<T>(p)** — Finalize managed fields and free heap storage allocated by `heap_alloc<T>` (`Alloc`; requires `unsafe`)."),
        "heap_check_access" => Some("**heap_check_access<T>(p)** — Debug heap guard: trap on null/freed heap pointer (`unsafe`)."),
        "enable_ftz_daz" => Some("**enable_ftz_daz()** — Enable x86_64 FTZ/DAZ via MXCSR; no-op elsewhere."),
        _ => None,
    }
}

#[allow(dead_code)]
fn line_col_1based(text: &str, offset: usize) -> (u32, u32) {
    let (l, c) = offset_to_pos(text, offset);
    (l + 1, c + 1)
}
