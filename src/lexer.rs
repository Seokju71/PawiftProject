use crate::ast::FloatWidth;
use crate::diag::Diag;
use crate::span::{Interner, Span, Sym};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kw {
    Module,
    Import,
    Typealias,
    Const,
    Var,
    Let,
    Func,
    Struct,
    Enum,
    Interface,
    Extension,
    Match,
    Return,
    If,
    Else,
    While,
    For,
    In,
    Break,
    Continue,
    Unsafe,
    As,
    Fn,
    Inout,
    True,
    False,
    Self_,
    Dyn,
    Mutating,
    Defer,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    IntLit(u128),
    FloatLit {
        value: f64,
        raw: String,
        width: Option<FloatWidth>,
    },
    StrLit(Sym),
    ByteStrLit(Sym),
    StrInterpStart(Sym),
    StrInterpMid {
        spec: Option<Sym>,
        text: Sym,
    },
    StrInterpEnd {
        spec: Option<Sym>,
        text: Sym,
    },
    PasBlock(Sym, Span),
    Ident(Sym),
    Kw(Kw),

    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Semi,
    Colon,
    ColonColon,
    Arrow,
    FatArrow,
    At,
    Underscore,
    Question,
    QuestionQuestion,

    Eq,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    AmpEq,
    PipeEq,
    CaretEq,
    ShlEq,
    ShrEq,

    EqEq,
    BangEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Pipe,
    PipePipe,
    Amp,
    AmpAmp,
    Caret,
    Tilde,
    Bang,
    Shl,
    Shr,
    Dot,
    DotDotLt,
    DotDotDot,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub diags: Vec<Diag>,
}

