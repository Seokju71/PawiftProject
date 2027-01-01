//! Lowering from AST + CheckedProgram to typed IR (Phase 1a).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::ast;
use crate::ir::*;
use crate::span::{Interner, Span, Sym};
use crate::ty::{mangle_pascal_ident, Type};
use crate::typecheck::{CheckedProgram, FnKey, FuncId, MonoMethodKey};

struct StaticExtras {
    byte_consts: HashMap<(u32, u32), (String, usize)>,
    local_consts: HashMap<(FnKey, (u32, u32)), String>,
    pending: Vec<PendingExtra>,
    used_local_names: HashSet<String>,
}

enum PendingExtra {
    ByteStr { name: String, bytes: Vec<u8> },
    LocalArray { name: String, ty: Type, expr: ast::Expr },
}

fn collect_byte_strs_expr(
    expr: &ast::Expr,
    interner: &Interner,
    out: &mut StaticExtras,
) {
    match expr {
        ast::Expr::ByteStr { value, span } => {
            let key = (span.lo, span.hi);
            if out.byte_consts.contains_key(&key) {
                return;
            }
            let bytes = interner.resolve(*value).as_bytes().to_vec();
            let idx = out.byte_consts.len();
            let cname = format!("_bstr_{idx}");
            if !bytes.is_empty() {
                out.pending.push(PendingExtra::ByteStr {
                    name: cname.clone(),
                    bytes: bytes.clone(),
                });
            }
            out.byte_consts.insert(key, (cname, bytes.len()));
        }
        ast::Expr::StrInterp { parts, .. } => {
            for p in parts {
                if let ast::StrInterpPart::Expr { expr: e, .. } = p {
                    collect_byte_strs_expr(e, interner, out);
                }
            }
        }
        ast::Expr::Unary { operand, .. }
        | ast::Expr::Cast { expr: operand, .. }
        | ast::Expr::Unwrap { operand, .. }
        | ast::Expr::Propagate { operand, .. } => {
            collect_byte_strs_expr(operand, interner, out);
        }
        ast::Expr::Binary { lhs, rhs, .. } => {
            collect_byte_strs_expr(lhs, interner, out);
            collect_byte_strs_expr(rhs, interner, out);
        }
        ast::Expr::Call { callee, args, .. } => {
            collect_byte_strs_expr(callee, interner, out);
            for a in args {
                collect_byte_strs_expr(&a.value, interner, out);
            }
        }
        ast::Expr::Index { base, index, .. } => {
            collect_byte_strs_expr(base, interner, out);
            collect_byte_strs_expr(index, interner, out);
        }
        ast::Expr::Member { base, .. } => {
            collect_byte_strs_expr(base, interner, out);
        }
        ast::Expr::Range { start, end, .. } => {
            collect_byte_strs_expr(start, interner, out);
            collect_byte_strs_expr(end, interner, out);
        }
        ast::Expr::ArrayLit { elems, .. } => {
            for e in elems {
                collect_byte_strs_expr(e, interner, out);
            }
        }
        ast::Expr::FnLit { body, .. } => {
            collect_byte_strs_block(body, interner, out);
        }
        _ => {}
    }
}

fn collect_byte_strs_block(
    block: &ast::Block,
    interner: &Interner,
    out: &mut StaticExtras,
) {
    for stmt in &block.stmts {
        match stmt {
            ast::Stmt::Let { init: Some(e), .. } | ast::Stmt::Var { init: Some(e), .. } => {
                collect_byte_strs_expr(e, interner, out);
            }
            ast::Stmt::Assign { lhs, rhs, .. } => {
                collect_byte_strs_expr(lhs, interner, out);
                collect_byte_strs_expr(rhs, interner, out);
            }
            ast::Stmt::Expr { expr: e, .. } | ast::Stmt::Return { value: Some(e), .. } => {
                collect_byte_strs_expr(e, interner, out);
            }
            ast::Stmt::If {
                cond,
                then_blk,
                else_blk,
                ..
            } => {
                collect_byte_strs_expr(cond, interner, out);
                collect_byte_strs_block(then_blk, interner, out);
                if let Some(eb) = else_blk {
                    match eb.as_ref() {
                        ast::Stmt::Block(b) => collect_byte_strs_block(b, interner, out),
                        other => {
                            let tmp = ast::Block {
                                stmts: vec![other.clone()],
                                span: block.span,
                            };
                            collect_byte_strs_block(&tmp, interner, out);
                        }
                    }
                }
            }
            ast::Stmt::While { cond, body, .. } => {
                collect_byte_strs_expr(cond, interner, out);
                collect_byte_strs_block(body, interner, out);
            }
            ast::Stmt::For { iter, body, .. } => {
                collect_byte_strs_expr(iter, interner, out);
                collect_byte_strs_block(body, interner, out);
            }
            ast::Stmt::Match { scrutinee, arms, .. } => {
                collect_byte_strs_expr(scrutinee, interner, out);
                for arm in arms {
                    collect_byte_strs_block(&arm.body, interner, out);
                }
            }
            ast::Stmt::Unsafe { body, .. } | ast::Stmt::Block(body) => {
                collect_byte_strs_block(body, interner, out);
            }
            _ => {}
        }
    }
}

