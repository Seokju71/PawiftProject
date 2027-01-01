use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use crate::ast::*;
use crate::span::{Interner, Span, Sym};
use crate::ty::{
    enum_case_pascal_name, mangle_pascal_ident, variant_field_pascal_name, Type,
};
use crate::typecheck::{CallTarget, CheckedProgram, FnKey, FuncId, MonoInstance, MonoMethodInstance};

#[derive(Debug, Clone, Default)]
pub struct EmitOptions {
    pub imports: Vec<String>,
    pub use_visibility: bool,
    /// Type aliases already declared by an imported unit (or the runtime).
    /// The emitter references them instead of re-declaring a distinct type.
    pub skip_type_aliases: HashSet<String>,
    /// Transitive provider units needed in the FPC `uses` clause so imported
    /// type aliases resolve (for example a unit re-exposing a Result type
    /// originally declared by an ancestor unit).
    pub extra_uses: Vec<String>,
}

pub fn emit(
    unit_name: &str,
    program: &Program,
    checked: &CheckedProgram,
    interner: &Interner,
) -> String {
    emit_with_options(unit_name, program, checked, interner, &EmitOptions::default())
}

pub fn emit_with_options(
    unit_name: &str,
    program: &Program,
    checked: &CheckedProgram,
    interner: &Interner,
    opts: &EmitOptions,
) -> String {
    let mut e = Emitter {
        unit_name,
        checked,
        interner,
        opts,
        array_types: BTreeMap::new(),
        opt_types: BTreeMap::new(),
        ptr_types: BTreeMap::new(),
        span_types: BTreeMap::new(),
        dyn_arr_types: BTreeMap::new(),
        res_types: BTreeMap::new(),
        fn_ptr_types: BTreeMap::new(),
        minmax_types: BTreeMap::new(),
        local_array_consts: HashMap::new(),
        byte_str_consts: HashMap::new(),
        const_ints: HashMap::new(),
    };
    e.emit_program(program)
}

/// Collect the names of all structural type aliases the emitter would declare
/// for this unit (excluding aliases shared from `runtime/s2p_rt.pas`).
pub fn type_alias_names(
    program: &Program,
    checked: &CheckedProgram,
    interner: &Interner,
) -> HashSet<String> {
    let opts = EmitOptions::default();
    let mut e = Emitter {
        unit_name: "",
        checked,
        interner,
        opts: &opts,
        array_types: BTreeMap::new(),
        opt_types: BTreeMap::new(),
        ptr_types: BTreeMap::new(),
        span_types: BTreeMap::new(),
        dyn_arr_types: BTreeMap::new(),
        res_types: BTreeMap::new(),
        fn_ptr_types: BTreeMap::new(),
        minmax_types: BTreeMap::new(),
        local_array_consts: HashMap::new(),
        byte_str_consts: HashMap::new(),
        const_ints: HashMap::new(),
    };
    e.collect_all_types(program);
    let mut out = HashSet::new();
    for k in e.array_types.keys() {
        out.insert(k.clone());
    }
    for k in e.opt_types.keys() {
        out.insert(k.clone());
    }
    for k in e.ptr_types.keys() {
        if !is_rt_shared_type(k) {
            out.insert(k.clone());
        }
    }
    for k in e.span_types.keys() {
        if !is_rt_shared_type(k) {
            out.insert(k.clone());
        }
    }
    for k in e.dyn_arr_types.keys() {
        if !is_rt_shared_type(k) {
            out.insert(k.clone());
        }
    }
    for k in e.res_types.keys() {
        out.insert(k.clone());
    }
    for k in e.fn_ptr_types.keys() {
        out.insert(k.clone());
    }
    out
}

pub(crate) fn is_rt_shared_type(name: &str) -> bool {
    matches!(
        name,
        "Pi8" | "Pi16" | "Pi32" | "Pi64" | "Pu8" | "Pu16" | "Pu32" | "Pu64"
        | "Pf32" | "Pf64" | "Pbool" | "PString"
        | "TSpan_i8" | "TSpan_i16" | "TSpan_i32" | "TSpan_i64"
        | "TSpan_u8" | "TSpan_u16" | "TSpan_u32" | "TSpan_u64"
        | "TSpan_f32" | "TSpan_f64" | "TSpan_bool"
        | "TDynArr_i8" | "TDynArr_i16" | "TDynArr_i32" | "TDynArr_i64"
        | "TDynArr_u8" | "TDynArr_u16" | "TDynArr_u32" | "TDynArr_u64"
        | "TDynArr_f32" | "TDynArr_f64" | "TDynArr_bool" | "TDynArr_String"
    )
}

struct Emitter<'a> {
    unit_name: &'a str,
    checked: &'a CheckedProgram,
    interner: &'a Interner,
    opts: &'a EmitOptions,
    const_ints: HashMap<Sym, i64>,
    array_types: BTreeMap<String, (u32, String)>,
    opt_types: BTreeMap<String, Type>,
    ptr_types: BTreeMap<String, Type>,
    span_types: BTreeMap<String, Type>,
    dyn_arr_types: BTreeMap<String, Type>,
    res_types: BTreeMap<String, (Type, Type)>,
    fn_ptr_types: BTreeMap<String, (Vec<Type>, Type)>,
    minmax_types: BTreeMap<String, Type>,
    local_array_consts: HashMap<(u32, u32), String>,
    byte_str_consts: HashMap<(u32, u32), (String, usize)>,
}

impl<'a> Emitter<'a> {
    fn collect_array_type(&mut self, ty: &Type) {
        match ty {
            Type::Array { elem, len } => {
                self.collect_array_type(elem);
                let alias = ty.pascal_type(self.interner);
                self.array_types
                    .entry(alias)
                    .or_insert((*len, elem.pascal_type(self.interner)));
            }
            Type::Optional(inner) => {
                self.collect_array_type(inner);
                let alias = ty.pascal_type(self.interner);
                self.opt_types.entry(alias).or_insert((**inner).clone());
            }
            Type::Ptr(elem) | Type::MutPtr(elem) => {
                self.collect_array_type(elem);
                let alias = ty.pascal_type(self.interner);
                self.ptr_types.entry(alias).or_insert((**elem).clone());
            }
            Type::Span(elem) => {
                self.collect_array_type(elem);
                let ptr_alias = Type::Ptr(elem.clone()).pascal_type(self.interner);
                self.ptr_types.entry(ptr_alias).or_insert((**elem).clone());
                let alias = ty.pascal_type(self.interner);
                self.span_types.entry(alias).or_insert((**elem).clone());
            }
            Type::DynArray(elem) => {
                self.collect_array_type(elem);
                let alias = ty.pascal_type(self.interner);
                self.dyn_arr_types.entry(alias).or_insert((**elem).clone());
            }
            Type::Result { ok, err } => {
                self.collect_array_type(ok);
                self.collect_array_type(err);
                let alias = ty.pascal_type(self.interner);
                self.res_types
                    .entry(alias)
                    .or_insert(((**ok).clone(), (**err).clone()));
            }
            Type::FuncPtr { params, ret, .. } => {
                for p in params {
                    self.collect_array_type(p);
                }
                self.collect_array_type(ret);
                let alias = ty.pascal_type(self.interner);
                self.fn_ptr_types
                    .entry(alias)
                    .or_insert((params.clone(), (**ret).clone()));
            }
            _ => {}
        }
    }

    fn type_skipped(&self, alias: &str) -> bool {
        self.opts.skip_type_aliases.contains(alias)
            || is_rt_shared_type(alias)
    }

    fn collect_local_array_consts(
        &mut self,
        blk: &Block,
        fn_key: &FnKey,
        const_lines: &mut Vec<String>,
    ) {
        for stmt in &blk.stmts {
            match stmt {
                Stmt::Let {
                    name,
                    init: Some(init_e),
                    ..
                }
                | Stmt::Var {
                    name,
                    init: Some(init_e),
                    ..
                } => {
                    if matches!(init_e, Expr::ArrayLit { .. }) {
                        if let Some(ty) = self.checked.local_types.get(&(fn_key.clone(), *name)) {
                            let vname = mangle_pascal_ident(self.interner.resolve(*name));
                            let cname = format!("_c_{vname}_0");
                            let val_str = self.emit_const_expr(init_e);
                            const_lines.push(format!(
                                "  {cname}: {} = {val_str};",
                                ty.pascal_type(self.interner)
                            ));
                            let sp = init_e.span();
                            self.local_array_consts.insert((sp.lo, sp.hi), cname);
                        }
                    }
                }
                Stmt::If {
                    then_blk, else_blk, ..
                } => {
                    self.collect_local_array_consts(then_blk, fn_key, const_lines);
                    if let Some(eb) = else_blk {
                        if let Stmt::Block(b) = eb.as_ref() {
                            self.collect_local_array_consts(b, fn_key, const_lines);
                        }
                    }
                }
                Stmt::While { body, .. } | Stmt::For { body, .. } | Stmt::Unsafe { body, .. } => {
                    self.collect_local_array_consts(body, fn_key, const_lines);
                }
                Stmt::Block(b) => self.collect_local_array_consts(b, fn_key, const_lines),
                _ => {}
            }
        }
    }

    fn collect_byte_strs_in_block(&mut self, block: &Block, const_lines: &mut Vec<String>) {
        for stmt in &block.stmts {
            match stmt {
                Stmt::Let { init: Some(e), .. } | Stmt::Var { init: Some(e), .. } => {
                    self.collect_byte_strs_in_expr(e, const_lines);
                }
                Stmt::Assign { lhs, rhs, .. } => {
                    self.collect_byte_strs_in_expr(lhs, const_lines);
                    self.collect_byte_strs_in_expr(rhs, const_lines);
                }
                Stmt::Expr { expr: e, .. } | Stmt::Return { value: Some(e), .. } => {
                    self.collect_byte_strs_in_expr(e, const_lines);
                }
                Stmt::If {
                    cond,
                    then_blk,
                    else_blk,
                    ..
                } => {
                    self.collect_byte_strs_in_expr(cond, const_lines);
                    self.collect_byte_strs_in_block(then_blk, const_lines);
                    if let Some(eb) = else_blk {
                        match eb.as_ref() {
                            Stmt::Block(b) => self.collect_byte_strs_in_block(b, const_lines),
                            other => {
                                let tmp = Block {
                                    stmts: vec![other.clone()],
                                    span: block.span,
                                };
                                self.collect_byte_strs_in_block(&tmp, const_lines);
                            }
                        }
                    }
                }
                Stmt::While { cond, body, .. } => {
                    self.collect_byte_strs_in_expr(cond, const_lines);
                    self.collect_byte_strs_in_block(body, const_lines);
                }
                Stmt::For { iter, body, .. } => {
                    self.collect_byte_strs_in_expr(iter, const_lines);
                    self.collect_byte_strs_in_block(body, const_lines);
                }
                Stmt::Match { scrutinee, arms, .. } => {
                    self.collect_byte_strs_in_expr(scrutinee, const_lines);
                    for arm in arms {
                        self.collect_byte_strs_in_block(&arm.body, const_lines);
                    }
                }
                Stmt::Unsafe { body, .. } | Stmt::Block(body) => {
                    self.collect_byte_strs_in_block(body, const_lines);
                }
                _ => {}
            }
        }
    }

    fn collect_byte_strs_in_expr(&mut self, expr: &Expr, const_lines: &mut Vec<String>) {
        match expr {
            Expr::ByteStr { value, span } => {
                let key = (span.lo, span.hi);
                if self.byte_str_consts.contains_key(&key) {
                    return;
                }
                let bytes = self.interner.resolve(*value).as_bytes();
                let idx = self.byte_str_consts.len();
                let cname = format!("_bstr_{idx}");
                if !bytes.is_empty() {
                    let elems: Vec<String> = bytes.iter().map(|b| b.to_string()).collect();
                    const_lines.push(format!(
                        "  {cname}: array[0..{}] of Byte = ({});",
                        bytes.len() - 1,
                        elems.join(", ")
                    ));
                }
                self.byte_str_consts.insert(key, (cname, bytes.len()));
            }
            Expr::StrInterp { parts, .. } => {
                for p in parts {
                    if let StrInterpPart::Expr { expr: e, .. } = p {
                        self.collect_byte_strs_in_expr(e, const_lines);
                    }
                }
            }
            Expr::Unary { operand, .. }
            | Expr::Cast { expr: operand, .. }
            | Expr::Unwrap { operand, .. }
            | Expr::Propagate { operand, .. } => {
                self.collect_byte_strs_in_expr(operand, const_lines);
            }
            Expr::Binary { lhs, rhs, .. } => {
                self.collect_byte_strs_in_expr(lhs, const_lines);
                self.collect_byte_strs_in_expr(rhs, const_lines);
            }
            Expr::Call { callee, args, .. } => {
                self.collect_byte_strs_in_expr(callee, const_lines);
                for a in args {
                    self.collect_byte_strs_in_expr(&a.value, const_lines);
                }
            }
            Expr::Index { base, index, .. } => {
                self.collect_byte_strs_in_expr(base, const_lines);
                self.collect_byte_strs_in_expr(index, const_lines);
            }
            Expr::Member { base, .. } => {
                self.collect_byte_strs_in_expr(base, const_lines);
            }
            Expr::Range { start, end, .. } => {
                self.collect_byte_strs_in_expr(start, const_lines);
                self.collect_byte_strs_in_expr(end, const_lines);
            }
            Expr::ArrayLit { elems, .. } => {
                for e in elems {
                    self.collect_byte_strs_in_expr(e, const_lines);
                }
            }
            Expr::FnLit { body, .. } => {
                self.collect_byte_strs_in_block(body, const_lines);
            }
            _ => {}
        }
    }

    fn collect_all_types(&mut self, _program: &Program) {
        for ty in self.checked.global_types.values() {
            self.collect_array_type(ty);
        }
        for sig in &self.checked.func_sigs {
            if sig.generics.is_empty() {
                for (_, _, pt) in &sig.params {
                    self.collect_array_type(pt);
                }
                self.collect_array_type(&sig.ret);
            }
        }
        for inst in &self.checked.mono_instances {
            for (_, _, pt) in &inst.params {
                self.collect_array_type(pt);
            }
            self.collect_array_type(&inst.ret);
        }
        for mono in &self.checked.struct_monos {
            for (_, ft) in &mono.fields {
                self.collect_array_type(ft);
            }
        }
        for inst in &self.checked.mono_method_instances {
            for (_, _, pt) in &inst.params {
                self.collect_array_type(pt);
            }
            self.collect_array_type(&inst.ret);
        }
        for sdef in self.checked.structs.values() {
            for (_, ft) in &sdef.fields {
                self.collect_array_type(ft);
            }
            for msig in sdef.methods.values() {
                for (_, _, pt) in &msig.params {
                    self.collect_array_type(pt);
                }
                self.collect_array_type(&msig.ret);
            }
        }
        for edef in self.checked.enums.values() {
            for (_, payload) in &edef.cases {
                for pt in payload {
                    self.collect_array_type(pt);
                }
            }
        }
        for ty in self.checked.local_types.values() {
            self.collect_array_type(ty);
        }
        for ty in self.checked.expr_types.values() {
            self.collect_array_type(ty);
        }
        for (&(lo, hi), ct) in &self.checked.call_targets {
            if matches!(
                ct,
                CallTarget::BuiltinMin | CallTarget::BuiltinMax | CallTarget::BuiltinClamp
            ) {
                if let Some(ty) = self.checked.expr_types.get(&(lo, hi)) {
                    let code = ty.mangle_code(self.interner);
                    self.minmax_types.entry(code).or_insert_with(|| ty.clone());
                }
            }
        }

    }