pub fn lex(src: &str, interner: &mut Interner) -> LexOutput {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;
    let mut tokens = Vec::new();
    let mut diags = Vec::new();

    while pos < len {
        let b = bytes[pos];
        if b.is_ascii_whitespace() {
            pos += 1;
            continue;
        }

        // Line comment
        if b == b'/' && pos + 1 < len && bytes[pos + 1] == b'/' {
            pos += 2;
            while pos < len && bytes[pos] != b'\n' {
                pos += 1;
            }
            continue;
        }

        // Nested block comment
        if b == b'/' && pos + 1 < len && bytes[pos + 1] == b'*' {
            let start = pos;
            pos += 2;
            let mut depth = 1usize;
            while pos < len && depth > 0 {
                if bytes[pos] == b'/' && pos + 1 < len && bytes[pos + 1] == b'*' {
                    depth += 1;
                    pos += 2;
                } else if bytes[pos] == b'*' && pos + 1 < len && bytes[pos + 1] == b'/' {
                    depth -= 1;
                    pos += 2;
                } else {
                    pos += 1;
                }
            }
            if depth > 0 {
                diags.push(Diag::error(
                    "E0203",
                    "unterminated block comment",
                    Span::new(start as u32, pos as u32),
                ));
            }
            continue;
        }

        let start = pos;

        // @pas { ... } raw Pascal block
        if b == b'@' && src[pos..].starts_with("@pas") {
            let after_kw = pos + 4;
            let is_ident_boundary = after_kw >= len
                || !(bytes[after_kw].is_ascii_alphanumeric() || bytes[after_kw] == b'_');
            if is_ident_boundary {
                let mut scan = after_kw;
                while scan < len && bytes[scan].is_ascii_whitespace() {
                    scan += 1;
                }
                if scan < len && bytes[scan] == b'{' {
                    let body_start = scan + 1;
                    let mut p = body_start;
                    let mut depth = 1usize;
                    let mut in_pas_str = false;
                    while p < len && depth > 0 {
                        let ch = bytes[p];
                        if in_pas_str {
                            if ch == b'\'' {
                                if p + 1 < len && bytes[p + 1] == b'\'' {
                                    p += 2;
                                    continue;
                                }
                                in_pas_str = false;
                            }
                            p += 1;
                        } else {
                            match ch {
                                b'\'' => {
                                    in_pas_str = true;
                                    p += 1;
                                }
                                b'{' => {
                                    depth += 1;
                                    p += 1;
                                }
                                b'}' => {
                                    depth -= 1;
                                    p += 1;
                                }
                                _ => p += 1,
                            }
                        }
                    }
                    if depth > 0 {
                        diags.push(Diag::error(
                            "E0203",
                            "unterminated @pas block",
                            Span::new(start as u32, p as u32),
                        ));
                    } else {
                        let raw_slice = &src[body_start..p - 1];
                        let raw = raw_slice.trim();
                        let lead = raw_slice.len() - raw_slice.trim_start().len();
                        let raw_lo = (body_start + lead) as u32;
                        let body_span = Span::new(raw_lo, raw_lo + raw.len() as u32);
                        let sym = interner.intern(raw);
                        tokens.push(Token {
                            kind: TokenKind::PasBlock(sym, body_span),
                            span: Span::new(start as u32, p as u32),
                        });
                    }
                    pos = p;
                    continue;
                }
            }
        }

        // Byte-string literal b"..." (Track A @realtime zero-alloc Span<u8>)
        if b == b'b' && pos + 1 < len && bytes[pos + 1] == b'"' {
            pos += 2;
            let mut val = String::new();
            let mut terminated = false;
            while pos < len {
                let ch = bytes[pos];
                if ch == b'"' {
                    pos += 1;
                    terminated = true;
                    break;
                }
                if ch == b'\n' {
                    break;
                }
                if ch == b'\\' && pos + 1 < len {
                    pos += 1;
                    match bytes[pos] {
                        b'n' => val.push('\n'),
                        b'r' => val.push('\r'),
                        b't' => val.push('\t'),
                        b'\\' => val.push('\\'),
                        b'"' => val.push('"'),
                        b'0' => val.push('\0'),
                        other => {
                            val.push('\\');
                            val.push(other as char);
                        }
                    }
                    pos += 1;
                } else {
                    let s = &src[pos..];
                    let c = s.chars().next().unwrap();
                    val.push(c);
                    pos += c.len_utf8();
                }
            }
            if !terminated {
                diags.push(Diag::error(
                    "E0203",
                    "unterminated byte string literal",
                    Span::new(start as u32, pos as u32),
                ));
            } else {
                let sym = interner.intern(&val);
                tokens.push(Token {
                    kind: TokenKind::ByteStrLit(sym),
                    span: Span::new(start as u32, pos as u32),
                });
            }
            continue;
        }

        // Raw string literal #"..."# (Swift-style, arbitrary # count)
        if b == b'#' {
            let mut hashes = 0usize;
            while pos + hashes < len && bytes[pos + hashes] == b'#' {
                hashes += 1;
            }
            if pos + hashes < len && bytes[pos + hashes] == b'"' {
                pos += hashes + 1;
                let content_start = pos;
                let mut terminated = false;
                while pos < len {
                    if bytes[pos] == b'"' {
                        let mut end_hashes = 0usize;
                        while end_hashes < hashes
                            && pos + 1 + end_hashes < len
                            && bytes[pos + 1 + end_hashes] == b'#'
                        {
                            end_hashes += 1;
                        }
                        if end_hashes == hashes {
                            let val = &src[content_start..pos];
                            pos += 1 + hashes;
                            let sym = interner.intern(val);
                            tokens.push(Token {
                                kind: TokenKind::StrLit(sym),
                                span: Span::new(start as u32, pos as u32),
                            });
                            terminated = true;
                            break;
                        }
                    }
                    pos += 1;
                }
                if !terminated {
                    diags.push(Diag::error(
                        "E0203",
                        "unterminated raw string literal",
                        Span::new(start as u32, pos as u32),
                    ));
                }
                continue;
            }
        }

        // Multiline string literal """...""" (Swift-style indentation stripping)
        if b == b'"' && pos + 2 < len && bytes[pos + 1] == b'"' && bytes[pos + 2] == b'"' {
            pos += 3;
            // Strip optional immediate newline after opening """
            if pos < len && bytes[pos] == b'\r' && pos + 1 < len && bytes[pos + 1] == b'\n' {
                pos += 2;
            } else if pos < len && bytes[pos] == b'\n' {
                pos += 1;
            }
            let mut val = String::new();
            let mut terminated = false;
            while pos < len {
                if bytes[pos] == b'"'
                    && pos + 2 < len
                    && bytes[pos + 1] == b'"'
                    && bytes[pos + 2] == b'"'
                {
                    pos += 3;
                    terminated = true;
                    break;
                }
                if bytes[pos] == b'\\' && pos + 1 < len {
                    pos += 1;
                    match bytes[pos] {
                        b'n' => val.push('\n'),
                        b'r' => val.push('\r'),
                        b't' => val.push('\t'),
                        b'\\' => val.push('\\'),
                        b'"' => val.push('"'),
                        b'0' => val.push('\0'),
                        other => {
                            val.push('\\');
                            val.push(other as char);
                        }
                    }
                    pos += 1;
                } else {
                    let s = &src[pos..];
                    let c = s.chars().next().unwrap();
                    val.push(c);
                    pos += c.len_utf8();
                }
            }
            if !terminated {
                diags.push(Diag::error(
                    "E0203",
                    "unterminated multiline string literal",
                    Span::new(start as u32, pos as u32),
                ));
            } else {
                let stripped = strip_multiline_indent(&val);
                let sym = interner.intern(&stripped);
                tokens.push(Token {
                    kind: TokenKind::StrLit(sym),
                    span: Span::new(start as u32, pos as u32),
                });
            }
            continue;
        }

        // String literal (with optional Swift-style \(expr) / \(expr:spec) interpolation)
        if b == b'"' {
            pos += 1;
            let mut val = String::new();
            let mut terminated = false;
            let mut in_interp = false;
            let mut pending_spec: Option<Sym> = None;
            while pos < len {
                let ch = bytes[pos];
                if ch == b'"' {
                    pos += 1;
                    terminated = true;
                    break;
                }
                if ch == b'\n' {
                    break;
                }
                if ch == b'\\' && pos + 1 < len && bytes[pos + 1] == b'(' {
                    // Emit prefix text token
                    let text_sym = interner.intern(&val);
                    val.clear();
                    if !in_interp {
                        tokens.push(Token {
                            kind: TokenKind::StrInterpStart(text_sym),
                            span: Span::new(start as u32, pos as u32),
                        });
                        in_interp = true;
                    } else {
                        tokens.push(Token {
                            kind: TokenKind::StrInterpMid {
                                spec: pending_spec.take(),
                                text: text_sym,
                            },
                            span: Span::new(start as u32, pos as u32),
                        });
                    }
                    // Scan balanced parentheses for \(expr[:spec])
                    pos += 2;
                    let expr_start = pos;
                    let mut depth = 1usize;
                    let mut colon_pos: Option<usize> = None;
                    let mut in_inner_str = false;
                    while pos < len && depth > 0 {
                        let c = bytes[pos];
                        if in_inner_str {
                            if c == b'\\' && pos + 1 < len {
                                pos += 2;
                                continue;
                            }
                            if c == b'"' {
                                in_inner_str = false;
                            }
                            pos += 1;
                            continue;
                        }
                        if c == b'"' {
                            in_inner_str = true;
                            pos += 1;
                            continue;
                        }
                        if c == b'(' {
                            depth += 1;
                        } else if c == b')' {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        } else if c == b':' && depth == 1 && colon_pos.is_none() {
                            colon_pos = Some(pos);
                        }
                        pos += 1;
                    }
                    if depth != 0 {
                        diags.push(Diag::error(
                            "E0203",
                            "unterminated string interpolation",
                            Span::new(expr_start as u32, pos as u32),
                        ));
                        break;
                    }
                    let expr_end = colon_pos.unwrap_or(pos);
                    if let Some(cp) = colon_pos {
                        let spec_str = src[cp + 1..pos].trim();
                        if !spec_str.is_empty() {
                            pending_spec = Some(interner.intern(spec_str));
                        }
                    }
                    let inner_out = lex(&src[expr_start..expr_end], interner);
                    for mut t in inner_out.tokens {
                        if t.kind == TokenKind::Eof {
                            continue;
                        }
                        t.span.lo += expr_start as u32;
                        t.span.hi += expr_start as u32;
                        tokens.push(t);
                    }
                    for mut d in inner_out.diags {
                        d.span.lo += expr_start as u32;
                        d.span.hi += expr_start as u32;
                        diags.push(d);
                    }
                    pos += 1; // consume ')'
                    continue;
                }
                if ch == b'\\' && pos + 1 < len {
                    pos += 1;
                    match bytes[pos] {
                        b'n' => val.push('\n'),
                        b'r' => val.push('\r'),
                        b't' => val.push('\t'),
                        b'\\' => val.push('\\'),
                        b'"' => val.push('"'),
                        b'0' => val.push('\0'),
                        other => {
                            val.push('\\');
                            val.push(other as char);
                        }
                    }
                    pos += 1;
                } else {
                    let s = &src[pos..];
                    let c = s.chars().next().unwrap();
                    val.push(c);
                    pos += c.len_utf8();
                }
            }
            if !terminated {
                diags.push(Diag::error(
                    "E0203",
                    "unterminated string literal",
                    Span::new(start as u32, pos as u32),
                ));
            } else if in_interp {
                let text_sym = interner.intern(&val);
                tokens.push(Token {
                    kind: TokenKind::StrInterpEnd {
                        spec: pending_spec.take(),
                        text: text_sym,
                    },
                    span: Span::new(start as u32, pos as u32),
                });
            } else {
                let sym = interner.intern(&val);
                tokens.push(Token {
                    kind: TokenKind::StrLit(sym),
                    span: Span::new(start as u32, pos as u32),
                });
            }
            continue;
        }

        // Numeric literal (int / float with A1 rule)
        if b.is_ascii_digit() {
            if b == b'0' && pos + 1 < len && (bytes[pos + 1] == b'x' || bytes[pos + 1] == b'X') {
                pos += 2;
                let digits_start = pos;
                while pos < len && (bytes[pos].is_ascii_hexdigit() || bytes[pos] == b'_') {
                    pos += 1;
                }
                let cleaned: String = src[digits_start..pos].chars().filter(|&c| c != '_').collect();
                if cleaned.is_empty() {
                    diags.push(Diag::error(
                        "E0202",
                        "invalid hexadecimal literal",
                        Span::new(start as u32, pos as u32),
                    ));
                } else {
                    match u128::from_str_radix(&cleaned, 16) {
                        Ok(v) => tokens.push(Token {
                            kind: TokenKind::IntLit(v),
                            span: Span::new(start as u32, pos as u32),
                        }),
                        Err(_) => diags.push(Diag::error(
                            "E0204",
                            "integer literal out of range",
                            Span::new(start as u32, pos as u32),
                        )),
                    }
                }
                continue;
            }
            if b == b'0' && pos + 1 < len && (bytes[pos + 1] == b'b' || bytes[pos + 1] == b'B') {
                pos += 2;
                let digits_start = pos;
                while pos < len && (bytes[pos] == b'0' || bytes[pos] == b'1' || bytes[pos] == b'_')
                {
                    pos += 1;
                }
                let cleaned: String = src[digits_start..pos].chars().filter(|&c| c != '_').collect();
                if cleaned.is_empty() {
                    diags.push(Diag::error(
                        "E0202",
                        "invalid binary literal",
                        Span::new(start as u32, pos as u32),
                    ));
                } else {
                    match u128::from_str_radix(&cleaned, 2) {
                        Ok(v) => tokens.push(Token {
                            kind: TokenKind::IntLit(v),
                            span: Span::new(start as u32, pos as u32),
                        }),
                        Err(_) => diags.push(Diag::error(
                            "E0204",
                            "integer literal out of range",
                            Span::new(start as u32, pos as u32),
                        )),
                    }
                }
                continue;
            }

            while pos < len && (bytes[pos].is_ascii_digit() || bytes[pos] == b'_') {
                pos += 1;
            }

            let mut is_float = false;
            // A1: '.' is decimal point ONLY if immediately followed by ASCII digit
            if pos + 1 < len && bytes[pos] == b'.' && bytes[pos + 1].is_ascii_digit() {
                is_float = true;
                pos += 1;
                while pos < len && (bytes[pos].is_ascii_digit() || bytes[pos] == b'_') {
                    pos += 1;
                }
            }
            if pos < len && (bytes[pos] == b'e' || bytes[pos] == b'E') {
                is_float = true;
                pos += 1;
                if pos < len && (bytes[pos] == b'+' || bytes[pos] == b'-') {
                    pos += 1;
                }
                let exp_start = pos;
                while pos < len && bytes[pos].is_ascii_digit() {
                    pos += 1;
                }
                if pos == exp_start {
                    diags.push(Diag::error(
                        "E0202",
                        "invalid floating-point exponent",
                        Span::new(start as u32, pos as u32),
                    ));
                    continue;
                }
            }

            let num_end = pos;
            let mut width = None;
            if is_float && pos + 3 <= len {
                if &src[pos..pos + 3] == "f32"
                    && (pos + 3 == len
                        || !(bytes[pos + 3].is_ascii_alphanumeric() || bytes[pos + 3] == b'_'))
                {
                    width = Some(FloatWidth::F32);
                    pos += 3;
                } else if &src[pos..pos + 3] == "f64"
                    && (pos + 3 == len
                        || !(bytes[pos + 3].is_ascii_alphanumeric() || bytes[pos + 3] == b'_'))
                {
                    width = Some(FloatWidth::F64);
                    pos += 3;
                }
            }

            let cleaned: String = src[start..num_end].chars().filter(|&c| c != '_').collect();
            if is_float {
                match cleaned.parse::<f64>() {
                    Ok(v) => tokens.push(Token {
                        kind: TokenKind::FloatLit {
                            value: v,
                            raw: cleaned,
                            width,
                        },
                        span: Span::new(start as u32, pos as u32),
                    }),
                    Err(_) => diags.push(Diag::error(
                        "E0202",
                        "invalid floating-point literal",
                        Span::new(start as u32, pos as u32),
                    )),
                }
            } else {
                match cleaned.parse::<u128>() {
                    Ok(v) => tokens.push(Token {
                        kind: TokenKind::IntLit(v),
                        span: Span::new(start as u32, pos as u32),
                    }),
                    Err(_) => diags.push(Diag::error(
                        "E0204",
                        "integer literal out of range",
                        Span::new(start as u32, pos as u32),
                    )),
                }
            }
            continue;
        }

        // Identifiers and keywords
        if b.is_ascii_alphabetic() || b == b'_' {
            pos += 1;
            while pos < len && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'_') {
                pos += 1;
            }
            let text = &src[start..pos];
            let kind = if text == "_" {
                TokenKind::Underscore
            } else if let Some(kw) = match_kw(text) {
                TokenKind::Kw(kw)
            } else {
                TokenKind::Ident(interner.intern(text))
            };
            tokens.push(Token {
                kind,
                span: Span::new(start as u32, pos as u32),
            });
            continue;
        }

        // Operators and punctuation (longest match)
        let rem = &src[pos..];
        let (kind, adv) = if rem.starts_with("...") {
            (TokenKind::DotDotDot, 3)
        } else if rem.starts_with("..<") {
            (TokenKind::DotDotLt, 3)
        } else if rem.starts_with("<<=") {
            (TokenKind::ShlEq, 3)
        } else if rem.starts_with(">>=") {
            (TokenKind::ShrEq, 3)
        } else if rem.starts_with("??") {
            (TokenKind::QuestionQuestion, 2)
        } else if rem.starts_with("->") {
            (TokenKind::Arrow, 2)
        } else if rem.starts_with("=>") {
            (TokenKind::FatArrow, 2)
        } else if rem.starts_with("::") {
            (TokenKind::ColonColon, 2)
        } else if rem.starts_with("==") {
            (TokenKind::EqEq, 2)
        } else if rem.starts_with("!=") {
            (TokenKind::BangEq, 2)
        } else if rem.starts_with("<=") {
            (TokenKind::LtEq, 2)
        } else if rem.starts_with(">=") {
            (TokenKind::GtEq, 2)
        } else if rem.starts_with("<<") {
            (TokenKind::Shl, 2)
        } else if rem.starts_with(">>") {
            (TokenKind::Shr, 2)
        } else if rem.starts_with("&&") {
            (TokenKind::AmpAmp, 2)
        } else if rem.starts_with("||") {
            (TokenKind::PipePipe, 2)
        } else if rem.starts_with("+=") {
            (TokenKind::PlusEq, 2)
        } else if rem.starts_with("-=") {
            (TokenKind::MinusEq, 2)
        } else if rem.starts_with("*=") {
            (TokenKind::StarEq, 2)
        } else if rem.starts_with("/=") {
            (TokenKind::SlashEq, 2)
        } else if rem.starts_with("%=") {
            (TokenKind::PercentEq, 2)
        } else if rem.starts_with("&=") {
            (TokenKind::AmpEq, 2)
        } else if rem.starts_with("|=") {
            (TokenKind::PipeEq, 2)
        } else if rem.starts_with("^=") {
            (TokenKind::CaretEq, 2)
        } else {
            match b {
                b'(' => (TokenKind::LParen, 1),
                b')' => (TokenKind::RParen, 1),
                b'[' => (TokenKind::LBracket, 1),
                b']' => (TokenKind::RBracket, 1),
                b'{' => (TokenKind::LBrace, 1),
                b'}' => (TokenKind::RBrace, 1),
                b',' => (TokenKind::Comma, 1),
                b';' => (TokenKind::Semi, 1),
                b':' => (TokenKind::Colon, 1),
                b'@' => (TokenKind::At, 1),
                b'?' => (TokenKind::Question, 1),
                b'=' => (TokenKind::Eq, 1),
                b'<' => (TokenKind::Lt, 1),
                b'>' => (TokenKind::Gt, 1),
                b'+' => (TokenKind::Plus, 1),
                b'-' => (TokenKind::Minus, 1),
                b'*' => (TokenKind::Star, 1),
                b'/' => (TokenKind::Slash, 1),
                b'%' => (TokenKind::Percent, 1),
                b'|' => (TokenKind::Pipe, 1),
                b'&' => (TokenKind::Amp, 1),
                b'^' => (TokenKind::Caret, 1),
                b'~' => (TokenKind::Tilde, 1),
                b'!' => (TokenKind::Bang, 1),
                b'.' => (TokenKind::Dot, 1),
                _ => {
                    let ch = src[pos..].chars().next().unwrap();
                    pos += ch.len_utf8();
                    diags.push(Diag::error(
                        "E0201",
                        format!("unexpected character '{ch}'"),
                        Span::new(start as u32, pos as u32),
                    ));
                    continue;
                }
            }
        };

        pos += adv;
        tokens.push(Token {
            kind,
            span: Span::new(start as u32, pos as u32),
        });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::new(len as u32, len as u32),
    });

    LexOutput { tokens, diags }
}