fn collect_local_array_consts(
    blk: &ast::Block,
    fn_key: &FnKey,
    checked: &CheckedProgram,
    interner: &Interner,
    out: &mut StaticExtras,
) {
    for stmt in &blk.stmts {
        match stmt {
            ast::Stmt::Let {
                name,
                init: Some(init_e),
                ..
            }
            | ast::Stmt::Var {
                name,
                init: Some(init_e),
                ..
            } => {
                if matches!(init_e, ast::Expr::ArrayLit { .. }) {
                    let sp = init_e.span();
                    let ckey = (fn_key.clone(), (sp.lo, sp.hi));
                    if !out.local_consts.contains_key(&ckey) {
                        if let Some(ty) = checked.local_types.get(&(fn_key.clone(), *name)) {
                            let vname = mangle_pascal_ident(interner.resolve(*name));
                            let mut idx: usize = 0;
                            let mut cname = format!("_c_{vname}_{idx}");
                            while out.used_local_names.contains(&cname) {
                                idx += 1;
                                cname = format!("_c_{vname}_{idx}");
                            }
                            out.used_local_names.insert(cname.clone());
                            out.pending.push(PendingExtra::LocalArray {
                                name: cname.clone(),
                                ty: ty.clone(),
                                expr: init_e.clone(),
                            });
                            out.local_consts.insert(ckey, cname);
                        }
                    }
                }
            }
            ast::Stmt::If {
                then_blk, else_blk, ..
            } => {
                collect_local_array_consts(then_blk, fn_key, checked, interner, out);
                if let Some(eb) = else_blk {
                    if let ast::Stmt::Block(b) = eb.as_ref() {
                        collect_local_array_consts(b, fn_key, checked, interner, out);
                    }
                }
            }
            ast::Stmt::While { body, .. }
            | ast::Stmt::For { body, .. }
            | ast::Stmt::Unsafe { body, .. } => {
                collect_local_array_consts(body, fn_key, checked, interner, out);
            }
            ast::Stmt::Block(b) => {
                collect_local_array_consts(b, fn_key, checked, interner, out);
            }
            _ => {}
        }
    }
}

