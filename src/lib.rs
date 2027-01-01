pub mod ast;
pub mod diag;
pub mod emit;
pub mod fmt;
pub mod header;
pub mod intrinsics;
pub mod ir;
pub mod lower;
pub mod lexer;
pub mod multiunit;
pub mod parser;
pub mod span;
pub mod ty;
pub mod typecheck;

use diag::{Diag, Severity};
use span::Interner;

pub struct CompileOutput {
    pub pascal: Option<String>,
    pub diags: Vec<Diag>,
}

impl CompileOutput {
    pub fn has_errors(&self) -> bool {
        self.diags.iter().any(|d| d.severity == Severity::Error)
    }
}

pub fn compile_source(unit_name: &str, src: &str, emit_code: bool) -> CompileOutput {
    let mut interner = Interner::new();
    let lex_out = lexer::lex(src, &mut interner);
    let mut diags = lex_out.diags;

    let parse_out = parser::parse(lex_out.tokens);
    diags.extend(parse_out.diags);
    let (program, cfg_diags) = parser::apply_cfg(parse_out.program, &interner);
    diags.extend(cfg_diags);

    if diags.iter().any(|d| d.severity == Severity::Error) {
        return CompileOutput {
            pascal: None,
            diags,
        };
    }

    let checked = typecheck::check(&program, &interner);
    diags.extend(checked.diags.iter().cloned());

    if diags.iter().any(|d| d.severity == Severity::Error) || !emit_code {
        return CompileOutput {
            pascal: None,
            diags,
        };
    }

    let actual_name = program
        .decls
        .iter()
        .find_map(|d| match d {
            ast::Decl::Module { name, .. } => Some(interner.resolve(*name).to_string()),
            _ => None,
        })
        .unwrap_or_else(|| unit_name.to_string());

    let unit_ir = lower::lower(&actual_name, &program, &checked, &interner);
    let pascal = emit::emit(&unit_ir, &interner);
    CompileOutput {
        pascal: Some(pascal),
        diags,
    }
}