fn match_kw(s: &str) -> Option<Kw> {
    Some(match s {
        "module" => Kw::Module,
        "import" => Kw::Import,
        "typealias" => Kw::Typealias,
        "const" => Kw::Const,
        "var" => Kw::Var,
        "let" => Kw::Let,
        "func" => Kw::Func,
        "struct" => Kw::Struct,
        "enum" => Kw::Enum,
        "interface" => Kw::Interface,
        "extension" => Kw::Extension,
        "match" => Kw::Match,
        "return" => Kw::Return,
        "if" => Kw::If,
        "else" => Kw::Else,
        "while" => Kw::While,
        "for" => Kw::For,
        "in" => Kw::In,
        "break" => Kw::Break,
        "continue" => Kw::Continue,
        "unsafe" => Kw::Unsafe,
        "as" => Kw::As,
        "fn" => Kw::Fn,
        "inout" => Kw::Inout,
        "true" => Kw::True,
        "false" => Kw::False,
        "self" => Kw::Self_,
        "dyn" => Kw::Dyn,
        "mutating" => Kw::Mutating,
        "defer" => Kw::Defer,
        _ => return None,
    })
}

/// Swift-style multiline string indentation stripping:
/// The whitespace on the closing `"""` line is removed from every preceding line,
/// and the newline immediately preceding the closing `"""` line is removed.
fn strip_multiline_indent(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    if lines.len() <= 1 {
        return normalized;
    }
    let last = lines[lines.len() - 1];
    let (content_lines, indent) = if last.chars().all(|c| c == ' ' || c == '\t') {
        (&lines[..lines.len() - 1], last)
    } else {
        (&lines[..], "")
    };
    let mut out = String::new();
    for (idx, line) in content_lines.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        if !indent.is_empty() && line.starts_with(indent) {
            out.push_str(&line[indent.len()..]);
        } else {
            out.push_str(line);
        }
    }
    out
}
