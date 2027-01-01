//! C99 header generation for `@export` functions and `@repr(C)` structs.

use std::fmt::Write as _;

use crate::ast::Passing;
use crate::ir::{Decl, Unit};
use crate::span::{Interner, Sym};
use crate::ty::Type;

fn sanitize_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for (i, ch) in name.chars().enumerate() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            if i == 0 && ch.is_ascii_digit() {
                out.push('_');
            }
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push('_');
    }
    out
}

fn c_base_type(ty: &Type, interner: &Interner) -> Option<String> {
    Some(match ty {
        Type::I8 => "int8_t".into(),
        Type::I16 => "int16_t".into(),
        Type::I32 => "int32_t".into(),
        Type::I64 => "int64_t".into(),
        Type::U8 => "uint8_t".into(),
        Type::U16 => "uint16_t".into(),
        Type::U32 => "uint32_t".into(),
        Type::U64 => "uint64_t".into(),
        Type::F32 => "float".into(),
        Type::F64 => "double".into(),
        Type::Bool => "bool".into(),
        Type::Unit => "void".into(),
        Type::Ptr(inner) | Type::MutPtr(inner) => format!("{}*", c_base_type(inner, interner)?),
        Type::Struct(sym) => sanitize_ident(interner.resolve(*sym)),
        _ => return None,
    })
}

fn c_decl(ty: &Type, name: &str, interner: &Interner) -> Option<String> {
    match ty {
        Type::Array { elem, len } => c_decl(elem, &format!("{name}[{len}]"), interner),
        Type::Ptr(inner) | Type::MutPtr(inner) => {
            let inner_decl = format!("*{name}");
            match inner.as_ref() {
                Type::Ptr(_) | Type::MutPtr(_) | Type::Array { .. } => {
                    c_decl(inner, &inner_decl, interner)
                }
                _ => Some(format!("{} {}", c_base_type(inner, interner)?, inner_decl)),
            }
        }
        _ => Some(format!("{} {}", c_base_type(ty, interner)?, name)),
    }
}

fn struct_c_name(sym: Sym, interner: &Interner) -> String {
    sanitize_ident(interner.resolve(sym))
}

/// Emit declarations for one compilation unit (no file guard / std includes).
pub fn emit_c_header_body(unit: &Unit, interner: &Interner) -> String {
    let mut out = String::new();
    let mut saw_any = false;

    for decl in &unit.decls {
        if let Decl::Struct(s) = decl {
            if s.is_generic || !s.is_repr_c {
                continue;
            }
            let cname = struct_c_name(s.name, interner);
            let _ = writeln!(out, "typedef struct {cname} {{");
            for (fsym, fty) in &s.fields {
                let fname = sanitize_ident(interner.resolve(*fsym));
                if let Some(decl_str) = c_decl(fty, &fname, interner) {
                    let _ = writeln!(out, "    {decl_str};");
                } else {
                    let _ = writeln!(out, "    /* unsupported field type */ int {fname};");
                }
            }
            let _ = writeln!(out, "}} {cname};");
            out.push('\n');
            saw_any = true;
        }
    }

    for decl in &unit.decls {
        if let Decl::Struct(s) = decl {
            if s.is_opaque && !s.is_generic {
                let cname = struct_c_name(s.name, interner);
                let _ = writeln!(out, "typedef struct {cname} {cname};");
                saw_any = true;
            }
        }
    }

    for exp in &unit.exports {
        let Some(f) = unit.decls.iter().find_map(|d| match d {
            Decl::Func(f) if f.func_id == Some(exp.func_id) => Some(f),
            _ => None,
        }) else {
            continue;
        };
        let ret = if f.ret == Type::Unit {
            "void".to_string()
        } else {
            match c_base_type(&f.ret, interner) {
                Some(t) => t,
                None => "PAWIFT_UNSUPPORTED_RET_TYPE".to_string(),
            }
        };
        let mut params = Vec::new();
        for (pname, passing, pty) in &f.params {
            let name = sanitize_ident(interner.resolve(*pname));
            let decl = match passing {
                Passing::Value => c_decl(pty, &name, interner),
                Passing::InOut => c_decl(&Type::MutPtr(Box::new(pty.clone())), &name, interner),
                Passing::Const => {
                    c_decl(&Type::Ptr(Box::new(pty.clone())), &name, interner)
                        .map(|s| format!("const {s}"))
                }
            };
            params.push(decl.unwrap_or_else(|| format!("PAWIFT_UNSUPPORTED_TYPE {name}")));
        }
        let params_str = if params.is_empty() {
            "void".to_string()
        } else {
            params.join(", ")
        };
        let _ = writeln!(out, "{ret} {}({params_str});", sanitize_ident(&exp.export_name));
        saw_any = true;
    }

    if !saw_any {
        out.push_str("/* no C exports in this unit */\n");
    }
    out
}