fn collect_static_extras(
    program: &ast::Program,
    checked: &CheckedProgram,
    interner: &Interner,
) -> StaticExtras {
    let mut out = StaticExtras {
        byte_consts: HashMap::new(),
        local_consts: HashMap::new(),
        pending: Vec::new(),
        used_local_names: HashSet::new(),
    };
    let free_bodies: HashMap<FuncId, &ast::Block> = program
        .decls
        .iter()
        .enumerate()
        .filter_map(|(decl_idx, decl)| match decl {
            ast::Decl::Func(f) => {
                let body = f.body.as_ref()?;
                let fid = *checked.func_decl_indices.get(&decl_idx)?;
                Some((fid, body))
            }
            _ => None,
        })
        .collect();
    let method_bodies: HashMap<(Sym, Sym), &ast::Block> = program
        .decls
        .iter()
        .filter_map(|decl| match decl {
            ast::Decl::Struct(s) => Some(s),
            _ => None,
        })
        .flat_map(|s| {
            s.methods.iter().filter_map(move |m| {
                let body = m.func.body.as_ref()?;
                Some(((s.name, m.func.name), body))
            })
        })
        .collect();
    for (decl_idx, decl) in program.decls.iter().enumerate() {
        match decl {
            ast::Decl::Func(f) => {
                if let Some(body) = &f.body {
                    collect_byte_strs_block(body, interner, &mut out);
                    if f.generics.is_empty() {
                        if let Some(&fid) = checked.func_decl_indices.get(&decl_idx) {
                            collect_local_array_consts(
                                body,
                                &FnKey::Free(fid),
                                checked,
                                interner,
                                &mut out,
                            );
                        }
                    }
                }
            }
            ast::Decl::Struct(s) => {
                let is_generic_struct = !s.generics.is_empty();
                for m in &s.methods {
                    if let Some(body) = &m.func.body {
                        collect_byte_strs_block(body, interner, &mut out);
                        if !is_generic_struct && m.func.generics.is_empty() {
                            collect_local_array_consts(
                                body,
                                &FnKey::Method(s.name, m.func.name),
                                checked,
                                interner,
                                &mut out,
                            );
                        }
                    }
                }
            }
            ast::Decl::Extension(ext) => {
                let target_ty = match &ext.target {
                    ast::TypeExpr::Named { path, .. } if path.len() == 1 => {
                        Some(Type::Struct(path[0]))
                    }
                    _ => None,
                };
                for m in &ext.methods {
                    if let Some(body) = &m.func.body {
                        collect_byte_strs_block(body, interner, &mut out);
                        if m.func.generics.is_empty() {
                            if let Some(tt) = target_ty.clone() {
                                collect_local_array_consts(
                                    body,
                                    &FnKey::ExtMethod(tt, m.func.name),
                                    checked,
                                    interner,
                                    &mut out,
                                );
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    for inst in &checked.mono_instances {
        if let Some(body) = free_bodies.get(&inst.func_id) {
            collect_local_array_consts(
                body,
                &FnKey::Mono(inst.func_id, inst.type_args.clone()),
                checked,
                interner,
                &mut out,
            );
        }
    }
    for inst in &checked.mono_method_instances {
        if let Some(body) = method_bodies.get(&(inst.base, inst.method)) {
            let key = FnKey::MonoMethod(MonoMethodKey {
                base: inst.base,
                method: inst.method,
                type_args: inst.type_args.clone(),
                const_args: inst.const_args.clone(),
                method_args: inst.method_args.clone(),
            });
            collect_local_array_consts(body, &key, checked, interner, &mut out);
        }
    }
    for fl in &checked.fn_lits {
        collect_local_array_consts(
            &fl.body,
            &FnKey::FnLit(fl.id),
            checked,
            interner,
            &mut out,
        );
    }
    out
}

pub fn lower(
    unit_name: &str,
    program: &ast::Program,
    checked: &CheckedProgram,
    interner: &Interner,
) -> Unit {
    let extras = collect_static_extras(program, checked, interner);
    let lit_ids_by_name: HashMap<String, usize> = checked
        .fn_lits
        .iter()
        .map(|fl| (fl.name.clone(), fl.id))
        .collect();
    let lowerer = Lowerer {
        checked,
        byte_consts: &extras.byte_consts,
        local_consts: &extras.local_consts,
        lit_ids_by_name,
    };

    let const_extras: Vec<ConstExtra> = extras
        .pending
        .into_iter()
        .map(|p| match p {
            PendingExtra::ByteStr { name, bytes } => ConstExtra::ByteStr { name, bytes },
            PendingExtra::LocalArray { name, ty, expr } => ConstExtra::LocalArray {
                name,
                ty,
                expr: lowerer.lower_expr(&expr, None),
            },
        })
        .collect();

    let has_main = program
        .decls
        .iter()
        .any(|d| matches!(d, ast::Decl::Func(f) if interner.resolve(f.name) == "main"));

    let mut imports: Vec<String> = Vec::new();
    for decl in &program.decls {
        if let ast::Decl::Import { modules, .. } = decl {
            for &m in modules {
                let name = interner.resolve(m).to_string();
                if !imports.contains(&name) {
                    imports.push(name);
                }
            }
        }
    }
    imports.sort();

    let mut pas_uses = Vec::new();
    for decl in &program.decls {
        if let ast::Decl::PasUses { units, .. } = decl {
            for u_sym in units {
                let raw = interner.resolve(*u_sym);
                if let Some((cond, unit)) = raw.split_once(':') {
                    pas_uses.push(PasUse {
                        cond: Some(cond.to_string()),
                        unit: unit.to_string(),
                    });
                } else {
                    pas_uses.push(PasUse {
                        cond: None,
                        unit: raw.to_string(),
                    });
                }
            }
        }
    }

    // Source bodies keyed by function id / method for monomorphized clones.
    let mut fn_bodies: HashMap<FuncId, &ast::Block> = HashMap::new();
    for (decl_idx, decl) in program.decls.iter().enumerate() {
        if let ast::Decl::Func(f) = decl {
            if let (Some(&fid), Some(body)) =
                (checked.func_decl_indices.get(&decl_idx), &f.body)
            {
                fn_bodies.insert(fid, body);
            }
        }
    }
    let mut method_bodies: HashMap<(Sym, Sym), &ast::Block> = HashMap::new();
    for decl in &program.decls {
        if let ast::Decl::Struct(s) = decl {
            for m in &s.methods {
                if let Some(body) = &m.func.body {
                    method_bodies.insert((s.name, m.func.name), body);
                }
            }
        }
    }
    let export_cc: HashMap<FuncId, String> = checked
        .exports
        .iter()
        .map(|(fid, exp)| (*fid, exp.cc.clone()))
        .collect();

    let mut decls = Vec::new();
    for (decl_idx, decl) in program.decls.iter().enumerate() {
        match decl {
            ast::Decl::PasUses { units, span } => {
                decls.push(Decl::PasUses {
                    units: units.clone(),
                    span: *span,
                });
            }
            ast::Decl::Const {
                name, value, span, ..
            } => {
                let ty = checked
                    .global_types
                    .get(name)
                    .cloned()
                    .unwrap_or(Type::Error);
                decls.push(Decl::Const {
                    name: *name,
                    ty,
                    value: lowerer.lower_expr(value, None),
                    span: *span,
                });
            }
            ast::Decl::Var {
                name, init, span, ..
            } => {
                let ty = checked
                    .global_types
                    .get(name)
                    .cloned()
                    .unwrap_or(Type::Error);
                decls.push(Decl::Var {
                    name: *name,
                    ty,
                    init: init.as_ref().map(|e| lowerer.lower_expr(e, None)),
                    align: checked.align_attrs.get(name).copied(),
                    span: *span,
                });
            }
            ast::Decl::Func(f) => {
                let fid = checked.func_decl_indices.get(&decl_idx).copied();
                let sig = fid.and_then(|id| checked.func_sigs.get(id));
                let (mangled_name, generics_order, params, ret, is_inline, is_realtime, is_cold) =
                    match sig {
                        Some(s) => (
                            s.mangled_name.clone(),
                            s.gen_order.clone(),
                            s.params.clone(),
                            s.ret.clone(),
                            s.is_inline,
                            s.is_realtime,
                            s.is_cold,
                        ),
                        None => (
                            mangle_pascal_ident(interner.resolve(f.name)),
                            Vec::new(),
                            Vec::new(),
                            Type::Unit,
                            false,
                            false,
                            false,
                        ),
                    };
                // Lower the source body even for generic declarations so the
                // IR carries its call graph (forward-prototype detection);
                // monomorphized instances each get their own lowered body.
                let body = f.body.as_ref().map(|b| {
                    lowerer.lower_block(b, fid.map(|id| FnKey::Free(id)).as_ref())
                });
                decls.push(Decl::Func(FuncDecl {
                    func_id: fid,
                    name: f.name,
                    mangled_name,
                    generics: f.generics.clone(),
                    gen_order: generics_order,
                    params,
                    ret,
                    is_inline,
                    is_realtime,
                    is_cold,
                    body,
                    extern_info: fid
                        .and_then(|id| checked.externs.get(&id))
                        .map(|e| ExternInfo {
                            sym_name: e.sym_name.clone(),
                            lib: e.lib.clone(),
                            cc: e.cc.clone(),
                        }),
                    export_cc: fid.and_then(|id| export_cc.get(&id).cloned()),
                    span: f.span,
                }));
            }
            ast::Decl::Struct(s) => {
                let sdef = checked.structs.get(&s.name);
                let mut methods = Vec::new();
                for m in &s.methods {
                    let Some(msig) = sdef.and_then(|d| d.methods.get(&m.func.name)) else {
                        continue;
                    };
                    let key = FnKey::Method(s.name, m.func.name);
                    let body = m
                        .func
                        .body
                        .as_ref()
                        .map(|b| lowerer.lower_block(b, Some(&key)));
                    methods.push(MethodDecl {
                        name: m.func.name,
                        generics: m.func.generics.clone(),
                        params: msig.params.clone(),
                        ret: msig.ret.clone(),
                        is_mutating: m.is_mutating || msig.is_mutating,
                        is_realtime: msig.is_realtime,
                        is_cold: msig.is_cold,
                        is_inline: msig.is_inline,
                        body,
                        span: m.span,
                    });
                }
                let fields = sdef.map(|d| d.fields.clone()).unwrap_or_default();
                let is_generic = sdef
                    .map(|d| !d.const_params.is_empty() || !d.type_params.is_empty())
                    .unwrap_or(false)
                    || !s.generics.is_empty();
                decls.push(Decl::Struct(StructDecl {
                    name: s.name,
                    generics: s.generics.clone(),
                    ifaces: s.ifaces.clone(),
                    fields,
                    methods,
                    align: checked.align_attrs.get(&s.name).copied(),
                    is_pub: checked.pub_names.contains(&s.name),
                    is_generic,
                    is_repr_c: sdef.map(|d| d.is_repr_c).unwrap_or(false),
                    is_opaque: sdef.map(|d| d.is_opaque).unwrap_or(false),
                    span: s.span,
                }));
            }
            ast::Decl::Enum(e) => {
                let edef = checked.enums.get(&e.name);
                decls.push(Decl::Enum(EnumDecl {
                    name: e.name,
                    cases: edef.map(|d| d.cases.clone()).unwrap_or_default(),
                    has_payload: edef.map(|d| d.has_payload).unwrap_or(false),
                    is_pub: checked.pub_names.contains(&e.name),
                    span: e.span,
                }));
            }
            ast::Decl::Interface(i) => {
                let idef = checked.interfaces.get(&i.name);
                decls.push(Decl::Interface(InterfaceDecl {
                    name: i.name,
                    methods: idef.map(|d| d.methods.clone()).unwrap_or_default(),
                    is_pub: checked.pub_names.contains(&i.name),
                    span: i.span,
                }));
            }
            ast::Decl::Extension(ext) => {
                let target_ty = match &ext.target {
                    ast::TypeExpr::Named { path, .. } if path.len() == 1 => {
                        Some(Type::Struct(path[0]))
                    }
                    _ => None,
                };
                let mut methods = Vec::new();
                for m in &ext.methods {
                    let Some(tt) = target_ty.clone() else {
                        break;
                    };
                    let Some(esig) = checked.ext_methods.get(&(tt.clone(), m.func.name)) else {
                        continue;
                    };
                    let key = FnKey::ExtMethod(tt, m.func.name);
                    let body = m
                        .func
                        .body
                        .as_ref()
                        .map(|b| lowerer.lower_block(b, Some(&key)));
                    methods.push(ExtMethodDecl {
                        name: m.func.name,
                        mangled_name: esig.mangled_name.clone(),
                        params: esig.params.clone(),
                        ret: esig.ret.clone(),
                        is_mutating: esig.is_mutating,
                        is_realtime: esig.is_realtime,
                        is_inline: esig.is_inline,
                        body,
                        span: m.span,
                    });
                }
                decls.push(Decl::Extension(ExtDecl {
                    target_ty,
                    methods,
                    span: ext.span,
                }));
            }
            ast::Decl::Module { .. } | ast::Decl::Import { .. } | ast::Decl::Error(_) => {}
        }
    }

    let struct_monos: Vec<StructMonoDef> = checked
        .struct_monos
        .iter()
        .map(|m| StructMonoDef {
            pascal_name: m.pascal_name.clone(),
            base: m.base,
            type_args: m.type_args.clone(),
            args: m.args.clone(),
            fields: m.fields.clone(),
            ifaces: checked
                .structs
                .get(&m.base)
                .map(|d| d.ifaces.clone())
                .unwrap_or_default(),
            is_pub: checked.pub_names.contains(&m.base),
        })
        .collect();

    let mono_instances: Vec<MonoInstance> = checked
        .mono_instances
        .iter()
        .map(|inst| {
            let key = FnKey::Mono(inst.func_id, inst.type_args.clone());
            let body = fn_bodies
                .get(&inst.func_id)
                .map(|b| lowerer.lower_block(b, Some(&key)));
            let mut const_subst = HashMap::new();
            if let Some(sig) = checked.func_sigs.get(inst.func_id) {
                for (gname, garg) in sig.gen_order.iter().zip(inst.type_args.iter()) {
                    if let Type::ConstValue(v) = garg {
                        const_subst.insert(*gname, v.to_string());
                    }
                }
            }
            MonoInstance {
                func_id: inst.func_id,
                type_args: inst.type_args.clone(),
                mangled_name: inst.mangled_name.clone(),
                params: inst.params.clone(),
                ret: inst.ret.clone(),
                is_realtime: inst.is_realtime,
                is_inline: inst.is_inline,
                body,
                const_subst,
            }
        })
        .collect();

    let mono_method_instances: Vec<MonoMethodInstance> = checked
        .mono_method_instances
        .iter()
        .map(|inst| {
            let key = FnKey::MonoMethod(MonoMethodKey {
                base: inst.base,
                method: inst.method,
                type_args: inst.type_args.clone(),
                const_args: inst.const_args.clone(),
                method_args: inst.method_args.clone(),
            });
            let body = method_bodies
                .get(&(inst.base, inst.method))
                .map(|b| lowerer.lower_block(b, Some(&key)));
            let mut const_subst = HashMap::new();
            if let Some(def) = checked.structs.get(&inst.base) {
                for (pname, v) in def.const_params.iter().zip(inst.const_args.iter()) {
                    const_subst.insert(*pname, v.to_string());
                }
                if let Some(msig) = def.methods.get(&inst.method) {
                    let method_const_names: HashSet<Sym> = msig
                        .const_generics
                        .iter()
                        .map(|(n, _)| *n)
                        .collect();
                    for (gname, garg) in msig.gen_order.iter().zip(inst.method_args.iter()) {
                        if method_const_names.contains(gname) {
                            if let Type::ConstValue(v) = garg {
                                const_subst.insert(*gname, v.to_string());
                            }
                        }
                    }
                }
            }
            MonoMethodInstance {
                base: inst.base,
                method: inst.method,
                type_args: inst.type_args.clone(),
                const_args: inst.const_args.clone(),
                method_args: inst.method_args.clone(),
                pascal_method: inst.pascal_method.clone(),
                pascal_type: inst.pascal_type.clone(),
                params: inst.params.clone(),
                ret: inst.ret.clone(),
                is_mutating: inst.is_mutating,
                is_realtime: inst.is_realtime,
                is_inline: inst.is_inline,
                body,
                const_subst,
            }
        })
        .collect();

    let fn_lits: Vec<FnLit> = checked
        .fn_lits
        .iter()
        .map(|fl| {
            let key = FnKey::FnLit(fl.id);
            FnLit {
                id: fl.id,
                name: fl.name.clone(),
                params: fl.params.clone(),
                ret: fl.ret.clone(),
                body: lowerer.lower_block(&fl.body, Some(&key)),
                is_realtime: fl.is_realtime,
            }
        })
        .collect();

    let exports: Vec<ExportInfo> = checked
        .exports
        .iter()
        .map(|(fid, exp)| ExportInfo {
            func_id: *fid,
            mangled_name: checked
                .func_sigs
                .get(*fid)
                .map(|s| s.mangled_name.clone())
                .unwrap_or_default(),
            export_name: exp.export_name.clone(),
            cc: exp.cc.clone(),
        })
        .collect();

    let mut aliases = AliasCollector {
        interner,
        array_types: BTreeMap::new(),
        opt_types: BTreeMap::new(),
        ptr_types: BTreeMap::new(),
        span_types: BTreeMap::new(),
        dyn_arr_types: BTreeMap::new(),
        res_types: BTreeMap::new(),
        fn_ptr_types: BTreeMap::new(),
        minmax_types: BTreeMap::new(),
    };
    aliases.collect_all(checked);

    let mut unit = Unit {
        name: unit_name.to_string(),
        has_main,
        pub_names: checked.pub_names.clone(),
        uses_pointermath: checked.uses_pointermath,
        uses_sysutils: checked.uses_sysutils,
        imports,
        pas_uses,
        decls,
        struct_defs: checked.structs.clone(),
        enum_defs: checked.enums.clone(),
        interface_defs: checked.interfaces.clone(),
        struct_monos,
        imported_mono_ifaces: HashMap::new(),
        mono_instances,
        mono_method_instances,
        fn_lits,
        exports,
        bitcasts: checked.bitcasts.clone(),
        const_extras,
        local_type_aliases: HashSet::new(),
        alias_uses: Vec::new(),
        array_types: aliases.array_types,
        opt_types: aliases.opt_types,
        ptr_types: aliases.ptr_types,
        span_types: aliases.span_types,
        dyn_arr_types: aliases.dyn_arr_types,
        res_types: aliases.res_types,
        fn_ptr_types: aliases.fn_ptr_types,
        minmax_types: aliases.minmax_types,
    };
    unit.local_type_aliases = unit.type_alias_names();
    unit
}

/// Global IR linking for Phase 1b (multi-unit): assigns every monomorphized
/// const-generic struct definition and method instance to the unit that owns
/// the base struct, and assigns each structural type alias to its single
/// global provider unit. Uses are added so the emitter needs no per-project
/// alias maps or skip options.
pub fn link_project(mut units: Vec<Unit>) -> Vec<Unit> {
    let mut struct_owner: HashMap<Sym, String> = HashMap::new();
    for unit in &units {
        for decl in &unit.decls {
            if let Decl::Struct(s) = decl {
                if s.is_pub {
                    struct_owner.insert(s.name, unit.name.clone());
                }
            }
        }
    }
    let mut moved_struct_monos: Vec<(String, StructMonoDef)> = Vec::new();
    let mut moved_methods: Vec<(String, MonoMethodInstance)> = Vec::new();
    for idx in 0..units.len() {
        let unit_name = units[idx].name.clone();
        let defines_here = units[idx]
            .decls
            .iter()
            .filter_map(|d| match d {
                Decl::Struct(s) => Some(s.name),
                _ => None,
            })
            .collect::<HashSet<_>>();

        let mut kept_struct_monos = Vec::new();
        let mut new_imported_ifaces: Vec<(String, Vec<Sym>)> = Vec::new();
        for def in units[idx].struct_monos.drain(..) {
            let target = if defines_here.contains(&def.base) {
                Some(unit_name.clone())
            } else {
                struct_owner.get(&def.base).cloned()
            };
            match target {
                Some(t) if t != unit_name => {
                    if !def.ifaces.is_empty() {
                        new_imported_ifaces.push((def.pascal_name.clone(), def.ifaces.clone()));
                    }
                    moved_struct_monos.push((t, def));
                }
                _ => kept_struct_monos.push(def),
            }
        }
        units[idx].struct_monos = kept_struct_monos;
        for (name, ifaces) in new_imported_ifaces {
            units[idx].imported_mono_ifaces.insert(name, ifaces);
        }

        let mut kept_methods = Vec::new();
        for inst in units[idx].mono_method_instances.drain(..) {
            let target = if defines_here.contains(&inst.base) {
                Some(unit_name.clone())
            } else {
                struct_owner.get(&inst.base).cloned()
            };
            match target {
                Some(t) if t != unit_name => moved_methods.push((t, inst)),
                _ => kept_methods.push(inst),
            }
        }
        units[idx].mono_method_instances = kept_methods;
    }

    for (target, def) in moved_struct_monos {
        if let Some(unit) = units.iter_mut().find(|u| u.name == target) {
            if !unit
                .struct_monos
                .iter()
                .any(|d| {
                    d.base == def.base
                        && d.type_args == def.type_args
                        && d.args == def.args
                })
            {
                unit.struct_monos.push(def);
            }
        }
    }
    for (target, inst) in moved_methods {
        if let Some(unit) = units.iter_mut().find(|u| u.name == target) {
            let same = |x: &MonoMethodInstance| {
                x.base == inst.base
                    && x.method == inst.method
                    && x.type_args == inst.type_args
                    && x.const_args == inst.const_args
                    && x.method_args == inst.method_args
            };
            if let Some(existing) = unit.mono_method_instances.iter_mut().find(|x| same(x)) {
                if existing.body.is_none() && inst.body.is_some() {
                    *existing = inst;
                }
            } else {
                unit.mono_method_instances.push(inst);
            }
        }
    }

    // Structural type alias ownership: first unit in topological order that
    // needs an alias declares it; later units reference the provider's type.
    let mut alias_owner: HashMap<String, String> = HashMap::new();
    for unit in &mut units {
        let mut aliases: Vec<String> = unit.type_alias_names().into_iter().collect();
        aliases.sort();
        unit.local_type_aliases.clear();
        for alias in aliases {
            if let Some(provider) = alias_owner.get(&alias).cloned() {
                if provider != unit.name
                    && !unit.imports.contains(&provider)
                    && !unit.alias_uses.contains(&provider)
                {
                    unit.alias_uses.push(provider);
                }
            } else {
                alias_owner.insert(alias.clone(), unit.name.clone());
                unit.local_type_aliases.insert(alias);
            }
        }
    }
    units
}

struct Lowerer<'a> {
    checked: &'a CheckedProgram,
    byte_consts: &'a HashMap<(u32, u32), (String, usize)>,
    local_consts: &'a HashMap<(FnKey, (u32, u32)), String>,
    lit_ids_by_name: HashMap<String, usize>,
}

impl<'a> Lowerer<'a> {
    fn local_ty(&self, span: Span, name: Sym, fn_key: Option<&FnKey>) -> Type {
        fn_key
            .and_then(|k| {
                self.checked
                    .fn_local_decl_types
                    .get(&(k.clone(), span.lo, span.hi))
                    .cloned()
            })
            .or_else(|| self.checked.local_decl_types.get(&(span.lo, span.hi)).cloned())
            .or_else(|| {
                fn_key.and_then(|k| self.checked.local_types.get(&(k.clone(), name)).cloned())
            })
            .unwrap_or(Type::I32)
    }

    fn meta_expr_ty(&self, key: (u32, u32), fn_key: Option<&FnKey>) -> Option<Type> {
        fn_key
            .and_then(|k| {
                self.checked
                    .fn_expr_types
                    .get(&(k.clone(), key.0, key.1))
                    .cloned()
            })
            .or_else(|| self.checked.expr_types.get(&key).cloned())
    }

    fn meta_call_target(
        &self,
        key: (u32, u32),
        fn_key: Option<&FnKey>,
    ) -> Option<CallTarget> {
        fn_key
            .and_then(|k| {
                self.checked
                    .fn_call_targets
                    .get(&(k.clone(), key.0, key.1))
                    .cloned()
            })
            .or_else(|| self.checked.call_targets.get(&key).cloned())
    }

    fn meta_implicit_wrap(&self, key: (u32, u32), fn_key: Option<&FnKey>) -> Option<Type> {
        fn_key
            .and_then(|k| {
                self.checked
                    .fn_implicit_wraps
                    .get(&(k.clone(), key.0, key.1))
                    .cloned()
            })
            .or_else(|| self.checked.implicit_wraps.get(&key).cloned())
    }

    fn meta_dyn_cast(
        &self,
        key: (u32, u32),
        fn_key: Option<&FnKey>,
    ) -> Option<(Type, Sym)> {
        fn_key
            .and_then(|k| {
                self.checked
                    .fn_dyn_casts
                    .get(&(k.clone(), key.0, key.1))
                    .cloned()
            })
            .or_else(|| self.checked.dyn_casts.get(&key).cloned())
    }

    fn is_rt_call(&self, expr: &ast::Expr, fn_key: Option<&FnKey>) -> bool {
        if let ast::Expr::Call { callee, span, .. } = expr {
            if let Some(ct) = self.meta_call_target((span.lo, span.hi), fn_key) {
                return match &ct {
                    CallTarget::Free { is_realtime, .. }
                    | CallTarget::Intrinsic { is_realtime, .. }
                    | CallTarget::Method { is_realtime, .. }
                    | CallTarget::DynMethod { is_realtime, .. }
                    | CallTarget::ExtMethod { is_realtime, .. }
                    | CallTarget::FnPtrCall { is_realtime } => *is_realtime,
                    _ => false,
                };
            }
            if let ast::Expr::Member { base, name, .. } = callee.as_ref() {
                if let Some(ty) = self.meta_expr_ty((base.span().lo, base.span().hi), fn_key) {
                    if let Type::Struct(st) = &ty {
                        return self.checked.rt_funcs.contains(&FnKey::Method(*st, *name));
                    }
                }
            }
            if let ast::Expr::Member { base, name, .. } = callee.as_ref() {
                if let Some(ty) = self.meta_expr_ty((base.span().lo, base.span().hi), fn_key) {
                    if let Type::StructMono {
                        base: bst,
                        type_args,
                        args: cargs,
                        ..
                    } = &ty
                    {
                        return self.checked.rt_funcs.contains(&FnKey::MonoMethod(
                            MonoMethodKey {
                                base: *bst,
                                method: *name,
                                type_args: type_args.clone(),
                                const_args: cargs.clone(),
                                method_args: Vec::new(),
                            },
                        ));
                    }
                }
            }
        }
        false
    }

    fn lower_expr(&self, expr: &ast::Expr, fn_key: Option<&FnKey>) -> Expr {
        let sp = expr.span();
        let key = (sp.lo, sp.hi);
        let ty = self
            .meta_expr_ty(key, fn_key)
            .unwrap_or(Type::Error);
        let meta = ExprMeta {
            ty,
            implicit_wrap: self.meta_implicit_wrap(key, fn_key),
            dyn_cast: self.meta_dyn_cast(key, fn_key),
            local_const: fn_key.and_then(|k| self.local_consts.get(&(k.clone(), key)).cloned()),
            call_target: self.meta_call_target(key, fn_key),
            is_rt_call: self.is_rt_call(expr, fn_key),
            byte_const: if matches!(expr, ast::Expr::ByteStr { .. }) {
                self.byte_consts.get(&key).cloned()
            } else {
                None
            },
            fn_lit_name: if matches!(expr, ast::Expr::FnLit { .. }) {
                self.checked.fn_lit_names.get(&key).cloned()
            } else {
                None
            },
        };
        match expr {
            ast::Expr::Int { value, .. } => Expr::Int {
                value: *value,
                span: sp,
                meta,
            },
            ast::Expr::Float {
                value,
                raw,
                width,
                ..
            } => Expr::Float {
                value: *value,
                raw: raw.clone(),
                width: *width,
                span: sp,
                meta,
            },
            ast::Expr::Bool { value, .. } => Expr::Bool {
                value: *value,
                span: sp,
                meta,
            },
            ast::Expr::Str { value, .. } => Expr::Str {
                value: *value,
                span: sp,
                meta,
            },
            ast::Expr::ByteStr { value, .. } => Expr::ByteStr {
                value: *value,
                span: sp,
                meta,
            },
            ast::Expr::StrInterp { parts, .. } => Expr::StrInterp {
                parts: parts
                    .iter()
                    .map(|p| match p {
                        ast::StrInterpPart::Lit(sym) => StrInterpPart::Lit(*sym),
                        ast::StrInterpPart::Expr { expr, spec } => StrInterpPart::Expr {
                            expr: Box::new(self.lower_expr(expr, fn_key)),
                            spec: *spec,
                        },
                    })
                    .collect(),
                span: sp,
                meta,
            },
            ast::Expr::Ident { name, .. } => Expr::Ident {
                name: *name,
                span: sp,
                meta,
            },
            ast::Expr::Unary { op, operand, .. } => Expr::Unary {
                op: *op,
                operand: Box::new(self.lower_expr(operand, fn_key)),
                span: sp,
                meta,
            },
            ast::Expr::Binary { op, lhs, rhs, .. } => Expr::Binary {
                op: *op,
                lhs: Box::new(self.lower_expr(lhs, fn_key)),
                rhs: Box::new(self.lower_expr(rhs, fn_key)),
                span: sp,
                meta,
            },
            ast::Expr::Call { callee, args, .. } => Expr::Call {
                callee: Box::new(self.lower_expr(callee, fn_key)),
                args: args
                    .iter()
                    .map(|a| Arg {
                        label: a.label,
                        value: self.lower_expr(&a.value, fn_key),
                        span: a.span,
                    })
                    .collect(),
                span: sp,
                meta,
            },
            ast::Expr::Index { base, index, .. } => Expr::Index {
                base: Box::new(self.lower_expr(base, fn_key)),
                index: Box::new(self.lower_expr(index, fn_key)),
                span: sp,
                meta,
            },
            ast::Expr::Member { base, name, .. } => Expr::Member {
                base: Box::new(self.lower_expr(base, fn_key)),
                name: *name,
                span: sp,
                meta,
            },
            ast::Expr::Range {
                start,
                end,
                inclusive,
                ..
            } => Expr::Range {
                start: Box::new(self.lower_expr(start, fn_key)),
                end: Box::new(self.lower_expr(end, fn_key)),
                inclusive: *inclusive,
                span: sp,
                meta,
            },
            ast::Expr::ArrayLit { elems, .. } => Expr::ArrayLit {
                elems: elems.iter().map(|e| self.lower_expr(e, fn_key)).collect(),
                span: sp,
                meta,
            },
            ast::Expr::Cast { expr, .. } => Expr::Cast {
                expr: Box::new(self.lower_expr(expr, fn_key)),
                span: sp,
                meta,
            },
            ast::Expr::Unwrap { operand, .. } => Expr::Unwrap {
                operand: Box::new(self.lower_expr(operand, fn_key)),
                span: sp,
                meta,
            },
            ast::Expr::Propagate { operand, .. } => Expr::Propagate {
                operand: Box::new(self.lower_expr(operand, fn_key)),
                span: sp,
                meta,
            },
            ast::Expr::FnLit { body, .. } => {
                let lit_id = self
                    .checked
                    .fn_lit_names
                    .get(&key)
                    .and_then(|name| self.lit_ids_by_name.get(name).copied());
                let fn_key = lit_id.map(FnKey::FnLit);
                let block = self.lower_block(body, fn_key.as_ref());
                Expr::FnLit {
                    body: block,
                    span: sp,
                    meta,
                }
            }
            ast::Expr::Error(_) => Expr::Error { span: sp, meta },
        }
    }

    fn lower_block(&self, block: &ast::Block, fn_key: Option<&FnKey>) -> Block {
        Block {
            stmts: block
                .stmts
                .iter()
                .map(|s| self.lower_stmt(s, fn_key))
                .collect(),
            span: block.span,
        }
    }

    fn lower_stmt(&self, stmt: &ast::Stmt, fn_key: Option<&FnKey>) -> Stmt {
        match stmt {
            ast::Stmt::Let {
                name,
                init,
                span,
                ..
            } => Stmt::Let {
                name: *name,
                ty: self.local_ty(*span, *name, fn_key),
                init: init.as_ref().map(|e| self.lower_expr(e, fn_key)),
                span: *span,
            },
            ast::Stmt::Var {
                name,
                init,
                span,
                ..
            } => Stmt::Var {
                name: *name,
                ty: self.local_ty(*span, *name, fn_key),
                init: init.as_ref().map(|e| self.lower_expr(e, fn_key)),
                span: *span,
            },
            ast::Stmt::Assign {
                lhs,
                op,
                rhs,
                span,
            } => Stmt::Assign {
                lhs: self.lower_expr(lhs, fn_key),
                op: *op,
                rhs: self.lower_expr(rhs, fn_key),
                span: *span,
            },
            ast::Stmt::Expr { expr, span } => Stmt::Expr {
                expr: self.lower_expr(expr, fn_key),
                span: *span,
            },
            ast::Stmt::If {
                cond,
                then_blk,
                else_blk,
                span,
            } => Stmt::If {
                cond: self.lower_expr(cond, fn_key),
                then_blk: self.lower_block(then_blk, fn_key),
                else_blk: else_blk
                    .as_ref()
                    .map(|eb| Box::new(self.lower_stmt(eb, fn_key))),
                span: *span,
            },
            ast::Stmt::While { cond, body, span } => Stmt::While {
                cond: self.lower_expr(cond, fn_key),
                body: self.lower_block(body, fn_key),
                span: *span,
            },
            ast::Stmt::For {
                var,
                iter,
                body,
                span,
                ..
            } => Stmt::For {
                var: *var,
                ty: self.local_ty(*span, *var, fn_key),
                iter: self.lower_expr(iter, fn_key),
                body: self.lower_block(body, fn_key),
                span: *span,
            },
            ast::Stmt::Match {
                scrutinee,
                arms,
                span,
            } => Stmt::Match {
                scrutinee: self.lower_expr(scrutinee, fn_key),
                arms: arms
                    .iter()
                    .map(|arm| MatchArm {
                        pattern: arm.pattern.clone(),
                        body: self.lower_block(&arm.body, fn_key),
                        span: arm.span,
                    })
                    .collect(),
                span: *span,
            },
            ast::Stmt::Return { value, span } => Stmt::Return {
                value: value.as_ref().map(|e| self.lower_expr(e, fn_key)),
                span: *span,
            },
            ast::Stmt::Break(sp) => Stmt::Break(*sp),
            ast::Stmt::Continue(sp) => Stmt::Continue(*sp),
            ast::Stmt::Block(b) => Stmt::Block(self.lower_block(b, fn_key)),
            ast::Stmt::Unsafe { body, span } => Stmt::Unsafe {
                body: self.lower_block(body, fn_key),
                span: *span,
            },
            ast::Stmt::Pas { code, body_span, span } => Stmt::Pas {
                code: *code,
                body_span: *body_span,
                span: *span,
            },
            ast::Stmt::Defer { expr, span } => Stmt::Defer {
                expr: Box::new(self.lower_expr(expr, fn_key)),
                span: *span,
            },
            ast::Stmt::Error(sp) => Stmt::Error(*sp),
        }
    }
}

struct AliasCollector<'a> {
    interner: &'a Interner,
    array_types: BTreeMap<String, (u32, String)>,
    opt_types: BTreeMap<String, Type>,
    ptr_types: BTreeMap<String, Type>,
    span_types: BTreeMap<String, Type>,
    dyn_arr_types: BTreeMap<String, Type>,
    res_types: BTreeMap<String, (Type, Type)>,
    fn_ptr_types: BTreeMap<String, (Vec<Type>, Type)>,
    minmax_types: BTreeMap<String, Type>,
}

impl<'a> AliasCollector<'a> {
    fn collect(&mut self, ty: &Type) {
        if ty.contains_generic()
            || matches!(
                ty,
                Type::Error
                    | Type::IntLiteral
                    | Type::FloatLiteral
                    | Type::ConstValue(_)
            )
        {
            return;
        }
        match ty {
            Type::Array { elem, len } => {
                self.collect(elem);
                let alias = ty.pascal_type(self.interner);
                self.array_types
                    .entry(alias)
                    .or_insert((*len, elem.pascal_type(self.interner)));
            }
            Type::Optional(inner) => {
                self.collect(inner);
                let alias = ty.pascal_type(self.interner);
                self.opt_types.entry(alias).or_insert((**inner).clone());
            }
            Type::Ptr(elem) | Type::MutPtr(elem) => {
                self.collect(elem);
                let alias = ty.pascal_type(self.interner);
                self.ptr_types.entry(alias).or_insert((**elem).clone());
            }
            Type::Span(elem) => {
                self.collect(elem);
                let ptr_alias = Type::Ptr(elem.clone()).pascal_type(self.interner);
                self.ptr_types.entry(ptr_alias).or_insert((**elem).clone());
                let alias = ty.pascal_type(self.interner);
                self.span_types.entry(alias).or_insert((**elem).clone());
            }
            Type::DynArray(elem) => {
                self.collect(elem);
                let alias = ty.pascal_type(self.interner);
                self.dyn_arr_types.entry(alias).or_insert((**elem).clone());
            }
            Type::Result { ok, err } => {
                self.collect(ok);
                self.collect(err);
                let alias = ty.pascal_type(self.interner);
                self.res_types
                    .entry(alias)
                    .or_insert(((**ok).clone(), (**err).clone()));
            }
            Type::FuncPtr { params, ret, .. } => {
                for p in params {
                    self.collect(p);
                }
                self.collect(ret);
                let alias = ty.pascal_type(self.interner);
                self.fn_ptr_types
                    .entry(alias)
                    .or_insert((params.clone(), (**ret).clone()));
            }
            _ => {}
        }
    }

    fn collect_all(&mut self, checked: &CheckedProgram) {
        for ty in checked.global_types.values() {
            self.collect(ty);
        }
        for sig in &checked.func_sigs {
            if sig.generics.is_empty() {
                for (_, _, pt) in &sig.params {
                    self.collect(pt);
                }
                self.collect(&sig.ret);
            }
        }
        for inst in &checked.mono_instances {
            for (_, _, pt) in &inst.params {
                self.collect(pt);
            }
            self.collect(&inst.ret);
        }
        for mono in &checked.struct_monos {
            for (_, ft) in &mono.fields {
                self.collect(ft);
            }
        }
        for inst in &checked.mono_method_instances {
            for (_, _, pt) in &inst.params {
                self.collect(pt);
            }
            self.collect(&inst.ret);
        }
        for sdef in checked.structs.values() {
            for (_, ft) in &sdef.fields {
                self.collect(ft);
            }
            for msig in sdef.methods.values() {
                for (_, _, pt) in &msig.params {
                    self.collect(pt);
                }
                self.collect(&msig.ret);
            }
        }
        for edef in checked.enums.values() {
            for (_, payload) in &edef.cases {
                for pt in payload {
                    self.collect(pt);
                }
            }
        }
        for ty in checked.local_types.values() {
            self.collect(ty);
        }
        for ty in checked.local_decl_types.values() {
            self.collect(ty);
        }
        for ty in checked.fn_local_decl_types.values() {
            self.collect(ty);
        }
        for ty in checked.expr_types.values() {
            self.collect(ty);
        }
        for ty in checked.fn_expr_types.values() {
            self.collect(ty);
        }
        let mut check_minmax = |ct: &CallTarget, ty: Option<&Type>| {
            if matches!(
                ct,
                CallTarget::BuiltinMin | CallTarget::BuiltinMax | CallTarget::BuiltinClamp
            ) {
                if let Some(ty) = ty {
                    let code = ty.mangle_code(self.interner);
                    self.minmax_types.entry(code).or_insert_with(|| ty.clone());
                }
            }
        };
        for (&(lo, hi), ct) in &checked.call_targets {
            check_minmax(ct, checked.expr_types.get(&(lo, hi)));
        }
        for (&(ref fk, lo, hi), ct) in &checked.fn_call_targets {
            check_minmax(ct, checked.fn_expr_types.get(&(fk.clone(), lo, hi)));
        }
    }
}
