use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::ast::{AssignOp, BinOp, Passing, Pattern, UnOp};
use crate::ir::*;
use crate::span::{Interner, Span, Sym};
use crate::ty::{
    enum_case_pascal_name, mangle_pascal_ident, variant_field_pascal_name, Type,
};

#[derive(Debug, Clone, Default)]
pub struct EmitOptions {
    pub use_visibility: bool,
}

/// One generated Pascal line range mapped back to a Pawift source span.
#[derive(Debug, Clone, Copy)]
pub struct SourceMapRange {
    pub start_line: u32,
    pub end_line: u32,
    pub span: Span,
}

/// Structural map from emitted Pascal line numbers (1-based) to source spans.
#[derive(Debug, Clone, Default)]
pub struct SourceMap {
    pub ranges: Vec<SourceMapRange>,
}

impl SourceMap {
    /// Resolve a Pascal line to the innermost mapped source span.
    pub fn lookup(&self, line: u32) -> Option<Span> {
        self.ranges
            .iter()
            .filter(|r| r.start_line <= line && line <= r.end_line)
            // Prefer the latest-starting range; on identical starts (e.g. a raw
            // @pas line nested at the start of its enclosing statement) prefer
            // the narrower/inner range.
            .min_by_key(|r| {
                (
                    std::cmp::Reverse(r.start_line),
                    r.end_line.saturating_sub(r.start_line),
                )
            })
            .map(|r| r.span)
    }
}

#[derive(Debug, Clone)]
pub struct EmitOutput {
    pub code: String,
    pub source_map: SourceMap,
}

pub fn emit(unit: &Unit, interner: &Interner) -> String {
    emit_with_options(unit, interner, &EmitOptions::default())
}

pub fn emit_with_options(
    unit: &Unit,
    interner: &Interner,
    opts: &EmitOptions,
) -> String {
    emit_with_source_map(unit, interner, opts).code
}

pub fn emit_with_source_map(
    unit: &Unit,
    interner: &Interner,
    opts: &EmitOptions,
) -> EmitOutput {
    let mut e = Emitter {
        unit,
        interner,
        opts,
        const_ints: HashMap::new(),
    };
    let raw = e.emit_program();
    let (code, source_map) = strip_source_markers(&raw);
    EmitOutput { code, source_map }
}

fn strip_source_markers(raw: &str) -> (String, SourceMap) {
    let mut code = String::with_capacity(raw.len());
    let mut ranges = Vec::new();
    let mut stack: Vec<(Span, u32)> = Vec::new();
    let mut out_line: u32 = 0;
    for chunk in raw.split_inclusive('\n') {
        let line = chunk.trim_end_matches(['\r', '\n']).trim();
        if let Some(rest) = line.strip_prefix("{@pawift-s:").and_then(|s| s.strip_suffix('}')) {
            if let Some((lo, hi)) = rest.split_once(':') {
                if let (Ok(lo), Ok(hi)) = (lo.parse::<u32>(), hi.parse::<u32>()) {
                    stack.push((Span::new(lo, hi), out_line + 1));
                    continue;
                }
            }
        }
        if line == "{@pawift-e}" {
            if let Some((span, start_line)) = stack.pop() {
                let end_line = out_line;
                if out_line >= start_line && end_line >= start_line {
                    ranges.push(SourceMapRange {
                        start_line,
                        end_line,
                        span,
                    });
                }
            }
            continue;
        }
        code.push_str(chunk);
        out_line += 1;
        if !chunk.ends_with('\n') {
            // split_inclusive only produces a bare trailing chunk if there is no newline.
        }
    }
    (code, SourceMap { ranges })
}

struct Emitter<'a> {
    unit: &'a Unit,
    interner: &'a Interner,
    opts: &'a EmitOptions,
    const_ints: HashMap<Sym, i64>,
}

impl<'a> Emitter<'a> {
    fn type_skipped(&self, alias: &str) -> bool {
        !self.unit.local_type_aliases.contains(alias) || is_rt_shared_type(alias)
    }

