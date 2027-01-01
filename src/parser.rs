use crate::ast::*;
use crate::diag::Diag;
use crate::lexer::{Kw, Token, TokenKind};
use crate::span::{Interner, Span, Sym};

pub struct ParseOutput {
    pub program: Program,
    pub diags: Vec<Diag>,
}

pub fn parse(tokens: Vec<Token>) -> ParseOutput {
    let mut p = Parser {
        toks: tokens,
        pos: 0,
        diags: Vec::new(),
        speculating: false,
        pending: Vec::new(),
    };
    let program = p.parse_program();
    ParseOutput {
        program,
        diags: p.diags,
    }
}

/// Filter top-level declarations by `@cfg(...)` target conditions.
///
/// Supported conditions are `target_os` (aliases: `os`) and `target_arch`
/// (alias: `arch`). A bare string argument is treated as `target_os`.
/// Conditions within one attribute are ANDed; a mismatching declaration is
/// removed before name resolution and type checking.
pub fn apply_cfg(mut program: Program, interner: &Interner) -> (Program, Vec<Diag>) {
    let mut diags = Vec::new();
    program.decls.retain(|decl| {
        let attrs = match decl {
            Decl::Const { attrs, .. }
            | Decl::Var { attrs, .. }
            | Decl::Extension(ExtDecl { attrs, .. }) => attrs.as_slice(),
            Decl::Func(f) => f.attrs.as_slice(),
            Decl::Struct(s) => s.attrs.as_slice(),
            Decl::Enum(e) => e.attrs.as_slice(),
            Decl::Interface(i) => i.attrs.as_slice(),
            Decl::Module { .. }
            | Decl::Import { .. }
            | Decl::PasUses { .. }
            | Decl::Error(_) => &[],
        };
        let mut keep = true;
        for attr in attrs {
            if interner.resolve(attr.name) != "cfg" {
                continue;
            }
            if attr.args.is_empty() {
                diags.push(Diag::error(
                    "E0456",
                    "@cfg requires at least one condition",
                    attr.span,
                ));
                continue;
            }
            for arg in &attr.args {
                let label = arg
                    .label
                    .map(|l| interner.resolve(l))
                    .unwrap_or("target_os");
                let value = match &arg.value {
                    AttrVal::Str(s) => interner.resolve(*s),
                    _ => {
                        diags.push(Diag::error(
                            "E0456",
                            format!("@cfg '{label}' expects a string literal"),
                            arg.span,
                        ));
                        continue;
                    }
                };
                let matched = match label {
                    "target_os" | "os" => match value {
                        "linux" | "macos" | "windows" => value == std::env::consts::OS,
                        "unix" => cfg!(unix),
                        _ => {
                            diags.push(Diag::error(
                                "E0456",
                                format!("unknown @cfg target_os value '{value}'"),
                                arg.span,
                            ));
                            true
                        }
                    },
                    "target_arch" | "arch" => {
                        let expected = match value {
                            "amd64" => "x86_64",
                            "arm64" => "aarch64",
                            other => other,
                        };
                        if !matches!(expected, "x86_64" | "aarch64" | "x86" | "riscv64") {
                            diags.push(Diag::error(
                                "E0456",
                                format!("unknown @cfg target_arch value '{value}'"),
                                arg.span,
                            ));
                            true
                        } else {
                            expected == std::env::consts::ARCH
                        }
                    }
                    other => {
                        diags.push(Diag::error(
                            "E0456",
                            format!("unknown @cfg condition '{other}'"),
                            arg.span,
                        ));
                        true
                    }
                };
                if !matched {
                    keep = false;
                }
            }
        }
        keep
    });
    (program, diags)
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    diags: Vec<Diag>,
    speculating: bool,
    pending: Vec<Diag>,
}

impl Parser {
    fn peek(&self) -> &TokenKind {
        &self.toks[self.pos].kind
    }

    fn peek2(&self) -> &TokenKind {
        let idx = (self.pos + 1).min(self.toks.len() - 1);
        &self.toks[idx].kind
    }

    fn span(&self) -> Span {
        self.toks[self.pos].span
    }

    fn prev_span(&self) -> Span {
        if self.pos > 0 {
            self.toks[self.pos - 1].span
        } else {
            self.toks[0].span
        }
    }

    fn at(&self, kind: &TokenKind) -> bool {
        self.peek() == kind
    }

    fn bump(&mut self) -> Token {
        let tok = self.toks[self.pos].clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        tok
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind, expected_str: &str) -> Result<Token, ()> {
        if self.at(kind) {
            Ok(self.bump())
        } else {
            let code = if matches!(kind, TokenKind::Semi) {
                "E0103"
            } else {
                "E0101"
            };
            self.error(code, format!("expected '{expected_str}', found {:?}", self.peek()));
            Err(())
        }
    }

    fn expect_ident(&mut self) -> Result<(Sym, Span), ()> {
        match self.peek().clone() {
            TokenKind::Ident(sym) => {
                let sp = self.bump().span;
                Ok((sym, sp))
            }
            other => {
                self.error("E0101", format!("expected identifier, found {other:?}"));
                Err(())
            }
        }
    }

    fn error(&mut self, code: &'static str, msg: impl Into<String>) {
        if self.speculating {
            self.pending.push(Diag::error(code, msg, self.span()));
            return;
        }
        if self.diags.len() >= 100 {
            if self.diags.len() == 100 {
                self.diags.push(Diag::error(
                    "E0110",
                    "too many errors (100), aborting parse",
                    self.span(),
                ));
            }
            return;
        }
        self.diags.push(Diag::error(code, msg, self.span()));
    }

    fn eat_gt(&mut self) -> Result<Span, ()> {
        match self.peek() {
            TokenKind::Gt => Ok(self.bump().span),
            TokenKind::Shr => {
                let sp = self.toks[self.pos].span;
                self.toks[self.pos].kind = TokenKind::Gt;
                Ok(sp)
            }
            TokenKind::GtEq => {
                let sp = self.toks[self.pos].span;
                self.toks[self.pos].kind = TokenKind::Eq;
                Ok(sp)
            }
            other => {
                let msg = format!("expected '>', found {other:?}");
                self.error("E0101", msg);
                Err(())
            }
        }
    }