    fn emit_program(&mut self, program: &Program) -> String {
        self.collect_all_types(program);

        let has_main = program
            .decls
            .iter()
            .any(|d| matches!(d, Decl::Func(f) if self.interner.resolve(f.name) == "main"));

        let mut out = String::new();
        if has_main {
            let _ = writeln!(out, "program {};", self.unit_name);
        } else {
            let _ = writeln!(out, "unit {};", self.unit_name);
        }
        out.push_str("{$mode objfpc}{$H+}\n");
        out.push_str("{$modeswitch advancedrecords}\n");
        if self.checked.uses_pointermath {
            out.push_str("{$POINTERMATH ON}\n");
        }
        out.push_str("{$BOOLEVAL OFF}\n");

        let mut linklibs = Vec::new();
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            if matches!(decl, Decl::Func(_)) {
                if let Some(&fid) = self.checked.func_decl_indices.get(&decl_idx) {
                    if let Some(ext) = self.checked.externs.get(&fid) {
                        if let Some(ref lib) = ext.lib {
                            if !linklibs.contains(lib) {
                                linklibs.push(lib.clone());
                            }
                        }
                    }
                }
            }
        }
        for lib in &linklibs {
            let _ = writeln!(out, "{{$linklib {lib}}}");
        }
        out.push('\n');

        if !has_main {
            out.push_str("interface\n\n");
        }
        let mut pas_uses_prefix = String::new();
        for decl in &program.decls {
            if let Decl::PasUses { units, .. } = decl {
                for u_sym in units {
                    let raw = self.interner.resolve(*u_sym);
                    if let Some((cond, unit_name)) = raw.split_once(':') {
                        let _ = write!(
                            pas_uses_prefix,
                            "{{$ifdef {cond}}}{unit_name}, {{$endif}}"
                        );
                    } else {
                        let _ = write!(pas_uses_prefix, "{raw}, ");
                    }
                }
            }
        }
        let mut deps: Vec<String> = Vec::new();
        if self.checked.uses_sysutils {
            deps.push("SysUtils".to_string());
        }
        for imp in &self.opts.imports {
            if !deps.contains(imp) {
                deps.push(imp.clone());
            }
        }
        for imp in &self.opts.extra_uses {
            if !deps.contains(imp) {
                deps.push(imp.clone());
            }
        }
        if deps.is_empty() {
            let _ = writeln!(out, "uses {pas_uses_prefix}s2p_rt;\n");
        } else {
            let _ = writeln!(out, "uses {pas_uses_prefix}s2p_rt, {};\n", deps.join(", "));
        }

        let is_visible_in_iface = |sym: Sym| -> bool {
            has_main || !self.opts.use_visibility || self.checked.pub_names.contains(&sym)
        };


        // Type section (public types if unit, all types if program)
        let has_type_decls = !self.checked.struct_monos.is_empty()
            || self.array_types.keys().any(|k| !self.type_skipped(k))
            || self.opt_types.keys().any(|k| !self.type_skipped(k))
            || self.ptr_types.keys().any(|k| !self.type_skipped(k))
            || self.span_types.keys().any(|k| !self.type_skipped(k))
            || self.dyn_arr_types.keys().any(|k| !self.type_skipped(k))
            || self.res_types.keys().any(|k| !self.type_skipped(k))
            || self.fn_ptr_types.keys().any(|k| !self.type_skipped(k))
            || program.decls.iter().any(|d| match d {
                Decl::Struct(s) => is_visible_in_iface(s.name),
                Decl::Enum(e) => is_visible_in_iface(e.name),
                Decl::Interface(i) => is_visible_in_iface(i.name),
                _ => false,
            });
        if has_type_decls {
            out.push_str("type\n");
            let mut first_block = true;
            if self.array_types.keys().any(|k| !self.type_skipped(k)) {
                for (alias, (len, elem_pas)) in &self.array_types {
                    if self.type_skipped(alias) {
                        continue;
                    }
                    let _ = writeln!(out, "  {alias} = array[0..{}] of {elem_pas};", len - 1);
                }
                first_block = false;
            }
            for (ptr_alias, elem_ty) in &self.ptr_types {
                if self.type_skipped(ptr_alias) {
                    continue;
                }
                if !first_block {
                    out.push('\n');
                }
                first_block = false;
                let _ = writeln!(out, "  {ptr_alias} = ^{};", elem_ty.pascal_type(self.interner));
            }
            for (span_alias, elem_ty) in &self.span_types {
                if self.type_skipped(span_alias) {
                    continue;
                }
                if !first_block {
                    out.push('\n');
                }
                first_block = false;
                let ptr_alias = Type::Ptr(Box::new(elem_ty.clone())).pascal_type(self.interner);
                let _ = writeln!(out, "  {span_alias} = record");
                let _ = writeln!(out, "      Ptr: {ptr_alias};");
                let _ = writeln!(out, "      Len: LongInt;");
                let _ = writeln!(out, "    end;");
            }
            for (da_alias, elem_ty) in &self.dyn_arr_types {
                if self.type_skipped(da_alias) {
                    continue;
                }
                if !first_block {
                    out.push('\n');
                }
                first_block = false;
                let _ = writeln!(out, "  {da_alias} = array of {};", elem_ty.pascal_type(self.interner));
            }
            for (fn_alias, (params, ret)) in &self.fn_ptr_types {
                if self.type_skipped(fn_alias) {
                    continue;
                }
                if !first_block {
                    out.push('\n');
                }
                first_block = false;
                let ps: Vec<String> = params
                    .iter()
                    .enumerate()
                    .map(|(i, p)| format!("p{i}: {}", p.pascal_type(self.interner)))
                    .collect();
                let pstr = if ps.is_empty() {
                    String::new()
                } else {
                    format!("({})", ps.join("; "))
                };
                if *ret == Type::Unit {
                    let _ = writeln!(out, "  {fn_alias} = procedure{pstr};");
                } else {
                    let _ = writeln!(
                        out,
                        "  {fn_alias} = function{pstr}: {};",
                        ret.pascal_type(self.interner)
                    );
                }
            }
            for (opt_alias, inner_ty) in &self.opt_types {
                if self.type_skipped(opt_alias) {
                    continue;
                }
                if !first_block {
                    out.push('\n');
                }
                first_block = false;
                let _ = writeln!(out, "  {opt_alias} = record");
                let _ = writeln!(out, "      present: Boolean;");
                let _ = writeln!(out, "      value: {};", inner_ty.pascal_type(self.interner));
                let _ = writeln!(out, "    end;");
            }
            for decl in &program.decls {
                match decl {
                    Decl::Interface(i) if is_visible_in_iface(i.name) => {
                        if !first_block {
                            out.push('\n');
                        }
                        first_block = false;
                        self.emit_interface_type(i, &mut out);
                    }
                    Decl::Enum(e) if is_visible_in_iface(e.name) => {
                        if !first_block {
                            out.push('\n');
                        }
                        first_block = false;
                        self.emit_enum_type(e, &mut out);
                    }
                    Decl::Struct(s) if is_visible_in_iface(s.name) => {
                        if !first_block {
                            out.push('\n');
                        }
                        first_block = false;
                        if let Some(&al) = self.checked.align_attrs.get(&s.name) {
                            let _ = writeln!(out, "  {{$PUSH}}{{$CODEALIGN RECORDMIN={al}}}");
                            self.emit_struct_type(s, &mut out);
                            out.push_str("  {$POP}\n");
                        } else {
                            self.emit_struct_type(s, &mut out);
                        }
                    }
                    _ => {}
                }
            }
            self.emit_struct_mono_types(&mut out, true, has_main);
            for (res_alias, (ok_ty, err_ty)) in &self.res_types {
                if self.type_skipped(res_alias) {
                    continue;
                }
                if !first_block {
                    out.push('\n');
                }
                first_block = false;
                // Non-variant record so managed payloads (String, [T], ...)
                // are legal under FPC's "managed types in variant records"
                // restriction. Both branch fields exist; only the active one
                // is meaningful for the current IsOk tag.
                let _ = writeln!(out, "  {res_alias} = record");
                let _ = writeln!(out, "      IsOk: Boolean;");
                let _ = writeln!(out, "      Ok_: {};", ok_ty.pascal_type(self.interner));
                let _ = writeln!(out, "      Err_: {};", err_ty.pascal_type(self.interner));
                let _ = writeln!(out, "    end;");
            }
            out.push('\n');
        }