    fn emit_program(&mut self) -> String {
        let program = self.unit;

        let has_main = program.has_main;

        let mut out = String::new();
        if has_main {
            let _ = writeln!(out, "program {};", self.unit.name);
        } else {
            let _ = writeln!(out, "unit {};", self.unit.name);
        }
        out.push_str("{$mode objfpc}{$H+}\n");
        out.push_str("{$modeswitch advancedrecords}\n");
        if self.unit.uses_pointermath {
            out.push_str("{$POINTERMATH ON}\n");
        }
        out.push_str("{$BOOLEVAL OFF}\n");

        let mut linklibs = Vec::new();
        for decl in program.decls.iter() {
            if let Decl::Func(f) = decl {
                if let Some(ext) = &f.extern_info {
                    if let Some(ref lib) = ext.lib {
                        if !linklibs.contains(lib) {
                            linklibs.push(lib.clone());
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
        for pu in &program.pas_uses {
            if let Some(cond) = &pu.cond {
                let _ = write!(
                    pas_uses_prefix,
                    "{{$ifdef {cond}}}{}, {{$endif}}",
                    pu.unit
                );
            } else {
                let _ = write!(pas_uses_prefix, "{}, ", pu.unit);
            }
        }
        let mut deps: Vec<String> = Vec::new();
        if self.unit.uses_sysutils {
            deps.push("SysUtils".to_string());
        }
        for imp in &self.unit.imports {
            if !deps.contains(imp) {
                deps.push(imp.clone());
            }
        }
        for imp in &self.unit.alias_uses {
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
            has_main || !self.opts.use_visibility || self.unit.pub_names.contains(&sym)
        };


        // Type section (public types if unit, all types if program)
        let has_type_decls = !self.unit.struct_monos.is_empty()
            || self.unit.array_types.keys().any(|k| !self.type_skipped(k))
            || self.unit.opt_types.keys().any(|k| !self.type_skipped(k))
            || self.unit.ptr_types.keys().any(|k| !self.type_skipped(k))
            || self.unit.span_types.keys().any(|k| !self.type_skipped(k))
            || self.unit.dyn_arr_types.keys().any(|k| !self.type_skipped(k))
            || self.unit.res_types.keys().any(|k| !self.type_skipped(k))
            || self.unit.fn_ptr_types.keys().any(|k| !self.type_skipped(k))
            || program.decls.iter().any(|d| match d {
                Decl::Struct(s) => !s.is_generic && is_visible_in_iface(s.name),
                Decl::Enum(e) => is_visible_in_iface(e.name),
                Decl::Interface(i) => is_visible_in_iface(i.name),
                _ => false,
            });
        if has_type_decls {
            out.push_str("type\n");
            let mut first_block = true;
            if self.unit.array_types.keys().any(|k| !self.type_skipped(k)) {
                for (alias, (len, elem_pas)) in &self.unit.array_types {
                    if self.type_skipped(alias) {
                        continue;
                    }
                    let _ = writeln!(out, "  {alias} = array[0..{}] of {elem_pas};", len - 1);
                }
                first_block = false;
            }
            for (ptr_alias, elem_ty) in &self.unit.ptr_types {
                if self.type_skipped(ptr_alias) {
                    continue;
                }
                if !first_block {
                    out.push('\n');
                }
                first_block = false;
                let _ = writeln!(out, "  {ptr_alias} = ^{};", elem_ty.pascal_type(self.interner));
            }
            for (span_alias, elem_ty) in &self.unit.span_types {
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
            for (da_alias, elem_ty) in &self.unit.dyn_arr_types {
                if self.type_skipped(da_alias) {
                    continue;
                }
                if !first_block {
                    out.push('\n');
                }
                first_block = false;
                let _ = writeln!(out, "  {da_alias} = array of {};", elem_ty.pascal_type(self.interner));
            }
            for (fn_alias, (params, ret)) in &self.unit.fn_ptr_types {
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
            for (opt_alias, inner_ty) in &self.unit.opt_types {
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
                    Decl::Struct(s) if !s.is_generic && is_visible_in_iface(s.name) => {
                        if !first_block {
                            out.push('\n');
                        }
                        first_block = false;
                        if let Some(al) = s.align {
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
            for (res_alias, (ok_ty, err_ty)) in &self.unit.res_types {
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

        // Const section (global consts + global var array lits + static literals)
        let mut const_lines = Vec::new();
        let mut init_stmts = Vec::new();
        for decl in &program.decls {
            match decl {
                Decl::Const { name, ty, value, .. } => {
                    let cname = mangle_pascal_ident(self.interner.resolve(*name));
                    if let Some(iv) = self.eval_const_i64(value) {
                        self.const_ints.insert(*name, iv);
                    }
                    let val_str = self.emit_const_expr(value);
                    const_lines.push(format!(
                        "  {cname}: {} = {val_str};",
                        ty.pascal_type(self.interner)
                    ));
                }
                Decl::Var { name, ty, init, .. } => {
                    if let Some(init_expr) = init {
                        let vname = mangle_pascal_ident(self.interner.resolve(*name));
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
        for extra in &program.const_extras {
            match extra {
                ConstExtra::ByteStr { name, bytes } => {
                    if !bytes.is_empty() {
                        let elems: Vec<String> =
                            bytes.iter().map(|b| b.to_string()).collect();
                        const_lines.push(format!(
                            "  {name}: array[0..{}] of Byte = ({});",
                            bytes.len() - 1,
                            elems.join(", ")
                        ));
                    }
                }
                ConstExtra::LocalArray { name, ty, expr } => {
                    let val_str = self.emit_const_expr(expr);
                    const_lines.push(format!(
                        "  {name}: {} = {val_str};",
                        ty.pascal_type(self.interner)
                    ));
                }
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
            if let Decl::Var { name, ty, align, .. } = decl {
                let vname = mangle_pascal_ident(self.interner.resolve(*name));
                if let Some(al) = align {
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
        for decl in program.decls.iter() {
            if let Decl::Func(f) = decl {
                if let Some(ext) = &f.extern_info {
                    let header = self.emit_func_header(f, false);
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
        if had_extern {
            out.push('\n');
        }

        if !has_main {
            let mut emitted_proto = false;
            // U6: @pub struct constructor prototypes in interface
            for decl in &program.decls {
                if let Decl::Struct(s) = decl {
                    if is_visible_in_iface(s.name) && !s.is_generic {
                        let _ = writeln!(out, "{};", self.emit_struct_ctor_header(s, false));
                        emitted_proto = true;
                    }
                }
            }
            // Owned cross-unit const-generic struct constructors must be
            // callable from consuming units.
            for mono in &self.unit.struct_monos {
                if has_main || !self.opts.use_visibility || mono.is_pub {
                    let _ = writeln!(
                        out,
                        "{};",
                        self.emit_struct_mono_ctor_header(mono, false)
                    );
                    emitted_proto = true;
                }
            }
            for decl in program.decls.iter() {
                if let Decl::Func(f) = decl {
                    if !is_visible_in_iface(f.name) {
                        continue;
                    }
                    if let Some(fid) = f.func_id {
                        if f.extern_info.is_some() {
                            continue;
                        }
                        if f.generics.is_empty() {
                            let _ = writeln!(out, "{};", self.emit_func_header(f, false));
                            emitted_proto = true;
                        } else {
                            for inst in self.unit.mono_instances.iter().filter(|m| m.func_id == fid) {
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
                    Decl::Struct(s) => !s.is_generic && !is_visible_in_iface(s.name),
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
                            Decl::Struct(s) if !s.is_generic && !is_visible_in_iface(s.name) => {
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

        // Heap release helpers: finalize managed element storage before free.
        let mut heap_free_elems: Vec<Type> = Vec::new();
        collect_heap_free_elems_program(self.unit, &program.decls, &mut heap_free_elems);
        let mut seen_heap_free: HashSet<String> = HashSet::new();
        for elem in heap_free_elems {
            if elem.contains_generic() || elem == Type::Error || elem == Type::Unit {
                continue;
            }
            let ptr_ty = Type::MutPtr(Box::new(elem));
            let hname = format!(
                "_pawift_heap_free_{}",
                ptr_ty.pascal_type(self.interner)
            );
            if !seen_heap_free.insert(hname.clone()) {
                continue;
            }
            let ptr_pas = ptr_ty.pascal_type(self.interner);
            let _ = writeln!(out, "procedure {hname}(p: {ptr_pas}); inline;");
            out.push_str("begin\n");
            out.push_str("  if p <> nil then begin\n");
            out.push_str("    rt_heap_check_free(p);\n");
            out.push_str("    Finalize(p^);\n");
            out.push_str("    rt_heap_free(p);\n");
            out.push_str("  end;\n");
            out.push_str("end;\n\n");
        }

        // Optional constructors (_some, _none)
        for (opt_alias, inner_ty) in &self.unit.opt_types {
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
        for (res_alias, (ok_ty, err_ty)) in &self.unit.res_types {
            let ok_pas = ok_ty.pascal_type(self.interner);
            let err_pas = err_ty.pascal_type(self.interner);
            let ok_big = ok_ty
                .size_of(&self.unit.struct_defs, &self.unit.enum_defs)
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
        for (span_alias, elem_ty) in &self.unit.span_types {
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
        for (da_alias, elem_ty) in &self.unit.dyn_arr_types {
            let elem_pas = elem_ty.pascal_type(self.interner);
            let _ = writeln!(
                out,
                "procedure {da_alias}_push(var a: {da_alias}; v: {elem_pas}); inline;"
            );
            out.push_str("var\n  n: LongInt;\nbegin\n");
            out.push_str("  n := Length(a);\n  SetLength(a, n + 1);\n  a[n] := v;\nend;\n\n");

            let span_ty = Type::Span(Box::new(elem_ty.clone()));
            let span_alias = span_ty.pascal_type(self.interner);
            if self.unit.span_types.contains_key(&span_alias) {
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
        for (code, ty) in &self.unit.minmax_types {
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
        for fl in &self.unit.fn_lits {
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
            out.push_str(&self.emit_fn_body(&header, None, fl.is_realtime, &fl.ret, &fl.body));
            out.push('\n');
        }

        // On-demand forward prototypes for call-before-declare, mutual recursion, & struct-method->free-fn calls
        let mut name_to_decl: HashMap<String, (FuncId, usize)> = HashMap::new();
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            if let Decl::Func(f) = decl {
                if f.generics.is_empty() && f.body.is_some() {
                    if let Some(fid) = f.func_id {
                        name_to_decl.insert(f.mangled_name.clone(), (fid, decl_idx));
                    }
                }
            }
        }
        let mut needs_forward: HashSet<FuncId> = HashSet::new();
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            match decl {
                Decl::Func(f) => {
                    if let Some(body) = &f.body {
                        let mut targets = Vec::new();
                        collect_block_free_targets(body, &mut targets);
                        for mangled_name in targets {
                            if let Some(&(target_fid, target_idx)) = name_to_decl.get(&mangled_name) {
                                if target_idx > decl_idx {
                                    needs_forward.insert(target_fid);
                                }
                            }
                        }
                    }
                }
                Decl::Struct(s) => {
                    for m in &s.methods {
                        if !m.generics.is_empty() {
                            continue;
                        }
                        if let Some(body) = &m.body {
                            let mut targets = Vec::new();
                            collect_block_free_targets(body, &mut targets);
                            for mangled_name in targets {
                                if let Some(&(target_fid, _)) = name_to_decl.get(&mangled_name) {
                                    needs_forward.insert(target_fid);
                                }
                            }
                        }
                    }
                }
                Decl::Extension(ext) => {
                    for m in &ext.methods {
                        if let Some(body) = &m.body {
                            let mut targets = Vec::new();
                            collect_block_free_targets(body, &mut targets);
                            for mangled_name in targets {
                                if let Some(&(target_fid, _)) = name_to_decl.get(&mangled_name) {
                                    needs_forward.insert(target_fid);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        for inst in &self.unit.mono_method_instances {
            if let Some(body) = &inst.body {
                let mut targets = Vec::new();
                collect_block_free_targets(body, &mut targets);
                for mangled_name in targets {
                    if let Some(&(target_fid, _)) = name_to_decl.get(&mangled_name) {
                        needs_forward.insert(target_fid);
                    }
                }
            }
        }
        if !needs_forward.is_empty() {
            let mut emitted_any = false;
            for decl in program.decls.iter() {
                if let Decl::Func(f) = decl {
                    if let Some(fid) = f.func_id {
                        if needs_forward.contains(&fid)
                            && (has_main || !is_visible_in_iface(f.name))
                        {
                            let _ = writeln!(out, "{}; forward;", self.emit_func_header(f, true));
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
                if self.unit.enum_defs[&e.name].has_payload {
                    self.emit_enum_ctors(e, &mut out);
                }
            }
        }

        // Extension methods (free functions)
        for decl in &program.decls {
            if let Decl::Extension(ext) = decl {
                if let Some(target_ty) = &ext.target_ty {
                    for m in &ext.methods {
                        if m.body.is_some() {
                            out.push_str(&self.emit_ext_method(target_ty, m));
                            out.push('\n');
                        }
                    }
                }
            }
        }

        // Bitcast helpers
        for (dst, src) in &self.unit.bitcasts {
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
                if s.is_generic {
                    continue;
                }
                for m in &s.methods {
                    if !m.generics.is_empty() {
                        continue;
                    }
                    if m.body.is_some() {
                        out.push_str(&self.emit_method(s.name, m));
                        out.push('\n');
                    }
                }
            }
        }

        // Monomorphized const-generic struct methods
        for inst in &self.unit.mono_method_instances {
            if inst.body.is_some() {
                out.push_str(&self.emit_mono_method(inst));
                out.push('\n');
            }
        }

        // Dyn thunks, VTable consts, and TDyn<I>_make
        let mut vtable_consts = Vec::new();
        let mut dyn_structs: Vec<(String, String, Vec<Sym>)> = Vec::new();
        for decl in &program.decls {
            if let Decl::Struct(s) = decl {
                if !s.is_generic && !s.ifaces.is_empty() {
                    let sname = self.interner.resolve(s.name);
                    dyn_structs.push((
                        format!("T{sname}"),
                        format!("P{sname}"),
                        s.ifaces.clone(),
                    ));
                }
            }
        }
        for mono in &self.unit.struct_monos {
            if mono.ifaces.is_empty() {
                continue;
            }
            let all_emitted = mono.ifaces.iter().all(|isym| {
                self.unit
                    .interface_defs
                    .get(isym)
                    .map(|idef| {
                        idef.methods.iter().all(|im| {
                            self.unit.mono_method_instances.iter().any(|inst| {
                                inst.base == mono.base
                                    && inst.type_args == mono.type_args
                                    && inst.const_args == mono.args
                                    && inst.method == im.name
                                    && inst.method_args.is_empty()
                                    && inst.pascal_type == mono.pascal_name
                                    && inst.body.is_some()
                            })
                        })
                    })
                    .unwrap_or(false)
            });
            if !all_emitted {
                continue;
            }
            let ptr_name = format!("P{}", &mono.pascal_name[1..]);
            dyn_structs.push((mono.pascal_name.clone(), ptr_name, mono.ifaces.clone()));
        }
        let mut imported_ifaces: Vec<(String, Vec<Sym>)> = self
            .unit
            .imported_mono_ifaces
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        imported_ifaces.sort_by(|a, b| a.0.cmp(&b.0));
        for (pascal_name, ifaces) in imported_ifaces {
            let ptr_name = format!("P{}", &pascal_name[1..]);
            dyn_structs.push((pascal_name, ptr_name, ifaces));
        }
        for (pascal_name, ptr_name, ifaces) in dyn_structs {
            for isym in ifaces {
                if let Some(idef) = self.unit.interface_defs.get(&isym) {
                    let iname = self.interner.resolve(isym);
                    let mut field_inits = Vec::new();
                    for im in &idef.methods {
                        let mname = mangle_pascal_ident(self.interner.resolve(im.name));
                        let thunk_name =
                            format!("thunk_{pascal_name}_{iname}_{mname}");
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
                            let _ = writeln!(out, "  P: {ptr_name};");
                            out.push_str("begin\n");
                            let _ = writeln!(out, "  P := {ptr_name}(Data);");
                            let _ = writeln!(out, "  P^.{mname}{call_suffix};");
                            out.push_str("end;\n\n");
                        } else {
                            let _ = writeln!(
                                out,
                                "function {thunk_name}(Data: Pointer{extra_params}): {};",
                                im.ret.pascal_type(self.interner)
                            );
                            out.push_str("var\n");
                            let _ = writeln!(out, "  P: {ptr_name};");
                            out.push_str("begin\n");
                            let _ = writeln!(out, "  P := {ptr_name}(Data);");
                            let _ = writeln!(out, "  Result := P^.{mname}{call_suffix};");
                            out.push_str("end;\n\n");
                        }
                        field_inits.push(format!("{mname}: @{thunk_name}"));
                    }
                    vtable_consts.push(format!(
                        "  VTable_{pascal_name}_{iname}: TVTable_{iname} = ({});",
                        field_inits.join("; ")
                    ));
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
        let local_ifaces: HashSet<Sym> = program
            .decls
            .iter()
            .filter_map(|d| match d {
                Decl::Interface(i) => Some(i.name),
                _ => None,
            })
            .collect();
        let mut dyn_iface_names: Vec<String> = program
            .decls
            .iter()
            .filter_map(|d| match d {
                Decl::Interface(i) => Some(self.interner.resolve(i.name).to_string()),
                _ => None,
            })
            .collect();
        let mut extra_dyn_ifaces: Vec<String> = self
            .unit
            .interface_defs
            .keys()
            .filter(|s| !local_ifaces.contains(s))
            .map(|s| self.interner.resolve(*s).to_string())
            .collect();
        extra_dyn_ifaces.sort();
        dyn_iface_names.extend(extra_dyn_ifaces);
        for iname in dyn_iface_names {
            let _ = writeln!(
                out,
                "function TDyn{iname}_make(VTable: Pointer; Data: Pointer): TDyn{iname}; inline;"
            );
            out.push_str("begin\n");
            out.push_str("  Result.VTable := VTable;\n");
            out.push_str("  Result.Data := Data;\n");
            out.push_str("end;\n\n");
        }

        // Functions & monomorphized instances in source declaration order
        for decl in program.decls.iter() {
            if let Decl::Func(f) = decl {
                if let Some(fid) = f.func_id {
                    if f.generics.is_empty() {
                        if let Some(body) = &f.body {
                            out.push_str(&self.emit_func(f, body));
                            out.push('\n');
                        }
                    } else {
                        for inst in self.unit.mono_instances.iter().filter(|m| m.func_id == fid) {
                            if let Some(body) = &inst.body {
                                out.push_str(&self.emit_mono_func(inst, body));
                                out.push('\n');
                            }
                        }
                    }
                }
            }
        }

        // Exports section
        for exp in &self.unit.exports {
            let _ = writeln!(out, "exports {} name '{}';\n", exp.mangled_name, exp.export_name);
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
        let idef = &self.unit.interface_defs[&i.name];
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
        let edef = &self.unit.enum_defs[&e.name];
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
        for mono in &self.unit.struct_monos {
            let visible = has_main
                || !self.opts.use_visibility
                || mono.is_pub;
            if visible != only_visible {
                continue;
            }
            let _ = writeln!(out, "  {} = record", mono.pascal_name);
            for (fsym, fty) in &mono.fields {
                let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
                let _ = writeln!(out, "      {fname}: {};", fty.pascal_type(self.interner));
            }
            for inst in &self.unit.mono_method_instances {
                if inst.pascal_type == mono.pascal_name {
                    let mname = &inst.pascal_method;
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

    fn emit_struct_mono_ctor_header(
        &self,
        mono: &StructMonoDef,
        include_inline: bool,
    ) -> String {
        let params: Vec<String> = mono
            .fields
            .iter()
            .map(|(fsym, fty)| {
                let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
                let is_big = fty
                    .size_of(&self.unit.struct_defs, &self.unit.enum_defs)
                    .map(|sz| sz > 64)
                    .unwrap_or(false);
                let prefix = if is_big { "const " } else { "" };
                format!("{prefix}{fname}: {}", fty.pascal_type(self.interner))
            })
            .collect();
        let inline_suffix = if include_inline { "; inline" } else { "" };
        format!(
            "function {}_init({}): {}{inline_suffix}",
            mono.pascal_name,
            params.join("; "),
            mono.pascal_name
        )
    }

    fn emit_struct_mono_ctors(&self, out: &mut String) {
        for mono in &self.unit.struct_monos {
            let _ = writeln!(out, "{};", self.emit_struct_mono_ctor_header(mono, true));
            out.push_str("begin\n");
            for (fsym, _) in &mono.fields {
                let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
                let _ = writeln!(out, "  Result.{fname} := {fname};");
            }
            out.push_str("end;\n");
        }
    }

    fn emit_struct_type(&self, s: &StructDecl, out: &mut String) {
        // Generic struct templates have no direct Pascal type; each
        // monomorphization is emitted separately (emit_struct_mono_types).
        if s.is_generic {
            return;
        }
        let sname = self.interner.resolve(s.name);
        if s.is_repr_c {
            out.push_str("  {$push}{$packrecords C}\n");
        }
        let _ = writeln!(out, "  T{sname} = record");
        for (fsym, fty) in &s.fields {
            let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
            let _ = writeln!(out, "      {fname}: {};", fty.pascal_type(self.interner));
        }
        for m in &s.methods {
            if !m.generics.is_empty() {
                continue;
            }
            let mname = mangle_pascal_ident(self.interner.resolve(m.name));
            let params_str = self.format_params(&m.params);
            if m.ret == Type::Unit {
                let _ = writeln!(out, "      procedure {mname}{params_str};");
            } else {
                let _ = writeln!(
                    out,
                    "      function {mname}{params_str}: {};",
                    m.ret.pascal_type(self.interner)
                );
            }
        }
        let tname = format!("T{sname}");
        for inst in &self.unit.mono_method_instances {
            if inst.pascal_type == tname && !inst.method_args.is_empty() {
                let mname = &inst.pascal_method;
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
        if s.is_repr_c {
            out.push_str("  {$pop}\n");
        }
        let _ = writeln!(out, "  P{sname} = ^T{sname};");
    }

    fn emit_struct_ctor_header(&self, s: &StructDecl, include_inline: bool) -> String {
        let sname = self.interner.resolve(s.name);
        let params: Vec<String> = s
            .fields
            .iter()
            .map(|(fsym, fty)| {
                let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
                let is_big = fty
                    .size_of(&self.unit.struct_defs, &self.unit.enum_defs)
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
        if s.is_generic {
            return;
        }
        let _ = writeln!(out, "{};", self.emit_struct_ctor_header(s, true));
        out.push_str("begin\n");
        for (fsym, _) in &s.fields {
            let fname = mangle_pascal_ident(self.interner.resolve(*fsym));
            let _ = writeln!(out, "  Result.{fname} := {fname};");
        }
        out.push_str("end;\n");
    }

    fn emit_enum_ctors(&self, e: &EnumDecl, out: &mut String) {
        let ename = self.interner.resolve(e.name);
        for (csym, payload) in &e.cases {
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

    fn emit_func_header(&self, f: &FuncDecl, include_inline: bool) -> String {
        let params_str = self.format_params(&f.params);
        let inline_suffix = if include_inline && f.is_inline {
            "; inline"
        } else {
            ""
        };
        let cc_suffix = f
            .export_cc
            .as_ref()
            .map(|cc| format!("; {cc}"))
            .unwrap_or_default();
        if f.ret == Type::Unit {
            format!(
                "procedure {}{params_str}{cc_suffix}{inline_suffix}",
                f.mangled_name
            )
        } else {
            format!(
                "function {}{params_str}: {}{cc_suffix}{inline_suffix}",
                f.mangled_name,
                f.ret.pascal_type(self.interner)
            )
        }
    }

    fn emit_ext_method(&self, target_ty: &Type, m: &ExtMethodDecl) -> String {
        let self_prefix = if m.is_mutating { "var" } else { "const" };
        let target_pas = target_ty.pascal_type(self.interner);
        let mut all_params = vec![format!("{self_prefix} self: {target_pas}")];
        for (pname, passing, pty) in &m.params {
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
        let inline_suffix = if m.is_inline { "; inline" } else { "" };
        let header = if m.ret == Type::Unit {
            format!("procedure {}{params_str}{inline_suffix}", m.mangled_name)
        } else {
            format!(
                "function {}{params_str}: {}{inline_suffix}",
                m.mangled_name,
                m.ret.pascal_type(self.interner)
            )
        };
        let st_sym = match target_ty {
            Type::Struct(s) => Some(*s),
            _ => None,
        };
        let body = m.body.as_ref().unwrap();
        self.emit_fn_body_ext(&header, st_sym, true, m.is_realtime, &m.ret, body, HashMap::new())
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

    fn emit_method(&self, struct_sym: Sym, m: &MethodDecl) -> String {
        let sname = self.interner.resolve(struct_sym);
        let mname = mangle_pascal_ident(self.interner.resolve(m.name));
        let params_str = self.format_params(&m.params);
        let inline_suffix = if m.is_inline { "; inline" } else { "" };
        let header = if m.ret == Type::Unit {
            format!("procedure T{sname}.{mname}{params_str}{inline_suffix}")
        } else {
            format!(
                "function T{sname}.{mname}{params_str}: {}{inline_suffix}",
                m.ret.pascal_type(self.interner)
            )
        };
        let body = m.body.as_ref().unwrap();
        self.emit_fn_body(&header, Some(struct_sym), m.is_realtime, &m.ret, body)
    }

    fn emit_mono_method(&self, inst: &MonoMethodInstance) -> String {
        let mname = &inst.pascal_method;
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
        let body = inst.body.as_ref().unwrap();
        self.emit_fn_body_subst(
            &header,
            Some(inst.base),
            inst.is_realtime,
            &inst.ret,
            body,
            inst.const_subst.clone(),
        )
    }

    fn emit_func(&self, f: &FuncDecl, body: &Block) -> String {
        let header = self.emit_func_header(f, true);
        self.emit_fn_body(&header, None, f.is_realtime, &f.ret, body)
    }

    fn emit_mono_func(&self, inst: &MonoInstance, body: &Block) -> String {
        let header = self.emit_mono_header(inst, true);
        self.emit_fn_body_subst(
            &header,
            None,
            inst.is_realtime,
            &inst.ret,
            body,
            inst.const_subst.clone(),
        )
    }

    fn emit_fn_body(
        &self,
        header: &str,
        struct_sym: Option<Sym>,
        is_realtime: bool,
        ret_ty: &Type,
        body: &Block,
    ) -> String {
        self.emit_fn_body_subst(header, struct_sym, is_realtime, ret_ty, body, HashMap::new())
    }

    fn emit_fn_body_subst(
        &self,
        header: &str,
        struct_sym: Option<Sym>,
        is_realtime: bool,
        ret_ty: &Type,
        body: &Block,
        initial_subst: HashMap<Sym, String>,
    ) -> String {
        self.emit_fn_body_ext(header, struct_sym, false, is_realtime, ret_ty, body, initial_subst)
    }

    fn emit_fn_body_ext(
        &self,
        header: &str,
        struct_sym: Option<Sym>,
        is_ext_method: bool,
        is_realtime: bool,
        ret_ty: &Type,
        body: &Block,
        initial_subst: HashMap<Sym, String>,
    ) -> String {
        let mut fe = FnEmitter {
            emitter: self,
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

    fn is_rt_call(&self, expr: &Expr) -> bool {
        expr.meta().is_rt_call
    }
}

struct FnEmitter<'a> {
    emitter: &'a Emitter<'a>,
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
    fn register_local(&mut self, sym: Sym, ty: &Type) -> String {
        let ty = ty.clone();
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
            if let Some(def) = self.emitter.unit.struct_defs.get(&st) {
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
                if let Some((recv_ty, isym)) = arg.value.meta().dyn_cast.as_ref() {
                    if let Expr::Cast { expr: inner, .. } = &arg.value {
                        if let Expr::Unary {
                            op: UnOp::Addr,
                            operand,
                            ..
                        } = inner.as_ref()
                        {
                            let pname = recv_ty.pascal_type(self.emitter.interner);
                            let iname = self.emitter.interner.resolve(*isym);
                            let op_str = self.emit_expr(operand, depth, &HashMap::new());
                            let tmp = self.get_temp(Type::DynInterface(*isym));
                            let _ = writeln!(
                                self.body,
                                "{ind}{tmp} := TDyn{iname}_make(@VTable_{pname}_{iname}, @{op_str});"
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
        let sp = stmt.span();
        let _ = writeln!(self.body, "{{@pawift-s:{}:{}}}", sp.lo, sp.hi);
        self.emit_stmt_inner(stmt, depth, is_tail);
        let _ = writeln!(self.body, "{{@pawift-e}}");
    }

    fn emit_stmt_inner(&mut self, stmt: &Stmt, depth: usize, is_tail: bool) {
        let ind = Self::indent(depth);
        match stmt {
            Stmt::Let { name, ty, init, .. } => {
                let vname = self.register_local(*name, ty);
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
                    let _ = writeln!(
                        self.body,
                        "{ind}{vname} := Default({});",
                        ty.pascal_type(self.emitter.interner)
                    );
                }
            }
            Stmt::Var { name, ty, init, .. } => {
                let vname = self.register_local(*name, ty);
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
                } else if let Type::DynArray(_) = ty {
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
                let lhs_ty = lhs.ty().clone();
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
                var, ty, iter, body, ..
            } => {
                let vname = self.register_local(*var, ty);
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
                        let hi_ty = end.ty().clone();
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
                let scr_ty = scrutinee.ty().clone();
                let scr_orig = self.emit_expr(scrutinee, depth, &HashMap::new());
                let scr_str = if matches!(scrutinee, Expr::Ident { .. }) {
                    scr_orig
                } else {
                    let tmp = self.get_temp(scr_ty.clone());
                    let _ = writeln!(self.body, "{ind}{tmp} := {scr_orig};");
                    tmp
                };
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
                        let edef = &self.emitter.unit.enum_defs[esym];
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
            Stmt::Pas { code, body_span, .. } => {
                let raw = self.emitter.interner.resolve(*code);
                let mut off: u32 = 0;
                for (idx, line) in raw.split('\n').enumerate() {
                    let lo = body_span.lo.saturating_add(off);
                    let hi = lo.saturating_add(line.len() as u32);
                    let _ = writeln!(self.body, "{{@pawift-s:{lo}:{hi}}}");
                    if idx == 0 {
                        let _ = writeln!(self.body, "{ind}{line}");
                    } else {
                        let _ = writeln!(self.body, "{line}");
                    }
                    let _ = writeln!(self.body, "{{@pawift-e}}");
                    off = off.saturating_add(line.len() as u32 + 1);
                }
            }
            Stmt::Error(_) => {}
        }
    }

    fn emit_expr(&mut self, expr: &Expr, depth: usize, pre: &HashMap<(u32, u32), String>) -> String {
        let raw = self.emit_expr_inner(expr, depth, pre);
        if let Some(inner_ty) = expr.meta().implicit_wrap.clone() {
            let opt_ty = Type::Optional(Box::new(inner_ty));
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
        if let Some(cname) = &expr.meta().local_const {
            return cname.clone();
        }

        match expr {
            Expr::Int { value, .. } => value.to_string(),
            Expr::Float { raw, .. } => raw.clone(),
            Expr::Bool { value, .. } => if *value { "True" } else { "False" }.into(),
            Expr::Str { value, .. } => {
                pascal_string_literal(self.emitter.interner.resolve(*value))
            }
            Expr::ByteStr { .. } => {
                if let Some((cname, blen)) = &expr.meta().byte_const {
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
                            let ety = expr.ty().clone();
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
            Expr::Ident { name, .. } => {
                if self.emitter.interner.resolve(*name) == "none" {
                    let ty = expr.ty().clone();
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
            Expr::Binary { op, lhs, rhs, .. } => {
                let ty = expr.ty().clone();
                if *op == BinOp::Mod {
                    let ind = Self::indent(depth);
                    let tmp_l = self.get_temp(lhs.ty().clone());
                    let l_str = self.emit_expr(lhs, depth, pre);
                    let _ = writeln!(self.body, "{ind}{tmp_l} := {l_str};");
                    let rhs_ty = rhs.ty().clone();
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
                    let opt_ty = lhs.ty().clone();
                    let inner_ty = expr.ty().clone();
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
                    let lhs_ty = lhs.ty().clone();
                    let width = match lhs_ty {
                        Type::I8 | Type::U8 => 8,
                        Type::I16 | Type::U16 => 16,
                        Type::I32 | Type::U32 => 32,
                        _ => 64,
                    };
                    let tmp_l = self.get_temp(lhs_ty);
                    let l_str = self.emit_expr(lhs, depth, pre);
                    let _ = writeln!(self.body, "{ind}{tmp_l} := {l_str};");
                    let rhs_ty = rhs.ty().clone();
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
                callee, args, ..
            } => {
                // 0. Check resolved call target (overload / monomorphized / dyn method)
                if let Some(target) = expr.meta().call_target.as_ref() {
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
                        CallTarget::Intrinsic { name, .. } => {
                            let parts: Vec<String> = args
                                .iter()
                                .map(|a| self.emit_expr(&a.value, depth, pre))
                                .collect();
                            return emit_intrinsic_call(name, &parts);
                        }
                        CallTarget::Method { name, .. } => {
                            if let Expr::Member { base, .. } = callee.as_ref() {
                                let b = self.emit_expr(base, depth, pre);
                                let parts: Vec<String> = args
                                    .iter()
                                    .map(|a| self.emit_expr(&a.value, depth, pre))
                                    .collect();
                                return format!("{b}.{name}({})", parts.join(", "));
                            }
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
                                .get_temp(args[0].value.ty().clone());
                            let a = self.emit_expr(&args[0].value, depth, pre);
                            let _ = writeln!(self.body, "{ind}{tmp_a} := {a};");
                            let arg1_ty = args[1].value.ty().clone();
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
                        CallTarget::HeapAlloc { elem } => {
                            let ptr_ty = Type::MutPtr(Box::new(elem.clone()));
                            return format!(
                                "{}(rt_heap_alloc(SizeOf({})))",
                                ptr_ty.pascal_type(self.emitter.interner),
                                elem.pascal_type(self.emitter.interner)
                            );
                        }
                        CallTarget::HeapFree { elem } => {
                            let p = self.emit_expr(&args[0].value, depth, pre);
                            let ptr_ty = Type::MutPtr(Box::new(elem.clone()));
                            let hname = format!(
                                "_pawift_heap_free_{}",
                                ptr_ty.pascal_type(self.emitter.interner)
                            );
                            return format!("{hname}({p})");
                        }
                        CallTarget::HeapCheckAccess => {
                            let p = self.emit_expr(&args[0].value, depth, pre);
                            return format!("rt_heap_check_access({p})");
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
                            let ty = expr.ty().clone();
                            let a = self.emit_expr(&args[0].value, depth, pre);
                            let b = self.emit_expr(&args[1].value, depth, pre);
                            return format!(
                                "s2p_min_{}({a}, {b})",
                                ty.mangle_code(self.emitter.interner)
                            );
                        }
                        CallTarget::BuiltinMax => {
                            let ty = expr.ty().clone();
                            let a = self.emit_expr(&args[0].value, depth, pre);
                            let b = self.emit_expr(&args[1].value, depth, pre);
                            return format!(
                                "s2p_max_{}({a}, {b})",
                                ty.mangle_code(self.emitter.interner)
                            );
                        }
                        CallTarget::BuiltinClamp => {
                            let ty = expr.ty().clone();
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
                        CallTarget::BuiltinPrint { newline, stderr } => {
                            let parts: Vec<String> = args
                                .iter()
                                .map(|a| self.emit_expr(&a.value, depth, pre))
                                .collect();
                            let call_name = if *newline { "WriteLn" } else { "Write" };
                            let mut all_parts = Vec::new();
                            if *stderr {
                                all_parts.push("StdErr".to_string());
                            }
                            all_parts.extend(parts);
                            if all_parts.is_empty() {
                                return call_name.to_string();
                            }
                            return format!("{call_name}({})", all_parts.join(", "));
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
                    if let Some(sdef) = self.emitter.unit.struct_defs.get(name) {
                        let sname = self.emitter.interner.resolve(*name);
                        let mut ordered = Vec::new();
                        for (fsym, _) in &sdef.fields {
                            if let Some(arg) = args.iter().find(|a| a.label == Some(*fsym)) {
                                ordered.push(self.emit_expr(&arg.value, depth, pre));
                            }
                        }
                        let ctor_ty = expr.ty().clone();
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
                        if self.emitter.unit.enum_defs.contains_key(ename) {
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
                    if self.emitter.unit.imports.iter().any(|u| u == unit_str) {
                        let m = mangle_pascal_ident(self.emitter.interner.resolve(*name));
                        return format!("{unit_str}.{m}");
                    }
                }
                if let Expr::Ident { name: ename, .. } = base.as_ref() {
                    if let Some(edef) = self.emitter.unit.enum_defs.get(ename) {
                        let en = self.emitter.interner.resolve(*ename);
                        let cn = self.emitter.interner.resolve(*name);
                        if edef.has_payload {
                            return format!("T{en}_{cn}");
                        } else {
                            return enum_case_pascal_name(en, cn);
                        }
                    }
                }
                let base_ty = base.ty().clone();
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
                let base_ty = base.ty().clone();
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
            Expr::Cast { expr: inner_expr, .. } => {
                if let Some((recv_ty, isym)) = expr.meta().dyn_cast.as_ref() {
                    if let Expr::Unary {
                        op: UnOp::Addr,
                        operand,
                        ..
                    } = inner_expr.as_ref()
                    {
                        let pname = recv_ty.pascal_type(self.emitter.interner);
                        let iname = self.emitter.interner.resolve(*isym);
                        let op_str = self.emit_expr(operand, depth, pre);
                        return format!("TDyn{iname}_make(@VTable_{pname}_{iname}, @{op_str})");
                    }
                }
                let dst = expr.meta().ty.clone();
                let src = inner_expr.ty().clone();
                let inner = self.emit_expr(inner_expr, depth, pre);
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
                let operand_ty = operand.ty().clone();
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
            Expr::FnLit { .. } => {
                let name = expr.meta().fn_lit_name.as_deref().unwrap_or("_fn_0");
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

fn collect_block_free_targets(block: &Block, out: &mut Vec<String>) {
    for stmt in &block.stmts {
        collect_stmt_free_targets(stmt, out);
    }
}

fn collect_stmt_free_targets(stmt: &Stmt, out: &mut Vec<String>) {
    match stmt {
        Stmt::Let { init: Some(e), .. } | Stmt::Var { init: Some(e), .. } => {
            collect_expr_free_targets(e, out);
        }
        Stmt::Assign { lhs, rhs, .. } => {
            collect_expr_free_targets(lhs, out);
            collect_expr_free_targets(rhs, out);
        }
        Stmt::Expr { expr, .. } => collect_expr_free_targets(expr, out),
        Stmt::If {
            cond,
            then_blk,
            else_blk,
            ..
        } => {
            collect_expr_free_targets(cond, out);
            collect_block_free_targets(then_blk, out);
            if let Some(eb) = else_blk {
                collect_stmt_free_targets(eb, out);
            }
        }
        Stmt::While { cond, body, .. } => {
            collect_expr_free_targets(cond, out);
            collect_block_free_targets(body, out);
        }
        Stmt::For { iter, body, .. } => {
            collect_expr_free_targets(iter, out);
            collect_block_free_targets(body, out);
        }
        Stmt::Match { scrutinee, arms, .. } => {
            collect_expr_free_targets(scrutinee, out);
            for arm in arms {
                collect_block_free_targets(&arm.body, out);
            }
        }
        Stmt::Return { value: Some(e), .. } => collect_expr_free_targets(e, out),
        Stmt::Block(b) | Stmt::Unsafe { body: b, .. } => collect_block_free_targets(b, out),
        Stmt::Defer { expr, .. } => collect_expr_free_targets(expr, out),
        _ => {}
    }
}

fn collect_expr_free_targets(expr: &Expr, out: &mut Vec<String>) {
    if let Some(CallTarget::Free { mangled_name, .. }) = &expr.meta().call_target {
        out.push(mangled_name.clone());
    }
    match expr {
        Expr::StrInterp { parts, .. } => {
            for p in parts {
                if let StrInterpPart::Expr { expr, .. } = p {
                    collect_expr_free_targets(expr, out);
                }
            }
        }
        Expr::Unary { operand, .. }
        | Expr::Cast { expr: operand, .. }
        | Expr::Unwrap { operand, .. }
        | Expr::Propagate { operand, .. } => collect_expr_free_targets(operand, out),
        Expr::Binary { lhs, rhs, .. } => {
            collect_expr_free_targets(lhs, out);
            collect_expr_free_targets(rhs, out);
        }
        Expr::Call { callee, args, .. } => {
            collect_expr_free_targets(callee, out);
            for a in args {
                collect_expr_free_targets(&a.value, out);
            }
        }
        Expr::Index { base, index, .. } => {
            collect_expr_free_targets(base, out);
            collect_expr_free_targets(index, out);
        }
        Expr::Member { base, .. } => collect_expr_free_targets(base, out),
        Expr::Range { start, end, .. } => {
            collect_expr_free_targets(start, out);
            collect_expr_free_targets(end, out);
        }
        Expr::ArrayLit { elems, .. } => {
            for e in elems {
                collect_expr_free_targets(e, out);
            }
        }
        Expr::FnLit { body, .. } => collect_block_free_targets(body, out),
        _ => {}
    }
}

fn collect_heap_free_elems_program(unit: &Unit, decls: &[Decl], out: &mut Vec<Type>) {
    for decl in decls {
        match decl {
            Decl::Const { value, .. } => collect_heap_free_elems_expr(value, out),
            Decl::Var { init: Some(e), .. } => collect_heap_free_elems_expr(e, out),
            Decl::Func(f) => {
                if let Some(body) = &f.body {
                    collect_heap_free_elems_block(body, out);
                }
            }
            Decl::Struct(s) => {
                for m in &s.methods {
                    if let Some(body) = &m.body {
                        collect_heap_free_elems_block(body, out);
                    }
                }
            }
            Decl::Extension(ext) => {
                for m in &ext.methods {
                    if let Some(body) = &m.body {
                        collect_heap_free_elems_block(body, out);
                    }
                }
            }
            _ => {}
        }
    }
    for inst in &unit.mono_instances {
        if let Some(body) = &inst.body {
            collect_heap_free_elems_block(body, out);
        }
    }
    for inst in &unit.mono_method_instances {
        if let Some(body) = &inst.body {
            collect_heap_free_elems_block(body, out);
        }
    }
    for lit in &unit.fn_lits {
        collect_heap_free_elems_block(&lit.body, out);
    }
}

fn collect_heap_free_elems_block(block: &Block, out: &mut Vec<Type>) {
    for stmt in &block.stmts {
        collect_heap_free_elems_stmt(stmt, out);
    }
}

fn collect_heap_free_elems_stmt(stmt: &Stmt, out: &mut Vec<Type>) {
    match stmt {
        Stmt::Let { init: Some(e), .. } | Stmt::Var { init: Some(e), .. } => {
            collect_heap_free_elems_expr(e, out);
        }
        Stmt::Assign { lhs, rhs, .. } => {
            collect_heap_free_elems_expr(lhs, out);
            collect_heap_free_elems_expr(rhs, out);
        }
        Stmt::Expr { expr, .. } => collect_heap_free_elems_expr(expr, out),
        Stmt::If {
            cond,
            then_blk,
            else_blk,
            ..
        } => {
            collect_heap_free_elems_expr(cond, out);
            collect_heap_free_elems_block(then_blk, out);
            if let Some(eb) = else_blk {
                collect_heap_free_elems_stmt(eb, out);
            }
        }
        Stmt::While { cond, body, .. } => {
            collect_heap_free_elems_expr(cond, out);
            collect_heap_free_elems_block(body, out);
        }
        Stmt::For { iter, body, .. } => {
            collect_heap_free_elems_expr(iter, out);
            collect_heap_free_elems_block(body, out);
        }
        Stmt::Match {
            scrutinee, arms, ..
        } => {
            collect_heap_free_elems_expr(scrutinee, out);
            for arm in arms {
                collect_heap_free_elems_block(&arm.body, out);
            }
        }
        Stmt::Return { value: Some(e), .. } => collect_heap_free_elems_expr(e, out),
        Stmt::Block(b) | Stmt::Unsafe { body: b, .. } => {
            collect_heap_free_elems_block(b, out);
        }
        Stmt::Defer { expr, .. } => collect_heap_free_elems_expr(expr, out),
        _ => {}
    }
}

fn collect_heap_free_elems_expr(expr: &Expr, out: &mut Vec<Type>) {
    if let Some(CallTarget::HeapFree { elem }) = &expr.meta().call_target {
        out.push(elem.clone());
    }
    match expr {
        Expr::StrInterp { parts, .. } => {
            for p in parts {
                if let StrInterpPart::Expr { expr, .. } = p {
                    collect_heap_free_elems_expr(expr, out);
                }
            }
        }
        Expr::Unary { operand, .. }
        | Expr::Cast { expr: operand, .. }
        | Expr::Unwrap { operand, .. }
        | Expr::Propagate { operand, .. } => collect_heap_free_elems_expr(operand, out),
        Expr::Binary { lhs, rhs, .. } => {
            collect_heap_free_elems_expr(lhs, out);
            collect_heap_free_elems_expr(rhs, out);
        }
        Expr::Call { callee, args, .. } => {
            collect_heap_free_elems_expr(callee, out);
            for a in args {
                collect_heap_free_elems_expr(&a.value, out);
            }
        }
        Expr::Index { base, index, .. } => {
            collect_heap_free_elems_expr(base, out);
            collect_heap_free_elems_expr(index, out);
        }
        Expr::Member { base, .. } => collect_heap_free_elems_expr(base, out),
        Expr::Range { start, end, .. } => {
            collect_heap_free_elems_expr(start, out);
            collect_heap_free_elems_expr(end, out);
        }
        Expr::ArrayLit { elems, .. } => {
            for e in elems {
                collect_heap_free_elems_expr(e, out);
            }
        }
        Expr::FnLit { body, .. } => collect_heap_free_elems_block(body, out),
        _ => {}
    }
}

fn emit_intrinsic_call(name: &str, args: &[String]) -> String {
    let a = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match name {
        "math_sqrt_f32" => format!("Single(System.Sqrt(Double({})))", a(0)),
        "math_sqrt_f64" => format!("System.Sqrt({})", a(0)),
        "math_trunc_f32" => format!("Single(System.Int(Double({})))", a(0)),
        "math_trunc_f64" => format!("System.Int({})", a(0)),
        "math_sin_f32" => format!("Single(System.Sin(Double({})))", a(0)),
        "math_sin_f64" => format!("System.Sin({})", a(0)),
        "math_cos_f32" => format!("Single(System.Cos(Double({})))", a(0)),
        "math_cos_f64" => format!("System.Cos({})", a(0)),
        "math_atan_f32" => format!("Single(System.ArcTan(Double({})))", a(0)),
        "math_exp_f32" => format!("Single(System.Exp(Double({})))", a(0)),
        "math_exp_f64" => format!("System.Exp({})", a(0)),
        "math_ln_f32" => format!("Single(System.Ln(Double({})))", a(0)),
        "math_ln_f64" => format!("System.Ln({})", a(0)),
        "str_copy" => format!("System.Copy({}, {}, {})", a(0), a(1), a(2)),
        "str_pos" => format!("System.Pos({}, {})", a(0), a(1)),
        "str_val_i32" | "str_val_i64" | "str_val_f32" => {
            format!("System.Val({}, {}, {})", a(0), a(1), a(2))
        }
        "str_from_u8_array" => format!("rt_str_from_dyn_u8({})", a(0)),
        "rt_thread_spawn" => format!("rt_thread_spawn(Pointer({}))", a(0)),
        _ => {
            if args.is_empty() {
                format!("{name}()")
            } else {
                format!("{name}({})", args.join(", "))
            }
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