    fn parse_program(&mut self) -> Program {
        let mut decls = Vec::new();
        while !self.at(&TokenKind::Eof) && self.diags.len() <= 100 {
            let start_pos = self.pos;
            match self.parse_top_decl() {
                Ok(d) => decls.push(d),
                Err(()) => {
                    let sp = self.span();
                    self.sync_decl();
                    if self.pos == start_pos && !self.at(&TokenKind::Eof) {
                        self.bump();
                    }
                    decls.push(Decl::Error(sp));
                }
            }
        }
        Program { decls }
    }

    fn sync_decl(&mut self) {
        let mut depth = 0usize;
        while !self.at(&TokenKind::Eof) {
            match self.peek() {
                TokenKind::LBrace => {
                    depth += 1;
                    self.bump();
                }
                TokenKind::RBrace => {
                    if depth > 0 {
                        depth -= 1;
                        self.bump();
                    } else {
                        break;
                    }
                }
                TokenKind::Semi if depth == 0 => {
                    self.bump();
                    break;
                }
                TokenKind::Kw(
                    Kw::Module
                    | Kw::Import
                    | Kw::Typealias
                    | Kw::Const
                    | Kw::Var
                    | Kw::Func
                    | Kw::Struct
                    | Kw::Enum
                    | Kw::Interface
                    | Kw::Extension,
                )
                | TokenKind::At
                    if depth == 0 =>
                {
                    break;
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    fn sync_stmt(&mut self) {
        let mut depth = 0usize;
        while !self.at(&TokenKind::Eof) {
            match self.peek() {
                TokenKind::LBrace => {
                    depth += 1;
                    self.bump();
                }
                TokenKind::RBrace => {
                    if depth > 0 {
                        depth -= 1;
                        self.bump();
                    } else {
                        break;
                    }
                }
                TokenKind::Semi if depth == 0 => {
                    self.bump();
                    break;
                }
                TokenKind::Kw(
                    Kw::Let
                    | Kw::Var
                    | Kw::If
                    | Kw::While
                    | Kw::For
                    | Kw::Match
                    | Kw::Return
                    | Kw::Break
                    | Kw::Continue
                    | Kw::Unsafe
                    | Kw::Defer,
                )
                | TokenKind::PasBlock(..)
                    if depth == 0 =>
                {
                    break;
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    fn parse_attrs(&mut self) -> Result<Vec<Attr>, ()> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::At) {
            let lo = self.bump().span;
            let (name, name_sp) = self.expect_ident()?;
            let mut args = Vec::new();
            let mut hi = name_sp;
            if self.eat(&TokenKind::LParen) {
                while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                    let arg_lo = self.span();
                    let label = if matches!(self.peek(), TokenKind::Ident(_))
                        && matches!(self.peek2(), TokenKind::Colon)
                    {
                        let (l, _) = self.expect_ident()?;
                        self.bump(); // :
                        Some(l)
                    } else {
                        None
                    };
                    let val = match self.peek().clone() {
                        TokenKind::IntLit(n) => {
                            self.bump();
                            AttrVal::Int(n)
                        }
                        TokenKind::StrLit(s) => {
                            self.bump();
                            AttrVal::Str(s)
                        }
                        TokenKind::Ident(s) => {
                            self.bump();
                            AttrVal::Ident(s)
                        }
                        other => {
                            self.error("E0101", format!("expected attribute value, found {other:?}"));
                            return Err(());
                        }
                    };
                    let arg_sp = arg_lo.merge(self.prev_span());
                    args.push(AttrArg {
                        label,
                        value: val,
                        span: arg_sp,
                    });
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                hi = self.expect(&TokenKind::RParen, ")")?.span;
            }
            attrs.push(Attr {
                name,
                args,
                span: lo.merge(hi),
            });
        }
        Ok(attrs)
    }

    fn parse_top_decl(&mut self) -> Result<Decl, ()> {
        let attrs = self.parse_attrs()?;
        match self.peek() {
            TokenKind::Semi if attrs.len() == 1 => {
                let hi = self.bump().span;
                let attr = &attrs[0];
                let mut units = Vec::new();
                for arg in &attr.args {
                    if let AttrVal::Str(s) = arg.value {
                        units.push(s);
                    }
                }
                Ok(Decl::PasUses {
                    units,
                    span: attr.span.merge(hi),
                })
            }
            TokenKind::Kw(Kw::Module) => {
                let lo = self.bump().span;
                let (name, _) = self.expect_ident()?;
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Decl::Module {
                    name,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Kw(Kw::Import) => {
                let lo = self.bump().span;
                let mut modules = Vec::new();
                loop {
                    let (m, _) = self.expect_ident()?;
                    modules.push(m);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Decl::Import {
                    modules,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Kw(Kw::Const) => {
                let lo = self.bump().span;
                let (name, _) = self.expect_ident()?;
                self.expect(&TokenKind::Colon, ":")?;
                let ty = self.parse_type()?;
                self.expect(&TokenKind::Eq, "=")?;
                let value = self.parse_expr()?;
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Decl::Const {
                    attrs,
                    name,
                    ty,
                    value,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Kw(Kw::Var) => {
                let lo = self.bump().span;
                let (name, _) = self.expect_ident()?;
                self.expect(&TokenKind::Colon, ":")?;
                let ty = self.parse_type()?;
                let init = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Decl::Var {
                    attrs,
                    name,
                    ty,
                    init,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Kw(Kw::Func) => Ok(Decl::Func(self.parse_func_decl(attrs)?)),
            TokenKind::Kw(Kw::Struct) => Ok(Decl::Struct(self.parse_struct_decl(attrs)?)),
            TokenKind::Kw(Kw::Enum) => Ok(Decl::Enum(self.parse_enum_decl(attrs)?)),
            TokenKind::Kw(Kw::Interface) => Ok(Decl::Interface(self.parse_interface_decl(attrs)?)),
            TokenKind::Kw(Kw::Extension) => Ok(Decl::Extension(self.parse_ext_decl(attrs)?)),
            other => {
                if !attrs.is_empty() {
                    self.error("E0107", "attribute must be followed by a declaration");
                } else {
                    self.error("E0101", format!("expected top-level declaration, found {other:?}"));
                }
                Err(())
            }
        }
    }

    fn parse_generics(&mut self) -> Result<Vec<GenericParam>, ()> {
        if !self.eat(&TokenKind::Lt) {
            return Ok(Vec::new());
        }
        let mut params = Vec::new();
        while !self.at(&TokenKind::Gt)
            && !self.at(&TokenKind::Shr)
            && !self.at(&TokenKind::GtEq)
            && !self.at(&TokenKind::Eof)
        {
            let is_const = self.eat(&TokenKind::Kw(Kw::Const));
            let (name, lo) = self.expect_ident()?;
            let mut hi = lo;
            let constraint = if self.eat(&TokenKind::Colon) {
                let (c, csp) = self.expect_ident()?;
                hi = csp;
                Some(c)
            } else {
                None
            };
            params.push(GenericParam {
                name,
                constraint,
                is_const,
                span: lo.merge(hi),
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.eat_gt()?;
        Ok(params)
    }

    fn parse_func_decl(&mut self, attrs: Vec<Attr>) -> Result<FuncDecl, ()> {
        let lo = self.expect(&TokenKind::Kw(Kw::Func), "func")?.span;
        let (name, _) = self.expect_ident()?;
        let generics = self.parse_generics()?;
        self.expect(&TokenKind::LParen, "(")?;
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
            let p_lo = self.span();
            let mut passing = if self.eat(&TokenKind::Kw(Kw::Inout)) {
                Passing::InOut
            } else if self.eat(&TokenKind::Kw(Kw::Const)) {
                Passing::Const
            } else {
                Passing::Value
            };
            let (p_name, _) = self.expect_ident()?;
            self.expect(&TokenKind::Colon, ":")?;
            if passing == Passing::Value {
                if self.eat(&TokenKind::Kw(Kw::Inout)) {
                    passing = Passing::InOut;
                } else if self.eat(&TokenKind::Kw(Kw::Const)) {
                    passing = Passing::Const;
                }
            }
            let p_ty = self.parse_type()?;
            let p_hi = p_ty.span();
            params.push(Param {
                passing,
                name: p_name,
                ty: p_ty,
                span: p_lo.merge(p_hi),
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, ")")?;
        let ret = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let (body, hi) = if self.eat(&TokenKind::Semi) {
            (None, self.prev_span())
        } else {
            let b = self.parse_block()?;
            let sp = b.span;
            (Some(b), sp)
        };
        Ok(FuncDecl {
            attrs,
            name,
            generics,
            params,
            ret,
            body,
            span: lo.merge(hi),
        })
    }

    fn parse_interface_decl(&mut self, attrs: Vec<Attr>) -> Result<InterfaceDecl, ()> {
        let lo = self.expect(&TokenKind::Kw(Kw::Interface), "interface")?.span;
        let (name, _) = self.expect_ident()?;
        self.expect(&TokenKind::LBrace, "{")?;
        let mut methods = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let m_attrs = self.parse_attrs()?;
            let m_lo = self.span();
            let is_mutating = self.eat(&TokenKind::Kw(Kw::Mutating));
            self.expect(&TokenKind::Kw(Kw::Func), "func")?;
            let (m_name, _) = self.expect_ident()?;
            self.expect(&TokenKind::LParen, "(")?;
            let mut params = Vec::new();
            while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                let p_lo = self.span();
                let mut passing = if self.eat(&TokenKind::Kw(Kw::Inout)) {
                    Passing::InOut
                } else if self.eat(&TokenKind::Kw(Kw::Const)) {
                    Passing::Const
                } else {
                    Passing::Value
                };
                let (p_name, _) = self.expect_ident()?;
                self.expect(&TokenKind::Colon, ":")?;
                if passing == Passing::Value {
                    if self.eat(&TokenKind::Kw(Kw::Inout)) {
                        passing = Passing::InOut;
                    } else if self.eat(&TokenKind::Kw(Kw::Const)) {
                        passing = Passing::Const;
                    }
                }
                let p_ty = self.parse_type()?;
                let p_hi = p_ty.span();
                params.push(Param {
                    passing,
                    name: p_name,
                    ty: p_ty,
                    span: p_lo.merge(p_hi),
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RParen, ")")?;
            let ret = if self.eat(&TokenKind::Arrow) {
                Some(self.parse_type()?)
            } else {
                None
            };
            let m_hi = self.expect(&TokenKind::Semi, ";")?.span;
            methods.push(FuncSigDecl {
                attrs: m_attrs,
                is_mutating,
                name: m_name,
                params,
                ret,
                span: m_lo.merge(m_hi),
            });
        }
        let hi = self.expect(&TokenKind::RBrace, "}")?.span;
        Ok(InterfaceDecl {
            attrs,
            name,
            methods,
            span: lo.merge(hi),
        })
    }

    fn parse_ext_decl(&mut self, attrs: Vec<Attr>) -> Result<ExtDecl, ()> {
        let lo = self.expect(&TokenKind::Kw(Kw::Extension), "extension")?.span;
        let target = self.parse_type()?;
        self.expect(&TokenKind::LBrace, "{")?;
        let mut methods = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let m_attrs = self.parse_attrs()?;
            let m_lo = self.span();
            let is_mutating = self.eat(&TokenKind::Kw(Kw::Mutating));
            let func = self.parse_func_decl(m_attrs.clone())?;
            let sp = m_lo.merge(func.span);
            methods.push(MethodDecl {
                attrs: m_attrs,
                is_mutating,
                func,
                span: sp,
            });
        }
        let hi = self.expect(&TokenKind::RBrace, "}")?.span;
        Ok(ExtDecl {
            attrs,
            target,
            methods,
            span: lo.merge(hi),
        })
    }

    fn parse_struct_decl(&mut self, attrs: Vec<Attr>) -> Result<StructDecl, ()> {
        let lo = self.expect(&TokenKind::Kw(Kw::Struct), "struct")?.span;
        let (name, _) = self.expect_ident()?;
        let generics = self.parse_generics()?;
        let mut ifaces = Vec::new();
        if self.eat(&TokenKind::Colon) {
            loop {
                let (iface, _) = self.expect_ident()?;
                ifaces.push(iface);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        if self.eat(&TokenKind::Semi) {
            return Ok(StructDecl {
                attrs,
                name,
                generics,
                ifaces,
                fields: Vec::new(),
                methods: Vec::new(),
                span: lo.merge(self.prev_span()),
            });
        }
        self.expect(&TokenKind::LBrace, "{")?;
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let m_attrs = self.parse_attrs()?;
            if self.at(&TokenKind::Kw(Kw::Mutating)) || self.at(&TokenKind::Kw(Kw::Func)) {
                let m_lo = self.span();
                let is_mutating = self.eat(&TokenKind::Kw(Kw::Mutating));
                let func = self.parse_func_decl(m_attrs.clone())?;
                let sp = m_lo.merge(func.span);
                methods.push(MethodDecl {
                    attrs: m_attrs,
                    is_mutating,
                    func,
                    span: sp,
                });
            } else if matches!(self.peek(), TokenKind::Ident(_)) {
                let (f_name, f_lo) = self.expect_ident()?;
                self.expect(&TokenKind::Colon, ":")?;
                let f_ty = self.parse_type()?;
                let init = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                let f_hi = self.expect(&TokenKind::Semi, ";")?.span;
                fields.push(FieldDecl {
                    name: f_name,
                    ty: f_ty,
                    init,
                    span: f_lo.merge(f_hi),
                });
            } else {
                self.error("E0101", format!("expected struct member, found {:?}", self.peek()));
                return Err(());
            }
        }
        let hi = self.expect(&TokenKind::RBrace, "}")?.span;
        Ok(StructDecl {
            attrs,
            name,
            generics,
            ifaces,
            fields,
            methods,
            span: lo.merge(hi),
        })
    }

    fn parse_enum_decl(&mut self, attrs: Vec<Attr>) -> Result<EnumDecl, ()> {
        let lo = self.expect(&TokenKind::Kw(Kw::Enum), "enum")?.span;
        let (name, _) = self.expect_ident()?;
        self.expect(&TokenKind::LBrace, "{")?;
        let mut cases = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let (c_name, c_lo) = self.expect_ident()?;
            let mut c_hi = c_lo;
            let mut payload = Vec::new();
            let mut discr = None;
            if self.eat(&TokenKind::LParen) {
                while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                    payload.push(self.parse_type()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                c_hi = self.expect(&TokenKind::RParen, ")")?.span;
            } else if self.eat(&TokenKind::Eq) {
                match self.peek().clone() {
                    TokenKind::IntLit(n) => {
                        c_hi = self.bump().span;
                        discr = Some(n);
                    }
                    other => {
                        self.error("E0101", format!("expected integer literal, found {other:?}"));
                        return Err(());
                    }
                }
            }
            cases.push(EnumCase {
                name: c_name,
                payload,
                discr,
                span: c_lo.merge(c_hi),
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let hi = self.expect(&TokenKind::RBrace, "}")?.span;
        Ok(EnumDecl {
            attrs,
            name,
            cases,
            span: lo.merge(hi),
        })
    }

    fn parse_type(&mut self) -> Result<TypeExpr, ()> {
        let mut ty = match self.peek().clone() {
            TokenKind::IntLit(v) => {
                let sp = self.bump().span;
                TypeExpr::ConstArg { value: v, span: sp }
            }
            TokenKind::At => {
                // @realtime func(...) -> T
                let lo = self.bump().span;
                let (_attr_name, _) = self.expect_ident()?;
                self.parse_func_type(true, lo)?
            }
            TokenKind::Kw(Kw::Func) => {
                let lo = self.span();
                self.parse_func_type(false, lo)?
            }
            TokenKind::Kw(Kw::Dyn) => {
                let lo = self.bump().span;
                let (iface, hi) = self.expect_ident()?;
                TypeExpr::Dyn {
                    iface,
                    span: lo.merge(hi),
                }
            }
            TokenKind::Ident(_) => {
                let (first, lo) = self.expect_ident()?;
                let mut path = vec![first];
                let mut hi = lo;
                while self.eat(&TokenKind::Dot) {
                    let (seg, sp) = self.expect_ident()?;
                    path.push(seg);
                    hi = sp;
                }
                let mut args = Vec::new();
                if self.eat(&TokenKind::Lt) {
                    while !self.at(&TokenKind::Gt)
                        && !self.at(&TokenKind::Shr)
                        && !self.at(&TokenKind::GtEq)
                        && !self.at(&TokenKind::Eof)
                    {
                        if let TokenKind::IntLit(v) = self.peek().clone() {
                            let sp = self.bump().span;
                            args.push(TypeExpr::ConstArg { value: v, span: sp });
                        } else {
                            args.push(self.parse_type()?);
                        }
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    hi = self.eat_gt()?;
                }
                TypeExpr::Named {
                    path,
                    args,
                    span: lo.merge(hi),
                }
            }
            TokenKind::LBracket => {
                let lo = self.bump().span;
                let elem = self.parse_type()?;
                let len = if self.eat(&TokenKind::Semi) {
                    Some(Box::new(self.parse_expr()?))
                } else {
                    None
                };
                let hi = self.expect(&TokenKind::RBracket, "]")?.span;
                TypeExpr::Array {
                    elem: Box::new(elem),
                    len,
                    span: lo.merge(hi),
                }
            }
            other => {
                self.error("E0109", format!("expected a type, found {other:?}"));
                return Err(());
            }
        };

        while self.eat(&TokenKind::Question) {
            let sp = ty.span().merge(self.prev_span());
            ty = TypeExpr::Optional {
                inner: Box::new(ty),
                span: sp,
            };
        }
        Ok(ty)
    }

    fn parse_func_type(&mut self, is_realtime: bool, lo: Span) -> Result<TypeExpr, ()> {
        self.expect(&TokenKind::Kw(Kw::Func), "func")?;
        self.expect(&TokenKind::LParen, "(")?;
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
            params.push(self.parse_type()?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let mut hi = self.expect(&TokenKind::RParen, ")")?.span;
        let ret = if self.eat(&TokenKind::Arrow) {
            let r = self.parse_type()?;
            hi = r.span();
            Some(Box::new(r))
        } else {
            None
        };
        Ok(TypeExpr::Func {
            is_realtime,
            params,
            ret,
            span: lo.merge(hi),
        })
    }

    fn parse_block(&mut self) -> Result<Block, ()> {
        let lo = self.expect(&TokenKind::LBrace, "{")?.span;
        let mut stmts = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) && self.diags.len() <= 100 {
            let start_pos = self.pos;
            match self.parse_stmt() {
                Ok(s) => stmts.push(s),
                Err(()) => {
                    let sp = self.span();
                    self.sync_stmt();
                    if self.pos == start_pos && !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
                        self.bump();
                    }
                    stmts.push(Stmt::Error(sp));
                }
            }
        }
        let hi = self.expect(&TokenKind::RBrace, "}")?.span;
        Ok(Block {
            stmts,
            span: lo.merge(hi),
        })
    }

    fn parse_stmt(&mut self) -> Result<Stmt, ()> {
        match self.peek().clone() {
            TokenKind::Kw(Kw::Let) => {
                let lo = self.bump().span;
                let (name, _) = self.expect_ident()?;
                let ty = if self.eat(&TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                let init = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Stmt::Let {
                    name,
                    ty,
                    init,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Kw(Kw::Var) => {
                let lo = self.bump().span;
                let (name, _) = self.expect_ident()?;
                self.expect(&TokenKind::Colon, ":")?;
                let ty = self.parse_type()?;
                let init = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Stmt::Var {
                    name,
                    ty,
                    init,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Kw(Kw::If) => self.parse_if_stmt(),
            TokenKind::Kw(Kw::While) => {
                let lo = self.bump().span;
                let cond = self.parse_expr()?;
                let body = self.parse_block()?;
                let hi = body.span;
                Ok(Stmt::While {
                    cond,
                    body,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Kw(Kw::For) => {
                let lo = self.bump().span;
                let (var, _) = self.expect_ident()?;
                let var_ty = if self.eat(&TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                self.expect(&TokenKind::Kw(Kw::In), "in")?;
                let iter = self.parse_expr()?;
                let body = self.parse_block()?;
                let hi = body.span;
                Ok(Stmt::For {
                    var,
                    var_ty,
                    iter,
                    body,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Kw(Kw::Match) => self.parse_match_stmt(),
            TokenKind::Kw(Kw::Return) => {
                let lo = self.bump().span;
                let value = if self.at(&TokenKind::Semi) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Stmt::Return {
                    value,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Kw(Kw::Break) => {
                let lo = self.bump().span;
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Stmt::Break(lo.merge(hi)))
            }
            TokenKind::Kw(Kw::Continue) => {
                let lo = self.bump().span;
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Stmt::Continue(lo.merge(hi)))
            }
            TokenKind::Kw(Kw::Unsafe) => {
                let lo = self.bump().span;
                let body = self.parse_block()?;
                let hi = body.span;
                Ok(Stmt::Unsafe {
                    body,
                    span: lo.merge(hi),
                })
            }
            TokenKind::PasBlock(code, body_span) => {
                let sp = self.bump().span;
                Ok(Stmt::Pas {
                    code,
                    body_span,
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::Defer) => {
                let lo = self.bump().span;
                let expr = self.parse_expr()?;
                let hi = self.expect(&TokenKind::Semi, ";")?.span;
                Ok(Stmt::Defer {
                    expr: Box::new(expr),
                    span: lo.merge(hi),
                })
            }
            TokenKind::LBrace => Ok(Stmt::Block(self.parse_block()?)),
            _ => {
                let lhs = self.parse_expr()?;
                if let Some(op) = self.eat_assign_op() {
                    let rhs = self.parse_expr()?;
                    let hi = self.expect(&TokenKind::Semi, ";")?.span;
                    let span = lhs.span().merge(hi);
                    Ok(Stmt::Assign { lhs, op, rhs, span })
                } else {
                    let hi = self.expect(&TokenKind::Semi, ";")?.span;
                    let span = lhs.span().merge(hi);
                    Ok(Stmt::Expr { expr: lhs, span })
                }
            }
        }
    }

    fn parse_if_stmt(&mut self) -> Result<Stmt, ()> {
        let lo = self.expect(&TokenKind::Kw(Kw::If), "if")?.span;
        let cond = self.parse_expr()?;
        let then_blk = self.parse_block()?;
        let mut hi = then_blk.span;
        let else_blk = if self.eat(&TokenKind::Kw(Kw::Else)) {
            if self.at(&TokenKind::Kw(Kw::If)) {
                let elif = self.parse_if_stmt()?;
                if let Stmt::If { span, .. } = &elif {
                    hi = *span;
                }
                Some(Box::new(elif))
            } else {
                let b = self.parse_block()?;
                hi = b.span;
                Some(Box::new(Stmt::Block(b)))
            }
        } else {
            None
        };
        Ok(Stmt::If {
            cond,
            then_blk,
            else_blk,
            span: lo.merge(hi),
        })
    }

    fn parse_match_stmt(&mut self) -> Result<Stmt, ()> {
        let lo = self.expect(&TokenKind::Kw(Kw::Match), "match")?.span;
        let scrutinee = self.parse_expr()?;
        self.expect(&TokenKind::LBrace, "{")?;
        let mut arms = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let pat = self.parse_pattern()?;
            let a_lo = pat.span();
            self.expect(&TokenKind::FatArrow, "=>")?;
            let body = if self.at(&TokenKind::LBrace) {
                self.parse_block()?
            } else {
                let e = self.parse_expr()?;
                let semi = self.expect(&TokenKind::Semi, ";")?.span;
                let sp = e.span().merge(semi);
                Block {
                    stmts: vec![Stmt::Expr { expr: e, span: sp }],
                    span: sp,
                }
            };
            let a_hi = body.span;
            arms.push(MatchArm {
                pattern: pat,
                body,
                span: a_lo.merge(a_hi),
            });
            let _ = self.eat(&TokenKind::Comma);
        }
        let hi = self.expect(&TokenKind::RBrace, "}")?.span;
        Ok(Stmt::Match {
            scrutinee,
            arms,
            span: lo.merge(hi),
        })
    }

    fn parse_pattern(&mut self) -> Result<Pattern, ()> {
        let first = self.parse_pattern_atom()?;
        if !self.at(&TokenKind::Pipe) {
            return Ok(first);
        }
        let mut pats = vec![first];
        while self.eat(&TokenKind::Pipe) {
            pats.push(self.parse_pattern_atom()?);
        }
        let sp = pats.first().unwrap().span().merge(pats.last().unwrap().span());
        Ok(Pattern::Or { pats, span: sp })
    }

    fn parse_pattern_atom(&mut self) -> Result<Pattern, ()> {
        match self.peek().clone() {
            TokenKind::Underscore => {
                let sp = self.bump().span;
                Ok(Pattern::Wildcard(sp))
            }
            TokenKind::Kw(Kw::Let) => {
                let lo = self.bump().span;
                let (name, hi) = self.expect_ident()?;
                Ok(Pattern::Bind {
                    name,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Ident(_) => {
                let (first, lo) = self.expect_ident()?;
                let mut segments = vec![first];
                let mut hi = lo;
                while self.eat(&TokenKind::Dot) {
                    let (seg, sp) = self.expect_ident()?;
                    segments.push(seg);
                    hi = sp;
                }
                let mut args = Vec::new();
                let mut has_parens = false;
                if self.eat(&TokenKind::LParen) {
                    has_parens = true;
                    while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                        args.push(self.parse_pattern()?);
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    hi = self.expect(&TokenKind::RParen, ")")?.span;
                }
                Ok(Pattern::Path {
                    segments,
                    args,
                    has_parens,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Minus => {
                let lo = self.bump().span;
                match self.peek().clone() {
                    TokenKind::IntLit(v) => {
                        let hi = self.bump().span;
                        Ok(Pattern::Int {
                            value: v,
                            neg: true,
                            span: lo.merge(hi),
                        })
                    }
                    other => {
                        self.error("E0108", format!("expected integer literal after '-', found {other:?}"));
                        Err(())
                    }
                }
            }
            TokenKind::IntLit(v) => {
                let sp = self.bump().span;
                Ok(Pattern::Int {
                    value: v,
                    neg: false,
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::True) => {
                let sp = self.bump().span;
                Ok(Pattern::Bool {
                    value: true,
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::False) => {
                let sp = self.bump().span;
                Ok(Pattern::Bool {
                    value: false,
                    span: sp,
                })
            }
            other => {
                self.error("E0108", format!("expected a pattern, found {other:?}"));
                Err(())
            }
        }
    }

    fn eat_assign_op(&mut self) -> Option<AssignOp> {
        let op = match self.peek() {
            TokenKind::Eq => AssignOp::Assign,
            TokenKind::PlusEq => AssignOp::AddAssign,
            TokenKind::MinusEq => AssignOp::SubAssign,
            TokenKind::StarEq => AssignOp::MulAssign,
            TokenKind::SlashEq => AssignOp::DivAssign,
            TokenKind::PercentEq => AssignOp::ModAssign,
            TokenKind::AmpEq => AssignOp::BitAndAssign,
            TokenKind::PipeEq => AssignOp::BitOrAssign,
            TokenKind::CaretEq => AssignOp::BitXorAssign,
            TokenKind::ShlEq => AssignOp::ShlAssign,
            TokenKind::ShrEq => AssignOp::ShrAssign,
            _ => return None,
        };
        self.bump();
        Some(op)
    }

    // Expressions (precedence climbing)
    fn parse_expr(&mut self) -> Result<Expr, ()> {
        self.parse_coalesce()
    }

    fn parse_coalesce(&mut self) -> Result<Expr, ()> {
        let lhs = self.parse_logor()?;
        if self.eat(&TokenKind::QuestionQuestion) {
            let rhs = self.parse_coalesce()?; // right-associative
            let sp = lhs.span().merge(rhs.span());
            Ok(Expr::Binary {
                op: BinOp::Coalesce,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: sp,
            })
        } else {
            Ok(lhs)
        }
    }

    fn parse_logor(&mut self) -> Result<Expr, ()> {
        let mut lhs = self.parse_logand()?;
        while self.eat(&TokenKind::PipePipe) {
            let rhs = self.parse_logand()?;
            let sp = lhs.span().merge(rhs.span());
            lhs = Expr::Binary {
                op: BinOp::Or,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_logand(&mut self) -> Result<Expr, ()> {
        let mut lhs = self.parse_bitor()?;
        while self.eat(&TokenKind::AmpAmp) {
            let rhs = self.parse_bitor()?;
            let sp = lhs.span().merge(rhs.span());
            lhs = Expr::Binary {
                op: BinOp::And,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_bitor(&mut self) -> Result<Expr, ()> {
        let mut lhs = self.parse_bitxor()?;
        while self.eat(&TokenKind::Pipe) {
            let rhs = self.parse_bitxor()?;
            let sp = lhs.span().merge(rhs.span());
            lhs = Expr::Binary {
                op: BinOp::BitOr,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_bitxor(&mut self) -> Result<Expr, ()> {
        let mut lhs = self.parse_bitand()?;
        while self.eat(&TokenKind::Caret) {
            let rhs = self.parse_bitand()?;
            let sp = lhs.span().merge(rhs.span());
            lhs = Expr::Binary {
                op: BinOp::BitXor,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_bitand(&mut self) -> Result<Expr, ()> {
        let mut lhs = self.parse_equality()?;
        while self.eat(&TokenKind::Amp) {
            let rhs = self.parse_equality()?;
            let sp = lhs.span().merge(rhs.span());
            lhs = Expr::Binary {
                op: BinOp::BitAnd,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_equality(&mut self) -> Result<Expr, ()> {
        let lhs = self.parse_range()?;
        let op = match self.peek() {
            TokenKind::EqEq => BinOp::Eq,
            TokenKind::BangEq => BinOp::Ne,
            TokenKind::Lt => BinOp::Lt,
            TokenKind::Gt => BinOp::Gt,
            TokenKind::LtEq => BinOp::Le,
            TokenKind::GtEq => BinOp::Ge,
            _ => return Ok(lhs),
        };
        self.bump();
        let rhs = self.parse_range()?;
        let sp = lhs.span().merge(rhs.span());
        Ok(Expr::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            span: sp,
        })
    }

    fn parse_range(&mut self) -> Result<Expr, ()> {
        let lhs = self.parse_shift()?;
        let inclusive = match self.peek() {
            TokenKind::DotDotLt => false,
            TokenKind::DotDotDot => true,
            _ => return Ok(lhs),
        };
        self.bump();
        let rhs = self.parse_shift()?;
        let sp = lhs.span().merge(rhs.span());
        Ok(Expr::Range {
            start: Box::new(lhs),
            end: Box::new(rhs),
            inclusive,
            span: sp,
        })
    }

    fn parse_shift(&mut self) -> Result<Expr, ()> {
        let mut lhs = self.parse_additive()?;
        loop {
            let op = match self.peek() {
                TokenKind::Shl => BinOp::Shl,
                TokenKind::Shr => BinOp::Shr,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_additive()?;
            let sp = lhs.span().merge(rhs.span());
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_additive(&mut self) -> Result<Expr, ()> {
        let mut lhs = self.parse_multiplicative()?;
        loop {
            let op = match self.peek() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_multiplicative()?;
            let sp = lhs.span().merge(rhs.span());
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, ()> {
        let mut lhs = self.parse_cast()?;
        loop {
            let op = match self.peek() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_cast()?;
            let sp = lhs.span().merge(rhs.span());
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_cast(&mut self) -> Result<Expr, ()> {
        let mut expr = self.parse_unary()?;
        while self.eat(&TokenKind::Kw(Kw::As)) {
            let ty = self.parse_type()?;
            let sp = expr.span().merge(ty.span());
            expr = Expr::Cast {
                expr: Box::new(expr),
                ty,
                span: sp,
            };
        }
        Ok(expr)
    }

    fn parse_unary(&mut self) -> Result<Expr, ()> {
        let op = match self.peek() {
            TokenKind::Minus => UnOp::Neg,
            TokenKind::Bang => UnOp::Not,
            TokenKind::Tilde => UnOp::BitNot,
            TokenKind::Amp => UnOp::Addr,
            _ => return self.parse_postfix(),
        };
        let lo = self.bump().span;
        let operand = self.parse_unary()?;
        let sp = lo.merge(operand.span());
        Ok(Expr::Unary {
            op,
            operand: Box::new(operand),
            span: sp,
        })
    }

    fn try_generic_args(&mut self) -> Option<Vec<TypeExpr>> {
        if self.speculating || !self.at(&TokenKind::Lt) {
            return None;
        }
        let ck_pos = self.pos;
        let ck_toks = self.toks.clone();
        self.speculating = true;
        self.pending.clear();

        self.bump(); // <
        let mut args = Vec::new();
        let mut ok = true;
        loop {
            match self.parse_type() {
                Ok(t) => args.push(t),
                Err(()) => {
                    ok = false;
                    break;
                }
            }
            if self.eat(&TokenKind::Comma) {
                if matches!(self.peek(), TokenKind::Gt | TokenKind::Shr | TokenKind::GtEq) {
                    break;
                }
                continue;
            }
            break;
        }
        if ok && self.eat_gt().is_ok() && self.at(&TokenKind::LParen) {
            self.speculating = false;
            self.diags.append(&mut self.pending);
            Some(args)
        } else {
            self.speculating = false;
            self.pos = ck_pos;
            self.toks = ck_toks;
            self.pending.clear();
            None
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, ()> {
        let mut expr = self.parse_primary()?;
        loop {
            let mut generics = Vec::new();
            let can_have_generics = matches!(expr, Expr::Ident { .. } | Expr::Member { .. });
            if can_have_generics {
                if self.at(&TokenKind::ColonColon) && matches!(self.peek2(), TokenKind::Lt) {
                    self.bump(); // ::
                    self.bump(); // <
                    while !matches!(
                        self.peek(),
                        TokenKind::Gt | TokenKind::Shr | TokenKind::GtEq | TokenKind::Eof
                    ) {
                        generics.push(self.parse_type()?);
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.eat_gt()?;
                } else if self.at(&TokenKind::Lt) {
                    if let Some(g) = self.try_generic_args() {
                        generics = g;
                    }
                }
            }

            match self.peek() {
                TokenKind::LParen => {
                    self.bump();
                    let mut args = Vec::new();
                    while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                        let a_lo = self.span();
                        let label = if matches!(self.peek(), TokenKind::Ident(_))
                            && matches!(self.peek2(), TokenKind::Colon)
                        {
                            let (l, _) = self.expect_ident()?;
                            self.bump();
                            Some(l)
                        } else {
                            None
                        };
                        let value = self.parse_expr()?;
                        let sp = a_lo.merge(value.span());
                        args.push(Arg {
                            label,
                            value,
                            span: sp,
                        });
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    let hi = self.expect(&TokenKind::RParen, ")")?.span;
                    let sp = expr.span().merge(hi);
                    expr = Expr::Call {
                        callee: Box::new(expr),
                        generics,
                        args,
                        span: sp,
                    };
                }
                TokenKind::LBracket => {
                    self.bump();
                    let index = self.parse_expr()?;
                    let hi = self.expect(&TokenKind::RBracket, "]")?.span;
                    let sp = expr.span().merge(hi);
                    expr = Expr::Index {
                        base: Box::new(expr),
                        index: Box::new(index),
                        span: sp,
                    };
                }
                TokenKind::Dot => {
                    self.bump();
                    let (name, hi) = self.expect_ident()?;
                    let sp = expr.span().merge(hi);
                    expr = Expr::Member {
                        base: Box::new(expr),
                        name,
                        span: sp,
                    };
                }
                TokenKind::Bang => {
                    let hi = self.bump().span;
                    let sp = expr.span().merge(hi);
                    expr = Expr::Unwrap {
                        operand: Box::new(expr),
                        span: sp,
                    };
                }
                TokenKind::Question => {
                    let hi = self.bump().span;
                    let sp = expr.span().merge(hi);
                    expr = Expr::Propagate {
                        operand: Box::new(expr),
                        span: sp,
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, ()> {
        match self.peek().clone() {
            TokenKind::IntLit(v) => {
                let sp = self.bump().span;
                Ok(Expr::Int { value: v, span: sp })
            }
            TokenKind::FloatLit { value, raw, width } => {
                let sp = self.bump().span;
                Ok(Expr::Float {
                    value,
                    raw,
                    width,
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::True) => {
                let sp = self.bump().span;
                Ok(Expr::Bool {
                    value: true,
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::False) => {
                let sp = self.bump().span;
                Ok(Expr::Bool {
                    value: false,
                    span: sp,
                })
            }
            TokenKind::StrLit(s) => {
                let sp = self.bump().span;
                Ok(Expr::Str { value: s, span: sp })
            }
            TokenKind::ByteStrLit(s) => {
                let sp = self.bump().span;
                Ok(Expr::ByteStr { value: s, span: sp })
            }
            TokenKind::StrInterpStart(first_text) => {
                let lo = self.bump().span;
                let mut parts = vec![StrInterpPart::Lit(first_text)];
                let mut hi = lo;
                loop {
                    let expr = self.parse_expr()?;
                    match self.peek().clone() {
                        TokenKind::StrInterpMid { spec, text } => {
                            hi = self.bump().span;
                            parts.push(StrInterpPart::Expr {
                                expr: Box::new(expr),
                                spec,
                            });
                            parts.push(StrInterpPart::Lit(text));
                        }
                        TokenKind::StrInterpEnd { spec, text } => {
                            hi = self.bump().span;
                            parts.push(StrInterpPart::Expr {
                                expr: Box::new(expr),
                                spec,
                            });
                            parts.push(StrInterpPart::Lit(text));
                            break;
                        }
                        other => {
                            self.error(
                                "E0101",
                                format!("expected end of string interpolation, found {:?}", other),
                            );
                            break;
                        }
                    }
                }
                Ok(Expr::StrInterp {
                    parts,
                    span: lo.merge(hi),
                })
            }
            TokenKind::Ident(name) => {
                let sp = self.bump().span;
                Ok(Expr::Ident { name, span: sp })
            }
            TokenKind::LParen => {
                self.bump();
                let e = self.parse_expr()?;
                self.expect(&TokenKind::RParen, ")")?;
                Ok(e)
            }
            TokenKind::Kw(Kw::Fn) => {
                let lo = self.bump().span;
                self.expect(&TokenKind::LParen, "(")?;
                let mut params = Vec::new();
                while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                    let p_lo = self.span();
                    let mut passing = if self.eat(&TokenKind::Kw(Kw::Inout)) {
                        Passing::InOut
                    } else if self.eat(&TokenKind::Kw(Kw::Const)) {
                        Passing::Const
                    } else {
                        Passing::Value
                    };
                    let (p_name, _) = self.expect_ident()?;
                    self.expect(&TokenKind::Colon, ":")?;
                    if passing == Passing::Value {
                        if self.eat(&TokenKind::Kw(Kw::Inout)) {
                            passing = Passing::InOut;
                        } else if self.eat(&TokenKind::Kw(Kw::Const)) {
                            passing = Passing::Const;
                        }
                    }
                    let p_ty = self.parse_type()?;
                    let p_hi = p_ty.span();
                    params.push(Param {
                        passing,
                        name: p_name,
                        ty: p_ty,
                        span: p_lo.merge(p_hi),
                    });
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen, ")")?;
                let ret = if self.eat(&TokenKind::Arrow) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                let body = self.parse_block()?;
                let hi = body.span;
                Ok(Expr::FnLit {
                    params,
                    ret,
                    body,
                    span: lo.merge(hi),
                })
            }
            TokenKind::LBracket => {
                let lo = self.bump().span;
                let mut elems = Vec::new();
                while !self.at(&TokenKind::RBracket) && !self.at(&TokenKind::Eof) {
                    elems.push(self.parse_expr()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let hi = self.expect(&TokenKind::RBracket, "]")?.span;
                Ok(Expr::ArrayLit {
                    elems,
                    span: lo.merge(hi),
                })
            }
            other => {
                self.error("E0101", format!("expected expression, found {other:?}"));
                Err(())
            }
        }
    }
}