        // Const section (global consts + global var array lits + local array lits)
        let mut const_lines = Vec::new();
        let mut init_stmts = Vec::new();
        for decl in &program.decls {
            match decl {
                Decl::Const { name, value, .. } => {
                    let cname = mangle_pascal_ident(self.interner.resolve(*name));
                    let ty = &self.checked.global_types[name];
                    if let Some(iv) = self.eval_const_i64(value) {
                        self.const_ints.insert(*name, iv);
                    }
                    let val_str = self.emit_const_expr(value);
                    const_lines.push(format!(
                        "  {cname}: {} = {val_str};",
                        ty.pascal_type(self.interner)
                    ));
                }
                Decl::Var { name, init, .. } => {
                    if let Some(init_expr) = init {
                        let vname = mangle_pascal_ident(self.interner.resolve(*name));
                        let ty = &self.checked.global_types[name];
                        if matches!(init_expr, Expr::ArrayLit { .. }) {
                            let promoted = format!("_c_{vname}_0");
                            let val_str = self.emit_const_expr(init_expr);
                            const_lines.push(format!(
                                "  {promoted}: {} = {val_str};",
                                ty.pascal_type(self.interner)
                            ));
                            init_stmts.push(format!("  {vname} := {promoted};"));
                        } else {
                            let val_str = self.emit_const_expr(init_expr);
                            init_stmts.push(format!("  {vname} := {val_str};"));
                        }
                    }
                }
                _ => {}
            }
        }
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            match decl {
                Decl::Func(f) => {
                    if let Some(body) = &f.body {
                        self.collect_byte_strs_in_block(body, &mut const_lines);
                        if f.generics.is_empty() {
                            if let Some(&fid) = self.checked.func_decl_indices.get(&decl_idx) {
                                self.collect_local_array_consts(body, &FnKey::Free(fid), &mut const_lines);
                            }
                        }
                    }
                }
                Decl::Struct(s) => {
                    for m in &s.methods {
                        if let Some(body) = &m.func.body {
                            self.collect_byte_strs_in_block(body, &mut const_lines);
                        }
                    }
                }
                Decl::Extension(ext) => {
                    for m in &ext.methods {
                        if let Some(body) = &m.func.body {
                            self.collect_byte_strs_in_block(body, &mut const_lines);
                        }
                    }
                }
                _ => {}
            }
        }
        if !const_lines.is_empty() {
            out.push_str("const\n");
            for line in const_lines {
                out.push_str(&line);
                out.push('\n');
            }
            out.push('\n');
        }

        // Global var section
        let mut var_lines = Vec::new();
        for decl in &program.decls {
            if let Decl::Var { name, .. } = decl {
                let vname = mangle_pascal_ident(self.interner.resolve(*name));
                let ty = &self.checked.global_types[name];
                if let Some(&al) = self.checked.align_attrs.get(name) {
                    var_lines.push(format!("  {{$PUSH}}{{$CODEALIGN VARMIN={al}}}"));
                    var_lines.push(format!("  {vname}: {};", ty.pascal_type(self.interner)));
                    var_lines.push("  {$POP}".to_string());
                } else {
                    var_lines.push(format!("  {vname}: {};", ty.pascal_type(self.interner)));
                }
            }
        }
        if !var_lines.is_empty() {
            out.push_str("var\n");
            for line in var_lines {
                out.push_str(&line);
                out.push('\n');
            }
            out.push('\n');
        }

        // Extern declarations
        let mut had_extern = false;
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            if matches!(decl, Decl::Func(_)) {
                if let Some(&fid) = self.checked.func_decl_indices.get(&decl_idx) {
                    if let Some(ext) = self.checked.externs.get(&fid) {
                        let header = self.emit_func_header(fid, false);
                        if let Some(ref lib) = ext.lib {
                            let _ = writeln!(
                                out,
                                "{header}; {}; external '{lib}' name '{}';",
                                ext.cc, ext.sym_name
                            );
                        } else {
                            let _ = writeln!(
                                out,
                                "{header}; {}; external name '{}';",
                                ext.cc, ext.sym_name
                            );
                        }
                        had_extern = true;
                    }
                }
            }
        }
        if had_extern {
            out.push('\n');
        }

        if !has_main {
            let mut emitted_proto = false;
            // U6: @pub struct constructor prototypes in interface
            for decl in &program.decls {
                if let Decl::Struct(s) = decl {
                    if is_visible_in_iface(s.name)
                        && !s.generics.iter().any(|g| g.is_const)
                    {
                        let _ = writeln!(out, "{};", self.emit_struct_ctor_header(s, false));
                        emitted_proto = true;
                    }
                }
            }
            for (decl_idx, decl) in program.decls.iter().enumerate() {
                if let Decl::Func(f) = decl {
                    if !is_visible_in_iface(f.name) {
                        continue;
                    }
                    if let Some(&fid) = self.checked.func_decl_indices.get(&decl_idx) {
                        if self.checked.externs.contains_key(&fid) {
                            continue;
                        }
                        if f.generics.is_empty() {
                            let _ = writeln!(out, "{};", self.emit_func_header(fid, false));
                            emitted_proto = true;
                        } else {
                            for inst in self.checked.mono_instances.iter().filter(|m| m.func_id == fid) {
                                let _ = writeln!(out, "{};", self.emit_mono_header(inst, false));
                                emitted_proto = true;
                            }
                        }
                    }
                }
            }
            if emitted_proto {
                out.push('\n');
            }
            out.push_str("implementation\n\n");

            // Private types in implementation
            if self.opts.use_visibility {
                let has_priv_types = program.decls.iter().any(|d| match d {
                    Decl::Struct(s) => !is_visible_in_iface(s.name),
                    Decl::Enum(e) => !is_visible_in_iface(e.name),
                    Decl::Interface(i) => !is_visible_in_iface(i.name),
                    _ => false,
                });
                if has_priv_types {
                    out.push_str("type\n");
                    let mut first_block = true;
                    for decl in &program.decls {
                        match decl {
                            Decl::Interface(i) if !is_visible_in_iface(i.name) => {
                                if !first_block { out.push('\n'); }
                                first_block = false;
                                self.emit_interface_type(i, &mut out);
                            }
                            Decl::Enum(e) if !is_visible_in_iface(e.name) => {
                                if !first_block { out.push('\n'); }
                                first_block = false;
                                self.emit_enum_type(e, &mut out);
                            }
                            Decl::Struct(s) if !is_visible_in_iface(s.name) => {
                                if !first_block { out.push('\n'); }
                                first_block = false;
                                self.emit_struct_type(s, &mut out);
                            }
                            _ => {}
                        }
                    }
                    self.emit_struct_mono_types(&mut out, false, has_main);
                    out.push('\n');
                }
            }
        }

        // Optional constructors (_some, _none)
        for (opt_alias, inner_ty) in &self.opt_types {
            let inner_pas = inner_ty.pascal_type(self.interner);
            let _ = writeln!(
                out,
                "function {opt_alias}_some(v: {inner_pas}): {opt_alias}; inline;"
            );
            out.push_str("begin\n");
            let _ = writeln!(out, "  Result := Default({opt_alias});");
            out.push_str("  Result.present := True;\n");
            out.push_str("  Result.value := v;\n");
            out.push_str("end;\n\n");
            let _ = writeln!(out, "function {opt_alias}_none: {opt_alias}; inline;");
            out.push_str("begin\n");
            let _ = writeln!(out, "  Result := Default({opt_alias});");
            out.push_str("  Result.present := False;\n");
            out.push_str("end;\n\n");
        }

        // Result constructors (_ok, _err)
        for (res_alias, (ok_ty, err_ty)) in &self.res_types {
            let ok_pas = ok_ty.pascal_type(self.interner);
            let err_pas = err_ty.pascal_type(self.interner);
            let ok_big = ok_ty
                .size_of(&self.checked.structs, &self.checked.enums)
                .map(|sz| sz > 64)
                .unwrap_or(false);
            let ok_pref = if ok_big { "const " } else { "" };
            let _ = writeln!(
                out,
                "function {res_alias}_ok({ok_pref}v: {ok_pas}): {res_alias}; inline;"
            );
            out.push_str("begin\n");
            let _ = writeln!(out, "  Result := Default({res_alias});");
            out.push_str("  Result.IsOk := True;\n");
            out.push_str("  Result.Ok_ := v;\n");
            out.push_str("end;\n\n");
            let _ = writeln!(
                out,
                "function {res_alias}_err(e: {err_pas}): {res_alias}; inline;"
            );
            out.push_str("begin\n");
            let _ = writeln!(out, "  Result := Default({res_alias});");
            out.push_str("  Result.IsOk := False;\n");
            out.push_str("  Result.Err_ := e;\n");
            out.push_str("end;\n\n");
        }

        // Span helpers (_make, _sub, _from_arena)
        for (span_alias, elem_ty) in &self.span_types {
            let ptr_alias = Type::Ptr(Box::new(elem_ty.clone())).pascal_type(self.interner);
            let elem_pas = elem_ty.pascal_type(self.interner);
            let _ = writeln!(
                out,
                "function {span_alias}_make(Ptr: {ptr_alias}; Len: LongInt): {span_alias}; inline;"
            );
            out.push_str("begin\n");
            out.push_str("  Result.Ptr := Ptr;\n");
            out.push_str("  Result.Len := Len;\n");
            out.push_str("end;\n\n");

            let _ = writeln!(
                out,
                "function {span_alias}_sub(const s: {span_alias}; lo: LongInt; hi: LongInt): {span_alias}; inline;"
            );
            out.push_str("begin\n");
            out.push_str("  {$ifdef S2P_RT_GUARD}\n");
            out.push_str("  if (lo < 0) or (hi < lo) or (hi > s.Len) then rt_trap;\n");
            out.push_str("  {$endif}\n");
            out.push_str("  if lo < hi then Result.Ptr := s.Ptr + lo else Result.Ptr := nil;\n");
            out.push_str("  Result.Len := hi - lo;\n");
            out.push_str("end;\n\n");

            let _ = writeln!(
                out,
                "function {span_alias}_from_arena(var a: TS2pArena; n: LongInt): {span_alias}; inline;"
            );
            out.push_str("begin\n");
            let _ = writeln!(
                out,
                "  Result.Ptr := {ptr_alias}(rt_arena_alloc(a, PtrInt(n) * SizeOf({elem_pas}), 16));"
            );
            out.push_str("  Result.Len := n;\n");
            out.push_str("end;\n\n");

            if span_alias == "TSpan_u8" {
                out.push_str("function s2p_str_bytes(const s: AnsiString): TSpan_u8; inline;\n");
                out.push_str("begin\n");
                out.push_str("  if Length(s) > 0 then Result.Ptr := PByte(@s[1]) else Result.Ptr := nil;\n");
                out.push_str("  Result.Len := Length(s);\n");
                out.push_str("end;\n\n");
            }
        }

        // Dynamic array helpers (_push, _span)
        for (da_alias, elem_ty) in &self.dyn_arr_types {
            let elem_pas = elem_ty.pascal_type(self.interner);
            let _ = writeln!(
                out,
                "procedure {da_alias}_push(var a: {da_alias}; v: {elem_pas}); inline;"
            );
            out.push_str("var\n  n: LongInt;\nbegin\n");
            out.push_str("  n := Length(a);\n  SetLength(a, n + 1);\n  a[n] := v;\nend;\n\n");

            let span_ty = Type::Span(Box::new(elem_ty.clone()));
            let span_alias = span_ty.pascal_type(self.interner);
            if self.span_types.contains_key(&span_alias) {
                let _ = writeln!(
                    out,
                    "function {da_alias}_span(const a: {da_alias}): {span_alias}; inline;"
                );
                out.push_str("begin\n");
                out.push_str("  if Length(a) > 0 then Result.Ptr := @a[0] else Result.Ptr := nil;\n");
                out.push_str("  Result.Len := Length(a);\n");
                out.push_str("end;\n\n");
            }
        }

        // min / max / clamp helpers
        for (code, ty) in &self.minmax_types {
            let pas = ty.pascal_type(self.interner);
            let _ = writeln!(out, "function s2p_min_{code}(a: {pas}; b: {pas}): {pas}; inline;");
            out.push_str("begin\n  if a < b then Result := a else Result := b;\nend;\n\n");
            let _ = writeln!(out, "function s2p_max_{code}(a: {pas}; b: {pas}): {pas}; inline;");
            out.push_str("begin\n  if a > b then Result := a else Result := b;\nend;\n\n");
            let _ = writeln!(
                out,
                "function s2p_clamp_{code}(x: {pas}; lo: {pas}; hi: {pas}): {pas}; inline;"
            );
            out.push_str("begin\n  if x < lo then Result := lo else if x > hi then Result := hi else Result := x;\nend;\n\n");
        }

        // Hoisted pure fn literals (_fn_0, ...)
        for fl in &self.checked.fn_lits {
            let params_str = self.format_params(&fl.params);
            let header = if fl.ret == Type::Unit {
                format!("procedure {}{params_str}", fl.name)
            } else {
                format!(
                    "function {}{params_str}: {}",
                    fl.name,
                    fl.ret.pascal_type(self.interner)
                )
            };
            let key = FnKey::FnLit(fl.id);
            out.push_str(&self.emit_fn_body(&header, key, None, fl.is_realtime, &fl.ret, &fl.body));
            out.push('\n');
        }

        // On-demand forward prototypes for call-before-declare, mutual recursion, & struct-method->free-fn calls
        let mut name_to_decl: HashMap<String, (FuncId, usize)> = HashMap::new();
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            if let Decl::Func(f) = decl {
                if f.generics.is_empty() && f.body.is_some() {
                    if let Some(&fid) = self.checked.func_decl_indices.get(&decl_idx) {
                        let mname = self.checked.func_sigs[fid].mangled_name.clone();
                        name_to_decl.insert(mname, (fid, decl_idx));
                    }
                }
            }
        }
        let mut needs_forward: HashSet<FuncId> = HashSet::new();
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            match decl {
                Decl::Func(f) => {
                    if let Some(body) = &f.body {
                        for ((lo, hi), target) in &self.checked.call_targets {
                            if *lo >= body.span.lo && *hi <= body.span.hi {
                                if let CallTarget::Free { mangled_name, .. } = target {
                                    if let Some(&(target_fid, target_idx)) = name_to_decl.get(mangled_name) {
                                        if target_idx > decl_idx {
                                            needs_forward.insert(target_fid);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Decl::Struct(s) => {
                    for m in &s.methods {
                        if let Some(body) = &m.func.body {
                            for ((lo, hi), target) in &self.checked.call_targets {
                                if *lo >= body.span.lo && *hi <= body.span.hi {
                                    if let CallTarget::Free { mangled_name, .. } = target {
                                        if let Some(&(target_fid, _)) = name_to_decl.get(mangled_name) {
                                            needs_forward.insert(target_fid);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Decl::Extension(ext) => {
                    for m in &ext.methods {
                        if let Some(body) = &m.func.body {
                            for ((lo, hi), target) in &self.checked.call_targets {
                                if *lo >= body.span.lo && *hi <= body.span.hi {
                                    if let CallTarget::Free { mangled_name, .. } = target {
                                        if let Some(&(target_fid, _)) = name_to_decl.get(mangled_name) {
                                            needs_forward.insert(target_fid);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if !needs_forward.is_empty() {
            let mut emitted_any = false;
            for (decl_idx, decl) in program.decls.iter().enumerate() {
                if let Decl::Func(f) = decl {
                    if let Some(&fid) = self.checked.func_decl_indices.get(&decl_idx) {
                        if needs_forward.contains(&fid)
                            && (has_main || !is_visible_in_iface(f.name))
                        {
                            let _ = writeln!(out, "{}; forward;", self.emit_func_header(fid, true));
                            emitted_any = true;
                        }
                    }
                }
            }
            if emitted_any {
                out.push('\n');
            }
        }

        // Constructors
        for decl in &program.decls {
            if let Decl::Struct(s) = decl {
                self.emit_struct_ctor(s, &mut out);
                out.push('\n');
            }
        }
        self.emit_struct_mono_ctors(&mut out);
        for decl in &program.decls {
            if let Decl::Enum(e) = decl {
                if self.checked.enums[&e.name].has_payload {
                    self.emit_enum_ctors(e, &mut out);
                }
            }
        }

        // Extension methods (free functions)
        for decl in &program.decls {
            if let Decl::Extension(ext) = decl {
                if let TypeExpr::Named { path, .. } = &ext.target {
                    if path.len() == 1 {
                        let target_ty = Type::Struct(path[0]);
                        for m in &ext.methods {
                            if let Some(body) = &m.func.body {
                                out.push_str(&self.emit_ext_method(&target_ty, m, body));
                                out.push('\n');
                            }
                        }
                    }
                }
            }
        }

        // Bitcast helpers
        for (dst, src) in &self.checked.bitcasts {
            let dst_code = dst.mangle_code(self.interner);
            let src_code = src.mangle_code(self.interner);
            let dst_pas = dst.pascal_type(self.interner);
            let src_pas = src.pascal_type(self.interner);
            let _ = writeln!(
                out,
                "function bitcast_{dst_code}_{src_code}(x: {src_pas}): {dst_pas}; inline;"
            );
            out.push_str("var\n");
            let _ = writeln!(out, "  r: {dst_pas} absolute x;");
            out.push_str("begin\n");
            out.push_str("  Result := r;\n");
            out.push_str("end;\n\n");
        }

        // Struct methods
        for decl in &program.decls {
            if let Decl::Struct(s) = decl {
                // Const-generic templates have no direct Pascal type; their
                // methods are emitted per monomorphization below.
                let is_const_generic = self
                    .checked
                    .structs
                    .get(&s.name)
                    .map(|d| !d.const_params.is_empty())
                    .unwrap_or(false);
                if is_const_generic {
                    continue;
                }
                for m in &s.methods {
                    if let Some(body) = &m.func.body {
                        out.push_str(&self.emit_method(s.name, m, body));
                        out.push('\n');
                    }
                }
            }
        }

        // Monomorphized const-generic struct methods
        for inst in &self.checked.mono_method_instances {
            for decl in &program.decls {
                if let Decl::Struct(s) = decl {
                    if s.name == inst.base {
                        for m in &s.methods {
                            if m.func.name == inst.method {
                                if let Some(body) = &m.func.body {
                                    out.push_str(&self.emit_mono_method(inst, m, body));
                                    out.push('\n');
                                }
                            }
                        }
                    }
                }
            }
        }

        // Dyn thunks, VTable consts, and TDyn<I>_make
        let mut vtable_consts = Vec::new();
        for decl in &program.decls {
            if let Decl::Struct(s) = decl {
                let sname = self.interner.resolve(s.name);
                for &isym in &s.ifaces {
                    if let Some(idef) = self.checked.interfaces.get(&isym) {
                        let iname = self.interner.resolve(isym);
                        let mut field_inits = Vec::new();
                        for im in &idef.methods {
                            let mname = mangle_pascal_ident(self.interner.resolve(im.name));
                            let thunk_name = format!("thunk_T{sname}_{iname}_{mname}");
                            let extra_params = self.format_thunk_params(&im.params);
                            let call_args: Vec<String> = im
                                .params
                                .iter()
                                .map(|(pn, _, _)| mangle_pascal_ident(self.interner.resolve(*pn)))
                                .collect();
                            let call_suffix = if call_args.is_empty() {
                                String::new()
                            } else {
                                format!("({})", call_args.join(", "))
                            };
                            if im.ret == Type::Unit {
                                let _ = writeln!(
                                    out,
                                    "procedure {thunk_name}(Data: Pointer{extra_params});"
                                );
                                out.push_str("var\n");
                                let _ = writeln!(out, "  P: P{sname};");
                                out.push_str("begin\n");
                                let _ = writeln!(out, "  P := P{sname}(Data);");
                                let _ = writeln!(out, "  P^.{mname}{call_suffix};");
                                out.push_str("end;\n\n");
                            } else {
                                let _ = writeln!(
                                    out,
                                    "function {thunk_name}(Data: Pointer{extra_params}): {};",
                                    im.ret.pascal_type(self.interner)
                                );
                                out.push_str("var\n");
                                let _ = writeln!(out, "  P: P{sname};");
                                out.push_str("begin\n");
                                let _ = writeln!(out, "  P := P{sname}(Data);");
                                let _ = writeln!(out, "  Result := P^.{mname}{call_suffix};");
                                out.push_str("end;\n\n");
                            }
                            field_inits.push(format!("{mname}: @{thunk_name}"));
                        }
                        vtable_consts.push(format!(
                            "  VTable_T{sname}_{iname}: TVTable_{iname} = ({});",
                            field_inits.join("; ")
                        ));
                    }
                }
            }
        }
        if !vtable_consts.is_empty() {
            out.push_str("const\n");
            for line in vtable_consts {
                out.push_str(&line);
                out.push('\n');
            }
            out.push('\n');
        }
        for decl in &program.decls {
            if let Decl::Interface(i) = decl {
                let iname = self.interner.resolve(i.name);
                let _ = writeln!(
                    out,
                    "function TDyn{iname}_make(VTable: Pointer; Data: Pointer): TDyn{iname}; inline;"
                );
                out.push_str("begin\n");
                out.push_str("  Result.VTable := VTable;\n");
                out.push_str("  Result.Data := Data;\n");
                out.push_str("end;\n\n");
            }
        }

        // Functions & monomorphized instances in source declaration order
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            if let Decl::Func(f) = decl {
                if let (Some(&fid), Some(body)) =
                    (self.checked.func_decl_indices.get(&decl_idx), &f.body)
                {
                    if f.generics.is_empty() {
                        out.push_str(&self.emit_func(fid, body));
                        out.push('\n');
                    } else {
                        for inst in self.checked.mono_instances.iter().filter(|m| m.func_id == fid) {
                            out.push_str(&self.emit_mono_func(inst, body));
                            out.push('\n');
                        }
                    }
                }
            }
        }

        // Exports section
        for (fid, exp) in &self.checked.exports {
            let fname = &self.checked.func_sigs[*fid].mangled_name;
            let _ = writeln!(out, "exports {fname} name '{}';\n", exp.export_name);
        }

        if has_main {
            out.push_str("begin\n");
            for s in init_stmts {
                out.push_str(&s);
                out.push('\n');
            }
            out.push_str("  ExitCode := main();\n");
            out.push_str("  {$ifdef S2P_RT_GUARD}\n");
            out.push_str("  if rt_alloc_count <> 0 then ExitCode := 99;\n");
            out.push_str("  {$endif}\n");
            out.push_str("end.\n");
        } else {
            if !init_stmts.is_empty() {
                out.push_str("initialization\n");
                for s in init_stmts {
                    out.push_str(&s);
                    out.push('\n');
                }
            }
            out.push_str("end.\n");
        }

        out
    }

    fn format_thunk_params(&self, params: &[(Sym, Passing, Type)]) -> String {
        if params.is_empty() {
            return String::new();
        }
        let mut s = String::new();
        for (pn, passing, pt) in params {
            let prefix = match passing {
                Passing::Value => "",
                Passing::Const => "const ",
                Passing::InOut => "var ",
            };
            let _ = write!(
                s,
                "; {prefix}{}: {}",
                mangle_pascal_ident(self.interner.resolve(*pn)),
                pt.pascal_type(self.interner)
            );
        }
        s
    }

    fn emit_interface_type(&self, i: &InterfaceDecl, out: &mut String) {
        let idef = &self.checked.interfaces[&i.name];
        let iname = self.interner.resolve(i.name);
        let _ = writeln!(out, "  TVTable_{iname} = record");
        for im in &idef.methods {
            let mname = mangle_pascal_ident(self.interner.resolve(im.name));
            let extra = self.format_thunk_params(&im.params);
            if im.ret == Type::Unit {
                let _ = writeln!(out, "      {mname}: procedure(Data: Pointer{extra});");
            } else {
                let _ = writeln!(
                    out,
                    "      {mname}: function(Data: Pointer{extra}): {};",
                    im.ret.pascal_type(self.interner)
                );
            }
        }
        let _ = writeln!(out, "    end;");
        let _ = writeln!(out, "  PVTable_{iname} = ^TVTable_{iname};");
        let _ = writeln!(out, "  TDyn{iname} = record");
        let _ = writeln!(out, "      VTable: Pointer;");
        let _ = writeln!(out, "      Data: Pointer;");
        let _ = writeln!(out, "    end;");
    }

    fn emit_enum_type(&self, e: &EnumDecl, out: &mut String) {
        let edef = &self.checked.enums[&e.name];
        let ename = self.interner.resolve(e.name);
        let case_names: Vec<String> = edef
            .cases
            .iter()
            .map(|(csym, _)| enum_case_pascal_name(ename, self.interner.resolve(*csym)))
            .collect();
        if !edef.has_payload {
            let _ = writeln!(out, "  T{ename} = ({});", case_names.join(", "));
        } else {
            let _ = writeln!(out, "  T{ename}Kind = ({});", case_names.join(", "));
            let _ = writeln!(out, "  T{ename} = record");
            let _ = writeln!(out, "      case Kind: T{ename}Kind of");
            for (csym, payload) in &edef.cases {
                let cname_str = self.interner.resolve(*csym);
                let tag = enum_case_pascal_name(ename, cname_str);
                if payload.is_empty() {
                    let _ = writeln!(out, "        {tag}: ();");
                } else if payload.len() == 1 {
                    let field = variant_field_pascal_name(cname_str);
                    let _ = writeln!(
                        out,
                        "        {tag}: ({field}: {});",
                        payload[0].pascal_type(self.interner)
                    );
                } else {
                    let base = variant_field_pascal_name(cname_str);
                    let fields: Vec<String> = payload
                        .iter()
                        .enumerate()
                        .map(|(i, pt)| format!("{base}_{i}: {}", pt.pascal_type(self.interner)))
                        .collect();
                    let _ = writeln!(out, "        {tag}: ({});", fields.join("; "));
                }
            }
            let _ = writeln!(out, "      end;");
        }
    }

    fn emit_struct_mono_types(&self, out: &mut String, only_visible: bool, has_main: bool) {
        for mono in &self.checked.struct_monos {
            let visible = has_main
                || !self.opts.use_visibility
                || self.checked.pub_names.contains(&mono.base);
            if visible != only_visible {
                continue;
            }
            let _ = writeln!(out, "  {} = record", mono.pascal_name);
            for (fsym, fty) in &mono.fields {
                let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
                let _ = writeln!(out, "      {fname}: {};", fty.pascal_type(self.interner));
            }
            for inst in &self.checked.mono_method_instances {
                if inst.pascal_type == mono.pascal_name {
                    let mname = mangle_pascal_ident(self.interner.resolve(inst.method));
                    let params_str = self.format_params(&inst.params);
                    if inst.ret == Type::Unit {
                        let _ = writeln!(out, "      procedure {mname}{params_str};");
                    } else {
                        let _ = writeln!(
                            out,
                            "      function {mname}{params_str}: {};",
                            inst.ret.pascal_type(self.interner)
                        );
                    }
                }
            }
            let _ = writeln!(out, "    end;");
            let _ = writeln!(out, "  P{} = ^{};", &mono.pascal_name[1..], mono.pascal_name);
        }
    }

    fn emit_struct_mono_ctors(&self, out: &mut String) {
        for mono in &self.checked.struct_monos {
            let params: Vec<String> = mono
                .fields
                .iter()
                .map(|(fsym, fty)| {
                    let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
                    let is_big = fty
                        .size_of(&self.checked.structs, &self.checked.enums)
                        .map(|sz| sz > 64)
                        .unwrap_or(false);
                    let prefix = if is_big { "const " } else { "" };
                    format!("{prefix}{fname}: {}", fty.pascal_type(self.interner))
                })
                .collect();
            let _ = writeln!(
                out,
                "function {}_init({}): {}; inline;",
                mono.pascal_name,
                params.join("; "),
                mono.pascal_name
            );
            out.push_str("begin\n");
            for (fsym, _) in &mono.fields {
                let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
                let _ = writeln!(out, "  Result.{fname} := {fname};");
            }
            out.push_str("end;\n");
        }
    }

    fn emit_struct_type(&self, s: &StructDecl, out: &mut String) {
        // Const-generic templates have no direct Pascal type; each
        // monomorphization is emitted separately (emit_struct_mono_types).
        if s.generics.iter().any(|g| g.is_const) {
            return;
        }
        let sdef = &self.checked.structs[&s.name];
        let sname = self.interner.resolve(s.name);
        let _ = writeln!(out, "  T{sname} = record");
        for (fsym, fty) in &sdef.fields {
            let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
            let _ = writeln!(out, "      {fname}: {};", fty.pascal_type(self.interner));
        }
        for m in &s.methods {
            let msig = &sdef.methods[&m.func.name];
            let mname = mangle_pascal_ident(self.interner.resolve(m.func.name));
            let params_str = self.format_params(&msig.params);
            if msig.ret == Type::Unit {
                let _ = writeln!(out, "      procedure {mname}{params_str};");
            } else {
                let _ = writeln!(
                    out,
                    "      function {mname}{params_str}: {};",
                    msig.ret.pascal_type(self.interner)
                );
            }
        }
        let _ = writeln!(out, "    end;");
        let _ = writeln!(out, "  P{sname} = ^T{sname};");
    }

    fn emit_struct_ctor_header(&self, s: &StructDecl, include_inline: bool) -> String {
        let sdef = &self.checked.structs[&s.name];
        let sname = self.interner.resolve(s.name);
        let params: Vec<String> = sdef
            .fields
            .iter()
            .map(|(fsym, fty)| {
                let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
                let is_big = fty
                    .size_of(&self.checked.structs, &self.checked.enums)
                    .map(|sz| sz > 64)
                    .unwrap_or(false);
                let prefix = if is_big { "const " } else { "" };
                format!("{prefix}{fname}: {}", fty.pascal_type(self.interner))
            })
            .collect();
        let inline_suffix = if include_inline { "; inline" } else { "" };
        format!(
            "function T{sname}_init({}): T{sname}{inline_suffix}",
            params.join("; ")
        )
    }

    fn emit_struct_ctor(&self, s: &StructDecl, out: &mut String) {
        if s.generics.iter().any(|g| g.is_const) {
            return;
        }
        let sdef = &self.checked.structs[&s.name];
        let _ = writeln!(out, "{};", self.emit_struct_ctor_header(s, true));
        out.push_str("begin\n");
        for (fsym, _) in &sdef.fields {
            let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
            let _ = writeln!(out, "  Result.{fname} := {fname};");
        }
        out.push_str("end;\n");
    }

    fn emit_enum_ctors(&self, e: &EnumDecl, out: &mut String) {
        let edef = &self.checked.enums[&e.name];
        let ename = self.interner.resolve(e.name);
        for (csym, payload) in &edef.cases {
            let cname = self.interner.resolve(*csym);
            let tag = enum_case_pascal_name(ename, cname);
            if payload.is_empty() {
                let _ = writeln!(out, "function T{ename}_{cname}: T{ename}; inline;");
                out.push_str("begin\n");
                let _ = writeln!(out, "  Result.Kind := {tag};");
                out.push_str("end;\n\n");
            } else if payload.len() == 1 {
                let field = variant_field_pascal_name(cname);
                let _ = writeln!(
                    out,
                    "function T{ename}_{cname}(v: {}): T{ename}; inline;",
                    payload[0].pascal_type(self.interner)
                );
                out.push_str("begin\n");
                let _ = writeln!(out, "  Result.Kind := {tag};");
                let _ = writeln!(out, "  Result.{field} := v;");
                out.push_str("end;\n\n");
            } else {
                let base = variant_field_pascal_name(cname);
                let params: Vec<String> = payload
                    .iter()
                    .enumerate()
                    .map(|(i, pt)| format!("v{i}: {}", pt.pascal_type(self.interner)))
                    .collect();
                let _ = writeln!(
                    out,
                    "function T{ename}_{cname}({}): T{ename}; inline;",
                    params.join("; ")
                );
                out.push_str("begin\n");
                let _ = writeln!(out, "  Result.Kind := {tag};");
                for i in 0..payload.len() {
                    let _ = writeln!(out, "  Result.{base}_{i} := v{i};");
                }
                out.push_str("end;\n\n");
            }
        }
    }

    fn eval_const_i64(&self, expr: &Expr) -> Option<i64> {
        match expr {
            Expr::Int { value, .. } => i64::try_from(*value).ok(),
            Expr::Ident { name, .. } => self.const_ints.get(name).copied(),
            Expr::Unary {
                op: UnOp::Neg,
                operand,
                ..
            } => self.eval_const_i64(operand).and_then(|v| v.checked_neg()),
            Expr::Binary { op, lhs, rhs, .. } => {
                let l = self.eval_const_i64(lhs)?;
                let r = self.eval_const_i64(rhs)?;
                match op {
                    BinOp::Add => l.checked_add(r),
                    BinOp::Sub => l.checked_sub(r),
                    BinOp::Mul => l.checked_mul(r),
                    BinOp::Div => if r != 0 { l.checked_div(r) } else { None },
                    BinOp::Mod => if r != 0 { l.checked_rem(r) } else { None },
                    BinOp::Shl => u32::try_from(r).ok().and_then(|s| l.checked_shl(s)),
                    BinOp::Shr => u32::try_from(r).ok().and_then(|s| l.checked_shr(s)),
                    BinOp::BitAnd => Some(l & r),
                    BinOp::BitOr => Some(l | r),
                    BinOp::BitXor => Some(l ^ r),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn emit_const_expr(&self, expr: &Expr) -> String {
        if let Some(v) = self.eval_const_i64(expr) {
            return v.to_string();
        }
        match expr {
            Expr::Int { value, .. } => value.to_string(),
            Expr::Float { raw, .. } => raw.clone(),
            Expr::Bool { value, .. } => if *value { "True" } else { "False" }.into(),
            Expr::Str { value, .. } => {
                pascal_string_literal(self.interner.resolve(*value))
            }
            Expr::Unary {
                op: UnOp::Neg,
                operand,
                ..
            } => format!("-{}", self.emit_const_expr(operand)),
            Expr::ArrayLit { elems, .. } => {
                let parts: Vec<String> = elems.iter().map(|e| self.emit_const_expr(e)).collect();
                format!("({})", parts.join(", "))
            }
            _ => "0".into(),
        }
    }

    fn format_params(&self, params: &[(Sym, Passing, Type)]) -> String {
        if params.is_empty() {
            return String::new();
        }
        let parts: Vec<String> = params
            .iter()
            .map(|(pname, passing, pty)| {
                let prefix = match passing {
                    Passing::Value => "",
                    Passing::Const => "const ",
                    Passing::InOut => "var ",
                };
                format!(
                    "{prefix}{}: {}",
                    mangle_pascal_ident(self.interner.resolve(*pname)),
                    pty.pascal_type(self.interner)
                )
            })
            .collect();
        format!("({})", parts.join("; "))
    }

    fn emit_func_header(&self, fid: FuncId, include_inline: bool) -> String {
        let sig = &self.checked.func_sigs[fid];
        let params_str = self.format_params(&sig.params);
        let inline_suffix = if include_inline && sig.is_inline {
            "; inline"
        } else {
            ""
        };
        let cc_suffix = self
            .checked
            .exports
            .iter()
            .find(|(id, _)| *id == fid)
            .map(|(_, exp)| format!("; {}", exp.cc))
            .unwrap_or_default();
        if sig.ret == Type::Unit {
            format!(
                "procedure {}{params_str}{cc_suffix}{inline_suffix}",
                sig.mangled_name
            )
        } else {
            format!(
                "function {}{params_str}: {}{cc_suffix}{inline_suffix}",
                sig.mangled_name,
                sig.ret.pascal_type(self.interner)
            )
        }
    }

    fn emit_ext_method(&self, target_ty: &Type, m: &MethodDecl, body: &Block) -> String {
        let esig = &self.checked.ext_methods[&(target_ty.clone(), m.func.name)];
        let self_prefix = if esig.is_mutating { "var" } else { "const" };
        let target_pas = target_ty.pascal_type(self.interner);
        let mut all_params = vec![format!("{self_prefix} self: {target_pas}")];
        for (pname, passing, pty) in &esig.params {
            let prefix = match passing {
                Passing::Value => "",
                Passing::Const => "const ",
                Passing::InOut => "var ",
            };
            all_params.push(format!(
                "{prefix}{}: {}",
                mangle_pascal_ident(self.interner.resolve(*pname)),
                pty.pascal_type(self.interner)
            ));
        }
        let params_str = format!("({})", all_params.join("; "));
        let inline_suffix = if esig.is_inline { "; inline" } else { "" };
        let header = if esig.ret == Type::Unit {
            format!("procedure {}{params_str}{inline_suffix}", esig.mangled_name)
        } else {
            format!(
                "function {}{params_str}: {}{inline_suffix}",
                esig.mangled_name,
                esig.ret.pascal_type(self.interner)
            )
        };
        let key = FnKey::ExtMethod(target_ty.clone(), m.func.name);
        let st_sym = match target_ty {
            Type::Struct(s) => Some(*s),
            _ => None,
        };
        self.emit_fn_body_ext(&header, key, st_sym, true, esig.is_realtime, &esig.ret, body, HashMap::new())
    }

    fn emit_mono_header(&self, inst: &MonoInstance, include_inline: bool) -> String {
        let params_str = self.format_params(&inst.params);
        let inline_suffix = if include_inline && inst.is_inline {
            "; inline"
        } else {
            ""
        };
        if inst.ret == Type::Unit {
            format!("procedure {}{params_str}{inline_suffix}", inst.mangled_name)
        } else {
            format!(
                "function {}{params_str}: {}{inline_suffix}",
                inst.mangled_name,
                inst.ret.pascal_type(self.interner)
            )
        }
    }

    fn emit_method(&self, struct_sym: Sym, m: &MethodDecl, body: &Block) -> String {
        let sname = self.interner.resolve(struct_sym);
        let msig = &self.checked.structs[&struct_sym].methods[&m.func.name];
        let mname = mangle_pascal_ident(self.interner.resolve(m.func.name));
        let params_str = self.format_params(&msig.params);
        let inline_suffix = if msig.is_inline { "; inline" } else { "" };
        let header = if msig.ret == Type::Unit {
            format!("procedure T{sname}.{mname}{params_str}{inline_suffix}")
        } else {
            format!(
                "function T{sname}.{mname}{params_str}: {}{inline_suffix}",
                msig.ret.pascal_type(self.interner)
            )
        };
        let key = FnKey::Method(struct_sym, m.func.name);
        self.emit_fn_body(
            &header,
            key,
            Some(struct_sym),
            msig.is_realtime,
            &msig.ret,
            body,
        )
    }

    fn emit_mono_method(&self, inst: &MonoMethodInstance, _m: &MethodDecl, body: &Block) -> String {
        let mname = mangle_pascal_ident(self.interner.resolve(inst.method));
        let params_str = self.format_params(&inst.params);
        let inline_suffix = if inst.is_inline { "; inline" } else { "" };
        let header = if inst.ret == Type::Unit {
            format!("procedure {}.{}{params_str}{inline_suffix}", inst.pascal_type, mname)
        } else {
            format!(
                "function {}.{}{params_str}: {}{inline_suffix}",
                inst.pascal_type,
                mname,
                inst.ret.pascal_type(self.interner)
            )
        };
        let key = FnKey::MonoMethod {
            base: inst.base,
            method: inst.method,
            args: inst.const_args.clone(),
        };
        let mut const_subst: HashMap<Sym, String> = HashMap::new();
        if let Some(def) = self.checked.structs.get(&inst.base) {
            for (pname, v) in def.const_params.iter().zip(inst.const_args.iter()) {
                const_subst.insert(*pname, v.to_string());
            }
        }
        self.emit_fn_body_subst(
            &header,
            key,
            Some(inst.base),
            inst.is_realtime,
            &inst.ret,
            body,
            const_subst,
        )
    }

    fn emit_func(&self, fid: FuncId, body: &Block) -> String {
        let sig = &self.checked.func_sigs[fid];
        let header = self.emit_func_header(fid, true);
        let key = FnKey::Free(fid);
        self.emit_fn_body(&header, key, None, sig.is_realtime, &sig.ret, body)
    }

    fn emit_mono_func(&self, inst: &MonoInstance, body: &Block) -> String {
        let header = self.emit_mono_header(inst, true);
        let key = FnKey::Mono(inst.func_id, inst.type_args.clone());
        let mut const_subst: HashMap<Sym, String> = HashMap::new();
        if let Some(sig) = self.checked.func_sigs.get(inst.func_id) {
            for (gname, garg) in sig.gen_order.iter().zip(inst.type_args.iter()) {
                if let Type::ConstValue(v) = garg {
                    const_subst.insert(*gname, v.to_string());
                }
            }
        }
        self.emit_fn_body_subst(
            &header,
            key,
            None,
            inst.is_realtime,
            &inst.ret,
            body,
            const_subst,
        )
    }

    fn emit_fn_body(
        &self,
        header: &str,
        fn_key: FnKey,
        struct_sym: Option<Sym>,
        is_realtime: bool,
        ret_ty: &Type,
        body: &Block,
    ) -> String {
        self.emit_fn_body_subst(header, fn_key, struct_sym, is_realtime, ret_ty, body, HashMap::new())
    }

    fn emit_fn_body_subst(
        &self,
        header: &str,
        fn_key: FnKey,
        struct_sym: Option<Sym>,
        is_realtime: bool,
        ret_ty: &Type,
        body: &Block,
        initial_subst: HashMap<Sym, String>,
    ) -> String {
        self.emit_fn_body_ext(header, fn_key, struct_sym, false, is_realtime, ret_ty, body, initial_subst)
    }

    fn emit_fn_body_ext(
        &self,
        header: &str,
        fn_key: FnKey,
        struct_sym: Option<Sym>,
        is_ext_method: bool,
        is_realtime: bool,
        ret_ty: &Type,
        body: &Block,
        initial_subst: HashMap<Sym, String>,
    ) -> String {
        let mut fe = FnEmitter {
            emitter: self,
            fn_key,
            struct_sym,
            is_ext_method,
            is_realtime,
            ret_ty: ret_ty.clone(),
            locals: Vec::new(),
            seen_locals: HashSet::new(),
            local_counts: HashMap::new(),
            temps: Vec::new(),
            subst: initial_subst,
            defer_scopes: Vec::new(),
            loop_defer_depth: Vec::new(),
            body: String::new(),
        };

        fe.emit_block_stmts(&body.stmts, 1, true);

        let ends_with_return = matches!(body.stmts.last(), Some(Stmt::Return { .. }));
        if *ret_ty != Type::Unit && *ret_ty != Type::Error && !ends_with_return {
            let _ = writeln!(
                fe.body,
                "  Result := Default({});",
                ret_ty.pascal_type(self.interner)
            );
        }

        let mut out = String::new();
        let _ = writeln!(out, "{header};");
        if !fe.locals.is_empty() || !fe.temps.is_empty() {
            out.push_str("var\n");
            for (name, ty) in &fe.locals {
                let _ = writeln!(out, "  {name}: {};", ty.pascal_type(self.interner));
            }
            for (name, ty) in &fe.temps {
                let _ = writeln!(out, "  {name}: {};", ty.pascal_type(self.interner));
            }
        }
        out.push_str("begin\n");
        out.push_str(&fe.body);
        out.push_str("end;\n");
        out
    }

    fn expr_type(&self, span: Span) -> Type {
        self.checked
            .expr_types
            .get(&(span.lo, span.hi))
            .cloned()
            .unwrap_or(Type::Error)
    }

    fn is_rt_call(&self, expr: &Expr) -> bool {
        if let Expr::Call { callee, span, .. } = expr {
            if let Some(ct) = self.checked.call_targets.get(&(span.lo, span.hi)) {
                return match ct {
                    CallTarget::Free { is_realtime, .. }
                    | CallTarget::DynMethod { is_realtime, .. }
                    | CallTarget::ExtMethod { is_realtime, .. }
                    | CallTarget::FnPtrCall { is_realtime } => *is_realtime,
                    _ => false,
                };
            }
            if let Expr::Member { base, name, .. } = callee.as_ref() {
                if let Type::Struct(st) = self.expr_type(base.span()) {
                    return self.checked.rt_funcs.contains(&FnKey::Method(st, *name));
                }
            }
            if let Expr::Member { base, name, .. } = callee.as_ref() {
                if let Type::StructMono { base: bst, args: cargs, .. } = self.expr_type(base.span()) {
                    return self.checked.rt_funcs.contains(&FnKey::MonoMethod {
                        base: bst,
                        method: *name,
                        args: cargs,
                    });
                }
            }
        }
        false
    }
}

struct FnEmitter<'a> {
    emitter: &'a Emitter<'a>,
    fn_key: FnKey,
    struct_sym: Option<Sym>,
    is_ext_method: bool,
    is_realtime: bool,
    ret_ty: Type,
    locals: Vec<(String, Type)>,
    seen_locals: HashSet<Sym>,
    local_counts: HashMap<Sym, usize>,
    temps: Vec<(String, Type)>,
    subst: HashMap<Sym, String>,
    defer_scopes: Vec<Vec<Expr>>,
    loop_defer_depth: Vec<usize>,
    body: String,
}

impl<'a> FnEmitter<'a> {
    fn register_local(&mut self, sym: Sym, span: Span) -> String {
        let ty = self
            .emitter
            .checked
            .local_decl_types
            .get(&(span.lo, span.hi))
            .cloned()
            .or_else(|| {
                self.emitter
                    .checked
                    .local_types
                    .get(&(self.fn_key.clone(), sym))
                    .cloned()
            })
            .unwrap_or(Type::I32);
        let base = mangle_pascal_ident(self.emitter.interner.resolve(sym));
        if !self.seen_locals.contains(&sym) {
            self.seen_locals.insert(sym);
            self.local_counts.insert(sym, 1);
            self.locals.push((base.clone(), ty));
            return base;
        }
        // Reuse existing Pascal local if type matches (e.g. sequential `for i: i32` loops)
        if let Some((existing_name, existing_ty)) = self.locals.iter().find(|(n, _)| *n == base) {
            if *existing_ty == ty {
                return existing_name.clone();
            }
        }
        // Sibling block with different type: mangle to `<name>__<k>`
        let cnt = self.local_counts.entry(sym).or_insert(1);
        let mangled = format!("{base}__{}", *cnt);
        *cnt += 1;
        self.locals.push((mangled.clone(), ty));
        self.subst.insert(sym, mangled.clone());
        mangled
    }

    fn emit_defers_from(&mut self, min_scope: usize, depth: usize) {
        let ind = Self::indent(depth);
        let to_emit: Vec<Expr> = self.defer_scopes[min_scope..]
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev().cloned())
            .collect();
        for expr in to_emit {
            let pre = self.pre_emit_dyn_args(&expr, depth);
            let s = self.emit_expr(&expr, depth, &pre);
            let _ = writeln!(self.body, "{ind}{s};");
        }
    }

    fn emit_block_stmts(&mut self, stmts: &[Stmt], depth: usize, allow_tail: bool) {
        let saved_subst = self.subst.clone();
        if !self.is_realtime {
            if let Some(pos) = stmts.iter().position(|s| matches!(s, Stmt::Defer { .. })) {
                let ind = Self::indent(depth);
                for s in &stmts[..pos] {
                    self.emit_stmt(s, depth, false);
                }
                if let Stmt::Defer { expr, .. } = &stmts[pos] {
                    let _ = writeln!(self.body, "{ind}try");
                    self.emit_block_stmts(&stmts[pos + 1..], depth + 1, false);
                    let _ = writeln!(self.body, "{ind}finally");
                    let fin_ind = Self::indent(depth + 1);
                    let pre = self.pre_emit_dyn_args(expr, depth + 1);
                    let s = self.emit_expr(expr, depth + 1, &pre);
                    let _ = writeln!(self.body, "{fin_ind}{s};");
                    let _ = writeln!(self.body, "{ind}end;");
                }
                self.subst = saved_subst;
                return;
            }
        }

        let scope_idx = self.defer_scopes.len();
        self.defer_scopes.push(Vec::new());
        let len = stmts.len();
        for (idx, stmt) in stmts.iter().enumerate() {
            let is_tail = allow_tail && idx + 1 == len;
            self.emit_stmt(stmt, depth, is_tail);
        }
        let ends_with_ret = matches!(stmts.last(), Some(Stmt::Return { .. }));
        if self.is_realtime && !ends_with_ret {
            self.emit_defers_from(scope_idx, depth);
        }
        self.defer_scopes.pop();
        self.subst = saved_subst;
    }

    /// Emit a debug-guard check call (`S2P_RT_GUARD` builds only); release
    /// builds keep the unchecked operation. The check itself lives in a
    /// runtime helper so FPC range analysis at the call site stays silent.
    fn write_guard(&mut self, depth: usize, call: &str) {
        let ind = Self::indent(depth);
        let _ = writeln!(self.body, "{ind}{{$ifdef S2P_RT_GUARD}}");
        let _ = writeln!(self.body, "{ind}{call};");
        let _ = writeln!(self.body, "{ind}{{$endif}}");
    }

    fn int_suffix(ty: &Type) -> &'static str {
        match ty {
            Type::I8 => "i8",
            Type::I16 => "i16",
            Type::I32 | Type::IntLiteral => "i32",
            Type::I64 => "i64",
            Type::U8 => "u8",
            Type::U16 => "u16",
            Type::U32 => "u32",
            Type::U64 => "u64",
            _ => "i64",
        }
    }

    fn get_temp(&mut self, ty: Type) -> String {
        // Always allocate a fresh temp: callers may hold several temps of
        // the same type simultaneously (e.g. both operands of a div).
        let name = format!("_t{}", self.temps.len());
        self.temps.push((name.clone(), ty));
        name
    }

    fn indent(depth: usize) -> String {
        "  ".repeat(depth)
    }

    fn is_self_field(&self, sym: Sym) -> bool {
        if let Some(st) = self.struct_sym {
            if let Some(def) = self.emitter.checked.structs.get(&st) {
                return def.fields.iter().any(|(f, _)| *f == sym);
            }
        }
        false
    }

    /// Pre-emit any `dyn` cast arguments into temps before `rt_enter;`
    fn pre_emit_dyn_args(&mut self, expr: &Expr, depth: usize) -> HashMap<(u32, u32), String> {
        let mut pre = HashMap::new();
        if let Expr::Call { args, .. } = expr {
            let ind = Self::indent(depth);
            for arg in args {
                let sp = arg.value.span();
                if let Some(&(ssym, isym)) = self.emitter.checked.dyn_casts.get(&(sp.lo, sp.hi)) {
                    if let Expr::Cast { expr: inner, .. } = &arg.value {
                        if let Expr::Unary {
                            op: UnOp::Addr,
                            operand,
                            ..
                        } = inner.as_ref()
                        {
                            let sname = self.emitter.interner.resolve(ssym);
                            let iname = self.emitter.interner.resolve(isym);
                            let op_str = self.emit_expr(operand, depth, &HashMap::new());
                            let tmp = self.get_temp(Type::DynInterface(isym));
                            let _ = writeln!(
                                self.body,
                                "{ind}{tmp} := TDyn{iname}_make(@VTable_T{sname}_{iname}, @{op_str});"
                            );
                            pre.insert((sp.lo, sp.hi), tmp);
                        }
                    }
                }
            }
        }
        pre
    }

    fn emit_stmt(&mut self, stmt: &Stmt, depth: usize, is_tail: bool) {
        let ind = Self::indent(depth);
        match stmt {
            Stmt::Let { name, init, span, .. } => {
                let vname = self.register_local(*name, *span);
                if let Some(e) = init {
                    let pre = self.pre_emit_dyn_args(e, depth);
                    let guard = !self.is_realtime && self.emitter.is_rt_call(e);
                    if guard {
                        let _ = writeln!(self.body, "{ind}rt_enter;");
                    }
                    let val = self.emit_expr(e, depth, &pre);
                    let _ = writeln!(self.body, "{ind}{vname} := {val};");
                    if guard {
                        let _ = writeln!(self.body, "{ind}rt_leave;");
                    }
                } else {
                    let ty = self
                        .emitter
                        .checked
                        .local_decl_types
                        .get(&(span.lo, span.hi))
                        .cloned()
                        .or_else(|| {
                            self.emitter
                                .checked
                                .local_types
                                .get(&(self.fn_key.clone(), *name))
                                .cloned()
                        })
                        .unwrap_or(Type::I32);
                    let _ = writeln!(
                        self.body,
                        "{ind}{vname} := Default({});",
                        ty.pascal_type(self.emitter.interner)
                    );
                }
            }
            Stmt::Var { name, init, span, .. } => {
                let vname = self.register_local(*name, *span);
                if let Some(e) = init {
                    let pre = self.pre_emit_dyn_args(e, depth);
                    let guard = !self.is_realtime && self.emitter.is_rt_call(e);
                    if guard {
                        let _ = writeln!(self.body, "{ind}rt_enter;");
                    }
                    let val = self.emit_expr(e, depth, &pre);
                    let _ = writeln!(self.body, "{ind}{vname} := {val};");
                    if guard {
                        let _ = writeln!(self.body, "{ind}rt_leave;");
                    }
                } else if let Some(Type::DynArray(_)) = self
                    .emitter
                    .checked
                    .local_decl_types
                    .get(&(span.lo, span.hi))
                    .or_else(|| {
                        self.emitter
                            .checked
                            .local_types
                            .get(&(self.fn_key.clone(), *name))
                    })
                {
                    let _ = writeln!(self.body, "{ind}{vname} := nil;");
                }
            }
            Stmt::Assign { lhs, op, rhs, .. } => {
                let pre = self.pre_emit_dyn_args(rhs, depth);
                let guard = !self.is_realtime && self.emitter.is_rt_call(rhs);
                if guard {
                    let _ = writeln!(self.body, "{ind}rt_enter;");
                }
                let lhs_str = self.emit_expr(lhs, depth, &pre);
                let rhs_str = self.emit_expr(rhs, depth, &pre);
                let lhs_ty = self.emitter.expr_type(lhs.span());
                match op {
                    AssignOp::Assign => {
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {rhs_str};");
                    }
                    AssignOp::AddAssign => {
                        let combined = self.wrap_arith(&lhs_ty, BinOp::Add, &lhs_str, &rhs_str);
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {combined};");
                    }
                    AssignOp::SubAssign => {
                        let combined = self.wrap_arith(&lhs_ty, BinOp::Sub, &lhs_str, &rhs_str);
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {combined};");
                    }
                    AssignOp::MulAssign => {
                        let combined = self.wrap_arith(&lhs_ty, BinOp::Mul, &lhs_str, &rhs_str);
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {combined};");
                    }
                    AssignOp::DivAssign => {
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {lhs_str} / {rhs_str};");
                    }
                    AssignOp::ModAssign => {
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {lhs_str} mod {rhs_str};");
                    }
                    AssignOp::BitAndAssign => {
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {lhs_str} and {rhs_str};");
                    }
                    AssignOp::BitOrAssign => {
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {lhs_str} or {rhs_str};");
                    }
                    AssignOp::BitXorAssign => {
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {lhs_str} xor {rhs_str};");
                    }
                    AssignOp::ShlAssign => {
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {lhs_str} shl {rhs_str};");
                    }
                    AssignOp::ShrAssign => {
                        let _ = writeln!(self.body, "{ind}{lhs_str} := {lhs_str} shr {rhs_str};");
                    }
                }
                if guard {
                    let _ = writeln!(self.body, "{ind}rt_leave;");
                }
            }
            Stmt::Expr { expr, .. } => {
                let pre = self.pre_emit_dyn_args(expr, depth);
                let guard = !self.is_realtime && self.emitter.is_rt_call(expr);
                if guard {
                    let _ = writeln!(self.body, "{ind}rt_enter;");
                }
                let s = self.emit_expr(expr, depth, &pre);
                let _ = writeln!(self.body, "{ind}{s};");
                if guard {
                    let _ = writeln!(self.body, "{ind}rt_leave;");
                }
            }
            Stmt::If {
                cond,
                then_blk,
                else_blk,
                ..
            } => {
                let cond_str = self.emit_expr(cond, depth, &HashMap::new());
                let _ = writeln!(self.body, "{ind}if {cond_str} then");
                let _ = writeln!(self.body, "{ind}begin");
                self.emit_block_stmts(&then_blk.stmts, depth + 1, false);
                if let Some(eb) = else_blk {
                    let _ = writeln!(self.body, "{ind}end");
                    let _ = writeln!(self.body, "{ind}else");
                    match eb.as_ref() {
                        Stmt::Block(b) => {
                            let _ = writeln!(self.body, "{ind}begin");
                            self.emit_block_stmts(&b.stmts, depth + 1, false);
                            let _ = writeln!(self.body, "{ind}end;");
                        }
                        other => self.emit_stmt(other, depth, false),
                    }
                } else {
                    let _ = writeln!(self.body, "{ind}end;");
                }
            }
            Stmt::While { cond, body, .. } => {
                let cond_str = self.emit_expr(cond, depth, &HashMap::new());
                let _ = writeln!(self.body, "{ind}while {cond_str} do");
                let _ = writeln!(self.body, "{ind}begin");
                self.loop_defer_depth.push(self.defer_scopes.len());
                self.emit_block_stmts(&body.stmts, depth + 1, false);
                self.loop_defer_depth.pop();
                let _ = writeln!(self.body, "{ind}end;");
            }
            Stmt::For {
                var, iter, body, span, ..
            } => {
                let vname = self.register_local(*var, *span);
                if let Expr::Range {
                    start,
                    end,
                    inclusive,
                    ..
                } = iter
                {
                    let lo_str = self.emit_expr(start, depth, &HashMap::new());
                    if *inclusive {
                        let hi_str = self.emit_expr(end, depth, &HashMap::new());
                        let _ = writeln!(self.body, "{ind}for {vname} := {lo_str} to {hi_str} do");
                    } else if let Expr::Int { value, .. } = end.as_ref() {
                        let _ =
                            writeln!(self.body, "{ind}for {vname} := {lo_str} to {} do", value - 1);
                    } else {
                        let hi_ty = self.emitter.expr_type(end.span());
                        let hi_val = self.emit_expr(end, depth, &HashMap::new());
                        let tmp = self.get_temp(hi_ty);
                        let _ = writeln!(self.body, "{ind}{tmp} := {hi_val};");
                        let _ = writeln!(
                            self.body,
                            "{ind}if {lo_str} < {tmp} then for {vname} := {lo_str} to {tmp} - 1 do"
                        );
                    }
                    let _ = writeln!(self.body, "{ind}begin");
                    self.loop_defer_depth.push(self.defer_scopes.len());
                    self.emit_block_stmts(&body.stmts, depth + 1, false);
                    self.loop_defer_depth.pop();
                    let _ = writeln!(self.body, "{ind}end;");
                }
            }
            Stmt::Match {
                scrutinee, arms, ..
            } => {
                let scr_ty = self.emitter.expr_type(scrutinee.span());
                let scr_str = self.emit_expr(scrutinee, depth, &HashMap::new());
                // Result<T, E> match: case r.IsOk of True: ... False: ... end;
                if matches!(scr_ty, Type::Result { .. }) {
                    let _ = writeln!(self.body, "{ind}case {scr_str}.IsOk of");
                    let arm_ind = Self::indent(depth + 1);
                    for arm in arms {
                        let saved_subst = self.subst.clone();
                        if let Pattern::Path { segments, args, .. } = &arm.pattern {
                            if segments.len() == 1 {
                                match self.emitter.interner.resolve(segments[0]) {
                                    "ok" => {
                                        if let Some(Pattern::Bind { name, .. }) = args.first() {
                                            self.subst.insert(*name, format!("{scr_str}.Ok_"));
                                        }
                                        let _ = writeln!(self.body, "{arm_ind}True: begin");
                                    }
                                    "err" => {
                                        if let Some(Pattern::Bind { name, .. }) = args.first() {
                                            self.subst.insert(*name, format!("{scr_str}.Err_"));
                                        }
                                        let _ = writeln!(self.body, "{arm_ind}False: begin");
                                    }
                                    _ => {
                                        let _ = writeln!(self.body, "{arm_ind}else begin");
                                    }
                                }
                            }
                        } else {
                            let _ = writeln!(self.body, "{arm_ind}else begin");
                        }
                        for s in &arm.body.stmts {
                            self.emit_stmt(s, depth + 2, false);
                        }
                        let _ = writeln!(self.body, "{arm_ind}end;");
                        self.subst = saved_subst;
                    }
                    let _ = writeln!(self.body, "{ind}end;");
                    return;
                }
                // Optional match: emit `if o.present then begin ... end [else begin ... end];`
                if matches!(scr_ty, Type::Optional(_)) {
                    let mut some_arm: Option<(&MatchArm, Option<Sym>)> = None;
                    let mut none_arm: Option<&MatchArm> = None;
                    for arm in arms {
                        if let Pattern::Path { segments, args, .. } = &arm.pattern {
                            if segments.len() == 1 {
                                match self.emitter.interner.resolve(segments[0]) {
                                    "some" => {
                                        let b = args.first().and_then(|p| match p {
                                            Pattern::Bind { name, .. } => Some(*name),
                                            _ => None,
                                        });
                                        some_arm = Some((arm, b));
                                    }
                                    "none" => none_arm = Some(arm),
                                    _ => {}
                                }
                            }
                        }
                    }
                    let _ = writeln!(self.body, "{ind}if {scr_str}.present then");
                    let _ = writeln!(self.body, "{ind}begin");
                    if let Some((sarm, bind)) = some_arm {
                        let saved = self.subst.clone();
                        if let Some(bsym) = bind {
                            self.subst.insert(bsym, format!("{scr_str}.value"));
                        }
                        for s in &sarm.body.stmts {
                            self.emit_stmt(s, depth + 1, false);
                        }
                        self.subst = saved;
                    }
                    if let Some(narm) = none_arm {
                        if !narm.body.stmts.is_empty() {
                            let _ = writeln!(self.body, "{ind}end");
                            let _ = writeln!(self.body, "{ind}else");
                            let _ = writeln!(self.body, "{ind}begin");
                            for s in &narm.body.stmts {
                                self.emit_stmt(s, depth + 1, false);
                            }
                        }
                    }
                    let _ = writeln!(self.body, "{ind}end;");
                    return;
                }
                let (enum_name, has_payload) = match &scr_ty {
                    Type::Enum(esym) => {
                        let edef = &self.emitter.checked.enums[esym];
                        (Some(self.emitter.interner.resolve(*esym)), edef.has_payload)
                    }
                    _ => (None, false),
                };
                if has_payload {
                    let _ = writeln!(self.body, "{ind}case {scr_str}.Kind of");
                } else {
                    let _ = writeln!(self.body, "{ind}case {scr_str} of");
                }
                let arm_ind = Self::indent(depth + 1);
                for arm in arms {
                    let saved_subst = self.subst.clone();
                    match &arm.pattern {
                        Pattern::Wildcard(_) => {
                            let _ = writeln!(self.body, "{arm_ind}else begin");
                        }
                        Pattern::Path { segments, args, .. } => {
                            let csym = *segments.last().unwrap();
                            let cname = self.emitter.interner.resolve(csym);
                            let tag = if let Some(en) = enum_name {
                                enum_case_pascal_name(en, cname)
                            } else {
                                mangle_pascal_ident(cname)
                            };
                            if has_payload {
                                let base_field = variant_field_pascal_name(cname);
                                if args.len() == 1 {
                                    if let Pattern::Bind { name, .. } = &args[0] {
                                        self.subst.insert(*name, format!("{scr_str}.{base_field}"));
                                    }
                                } else {
                                    for (idx, ap) in args.iter().enumerate() {
                                        if let Pattern::Bind { name, .. } = ap {
                                            self.subst
                                                .insert(*name, format!("{scr_str}.{base_field}_{idx}"));
                                        }
                                    }
                                }
                            }
                            let _ = writeln!(self.body, "{arm_ind}{tag}: begin");
                        }
                        _ => {
                            let _ = writeln!(self.body, "{arm_ind}else begin");
                        }
                    }
                    for s in &arm.body.stmts {
                        self.emit_stmt(s, depth + 2, false);
                    }
                    let _ = writeln!(self.body, "{arm_ind}end;");
                    self.subst = saved_subst;
                }
                let _ = writeln!(self.body, "{ind}end;");
            }
            Stmt::Return { value, .. } => {
                if let Some(e) = value {
                    let val = self.emit_expr(e, depth, &HashMap::new());
                    let _ = writeln!(self.body, "{ind}Result := {val};");
                    if self.is_realtime {
                        self.emit_defers_from(0, depth);
                    }
                    if !is_tail {
                        let _ = writeln!(self.body, "{ind}Exit;");
                    }
                } else {
                    if self.is_realtime {
                        self.emit_defers_from(0, depth);
                    }
                    if !is_tail {
                        let _ = writeln!(self.body, "{ind}Exit;");
                    }
                }
            }
            Stmt::Break(_) => {
                if self.is_realtime {
                    if let Some(&ld) = self.loop_defer_depth.last() {
                        self.emit_defers_from(ld, depth);
                    }
                }
                let _ = writeln!(self.body, "{ind}Break;");
            }
            Stmt::Continue(_) => {
                if self.is_realtime {
                    if let Some(&ld) = self.loop_defer_depth.last() {
                        self.emit_defers_from(ld, depth);
                    }
                }
                let _ = writeln!(self.body, "{ind}Continue;");
            }
            Stmt::Defer { expr, .. } => {
                if self.is_realtime {
                    if let Some(top) = self.defer_scopes.last_mut() {
                        top.push((**expr).clone());
                    }
                }
            }
            Stmt::Block(b) | Stmt::Unsafe { body: b, .. } => {
                let _ = writeln!(self.body, "{ind}begin");
                self.emit_block_stmts(&b.stmts, depth + 1, false);
                let _ = writeln!(self.body, "{ind}end;");
            }
            Stmt::Pas { code, .. } => {
                let raw = self.emitter.interner.resolve(*code);
                let _ = writeln!(self.body, "{ind}{raw}");
            }
            Stmt::Error(_) => {}
        }
    }

    fn emit_expr(&mut self, expr: &Expr, depth: usize, pre: &HashMap<(u32, u32), String>) -> String {
        let sp = expr.span();
        let raw = self.emit_expr_inner(expr, depth, pre);
        if let Some(inner_ty) = self.emitter.checked.implicit_wraps.get(&(sp.lo, sp.hi)) {
            let opt_ty = Type::Optional(Box::new(inner_ty.clone()));
            return format!("{}_some({raw})", opt_ty.pascal_type(self.emitter.interner));
        }
        raw
    }

    fn emit_expr_inner(
        &mut self,
        expr: &Expr,
        depth: usize,
        pre: &HashMap<(u32, u32), String>,
    ) -> String {
        let sp = expr.span();
        if let Some(tmp) = pre.get(&(sp.lo, sp.hi)) {
            return tmp.clone();
        }
        if let Some(cname) = self.emitter.local_array_consts.get(&(sp.lo, sp.hi)) {
            return cname.clone();
        }

        match expr {
            Expr::Int { value, .. } => value.to_string(),
            Expr::Float { raw, .. } => raw.clone(),
            Expr::Bool { value, .. } => if *value { "True" } else { "False" }.into(),
            Expr::Str { value, .. } => {
                pascal_string_literal(self.emitter.interner.resolve(*value))
            }
            Expr::ByteStr { span, .. } => {
                if let Some((cname, blen)) = self.emitter.byte_str_consts.get(&(span.lo, span.hi)) {
                    if *blen == 0 {
                        "TSpan_u8_make(nil, 0)".to_string()
                    } else {
                        format!("TSpan_u8_make(@{cname}[0], {blen})")
                    }
                } else {
                    "TSpan_u8_make(nil, 0)".to_string()
                }
            }
            Expr::StrInterp { parts, .. } => {
                if parts.is_empty() {
                    return "''".to_string();
                }
                let mut chunks: Vec<String> = Vec::new();
                for part in parts {
                    match part {
                        StrInterpPart::Lit(sym) => {
                            let s = self.emitter.interner.resolve(*sym);
                            if !s.is_empty() {
                                chunks.push(pascal_string_literal(s));
                            }
                        }
                        StrInterpPart::Expr { expr, spec } => {
                            let e_str = self.emit_expr(expr, depth, pre);
                            let ety = self.emitter.expr_type(expr.span());
                            let formatted = if let Some(sp_sym) = spec {
                                let sp = self.emitter.interner.resolve(*sp_sym);
                                if sp.starts_with('.') && sp.ends_with('f') {
                                    format!("SysUtils.Format('%{sp}', [Double({e_str})])")
                                } else if sp.starts_with('0') && sp.ends_with('d') {
                                    let width = &sp[1..sp.len() - 1];
                                    format!("SysUtils.Format('%.{width}d', [Int64({e_str})])")
                                } else if sp == "x" {
                                    format!("SysUtils.LowerCase(SysUtils.Format('%x', [Int64({e_str})]))")
                                } else if sp == "X" {
                                    format!("SysUtils.Format('%X', [Int64({e_str})])")
                                } else {
                                    e_str
                                }
                            } else {
                                match ety {
                                    Type::String => e_str,
                                    Type::Bool => format!("SysUtils.LowerCase(SysUtils.BoolToStr({e_str}, True))"),
                                    Type::F32 | Type::F64 | Type::FloatLiteral => {
                                        format!("SysUtils.FloatToStr({e_str})")
                                    }
                                    _ => format!("SysUtils.IntToStr({e_str})"),
                                }
                            };
                            chunks.push(formatted);
                        }
                    }
                }
                if chunks.is_empty() {
                    "''".to_string()
                } else if chunks.len() == 1 {
                    chunks.into_iter().next().unwrap()
                } else {
                    format!("({})", chunks.join(" + "))
                }
            }
            Expr::Ident { name, span } => {
                if self.emitter.interner.resolve(*name) == "none" {
                    let ty = self.emitter.expr_type(*span);
                    return format!("{}_none", ty.pascal_type(self.emitter.interner));
                }
                if let Some(rep) = self.subst.get(name) {
                    return rep.clone();
                }
                let m = mangle_pascal_ident(self.emitter.interner.resolve(*name));
                if !self.seen_locals.contains(name) && self.is_self_field(*name) {
                    if self.is_ext_method {
                        format!("self.{m}")
                    } else {
                        format!("Self.{m}")
                    }
                } else {
                    m
                }
            }
            Expr::Unary { op, operand, .. } => {
                let s = self.emit_expr(operand, depth, pre);
                match op {
                    UnOp::Neg => format!("-{s}"),
                    UnOp::Not => format!("(not {s})"),
                    UnOp::BitNot => format!("(not {s})"),
                    UnOp::Addr => s,
                }
            }
            Expr::Binary { op, lhs, rhs, span } => {
                let ty = self.emitter.expr_type(*span);
                if *op == BinOp::Mod {
                    let ind = Self::indent(depth);
                    let tmp_l = self.get_temp(self.emitter.expr_type(lhs.span()));
                    let l_str = self.emit_expr(lhs, depth, pre);
                    let _ = writeln!(self.body, "{ind}{tmp_l} := {l_str};");
                    let rhs_ty = self.emitter.expr_type(rhs.span());
                    let tmp_r = self.get_temp(rhs_ty.clone());
                    let r_str = self.emit_expr(rhs, depth, pre);
                    let _ = writeln!(self.body, "{ind}{tmp_r} := {r_str};");
                    self.write_guard(
                        depth,
                        &format!("rt_guard_nonzero_{}({tmp_r})", Self::int_suffix(&rhs_ty)),
                    );
                    return format!("{tmp_l} mod {tmp_r}");
                }
                if *op == BinOp::Coalesce {
                    let opt_ty = self.emitter.expr_type(lhs.span());
                    let inner_ty = self.emitter.expr_type(*span);
                    let ind = Self::indent(depth);
                    let guard = !self.is_realtime && self.emitter.is_rt_call(lhs);
                    let tmp_opt = self.get_temp(opt_ty);
                    if guard {
                        let _ = writeln!(self.body, "{ind}rt_enter;");
                    }
                    let l_str = self.emit_expr(lhs, depth, pre);
                    let _ = writeln!(self.body, "{ind}{tmp_opt} := {l_str};");
                    if guard {
                        let _ = writeln!(self.body, "{ind}rt_leave;");
                    }
                    let r_str = self.emit_expr(rhs, depth, pre);
                    let tmp_res = self.get_temp(inner_ty);
                    let _ = writeln!(
                        self.body,
                        "{ind}if {tmp_opt}.present then {tmp_res} := {tmp_opt}.value else {tmp_res} := {r_str};"
                    );
                    return tmp_res;
                }
                if matches!(op, BinOp::Shl | BinOp::Shr) {
                    let ind = Self::indent(depth);
                    let lhs_ty = self.emitter.expr_type(lhs.span());
                    let width = match lhs_ty {
                        Type::I8 | Type::U8 => 8,
                        Type::I16 | Type::U16 => 16,
                        Type::I32 | Type::U32 => 32,
                        _ => 64,
                    };
                    let tmp_l = self.get_temp(lhs_ty);
                    let l_str = self.emit_expr(lhs, depth, pre);
                    let _ = writeln!(self.body, "{ind}{tmp_l} := {l_str};");
                    let rhs_ty = self.emitter.expr_type(rhs.span());
                    let tmp_r = self.get_temp(rhs_ty.clone());
                    let r_str = self.emit_expr(rhs, depth, pre);
                    let _ = writeln!(self.body, "{ind}{tmp_r} := {r_str};");
                    self.write_guard(
                        depth,
                        &format!(
                            "rt_guard_shift_{}({tmp_r}, {width})",
                            Self::int_suffix(&rhs_ty)
                        ),
                    );
                    return if *op == BinOp::Shl {
                        format!("({tmp_l} shl {tmp_r})")
                    } else {
                        format!("({tmp_l} shr {tmp_r})")
                    };
                }
                let l_str = self.emit_expr(lhs, depth, pre);
                let r_str = self.emit_expr(rhs, depth, pre);
                match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul => {
                        let l_p = Self::paren_if_lower(*op, lhs, l_str, false);
                        let r_p = Self::paren_if_lower(*op, rhs, r_str, true);
                        self.wrap_arith(&ty, *op, &l_p, &r_p)
                    }
                    BinOp::Div => {
                        let l_p = Self::paren_if_lower(*op, lhs, l_str, false);
                        let r_p = Self::paren_if_lower(*op, rhs, r_str, true);
                        format!("{l_p} / {r_p}")
                    }
                    BinOp::Mod => {
                        let l_p = Self::paren_if_lower(*op, lhs, l_str, false);
                        let r_p = Self::paren_if_lower(*op, rhs, r_str, true);
                        format!("{l_p} mod {r_p}")
                    }
                    BinOp::Eq => format!("{l_str} = {r_str}"),
                    BinOp::Ne => format!("{l_str} <> {r_str}"),
                    BinOp::Lt => format!("{l_str} < {r_str}"),
                    BinOp::Gt => format!("{l_str} > {r_str}"),
                    BinOp::Le => format!("{l_str} <= {r_str}"),
                    BinOp::Ge => format!("{l_str} >= {r_str}"),
                    BinOp::And => {
                        let l_p = Self::paren_if_cmp(lhs, l_str);
                        let r_p = Self::paren_if_cmp(rhs, r_str);
                        format!("{l_p} and {r_p}")
                    }
                    BinOp::Or => {
                        let l_p = Self::paren_if_cmp(lhs, l_str);
                        let r_p = Self::paren_if_cmp(rhs, r_str);
                        format!("{l_p} or {r_p}")
                    }
                    BinOp::BitAnd => format!("({l_str} and {r_str})"),
                    BinOp::BitOr => format!("({l_str} or {r_str})"),
                    BinOp::BitXor => format!("({l_str} xor {r_str})"),
                    BinOp::Shl => format!("({l_str} shl {r_str})"),
                    BinOp::Shr => format!("({l_str} shr {r_str})"),
                    BinOp::Coalesce => l_str,
                }
            }
            Expr::Call {
                callee, args, span, ..
            } => {
                // 0. Check resolved call target (overload / monomorphized / dyn method)
                if let Some(target) = self.emitter.checked.call_targets.get(&(span.lo, span.hi)) {
                    match target {
                        CallTarget::Free { mangled_name, .. } => {
                            if args.is_empty() {
                                return mangled_name.clone();
                            }
                            let parts: Vec<String> = args
                                .iter()
                                .map(|a| self.emit_expr(&a.value, depth, pre))
                                .collect();
                            return format!("{mangled_name}({})", parts.join(", "));
                        }
                        CallTarget::DynMethod { iface, method, .. } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let b = self.emit_expr(base, depth, pre);
                                let iname = self.emitter.interner.resolve(*iface);
                                let mname =
                                    mangle_pascal_ident(self.emitter.interner.resolve(*method));
                                let mut all_args = vec![format!("{b}.Data")];
                                for a in args {
                                    all_args.push(self.emit_expr(&a.value, depth, pre));
                                }
                                return format!(
                                    "PVTable_{iname}({b}.VTable)^.{mname}({})",
                                    all_args.join(", ")
                                );
                            }
                        }
                        CallTarget::ExtMethod { mangled_name, .. } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let mut all_args = vec![self.emit_expr(base, depth, pre)];
                                for a in args {
                                    all_args.push(self.emit_expr(&a.value, depth, pre));
                                }
                                return format!("{mangled_name}({})", all_args.join(", "));
                            }
                        }
                        CallTarget::BuiltinSome { inner } => {
                            let opt_ty = Type::Optional(Box::new(inner.clone()));
                            let v = self.emit_expr(&args[0].value, depth, pre);
                            return format!(
                                "{}_some({v})",
                                opt_ty.pascal_type(self.emitter.interner)
                            );
                        }
                        CallTarget::BuiltinBitcast { dst, src } => {
                            let v = self.emit_expr(&args[0].value, depth, pre);
                            return format!(
                                "bitcast_{}_{}({v})",
                                dst.mangle_code(self.emitter.interner),
                                src.mangle_code(self.emitter.interner)
                            );
                        }
                        CallTarget::BuiltinCopy => {
                            let dst = self.emit_expr(&args[0].value, depth, pre);
                            let src = self.emit_expr(&args[1].value, depth, pre);
                            return format!("Move({src}, {dst}, SizeOf({dst}))");
                        }
                        CallTarget::BuiltinIdiv => {
                            let ind = Self::indent(depth);
                            let tmp_a = self
                                .get_temp(self.emitter.expr_type(args[0].value.span()));
                            let a = self.emit_expr(&args[0].value, depth, pre);
                            let _ = writeln!(self.body, "{ind}{tmp_a} := {a};");
                            let arg1_ty = self.emitter.expr_type(args[1].value.span());
                            let tmp_b = self.get_temp(arg1_ty.clone());
                            let b = self.emit_expr(&args[1].value, depth, pre);
                            let _ = writeln!(self.body, "{ind}{tmp_b} := {b};");
                            self.write_guard(
                                depth,
                                &format!(
                                    "rt_guard_nonzero_{}({tmp_b})",
                                    Self::int_suffix(&arg1_ty)
                                ),
                            );
                            return format!("({tmp_a} div {tmp_b})");
                        }
                        CallTarget::BuiltinThreadId => {
                            return "rt_thread_id()".to_string();
                        }
                        CallTarget::BuiltinRtTrap => {
                            return "rt_trap".to_string();
                        }
                        CallTarget::FnPtrCall { .. } => {
                            let c = self.emit_expr(callee, depth, pre);
                            let parts: Vec<String> = args
                                .iter()
                                .map(|a| self.emit_expr(&a.value, depth, pre))
                                .collect();
                            return format!("{c}({})", parts.join(", "));
                        }
                        CallTarget::SpanFromArray { elem, len } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let b = self.emit_expr(base, depth, pre);
                                let span_ty = Type::Span(Box::new(elem.clone()));
                                return format!(
                                    "{}_make(@{b}[0], {len})",
                                    span_ty.pascal_type(self.emitter.interner)
                                );
                            }
                        }
                        CallTarget::SpanPtr { .. } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let b = self.emit_expr(base, depth, pre);
                                return format!("{b}.Ptr");
                            }
                        }
                        CallTarget::SpanFromRaw { elem } => {
                            let p = self.emit_expr(&args[0].value, depth, pre);
                            let n = self.emit_expr(&args[1].value, depth, pre);
                            let span_ty = Type::Span(Box::new(elem.clone()));
                            return format!(
                                "{}_make({p}, {n})",
                                span_ty.pascal_type(self.emitter.interner)
                            );
                        }
                        CallTarget::ArenaInit => {
                            let s = self.emit_expr(&args[0].value, depth, pre);
                            return format!("rt_arena_init({s}.Ptr, {s}.Len)");
                        }
                        CallTarget::ArenaAlloc { elem } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let a = self.emit_expr(base, depth, pre);
                                let n = self.emit_expr(&args[0].value, depth, pre);
                                let span_ty = Type::Span(Box::new(elem.clone()));
                                return format!(
                                    "{}_from_arena({a}, {n})",
                                    span_ty.pascal_type(self.emitter.interner)
                                );
                            }
                        }
                        CallTarget::ArenaReset => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let a = self.emit_expr(base, depth, pre);
                                return format!("rt_arena_reset({a})");
                            }
                        }
                        CallTarget::ArenaClaim => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let a = self.emit_expr(base, depth, pre);
                                return format!("rt_arena_claim({a})");
                            }
                        }
                        CallTarget::ArenaRemaining => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let a = self.emit_expr(base, depth, pre);
                                return format!("LongInt({a}.Cap - {a}.Offset)");
                            }
                        }
                        CallTarget::PtrRead => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let p = self.emit_expr(base, depth, pre);
                                return format!("{p}^");
                            }
                        }
                        CallTarget::PtrWrite => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let p = self.emit_expr(base, depth, pre);
                                let v = self.emit_expr(&args[0].value, depth, pre);
                                return format!("{p}^ := {v}");
                            }
                        }
                        CallTarget::PtrAdd => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let p = self.emit_expr(base, depth, pre);
                                let off = self.emit_expr(&args[0].value, depth, pre);
                                return format!("({p} + {off})");
                            }
                        }
                        CallTarget::PtrIsNull => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let p = self.emit_expr(base, depth, pre);
                                return format!("({p} = nil)");
                            }
                        }
                        CallTarget::NullPtr => {
                            return "nil".to_string();
                        }
                        CallTarget::ResultOk { ok, err } => {
                            let res_ty = Type::Result {
                                ok: Box::new(ok.clone()),
                                err: Box::new(err.clone()),
                            };
                            let v = self.emit_expr(&args[0].value, depth, pre);
                            return format!(
                                "{}_ok({v})",
                                res_ty.pascal_type(self.emitter.interner)
                            );
                        }
                        CallTarget::ResultErr { ok, err } => {
                            let res_ty = Type::Result {
                                ok: Box::new(ok.clone()),
                                err: Box::new(err.clone()),
                            };
                            let e = self.emit_expr(&args[0].value, depth, pre);
                            return format!(
                                "{}_err({e})",
                                res_ty.pascal_type(self.emitter.interner)
                            );
                        }
                        CallTarget::DynArrPush { elem } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let a = self.emit_expr(base, depth, pre);
                                let v = self.emit_expr(&args[0].value, depth, pre);
                                let da_ty = Type::DynArray(Box::new(elem.clone()));
                                return format!(
                                    "{}_push({a}, {v})",
                                    da_ty.pascal_type(self.emitter.interner)
                                );
                            }
                        }
                        CallTarget::DynArrResize { .. } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let a = self.emit_expr(base, depth, pre);
                                let n = self.emit_expr(&args[0].value, depth, pre);
                                return format!("SetLength({a}, {n})");
                            }
                        }
                        CallTarget::DynArrClear { .. } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let a = self.emit_expr(base, depth, pre);
                                return format!("SetLength({a}, 0)");
                            }
                        }
                        CallTarget::DynArrClone { .. } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let a = self.emit_expr(base, depth, pre);
                                return format!("Copy({a})");
                            }
                        }
                        CallTarget::DynArrSpan { elem } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let a = self.emit_expr(base, depth, pre);
                                let da_ty = Type::DynArray(Box::new(elem.clone()));
                                return format!(
                                    "{}_span({a})",
                                    da_ty.pascal_type(self.emitter.interner)
                                );
                            }
                        }
                        CallTarget::BuiltinMin => {
                            let ty = self.emitter.expr_type(*span);
                            let a = self.emit_expr(&args[0].value, depth, pre);
                            let b = self.emit_expr(&args[1].value, depth, pre);
                            return format!(
                                "s2p_min_{}({a}, {b})",
                                ty.mangle_code(self.emitter.interner)
                            );
                        }
                        CallTarget::BuiltinMax => {
                            let ty = self.emitter.expr_type(*span);
                            let a = self.emit_expr(&args[0].value, depth, pre);
                            let b = self.emit_expr(&args[1].value, depth, pre);
                            return format!(
                                "s2p_max_{}({a}, {b})",
                                ty.mangle_code(self.emitter.interner)
                            );
                        }
                        CallTarget::BuiltinClamp => {
                            let ty = self.emitter.expr_type(*span);
                            let x = self.emit_expr(&args[0].value, depth, pre);
                            let lo = self.emit_expr(&args[1].value, depth, pre);
                            let hi = self.emit_expr(&args[2].value, depth, pre);
                            return format!(
                                "s2p_clamp_{}({x}, {lo}, {hi})",
                                ty.mangle_code(self.emitter.interner)
                            );
                        }
                        CallTarget::BuiltinEnableFtzDaz => {
                            return "rt_enable_ftz_daz".to_string();
                        }
                        CallTarget::BuiltinPrint { newline } => {
                            let parts: Vec<String> = args
                                .iter()
                                .map(|a| self.emit_expr(&a.value, depth, pre))
                                .collect();
                            let call_name = if *newline { "WriteLn" } else { "Write" };
                            if parts.is_empty() {
                                return call_name.to_string();
                            }
                            return format!("{call_name}({})", parts.join(", "));
                        }
                        CallTarget::StringBytes => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let b = self.emit_expr(base, depth, pre);
                                return format!("s2p_str_bytes({b})");
                            }
                        }
                        CallTarget::StringCStr => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let b = self.emit_expr(base, depth, pre);
                                return format!("PByte(PAnsiChar({b}))");
                            }
                        }
                    }
                }

                // 1. Struct literal constructor
                if let Expr::Ident { name, .. } = callee.as_ref() {
                    if let Some(sdef) = self.emitter.checked.structs.get(name) {
                        let sname = self.emitter.interner.resolve(*name);
                        let mut ordered = Vec::new();
                        for (fsym, _) in &sdef.fields {
                            if let Some(arg) = args.iter().find(|a| a.label == Some(*fsym)) {
                                ordered.push(self.emit_expr(&arg.value, depth, pre));
                            }
                        }
                        let ctor_ty = self.emitter.expr_type(*span);
                        let ctor_name = match &ctor_ty {
                            Type::StructMono { .. } => ctor_ty.pascal_type(self.emitter.interner),
                            _ => format!("T{sname}"),
                        };
                        return format!("{ctor_name}_init({})", ordered.join(", "));
                    }
                }
                // 2. Enum payload constructor
                if let Expr::Member { base, name, .. } = callee.as_ref() {
                    if let Expr::Ident { name: ename, .. } = base.as_ref() {
                        if self.emitter.checked.enums.contains_key(ename) {
                            let en = self.emitter.interner.resolve(*ename);
                            let cn = self.emitter.interner.resolve(*name);
                            let parts: Vec<String> = args
                                .iter()
                                .map(|a| self.emit_expr(&a.value, depth, pre))
                                .collect();
                            return format!("T{en}_{cn}({})", parts.join(", "));
                        }
                    }
                }
                // 3. Normal function / method call
                let c = self.emit_expr(callee, depth, pre);
                if args.is_empty() {
                    c
                } else {
                    let parts: Vec<String> = args
                        .iter()
                        .map(|a| self.emit_expr(&a.value, depth, pre))
                        .collect();
                    format!("{c}({})", parts.join(", "))
                }
            }
            Expr::Member { base, name, .. } => {
                if let Expr::Ident { name: uname, .. } = base.as_ref() {
                    let unit_str = self.emitter.interner.resolve(*uname);
                    if self.emitter.opts.imports.iter().any(|u| u == unit_str) {
                        let m = mangle_pascal_ident(self.emitter.interner.resolve(*name));
                        return format!("{unit_str}.{m}");
                    }
                }
                if let Expr::Ident { name: ename, .. } = base.as_ref() {
                    if let Some(edef) = self.emitter.checked.enums.get(ename) {
                        let en = self.emitter.interner.resolve(*ename);
                        let cn = self.emitter.interner.resolve(*name);
                        if edef.has_payload {
                            return format!("T{en}_{cn}");
                        } else {
                            return enum_case_pascal_name(en, cn);
                        }
                    }
                }
                let base_ty = self.emitter.expr_type(base.span());
                let mname_raw = self.emitter.interner.resolve(*name);
                if mname_raw == "len" {
                    let b = self.emit_expr(base, depth, pre);
                    match base_ty {
                        Type::Span(_) => return format!("{b}.Len"),
                        Type::DynArray(_) | Type::String => return format!("LongInt(Length({b}))"),
                        Type::Array { len, .. } => return len.to_string(),
                        _ => {}
                    }
                }
                if mname_raw == "is_empty" && base_ty == Type::String {
                    let b = self.emit_expr(base, depth, pre);
                    return format!("(Length({b}) = 0)");
                }
                let b = self.emit_expr(base, depth, pre);
                let n = mangle_pascal_ident(mname_raw);
                format!("{b}.{n}")
            }
            Expr::Index { base, index, .. } => {
                let base_ty = self.emitter.expr_type(base.span());
                let b = self.emit_expr(base, depth, pre);
                if let Expr::Range { start, end, .. } = index.as_ref() {
                    let lo = self.emit_expr(start, depth, pre);
                    let hi = self.emit_expr(end, depth, pre);
                    match base_ty {
                        Type::Span(elem) => {
                            let sp_ty = Type::Span(elem);
                            return format!(
                                "{}_sub({b}, {lo}, {hi})",
                                sp_ty.pascal_type(self.emitter.interner)
                            );
                        }
                        Type::Array { elem, len } => {
                            let sp_ty = Type::Span(elem);
                            let sa = sp_ty.pascal_type(self.emitter.interner);
                            return format!("{sa}_sub({sa}_make(@{b}[0], {len}), {lo}, {hi})");
                        }
                        Type::DynArray(elem) => {
                            let da_ty = Type::DynArray(elem.clone());
                            let sp_ty = Type::Span(elem);
                            return format!(
                                "{}_sub({}_span({b}), {lo}, {hi})",
                                sp_ty.pascal_type(self.emitter.interner),
                                da_ty.pascal_type(self.emitter.interner)
                            );
                        }
                        _ => {}
                    }
                }
                let i = self.emit_expr(index, depth, pre);
                if matches!(base_ty, Type::Span(_)) {
                    let ind = Self::indent(depth);
                    let _ = writeln!(self.body, "{ind}{{$ifdef S2P_RT_GUARD}}");
                    let _ = writeln!(self.body, "{ind}if ({i} < 0) or ({i} >= {b}.Len) then rt_trap;");
                    let _ = writeln!(self.body, "{ind}{{$endif}}");
                    format!("{b}.Ptr[{i}]")
                } else {
                    format!("{b}[{i}]")
                }
            }
            Expr::Cast { expr, span, .. } => {
                if let Some(&(ssym, isym)) = self.emitter.checked.dyn_casts.get(&(span.lo, span.hi)) {
                    if let Expr::Unary {
                        op: UnOp::Addr,
                        operand,
                        ..
                    } = expr.as_ref()
                    {
                        let sname = self.emitter.interner.resolve(ssym);
                        let iname = self.emitter.interner.resolve(isym);
                        let op_str = self.emit_expr(operand, depth, pre);
                        return format!("TDyn{iname}_make(@VTable_T{sname}_{iname}, @{op_str})");
                    }
                }
                let dst = self.emitter.expr_type(*span);
                let src = self.emitter.expr_type(expr.span());
                let inner = self.emit_expr(expr, depth, pre);
                if src.is_float() && dst.is_int() {
                    let ind = Self::indent(depth);
                    let tmp = self.get_temp(src.clone());
                    let _ = writeln!(self.body, "{ind}{tmp} := {inner};");
                    self.write_guard(
                        depth,
                        &format!("rt_guard_f2i_{}({tmp})", Self::int_suffix(&dst)),
                    );
                    format!("{}(Trunc({tmp}))", dst.pascal_type(self.emitter.interner))
                } else {
                    format!("{}({inner})", dst.pascal_type(self.emitter.interner))
                }
            }
            Expr::Unwrap { operand, .. } => {
                let ind = Self::indent(depth);
                let s = self.emit_expr(operand, depth, pre);
                let _ = writeln!(self.body, "{ind}if not {s}.present then rt_trap;");
                format!("{s}.value")
            }
            Expr::Propagate { operand, .. } => {
                let ind = Self::indent(depth);
                let operand_ty = self.emitter.expr_type(operand.span());
                let inner = self.emit_expr(operand, depth, pre);
                let tmp = self.get_temp(operand_ty.clone());
                let _ = writeln!(self.body, "{ind}{tmp} := {inner};");
                match (&operand_ty, &self.ret_ty) {
                    (
                        Type::Result { ok, .. },
                        Type::Result { .. },
                    ) => {
                        let ret_ty = self.ret_ty.clone();
                        let ret_alias = ret_ty.pascal_type(self.emitter.interner);
                        let _ = writeln!(self.body, "{ind}if not {tmp}.IsOk then begin");
                        let _ = writeln!(
                            self.body,
                            "{ind}  Result := {ret_alias}_err({tmp}.Err_);"
                        );
                        if self.is_realtime {
                            self.emit_defers_from(0, depth + 1);
                        }
                        let _ = writeln!(self.body, "{ind}  Exit;");
                        let _ = writeln!(self.body, "{ind}end;");
                        let _ = ok;
                        format!("{tmp}.Ok_")
                    }
                    (Type::Optional(_), Type::Optional(_)) => {
                        let ret_ty = self.ret_ty.clone();
                        let ret_alias = ret_ty.pascal_type(self.emitter.interner);
                        let _ = writeln!(self.body, "{ind}if not {tmp}.present then begin");
                        let _ = writeln!(self.body, "{ind}  Result := {ret_alias}_none;");
                        if self.is_realtime {
                            self.emit_defers_from(0, depth + 1);
                        }
                        let _ = writeln!(self.body, "{ind}  Exit;");
                        let _ = writeln!(self.body, "{ind}end;");
                        format!("{tmp}.value")
                    }
                    _ => format!("{tmp}"),
                }
            }
            Expr::FnLit { span, .. } => {
                let name = &self.emitter.checked.fn_lit_names[&(span.lo, span.hi)];
                format!("@{name}")
            }
            _ => "0".into(),
        }
    }

    fn paren_if_lower(parent_op: BinOp, child: &Expr, s: String, is_rhs: bool) -> String {
        if let Expr::Binary { op: child_op, .. } = child {
            let need = match parent_op {
                BinOp::Mul => matches!(child_op, BinOp::Add | BinOp::Sub),
                BinOp::Div | BinOp::Mod => {
                    matches!(child_op, BinOp::Add | BinOp::Sub)
                        || (is_rhs && matches!(child_op, BinOp::Mul | BinOp::Div | BinOp::Mod))
                }
                BinOp::Sub => is_rhs && matches!(child_op, BinOp::Add | BinOp::Sub),
                _ => false,
            };
            if need {
                return format!("({s})");
            }
        }
        s
    }

    fn paren_if_cmp(expr: &Expr, s: String) -> String {
        if matches!(
            expr,
            Expr::Binary {
                op: BinOp::Eq
                    | BinOp::Ne
                    | BinOp::Lt
                    | BinOp::Gt
                    | BinOp::Le
                    | BinOp::Ge
                    | BinOp::And
                    | BinOp::Or,
                ..
            }
        ) {
            format!("({s})")
        } else {
            s
        }
    }

    fn wrap_arith(&self, ty: &Type, op: BinOp, l: &str, r: &str) -> String {
        let sym = match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            _ => "+",
        };
        match ty {
            Type::U8 => format!("Byte((LongWord({l}) {sym} LongWord({r})) and $FF)"),
            Type::I8 => format!("ShortInt((LongInt({l}) {sym} LongInt({r})) and $FF)"),
            Type::U16 => format!("Word((LongWord({l}) {sym} LongWord({r})) and $FFFF)"),
            Type::I16 => format!("SmallInt((LongInt({l}) {sym} LongInt({r})) and $FFFF)"),
            _ => format!("{l} {sym} {r}"),
        }
    }
}

fn pascal_string_literal(s: &str) -> String {
    if s.is_empty() {
        return "''".to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '\n' => {
                if !cur.is_empty() {
                    parts.push(format!("'{}'", cur.replace('\'', "''")));
                    cur.clear();
                }
                parts.push("#10".to_string());
            }
            '\r' => {
                if !cur.is_empty() {
                    parts.push(format!("'{}'", cur.replace('\'', "''")));
                    cur.clear();
                }
                parts.push("#13".to_string());
            }
            '\t' => {
                if !cur.is_empty() {
                    parts.push(format!("'{}'", cur.replace('\'', "''")));
                    cur.clear();
                }
                parts.push("#9".to_string());
            }
            '\0' => {
                if !cur.is_empty() {
                    parts.push(format!("'{}'", cur.replace('\'', "''")));
                    cur.clear();
                }
                parts.push("#0".to_string());
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        parts.push(format!("'{}'", cur.replace('\'', "''")));
    }
    if parts.len() == 1 {
        parts.into_iter().next().unwrap()
    } else {
        format!("({})", parts.join(" + "))
    }
}
