use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::diag::Diag;
use crate::span::{Interner, Span, Sym};
use crate::ty::{
    mangle_pascal_ident, mono_struct_pascal_name, EnumDef, InterfaceDef, InterfaceMethodSig,
    MethodSig, StructDef, Type,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EffectSet(pub u32);

impl EffectSet {
    pub const NONE: EffectSet = EffectSet(0);
    pub const ALLOC: EffectSet = EffectSet(1 << 0);
    pub const STRING_OP: EffectSet = EffectSet(1 << 1);
    pub const EXCEPTION: EffectSet = EffectSet(1 << 2);
    pub const IO: EffectSet = EffectSet(1 << 3);
    pub const VIRTUAL_CALL: EffectSet = EffectSet(1 << 4);
    pub const BLOCKING: EffectSet = EffectSet(1 << 5);
    pub const SYSCALL: EffectSet = EffectSet(1 << 6);
    pub const LOCK: EffectSet = EffectSet(1 << 7);

    pub fn union(self, other: EffectSet) -> EffectSet {
        EffectSet(self.0 | other.0)
    }

    pub fn has_rt_forbidden(self) -> bool {
        (self.0
            & (Self::ALLOC.0
                | Self::STRING_OP.0
                | Self::EXCEPTION.0
                | Self::IO.0
                | Self::BLOCKING.0
                | Self::SYSCALL.0
                | Self::LOCK.0))
            != 0
    }
}

pub type FuncId = usize;

#[derive(Debug, Clone, Default)]
pub struct ImportedUnit {
    pub name: String,
    pub pub_structs: HashMap<Sym, StructDef>,
    pub pub_enums: HashMap<Sym, EnumDef>,
    pub pub_interfaces: HashMap<Sym, InterfaceDef>,
    pub pub_funcs: HashMap<Sym, ImportedFunc>,
    pub pub_globals: HashMap<Sym, Type>,
    pub pub_method_effects: HashMap<(Sym, Sym), EffectSet>,
    pub pub_mono_method_effects: HashMap<MonoMethodKey, EffectSet>,
    pub pub_method_rt: HashSet<(Sym, Sym)>,
    pub priv_names: HashSet<Sym>,
}

#[derive(Debug, Clone)]
pub struct ImportedFunc {
    pub name: Sym,
    pub mangled_name: String,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
    pub is_realtime: bool,
    pub effects: EffectSet,
    pub generics: Vec<(Sym, Option<Sym>)>,
    pub const_generics: Vec<(Sym, Option<Sym>)>,
    pub gen_order: Vec<Sym>,
    /// Instantiated effect sets keyed by resolved generic arguments.
    pub mono_effects: HashMap<Vec<Type>, EffectSet>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FuncMonoKey {
    pub name: Sym,
    pub type_args: Vec<Type>,
}

#[derive(Debug, Clone, Default)]
pub struct UnitContext {
    pub unit_name: String,
    pub is_root: bool,
    pub imports: HashMap<String, ImportedUnit>,
    /// Cross-unit generic struct monomorphizations requested by dependents;
    /// instantiated in the defining unit so the body is checked and lowered
    /// in its owner context.
    pub seeded_struct_monos: Vec<StructMonoKey>,
    pub seeded_mono_methods: Vec<MonoMethodKey>,
    pub seeded_func_monos: Vec<FuncMonoKey>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructMonoKey {
    pub base: Sym,
    pub type_args: Vec<Type>,
    pub const_args: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MonoMethodKey {
    pub base: Sym,
    pub method: Sym,
    pub type_args: Vec<Type>,
    pub const_args: Vec<u32>,
    pub method_args: Vec<Type>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FnKey {
    Free(FuncId),
    Mono(FuncId, Vec<Type>),
    Method(Sym, Sym),
    MonoMethod(MonoMethodKey),
    ExtMethod(Type, Sym),
    FnLit(usize),
}

#[derive(Debug, Clone)]
pub struct HoistedFnLit {
    pub id: usize,
    pub name: String,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
    pub body: Block,
    pub is_realtime: bool,
}

#[derive(Debug, Clone)]
pub struct ExternInfo {
    pub sym_name: String,
    pub lib: Option<String>,
    pub cc: String,
}

#[derive(Debug, Clone)]
pub struct ExportInfo {
    pub export_name: String,
    pub cc: String,
}

#[derive(Debug, Clone)]
pub struct ExtMethodSig {
    pub target: Type,
    pub name: Sym,
    pub mangled_name: String,
    pub is_mutating: bool,
    pub is_realtime: bool,
    pub is_inline: bool,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
}

#[derive(Debug, Clone)]
pub struct StructMonoDef {
    pub pascal_name: String,
    pub base: Sym,
    pub type_args: Vec<Type>,
    pub args: Vec<u32>,
    pub fields: Vec<(Sym, Type)>,
}

#[derive(Debug, Clone)]
pub struct MonoMethodInstance {
    pub base: Sym,
    pub method: Sym,
    pub type_args: Vec<Type>,
    pub const_args: Vec<u32>,
    pub method_args: Vec<Type>,
    pub pascal_method: String,
    pub pascal_type: String,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
    pub is_mutating: bool,
    pub is_realtime: bool,
    pub is_inline: bool,
}

#[derive(Debug, Clone)]
pub struct MonoInstance {
    pub func_id: FuncId,
    pub type_args: Vec<Type>,
    pub mangled_name: String,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
    pub is_realtime: bool,
    pub is_inline: bool,
}

pub use crate::ir::CallTarget;

pub struct CheckedProgram {
    pub structs: HashMap<Sym, StructDef>,
    pub enums: HashMap<Sym, EnumDef>,
    pub interfaces: HashMap<Sym, InterfaceDef>,
    pub ext_methods: HashMap<(Type, Sym), ExtMethodSig>,
    pub global_types: HashMap<Sym, Type>,
    pub func_sigs: Vec<FuncSig>,
    pub func_decl_indices: HashMap<usize, FuncId>, // Decl index -> FuncId
    pub externs: HashMap<FuncId, ExternInfo>,
    pub exports: Vec<(FuncId, ExportInfo)>,
    pub mono_instances: Vec<MonoInstance>,
    pub mono_method_instances: Vec<MonoMethodInstance>,
    pub struct_monos: Vec<StructMonoDef>,
    pub fn_lits: Vec<HoistedFnLit>,
    pub fn_lit_names: HashMap<(u32, u32), String>,
    pub align_attrs: HashMap<Sym, u32>,
    pub uses_pointermath: bool,
    pub uses_sysutils: bool,
    pub call_targets: HashMap<(u32, u32), CallTarget>,
    pub fn_call_targets: HashMap<(FnKey, u32, u32), CallTarget>,
    pub dyn_casts: HashMap<(u32, u32), (Type, Sym)>, // cast span -> (receiver type, iface_sym)
    pub fn_dyn_casts: HashMap<(FnKey, u32, u32), (Type, Sym)>,
    pub implicit_wraps: HashMap<(u32, u32), Type>,  // expr span -> inner type T for TOpt_T_some
    pub fn_implicit_wraps: HashMap<(FnKey, u32, u32), Type>,
    pub bitcasts: Vec<(Type, Type)>,                // (dst, src) in first-use order
    pub expr_types: HashMap<(u32, u32), Type>,
    pub fn_expr_types: HashMap<(FnKey, u32, u32), Type>,
    pub local_types: HashMap<(FnKey, Sym), Type>,
    pub local_decl_types: HashMap<(u32, u32), Type>,
    pub fn_local_decl_types: HashMap<(FnKey, u32, u32), Type>,
    pub rt_funcs: HashSet<FnKey>,
    pub pub_names: HashSet<Sym>,
    pub priv_names: HashSet<Sym>,
    pub final_effects: HashMap<FnKey, EffectSet>,
    /// Imported generic function instantiations requested by this unit's
    /// call sites: (owner unit, key). Used by multi-unit seed propagation.
    pub requested_func_monos: Vec<(String, FuncMonoKey)>,
    pub diags: Vec<Diag>,
}

#[derive(Debug, Clone)]
pub struct FuncSig {
    pub id: FuncId,
    pub name: Sym,
    pub mangled_name: String,
    pub generics: Vec<(Sym, Option<Sym>)>,
    pub const_generics: Vec<(Sym, Option<Sym>)>,
    pub gen_order: Vec<Sym>,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
    pub is_inline: bool,
    pub is_realtime: bool,
    pub is_cold: bool,
    pub span: Span,
}

/// A call site where borrows of global backing stores were live in the
/// caller; resolved after all bodies are checked (cross-function E0445).
#[derive(Debug, Clone)]
struct BorrowCallSite {
    callee: Option<FnKey>,
    span: Span,
    live: Vec<(Sym, Sym)>, // (global root, borrowing variable)
}

#[derive(Debug, Clone)]
struct VarInfo {
    ty: Type,
    mutable: bool,
    is_loop_var: bool,
    initialized: bool,
    /// Backing store this span/pointer borrows from: (root symbol, decl id; 0 = global/field).
    borrow_origin: Option<(Sym, u32)>,
    /// Scrutinee root this match binding aliases (zero-copy let binding).
    match_origin: Option<(Sym, u32)>,
    decl_id: u32,
}

pub fn check(program: &Program, interner: &Interner) -> CheckedProgram {
    check_with_context(program, interner, &UnitContext {
        unit_name: String::new(),
        is_root: true,
        imports: HashMap::new(),
        ..UnitContext::default()
    })
}

pub fn check_with_context(
    program: &Program,
    interner: &Interner,
    ctx: &UnitContext,
) -> CheckedProgram {
    let mut tc = TypeChecker {
        interner,
        ctx,
        structs: HashMap::new(),
        enums: HashMap::new(),
        interfaces: HashMap::new(),
        ext_methods: HashMap::new(),
        global_types: HashMap::new(),
        global_mut: HashMap::new(),
        global_shared: HashSet::new(),
        global_thread_local: HashSet::new(),
        func_sigs: Vec::new(),
        func_decl_indices: HashMap::new(),
        func_by_name: HashMap::new(),
        func_bodies: HashMap::new(),
        externs: HashMap::new(),
        exports: Vec::new(),
        export_names: HashSet::new(),
        mono_instances: Vec::new(),
        mono_method_instances: Vec::new(),
        mono_method_map: HashMap::new(),
        method_decls: HashMap::new(),
        mono_map: HashMap::new(),
        struct_mono_defs: Vec::new(),
        struct_mono_map: HashMap::new(),
        current_const_params: Vec::new(),
        current_const_subst: HashMap::new(),
        fn_lits: Vec::new(),
        fn_lit_names: HashMap::new(),
        align_attrs: HashMap::new(),
        uses_pointermath: false,
        uses_sysutils: false,
        in_unsafe: false,
        call_targets: HashMap::new(),
        fn_call_targets: HashMap::new(),
        dyn_casts: HashMap::new(),
        fn_dyn_casts: HashMap::new(),
        implicit_wraps: HashMap::new(),
        fn_implicit_wraps: HashMap::new(),
        bitcasts: Vec::new(),
        expr_types: HashMap::new(),
        fn_expr_types: HashMap::new(),
        local_types: HashMap::new(),
        local_structs: HashSet::new(),
        local_decl_types: HashMap::new(),
        fn_local_decl_types: HashMap::new(),
        rt_funcs: HashSet::new(),
        pub_names: HashSet::new(),
        priv_names: HashSet::new(),
        fn_direct_effects: HashMap::new(),
        intrinsics: HashMap::new(),
        fn_callees: HashMap::new(),
        fn_direct_global_muts: HashMap::new(),
        requested_func_monos: Vec::new(),
        borrow_call_sites: Vec::new(),
        fn_spans: HashMap::new(),
        final_effects: HashMap::new(),
        diags: Vec::new(),
        current_fn: None,
        current_ret: Type::Unit,
        current_struct: None,
        current_mutating: false,
        current_is_realtime: false,
        suppress_shared_read: false,
        current_generic_env: HashMap::new(),
        current_type_subst: HashMap::new(),
        decl_counter: 0,
        borrow_last_use: HashMap::new(),
        borrow_loop_uses: HashMap::new(),
        defer_block_ends: Vec::new(),
        defer_depth: 0,
    };
    tc.run(program);
    CheckedProgram {
        structs: tc.structs,
        enums: tc.enums,
        interfaces: tc.interfaces,
        ext_methods: tc.ext_methods,
        global_types: tc.global_types,
        func_sigs: tc.func_sigs,
        func_decl_indices: tc.func_decl_indices,
        externs: tc.externs,
        exports: tc.exports,
        mono_instances: tc.mono_instances,
        mono_method_instances: tc.mono_method_instances,
        struct_monos: tc.struct_mono_defs,
        fn_lits: tc.fn_lits,
        fn_lit_names: tc.fn_lit_names,
        align_attrs: tc.align_attrs,
        uses_pointermath: tc.uses_pointermath,
        uses_sysutils: tc.uses_sysutils,
        call_targets: tc.call_targets,
        fn_call_targets: tc.fn_call_targets,
        dyn_casts: tc.dyn_casts,
        fn_dyn_casts: tc.fn_dyn_casts,
        implicit_wraps: tc.implicit_wraps,
        fn_implicit_wraps: tc.fn_implicit_wraps,
        bitcasts: tc.bitcasts,
        expr_types: tc.expr_types,
        fn_expr_types: tc.fn_expr_types,
        local_types: tc.local_types,
        local_decl_types: tc.local_decl_types,
        fn_local_decl_types: tc.fn_local_decl_types,
        rt_funcs: tc.rt_funcs,
        pub_names: tc.pub_names,
        priv_names: tc.priv_names,
        final_effects: tc.final_effects,
        requested_func_monos: tc.requested_func_monos,
        diags: tc.diags,
    }
}

struct TypeChecker<'a> {
    interner: &'a Interner,
    ctx: &'a UnitContext,
    structs: HashMap<Sym, StructDef>,
    enums: HashMap<Sym, EnumDef>,
    interfaces: HashMap<Sym, InterfaceDef>,
    ext_methods: HashMap<(Type, Sym), ExtMethodSig>,
    global_types: HashMap<Sym, Type>,
    global_mut: HashMap<Sym, bool>,
    global_shared: HashSet<Sym>,
    global_thread_local: HashSet<Sym>,
    func_sigs: Vec<FuncSig>,
    func_decl_indices: HashMap<usize, FuncId>,
    func_by_name: HashMap<Sym, Vec<FuncId>>,
    func_bodies: HashMap<FuncId, Block>,
    externs: HashMap<FuncId, ExternInfo>,
    intrinsics: HashMap<FuncId, String>,
    exports: Vec<(FuncId, ExportInfo)>,
    export_names: HashSet<String>,
    mono_instances: Vec<MonoInstance>,
    mono_method_instances: Vec<MonoMethodInstance>,
    mono_method_map: HashMap<MonoMethodKey, usize>,
    method_decls: HashMap<(Sym, Sym), MethodDecl>,
    mono_map: HashMap<(FuncId, Vec<Type>), usize>,
    struct_mono_defs: Vec<StructMonoDef>,
    struct_mono_map: HashMap<StructMonoKey, usize>,
    current_const_params: Vec<Sym>,
    current_const_subst: HashMap<Sym, u32>,
    fn_lits: Vec<HoistedFnLit>,
    fn_lit_names: HashMap<(u32, u32), String>,
    align_attrs: HashMap<Sym, u32>,
    uses_pointermath: bool,
    uses_sysutils: bool,
    in_unsafe: bool,
    call_targets: HashMap<(u32, u32), CallTarget>,
    fn_call_targets: HashMap<(FnKey, u32, u32), CallTarget>,
    dyn_casts: HashMap<(u32, u32), (Type, Sym)>,
    fn_dyn_casts: HashMap<(FnKey, u32, u32), (Type, Sym)>,
    implicit_wraps: HashMap<(u32, u32), Type>,
    fn_implicit_wraps: HashMap<(FnKey, u32, u32), Type>,
    bitcasts: Vec<(Type, Type)>,
    expr_types: HashMap<(u32, u32), Type>,
    fn_expr_types: HashMap<(FnKey, u32, u32), Type>,
    local_types: HashMap<(FnKey, Sym), Type>,
    local_structs: HashSet<Sym>,
    local_decl_types: HashMap<(u32, u32), Type>,
    fn_local_decl_types: HashMap<(FnKey, u32, u32), Type>,
    rt_funcs: HashSet<FnKey>,
    pub_names: HashSet<Sym>,
    priv_names: HashSet<Sym>,
    fn_direct_effects: HashMap<FnKey, EffectSet>,
    fn_callees: HashMap<FnKey, HashSet<FnKey>>,
    fn_direct_global_muts: HashMap<FnKey, HashSet<Sym>>,
    requested_func_monos: Vec<(String, FuncMonoKey)>,
    borrow_call_sites: Vec<BorrowCallSite>,
    fn_spans: HashMap<FnKey, Span>,
    final_effects: HashMap<FnKey, EffectSet>,
    diags: Vec<Diag>,
    current_fn: Option<FnKey>,
    current_ret: Type,
    current_struct: Option<Sym>,
    current_mutating: bool,
    current_is_realtime: bool,
    suppress_shared_read: bool,
    current_generic_env: HashMap<Sym, Option<Sym>>,
    current_type_subst: HashMap<Sym, Type>,
    decl_counter: u32,
    borrow_last_use: HashMap<Sym, u32>,
    borrow_loop_uses: HashMap<Sym, Vec<(u32, u32)>>,
    defer_block_ends: Vec<u32>,
    defer_depth: usize,
}

impl<'a> TypeChecker<'a> {
    fn error(&mut self, code: &'static str, msg: impl Into<String>, span: Span) {
        let msg = msg.into();
        if self
            .diags
            .iter()
            .any(|d| d.code == code && d.span == span && d.message == msg)
        {
            return;
        }
        self.diags.push(Diag::error(code, msg, span));
    }

    fn warning(&mut self, code: &'static str, msg: impl Into<String>, span: Span) {
        let msg = msg.into();
        if self
            .diags
            .iter()
            .any(|d| d.code == code && d.span == span && d.message == msg)
        {
            return;
        }
        self.diags.push(Diag::warning(code, msg, span));
    }

    fn has_attr(&self, attrs: &[Attr], name: &str) -> bool {
        attrs.iter().any(|a| self.interner.resolve(a.name) == name)
    }

    fn free_call_target(&self, fid: FuncId, sig: &FuncSig) -> CallTarget {
        if let Some(name) = self.intrinsics.get(&fid) {
            CallTarget::Intrinsic {
                name: name.clone(),
                is_realtime: sig.is_realtime,
            }
        } else {
            CallTarget::Free {
                mangled_name: sig.mangled_name.clone(),
                is_realtime: sig.is_realtime,
            }
        }
    }

    fn parse_intrinsic_attr(&mut self, attrs: &[Attr], fn_name: Sym) -> String {
        let mut name = self.interner.resolve(fn_name).to_string();
        let Some(attr) = attrs
            .iter()
            .find(|a| self.interner.resolve(a.name) == "intrinsic")
        else {
            return name;
        };
        for arg in &attr.args {
            if let Some(lbl) = arg.label {
                if self.interner.resolve(lbl) != "name" {
                    let label = self.interner.resolve(lbl).to_string();
                    self.error(
                        "E0435",
                        format!("unknown @intrinsic argument '{label}'"),
                        arg.span,
                    );
                    continue;
                }
            }
            if let AttrVal::Str(s) = arg.value {
                name = self.interner.resolve(s).to_string();
            } else {
                self.error(
                    "E0435",
                    "@intrinsic name must be a string literal",
                    arg.span,
                );
            }
        }
        name
    }

    fn imported_opaque_struct(&self, sym: Sym) -> bool {
        !self.local_structs.contains(&sym)
            && self
                .structs
                .get(&sym)
                .map(|d| d.is_opaque)
                .unwrap_or(false)
    }

    fn opaque_struct_field_error(&mut self, base_sym: Sym, field: Sym, span: Span) -> bool {
        if self.imported_opaque_struct(base_sym) {
            self.error(
                "E0442",
                format!(
                    "field '{}' of opaque struct '{}' is private to its defining unit",
                    self.interner.resolve(field),
                    self.interner.resolve(base_sym)
                ),
                span,
            );
            return true;
        }
        false
    }

    fn add_effect(&mut self, eff: EffectSet) {
        if let Some(ref key) = self.current_fn {
            let entry = self
                .fn_direct_effects
                .entry(key.clone())
                .or_insert(EffectSet::NONE);
            *entry = entry.union(eff);
        }
    }

    fn add_callee(&mut self, callee: FnKey) {
        if let Some(ref key) = self.current_fn {
            self.fn_callees.entry(key.clone()).or_default().insert(callee);
        }
    }

    fn run(&mut self, program: &Program) {
        // Pre-populate imported public types and @realtime method flags
        for imp in self.ctx.imports.values() {
            for (&sym, sdef) in &imp.pub_structs {
                self.structs.insert(sym, sdef.clone());
            }
            for (&sym, edef) in &imp.pub_enums {
                self.enums.insert(sym, edef.clone());
            }
            for (&sym, idef) in &imp.pub_interfaces {
                self.interfaces.insert(sym, idef.clone());
            }
            for &(st, m) in &imp.pub_method_rt {
                self.rt_funcs.insert(FnKey::Method(st, m));
            }
        }

        // Pass 1a: register type names (struct, enum, interface)
        let mut seen_lower: HashMap<String, (Sym, bool, Span)> = HashMap::new(); // lower -> (sym, is_func, span)
        for decl in &program.decls {
            match decl {
                Decl::Struct(s) => {
                    self.check_top_name(&mut seen_lower, s.name, false, s.span);
                    self.local_structs.insert(s.name);
                    if self.has_attr(&s.attrs, "pub") {
                        self.pub_names.insert(s.name);
                    } else {
                        self.priv_names.insert(s.name);
                    }
                    let mut type_params = Vec::new();
                    let mut type_param_constraints = Vec::new();
                    let mut const_params = Vec::new();
                    let mut generic_order = Vec::new();
                    for gp in &s.generics {
                        generic_order.push((gp.name, gp.is_const));
                        if gp.is_const {
                            if let Some(c) = gp.constraint {
                                let cs = self.interner.resolve(c);
                                if !matches!(cs, "i32" | "u32" | "i64" | "u64") {
                                    self.error(
                                        "E0452",
                                        format!(
                                            "const generic '{}' must be constrained by an integer type",
                                            self.interner.resolve(gp.name)
                                        ),
                                        gp.span,
                                    );
                                }
                            }
                            const_params.push(gp.name);
                        } else {
                            type_params.push(gp.name);
                            type_param_constraints.push(gp.constraint);
                        }
                    }
                    self.structs.insert(
                        s.name,
                        StructDef {
                            name: s.name,
                            ifaces: s.ifaces.clone(),
                            fields: Vec::new(),
                            methods: HashMap::new(),
                            type_params,
                            type_param_constraints,
                            const_params,
                            generic_order,
                            is_send: self.has_attr(&s.attrs, "send"),
                            is_sync: self.has_attr(&s.attrs, "sync"),
                            is_opaque: self.has_attr(&s.attrs, "opaque"),
                            is_repr_c: self.has_attr(&s.attrs, "repr"),
                        },
                    );
                }
                Decl::Enum(e) => {
                    self.check_top_name(&mut seen_lower, e.name, false, e.span);
                    if self.has_attr(&e.attrs, "pub") {
                        self.pub_names.insert(e.name);
                    } else {
                        self.priv_names.insert(e.name);
                    }
                    self.enums.insert(
                        e.name,
                        EnumDef {
                            name: e.name,
                            cases: Vec::new(),
                            has_payload: false,
                        },
                    );
                }
                Decl::Interface(i) => {
                    self.check_top_name(&mut seen_lower, i.name, false, i.span);
                    if self.has_attr(&i.attrs, "pub") {
                        self.pub_names.insert(i.name);
                    } else {
                        self.priv_names.insert(i.name);
                    }
                    self.interfaces.insert(
                        i.name,
                        InterfaceDef {
                            name: i.name,
                            methods: Vec::new(),
                        },
                    );
                }
                _ => {}
            }
        }

        // Pass 1b pre-pass: resolve struct field types first so that generic
        // structs referenced by later function/method signatures (or by other
        // struct fields) already carry populated field types. Repeat up to N
        // times to settle forward references between structs.
        let struct_decls: Vec<StructDecl> = program
            .decls
            .iter()
            .filter_map(|d| match d {
                Decl::Struct(s) => Some(s.clone()),
                _ => None,
            })
            .collect();
        for _ in 0..struct_decls.len().max(1) {
            for s in &struct_decls {
                let struct_const_params: Vec<Sym> = s
                    .generics
                    .iter()
                    .filter(|g| g.is_const)
                    .map(|g| g.name)
                    .collect();
                let struct_type_env: HashMap<Sym, Option<Sym>> = s
                    .generics
                    .iter()
                    .filter(|g| !g.is_const)
                    .map(|g| (g.name, g.constraint))
                    .collect();
                let saved_const_params = std::mem::replace(
                    &mut self.current_const_params,
                    struct_const_params,
                );
                let saved_genv = std::mem::replace(
                    &mut self.current_generic_env,
                    struct_type_env,
                );
                let mut fields = Vec::new();
                for f in &s.fields {
                    let ft = self.resolve_type(&f.ty);
                    fields.push((f.name, ft));
                }
                self.current_const_params = saved_const_params;
                self.current_generic_env = saved_genv;
                if let Some(def) = self.structs.get_mut(&s.name) {
                    def.fields = fields;
                }
            }
        }

        // Pass 1b: resolve interfaces, structs, enums, globals, functions
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            match decl {
                Decl::Interface(iface) => {
                    let mut methods = Vec::new();
                    for m in &iface.methods {
                        let mut params = Vec::new();
                        for p in &m.params {
                            params.push((p.name, p.passing, self.resolve_type(&p.ty)));
                        }
                        let ret = match &m.ret {
                            Some(r) => {
                                let rt = self.resolve_type(r);
                                if rt.contains_dyn() {
                                    self.error("E0418", "dyn interface cannot be a return type", r.span());
                                }
                                rt
                            }
                            None => Type::Unit,
                        };
                        methods.push(InterfaceMethodSig {
                            name: m.name,
                            is_mutating: m.is_mutating,
                            is_realtime: self.has_attr(&m.attrs, "realtime"),
                            params,
                            ret,
                        });
                    }
                    if let Some(def) = self.interfaces.get_mut(&iface.name) {
                        def.methods = methods;
                    }
                }
                Decl::Struct(s) => {
                    if let Some(al) = self.parse_align_attr(&s.attrs) {
                        self.align_attrs.insert(s.name, al);
                    }
                    let is_opaque = self.has_attr(&s.attrs, "opaque");
                    if s.fields.is_empty() && !is_opaque {
                        self.error(
                            "E0432",
                            format!("empty struct '{}' is not allowed", self.interner.resolve(s.name)),
                            s.span,
                        );
                    }
                    if s.fields.is_empty() && is_opaque && self.has_attr(&s.attrs, "repr") {
                        self.error(
                            "E0455",
                            "@opaque @repr(C) struct must not be empty",
                            s.span,
                        );
                    }
                    let struct_const_params: Vec<Sym> = s
                        .generics
                        .iter()
                        .filter(|g| g.is_const)
                        .map(|g| g.name)
                        .collect();
                    let struct_type_env: HashMap<Sym, Option<Sym>> = s
                        .generics
                        .iter()
                        .filter(|g| !g.is_const)
                        .map(|g| (g.name, g.constraint))
                        .collect();
                    let saved_const_params = std::mem::replace(
                        &mut self.current_const_params,
                        struct_const_params.clone(),
                    );
                    let saved_genv = std::mem::replace(
                        &mut self.current_generic_env,
                        struct_type_env.clone(),
                    );
                    let mut fields = Vec::new();
                    for f in &s.fields {
                        if f.init.is_some() {
                            self.error(
                                "E0414",
                                "struct fields cannot have default initializers; use constructor",
                                f.span,
                            );
                        }
                        let ft = self.resolve_type(&f.ty);
                        if ft.contains_dyn() {
                            self.error("E0418", "dyn interface cannot be a struct field", f.span);
                        }
                        fields.push((f.name, ft));
                    }
                    // Publish fields before resolving method signatures so that
                    // symbolic generic struct types like `Vec<T>` capture
                    // substituted field types instead of an empty field list.
                    if let Some(def) = self.structs.get_mut(&s.name) {
                        def.fields = fields.clone();
                    }
                    if self.has_attr(&s.attrs, "repr") {
                        self.validate_repr_c(s, &fields);
                    }
                    let mut methods = HashMap::new();
                    for m in &s.methods {
                        let mut generics = Vec::new();
                        let mut const_generics = Vec::new();
                        let mut gen_order = Vec::new();
                        let mut method_type_env = struct_type_env.clone();
                        let mut method_const_params = struct_const_params.clone();
                        for gp in &m.func.generics {
                            gen_order.push(gp.name);
                            if gp.is_const {
                                if let Some(c) = gp.constraint {
                                    let cs = self.interner.resolve(c);
                                    if !matches!(cs, "i32" | "u32" | "i64" | "u64") {
                                        self.error(
                                            "E0452",
                                            format!(
                                                "const generic '{}' must be constrained by an integer type",
                                                self.interner.resolve(gp.name)
                                            ),
                                            gp.span,
                                        );
                                    }
                                }
                                const_generics.push((gp.name, gp.constraint));
                                method_const_params.push(gp.name);
                            } else {
                                generics.push((gp.name, gp.constraint));
                                method_type_env.insert(gp.name, gp.constraint);
                            }
                        }
                        let saved_m_genv = std::mem::replace(
                            &mut self.current_generic_env,
                            method_type_env,
                        );
                        let saved_m_cparams = std::mem::replace(
                            &mut self.current_const_params,
                            method_const_params,
                        );
                        if m.func.body.is_some() {
                            self.method_decls.insert((s.name, m.func.name), m.clone());
                        }
                        let mut params = Vec::new();
                        for p in &m.func.params {
                            params.push((p.name, p.passing, self.resolve_type(&p.ty)));
                        }
                        let ret = match &m.func.ret {
                            Some(r) => {
                                let rt = self.resolve_type(r);
                                if rt.contains_dyn() {
                                    self.error("E0418", "dyn interface cannot be a return type", r.span());
                                }
                                rt
                            }
                            None => Type::Unit,
                        };
                        self.current_generic_env = saved_m_genv;
                        self.current_const_params = saved_m_cparams;
                        let is_realtime = self.has_attr(&m.attrs, "realtime");
                        let is_cold = self.has_attr(&m.attrs, "cold");
                        let is_inline = self.has_attr(&m.attrs, "inline");
                        let key = FnKey::Method(s.name, m.func.name);
                        self.fn_spans.insert(key.clone(), m.span);
                        if is_realtime {
                            self.rt_funcs.insert(key);
                        }
                        methods.insert(
                            m.func.name,
                            MethodSig {
                                name: m.func.name,
                                is_mutating: m.is_mutating,
                                is_realtime,
                                is_cold,
                                is_inline,
                                params,
                                ret,
                                generics,
                                const_generics,
                                gen_order,
                            },
                        );
                    }
                    self.current_const_params = saved_const_params;
                    self.current_generic_env = saved_genv;
                    if let Some(def) = self.structs.get_mut(&s.name) {
                        def.fields = fields;
                        def.methods = methods;
                    }
                }
                Decl::Enum(e) => {
                    let mut cases = Vec::new();
                    let mut has_payload = false;
                    for c in &e.cases {
                        let mut payload_tys = Vec::new();
                        for pt in &c.payload {
                            payload_tys.push(self.resolve_type(pt));
                        }
                        if !payload_tys.is_empty() {
                            has_payload = true;
                        }
                        cases.push((c.name, payload_tys));
                    }
                    if let Some(def) = self.enums.get_mut(&e.name) {
                        def.cases = cases;
                        def.has_payload = has_payload;
                    }
                }
                Decl::Const { attrs, name, ty, span, .. } => {
                    self.check_top_name(&mut seen_lower, *name, false, *span);
                    if self.has_attr(attrs, "pub") {
                        self.pub_names.insert(*name);
                    } else {
                        self.priv_names.insert(*name);
                    }
                    let resolved = self.resolve_type(ty);
                    self.global_types.insert(*name, resolved);
                    self.global_mut.insert(*name, false);
                }
                Decl::Var { attrs, name, ty, span, .. } => {
                    self.check_top_name(&mut seen_lower, *name, false, *span);
                    if let Some(al) = self.parse_align_attr(attrs) {
                        self.align_attrs.insert(*name, al);
                    }
                    let is_shared = self.has_attr(attrs, "shared");
                    let is_tls = self.has_attr(attrs, "thread_local");
                    if is_shared && is_tls {
                        self.error(
                            "E0453",
                            format!(
                                "global '{}' cannot be both @shared and @thread_local",
                                self.interner.resolve(*name)
                            ),
                            *span,
                        );
                    }
                    if is_shared {
                        self.global_shared.insert(*name);
                    }
                    if is_tls {
                        self.global_thread_local.insert(*name);
                    }
                    let resolved = self.resolve_type(ty);
                    if is_shared && !self.type_is_sync(&resolved) {
                        self.error(
                            "E0454",
                            format!(
                                "@shared global '{}' has type '{}' which is not Sync; use a scalar or @sync-marked struct (asserting internal synchronization)",
                                self.interner.resolve(*name),
                                resolved
                            ),
                            *span,
                        );
                    }
                    self.global_types.insert(*name, resolved);
                    self.global_mut.insert(*name, true);
                }
                Decl::Func(f) => {
                    self.check_top_name(&mut seen_lower, f.name, true, f.span);
                    if !self.ctx.is_root && self.interner.resolve(f.name) == "main" {
                        self.error(
                            "E0441",
                            "non-root unit cannot define 'main'",
                            f.span,
                        );
                    }
                    let is_pub = self.has_attr(&f.attrs, "pub");
                    if is_pub {
                        self.pub_names.insert(f.name);
                    } else {
                        self.priv_names.insert(f.name);
                    }
                    self.current_generic_env.clear();
                    let mut generics = Vec::new();
                    let mut const_generics = Vec::new();
                    let mut gen_order = Vec::new();
                    for gp in &f.generics {
                        gen_order.push(gp.name);
                        if gp.is_const {
                            if let Some(c) = gp.constraint {
                                let cs = self.interner.resolve(c);
                                if !matches!(cs, "i32" | "u32" | "i64" | "u64") {
                                    self.error(
                                        "E0452",
                                        format!(
                                            "const generic '{}' must be constrained by an integer type",
                                            self.interner.resolve(gp.name)
                                        ),
                                        gp.span,
                                    );
                                }
                            }
                            const_generics.push((gp.name, gp.constraint));
                        } else {
                            self.current_generic_env.insert(gp.name, gp.constraint);
                            generics.push((gp.name, gp.constraint));
                        }
                    }
                    let saved_func_const_params = std::mem::replace(
                        &mut self.current_const_params,
                        const_generics.iter().map(|(n, _)| *n).collect(),
                    );
                    let mut params = Vec::new();
                    for p in &f.params {
                        let pt = self.resolve_type(&p.ty);
                        if is_pub && self.type_uses_private(&pt) {
                            self.error(
                                "E0442",
                                "@pub function exposes private type in parameter",
                                p.span,
                            );
                        }
                        params.push((p.name, p.passing, pt));
                    }
                    let ret = match &f.ret {
                        Some(r) => {
                            let rt = self.resolve_type(r);
                            if rt.contains_dyn() {
                                self.error("E0418", "dyn interface cannot be a return type", r.span());
                            }
                            if is_pub && self.type_uses_private(&rt) {
                                self.error(
                                    "E0442",
                                    "@pub function exposes private type in return type",
                                    r.span(),
                                );
                            }
                            rt
                        }
                        None => Type::Unit,
                    };
                    self.current_generic_env.clear();
                    self.current_const_params = saved_func_const_params;

                    let id = self.func_sigs.len();
                    let is_inline = self.has_attr(&f.attrs, "inline");
                    let is_realtime = self.has_attr(&f.attrs, "realtime");
                    let is_cold = self.has_attr(&f.attrs, "cold");
                    let key = FnKey::Free(id);
                    self.fn_spans.insert(key.clone(), f.span);
                    if is_realtime && generics.is_empty() {
                        self.rt_funcs.insert(key.clone());
                    }

                    // Validate @effect, @extern, @export attributes
                    let declared_eff = self.parse_effect_attr(&f.attrs);
                    if let Some(eff) = declared_eff {
                        let entry = self
                            .fn_direct_effects
                            .entry(key.clone())
                            .or_insert(EffectSet::NONE);
                        *entry = entry.union(eff);
                    }
                    let has_extern = self.has_attr(&f.attrs, "extern");
                    let has_export = self.has_attr(&f.attrs, "export");
                    if has_extern || has_export {
                        let api = if has_extern { "@extern" } else { "@export" };
                        for (pname, _, pty) in &params {
                            if !self.c_abi_type_ok(pty, 0) {
                                self.error(
                                    "E0455",
                                    format!(
                                        "{} parameter '{}' uses a non-C-ABI type '{}'; use scalars, Ptr/MutPtr, or @repr(C) structs",
                                        api,
                                        self.interner.resolve(*pname),
                                        pty
                                    ),
                                    f.span,
                                );
                            }
                        }
                        if ret != Type::Unit && !self.c_abi_type_ok(&ret, 0) {
                            self.error(
                                "E0455",
                                format!(
                                    "{} return type '{}' is not C-ABI compatible; use a scalar, Ptr/MutPtr, or @repr(C) struct",
                                    api, ret
                                ),
                                f.span,
                            );
                        }
                    }
                    if has_extern {
                        if f.body.is_some() {
                            self.error("E0435", "@extern function cannot have a body", f.span);
                        }
                        if declared_eff.is_none() {
                            self.error("E0433", "@extern function requires @effect(...)", f.span);
                        } else if let Some(eff) = declared_eff {
                            self.fn_direct_effects.insert(key.clone(), eff);
                        }
                        let info = self.parse_extern_attr(&f.attrs, f.name);
                        self.externs.insert(id, info);
                    }
                    if has_export {
                        if f.body.is_none() {
                            self.error("E0435", "@export function must have a body", f.span);
                        }
                        if declared_eff.is_none() {
                            self.error("E0433", "@export function requires @effect(...)", f.span);
                        }
                        if !generics.is_empty() {
                            self.error("E0434", "@export cannot be applied to generic function", f.span);
                        }
                        let info = self.parse_export_attr(&f.attrs, f.name);
                        if !self.export_names.insert(info.export_name.clone()) {
                            self.error(
                                "E0434",
                                format!("duplicate @export name '{}'", info.export_name),
                                f.span,
                            );
                        }
                        self.exports.push((id, info));
                    }

                    let has_intrinsic = self.has_attr(&f.attrs, "intrinsic");
                    if has_intrinsic {
                        if has_extern || has_export {
                            self.error(
                                "E0435",
                                "@intrinsic cannot be combined with @extern or @export",
                                f.span,
                            );
                        }
                        if f.body.is_some() {
                            self.error(
                                "E0435",
                                "@intrinsic function cannot have a body",
                                f.span,
                            );
                        }
                        if declared_eff.is_none() {
                            self.error(
                                "E0433",
                                "@intrinsic function requires @effect(...)",
                                f.span,
                            );
                        } else if let Some(eff) = declared_eff {
                            self.fn_direct_effects.insert(key.clone(), eff);
                        }
                        if is_pub {
                            self.error(
                                "E0435",
                                "@intrinsic function must be private; wrap it in a @pub function",
                                f.span,
                            );
                        }
                        if !generics.is_empty() {
                            self.error(
                                "E0434",
                                "@intrinsic cannot be applied to generic function",
                                f.span,
                            );
                        }
                        let iname = self.parse_intrinsic_attr(&f.attrs, f.name);
                        if !crate::intrinsics::is_known(&iname) {
                            self.error(
                                "E0435",
                                format!("unknown intrinsic '{iname}'"),
                                f.span,
                            );
                        }
                        self.intrinsics.insert(id, iname);
                    }

                    let sig = FuncSig {
                        id,
                        name: f.name,
                        mangled_name: mangle_pascal_ident(self.interner.resolve(f.name)),
                        generics,
                        const_generics,
                        gen_order,
                        params,
                        ret,
                        is_inline,
                        is_realtime,
                        is_cold,
                        span: f.span,
                    };
                    self.func_sigs.push(sig);
                    self.func_decl_indices.insert(decl_idx, id);
                    self.func_by_name.entry(f.name).or_default().push(id);
                    if let Some(body) = &f.body {
                        self.func_bodies.insert(id, body.clone());
                    }
                }
                Decl::Extension(ext) => {
                    let target_ty = self.resolve_type(&ext.target);
                    for m in &ext.methods {
                        let mut params = Vec::new();
                        for p in &m.func.params {
                            params.push((p.name, p.passing, self.resolve_type(&p.ty)));
                        }
                        let ret = match &m.func.ret {
                            Some(r) => self.resolve_type(r),
                            None => Type::Unit,
                        };
                        let is_realtime = self.has_attr(&m.attrs, "realtime");
                        let is_inline = self.has_attr(&m.attrs, "inline");
                        let mname = mangle_pascal_ident(self.interner.resolve(m.func.name));
                        let mangled_name =
                            format!("{}_{mname}", target_ty.pascal_type(self.interner));
                        let key = FnKey::ExtMethod(target_ty.clone(), m.func.name);
                        self.fn_spans.insert(key.clone(), m.span);
                        if is_realtime {
                            self.rt_funcs.insert(key);
                        }
                        self.ext_methods.insert(
                            (target_ty.clone(), m.func.name),
                            ExtMethodSig {
                                target: target_ty.clone(),
                                name: m.func.name,
                                mangled_name,
                                is_mutating: m.is_mutating,
                                is_realtime,
                                is_inline,
                                params,
                                ret,
                            },
                        );
                    }
                }
                Decl::Module { .. } | Decl::Import { .. } | Decl::PasUses { .. } | Decl::Error(_) => {}
            }
        }

        // Pass 1c: compute overload mangled names & detect duplicate signatures (E0421)
        let overload_groups: Vec<Vec<FuncId>> = self.func_by_name.values().cloned().collect();
        for group in overload_groups {
            if group.len() > 1 {
                let mut seen_sigs: HashSet<Vec<Type>> = HashSet::new();
                for &fid in &group {
                    let param_tys: Vec<Type> = self.func_sigs[fid]
                        .params
                        .iter()
                        .map(|(_, _, t)| t.clone())
                        .collect();
                    if !seen_sigs.insert(param_tys.clone()) {
                        let sp = self.func_sigs[fid].span;
                        let name = self.interner.resolve(self.func_sigs[fid].name);
                        self.error(
                            "E0421",
                            format!("duplicate function signature for '{name}'"),
                            sp,
                        );
                    }
                    if self.func_sigs[fid].generics.is_empty() {
                        let base = mangle_pascal_ident(self.interner.resolve(self.func_sigs[fid].name));
                        let codes: Vec<String> = param_tys
                            .iter()
                            .map(|t| t.mangle_code(self.interner))
                            .collect();
                        self.func_sigs[fid].mangled_name = format!("{base}__{}", codes.join("_"));
                    }
                }
            }
        }

        // Pass 1d: check struct interface conformances (E0417)
        let struct_syms: Vec<Sym> = self.structs.keys().copied().collect();
        for ssym in struct_syms {
            let sdef = self.structs[&ssym].clone();
            for &isym in &sdef.ifaces {
                let idef = match self.interfaces.get(&isym).cloned() {
                    Some(d) => d,
                    None => {
                        self.error(
                            "E0401",
                            format!("unknown interface '{}'", self.interner.resolve(isym)),
                            Span::default(),
                        );
                        continue;
                    }
                };
                for im in &idef.methods {
                    match sdef.methods.get(&im.name) {
                        None => {
                            self.error(
                                "E0417",
                                format!(
                                    "struct '{}' does not implement method '{}' of interface '{}'",
                                    self.interner.resolve(ssym),
                                    self.interner.resolve(im.name),
                                    self.interner.resolve(isym)
                                ),
                                Span::default(),
                            );
                        }
                        Some(sm) => {
                            let params_match = sm.params.len() == im.params.len()
                                && sm
                                    .params
                                    .iter()
                                    .zip(im.params.iter())
                                    .all(|((_, p1, t1), (_, p2, t2))| p1 == p2 && t1 == t2);
                            if !params_match
                                || sm.ret != im.ret
                                || sm.is_mutating != im.is_mutating
                            {
                                self.error(
                                    "E0417",
                                    format!(
                                        "method '{}' in struct '{}' does not match signature in interface '{}'",
                                        self.interner.resolve(im.name),
                                        self.interner.resolve(ssym),
                                        self.interner.resolve(isym)
                                    ),
                                    Span::default(),
                                );
                            }
                            // L4: if interface method is @realtime, mark implementing method for @realtime check
                            if im.is_realtime {
                                self.rt_funcs.insert(FnKey::Method(ssym, im.name));
                            }
                        }
                    }
                }
            }
        }

        // Pass 2: check initializers, methods, and function bodies
        for (decl_idx, decl) in program.decls.iter().enumerate() {
            match decl {
                Decl::Const { name, value, .. } => {
                    if let Some(ty) = self.global_types.get(name).cloned() {
                        let empty_scopes: Vec<HashMap<Sym, VarInfo>> = Vec::new();
                        self.check_expr(value, &ty, &empty_scopes);
                    }
                }
                Decl::Var { name, init, .. } => {
                    if let Some(init_expr) = init {
                        if let Some(ty) = self.global_types.get(name).cloned() {
                            let empty_scopes: Vec<HashMap<Sym, VarInfo>> = Vec::new();
                            self.check_expr(init_expr, &ty, &empty_scopes);
                        }
                    }
                }
                Decl::Struct(s) => {
                    // Methods on generic structs and generic methods are
                    // checked per monomorphization (instantiate_mono_method),
                    // not as a single template body.
                    let is_generic_struct = self
                        .structs
                        .get(&s.name)
                        .map(|d| {
                            !d.const_params.is_empty() || !d.type_params.is_empty()
                        })
                        .unwrap_or(false);
                    if !is_generic_struct {
                        for m in &s.methods {
                            if !m.func.generics.is_empty() {
                                continue;
                            }
                            if let Some(body) = &m.func.body {
                                self.check_method(s.name, m, body);
                            }
                        }
                    }
                }
                Decl::Func(f) => {
                    if let Some(&fid) = self.func_decl_indices.get(&decl_idx) {
                        if let Some(body) = &f.body {
                            if let Some(declared) =
                                self.parse_effect_attr_named(&f.attrs, "pas_effect", "E0450")
                            {
                                let key = FnKey::Free(fid);
                                let entry = self
                                    .fn_direct_effects
                                    .entry(key)
                                    .or_insert(EffectSet::NONE);
                                *entry = entry.union(declared);
                                if self.func_sigs[fid].is_realtime
                                    && declared.has_rt_forbidden()
                                {
                                    self.error(
                                        "E0450",
                                        "@pas_effect declares realtime-forbidden effects on an @realtime function",
                                        f.span,
                                    );
                                }
                            }
                            self.check_func_body(fid, body, None);
                        }
                    }
                }
                Decl::Extension(ext) => {
                    let target_ty = self.resolve_type(&ext.target);
                    for m in &ext.methods {
                        if let Some(body) = &m.func.body {
                            self.check_ext_method(&target_ty, m, body);
                        }
                    }
                }
                _ => {}
            }
        }

        // Instantiate cross-unit requested const-generic structs/methods in
        // the defining unit so bodies are checked with the owner's context.
        let seeded_structs = self.ctx.seeded_struct_monos.clone();
        for key in seeded_structs {
            if self.structs.contains_key(&key.base) {
                self.instantiate_struct_mono(key.base, key.type_args, key.const_args);
            }
        }
        let seeded_methods = self.ctx.seeded_mono_methods.clone();
        for key in seeded_methods {
            if self.structs.contains_key(&key.base) {
                self.instantiate_mono_method(
                    key.base,
                    key.method,
                    key.type_args,
                    key.const_args,
                    key.method_args,
                );
            }
        }
        let seeded_funcs = self.ctx.seeded_func_monos.clone();
        for key in seeded_funcs {
            if let Some(fids) = self.func_by_name.get(&key.name).cloned() {
                for fid in fids {
                    let sig = self.func_sigs[fid].clone();
                    if sig.gen_order.is_empty() || sig.gen_order.len() != key.type_args.len() {
                        continue;
                    }
                    let mut subst: HashMap<Sym, Type> = HashMap::new();
                    let mut cmap: HashMap<Sym, u32> = HashMap::new();
                    let mut ok = true;
                    for (gname, arg) in sig.gen_order.iter().zip(key.type_args.iter()) {
                        if sig.const_generics.iter().any(|(cn, _)| cn == gname) {
                            match arg {
                                Type::ConstValue(v) if *v >= 1 => {
                                    cmap.insert(*gname, *v);
                                }
                                _ => {
                                    ok = false;
                                    break;
                                }
                            }
                        } else {
                            if matches!(arg, Type::ConstValue(_)) {
                                ok = false;
                                break;
                            }
                            subst.insert(*gname, arg.clone());
                        }
                    }
                    if !ok {
                        continue;
                    }
                    let params: Vec<(Sym, Passing, Type)> = sig
                        .params
                        .iter()
                        .map(|(n, p, t)| {
                            (
                                *n,
                                *p,
                                t.substitute(&subst).substitute_consts(&cmap),
                            )
                        })
                        .collect();
                    let ret = sig.ret.substitute(&subst).substitute_consts(&cmap);
                    self.instantiate_mono(fid, key.type_args.clone(), params, ret);
                }
            }
        }

        // Pass 3: Effect fixpoint propagation & @realtime verification (E0301)
        self.verify_effects();
        // Cross-function global borrow verification (E0445 extension)
        self.verify_borrow_calls();
    }

    fn verify_effects(&mut self) {
        let mut effects = self.fn_direct_effects.clone();
        loop {
            let mut changed = false;
            let keys: Vec<FnKey> = self.fn_callees.keys().cloned().collect();
            for k in keys {
                let mut cur = effects.get(&k).copied().unwrap_or(EffectSet::NONE);
                if let Some(callees) = self.fn_callees.get(&k) {
                    for c in callees {
                        let ce = effects.get(c).copied().unwrap_or(EffectSet::NONE);
                        let merged = cur.union(ce);
                        if merged != cur {
                            cur = merged;
                            changed = true;
                        }
                    }
                }
                effects.insert(k, cur);
            }
            if !changed {
                break;
            }
        }

        let rt_list: Vec<FnKey> = self.rt_funcs.iter().cloned().collect();
        for key in rt_list {
            let eff = effects.get(&key).copied().unwrap_or(EffectSet::NONE);
            if eff.has_rt_forbidden() {
                let span = self.fn_spans.get(&key).copied().unwrap_or_default();
                self.error(
                    "E0301",
                    "@realtime function uses forbidden effect (Alloc/StringOp/Blocking/Syscall/Lock)",
                    span,
                );
            }
        }
        self.final_effects = effects;
    }

    /// Cross-function E0445: a call whose callee (transitively) mutates a
    /// global backing store invalidates the caller's live span/pointer to
    /// that global. Unknown callees (dyn/function pointer) are treated
    /// conservatively as mutating any global.
    fn verify_borrow_calls(&mut self) {
        let mut closure = self.fn_direct_global_muts.clone();
        loop {
            let mut changed = false;
            let keys: Vec<FnKey> = self.fn_callees.keys().cloned().collect();
            for k in keys {
                let mut cur = closure.get(&k).cloned().unwrap_or_default();
                if let Some(callees) = self.fn_callees.get(&k) {
                    for c in callees {
                        if let Some(cs) = closure.get(c).cloned() {
                            for g in cs {
                                if cur.insert(g) {
                                    changed = true;
                                }
                            }
                        }
                    }
                }
                closure.insert(k, cur);
            }
            if !changed {
                break;
            }
        }
        let sites = std::mem::take(&mut self.borrow_call_sites);
        let mut emitted: HashSet<(u32, u32, Sym, Sym)> = HashSet::new();
        for site in sites {
            for (root, var) in &site.live {
                let bad = match &site.callee {
                    Some(c) => closure
                        .get(c)
                        .map(|set| set.contains(root))
                        .unwrap_or(false),
                    None => true,
                };
                if bad && emitted.insert((site.span.lo, site.span.hi, *root, *var)) {
                    let msg = if site.callee.is_some() {
                        format!(
                            "call may mutate global '{}' while its borrowed span/pointer '{}' is still live (span invalidation across call)",
                            self.interner.resolve(*root),
                            self.interner.resolve(*var)
                        )
                    } else {
                        format!(
                            "call may mutate global '{}' while its borrowed span/pointer '{}' is still live (span invalidation across unknown/dyn call)",
                            self.interner.resolve(*root),
                            self.interner.resolve(*var)
                        )
                    };
                    self.error("E0445", msg, site.span);
                }
            }
        }
    }

    fn type_uses_private(&self, ty: &Type) -> bool {
        match ty {
            Type::Struct(s) | Type::Enum(s) | Type::DynInterface(s) => self.priv_names.contains(s),
            Type::StructMono { base, type_args, .. }
            | Type::StructParam { base, type_args, .. } => {
                self.priv_names.contains(base)
                    || type_args.iter().any(|t| self.type_uses_private(t))
            }
            Type::Array { elem, .. } => self.type_uses_private(elem),
            Type::Optional(inner) => self.type_uses_private(inner),
            Type::Result { ok, err } => {
                self.type_uses_private(ok) || self.type_uses_private(err)
            }
            Type::FuncPtr { params, ret, .. } => {
                params.iter().any(|p| self.type_uses_private(p))
                    || self.type_uses_private(ret)
            }
            _ => false,
        }
    }

    fn check_top_name(
        &mut self,
        seen: &mut HashMap<String, (Sym, bool, Span)>,
        name: Sym,
        is_func: bool,
        span: Span,
    ) {
        let s = self.interner.resolve(name);
        if matches!(s, "some" | "none" | "idiv" | "bitcast" | "fma" | "copy") {
            self.error("E0422", format!("cannot redefine builtin '{s}'"), span);
            return;
        }
        let lower = s.to_ascii_lowercase();
        if let Some(&(prev_sym, prev_is_func, _)) = seen.get(&lower) {
            if prev_sym == name && is_func && prev_is_func {
                // Allowed: function overload group (checked for duplicate sig in Pass 1c)
                return;
            }
            if prev_sym == name {
                self.error("E0421", format!("duplicate declaration '{s}'"), span);
            } else {
                let prev_s = self.interner.resolve(prev_sym);
                self.error(
                    "E0415",
                    format!("identifier '{s}' collides case-insensitively with '{prev_s}'"),
                    span,
                );
            }
        } else {
            seen.insert(lower, (name, is_func, span));
        }
    }

    fn resolve_type(&mut self, ty: &TypeExpr) -> Type {
        match ty {
            TypeExpr::Func {
                is_realtime,
                params,
                ret,
                ..
            } => {
                let ps: Vec<Type> = params.iter().map(|p| self.resolve_type(p)).collect();
                let rt = ret
                    .as_ref()
                    .map(|r| self.resolve_type(r))
                    .unwrap_or(Type::Unit);
                Type::FuncPtr {
                    is_realtime: *is_realtime,
                    params: ps,
                    ret: Box::new(rt),
                }
            }
            TypeExpr::Dyn { iface, span } => {
                if self.interfaces.contains_key(iface) {
                    Type::DynInterface(*iface)
                } else {
                    self.error(
                        "E0401",
                        format!("unknown interface '{}'", self.interner.resolve(*iface)),
                        *span,
                    );
                    Type::Error
                }
            }
            TypeExpr::Named { path, args, span } => {
                if path.len() == 1 {
                    let sym = path[0];
                    if let Some(subst) = self.current_type_subst.get(&sym) {
                        return subst.clone();
                    }
                    if let Some(&constraint) = self.current_generic_env.get(&sym) {
                        return Type::GenericParam {
                            name: sym,
                            constraint,
                        };
                    }
                    match self.interner.resolve(sym) {
                        "i8" => Type::I8,
                        "i16" => Type::I16,
                        "i32" => Type::I32,
                        "i64" => Type::I64,
                        "u8" => Type::U8,
                        "u16" => Type::U16,
                        "u32" => Type::U32,
                        "u64" => Type::U64,
                        "f32" => Type::F32,
                        "f64" => Type::F64,
                        "bool" => Type::Bool,
                        "String" => Type::String,
                        "Arena" => {
                            self.uses_pointermath = true;
                            Type::Arena
                        }
                        "Span" => {
                            self.uses_pointermath = true;
                            if args.len() != 1 {
                                self.error("E0403", "Span<T> expects 1 type argument", *span);
                                Type::Error
                            } else {
                                Type::Span(Box::new(self.resolve_type(&args[0])))
                            }
                        }
                        "Ptr" => {
                            self.uses_pointermath = true;
                            if args.len() != 1 {
                                self.error("E0403", "Ptr<T> expects 1 type argument", *span);
                                Type::Error
                            } else {
                                Type::Ptr(Box::new(self.resolve_type(&args[0])))
                            }
                        }
                        "MutPtr" => {
                            self.uses_pointermath = true;
                            if args.len() != 1 {
                                self.error("E0403", "MutPtr<T> expects 1 type argument", *span);
                                Type::Error
                            } else {
                                Type::MutPtr(Box::new(self.resolve_type(&args[0])))
                            }
                        }
                        "Result" => {
                            if args.len() != 2 {
                                self.error("E0403", "Result<T, E> expects 2 type arguments", *span);
                                Type::Error
                            } else {
                                Type::Result {
                                    ok: Box::new(self.resolve_type(&args[0])),
                                    err: Box::new(self.resolve_type(&args[1])),
                                }
                            }
                        }
                        _ => {
                            if let Some(sdef) = self.structs.get(&sym).cloned() {
                                self.resolve_struct_instance(sym, &sdef, args, *span)
                            } else if self.enums.contains_key(&sym) {
                                Type::Enum(sym)
                            } else {
                                self.error(
                                    "E0401",
                                    format!("unknown type '{}'", self.interner.resolve(sym)),
                                    *span,
                                );
                                Type::Error
                            }
                        }
                    }
                } else {
                    self.error("E0401", "unknown qualified type", *span);
                    Type::Error
                }
            }
            TypeExpr::Array { elem, len, span } => {
                let elem_ty = self.resolve_type(elem);
                if elem_ty.contains_dyn() {
                    self.error("E0418", "dyn/Span cannot be an array element", *span);
                }
                if let Some(len_expr) = len {
                    if let Expr::Ident { name, .. } = len_expr.as_ref() {
                        if let Some(&v) = self.current_const_subst.get(name) {
                            return Type::Array {
                                elem: Box::new(elem_ty),
                                len: v,
                            };
                        }
                        if self.current_const_params.contains(name) {
                            return Type::ParamArray {
                                elem: Box::new(elem_ty),
                                param: *name,
                            };
                        }
                    }
                }
                match len {
                    Some(len_expr) => match self.eval_const_len(len_expr) {
                        Some(n) if n >= 1 => Type::Array {
                            elem: Box::new(elem_ty),
                            len: n,
                        },
                        _ => {
                            self.error(
                                "E0403",
                                "fixed array length must be a positive integer constant",
                                *span,
                            );
                            Type::Error
                        }
                    },
                    None => Type::DynArray(Box::new(elem_ty)),
                }
            }
            TypeExpr::Optional { inner, .. } => {
                let it = self.resolve_type(inner);
                Type::Optional(Box::new(it))
            }
            TypeExpr::ConstArg { value, span } => {
                if *value >= 1 && *value <= u32::MAX as u128 {
                    Type::ConstValue(*value as u32)
                } else {
                    self.error("E0452", "const generic argument must be a positive integer", *span);
                    Type::Error
                }
            }
            TypeExpr::Error(_) => Type::Error,
        }
    }

    fn validate_repr_c(&mut self, s: &StructDecl, fields: &[(Sym, Type)]) {
        let attr = s
            .attrs
            .iter()
            .find(|a| self.interner.resolve(a.name) == "repr")
            .unwrap();
        let valid_form = attr.args.len() == 1
            && attr.args[0].label.is_none()
            && matches!(attr.args[0].value, AttrVal::Ident(id) if self.interner.resolve(id) == "C");
        if !valid_form {
            self.error("E0455", "@repr only supports the form @repr(C)", attr.span);
        }
        if !s.generics.is_empty() {
            self.error(
                "E0455",
                format!(
                    "@repr(C) cannot be applied to generic struct '{}'",
                    self.interner.resolve(s.name)
                ),
                s.span,
            );
        }
        for (fname, fty) in fields {
            if !self.c_repr_field_ok(fty, 0) {
                self.error(
                    "E0455",
                    format!(
                        "@repr(C) struct '{}' field '{}' has non-C-layout type '{}'",
                        self.interner.resolve(s.name),
                        self.interner.resolve(*fname),
                        fty
                    ),
                    s.span,
                );
            }
        }
    }

    fn c_scalar_ok(ty: &Type) -> bool {
        matches!(
            ty,
            Type::I8
                | Type::I16
                | Type::I32
                | Type::I64
                | Type::U8
                | Type::U16
                | Type::U32
                | Type::U64
                | Type::F32
                | Type::F64
                | Type::Bool
        )
    }

    fn c_repr_field_ok(&self, ty: &Type, depth: usize) -> bool {
        if depth > 16 {
            return false;
        }
        match ty {
            Type::Ptr(_) | Type::MutPtr(_) => true,
            Type::Array { elem, .. } | Type::ParamArray { elem, .. } => {
                self.c_repr_field_ok(elem, depth + 1)
            }
            Type::Struct(sym) => self
                .structs
                .get(sym)
                .map(|d| d.is_repr_c)
                .unwrap_or(false),
            _ => Self::c_scalar_ok(ty),
        }
    }

    fn c_abi_type_ok(&self, ty: &Type, depth: usize) -> bool {
        if depth > 16 {
            return false;
        }
        match ty {
            Type::Ptr(_) | Type::MutPtr(_) => true,
            Type::Struct(sym) => self
                .structs
                .get(sym)
                .map(|d| d.is_repr_c)
                .unwrap_or(false),
            _ => Self::c_scalar_ok(ty),
        }
    }

    fn parse_align_attr(&mut self, attrs: &[Attr]) -> Option<u32> {
        let attr = attrs
            .iter()
            .find(|a| self.interner.resolve(a.name) == "align")?;
        if let Some(arg) = attr.args.first() {
            if let AttrVal::Int(n) = arg.value {
                if n == 16 || n == 32 {
                    return Some(n as u32);
                }
            }
        }
        self.error("E0403", "@align only supports 16 or 32", attr.span);
        None
    }

    fn parse_effect_attr(&mut self, attrs: &[Attr]) -> Option<EffectSet> {
        self.parse_effect_attr_named(attrs, "effect", "E0433")
    }

    fn parse_effect_attr_named(
        &mut self,
        attrs: &[Attr],
        attr_name: &'static str,
        err_code: &'static str,
    ) -> Option<EffectSet> {
        let attr = attrs
            .iter()
            .find(|a| self.interner.resolve(a.name) == attr_name)?;
        let mut set = EffectSet::NONE;
        for arg in &attr.args {
            match &arg.value {
                AttrVal::Ident(sym) => match self.interner.resolve(*sym) {
                    "none" => {}
                    "alloc" => set = set.union(EffectSet::ALLOC),
                    "stringop" => set = set.union(EffectSet::STRING_OP),
                    "exception" => set = set.union(EffectSet::EXCEPTION),
                    "io" => set = set.union(EffectSet::IO),
                    "blocking" => set = set.union(EffectSet::BLOCKING),
                    "syscall" => set = set.union(EffectSet::SYSCALL),
                    "lock" => set = set.union(EffectSet::LOCK),
                    other => {
                        self.error(err_code, format!("unknown effect name '{other}'"), arg.span);
                    }
                },
                _ => {
                    self.error(err_code, format!("invalid @{attr_name} argument"), arg.span);
                }
            }
        }
        Some(set)
    }

    /// Apply a `@pas_effect(...)` declaration: union it into the function's
    /// direct effects (so realtime callers are E0301-checked against it)
    /// and reject forbidden effects declared on @realtime functions.
    fn apply_pas_effect(&mut self, attrs: &[Attr], is_realtime: bool, span: Span) {
        if let Some(declared) = self.parse_effect_attr_named(attrs, "pas_effect", "E0450") {
            if is_realtime && declared.has_rt_forbidden() {
                self.error(
                    "E0450",
                    "@pas_effect declares realtime-forbidden effects on an @realtime function",
                    span,
                );
            }
            self.add_effect(declared);
        }
        if let Some(declared) = self.parse_effect_attr(attrs) {
            if is_realtime && declared.has_rt_forbidden() {
                self.error(
                    "E0301",
                    "@realtime function declares forbidden effect in @effect(...)",
                    span,
                );
            }
            self.add_effect(declared);
        }
    }

    fn parse_extern_attr(&self, attrs: &[Attr], fn_name: Sym) -> ExternInfo {
        let mut sym_name = self.interner.resolve(fn_name).to_string();
        let mut lib = None;
        let mut cc = "cdecl".to_string();
        if let Some(attr) = attrs
            .iter()
            .find(|a| self.interner.resolve(a.name) == "extern")
        {
            for arg in &attr.args {
                if let Some(lbl) = arg.label {
                    match self.interner.resolve(lbl) {
                        "name" => {
                            if let AttrVal::Str(s) = arg.value {
                                sym_name = self.interner.resolve(s).to_string();
                            }
                        }
                        "lib" => {
                            if let AttrVal::Str(s) = arg.value {
                                lib = Some(self.interner.resolve(s).to_string());
                            }
                        }
                        "cc" => {
                            if let AttrVal::Ident(s) = arg.value {
                                cc = self.interner.resolve(s).to_string();
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        ExternInfo { sym_name, lib, cc }
    }

    fn parse_export_attr(&self, attrs: &[Attr], fn_name: Sym) -> ExportInfo {
        let mut export_name = self.interner.resolve(fn_name).to_string();
        let mut cc = "cdecl".to_string();
        if let Some(attr) = attrs
            .iter()
            .find(|a| self.interner.resolve(a.name) == "export")
        {
            for arg in &attr.args {
                if let Some(lbl) = arg.label {
                    match self.interner.resolve(lbl) {
                        "name" => {
                            if let AttrVal::Str(s) = arg.value {
                                export_name = self.interner.resolve(s).to_string();
                            }
                        }
                        "cc" => {
                            if let AttrVal::Ident(s) = arg.value {
                                cc = self.interner.resolve(s).to_string();
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        ExportInfo { export_name, cc }
    }

    fn check_ext_method(&mut self, target_ty: &Type, m: &MethodDecl, body: &Block) {
        let sig = match self.ext_methods.get(&(target_ty.clone(), m.func.name)).cloned() {
            Some(s) => s,
            None => return,
        };
        let key = FnKey::ExtMethod(target_ty.clone(), m.func.name);
        self.current_fn = Some(key);
        self.current_ret = sig.ret.clone();
        self.current_struct = match target_ty {
            Type::Struct(s) => Some(*s),
            _ => None,
        };
        self.current_mutating = m.is_mutating;
        self.current_is_realtime = sig.is_realtime;
        self.apply_pas_effect(&m.func.attrs, sig.is_realtime, m.func.span);

        let mut scope = HashMap::new();
        for (p_name, p_pass, p_ty) in &sig.params {
            scope.insert(
                *p_name,
                VarInfo {
                    borrow_origin: None,
                            match_origin: None,
                    decl_id: 0,
                    ty: p_ty.clone(),
                    mutable: *p_pass == Passing::InOut,
                    is_loop_var: false,
                    initialized: true,
                },
            );
        }

        let mut scopes = vec![scope];
        let borrow_saved = self.borrow_enter(body);
        let always_returns = self.check_block(body, &mut scopes);
        self.borrow_exit(borrow_saved);

        if sig.ret != Type::Unit && sig.ret != Type::Error && !always_returns {
            self.error(
                "E0424",
                format!(
                    "not all control paths return a value in extension method '{}'",
                    self.interner.resolve(m.func.name)
                ),
                m.span,
            );
        }

        self.current_fn = None;
        self.current_struct = None;
        self.current_mutating = false;
        self.current_is_realtime = false;
    }

    fn resolve_struct_instance(
        &mut self,
        base: Sym,
        sdef: &StructDef,
        args: &[TypeExpr],
        span: Span,
    ) -> Type {
        let base_name = self.interner.resolve(base).to_string();
        if sdef.generic_order.is_empty() {
            if !args.is_empty() {
                self.error(
                    "E0452",
                    format!("struct '{base_name}' takes no generic arguments"),
                    span,
                );
            }
            return Type::Struct(base);
        }
        if args.len() != sdef.generic_order.len() {
            self.error(
                "E0452",
                format!(
                    "struct '{base_name}' expects {} generic arguments, found {}",
                    sdef.generic_order.len(),
                    args.len()
                ),
                span,
            );
            return Type::Error;
        }
        let mut type_args: Vec<Type> = Vec::new();
        let mut const_args: Vec<u32> = Vec::new();
        let mut const_repr: Vec<Type> = Vec::new();
        let mut has_symbolic = false;
        let mut type_idx = 0usize;
        for ((gp, is_const), arg_expr) in
            sdef.generic_order.iter().zip(args.iter())
        {
            if *is_const {
                match arg_expr {
                    TypeExpr::ConstArg { value, .. }
                        if *value >= 1 && *value <= u32::MAX as u128 =>
                    {
                        let v = *value as u32;
                        const_args.push(v);
                        const_repr.push(Type::ConstValue(v));
                    }
                    TypeExpr::Named { path, .. }
                        if path.len() == 1
                            && self.current_const_params.contains(&path[0]) =>
                    {
                        has_symbolic = true;
                        const_args.push(0);
                        const_repr.push(Type::GenericParam {
                            name: path[0],
                            constraint: None,
                        });
                    }
                    _ => {
                        self.error(
                            "E0452",
                            format!(
                                "const generic arguments of '{base_name}' must be positive integer literals"
                            ),
                            arg_expr.span(),
                        );
                        return Type::Error;
                    }
                }
            } else {
                let t = self.resolve_type(arg_expr);
                if t == Type::Error {
                    return Type::Error;
                }
                if matches!(t, Type::ConstValue(_)) {
                    self.error(
                        "E0452",
                        "type generic argument must be a type, not an integer literal",
                        arg_expr.span(),
                    );
                    return Type::Error;
                }
                if t.contains_generic() {
                    has_symbolic = true;
                } else if let Some(c) =
                    sdef.type_param_constraints.get(type_idx).copied().flatten()
                {
                    if !self.satisfies_constraint(&t, Some(c)) {
                        self.error(
                            "E0419",
                            format!("type '{t}' does not satisfy generic constraint"),
                            arg_expr.span(),
                        );
                        return Type::Error;
                    }
                }
                type_args.push(t);
                type_idx += 1;
            }
            let _ = gp;
        }
        if has_symbolic {
            let type_map: HashMap<Sym, Type> = sdef
                .type_params
                .iter()
                .cloned()
                .zip(type_args.iter().cloned())
                .collect();
            let fields: Vec<(Sym, Type)> = sdef
                .fields
                .iter()
                .map(|(n, t)| (*n, t.substitute(&type_map)))
                .collect();
            return Type::StructParam {
                base,
                type_args,
                params: const_repr,
                const_params: sdef.const_params.clone(),
                fields,
            };
        }
        self.instantiate_struct_mono(base, type_args, const_args)
    }

    fn instantiate_struct_mono(
        &mut self,
        base: Sym,
        type_args: Vec<Type>,
        vals: Vec<u32>,
    ) -> Type {
        let key = StructMonoKey {
            base,
            type_args: type_args.clone(),
            const_args: vals.clone(),
        };
        if let Some(&idx) = self.struct_mono_map.get(&key) {
            let def = &self.struct_mono_defs[idx];
            return Type::StructMono {
                base: def.base,
                type_args: def.type_args.clone(),
                args: def.args.clone(),
                fields: def.fields.clone(),
            };
        }
        let sdef = self.structs.get(&base).cloned();
        let (template_fields, type_params, const_params) = match sdef {
            Some(d) => (d.fields.clone(), d.type_params.clone(), d.const_params.clone()),
            None => (Vec::new(), Vec::new(), Vec::new()),
        };
        let tmap: HashMap<Sym, Type> = type_params
            .iter()
            .cloned()
            .zip(type_args.iter().cloned())
            .collect();
        let cmap: HashMap<Sym, u32> = const_params
            .iter()
            .cloned()
            .zip(vals.iter().cloned())
            .collect();
        let fields: Vec<(Sym, Type)> = template_fields
            .iter()
            .map(|(n, t)| {
                (*n, t.substitute(&tmap).substitute_consts(&cmap))
            })
            .collect();
        let pascal_name = mono_struct_pascal_name(
            self.interner.resolve(base),
            &type_args,
            &vals,
            self.interner,
        );
        let idx = self.struct_mono_defs.len();
        self.struct_mono_defs.push(StructMonoDef {
            pascal_name,
            base,
            type_args: type_args.clone(),
            args: vals.clone(),
            fields: fields.clone(),
        });
        self.struct_mono_map.insert(key, idx);
        Type::StructMono {
            base,
            type_args,
            args: vals,
            fields,
        }
    }

    fn eval_const_len(&self, expr: &Expr) -> Option<u32> {
        match expr {
            Expr::Int { value, .. } => u32::try_from(*value).ok(),
            _ => None,
        }
    }

    fn satisfies_constraint(&self, ty: &Type, constraint: Option<Sym>) -> bool {
        let Some(csym) = constraint else {
            return true;
        };
        match self.interner.resolve(csym) {
            "Any" => true,
            "Numeric" => ty.is_numeric(),
            "Integer" => ty.is_int(),
            "SignedInt" => ty.is_signed_int(),
            "UnsignedInt" => ty.is_unsigned_int(),
            "Float" => ty.is_float(),
            "Send" => self.type_is_send(ty),
            "Sync" => self.type_is_sync(ty),
            _ => match ty {
                Type::Struct(ssym) | Type::StructMono { base: ssym, .. } => self
                    .structs
                    .get(ssym)
                    .map(|s| s.ifaces.contains(&csym))
                    .unwrap_or(false),
                _ => false,
            },
        }
    }

    /// Static `Send` capability: values of this type may be transferred across
    /// threads. Primitives/function pointers are Send; `String` is Send-only;
    /// structs/enums opt in explicitly via `@send` (generic arguments must
    /// themselves be Send). Raw/shared views, `Arena`, dyn interfaces and the
    /// dynamic-array runtime are not Send.
    fn type_is_send(&self, ty: &Type) -> bool {
        self.type_has_thread_trait(ty, true)
    }

    /// Static `Sync` capability: values of this type may be shared across
    /// threads (with internal synchronization for mutable state). Primitives
    /// and pure function pointers are Sync; `String`, arrays/views, `Arena`,
    /// dyn interfaces and `[T]` are not. Structs opt in via `@sync`.
    fn type_is_sync(&self, ty: &Type) -> bool {
        self.type_has_thread_trait(ty, false)
    }

    /// True for structs explicitly marked `@sync` (with generic arguments that
    /// are themselves Sync). Those types promise internal synchronization, so
    /// `@shared` globals of that type may be used directly from `@realtime`.
    fn type_is_sync_struct(&self, ty: &Type) -> bool {
        match ty {
            Type::Struct(sym) => self
                .structs
                .get(sym)
                .map(|d| d.is_sync)
                .unwrap_or(false),
            Type::StructMono { base, type_args, .. }
            | Type::StructParam { base, type_args, .. } => self
                .structs
                .get(base)
                .map(|d| d.is_sync && type_args.iter().all(|t| self.type_is_sync(t)))
                .unwrap_or(false),
            _ => false,
        }
    }

    fn global_shared_sync_struct(&self, root: Sym) -> bool {
        self.global_shared.contains(&root)
            && self
                .global_types
                .get(&root)
                .map(|t| self.type_is_sync_struct(t))
                .unwrap_or(false)
    }

    fn type_has_thread_trait(&self, ty: &Type, send: bool) -> bool {
        match ty {
            Type::Error
            | Type::Unit
            | Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::F32
            | Type::F64
            | Type::Bool
            | Type::IntLiteral
            | Type::FloatLiteral
            | Type::FuncPtr { .. } => true,
            // FPC AnsiString refcounts are atomic; ownership transfer is Send,
            // but shared mutation/viewing across threads is not Sync.
            Type::String => send,
            Type::Array { elem, .. } | Type::ParamArray { elem, .. } => {
                self.type_has_thread_trait(elem, send)
            }
            Type::Optional(inner) => self.type_has_thread_trait(inner, send),
            Type::Result { ok, err } => {
                self.type_has_thread_trait(ok, send)
                    && self.type_has_thread_trait(err, send)
            }
            Type::Struct(sym) => self
                .structs
                .get(sym)
                .map(|d| if send { d.is_send } else { d.is_sync })
                .unwrap_or(false),
            Type::StructMono { base, type_args, .. }
            | Type::StructParam { base, type_args, .. } => {
                let marked = self
                    .structs
                    .get(base)
                    .map(|d| if send { d.is_send } else { d.is_sync })
                    .unwrap_or(false);
                marked && type_args.iter().all(|t| self.type_has_thread_trait(t, send))
            }
            Type::Enum(sym) => self
                .enums
                .get(sym)
                .map(|d| {
                    d.cases.iter().all(|(_, payload)| {
                        payload
                            .iter()
                            .all(|t| self.type_has_thread_trait(t, send))
                    })
                })
                .unwrap_or(false),
            Type::GenericParam { constraint, .. } => match constraint {
                Some(c) => match self.interner.resolve(*c) {
                    "Send" => send,
                    "Sync" => !send,
                    "Numeric" | "Integer" | "SignedInt" | "UnsignedInt" | "Float" => true,
                    _ => false,
                },
                None => false,
            },
            // Non-owning views, raw pointers, single-thread arena, dynamic
            // interfaces and dynamic arrays are intentionally conservative.
            Type::Span(_)
            | Type::Ptr(_)
            | Type::MutPtr(_)
            | Type::Arena
            | Type::DynInterface(_)
            | Type::DynArray(_)
            | Type::ConstValue(_) => false,
        }
    }

    fn check_func_body(
        &mut self,
        fid: FuncId,
        body: &Block,
        mono_args: Option<Vec<Type>>,
    ) {
        let sig = self.func_sigs[fid].clone();
        let saved_fn = self.current_fn.clone();
        let saved_ret = self.current_ret.clone();
        let saved_struct = self.current_struct;
        let saved_mut = self.current_mutating;
        let saved_rt = self.current_is_realtime;
        let saved_genv = self.current_generic_env.clone();
        let saved_subst = self.current_type_subst.clone();
        let saved_cparams = self.current_const_params.clone();
        let saved_csubst = self.current_const_subst.clone();

        self.current_generic_env.clear();
        self.current_type_subst.clear();
        self.current_const_subst.clear();
        self.current_const_params = sig.const_generics.iter().map(|(n, _)| *n).collect();
        let key = if let Some(ref args) = mono_args {
            for (gname, concrete) in sig.gen_order.iter().zip(args.iter()) {
                match concrete {
                    Type::ConstValue(v) => {
                        self.current_const_subst.insert(*gname, *v);
                    }
                    other => {
                        self.current_type_subst.insert(*gname, other.clone());
                    }
                }
            }
            FnKey::Mono(fid, args.clone())
        } else {
            for &(gname, gcon) in &sig.generics {
                self.current_generic_env.insert(gname, gcon);
            }
            FnKey::Free(fid)
        };

        let ret_ty = sig
            .ret
            .substitute(&self.current_type_subst)
            .substitute_consts(&self.current_const_subst);
        self.current_fn = Some(key.clone());
        self.current_ret = ret_ty.clone();
        self.current_struct = None;
        self.current_mutating = false;
        self.current_is_realtime = sig.is_realtime;

        if ret_ty == Type::String {
            self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
        }

        let mut scope = HashMap::new();
        let mut seen_lower: HashSet<String> = HashSet::new();
        for (p_name, p_pass, p_ty) in &sig.params {
            let pt = p_ty
                .substitute(&self.current_type_subst)
                .substitute_consts(&self.current_const_subst);
            if pt == Type::String {
                self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
            }
            let s = self.interner.resolve(*p_name);
            let lower = s.to_ascii_lowercase();
            if mono_args.is_none() && !seen_lower.insert(lower) {
                self.error(
                    "E0415",
                    format!("parameter '{s}' collides case-insensitively"),
                    sig.span,
                );
            }
            scope.insert(
                *p_name,
                VarInfo {
                    borrow_origin: None,
                            match_origin: None,
                    decl_id: 0,
                    ty: pt,
                    mutable: *p_pass == Passing::InOut,
                    is_loop_var: false,
                    initialized: true,
                },
            );
        }

        let mut scopes = vec![scope];
        let borrow_saved = self.borrow_enter(body);
        let always_returns = self.check_block(body, &mut scopes);
        self.borrow_exit(borrow_saved);

        if mono_args.is_none() && ret_ty != Type::Unit && ret_ty != Type::Error && !always_returns {
            self.error(
                "E0424",
                format!(
                    "not all control paths return a value in function '{}'",
                    self.interner.resolve(sig.name)
                ),
                sig.span,
            );
        }

        self.current_fn = saved_fn;
        self.current_ret = saved_ret;
        self.current_struct = saved_struct;
        self.current_mutating = saved_mut;
        self.current_is_realtime = saved_rt;
        self.current_generic_env = saved_genv;
        self.current_type_subst = saved_subst;
        self.current_const_params = saved_cparams;
        self.current_const_subst = saved_csubst;
    }

    fn check_method(&mut self, struct_sym: Sym, m: &MethodDecl, body: &Block) {
        let sig = match self
            .structs
            .get(&struct_sym)
            .and_then(|s| s.methods.get(&m.func.name))
            .cloned()
        {
            Some(s) => s,
            None => return,
        };
        let key = FnKey::Method(struct_sym, m.func.name);
        self.check_method_impl(
            struct_sym,
            m,
            body,
            key,
            sig.params.clone(),
            sig.ret.clone(),
            HashMap::new(),
            HashMap::new(),
        );
    }

    fn check_method_impl(
        &mut self,
        struct_sym: Sym,
        m: &MethodDecl,
        body: &Block,
        key: FnKey,
        params: Vec<(Sym, Passing, Type)>,
        ret: Type,
        const_subst: HashMap<Sym, u32>,
        type_subst: HashMap<Sym, Type>,
    ) {
        let is_realtime = self
            .structs
            .get(&struct_sym)
            .and_then(|s| s.methods.get(&m.func.name))
            .map(|s| s.is_realtime)
            .unwrap_or(false);
        let saved_fn = self.current_fn.clone();
        let saved_ret = self.current_ret.clone();
        let saved_struct = self.current_struct;
        let saved_mut = self.current_mutating;
        let saved_rt = self.current_is_realtime;
        let saved_cparams = self.current_const_params.clone();
        let saved_csubst = self.current_const_subst.clone();
        let saved_tsubst = self.current_type_subst.clone();

        self.current_const_params = self
            .structs
            .get(&struct_sym)
            .map(|d| d.const_params.clone())
            .unwrap_or_default();
        self.current_const_subst = const_subst;
        self.current_type_subst = type_subst;
        self.current_fn = Some(key);
        self.current_ret = ret.clone();
        self.current_struct = Some(struct_sym);
        self.current_mutating = m.is_mutating;
        self.current_is_realtime = is_realtime;
        self.apply_pas_effect(&m.func.attrs, is_realtime, m.func.span);

        if ret == Type::String {
            self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
        }

        let mut scope = HashMap::new();
        for (p_name, p_pass, p_ty) in &params {
            if *p_ty == Type::String {
                self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
            }
            scope.insert(
                *p_name,
                VarInfo {
                    borrow_origin: None,
                            match_origin: None,
                    decl_id: 0,
                    ty: p_ty.clone(),
                    mutable: *p_pass == Passing::InOut,
                    is_loop_var: false,
                    initialized: true,
                },
            );
        }

        let mut scopes = vec![scope];
        let borrow_saved = self.borrow_enter(body);
        let always_returns = self.check_block(body, &mut scopes);
        self.borrow_exit(borrow_saved);

        if ret != Type::Unit && ret != Type::Error && !always_returns {
            self.error(
                "E0424",
                format!(
                    "not all control paths return a value in method '{}'",
                    self.interner.resolve(m.func.name)
                ),
                m.span,
            );
        }

        self.current_fn = saved_fn;
        self.current_ret = saved_ret;
        self.current_struct = saved_struct;
        self.current_mutating = saved_mut;
        self.current_is_realtime = saved_rt;
        self.current_const_params = saved_cparams;
        self.current_const_subst = saved_csubst;
        self.current_type_subst = saved_tsubst;
    }

    fn resolve_method_generic_args(
        &mut self,
        msig: &MethodSig,
        explicit_exprs: &[TypeExpr],
        args: &[Arg],
        scopes: &[HashMap<Sym, VarInfo>],
        span: Span,
        recv_tmap: &HashMap<Sym, Type>,
        recv_cmap: &HashMap<Sym, u32>,
    ) -> Option<Vec<Type>> {
        let explicit: Vec<Type> = explicit_exprs
            .iter()
            .map(|e| self.resolve_type(e))
            .collect();
        if msig.gen_order.is_empty() {
            if !explicit.is_empty() {
                self.error(
                    "E0452",
                    "method takes no generic arguments",
                    span,
                );
                return None;
            }
            return Some(Vec::new());
        }
        let const_names: HashSet<Sym> =
            msig.const_generics.iter().map(|(n, _)| *n).collect();
        let check_constraints = |this: &mut Self,
                                 resolved: &[Type]|
         -> bool {
            let mut ok = true;
            for (gname, val) in msig.gen_order.iter().zip(resolved.iter()) {
                if const_names.contains(gname) {
                    continue;
                }
                if let Some((_, con)) = msig.generics.iter().find(|(n, _)| n == gname) {
                    if !val.contains_generic()
                        && *val != Type::Error
                        && !this.satisfies_constraint(val, *con)
                    {
                        this.error(
                            "E0419",
                            format!("type '{val}' does not satisfy generic constraint"),
                            span,
                        );
                        ok = false;
                    }
                }
            }
            ok
        };
        if !explicit.is_empty() {
            if explicit.len() != msig.gen_order.len() {
                self.error(
                    "E0452",
                    format!(
                        "method expects {} generic arguments, found {}",
                        msig.gen_order.len(),
                        explicit.len()
                    ),
                    span,
                );
                return None;
            }
            let mut resolved = Vec::new();
            let mut bad = false;
            for (gname, gt) in msig.gen_order.iter().zip(explicit.iter()) {
                if const_names.contains(gname) {
                    match gt {
                        Type::ConstValue(v) if *v >= 1 => {
                            resolved.push(Type::ConstValue(*v));
                        }
                        _ => {
                            self.error(
                                "E0452",
                                "const generic argument must be a positive integer literal",
                                span,
                            );
                            bad = true;
                        }
                    }
                } else if matches!(gt, Type::ConstValue(_)) {
                    self.error(
                        "E0452",
                        "type generic argument must be a type, not an integer literal",
                        span,
                    );
                    bad = true;
                } else {
                    resolved.push(gt.clone());
                }
            }
            if bad || !check_constraints(self, &resolved) {
                return None;
            }
            return Some(resolved);
        }
        if !msig.const_generics.is_empty() {
            self.error(
                "E0452",
                format!(
                    "call to method '{}' requires explicit const generic arguments",
                    self.interner.resolve(msig.name)
                ),
                span,
            );
            return None;
        }
        if msig.generics.is_empty() {
            return Some(Vec::new());
        }
        let arg_tys: Vec<Type> = args
            .iter()
            .map(|a| match &a.value {
                Expr::Unary {
                    op: UnOp::Addr,
                    operand,
                    ..
                } => self.infer_expr(operand, scopes),
                e => self.infer_expr(e, scopes),
            })
            .collect();
        let mut subst: HashMap<Sym, Type> = HashMap::new();
        let mut ok = arg_tys.len() == msig.params.len();
        if ok {
            for (at, (_, _, pt)) in arg_tys.iter().zip(msig.params.iter()) {
                let pt2 = pt.substitute(recv_tmap).substitute_consts(recv_cmap);
                if !Self::unify_param(&pt2, at, &mut subst) {
                    ok = false;
                    break;
                }
            }
        }
        if !ok || !msig.generics.iter().all(|(n, _)| subst.contains_key(n)) {
            self.error(
                "E0403",
                format!(
                    "could not infer generic arguments for method '{}'",
                    self.interner.resolve(msig.name)
                ),
                span,
            );
            return None;
        }
        let resolved: Vec<Type> = msig
            .gen_order
            .iter()
            .map(|n| subst[n].clone())
            .collect();
        if !check_constraints(self, &resolved) {
            return None;
        }
        Some(resolved)
    }

    /// Monomorphize a generic struct method: substitute struct and method
    /// generic arguments, register the instance, and check its body once.
    /// Returns (pascal method name, substituted params, substituted ret).
    fn instantiate_mono_method(
        &mut self,
        base: Sym,
        method: Sym,
        receiver_type_args: Vec<Type>,
        receiver_const_args: Vec<u32>,
        method_args: Vec<Type>,
    ) -> (String, Vec<(Sym, Passing, Type)>, Type) {
        let mapkey = MonoMethodKey {
            base,
            method,
            type_args: receiver_type_args.clone(),
            const_args: receiver_const_args.clone(),
            method_args: method_args.clone(),
        };
        if let Some(&idx) = self.mono_method_map.get(&mapkey) {
            let inst = &self.mono_method_instances[idx];
            return (
                inst.pascal_method.clone(),
                inst.params.clone(),
                inst.ret.clone(),
            );
        }
        let sdef = self.structs.get(&base).cloned();
        let tmpl = match sdef
            .as_ref()
            .and_then(|s| s.methods.get(&method))
            .cloned()
        {
            Some(t) => t,
            None => return (String::new(), Vec::new(), Type::Error),
        };
        let (type_params, const_params) = match sdef {
            Some(d) => (d.type_params.clone(), d.const_params.clone()),
            None => (Vec::new(), Vec::new()),
        };
        let mut tmap: HashMap<Sym, Type> = type_params
            .iter()
            .cloned()
            .zip(receiver_type_args.iter().cloned())
            .collect();
        let mut cmap: HashMap<Sym, u32> = const_params
            .iter()
            .cloned()
            .zip(receiver_const_args.iter().cloned())
            .collect();
        let method_const_names: HashSet<Sym> =
            tmpl.const_generics.iter().map(|(n, _)| *n).collect();
        for (gname, garg) in tmpl.gen_order.iter().zip(method_args.iter()) {
            if method_const_names.contains(gname) {
                if let Type::ConstValue(v) = garg {
                    cmap.insert(*gname, *v);
                }
            } else {
                tmap.insert(*gname, garg.clone());
            }
        }
        let iparams: Vec<(Sym, Passing, Type)> = tmpl
            .params
            .iter()
            .map(|(n, p, t)| {
                (
                    *n,
                    *p,
                    t.substitute(&tmap).substitute_consts(&cmap),
                )
            })
            .collect();
        let iret = tmpl.ret.substitute(&tmap).substitute_consts(&cmap);
        let struct_has_generics = !type_params.is_empty() || !const_params.is_empty();
        if struct_has_generics {
            self.instantiate_struct_mono(
                base,
                receiver_type_args.clone(),
                receiver_const_args.clone(),
            );
        }
        let pascal_type = if struct_has_generics {
            mono_struct_pascal_name(
                self.interner.resolve(base),
                &receiver_type_args,
                &receiver_const_args,
                self.interner,
            )
        } else {
            format!("T{}", self.interner.resolve(base))
        };
        let base_mname = mangle_pascal_ident(self.interner.resolve(method));
        let pascal_method = if method_args.is_empty() {
            base_mname
        } else {
            format!(
                "{base_mname}__g{}",
                method_args
                    .iter()
                    .map(|t| t.mangle_code(self.interner))
                    .collect::<Vec<_>>()
                    .join("_")
            )
        };
        let key = FnKey::MonoMethod(mapkey.clone());
        let idx = self.mono_method_instances.len();
        self.mono_method_instances.push(MonoMethodInstance {
            base,
            method,
            type_args: receiver_type_args.clone(),
            const_args: receiver_const_args.clone(),
            method_args: method_args.clone(),
            pascal_method: pascal_method.clone(),
            pascal_type,
            params: iparams.clone(),
            ret: iret.clone(),
            is_mutating: tmpl.is_mutating,
            is_realtime: tmpl.is_realtime,
            is_inline: tmpl.is_inline,
        });
        self.mono_method_map.insert(mapkey, idx);
        if let Some(&sp) = self.fn_spans.get(&FnKey::Method(base, method)) {
            self.fn_spans.insert(key.clone(), sp);
        }
        if tmpl.is_realtime {
            self.rt_funcs.insert(key.clone());
        }
        if let Some(m) = self.method_decls.get(&(base, method)).cloned() {
            if let Some(body) = &m.func.body {
                let body = body.clone();
                self.check_method_impl(
                    base,
                    &m,
                    &body,
                    key,
                    iparams.clone(),
                    iret.clone(),
                    cmap,
                    tmap,
                );
            }
        }
        (pascal_method, iparams, iret)
    }

    fn check_block(&mut self, blk: &Block, scopes: &mut Vec<HashMap<Sym, VarInfo>>) -> bool {
        scopes.push(HashMap::new());
        self.defer_block_ends.push(blk.span.hi);
        let mut returns = false;
        for stmt in &blk.stmts {
            if self.check_stmt(stmt, scopes) {
                returns = true;
            }
        }
        self.defer_block_ends.pop();
        self.check_dyn_scope_exit(blk.span, scopes);
        scopes.pop();
        returns
    }

    fn lookup_var<'b>(
        &self,
        name: Sym,
        scopes: &'b [HashMap<Sym, VarInfo>],
    ) -> Option<&'b VarInfo> {
        for sc in scopes.iter().rev() {
            if let Some(info) = sc.get(&name) {
                return Some(info);
            }
        }
        None
    }

    fn lookup_var_mut<'b>(
        &self,
        name: Sym,
        scopes: &'b mut [HashMap<Sym, VarInfo>],
    ) -> Option<&'b mut VarInfo> {
        for sc in scopes.iter_mut().rev() {
            if let Some(info) = sc.get_mut(&name) {
                return Some(info);
            }
        }
        None
    }

    fn lookup_self_field(&self, name: Sym) -> Option<Type> {
        let st = self.current_struct?;
        let def = self.structs.get(&st)?;
        def.fields
            .iter()
            .find(|(fn_, _)| *fn_ == name)
            .map(|(_, t)| {
                t.substitute(&self.current_type_subst)
                    .substitute_consts(&self.current_const_subst)
            })
    }

    // --- Borrow / span-invalidation analysis (Stage 1, E0445) ---
    // A Span<T> (or String.c_str() Ptr) borrows its backing store ([T], String,
    // Arena). Mutating that backing store while the borrow is still live is a
    // static error (E0445) instead of UB. Liveness = until the borrow's last
    // textual use in the enclosing function (plus loop-carried uses).

    fn next_decl_id(&mut self) -> u32 {
        self.decl_counter += 1;
        self.decl_counter
    }

    fn borrow_enter(
        &mut self,
        blk: &Block,
    ) -> (HashMap<Sym, u32>, HashMap<Sym, Vec<(u32, u32)>>) {
        let saved = (
            std::mem::take(&mut self.borrow_last_use),
            std::mem::take(&mut self.borrow_loop_uses),
        );
        self.prescan_block(blk);
        saved
    }

    fn borrow_exit(
        &mut self,
        saved: (HashMap<Sym, u32>, HashMap<Sym, Vec<(u32, u32)>>),
    ) {
        self.borrow_last_use = saved.0;
        self.borrow_loop_uses = saved.1;
    }

    fn prescan_block(&mut self, blk: &Block) {
        for stmt in &blk.stmts {
            self.prescan_stmt(stmt);
        }
    }

    fn prescan_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::While { body, .. } | Stmt::For { body, .. } => {
                let mut uses: HashSet<Sym> = HashSet::new();
                let mut found: Vec<(Sym, u32)> = Vec::new();
                collect_ident_uses_block(body, &mut found);
                for (sym, _) in &found {
                    uses.insert(*sym);
                }
                for sym in uses {
                    self.borrow_loop_uses
                        .entry(sym)
                        .or_default()
                        .push((body.span.lo, body.span.hi));
                }
                self.prescan_block(body);
            }
            Stmt::If {
                cond,
                then_blk,
                else_blk,
                ..
            } => {
                self.prescan_expr(cond);
                self.prescan_block(then_blk);
                if let Some(eb) = else_blk {
                    self.prescan_stmt(eb);
                }
            }
            Stmt::Let { init, .. } | Stmt::Var { init, .. } => {
                if let Some(e) = init {
                    self.prescan_expr(e);
                }
            }
            Stmt::Assign { lhs, rhs, .. } => {
                self.prescan_expr(lhs);
                self.prescan_expr(rhs);
            }
            Stmt::Expr { expr, .. } => self.prescan_expr(expr),
            Stmt::Match {
                scrutinee, arms, ..
            } => {
                self.prescan_expr(scrutinee);
                for arm in arms {
                    self.prescan_block(&arm.body);
                }
            }
            Stmt::Return { value, .. } => {
                if let Some(e) = value {
                    self.prescan_expr(e);
                }
            }
            Stmt::Block(b) | Stmt::Unsafe { body: b, .. } => self.prescan_block(b),
            Stmt::Defer { expr, .. } => self.prescan_expr(expr),
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Pas { .. } | Stmt::Error(_) => {}
        }
    }

    fn prescan_expr(&mut self, expr: &Expr) {
        let mut found: Vec<(Sym, u32)> = Vec::new();
        collect_ident_uses_expr(expr, &mut found);
        for (sym, lo) in found {
            let e = self.borrow_last_use.entry(sym).or_insert(0);
            if lo > *e {
                *e = lo;
            }
        }
    }

    /// Root variable (and its decl id; 0 = global/self-field) of an lvalue chain.
    fn root_and_decl(
        &self,
        expr: &Expr,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Option<(Sym, u32)> {
        match expr {
            Expr::Ident { name, .. } => {
                if let Some(info) = self.lookup_var(*name, scopes) {
                    Some((*name, info.decl_id))
                } else {
                    // global var/const or bare self field inside a method
                    Some((*name, 0))
                }
            }
            Expr::Member { base, .. } | Expr::Index { base, .. } => {
                self.root_and_decl(base, scopes)
            }
            Expr::Cast { expr, .. } => self.root_and_decl(expr, scopes),
            Expr::Unary {
                op: UnOp::Addr,
                operand,
                ..
            } => self.root_and_decl(operand, scopes),
            _ => None,
        }
    }

    /// Backing store borrowed by the value of `expr`, if it is a span/pointer
    /// derived from a tracked backing store.
    fn expr_borrow_origin(
        &self,
        expr: &Expr,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Option<(Sym, u32)> {
        match expr {
            Expr::Ident { name, .. } => self
                .lookup_var(*name, scopes)
                .and_then(|info| info.borrow_origin.or(info.match_origin)),
            Expr::Index { base, index, .. } => {
                if matches!(index.as_ref(), Expr::Range { .. }) {
                    self.expr_borrow_origin(base, scopes)
                } else {
                    None
                }
            }
            Expr::Cast { expr, .. } => self.expr_borrow_origin(expr, scopes),
            Expr::Call { callee, .. } => {
                if let Expr::Member { base, name, .. } = callee.as_ref() {
                    match self.interner.resolve(*name) {
                        "span" | "bytes" | "c_str" | "alloc" => {
                            self.span_base_origin(base, scopes)
                        }
                        "ptr" => self.expr_borrow_origin(base, scopes),
                        _ => None,
                    }
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Backing origin for a `.span()`/`.bytes()`/`.c_str()`/`.alloc()` receiver.
    /// A zero-copy match payload binding aliases its scrutinee, so redirect
    /// through `match_origin` instead of treating the binding as a new root.
    fn span_base_origin(
        &self,
        base: &Expr,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Option<(Sym, u32)> {
        let (root, decl) = self.root_and_decl(base, scopes)?;
        if let Some(info) = self.lookup_var(root, scopes) {
            if let Some(mo) = info.match_origin {
                return Some(mo);
            }
        }
        Some((root, decl))
    }

    fn borrow_is_live(&self, sym: &Sym, span: Span) -> bool {
        let last_use = self.borrow_last_use.get(sym).copied().unwrap_or(0);
        let in_loop_use = self
            .borrow_loop_uses
            .get(sym)
            .map(|ranges| {
                ranges
                    .iter()
                    .any(|(lo, hi)| span.lo >= *lo && span.lo <= *hi)
            })
            .unwrap_or(false);
        if self.defer_depth > 0 {
            // defer runs at enclosing-block exit: a borrow used only
            // inside that block is dead by then; a loop-carried use
            // in the same iteration still dangles on the next pass.
            let block_end = self.defer_block_ends.last().copied().unwrap_or(u32::MAX);
            in_loop_use || last_use > block_end
        } else {
            span.lo < last_use || in_loop_use
        }
    }

    /// Is `root` a global variable/const (not a local, not a self field)?
    fn is_global_root(
        &self,
        root: Sym,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> bool {
        self.lookup_var(root, scopes).is_none()
            && self.lookup_self_field(root).is_none()
            && self.global_types.contains_key(&root)
    }

    fn note_global_mut(&mut self, root: Sym) {
        if let Some(k) = self.current_fn.clone() {
            self.fn_direct_global_muts.entry(k).or_default().insert(root);
        }
    }

    fn note_receiver_mut(&mut self, base: &Expr, scopes: &[HashMap<Sym, VarInfo>]) {
        if let Some((root, decl)) = self.root_and_decl(base, scopes) {
            if decl == 0 && self.is_global_root(root, scopes) {
                self.check_global_write(root, base.span());
            }
        }
    }

    /// Enforce the global-access model. In `@realtime`:
    /// - `@thread_local` globals may be read/written directly (single-thread state);
    /// - `@shared` globals may not be written (or directly read) — pass `&g` to
    ///   an atomic helper instead;
    /// - unannotated mutable globals are rejected (E0453) so ownership is explicit.
    /// Outside `@realtime` any mutable global write is allowed; the mutation is
    /// recorded for cross-function borrow analysis.
    fn check_global_write(&mut self, root: Sym, span: Span) {
        if !self.global_mut.get(&root).copied().unwrap_or(false) {
            return;
        }
        if self.current_is_realtime {
            if self.global_shared.contains(&root) {
                if self.global_shared_sync_struct(root) {
                    return;
                }
                self.error(
                    "E0453",
                    format!(
                        "@realtime function writes @shared global '{}' directly; use atomic_* helpers with '&'",
                        self.interner.resolve(root)
                    ),
                    span,
                );
            } else if !self.global_thread_local.contains(&root) {
                self.error(
                    "E0453",
                    format!(
                        "@realtime function writes global '{}' without an ownership annotation; add @thread_local (single-thread state) or @shared (atomic helpers only)",
                        self.interner.resolve(root)
                    ),
                    span,
                );
            }
        }
        self.note_global_mut(root);
    }

    fn live_global_borrows(
        &self,
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Vec<(Sym, Sym)> {
        let mut out = Vec::new();
        for sc in scopes.iter() {
            for (sym, info) in sc.iter() {
                if let Some((root, decl)) = info.borrow_origin {
                    if decl == 0
                        && self.is_global_root(root, scopes)
                        && self.borrow_is_live(sym, span)
                    {
                        out.push((root, *sym));
                    }
                }
            }
        }
        out
    }

    /// Record a call for cross-function borrow verification, then add the
    /// callee edge. Live global borrows are snapshotted in caller context.
    fn note_call(&mut self, callee: FnKey, span: Span, scopes: &[HashMap<Sym, VarInfo>]) {
        self.add_callee(callee.clone());
        let live = self.live_global_borrows(span, scopes);
        if !live.is_empty() {
            self.borrow_call_sites.push(BorrowCallSite {
                callee: Some(callee),
                span,
                live,
            });
        }
    }

    fn note_unknown_call(&mut self, span: Span, scopes: &[HashMap<Sym, VarInfo>]) {
        let live = self.live_global_borrows(span, scopes);
        if !live.is_empty() {
            self.borrow_call_sites.push(BorrowCallSite {
                callee: None,
                span,
                live,
            });
        }
    }

    /// Error E0448 if mutating the match scrutinee at `span` would change
    /// a still-live zero-copy `let` binding's observed payload.
    fn check_match_mutation(
        &mut self,
        backing: Option<(Sym, u32)>,
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        let Some((root, decl)) = backing else { return };
        let mut live_name: Option<Sym> = None;
        for sc in scopes.iter() {
            for (sym, info) in sc.iter() {
                if info.match_origin != Some((root, decl)) {
                    continue;
                }
                if self.borrow_is_live(sym, span) {
                    live_name = Some(*sym);
                    break;
                }
            }
            if live_name.is_some() {
                break;
            }
        }
        if let Some(sym) = live_name {
            self.error(
                "E0448",
                format!(
                    "mutating match scrutinee '{}' while its zero-copy binding '{}' is still live",
                    self.interner.resolve(root),
                    self.interner.resolve(sym)
                ),
                span,
            );
        }
    }

    /// Error E0450 if an @realtime `@pas` block contains a forbidden
    /// Pascal token (heap allocation, blocking lock/sleep, console IO).
    /// Token-based scan of the raw block text; renaming a local to avoid
    /// a token is the intended workaround for false positives.
    fn check_pas_realtime_tokens(&mut self, code: &Sym, span: Span) {
        const FORBIDDEN: &[&str] = &[
            "getmem",
            "allocmem",
            "reallocmem",
            "freemem",
            "writeln",
            "readln",
            "sleep",
            "entercriticalsection",
            "leavecriticalsection",
            "synchronize",
            "waitfor",
            "halt",
        ];
        let text = self.interner.resolve(*code).to_ascii_lowercase();
        for tok in text
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|t| !t.is_empty())
        {
            if FORBIDDEN.contains(&tok) {
                self.error(
                    "E0450",
                    format!(
                        "@pas block in @realtime function contains forbidden token '{tok}' (allocation, blocking, or IO inside @pas is not realtime-safe)"
                    ),
                    span,
                );
                return;
            }
        }
    }

    /// Track global variables written by a raw `@pas` block. Inside
    /// `@realtime` this is an error (E0450: the effect system trusts `@pas`
    /// only for declared effects, not for global mutation); elsewhere it
    /// warns (W0451) and records the mutation for cross-function borrow
    /// analysis.
    fn check_pas_global_writes(
        &mut self,
        code: &Sym,
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        let text = self.interner.resolve(*code).to_string();
        let mut seen: HashSet<String> = HashSet::new();
        for root in pas_written_roots(&text) {
            let lower = root.to_ascii_lowercase();
            if !seen.insert(lower.clone()) {
                continue;
            }
            if scopes
                .iter()
                .any(|sc| sc.keys().any(|k| self.interner.resolve(*k).to_ascii_lowercase() == lower))
            {
                continue;
            }
            if let Some(st_name) = self.current_struct {
                if let Some(def) = self.structs.get(&st_name) {
                    if def
                        .fields
                        .iter()
                        .any(|(f, _)| self.interner.resolve(*f).to_ascii_lowercase() == lower)
                    {
                        continue;
                    }
                }
            }
            let global = self
                .global_types
                .keys()
                .copied()
                .find(|k| self.interner.resolve(*k).to_ascii_lowercase() == lower);
            let Some(gsym) = global else { continue };
            if !self.global_mut.get(&gsym).copied().unwrap_or(false) {
                continue;
            }
            if self.current_is_realtime {
                self.error(
                    "E0450",
                    format!(
                        "@pas block in @realtime function writes global '{}' (move state to an explicit inout parameter or remove the write)",
                        self.interner.resolve(gsym)
                    ),
                    span,
                );
            } else {
                self.warning(
                    "W0451",
                    format!(
                        "@pas block writes global '{}' (mutation is tracked for borrow analysis, not for effects)",
                        self.interner.resolve(gsym)
                    ),
                    span,
                );
            }
            self.note_global_mut(gsym);
        }
    }

    /// Error E0445 if mutating `backing` at `span` would dangle a live borrow.
    fn check_borrow_mutation(
        &mut self,
        backing: Option<(Sym, u32)>,
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        let Some((root, decl)) = backing else { return };
        if decl == 0 && self.is_global_root(root, scopes) {
            self.check_global_write(root, span);
        }
        let mut live_name: Option<Sym> = None;
        for sc in scopes.iter() {
            for (sym, info) in sc.iter() {
                if info.borrow_origin != Some((root, decl)) {
                    continue;
                }
                let live = self.borrow_is_live(sym, span);
                if live {
                    live_name = Some(*sym);
                    break;
                }
            }
            if live_name.is_some() {
                break;
            }
        }
        if let Some(sym) = live_name {
            self.error(
                "E0445",
                format!(
                    "mutating '{}' while its borrowed span/pointer '{}' is still live (span invalidation)",
                    self.interner.resolve(root),
                    self.interner.resolve(sym)
                ),
                span,
            );
        }
    }

    // --- inout aliasing analysis (Stage 2, E0446) ---
    // Within a single call site, two `inout` arguments (or a `const` and an
    // `inout` argument, or a mutating method's receiver and an `inout`
    // argument) must not refer to overlapping locations. Locations are
    // compared by root variable + field path; indexing is a wildcard
    // segment (conservative: arr[i] may overlap arr[j]).

    fn lvalue_path(
        &self,
        expr: &Expr,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Option<(Sym, u32, Vec<Option<Sym>>)> {
        match expr {
            Expr::Ident { name, .. } => {
                let decl = self
                    .lookup_var(*name, scopes)
                    .map(|info| info.decl_id)
                    .unwrap_or(0);
                Some((*name, decl, Vec::new()))
            }
            Expr::Member { base, name, .. } => {
                let (root, decl, mut path) = self.lvalue_path(base, scopes)?;
                path.push(Some(*name));
                Some((root, decl, path))
            }
            Expr::Index { base, .. } => {
                let (root, decl, mut path) = self.lvalue_path(base, scopes)?;
                path.push(None);
                Some((root, decl, path))
            }
            Expr::Cast { expr, .. } => self.lvalue_path(expr, scopes),
            Expr::Unary {
                op: UnOp::Addr,
                operand,
                ..
            } => self.lvalue_path(operand, scopes),
            _ => None,
        }
    }

    fn paths_overlap(
        a: &(Sym, u32, Vec<Option<Sym>>),
        b: &(Sym, u32, Vec<Option<Sym>>),
    ) -> bool {
        if a.0 != b.0 || a.1 != b.1 {
            return false;
        }
        for (sa, sb) in a.2.iter().zip(b.2.iter()) {
            match (sa, sb) {
                (Some(fa), Some(fb)) if fa == fb => continue,
                (Some(_), Some(_)) => return false,
                _ => return true, // index wildcard segment
            }
        }
        true // one path is a prefix of the other
    }

    fn check_inout_aliasing(
        &mut self,
        params: &[(Sym, Passing, Type)],
        args: &[Arg],
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        if args.len() != params.len() {
            return;
        }
        let mut inouts: Vec<(Sym, u32, Vec<Option<Sym>>)> = Vec::new();
        let mut consts: Vec<(Sym, u32, Vec<Option<Sym>>)> = Vec::new();
        for (arg, (_, passing, _)) in args.iter().zip(params.iter()) {
            match passing {
                Passing::InOut => {
                    if let Some(p) = self.lvalue_path(&arg.value, scopes) {
                        inouts.push(p);
                    }
                }
                Passing::Const => {
                    if let Some(p) = self.lvalue_path(&arg.value, scopes) {
                        consts.push(p);
                    }
                }
                Passing::Value => {}
            }
        }
        for i in 0..inouts.len() {
            for j in (i + 1)..inouts.len() {
                if Self::paths_overlap(&inouts[i], &inouts[j]) {
                    self.error(
                        "E0446",
                        format!(
                            "aliased inout arguments: '{}' passed to two inout parameters in one call",
                            self.interner.resolve(inouts[j].0)
                        ),
                        args[j].span,
                    );
                    return;
                }
            }
        }
        for c in &consts {
            for io in &inouts {
                if Self::paths_overlap(c, io) {
                    self.error(
                        "E0446",
                        format!(
                            "aliased const/inout arguments: '{}' passed as both const and inout in one call",
                            self.interner.resolve(io.0)
                        ),
                        args[0].span,
                    );
                    return;
                }
            }
        }
    }

    fn imported_struct_method_effect(
        &self,
        st_sym: Sym,
        name: Sym,
        mono_key: Option<&MonoMethodKey>,
    ) -> EffectSet {
        let mut eff = EffectSet::NONE;
        for imp in self.ctx.imports.values() {
            if imp.pub_structs.contains_key(&st_sym) {
                if let Some(k) = mono_key {
                    if let Some(e) = imp.pub_mono_method_effects.get(k) {
                        eff = eff.union(*e);
                    }
                } else if let Some(e) = imp.pub_method_effects.get(&(st_sym, name)) {
                    eff = eff.union(*e);
                }
            }
        }
        eff
    }

    // --- Evaluation-order analysis (Stage 5c, E0449) ---
    // Pawift does not specify evaluation order inside one expression, so
    // an expression containing two or more *independent* effectful calls
    // (neither sequenced after the other by data dependence) is rejected.
    // A chain like f(g(x)) is fine: g's result sequences f after g.

    fn is_effectful_call(
        &self,
        callee: &Expr,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> bool {
        match callee {
            Expr::Ident { name, .. } => {
                match self.interner.resolve(*name) {
                    "some" | "ok" | "err" | "min" | "max" | "clamp" | "bitcast"
                    | "idiv" | "thread_id" | "null_ptr" | "span_from_raw" => false,
                    "print" | "println" | "eprint" | "eprintln" | "rt_trap" | "enable_ftz_daz" => true,
                    _ => {
                        if self.structs.contains_key(name) {
                            false // struct constructor
                        } else if self.func_by_name.contains_key(name) {
                            true // user function: conservatively effectful
                        } else if let Some(info) = self.lookup_var(*name, scopes) {
                            matches!(info.ty, Type::FuncPtr { .. })
                        } else {
                            false
                        }
                    }
                }
            }
            Expr::Member { base, name, .. } => {
                // Unit-qualified call (str.trim(...), sync.atomic_*(...)):
                // effectful iff it does IO or takes an inout parameter.
                if let Expr::Ident { name: uname, .. } = base.as_ref() {
                    let unit_str = self.interner.resolve(*uname);
                    if let Some(imp) = self.ctx.imports.get(unit_str) {
                        if let Some(ifunc) = imp.pub_funcs.get(name) {
                            let has_io = ifunc.effects.0 & EffectSet::IO.0 != 0;
                            let has_inout = ifunc
                                .params
                                .iter()
                                .any(|(_, p, _)| *p == Passing::InOut);
                            return has_io || has_inout;
                        }
                    }
                }
                !matches!(
                    self.interner.resolve(*name),
                    "span" | "bytes" | "c_str" | "ptr" | "is_null" | "clone"
                        | "remaining" | "read" | "add"
                )
            }
            _ => true,
        }
    }

    fn independent_effects(
        &self,
        expr: &Expr,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> usize {
        match expr {
            Expr::FnLit { .. } => 0,
            Expr::Call { callee, args, .. } => {
                let mut sum: usize = 0;
                for a in args {
                    sum += self.independent_effects(&a.value, scopes);
                }
                if let Expr::Member { base, .. } = callee.as_ref() {
                    sum += self.independent_effects(base, scopes);
                }
                if self.is_effectful_call(callee, scopes) {
                    if sum == 0 { 1 } else { sum }
                } else {
                    sum
                }
            }
            Expr::Binary { op, lhs, rhs, .. } => {
                let l = self.independent_effects(lhs, scopes);
                let r = self.independent_effects(rhs, scopes);
                // &&, ||, ?? short-circuit: the left operand is sequenced
                // before the right, so effects across them are ordered.
                if matches!(op, BinOp::And | BinOp::Or | BinOp::Coalesce) {
                    l.max(r)
                } else {
                    l + r
                }
            }
            Expr::Unary { operand, .. } => self.independent_effects(operand, scopes),
            Expr::Index { base, index, .. } => {
                self.independent_effects(base, scopes)
                    + self.independent_effects(index, scopes)
            }
            Expr::Member { base, .. } => self.independent_effects(base, scopes),
            Expr::Range { start, end, .. } => {
                self.independent_effects(start, scopes)
                    + self.independent_effects(end, scopes)
            }
            Expr::ArrayLit { elems, .. } => elems
                .iter()
                .map(|e| self.independent_effects(e, scopes))
                .sum(),
            Expr::Cast { expr, .. } => self.independent_effects(expr, scopes),
            Expr::Unwrap { operand, .. } | Expr::Propagate { operand, .. } => {
                self.independent_effects(operand, scopes)
            }
            Expr::StrInterp { parts, .. } => parts
                .iter()
                .map(|p| match p {
                    StrInterpPart::Expr { expr, .. } => {
                        self.independent_effects(expr, scopes)
                    }
                    StrInterpPart::Lit(_) => 0,
                })
                .sum(),
            _ => 0,
        }
    }

    fn check_eval_order(
        &mut self,
        exprs: &[&Expr],
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        let total: usize = exprs
            .iter()
            .map(|e| self.independent_effects(e, scopes))
            .sum();
        if total >= 2 {
            self.error(
                "E0449",
                "expression contains multiple independent effectful calls; evaluation order is unspecified — sequence them in separate statements",
                span,
            );
        }
    }

    fn check_receiver_aliasing(
        &mut self,
        base: &Expr,
        args: &[Arg],
        params: &[(Sym, Passing, Type)],
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        if args.len() != params.len() {
            return;
        }
        let backing = self.root_and_decl(base, scopes);
        self.check_match_mutation(backing, span, scopes);
        let Some(recv) = self.lvalue_path(base, scopes) else {
            return;
        };
        for (arg, (_, passing, _)) in args.iter().zip(params.iter()) {
            if *passing != Passing::InOut {
                continue;
            }
            if let Some(p) = self.lvalue_path(&arg.value, scopes) {
                if Self::paths_overlap(&recv, &p) {
                    self.error(
                        "E0446",
                        format!(
                            "aliased mutating receiver and inout argument: '{}' used as both receiver and inout argument",
                            self.interner.resolve(p.0)
                        ),
                        span,
                    );
                    return;
                }
            }
        }
    }

    /// Backing store of a `dyn I` value: `&x as dyn I` (root decl of `x`),
    /// or a copy of another tracked dyn local.
    fn dyn_origin(
        &self,
        expr: &Expr,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Option<(Sym, u32)> {
        match expr {
            Expr::Cast { expr, .. } => self.dyn_origin(expr, scopes),
            Expr::Unary {
                op: UnOp::Addr,
                operand,
                ..
            } => self.root_and_decl(operand, scopes),
            Expr::Ident { name, .. } => self
                .lookup_var(*name, scopes)
                .and_then(|info| info.borrow_origin),
            _ => None,
        }
    }

    fn decl_origin(
        &self,
        ty: &Type,
        init: &Expr,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Option<(Sym, u32)> {
        if matches!(ty, Type::DynInterface(_)) {
            self.dyn_origin(init, scopes)
        } else {
            self.expr_borrow_origin(init, scopes)
        }
    }

    /// Error E0447 if leaving the innermost scope kills the backing store
    /// of a dyn variable declared in an outer scope.
    fn check_dyn_scope_exit(
        &mut self,
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        let Some(frame) = scopes.last() else { return };
        let frame_decls: HashSet<u32> = frame
            .values()
            .map(|info| info.decl_id)
            .filter(|d| *d > 0)
            .collect();
        if frame_decls.is_empty() || scopes.len() < 2 {
            return;
        }
        for sc in &scopes[..scopes.len() - 1] {
            for (sym, info) in sc.iter() {
                if !matches!(info.ty, Type::DynInterface(_)) {
                    continue;
                }
                if let Some((root, decl)) = info.borrow_origin {
                    if frame_decls.contains(&decl) {
                        self.error(
                            "E0447",
                            format!(
                                "dyn interface '{}' outlives its backing value '{}' (backing scope ends here)",
                                self.interner.resolve(*sym),
                                self.interner.resolve(root)
                            ),
                            span,
                        );
                    }
                }
            }
        }
    }

    /// Error E0418 if a c_str-derived pointer value escapes into a
    /// non-local position (struct construction, return, array literal,
    /// field assignment). Span values are already type-banned there.
    fn check_borrow_escape(
        &mut self,
        expr: &Expr,
        value_ty: &Type,
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        if !matches!(value_ty, Type::Ptr(_) | Type::MutPtr(_)) {
            return;
        }
        if self.expr_borrow_origin(expr, scopes).is_some() {
            self.error(
                "E0418",
                "borrowed pointer (e.g. from String.c_str()) cannot escape into a field, return value, or array element",
                span,
            );
        }
    }

    fn check_local_collision(
        &mut self,
        name: Sym,
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        let s = self.interner.resolve(name);
        let lower = s.to_ascii_lowercase();
        if let Some(top) = scopes.last() {
            for &existing in top.keys() {
                if self.interner.resolve(existing).to_ascii_lowercase() == lower {
                    self.error(
                        "E0415",
                        format!("local '{s}' collides case-insensitively in same scope"),
                        span,
                    );
                    break;
                }
            }
        }
    }

    fn check_copy_size(&mut self, ty: &Type, code: &'static str, span: Span) {
        if matches!(ty, Type::DynArray(_)) {
            self.error(
                code,
                format!("dynamic array '{ty}' cannot be implicitly copied; use clone(), const, inout, or span()"),
                span,
            );
            return;
        }
        if let Some(sz) = ty.size_of(&self.structs, &self.enums) {
            if sz > 64 {
                self.error(
                    code,
                    format!(
                        "'{ty}' is {sz} bytes (> 64). Pass as 'const' or 'inout', or use copy()."
                    ),
                    span,
                );
            }
        }
    }

    fn is_rvo_constructor(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::ArrayLit { .. } | Expr::Call { .. })
    }

    fn check_stmt(&mut self, stmt: &Stmt, scopes: &mut Vec<HashMap<Sym, VarInfo>>) -> bool {
        match stmt {
            Stmt::Let {
                name,
                ty,
                init,
                span,
            } => {
                self.check_local_collision(*name, *span, scopes);
                let resolved_ty = match (ty, init) {
                    (Some(te), Some(init_e)) => {
                        let t = self.resolve_type(te);
                        self.check_expr(init_e, &t, scopes);
                        if !self.is_rvo_constructor(init_e) {
                            self.check_copy_size(&t, "E0404", *span);
                        }
                        t
                    }
                    (Some(te), None) => self.resolve_type(te),
                    (None, Some(init_e)) => {
                        let t = self.infer_expr(init_e, scopes);
                        if matches!(t, Type::IntLiteral | Type::FloatLiteral) {
                            self.error(
                                "E0416",
                                "type annotation required: literal has no intrinsic width",
                                *span,
                            );
                            Type::Error
                        } else {
                            if !self.is_rvo_constructor(init_e) {
                                self.check_copy_size(&t, "E0404", *span);
                            }
                            t
                        }
                    }
                    (None, None) => {
                        self.error("E0416", "let binding requires type annotation", *span);
                        Type::Error
                    }
                };
                if matches!(resolved_ty, Type::String) {
                    self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
                }
                if matches!(resolved_ty, Type::DynArray(_)) {
                    self.add_effect(EffectSet::ALLOC);
                }
                if let Some(ref fn_key) = self.current_fn {
                    self.local_types
                        .insert((fn_key.clone(), *name), resolved_ty.clone());
                }
                self.record_local_decl(*span, resolved_ty.clone());
                if let Some(init_e) = init {
                    self.check_eval_order(&[init_e], *span, scopes);
                }
                let borrow_origin =
                    init.as_ref().and_then(|e| self.decl_origin(&resolved_ty, e, scopes));
                scopes.last_mut().unwrap().insert(
                    *name,
                    VarInfo {
                        borrow_origin,
                        match_origin: None,
                        decl_id: self.next_decl_id(),
                        ty: resolved_ty.clone(),
                        mutable: false,
                        is_loop_var: false,
                        initialized: init.is_some(),
                    },
                );
                false
            }
            Stmt::Var {
                name,
                ty,
                init,
                span,
            } => {
                self.check_local_collision(*name, *span, scopes);
                let resolved_ty = self.resolve_type(ty);
                if resolved_ty == Type::String {
                    self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
                }
                if matches!(resolved_ty, Type::DynArray(_)) {
                    self.add_effect(EffectSet::ALLOC);
                }
                if let Some(init_e) = init {
                    self.check_expr(init_e, &resolved_ty, scopes);
                    if !self.is_rvo_constructor(init_e) {
                        self.check_copy_size(&resolved_ty, "E0404", *span);
                    }
                }
                if let Some(ref fn_key) = self.current_fn {
                    self.local_types
                        .insert((fn_key.clone(), *name), resolved_ty.clone());
                }
                self.record_local_decl(*span, resolved_ty.clone());
                let is_dyn_arr = matches!(resolved_ty, Type::DynArray(_));
                if let Some(init_e) = init {
                    self.check_eval_order(&[init_e], *span, scopes);
                }
                let borrow_origin =
                    init.as_ref().and_then(|e| self.decl_origin(&resolved_ty, e, scopes));
                scopes.last_mut().unwrap().insert(
                    *name,
                    VarInfo {
                        borrow_origin,
                        match_origin: None,
                        decl_id: self.next_decl_id(),
                        ty: resolved_ty,
                        mutable: true,
                        is_loop_var: false,
                        initialized: init.is_some() || is_dyn_arr,
                    },
                );
                false
            }
            Stmt::Assign { lhs, op, rhs, span } => {
                let lhs_ty = self.check_lhs(lhs, *op == AssignOp::Assign, scopes);
                let rhs_ty = self.check_expr(rhs, &lhs_ty, scopes);
                self.check_eval_order(&[lhs, rhs], *span, scopes);
                if !self.is_rvo_constructor(rhs) {
                    self.check_copy_size(&lhs_ty, "E0404", *span);
                }
                // Reassigning a backing store (or any alias root) dangles live borrows.
                {
                    let backing = self.root_and_decl(lhs, scopes);
                    self.check_borrow_mutation(backing, *span, scopes);
                }
                // Writing through the scrutinee path changes live match bindings.
                {
                    let backing = self.root_and_decl(lhs, scopes);
                    self.check_match_mutation(backing, *span, scopes);
                }
                // Storing a borrowed pointer into a field/element escapes it.
                if !matches!(lhs, Expr::Ident { .. }) {
                    self.check_borrow_escape(rhs, &rhs_ty, *span, scopes);
                }
                if *op == AssignOp::Assign {
                    if let Expr::Ident { name, .. } = lhs {
                        let new_origin = self.decl_origin(&lhs_ty, rhs, scopes);
                        if let Some(info) = self.lookup_var_mut(*name, scopes) {
                            info.initialized = true;
                            info.borrow_origin = new_origin;
                        }
                    }
                }
                false
            }
            Stmt::Expr { expr, span } => {
                let t = self.infer_expr(expr, scopes);
                self.check_eval_order(&[expr], *span, scopes);
                if matches!(expr, Expr::Call { .. }) && t != Type::Unit && t != Type::Error {
                    self.warning("W0430", "discarding non-void return value", *span);
                }
                false
            }
            Stmt::If {
                cond,
                then_blk,
                else_blk,
                ..
            } => {
                self.check_expr(cond, &Type::Bool, scopes);
                self.check_eval_order(&[cond], cond.span(), scopes);
                let saved = scopes.clone();
                let then_ret = self.check_block(then_blk, scopes);
                let after_then = scopes.clone();
                *scopes = saved;
                let else_ret = if let Some(eb) = else_blk {
                    self.check_stmt(eb, scopes)
                } else {
                    false
                };
                if !then_ret && !else_ret {
                    for (sc, then_sc) in scopes.iter_mut().zip(after_then.iter()) {
                        for (k, v) in sc.iter_mut() {
                            if let Some(tv) = then_sc.get(k) {
                                v.initialized = v.initialized && tv.initialized;
                            }
                        }
                    }
                } else if else_ret && !then_ret {
                    *scopes = after_then;
                }
                then_ret && else_ret
            }
            Stmt::While { cond, body, .. } => {
                self.check_expr(cond, &Type::Bool, scopes);
                self.check_eval_order(&[cond], cond.span(), scopes);
                let saved = scopes.clone();
                self.check_block(body, scopes);
                *scopes = saved;
                false
            }
            Stmt::For {
                var,
                var_ty,
                iter,
                body,
                span,
            } => {
                let elem_ty = match iter {
                    Expr::Range { start, end, .. } => {
                        if let Some(te) = var_ty {
                            let t = self.resolve_type(te);
                            self.check_expr(start, &t, scopes);
                            self.check_expr(end, &t, scopes);
                            t
                        } else {
                            let ts = self.infer_expr(start, scopes);
                            let te = self.infer_expr(end, scopes);
                            if ts.is_int() {
                                self.check_expr(end, &ts, scopes);
                                ts
                            } else if te.is_int() {
                                self.check_expr(start, &te, scopes);
                                te
                            } else {
                                self.error(
                                    "E0416",
                                    "loop counter type annotation required for literal range",
                                    *span,
                                );
                                Type::Error
                            }
                        }
                    }
                    _ => {
                        self.error("E0403", "expected range expression in for loop", iter.span());
                        Type::Error
                    }
                };
                if let Some(ref fn_key) = self.current_fn {
                    self.local_types
                        .insert((fn_key.clone(), *var), elem_ty.clone());
                }
                self.record_local_decl(*span, elem_ty.clone());
                let saved = scopes.clone();
                scopes.push(HashMap::new());
                scopes.last_mut().unwrap().insert(
                    *var,
                    VarInfo {
                        borrow_origin: None,
                            match_origin: None,
                        decl_id: 0,
                        ty: elem_ty,
                        mutable: false,
                        is_loop_var: true,
                        initialized: true,
                    },
                );
                for s in &body.stmts {
                    self.check_stmt(s, scopes);
                }
                self.check_dyn_scope_exit(body.span, scopes);
                scopes.pop();
                *scopes = saved;
                false
            }
            Stmt::Match {
                scrutinee,
                arms,
                span,
            } => self.check_match(scrutinee, arms, *span, scopes),
            Stmt::Return { value, span } => {
                let expected = self.current_ret.clone();
                match (value, expected) {
                    (None, Type::Unit) => {}
                    (None, ret_ty) if ret_ty != Type::Error => {
                        self.error(
                            "E0403",
                            format!("expected return value of type '{ret_ty}'"),
                            *span,
                        );
                    }
                    (Some(e), Type::Unit) => {
                        self.infer_expr(e, scopes);
                        self.error("E0403", "cannot return a value from void function", *span);
                    }
                    (Some(e), ret_ty) => {
                        let value_ty = self.check_expr(e, &ret_ty, scopes);
                        self.check_borrow_escape(e, &value_ty, *span, scopes);
                        self.check_eval_order(&[e], *span, scopes);
                    }
                    _ => {}
                }
                true
            }
            Stmt::Block(b) => self.check_block(b, scopes),
            Stmt::Unsafe { body, .. } => {
                let prev = self.in_unsafe;
                self.in_unsafe = true;
                let r = self.check_block(body, scopes);
                self.in_unsafe = prev;
                r
            }
            Stmt::Defer { expr, .. } => {
                self.defer_depth += 1;
                self.infer_expr(expr, scopes);
                self.check_eval_order(&[expr], expr.span(), scopes);
                self.defer_depth -= 1;
                false
            }
            Stmt::Pas { code, span, .. } => {
                if self.current_is_realtime {
                    self.check_pas_realtime_tokens(code, *span);
                }
                self.check_pas_global_writes(code, *span, scopes);
                false
            }
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Error(_) => false,
        }
    }

    fn check_match(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        span: Span,
        scopes: &mut Vec<HashMap<Sym, VarInfo>>,
    ) -> bool {
        let scr_ty = self.infer_expr(scrutinee, scopes);
        let scr_origin = self.root_and_decl(scrutinee, scopes);
        if let Type::Result { ok: ok_ty, err: err_ty } = &scr_ty {
            let mut has_ok = false;
            let mut has_err = false;
            let mut has_wildcard = false;
            let mut all_arms_return = !arms.is_empty();
            let mut non_ret_inits: Vec<Vec<HashMap<Sym, VarInfo>>> = Vec::new();
            for arm in arms {
                let mut arm_bindings = Vec::new();
                match &arm.pattern {
                    Pattern::Wildcard(_) => has_wildcard = true,
                    Pattern::Path { segments, args, .. } if segments.len() == 1 => {
                        match self.interner.resolve(segments[0]) {
                            "ok" => {
                                has_ok = true;
                                if args.len() == 1 {
                                    if let Pattern::Bind { name, .. } = &args[0] {
                                        arm_bindings.push((*name, (**ok_ty).clone(), scr_origin));
                                    }
                                }
                            }
                            "err" => {
                                has_err = true;
                                if args.len() == 1 {
                                    if let Pattern::Bind { name, .. } = &args[0] {
                                        arm_bindings.push((*name, (**err_ty).clone(), scr_origin));
                                    }
                                }
                            }
                            _ => {
                                self.error("E0403", "invalid pattern for Result", arm.span);
                            }
                        }
                    }
                    _ => {
                        self.error("E0403", "invalid pattern for Result", arm.span);
                    }
                }
                let saved = scopes.clone();
                scopes.push(HashMap::new());
                for (bname, bty, borigin) in arm_bindings {
                    scopes.last_mut().unwrap().insert(
                        bname,
                        VarInfo {
                            borrow_origin: None,
                            match_origin: borigin,
                            decl_id: 0,
                            ty: bty,
                            mutable: false,
                            is_loop_var: false,
                            initialized: true,
                        },
                    );
                }
                let arm_ret = self.check_block(&arm.body, scopes);
                scopes.pop();
                if !arm_ret {
                    all_arms_return = false;
                    non_ret_inits.push(scopes.clone());
                }
                *scopes = saved;
            }
            if !has_wildcard && (!has_ok || !has_err) {
                self.error(
                    "E0409",
                    "non-exhaustive match on Result: requires both 'ok' and 'err'",
                    span,
                );
            } else if !non_ret_inits.is_empty() {
                for (si, scope) in scopes.iter_mut().enumerate() {
                    for (k, v) in scope.iter_mut() {
                        if !v.initialized
                            && non_ret_inits
                                .iter()
                                .all(|arm_sc| arm_sc.get(si).and_then(|m| m.get(k)).is_some_and(|vi| vi.initialized))
                        {
                            v.initialized = true;
                        }
                    }
                }
            }
            return all_arms_return;
        }
        if let Type::Optional(inner) = &scr_ty {
            let mut has_some = false;
            let mut has_none = false;
            let mut has_wildcard = false;
            let mut all_arms_return = !arms.is_empty();
            for arm in arms {
                let mut arm_bindings = Vec::new();
                match &arm.pattern {
                    Pattern::Wildcard(_) => has_wildcard = true,
                    Pattern::Path { segments, args, .. } if segments.len() == 1 => {
                        match self.interner.resolve(segments[0]) {
                            "some" => {
                                has_some = true;
                                if args.len() == 1 {
                                    if let Pattern::Bind { name, .. } = &args[0] {
                                        arm_bindings.push((*name, (**inner).clone(), scr_origin));
                                    }
                                }
                            }
                            "none" => {
                                has_none = true;
                            }
                            _ => {
                                self.error("E0403", "invalid pattern for Optional", arm.span);
                            }
                        }
                    }
                    _ => {
                        self.error("E0403", "invalid pattern for Optional", arm.span);
                    }
                }
                let saved = scopes.clone();
                scopes.push(HashMap::new());
                for (bname, bty, borigin) in arm_bindings {
                    scopes.last_mut().unwrap().insert(
                        bname,
                        VarInfo {
                            borrow_origin: None,
                            match_origin: borigin,
                            decl_id: 0,
                            ty: bty,
                            mutable: false,
                            is_loop_var: false,
                            initialized: true,
                        },
                    );
                }
                let arm_ret = self.check_block(&arm.body, scopes);
                scopes.pop();
                *scopes = saved;
                if !arm_ret {
                    all_arms_return = false;
                }
            }
            if !has_wildcard && (!has_some || !has_none) {
                self.error(
                    "E0409",
                    "non-exhaustive match on Optional: requires both 'some' and 'none'",
                    span,
                );
            }
            return all_arms_return;
        }

        let enum_def = match &scr_ty {
            Type::Enum(esym) => self.enums.get(esym).cloned(),
            _ => None,
        };

        let mut covered_cases: HashSet<Sym> = HashSet::new();
        let mut has_wildcard = false;
        let mut all_arms_return = !arms.is_empty();
        let mut merged_inits: Option<Vec<HashMap<Sym, bool>>> = None;

        for arm in arms {
            let mut arm_bindings: Vec<(Sym, Type, Option<(Sym, u32)>)> = Vec::new();
            let mut is_unreachable = has_wildcard;

            match &arm.pattern {
                Pattern::Wildcard(_) => {
                    if let Some(ref edef) = enum_def {
                        if covered_cases.len() == edef.cases.len() {
                            is_unreachable = true;
                        }
                    }
                    has_wildcard = true;
                }
                Pattern::Bind { name, .. } => {
                    arm_bindings.push((*name, scr_ty.clone(), scr_origin));
                    has_wildcard = true;
                }
                Pattern::Path {
                    segments,
                    args,
                    span: pspan,
                    ..
                } => {
                    if let Some(ref edef) = enum_def {
                        let case_sym = if segments.len() == 2 && segments[0] == edef.name {
                            Some(segments[1])
                        } else if segments.len() == 1 {
                            Some(segments[0])
                        } else {
                            None
                        };
                        if let Some(csym) = case_sym {
                            if let Some((_, payload_tys)) =
                                edef.cases.iter().find(|(cn, _)| *cn == csym)
                            {
                                if !covered_cases.insert(csym) {
                                    is_unreachable = true;
                                }
                                if args.len() != payload_tys.len() {
                                    self.error(
                                        "E0403",
                                        format!(
                                            "enum case expects {} payload arguments, found {}",
                                            payload_tys.len(),
                                            args.len()
                                        ),
                                        *pspan,
                                    );
                                } else {
                                    for (ap, pt) in args.iter().zip(payload_tys.iter()) {
                                        if let Pattern::Bind { name, .. } = ap {
                                            arm_bindings.push((*name, pt.clone(), scr_origin));
                                        }
                                    }
                                }
                            } else {
                                self.error("E0401", "unknown enum case in pattern", *pspan);
                            }
                        } else {
                            self.error("E0403", "pattern does not match scrutinee enum", *pspan);
                        }
                    }
                }
                _ => {}
            }

            if is_unreachable {
                self.warning("W0431", "unreachable match arm", arm.span);
            }

            let saved = scopes.clone();
            scopes.push(HashMap::new());
            for (bname, bty, borigin) in arm_bindings {
                scopes.last_mut().unwrap().insert(
                    bname,
                    VarInfo {
                        borrow_origin: None,
                            match_origin: borigin,
                        decl_id: 0,
                        ty: bty,
                        mutable: false,
                        is_loop_var: false,
                        initialized: true,
                    },
                );
            }
            let arm_ret = self.check_block(&arm.body, scopes);
            scopes.pop();
            if !arm_ret {
                let arm_inits: Vec<HashMap<Sym, bool>> = scopes
                    .iter()
                    .map(|sc| sc.iter().map(|(&k, v)| (k, v.initialized)).collect())
                    .collect();
                merged_inits = Some(match merged_inits {
                    None => arm_inits,
                    Some(mut acc) => {
                        for (a, b) in acc.iter_mut().zip(arm_inits.iter()) {
                            for (k, v) in a.iter_mut() {
                                *v = *v && *b.get(k).unwrap_or(&false);
                            }
                        }
                        acc
                    }
                });
            }
            *scopes = saved;

            if !arm_ret {
                all_arms_return = false;
            }
        }

        if let Some(inits) = merged_inits {
            for (sc, init_map) in scopes.iter_mut().zip(inits.iter()) {
                for (k, v) in sc.iter_mut() {
                    if let Some(&is_init) = init_map.get(k) {
                        v.initialized = v.initialized || is_init;
                    }
                }
            }
        }

        if let Some(ref edef) = enum_def {
            if !has_wildcard {
                for (csym, _) in &edef.cases {
                    if !covered_cases.contains(csym) {
                        self.error(
                            "E0409",
                            format!(
                                "non-exhaustive match: missing case '{}'",
                                self.interner.resolve(*csym)
                            ),
                            span,
                        );
                        break;
                    }
                }
            }
        } else if !has_wildcard && scr_ty != Type::Error {
            self.error("E0409", "non-exhaustive match: missing '_' arm", span);
        }

        all_arms_return
    }

    fn check_lhs(
        &mut self,
        lhs: &Expr,
        is_plain_assign: bool,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Type {
        match lhs {
            Expr::Ident { name, span } => {
                if let Some(info) = self.lookup_var(*name, scopes) {
                    if info.is_loop_var {
                        self.error("E0411", "cannot assign to loop counter variable", *span);
                        return Type::Error;
                    }
                    if !info.mutable {
                        if is_plain_assign && !info.initialized {
                            return info.ty.clone();
                        }
                        self.error("E0411", "cannot assign to immutable 'let' variable", *span);
                        return Type::Error;
                    }
                    if !is_plain_assign && !info.initialized {
                        self.error(
                            "E0425",
                            format!(
                                "variable '{}' used before initialization",
                                self.interner.resolve(*name)
                            ),
                            *span,
                        );
                    }
                    let t = info.ty.clone();
                    return self.record_expr_ty(*span, t);
                }
                if let Some(ft) = self.lookup_self_field(*name) {
                    if !self.current_mutating {
                        self.error(
                            "E0428",
                            "cannot mutate struct field in non-mutating method",
                            *span,
                        );
                        return Type::Error;
                    }
                    return self.record_expr_ty(*span, ft);
                }
                if let Some(ty) = self.global_types.get(name).cloned() {
                    if !self.global_mut.get(name).copied().unwrap_or(false) {
                        self.error("E0411", "cannot assign to 'const'", *span);
                        return Type::Error;
                    }
                    return self.record_expr_ty(*span, ty);
                }
                self.error(
                    "E0401",
                    format!("undefined identifier '{}'", self.interner.resolve(*name)),
                    *span,
                );
                Type::Error
            }
            Expr::Index { base, index, span } => {
                let base_ty = self.check_lhs(base, false, scopes);
                self.check_expr(index, &Type::I32, scopes);
                match base_ty {
                    Type::Array { elem, .. } | Type::ParamArray { elem, .. } | Type::Span(elem) | Type::DynArray(elem) => *elem,
                    Type::Error => Type::Error,
                    other => {
                        self.error("E0403", format!("cannot index into type '{other}'"), *span);
                        Type::Error
                    }
                }
            }
            Expr::Member { base, name, span } => {
                let base_ty = self.check_lhs(base, false, scopes);
                match base_ty {
                    Type::StructParam { base: st_sym, fields, .. } => {
                        if self.opaque_struct_field_error(st_sym, *name, *span) {
                            return Type::Error;
                        }
                        if let Some((_, ft)) = fields.iter().find(|(fn_, _)| fn_ == name) {
                            return ft.clone();
                        }
                        self.error(
                            "E0401",
                            format!("unknown field '{}'", self.interner.resolve(*name)),
                            *span,
                        );
                        Type::Error
                    }
                    Type::StructMono { base: st_sym, fields, .. } => {
                        if self.opaque_struct_field_error(st_sym, *name, *span) {
                            return Type::Error;
                        }
                        if let Some((_, ft)) = fields.iter().find(|(fn_, _)| fn_ == name) {
                            return ft.clone();
                        }
                        self.error(
                            "E0401",
                            format!("unknown field '{}'", self.interner.resolve(*name)),
                            *span,
                        );
                        Type::Error
                    }
                    Type::Struct(st_sym) => {
                        if self.opaque_struct_field_error(st_sym, *name, *span) {
                            return Type::Error;
                        }
                        if let Some(def) = self.structs.get(&st_sym) {
                            if let Some((_, ft)) = def.fields.iter().find(|(fn_, _)| fn_ == name) {
                                return ft.clone();
                            }
                        }
                        self.error(
                            "E0401",
                            format!("unknown field '{}'", self.interner.resolve(*name)),
                            *span,
                        );
                        Type::Error
                    }
                    Type::Error => Type::Error,
                    other => {
                        self.error("E0403", format!("type '{other}' has no fields"), *span);
                        Type::Error
                    }
                }
            }
            _ => {
                self.error("E0403", "expression is not assignable", lhs.span());
                Type::Error
            }
        }
    }

    fn is_mutable_lvalue(&self, expr: &Expr, scopes: &[HashMap<Sym, VarInfo>]) -> bool {
        match expr {
            Expr::Ident { name, .. } => {
                if let Some(info) = self.lookup_var(*name, scopes) {
                    return info.mutable;
                }
                if self.lookup_self_field(*name).is_some() {
                    return self.current_mutating;
                }
                self.global_mut.get(name).copied().unwrap_or(false)
            }
            Expr::Member { base, .. } | Expr::Index { base, .. } => {
                self.is_mutable_lvalue(base, scopes)
            }
            _ => false,
        }
    }

    fn record_expr_ty(&mut self, span: Span, ty: Type) -> Type {
        self.expr_types.insert((span.lo, span.hi), ty.clone());
        if let Some(fk) = self.current_fn.clone() {
            self.fn_expr_types
                .insert((fk, span.lo, span.hi), ty.clone());
        }
        ty
    }

    fn set_call_target(&mut self, key: (u32, u32), target: CallTarget) {
        if let Some(fk) = self.current_fn.clone() {
            self.fn_call_targets
                .insert((fk, key.0, key.1), target.clone());
        }
        self.call_targets.insert(key, target);
    }

    fn record_local_decl(&mut self, span: Span, ty: Type) {
        if let Some(fk) = self.current_fn.clone() {
            self.fn_local_decl_types
                .insert((fk, span.lo, span.hi), ty.clone());
        }
        self.local_decl_types.insert((span.lo, span.hi), ty);
    }

    fn check_expr(
        &mut self,
        expr: &Expr,
        expected: &Type,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Type {
        if *expected == Type::Error {
            return Type::Error;
        }
        // Result<T, E> contextual checking for ok(v) / err(e)
        if let Type::Result { ok: ok_ty, err: err_ty } = expected {
            if let Expr::Call { callee, args, span, .. } = expr {
                if let Expr::Ident { name, .. } = callee.as_ref() {
                    match self.interner.resolve(*name) {
                        "ok" => {
                            if args.len() != 1 {
                                self.error("E0403", "ok() expects 1 argument", *span);
                                return Type::Error;
                            }
                            self.check_expr(&args[0].value, ok_ty, scopes);
                            self.set_call_target(
                                (span.lo, span.hi),
                                CallTarget::ResultOk {
                                    ok: (**ok_ty).clone(),
                                    err: (**err_ty).clone(),
                                },
                            );
                            return self.record_expr_ty(*span, expected.clone());
                        }
                        "err" => {
                            if args.len() != 1 {
                                self.error("E0403", "err() expects 1 argument", *span);
                                return Type::Error;
                            }
                            self.check_expr(&args[0].value, err_ty, scopes);
                            self.set_call_target(
                                (span.lo, span.hi),
                                CallTarget::ResultErr {
                                    ok: (**ok_ty).clone(),
                                    err: (**err_ty).clone(),
                                },
                            );
                            return self.record_expr_ty(*span, expected.clone());
                        }
                        _ => {}
                    }
                }
            }
        }
        // null_ptr() contextual checking for Ptr<T> / MutPtr<T>
        if matches!(expected, Type::Ptr(_) | Type::MutPtr(_)) {
            if let Expr::Call { callee, args, span, .. } = expr {
                if let Expr::Ident { name, .. } = callee.as_ref() {
                    if self.interner.resolve(*name) == "null_ptr" && args.is_empty() {
                        self.set_call_target((span.lo, span.hi), CallTarget::NullPtr);
                        return self.record_expr_ty(*span, expected.clone());
                    }
                }
            }
        }
        // FuncPtr contextual checking (@realtime func -> func allowed; func -> @realtime func forbidden E0301)
        if let Type::FuncPtr {
            is_realtime: exp_rt,
            params: exp_params,
            ret: exp_ret,
        } = expected
        {
            let actual = self.infer_expr(expr, scopes);
            if let Type::FuncPtr {
                is_realtime: act_rt,
                params: act_params,
                ret: act_ret,
            } = &actual
            {
                if act_params == exp_params && act_ret == exp_ret {
                    if *exp_rt && !*act_rt {
                        self.error(
                            "E0301",
                            "non-@realtime function cannot be passed to @realtime func parameter",
                            expr.span(),
                        );
                    }
                    return self.record_expr_ty(expr.span(), expected.clone());
                }
            }
        }
        // Optional contextual checking: `none`, `some(v)`, and implicit T -> T? wrapping (R3)
        if let Type::Optional(inner) = expected {
            if let Expr::Ident { name, span } = expr {
                if self.interner.resolve(*name) == "none" {
                    return self.record_expr_ty(*span, expected.clone());
                }
            }
            if let Expr::Call {
                callee, args, span, ..
            } = expr
            {
                if let Expr::Ident { name, .. } = callee.as_ref() {
                    if self.interner.resolve(*name) == "some" {
                        if args.len() != 1 {
                            self.error("E0403", "some() expects 1 argument", *span);
                            return Type::Error;
                        }
                        self.check_expr(&args[0].value, inner, scopes);
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::BuiltinSome {
                                inner: (**inner).clone(),
                            },
                        );
                        return self.record_expr_ty(*span, expected.clone());
                    }
                }
            }
            // Check if expr already evaluates to Optional(inner) or should be implicitly wrapped
            let actual = self.infer_expr(expr, scopes);
            if actual == Type::Error {
                return Type::Error;
            }
            if actual == *expected {
                return actual;
            }
            if actual == **inner
                || (actual == Type::IntLiteral && inner.is_int())
                || (actual == Type::FloatLiteral && inner.is_float())
            {
                let sp = expr.span();
                self.implicit_wraps.insert((sp.lo, sp.hi), (**inner).clone());
                if let Some(fk) = self.current_fn.clone() {
                    self.fn_implicit_wraps
                        .insert((fk, sp.lo, sp.hi), (**inner).clone());
                }
                return self.record_expr_ty(sp, expected.clone());
            }
            self.error(
                "E0403",
                format!("type mismatch: expected '{expected}', found '{actual}'"),
                expr.span(),
            );
            return Type::Error;
        }
        match expr {
            Expr::Int { value, span } => {
                if expected.is_int() {
                    if !expected.int_range_ok(*value, false) {
                        self.error(
                            "E0407",
                            format!("integer literal {value} out of range for '{expected}'"),
                            *span,
                        );
                    }
                    return self.record_expr_ty(*span, expected.clone());
                }
                if expected.is_float() {
                    return self.record_expr_ty(*span, expected.clone());
                }
                if let Type::GenericParam { constraint, .. } = expected {
                    // S2-D6: integer literal valid if valid for all members of constraint
                    let ok = match constraint.map(|c| self.interner.resolve(c)) {
                        Some("Numeric") | Some("Integer") | Some("SignedInt") => *value <= 127,
                        Some("UnsignedInt") => *value <= 255,
                        Some("Float") => true,
                        _ => false,
                    };
                    if ok {
                        return self.record_expr_ty(*span, expected.clone());
                    }
                }
                self.error(
                    "E0403",
                    format!("expected '{expected}', found integer literal"),
                    *span,
                );
                Type::Error
            }
            Expr::Float { width, span, .. } => {
                if let Type::GenericParam { constraint, .. } = expected {
                    // S2-D6: float literal only allowed when constraint is Float
                    if constraint.map(|c| self.interner.resolve(c)) == Some("Float") {
                        return self.record_expr_ty(*span, expected.clone());
                    }
                    self.error(
                        "E0403",
                        "float literal is only valid for Float-constrained generic type",
                        *span,
                    );
                    return Type::Error;
                }
                match width {
                    Some(FloatWidth::F32) => {
                        if *expected == Type::F32 {
                            return self.record_expr_ty(*span, Type::F32);
                        }
                        self.error("E0403", format!("expected '{expected}', found 'f32'"), *span);
                        Type::Error
                    }
                    Some(FloatWidth::F64) => {
                        if *expected == Type::F64 {
                            return self.record_expr_ty(*span, Type::F64);
                        }
                        self.error("E0403", format!("expected '{expected}', found 'f64'"), *span);
                        Type::Error
                    }
                    None => {
                        if expected.is_float() {
                            return self.record_expr_ty(*span, expected.clone());
                        }
                        self.error(
                            "E0403",
                            format!("expected '{expected}', found float literal"),
                            *span,
                        );
                        Type::Error
                    }
                }
            }
            Expr::ArrayLit { elems, span } => match expected {
                Type::Array { elem, len } => {
                    if elems.len() != *len as usize {
                        self.error(
                            "E0403",
                            format!(
                                "array literal has {} elements, expected {}",
                                elems.len(),
                                len
                            ),
                            *span,
                        );
                    }
                    for e in elems {
                        self.check_expr(e, elem, scopes);
                    }
                    self.record_expr_ty(*span, expected.clone())
                }
                _ => {
                    self.error(
                        "E0403",
                        format!("expected '{expected}', found array literal"),
                        *span,
                    );
                    Type::Error
                }
            },
            _ => {
                let actual = self.infer_expr(expr, scopes);
                if actual == Type::Error {
                    return Type::Error;
                }
                if actual == Type::IntLiteral && expected.is_int() {
                    return self.record_expr_ty(expr.span(), expected.clone());
                }
                if actual == Type::FloatLiteral && expected.is_float() {
                    return self.record_expr_ty(expr.span(), expected.clone());
                }
                if actual != *expected {
                    self.error(
                        "E0403",
                        format!("type mismatch: expected '{expected}', found '{actual}'"),
                        expr.span(),
                    );
                    return Type::Error;
                }
                actual
            }
        }
    }

    fn infer_expr(&mut self, expr: &Expr, scopes: &[HashMap<Sym, VarInfo>]) -> Type {
        match expr {
            Expr::Int { span, .. } => self.record_expr_ty(*span, Type::IntLiteral),
            Expr::Float { width, span, .. } => {
                let t = match width {
                    Some(FloatWidth::F32) => Type::F32,
                    Some(FloatWidth::F64) => Type::F64,
                    None => Type::FloatLiteral,
                };
                self.record_expr_ty(*span, t)
            }
            Expr::Bool { span, .. } => self.record_expr_ty(*span, Type::Bool),
            Expr::Str { span, .. } => {
                self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
                self.record_expr_ty(*span, Type::String)
            }
            Expr::ByteStr { span, .. } => {
                // Static ROM byte slice — zero allocation, @realtime safe!
                self.uses_pointermath = true;
                self.record_expr_ty(*span, Type::Span(Box::new(Type::U8)))
            }
            Expr::StrInterp { parts, span } => {
                self.uses_sysutils = true;
                self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
                for part in parts {
                    if let StrInterpPart::Expr { expr, spec } = part {
                        let ety = self.infer_expr(expr, scopes);
                        if ety != Type::Error
                            && ety != Type::String
                            && ety != Type::Bool
                            && !ety.is_numeric()
                            && !matches!(ety, Type::IntLiteral | Type::FloatLiteral)
                        {
                            self.error(
                                "E0403",
                                "string interpolation supports String, bool, and numeric expressions",
                                expr.span(),
                            );
                        }
                        if let Some(sp_sym) = spec {
                            let sp_str = self.interner.resolve(*sp_sym);
                            let valid = (sp_str.starts_with('.')
                                && sp_str.ends_with('f')
                                && sp_str[1..sp_str.len() - 1]
                                    .chars()
                                    .all(|c| c.is_ascii_digit())
                                && sp_str.len() >= 3)
                                || (sp_str.starts_with('0')
                                    && sp_str.ends_with('d')
                                    && sp_str[1..sp_str.len() - 1]
                                        .chars()
                                        .all(|c| c.is_ascii_digit())
                                    && sp_str.len() >= 3)
                                || sp_str == "x"
                                || sp_str == "X";
                            if !valid {
                                self.error(
                                    "E0403",
                                    format!(
                                        "unsupported format specifier ':{sp_str}' (supported: :.Nf, :0Nd, :x, :X)"
                                    ),
                                    expr.span(),
                                );
                            }
                        }
                    }
                }
                self.record_expr_ty(*span, Type::String)
            }
            Expr::Ident { name, span } => {
                if let Some(info) = self.lookup_var(*name, scopes) {
                    if !info.initialized {
                        self.error(
                            "E0425",
                            format!(
                                "variable '{}' used before initialization",
                                self.interner.resolve(*name)
                            ),
                            *span,
                        );
                    }
                    if info.ty == Type::String {
                        self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
                    }
                    return self.record_expr_ty(*span, info.ty.clone());
                }
                if self.current_const_params.contains(name)
                    || self.current_const_subst.contains_key(name)
                {
                    return self.record_expr_ty(*span, Type::IntLiteral);
                }
                if let Some(ft) = self.lookup_self_field(*name) {
                    if ft == Type::String {
                        self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
                    }
                    return self.record_expr_ty(*span, ft);
                }
                if let Some(ty) = self.global_types.get(name).cloned() {
                    if self.current_is_realtime
                        && !self.suppress_shared_read
                        && self.global_shared.contains(name)
                        && !self.global_shared_sync_struct(*name)
                    {
                        self.error(
                            "E0453",
                            format!(
                                "@realtime function reads @shared global '{}' directly; use atomic_* helpers with '&'",
                                self.interner.resolve(*name)
                            ),
                            *span,
                        );
                    }
                    return self.record_expr_ty(*span, ty);
                }
                self.error(
                    "E0401",
                    format!("undefined identifier '{}'", self.interner.resolve(*name)),
                    *span,
                );
                Type::Error
            }
            Expr::Unary { op, operand, span } => match op {
                UnOp::Neg => {
                    let t = self.infer_expr(operand, scopes);
                    if t == Type::Error
                        || t.is_numeric()
                        || matches!(t, Type::IntLiteral | Type::FloatLiteral | Type::GenericParam { .. })
                    {
                        self.record_expr_ty(*span, t)
                    } else {
                        self.error("E0403", format!("cannot negate type '{t}'"), *span);
                        Type::Error
                    }
                }
                UnOp::Not => {
                    self.check_expr(operand, &Type::Bool, scopes);
                    self.record_expr_ty(*span, Type::Bool)
                }
                UnOp::BitNot => {
                    let t = self.infer_expr(operand, scopes);
                    if t.is_int() || t == Type::IntLiteral || t == Type::Error {
                        self.record_expr_ty(*span, t)
                    } else {
                        self.error("E0403", format!("cannot bitwise-not type '{t}'"), *span);
                        Type::Error
                    }
                }
                UnOp::Addr => {
                    self.error("E0429", "'&' only allowed for inout arguments or 'as dyn I'", *span);
                    Type::Error
                }
            },
            Expr::Binary { op, lhs, rhs, span } => match op {
                BinOp::And | BinOp::Or => {
                    self.check_expr(lhs, &Type::Bool, scopes);
                    self.check_expr(rhs, &Type::Bool, scopes);
                    if expr_contains_propagate(rhs) {
                        self.error(
                            "E0403",
                            "'?' cannot appear in the right-hand side of '&&'/'||' (early return would be unconditional)",
                            *span,
                        );
                    }
                    self.record_expr_ty(*span, Type::Bool)
                }
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => {
                    let tl = self.infer_expr(lhs, scopes);
                    let tr = self.infer_expr(rhs, scopes);
                    if tl == Type::Error || tr == Type::Error {
                        return self.record_expr_ty(*span, Type::Bool);
                    }
                    if tl == Type::String || tr == Type::String {
                        self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
                    }
                    if tl == Type::IntLiteral && tr.is_int() {
                        self.check_expr(lhs, &tr, scopes);
                    } else if tr == Type::IntLiteral && tl.is_int() {
                        self.check_expr(rhs, &tl, scopes);
                    } else if tl == Type::FloatLiteral && tr.is_float() {
                        self.check_expr(lhs, &tr, scopes);
                    } else if tr == Type::FloatLiteral && tl.is_float() {
                        self.check_expr(rhs, &tl, scopes);
                    } else if tl != tr {
                        self.error(
                            "E0403",
                            format!("cannot compare '{tl}' and '{tr}'"),
                            *span,
                        );
                    }
                    self.record_expr_ty(*span, Type::Bool)
                }
                BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Div
                | BinOp::Mod
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::Shl
                | BinOp::Shr => {
                    let tl = self.infer_expr(lhs, scopes);
                    let tr = self.infer_expr(rhs, scopes);
                    if tl == Type::Error || tr == Type::Error {
                        return Type::Error;
                    }
                    if *op == BinOp::Add && tl == Type::String && tr == Type::String {
                        self.add_effect(EffectSet::STRING_OP.union(EffectSet::ALLOC));
                        return self.record_expr_ty(*span, Type::String);
                    }
                    let common = if tl == Type::IntLiteral && tr.is_int() {
                        self.check_expr(lhs, &tr, scopes);
                        tr
                    } else if tr == Type::IntLiteral && tl.is_int() {
                        self.check_expr(rhs, &tl, scopes);
                        tl
                    } else if tl == Type::FloatLiteral && tr.is_float() {
                        self.check_expr(lhs, &tr, scopes);
                        tr
                    } else if tr == Type::FloatLiteral && tl.is_float() {
                        self.check_expr(rhs, &tl, scopes);
                        tl
                    } else if tl == tr {
                        tl
                    } else {
                        self.error(
                            "E0403",
                            format!("binary operand type mismatch: '{tl}' vs '{tr}'"),
                            *span,
                        );
                        return Type::Error;
                    };
                    if let Type::GenericParam { constraint, .. } = &common {
                        let allowed = matches!(
                            constraint.map(|c| self.interner.resolve(c)),
                            Some("Numeric" | "Integer" | "SignedInt" | "UnsignedInt" | "Float")
                        );
                        if !allowed {
                            self.error("E0419", "generic type constraint does not support arithmetic", *span);
                            return Type::Error;
                        }
                    }
                    if *op == BinOp::Div && common.is_int() {
                        self.error(
                            "E0403",
                            "'/' is float-only; use idiv(a, b) for integers",
                            *span,
                        );
                        return Type::Error;
                    }
                    if *op == BinOp::Mod && !common.is_int() && common != Type::IntLiteral {
                        self.error("E0403", "'%' requires integer operands", *span);
                        return Type::Error;
                    }
                    self.record_expr_ty(*span, common)
                }
                BinOp::Coalesce => {
                    let tl = self.infer_expr(lhs, scopes);
                    match tl {
                        Type::Optional(inner) => {
                            self.check_expr(rhs, &inner, scopes);
                            if expr_contains_propagate(rhs) {
                                self.error(
                                    "E0403",
                                    "'?' cannot appear in the right-hand side of '??' (early return would be unconditional)",
                                    *span,
                                );
                            }
                            self.record_expr_ty(*span, *inner)
                        }
                        Type::Error => Type::Error,
                        other => {
                            self.error(
                                "E0403",
                                format!("'??' requires Optional left operand, found '{other}'"),
                                *span,
                            );
                            Type::Error
                        }
                    }
                }
            },
            Expr::Unwrap { operand, span } => {
                let t = self.infer_expr(operand, scopes);
                match t {
                    Type::Optional(inner) => self.record_expr_ty(*span, *inner),
                    Type::Error => Type::Error,
                    other => {
                        self.error(
                            "E0403",
                            format!("'!' requires Optional operand, found '{other}'"),
                            *span,
                        );
                        Type::Error
                    }
                }
            }
            Expr::Propagate { operand, span } => {
                let t = self.infer_expr(operand, scopes);
                let ret = self.current_ret.clone();
                match t {
                    Type::Result { ok, err } => match ret {
                        Type::Result { err: ret_err, .. } if ret_err == err => {
                            self.record_expr_ty(*span, *ok)
                        }
                        _ => {
                            self.error(
                                "E0403",
                                format!(
                                    "'?' on Result<{ok}, {err}> requires the enclosing function to return Result<_, {err}>"
                                ),
                                *span,
                            );
                            Type::Error
                        }
                    },
                    Type::Optional(inner) => match ret {
                        Type::Optional(_) => self.record_expr_ty(*span, *inner),
                        _ => {
                            self.error(
                                "E0403",
                                format!(
                                    "'?' on Optional<{inner}> requires the enclosing function to return an Optional type"
                                ),
                                *span,
                            );
                            Type::Error
                        }
                    },
                    Type::Error => Type::Error,
                    other => {
                        self.error(
                            "E0403",
                            format!("'?' requires Result or Optional operand, found '{other}'"),
                            *span,
                        );
                        Type::Error
                    }
                }
            }
            Expr::Call {
                callee,
                generics,
                args,
                span,
            } => self.infer_call(callee, generics, args, *span, scopes),
            Expr::Member { base, name, span } => {
                if let Expr::Ident { name: uname, .. } = base.as_ref() {
                    let unit_str = self.interner.resolve(*uname);
                    if let Some(imp) = self.ctx.imports.get(unit_str) {
                        if let Some(gty) = imp.pub_globals.get(name) {
                            return self.record_expr_ty(*span, gty.clone());
                        }
                        if imp.priv_names.contains(name) {
                            self.error(
                                "E0442",
                                format!(
                                    "symbol '{}' in unit '{unit_str}' is private",
                                    self.interner.resolve(*name)
                                ),
                                *span,
                            );
                            return Type::Error;
                        }
                        self.error(
                            "E0401",
                            format!(
                                "symbol '{}' not found in unit '{unit_str}'",
                                self.interner.resolve(*name)
                            ),
                            *span,
                        );
                        return Type::Error;
                    }
                }
                if let Expr::Ident { name: ename, .. } = base.as_ref() {
                    if let Some(edef) = self.enums.get(ename).cloned() {
                        if let Some((_, payload)) = edef.cases.iter().find(|(cn, _)| cn == name) {
                            if !payload.is_empty() {
                                self.error("E0403", "enum case requires payload arguments", *span);
                                return Type::Error;
                            }
                            return self.record_expr_ty(*span, Type::Enum(*ename));
                        }
                        self.error(
                            "E0401",
                            format!("unknown enum case '{}'", self.interner.resolve(*name)),
                            *span,
                        );
                        return Type::Error;
                    }
                }
                let base_ty = self.infer_expr(base, scopes);
                match base_ty {
                    Type::Span(_) | Type::DynArray(_) | Type::String
                        if self.interner.resolve(*name) == "len" =>
                    {
                        return self.record_expr_ty(*span, Type::I32);
                    }
                    Type::String if self.interner.resolve(*name) == "is_empty" => {
                        return self.record_expr_ty(*span, Type::Bool);
                    }
                    Type::Array { len: _, .. } | Type::ParamArray { .. } if self.interner.resolve(*name) == "len" => {
                        return self.record_expr_ty(*span, Type::I32);
                    }
                    Type::StructParam { base: st_sym, fields, .. } => {
                        if self.opaque_struct_field_error(st_sym, *name, *span) {
                            return Type::Error;
                        }
                        if let Some((_, ft)) = fields.iter().find(|(fn_, _)| fn_ == name) {
                            return self.record_expr_ty(*span, ft.clone());
                        }
                        self.error(
                            "E0401",
                            format!("unknown field '{}'", self.interner.resolve(*name)),
                            *span,
                        );
                        Type::Error
                    }
                    Type::StructMono { base: st_sym, fields, .. } => {
                        if self.opaque_struct_field_error(st_sym, *name, *span) {
                            return Type::Error;
                        }
                        if let Some((_, ft)) = fields.iter().find(|(fn_, _)| fn_ == name) {
                            return self.record_expr_ty(*span, ft.clone());
                        }
                        self.error(
                            "E0401",
                            format!("unknown field '{}'", self.interner.resolve(*name)),
                            *span,
                        );
                        Type::Error
                    }
                    Type::Struct(st_sym) => {
                        if self.opaque_struct_field_error(st_sym, *name, *span) {
                            return Type::Error;
                        }
                        if let Some(def) = self.structs.get(&st_sym) {
                            if let Some((_, ft)) = def.fields.iter().find(|(fn_, _)| fn_ == name) {
                                return self.record_expr_ty(*span, ft.clone());
                            }
                        }
                        self.error(
                            "E0401",
                            format!("unknown field '{}'", self.interner.resolve(*name)),
                            *span,
                        );
                        Type::Error
                    }
                    Type::Error => Type::Error,
                    other => {
                        self.error("E0403", format!("type '{other}' has no members"), *span);
                        Type::Error
                    }
                }
            }
            Expr::Index { base, index, span } => {
                let base_ty = self.infer_expr(base, scopes);
                if let Expr::Range { start, end, inclusive, .. } = index.as_ref() {
                    if *inclusive {
                        self.error("E0403", "slicing requires half-open range '..<'", index.span());
                    }
                    self.check_expr(start, &Type::I32, scopes);
                    self.check_expr(end, &Type::I32, scopes);
                    match base_ty {
                        Type::Array { elem, .. } | Type::ParamArray { elem, .. } | Type::Span(elem) | Type::DynArray(elem) => {
                            self.uses_pointermath = true;
                            return self.record_expr_ty(*span, Type::Span(elem));
                        }
                        Type::Error => return Type::Error,
                        other => {
                            self.error("E0403", format!("cannot slice '{other}'"), *span);
                            return Type::Error;
                        }
                    }
                }
                self.check_expr(index, &Type::I32, scopes);
                match base_ty {
                    Type::Array { elem, .. } | Type::ParamArray { elem, .. } | Type::Span(elem) | Type::DynArray(elem) => {
                        self.record_expr_ty(*span, *elem)
                    }
                    Type::Error => Type::Error,
                    other => {
                        self.error("E0403", format!("cannot index into '{other}'"), *span);
                        Type::Error
                    }
                }
            }
            Expr::Cast { expr, ty, span } => {
                let dst_ty = self.resolve_type(ty);
                // &x as dyn I
                if let Type::DynInterface(isym) = dst_ty {
                    match expr.as_ref() {
                        Expr::Unary {
                            op: UnOp::Addr,
                            operand,
                            span: addr_sp,
                        } => {
                            if !self.is_mutable_lvalue(operand, scopes) {
                                self.error(
                                    "E0429",
                                    "'&' for 'as dyn' requires a mutable lvalue (var/inout)",
                                    *addr_sp,
                                );
                            }
                            let op_ty = self.infer_expr(operand, scopes);
                            let ssym_opt = match &op_ty {
                                Type::Struct(s) => Some(*s),
                                Type::StructMono { base, .. } => Some(*base),
                                _ => None,
                            };
                            if let Some(ssym) = ssym_opt {
                                let conforms = self
                                    .structs
                                    .get(&ssym)
                                    .map(|s| s.ifaces.contains(&isym))
                                    .unwrap_or(false);
                                if !conforms {
                                    self.error(
                                        "E0417",
                                        format!(
                                            "struct '{}' does not implement interface '{}'",
                                            self.interner.resolve(ssym),
                                            self.interner.resolve(isym)
                                        ),
                                        *span,
                                    );
                                } else {
                                    if let Type::StructMono {
                                        type_args: ta,
                                        args: ca,
                                        ..
                                    } = &op_ty
                                    {
                                        if let Some(idef) = self.interfaces.get(&isym).cloned() {
                                            for im in &idef.methods {
                                                let has = self
                                                    .structs
                                                    .get(&ssym)
                                                    .and_then(|s| s.methods.get(&im.name))
                                                    .map(|m| m.gen_order.is_empty())
                                                    .unwrap_or(false);
                                                if has {
                                                    self.instantiate_mono_method(
                                                        ssym,
                                                        im.name,
                                                        ta.clone(),
                                                        ca.clone(),
                                                        Vec::new(),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    self.dyn_casts
                                        .insert((span.lo, span.hi), (op_ty.clone(), isym));
                                    if let Some(fk) = self.current_fn.clone() {
                                        self.fn_dyn_casts.insert(
                                            (fk, span.lo, span.hi),
                                            (op_ty.clone(), isym),
                                        );
                                    }
                                }
                            } else if op_ty != Type::Error {
                                self.error("E0417", "only structs can be cast to dyn interface", *span);
                            }
                            return self.record_expr_ty(*span, Type::DynInterface(isym));
                        }
                        _ => {
                            self.error("E0429", "casting to 'dyn' requires '&' lvalue", *span);
                            return Type::Error;
                        }
                    }
                }

                let src_ty = self.infer_expr(expr, scopes);
                if src_ty == Type::Error || dst_ty == Type::Error {
                    return Type::Error;
                }
                if (src_ty.is_numeric()
                    || matches!(src_ty, Type::IntLiteral | Type::FloatLiteral))
                    && dst_ty.is_numeric()
                {
                    self.record_expr_ty(*span, dst_ty)
                } else {
                    self.error("E0423", format!("cannot cast '{src_ty}' as '{dst_ty}'"), *span);
                    Type::Error
                }
            }
            Expr::ArrayLit { elems, span } => {
                if elems.is_empty() {
                    self.error("E0416", "empty array literal requires type annotation", *span);
                    return Type::Error;
                }
                let first = self.infer_expr(&elems[0], scopes);
                self.check_borrow_escape(&elems[0], &first, elems[0].span(), scopes);
                for e in &elems[1..] {
                    let elem_ty = self.check_expr(e, &first, scopes);
                    self.check_borrow_escape(e, &elem_ty, e.span(), scopes);
                }
                self.record_expr_ty(
                    *span,
                    Type::Array {
                        elem: Box::new(first),
                        len: elems.len() as u32,
                    },
                )
            }
            Expr::FnLit {
                params,
                ret,
                body,
                span,
            } => {
                // L2: pure non-capturing function pointer; check body with EMPTY outer local scopes!
                let mut resolved_params = Vec::new();
                let mut param_tys = Vec::new();
                let mut fn_scope = HashMap::new();
                for p in params {
                    let pt = self.resolve_type(&p.ty);
                    param_tys.push(pt.clone());
                    resolved_params.push((p.name, p.passing, pt.clone()));
                    fn_scope.insert(
                        p.name,
                        VarInfo {
                            borrow_origin: None,
                            match_origin: None,
                            decl_id: 0,
                            ty: pt,
                            mutable: p.passing == Passing::InOut,
                            is_loop_var: false,
                            initialized: true,
                        },
                    );
                }
                let ret_ty = ret
                    .as_ref()
                    .map(|r| self.resolve_type(r))
                    .unwrap_or(Type::Unit);

                let id = self.fn_lits.len();
                let fn_key = FnKey::FnLit(id);
                let saved_fn = self.current_fn.clone();
                let saved_ret = self.current_ret.clone();
                let saved_struct = self.current_struct;
                let saved_mut = self.current_mutating;
                let saved_rt = self.current_is_realtime;
                let prev_diag_len = self.diags.len();

                self.current_fn = Some(fn_key.clone());
                self.current_ret = ret_ty.clone();
                self.current_struct = None;
                self.current_mutating = false;
                self.current_is_realtime = false;

                let mut empty_outer = vec![fn_scope];
                let borrow_saved = self.borrow_enter(body);
                let _ = self.check_block(body, &mut empty_outer);
                self.borrow_exit(borrow_saved);

                // If any E0401 inside FnLit matched an outer local variable, retag as E0436 (capture forbidden)
                for d in &mut self.diags[prev_diag_len..] {
                    if d.code == "E0401" {
                        for sc in scopes {
                            for &outer_sym in sc.keys() {
                                let outer_name = self.interner.resolve(outer_sym);
                                if d.message.contains(&format!("'{outer_name}'")) {
                                    d.code = "E0436";
                                    d.message = format!(
                                        "fn literal cannot capture local variable '{outer_name}'; use struct + dyn interface"
                                    );
                                    break;
                                }
                            }
                        }
                    }
                }

                let direct_eff = self
                    .fn_direct_effects
                    .get(&fn_key)
                    .copied()
                    .unwrap_or(EffectSet::NONE);
                let is_rt = !direct_eff.has_rt_forbidden();

                self.current_fn = saved_fn;
                self.current_ret = saved_ret;
                self.current_struct = saved_struct;
                self.current_mutating = saved_mut;
                self.current_is_realtime = saved_rt;

                let name = format!("_fn_{id}");
                self.fn_lit_names.insert((span.lo, span.hi), name.clone());
                self.fn_lits.push(HoistedFnLit {
                    id,
                    name,
                    params: resolved_params,
                    ret: ret_ty.clone(),
                    body: body.clone(),
                    is_realtime: is_rt,
                });

                self.record_expr_ty(
                    *span,
                    Type::FuncPtr {
                        is_realtime: is_rt,
                        params: param_tys,
                        ret: Box::new(ret_ty),
                    },
                )
            }
            Expr::Range { .. } | Expr::Error(_) => Type::Error,
        }
    }

    fn infer_call(
        &mut self,
        callee: &Expr,
        generics: &[TypeExpr],
        args: &[Arg],
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Type {
        // 1. Struct literal constructor
        if let Expr::Ident { name, .. } = callee {
            if let Some(sdef) = self.structs.get(name).cloned() {
                if self.imported_opaque_struct(*name) {
                    self.error(
                        "E0442",
                        format!(
                            "opaque struct '{}' cannot be constructed outside its defining unit",
                            self.interner.resolve(*name)
                        ),
                        span,
                    );
                    return self.record_expr_ty(span, Type::Error);
                }
                let result_ty = self.resolve_struct_instance(*name, &sdef, generics, span);
                if result_ty == Type::Error {
                    return self.record_expr_ty(span, Type::Error);
                }
                let check_fields: Vec<(Sym, Type)> = match &result_ty {
                    Type::StructMono { fields, .. } | Type::StructParam { fields, .. } => {
                        fields.clone()
                    }
                    _ => sdef.fields.clone(),
                };
                if args.len() != check_fields.len() {
                    self.error(
                        "E0403",
                        format!(
                            "struct '{}' expects {} fields, found {}",
                            self.interner.resolve(*name),
                            check_fields.len(),
                            args.len()
                        ),
                        span,
                    );
                    return self.record_expr_ty(span, result_ty);
                }
                let mut seen_fields: HashSet<Sym> = HashSet::new();
                for arg in args {
                    match arg.label {
                        Some(lbl) => {
                            if let Some((_, ft)) = check_fields.iter().find(|(fn_, _)| *fn_ == lbl) {
                                if !seen_fields.insert(lbl) {
                                    self.error("E0403", "duplicate field in struct literal", arg.span);
                                }
                                let arg_ty = self.check_expr(&arg.value, ft, scopes);
                                self.check_borrow_escape(&arg.value, &arg_ty, arg.span, scopes);
                            } else {
                                self.error(
                                    "E0403",
                                    format!("unknown field '{}'", self.interner.resolve(lbl)),
                                    arg.span,
                                );
                            }
                        }
                        None => {
                            self.error("E0403", "struct literal requires field labels", arg.span);
                        }
                    }
                }
                return self.record_expr_ty(span, result_ty);
            }
        }

        // 2. Unit-qualified call / Enum payload constructor / Struct method / Dyn method / Generic interface method
        if let Expr::Member { base, name, .. } = callee {
            if let Expr::Ident { name: uname, .. } = base.as_ref() {
                let unit_str = self.interner.resolve(*uname);
                if let Some(imp) = self.ctx.imports.get(unit_str).cloned() {
                    if let Some(ifunc) = imp.pub_funcs.get(name).cloned() {
                        return self.check_imported_call(
                            &unit_str, &ifunc, generics, args, span, scopes,
                        );
                    }
                    if imp.priv_names.contains(name) {
                        self.error(
                            "E0442",
                            format!(
                                "symbol '{}' in unit '{unit_str}' is private",
                                self.interner.resolve(*name)
                            ),
                            span,
                        );
                        return Type::Error;
                    }
                    self.error(
                        "E0401",
                        format!(
                            "symbol '{}' not found in unit '{unit_str}'",
                            self.interner.resolve(*name)
                        ),
                        span,
                    );
                    return Type::Error;
                }
            }
            if let Expr::Ident { name: ename, .. } = base.as_ref() {
                if let Some(edef) = self.enums.get(ename).cloned() {
                    if let Some((_, payload)) = edef.cases.iter().find(|(cn, _)| cn == name) {
                        if args.len() != payload.len() {
                            self.error("E0403", "enum payload argument count mismatch", span);
                        } else {
                            for (arg, pt) in args.iter().zip(payload.iter()) {
                                self.check_expr(&arg.value, pt, scopes);
                            }
                        }
                        return self.record_expr_ty(span, Type::Enum(*ename));
                    }
                    self.error("E0401", "unknown enum case", span);
                    return Type::Error;
                }
            }

            let base_ty = self.infer_expr(base, scopes);
            let mname = self.interner.resolve(*name);
            match base_ty.clone() {
                Type::String if mname == "bytes" => {
                    if !args.is_empty() {
                        self.error("E0403", "String.bytes() takes no arguments", span);
                        return Type::Error;
                    }
                    self.uses_pointermath = true;
                    self.set_call_target((span.lo, span.hi), CallTarget::StringBytes);
                    return self.record_expr_ty(span, Type::Span(Box::new(Type::U8)));
                }
                Type::String if mname == "c_str" => {
                    if !args.is_empty() {
                        self.error("E0403", "String.c_str() takes no arguments", span);
                        return Type::Error;
                    }
                    self.uses_pointermath = true;
                    self.set_call_target((span.lo, span.hi), CallTarget::StringCStr);
                    return self.record_expr_ty(span, Type::Ptr(Box::new(Type::U8)));
                }
                Type::Array { elem, len } if mname == "span" => {
                    self.uses_pointermath = true;
                    self.set_call_target(
                        (span.lo, span.hi),
                        CallTarget::SpanFromArray {
                            elem: (*elem).clone(),
                            len,
                        },
                    );
                    return self.record_expr_ty(span, Type::Span(elem));
                }
                Type::Span(elem) if mname == "ptr" => {
                    self.uses_pointermath = true;
                    self.set_call_target(
                        (span.lo, span.hi),
                        CallTarget::SpanPtr {
                            elem: (*elem).clone(),
                        },
                    );
                    let res = if self.is_mutable_lvalue(base, scopes) {
                        Type::MutPtr(elem)
                    } else {
                        Type::Ptr(elem)
                    };
                    return self.record_expr_ty(span, res);
                }
                Type::Arena => match mname {
                    "alloc" => {
                        if generics.len() != 1 || args.len() != 1 {
                            self.error("E0403", "arena.alloc<T>(n) expects 1 type arg and 1 count arg", span);
                            return Type::Error;
                        }
                        if !self.is_mutable_lvalue(base, scopes) {
                            self.error("E0427", "cannot call mutating arena.alloc on immutable Arena", span);
                        }
                        let elem = self.resolve_type(&generics[0]);
                        self.check_expr(&args[0].value, &Type::I32, scopes);
                        self.uses_pointermath = true;
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::ArenaAlloc { elem: elem.clone() },
                        );
                        return self.record_expr_ty(span, Type::Span(Box::new(elem)));
                    }
                    "reset" => {
                        if !self.is_mutable_lvalue(base, scopes) {
                            self.error("E0427", "cannot call mutating arena.reset on immutable Arena", span);
                        }
                        let backing = self.root_and_decl(base, scopes);
                        self.check_borrow_mutation(backing, span, scopes);
                        self.set_call_target((span.lo, span.hi), CallTarget::ArenaReset);
                        return self.record_expr_ty(span, Type::Unit);
                    }
                    "claim" => {
                        if !self.is_mutable_lvalue(base, scopes) {
                            self.error("E0427", "cannot call mutating arena.claim on immutable Arena", span);
                        }
                        self.set_call_target((span.lo, span.hi), CallTarget::ArenaClaim);
                        return self.record_expr_ty(span, Type::Unit);
                    }
                    "remaining" => {
                        self.set_call_target((span.lo, span.hi), CallTarget::ArenaRemaining);
                        return self.record_expr_ty(span, Type::I32);
                    }
                    _ => {
                        self.error("E0401", format!("unknown Arena method '{mname}'"), span);
                        return Type::Error;
                    }
                },
                Type::Ptr(elem) | Type::MutPtr(elem) => {
                    let is_mut_ptr = matches!(base_ty, Type::MutPtr(_));
                    match mname {
                        "read" => {
                            if !self.in_unsafe {
                                self.error("E0437", "pointer read() requires an unsafe block", span);
                            }
                            self.set_call_target((span.lo, span.hi), CallTarget::PtrRead);
                            return self.record_expr_ty(span, *elem);
                        }
                        "write" => {
                            if !self.in_unsafe {
                                self.error("E0437", "pointer write() requires an unsafe block", span);
                            }
                            if !is_mut_ptr {
                                self.error("E0427", "cannot write through read-only Ptr<T>; use MutPtr<T>", span);
                            }
                            if args.len() != 1 {
                                self.error("E0403", "write() expects 1 argument", span);
                            } else {
                                self.check_expr(&args[0].value, &elem, scopes);
                            }
                            self.set_call_target((span.lo, span.hi), CallTarget::PtrWrite);
                            return self.record_expr_ty(span, Type::Unit);
                        }
                        "add" => {
                            if !self.in_unsafe {
                                self.error("E0437", "pointer add() requires an unsafe block", span);
                            }
                            if args.len() != 1 {
                                self.error("E0403", "add() expects 1 i32 offset", span);
                            } else {
                                self.check_expr(&args[0].value, &Type::I32, scopes);
                            }
                            self.set_call_target((span.lo, span.hi), CallTarget::PtrAdd);
                            return self.record_expr_ty(span, base_ty);
                        }
                        "is_null" => {
                            self.set_call_target((span.lo, span.hi), CallTarget::PtrIsNull);
                            return self.record_expr_ty(span, Type::Bool);
                        }
                        _ => {
                            self.error("E0401", format!("unknown pointer method '{mname}'"), span);
                            return Type::Error;
                        }
                    }
                }
                Type::DynArray(elem) => match mname {
                    "push" => {
                        self.add_effect(EffectSet::ALLOC);
                        if !self.is_mutable_lvalue(base, scopes) {
                            self.error("E0427", "cannot push to immutable dynamic array", span);
                        }
                        let backing = self.root_and_decl(base, scopes);
                        self.check_borrow_mutation(backing, span, scopes);
                        if args.len() != 1 {
                            self.error("E0403", "push() expects 1 argument", span);
                        } else {
                            self.check_expr(&args[0].value, &elem, scopes);
                        }
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::DynArrPush { elem: (*elem).clone() },
                        );
                        return self.record_expr_ty(span, Type::Unit);
                    }
                    "resize" => {
                        self.add_effect(EffectSet::ALLOC);
                        if !self.is_mutable_lvalue(base, scopes) {
                            self.error("E0427", "cannot resize immutable dynamic array", span);
                        }
                        let backing = self.root_and_decl(base, scopes);
                        self.check_borrow_mutation(backing, span, scopes);
                        if args.len() != 1 {
                            self.error("E0403", "resize() expects 1 i32 length", span);
                        } else {
                            self.check_expr(&args[0].value, &Type::I32, scopes);
                        }
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::DynArrResize { elem: (*elem).clone() },
                        );
                        return self.record_expr_ty(span, Type::Unit);
                    }
                    "clear" => {
                        self.add_effect(EffectSet::ALLOC);
                        if !self.is_mutable_lvalue(base, scopes) {
                            self.error("E0427", "cannot clear immutable dynamic array", span);
                        }
                        let backing = self.root_and_decl(base, scopes);
                        self.check_borrow_mutation(backing, span, scopes);
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::DynArrClear { elem: (*elem).clone() },
                        );
                        return self.record_expr_ty(span, Type::Unit);
                    }
                    "clone" => {
                        self.add_effect(EffectSet::ALLOC);
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::DynArrClone { elem: (*elem).clone() },
                        );
                        return self.record_expr_ty(span, Type::DynArray(elem));
                    }
                    "span" => {
                        self.uses_pointermath = true;
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::DynArrSpan { elem: (*elem).clone() },
                        );
                        return self.record_expr_ty(span, Type::Span(elem));
                    }
                    _ => {
                        self.error("E0401", format!("unknown dynamic array method '{mname}'"), span);
                        return Type::Error;
                    }
                },
                Type::Struct(st_sym) => {
                    if let Some(msig) = self
                        .structs
                        .get(&st_sym)
                        .and_then(|s| s.methods.get(name))
                        .cloned()
                    {
                        if msig.is_mutating && !self.is_mutable_lvalue(base, scopes) {
                            self.error(
                                "E0427",
                                format!(
                                    "cannot call mutating method '{}' on immutable value",
                                    self.interner.resolve(*name)
                                ),
                                span,
                            );
                        }
                        if msig.gen_order.is_empty() {
                            self.note_call(FnKey::Method(st_sym, *name), span, scopes);
                            let imp_eff = self.imported_struct_method_effect(st_sym, *name, None);
                            self.add_effect(imp_eff);
                            if msig.is_mutating {
                                self.note_receiver_mut(base, scopes); self.check_receiver_aliasing(base, args, &msig.params, span, scopes);
                            }
                            self.check_call_args(&msig.params, args, span, scopes);
                            return self.record_expr_ty(span, msig.ret);
                        }
                        let empty_t = HashMap::new();
                        let empty_c = HashMap::new();
                        let method_args = match self.resolve_method_generic_args(
                            &msig, generics, args, scopes, span, &empty_t, &empty_c,
                        ) {
                            Some(a) => a,
                            None => return Type::Error,
                        };
                        let key = MonoMethodKey {
                            base: st_sym,
                            method: *name,
                            type_args: Vec::new(),
                            const_args: Vec::new(),
                            method_args: method_args.clone(),
                        };
                        self.note_call(FnKey::MonoMethod(key), span, scopes);
                        let (pname, iparams, iret) = self.instantiate_mono_method(
                            st_sym,
                            *name,
                            Vec::new(),
                            Vec::new(),
                            method_args,
                        );
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::Method {
                                name: pname,
                                is_realtime: msig.is_realtime,
                            },
                        );
                        if msig.is_mutating {
                            self.note_receiver_mut(base, scopes); self.check_receiver_aliasing(base, args, &iparams, span, scopes);
                        }
                        self.check_call_args(&iparams, args, span, scopes);
                        return self.record_expr_ty(span, iret);
                    }
                    // Check extension methods on this struct
                    if let Some(esig) = self.ext_methods.get(&(base_ty.clone(), *name)).cloned() {
                        if esig.is_mutating && !self.is_mutable_lvalue(base, scopes) {
                            self.error(
                                "E0427",
                                format!(
                                    "cannot call mutating extension method '{}' on immutable value",
                                    self.interner.resolve(*name)
                                ),
                                span,
                            );
                        }
                        self.note_call(FnKey::ExtMethod(base_ty.clone(), *name), span, scopes);
                        if esig.is_mutating {
                            self.note_receiver_mut(base, scopes); self.check_receiver_aliasing(base, args, &esig.params, span, scopes);
                        }
                        self.check_call_args(&esig.params, args, span, scopes);
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::ExtMethod {
                                mangled_name: esig.mangled_name,
                                is_realtime: esig.is_realtime,
                            },
                        );
                        return self.record_expr_ty(span, esig.ret);
                    }
                    self.error(
                        "E0401",
                        format!("unknown method '{}'", self.interner.resolve(*name)),
                        span,
                    );
                    return Type::Error;
                }
                Type::StructMono {
                    base: st_sym,
                    type_args: recv_targs,
                    args: cargs,
                    ..
                } => {
                    if let Some(msig) = self
                        .structs
                        .get(&st_sym)
                        .and_then(|s| s.methods.get(name))
                        .cloned()
                    {
                        if msig.is_mutating && !self.is_mutable_lvalue(base, scopes) {
                            self.error(
                                "E0427",
                                format!(
                                    "cannot call mutating method '{}' on immutable value",
                                    self.interner.resolve(*name)
                                ),
                                span,
                            );
                        }
                        let method_args = if msig.gen_order.is_empty() {
                            Vec::new()
                        } else {
                            let sdef = self.structs.get(&st_sym).cloned();
                            let (tmap, cmap) = match sdef.as_ref() {
                                Some(d) => {
                                    let tm: HashMap<Sym, Type> = d
                                        .type_params
                                        .iter()
                                        .cloned()
                                        .zip(recv_targs.iter().cloned())
                                        .collect();
                                    let cm: HashMap<Sym, u32> = d
                                        .const_params
                                        .iter()
                                        .cloned()
                                        .zip(cargs.iter().cloned())
                                        .collect();
                                    (tm, cm)
                                }
                                None => (HashMap::new(), HashMap::new()),
                            };
                            match self.resolve_method_generic_args(
                                &msig, generics, args, scopes, span, &tmap, &cmap,
                            ) {
                                Some(a) => a,
                                None => return Type::Error,
                            }
                        };
                        let key = MonoMethodKey {
                            base: st_sym,
                            method: *name,
                            type_args: recv_targs.clone(),
                            const_args: cargs.clone(),
                            method_args: method_args.clone(),
                        };
                        let imp_eff = self.imported_struct_method_effect(st_sym, *name, Some(&key));
                        self.add_effect(imp_eff);
                        self.note_call(FnKey::MonoMethod(key), span, scopes);
                        let (pname, iparams, iret) = self.instantiate_mono_method(
                            st_sym,
                            *name,
                            recv_targs.clone(),
                            cargs.clone(),
                            method_args.clone(),
                        );
                        if !method_args.is_empty() {
                            self.set_call_target(
                                (span.lo, span.hi),
                                CallTarget::Method {
                                    name: pname,
                                    is_realtime: msig.is_realtime,
                                },
                            );
                        }
                        if msig.is_mutating {
                            self.note_receiver_mut(base, scopes); self.check_receiver_aliasing(base, args, &iparams, span, scopes);
                        }
                        self.check_call_args(&iparams, args, span, scopes);
                        return self.record_expr_ty(span, iret);
                    }
                    if let Some(esig) = self.ext_methods.get(&(base_ty.clone(), *name)).cloned() {
                        if esig.is_mutating && !self.is_mutable_lvalue(base, scopes) {
                            self.error(
                                "E0427",
                                format!(
                                    "cannot call mutating extension method '{}' on immutable value",
                                    self.interner.resolve(*name)
                                ),
                                span,
                            );
                        }
                        self.note_call(FnKey::ExtMethod(base_ty.clone(), *name), span, scopes);
                        if esig.is_mutating {
                            self.note_receiver_mut(base, scopes); self.check_receiver_aliasing(base, args, &esig.params, span, scopes);
                        }
                        self.check_call_args(&esig.params, args, span, scopes);
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::ExtMethod {
                                mangled_name: esig.mangled_name,
                                is_realtime: esig.is_realtime,
                            },
                        );
                        return self.record_expr_ty(span, esig.ret);
                    }
                    self.error(
                        "E0401",
                        format!("unknown method '{}'", self.interner.resolve(*name)),
                        span,
                    );
                    return Type::Error;
                }
                Type::StructParam {
                    base: st_sym,
                    type_args: sp_targs,
                    params: sp_cparams,
                    ..
                } => {
                    // Template context (e.g. generic function body checked
                    // before monomorphization): validate against the
                    // template signature; concrete instantiation happens
                    // when the enclosing generic is instantiated.
                    if let Some(msig) = self
                        .structs
                        .get(&st_sym)
                        .and_then(|s| s.methods.get(name))
                        .cloned()
                    {
                        if msig.is_mutating && !self.is_mutable_lvalue(base, scopes) {
                            self.error(
                                "E0427",
                                format!(
                                    "cannot call mutating method '{}' on immutable value",
                                    self.interner.resolve(*name)
                                ),
                                span,
                            );
                        }
                        let sdef = self.structs.get(&st_sym).cloned();
                        let mut tmap: HashMap<Sym, Type> = HashMap::new();
                        let mut cmap: HashMap<Sym, u32> = HashMap::new();
                        if let Some(d) = sdef.as_ref() {
                            for (p, a) in d.type_params.iter().zip(sp_targs.iter()) {
                                tmap.insert(*p, a.clone());
                            }
                            for (p, a) in d.const_params.iter().zip(sp_cparams.iter()) {
                                if let Type::ConstValue(v) = a {
                                    cmap.insert(*p, *v);
                                }
                            }
                        }
                        let method_args = if msig.gen_order.is_empty() {
                            Vec::new()
                        } else {
                            match self.resolve_method_generic_args(
                                &msig, generics, args, scopes, span, &tmap, &cmap,
                            ) {
                                Some(a) => a,
                                None => return Type::Error,
                            }
                        };
                        if msig.gen_order.is_empty() {
                            self.note_call(FnKey::Method(st_sym, *name), span, scopes);
                        } else {
                            let method_const_names: HashSet<Sym> = msig
                                .const_generics
                                .iter()
                                .map(|(n, _)| *n)
                                .collect();
                            for (gname, garg) in msig.gen_order.iter().zip(method_args.iter()) {
                                if method_const_names.contains(gname) {
                                    if let Type::ConstValue(v) = garg {
                                        cmap.insert(*gname, *v);
                                    }
                                } else {
                                    tmap.insert(*gname, garg.clone());
                                }
                            }
                        }
                        let iparams: Vec<(Sym, Passing, Type)> = msig
                            .params
                            .iter()
                            .map(|(n, p, t)| {
                                (*n, *p, t.substitute(&tmap).substitute_consts(&cmap))
                            })
                            .collect();
                        let iret = msig.ret.substitute(&tmap).substitute_consts(&cmap);
                        if msig.is_mutating {
                            self.note_receiver_mut(base, scopes); self.check_receiver_aliasing(base, args, &iparams, span, scopes);
                        }
                        self.check_call_args(&iparams, args, span, scopes);
                        return self.record_expr_ty(span, iret);
                    }
                    self.error(
                        "E0401",
                        format!("unknown method '{}'", self.interner.resolve(*name)),
                        span,
                    );
                    return Type::Error;
                }
                Type::DynInterface(isym) => {
                    if let Some(im) = self
                        .interfaces
                        .get(&isym)
                        .and_then(|i| i.methods.iter().find(|m| m.name == *name))
                        .cloned()
                    {
                        // L4: calling non-@realtime dyn interface method inside @realtime fn -> E0301
                        if self.current_is_realtime && !im.is_realtime {
                            self.error(
                                "E0301",
                                format!(
                                    "dyn interface method '{}' is not marked @realtime",
                                    self.interner.resolve(*name)
                                ),
                                span,
                            );
                        }
                        self.add_effect(EffectSet::VIRTUAL_CALL);
                        self.note_unknown_call(span, scopes);
                        if im.is_mutating {
                            self.note_receiver_mut(base, scopes); self.check_receiver_aliasing(base, args, &im.params, span, scopes);
                        }
                        self.check_call_args(&im.params, args, span, scopes);
                        self.set_call_target(
                            (span.lo, span.hi),
                            CallTarget::DynMethod {
                                iface: isym,
                                method: *name,
                                is_realtime: im.is_realtime,
                            },
                        );
                        return self.record_expr_ty(span, im.ret);
                    }
                    self.error(
                        "E0401",
                        format!("unknown interface method '{}'", self.interner.resolve(*name)),
                        span,
                    );
                    return Type::Error;
                }
                Type::GenericParam {
                    constraint: Some(csym),
                    ..
                } => {
                    if let Some(im) = self
                        .interfaces
                        .get(&csym)
                        .and_then(|i| i.methods.iter().find(|m| m.name == *name))
                        .cloned()
                    {
                        if im.is_mutating {
                            self.note_receiver_mut(base, scopes); self.check_receiver_aliasing(base, args, &im.params, span, scopes);
                        }
                        self.check_call_args(&im.params, args, span, scopes);
                        return self.record_expr_ty(span, im.ret);
                    }
                    self.error(
                        "E0419",
                        format!(
                            "method '{}' not found on generic constraint '{}'",
                            self.interner.resolve(*name),
                            self.interner.resolve(csym)
                        ),
                        span,
                    );
                    return Type::Error;
                }
                Type::Error => return Type::Error,
                _ => {
                    self.error("E0401", "method call on non-struct/interface type", span);
                    return Type::Error;
                }
            }
        }

        // 3. Builtin functions: some, bitcast, fma, copy, idiv
        if let Expr::Ident { name, .. } = callee {
            match self.interner.resolve(*name) {
                "some" => {
                    if args.len() != 1 {
                        self.error("E0403", "some() expects 1 argument", span);
                        return Type::Error;
                    }
                    let inner = self.infer_expr(&args[0].value, scopes);
                    self.set_call_target(
                        (span.lo, span.hi),
                        CallTarget::BuiltinSome {
                            inner: inner.clone(),
                        },
                    );
                    return self.record_expr_ty(span, Type::Optional(Box::new(inner)));
                }
                "bitcast" => {
                    if generics.len() != 1 || args.len() != 1 {
                        self.error("E0423", "bitcast<T>(x) expects 1 type arg and 1 value arg", span);
                        return Type::Error;
                    }
                    let dst = self.resolve_type(&generics[0]);
                    let src = self.infer_expr(&args[0].value, scopes);
                    let valid = matches!(
                        (&dst, &src),
                        (Type::U32, Type::F32)
                            | (Type::F32, Type::U32)
                            | (Type::U64, Type::F64)
                            | (Type::F64, Type::U64)
                    );
                    if !valid {
                        self.error(
                            "E0423",
                            format!("unsupported bitcast from '{src}' to '{dst}'"),
                            span,
                        );
                        return Type::Error;
                    }
                    let pair = (dst.clone(), src.clone());
                    if !self.bitcasts.contains(&pair) {
                        self.bitcasts.push(pair);
                    }
                    self.set_call_target(
                        (span.lo, span.hi),
                        CallTarget::BuiltinBitcast {
                            dst: dst.clone(),
                            src,
                        },
                    );
                    return self.record_expr_ty(span, dst);
                }
                "fma" => {
                    // Default target is -CfSSE42; AVX2 is required for FMA3 -> E0413
                    self.error(
                        "E0413",
                        "fma() requires AVX2/FMA3 target (-CfAVX2); not available on SSE4.2",
                        span,
                    );
                    return Type::Error;
                }
                "copy" => {
                    if args.len() != 2 {
                        self.error("E0403", "copy(&dst, src) expects 2 arguments", span);
                        return Type::Error;
                    }
                    let dst_ty = match &args[0].value {
                        Expr::Unary {
                            op: UnOp::Addr,
                            operand,
                            span: asp,
                        } => {
                            if !self.is_mutable_lvalue(operand, scopes) {
                                self.error("E0429", "copy() destination must be a mutable lvalue", *asp);
                            }
                            self.infer_expr(operand, scopes)
                        }
                        _ => {
                            self.error("E0429", "copy() destination requires '&'", args[0].span);
                            return Type::Error;
                        }
                    };
                    let src_ty = self.infer_expr(&args[1].value, scopes);
                    if dst_ty != Type::Error && src_ty != Type::Error && dst_ty != src_ty {
                        self.error(
                            "E0423",
                            format!("copy() type mismatch: '{dst_ty}' vs '{src_ty}'"),
                            span,
                        );
                    }
                    self.set_call_target((span.lo, span.hi), CallTarget::BuiltinCopy);
                    return self.record_expr_ty(span, Type::Unit);
                }
                "idiv" => {
                    if args.len() != 2 {
                        self.error("E0403", "idiv(a, b) expects 2 arguments", span);
                        return Type::Error;
                    }
                    let tl = self.infer_expr(&args[0].value, scopes);
                    let tr = self.infer_expr(&args[1].value, scopes);
                    if !tl.is_int() || tl != tr {
                        self.error("E0403", "idiv() requires matching integer operands", span);
                        return Type::Error;
                    }
                    self.set_call_target((span.lo, span.hi), CallTarget::BuiltinIdiv);
                    return self.record_expr_ty(span, tl);
                }
                "thread_id" => {
                    if !args.is_empty() {
                        self.error("E0403", "thread_id() expects 0 arguments", span);
                        return Type::Error;
                    }
                    self.call_targets
                        .insert((span.lo, span.hi), CallTarget::BuiltinThreadId);
                    return self.record_expr_ty(span, Type::U64);
                }
                "rt_trap" => {
                    if !args.is_empty() {
                        self.error("E0403", "rt_trap() expects 0 arguments", span);
                        return Type::Error;
                    }
                    self.call_targets
                        .insert((span.lo, span.hi), CallTarget::BuiltinRtTrap);
                    return self.record_expr_ty(span, Type::Unit);
                }
                "Arena" => {
                    if args.len() != 1 {
                        self.error("E0403", "Arena(buf) expects 1 Span<u8> argument", span);
                        return Type::Error;
                    }
                    self.check_expr(&args[0].value, &Type::Span(Box::new(Type::U8)), scopes);
                    self.uses_pointermath = true;
                    self.set_call_target((span.lo, span.hi), CallTarget::ArenaInit);
                    return self.record_expr_ty(span, Type::Arena);
                }
                "span_from_raw" => {
                    if !self.in_unsafe {
                        self.error("E0437", "span_from_raw() requires an unsafe block", span);
                    }
                    if args.len() != 2 {
                        self.error("E0403", "span_from_raw(ptr, len) expects 2 arguments", span);
                        return Type::Error;
                    }
                    let pt = self.infer_expr(&args[0].value, scopes);
                    self.check_expr(&args[1].value, &Type::I32, scopes);
                    let elem = match pt {
                        Type::Ptr(e) | Type::MutPtr(e) => *e,
                        _ => {
                            self.error("E0403", "span_from_raw() expects Ptr<T> or MutPtr<T>", span);
                            return Type::Error;
                        }
                    };
                    self.uses_pointermath = true;
                    self.set_call_target(
                        (span.lo, span.hi),
                        CallTarget::SpanFromRaw { elem: elem.clone() },
                    );
                    return self.record_expr_ty(span, Type::Span(Box::new(elem)));
                }
                "min" | "max" => {
                    let is_min = self.interner.resolve(*name) == "min";
                    if args.len() != 2 {
                        self.error("E0403", "min/max expects 2 arguments", span);
                        return Type::Error;
                    }
                    let t1 = self.infer_expr(&args[0].value, scopes);
                    self.check_expr(&args[1].value, &t1, scopes);
                    self.set_call_target(
                        (span.lo, span.hi),
                        if is_min {
                            CallTarget::BuiltinMin
                        } else {
                            CallTarget::BuiltinMax
                        },
                    );
                    return self.record_expr_ty(span, t1);
                }
                "clamp" => {
                    if args.len() != 3 {
                        self.error("E0403", "clamp(x, lo, hi) expects 3 arguments", span);
                        return Type::Error;
                    }
                    let t1 = self.infer_expr(&args[0].value, scopes);
                    self.check_expr(&args[1].value, &t1, scopes);
                    self.check_expr(&args[2].value, &t1, scopes);
                    self.set_call_target((span.lo, span.hi), CallTarget::BuiltinClamp);
                    return self.record_expr_ty(span, t1);
                }
                "heap_alloc" => {
                    if generics.len() != 1 || !args.is_empty() {
                        self.error(
                            "E0423",
                            "heap_alloc<T>() expects 1 type arg and no value args",
                            span,
                        );
                        return Type::Error;
                    }
                    let elem = self.resolve_type(&generics[0]);
                    if elem == Type::Unit || elem == Type::Error {
                        self.error("E0423", "heap_alloc<T>() cannot allocate this type", span);
                        return Type::Error;
                    }
                    self.add_effect(EffectSet::ALLOC);
                    self.uses_pointermath = true;
                    self.set_call_target(
                        (span.lo, span.hi),
                        CallTarget::HeapAlloc { elem: elem.clone() },
                    );
                    return self.record_expr_ty(span, Type::MutPtr(Box::new(elem)));
                }
                "heap_free" => {
                    if generics.len() != 1 || args.len() != 1 {
                        self.error(
                            "E0423",
                            "heap_free<T>(p) expects 1 type arg and 1 value arg",
                            span,
                        );
                        return Type::Error;
                    }
                    if !self.in_unsafe {
                        self.error("E0437", "heap_free() requires an unsafe block", span);
                    }
                    let elem = self.resolve_type(&generics[0]);
                    let pt = Type::MutPtr(Box::new(elem.clone()));
                    self.check_expr(&args[0].value, &pt, scopes);
                    self.add_effect(EffectSet::ALLOC);
                    self.set_call_target(
                        (span.lo, span.hi),
                        CallTarget::HeapFree { elem },
                    );
                    return self.record_expr_ty(span, Type::Unit);
                }
                "heap_check_access" => {
                    if generics.len() != 1 || args.len() != 1 {
                        self.error(
                            "E0423",
                            "heap_check_access<T>(p) expects 1 type arg and 1 value arg",
                            span,
                        );
                        return Type::Error;
                    }
                    if !self.in_unsafe {
                        self.error(
                            "E0437",
                            "heap_check_access() requires an unsafe block",
                            span,
                        );
                    }
                    let elem = self.resolve_type(&generics[0]);
                    let pt = Type::MutPtr(Box::new(elem));
                    self.check_expr(&args[0].value, &pt, scopes);
                    self.set_call_target((span.lo, span.hi), CallTarget::HeapCheckAccess);
                    return self.record_expr_ty(span, Type::Unit);
                }
                "enable_ftz_daz" => {
                    self.set_call_target((span.lo, span.hi), CallTarget::BuiltinEnableFtzDaz);
                    return self.record_expr_ty(span, Type::Unit);
                }
                "print" | "println" | "eprint" | "eprintln" => {
                    let resolved = self.interner.resolve(*name);
                    let newline = resolved == "println" || resolved == "eprintln";
                    let stderr = resolved == "eprint" || resolved == "eprintln";
                    self.add_effect(EffectSet::IO);
                    for arg in args {
                        let aty = self.infer_expr(&arg.value, scopes);
                        if aty != Type::Error
                            && aty != Type::String
                            && aty != Type::Bool
                            && !aty.is_numeric()
                            && !matches!(aty, Type::IntLiteral | Type::FloatLiteral)
                        {
                            self.error(
                                "E0403",
                                "print/println/eprint/eprintln supports String, bool, and numeric arguments",
                                arg.span,
                            );
                        }
                    }
                    self.set_call_target(
                        (span.lo, span.hi),
                        CallTarget::BuiltinPrint { newline, stderr },
                    );
                    return self.record_expr_ty(span, Type::Unit);
                }
                _ => {
                    // Check if callee is a local/param FuncPtr variable!
                    if let Some(info) = self.lookup_var(*name, scopes).cloned() {
                        if let Type::FuncPtr {
                            is_realtime,
                            params,
                            ret,
                        } = info.ty
                        {
                            if self.current_is_realtime && !is_realtime {
                                self.error(
                                    "E0301",
                                    "cannot call non-@realtime function pointer in @realtime function",
                                    span,
                                );
                            }
                            if args.len() != params.len() {
                                self.error("E0403", "function pointer argument count mismatch", span);
                            } else {
                                for (arg, pt) in args.iter().zip(params.iter()) {
                                    self.check_expr(&arg.value, pt, scopes);
                                }
                            }
                            self.note_unknown_call(span, scopes);
                            self.set_call_target(
                                (span.lo, span.hi),
                                CallTarget::FnPtrCall { is_realtime },
                            );
                            return self.record_expr_ty(span, *ret);
                        }
                    }
                }
            }
        }

        // 4. Free function call (overload resolution + generic monomorphization)
        let fn_name = match callee {
            Expr::Ident { name, .. } => *name,
            _ => {
                self.error("E0403", "callee must be a function name", span);
                return Type::Error;
            }
        };
        let cands = match self.func_by_name.get(&fn_name).cloned() {
            Some(c) => c,
            None => {
                // Check imported public functions (unqualified)
                for imp in self.ctx.imports.values() {
                    if let Some(ifunc) = imp.pub_funcs.get(&fn_name).cloned() {
                        let owner = imp.name.clone();
                        return self.check_imported_call(
                            &owner, &ifunc, generics, args, span, scopes,
                        );
                    }
                    if imp.priv_names.contains(&fn_name) {
                        self.error(
                            "E0442",
                            format!(
                                "function '{}' in unit '{}' is private",
                                self.interner.resolve(fn_name),
                                imp.name
                            ),
                            span,
                        );
                        return Type::Error;
                    }
                }
                self.error(
                    "E0401",
                    format!("undefined function '{}'", self.interner.resolve(fn_name)),
                    span,
                );
                return Type::Error;
            }
        };

        let explicit_generics: Vec<Type> = generics.iter().map(|g| self.resolve_type(g)).collect();

        // Single non-generic candidate fast path (allows contextual literal checking)
        if cands.len() == 1
            && self.func_sigs[cands[0]].gen_order.is_empty()
            && explicit_generics.is_empty()
        {
            let fid = cands[0];
            let sig = self.func_sigs[fid].clone();
            self.note_call(FnKey::Free(fid), span, scopes);
            self.check_call_args(&sig.params, args, span, scopes);
            let target = self.free_call_target(fid, &sig);
            self.set_call_target((span.lo, span.hi), target);
            return self.record_expr_ty(span, sig.ret);
        }

        // Infer argument types for overload / generic unification
        let arg_tys: Vec<Type> = args
            .iter()
            .map(|a| match &a.value {
                Expr::Unary {
                    op: UnOp::Addr,
                    operand,
                    ..
                } => self.infer_expr(operand, scopes),
                e => self.infer_expr(e, scopes),
            })
            .collect();

        // Step 1: non-generic exact match (only if no explicit generics)
        if explicit_generics.is_empty() {
            let mut non_gen_matches = Vec::new();
            for &fid in &cands {
                let sig = &self.func_sigs[fid];
                if !sig.gen_order.is_empty() || sig.params.len() != arg_tys.len() {
                    continue;
                }
                let ok = arg_tys
                    .iter()
                    .zip(sig.params.iter())
                    .all(|(at, (_, _, pt))| Self::arg_matches_param(at, pt));
                if ok {
                    non_gen_matches.push(fid);
                }
            }
            if non_gen_matches.len() == 1 {
                let fid = non_gen_matches[0];
                let sig = self.func_sigs[fid].clone();
                self.note_call(FnKey::Free(fid), span, scopes);
                self.check_call_args(&sig.params, args, span, scopes);
                let target = self.free_call_target(fid, &sig);
                self.set_call_target((span.lo, span.hi), target);
                return self.record_expr_ty(span, sig.ret);
            } else if non_gen_matches.len() > 1 {
                self.error(
                    "E0420",
                    format!("ambiguous overload call to '{}'", self.interner.resolve(fn_name)),
                    span,
                );
                return Type::Error;
            }
        }

        // Step 2: generic candidates (type and/or const generics)
        let mut gen_matches: Vec<(FuncId, Vec<Type>)> = Vec::new();
        for &fid in &cands {
            let sig = self.func_sigs[fid].clone();
            if sig.gen_order.is_empty() || sig.params.len() != arg_tys.len() {
                continue;
            }
            if !explicit_generics.is_empty() && explicit_generics.len() != sig.gen_order.len() {
                continue;
            }
            let const_names: HashSet<Sym> =
                sig.const_generics.iter().map(|(n, _)| *n).collect();
            let mut subst: HashMap<Sym, Type> = HashMap::new();
            let mut cmap: HashMap<Sym, u32> = HashMap::new();
            let mut bad_explicit = false;
            if !explicit_generics.is_empty() {
                for (gname, gt) in sig.gen_order.iter().zip(explicit_generics.iter()) {
                    if const_names.contains(gname) {
                        match gt {
                            Type::ConstValue(v) if *v >= 1 => {
                                cmap.insert(*gname, *v);
                            }
                            _ => {
                                self.error(
                                    "E0452",
                                    "const generic argument must be a positive integer literal",
                                    span,
                                );
                                bad_explicit = true;
                            }
                        }
                    } else {
                        if matches!(gt, Type::ConstValue(_)) {
                            self.error(
                                "E0452",
                                "type generic argument must be a type, not an integer literal",
                                span,
                            );
                            bad_explicit = true;
                        } else {
                            subst.insert(*gname, gt.clone());
                        }
                    }
                }
                if bad_explicit {
                    return Type::Error;
                }
            }
            let mut ok = true;
            for (at, (_, _, pt)) in arg_tys.iter().zip(sig.params.iter()) {
                let pt2 = pt.substitute_consts(&cmap);
                if !Self::unify_param(&pt2, at, &mut subst) {
                    ok = false;
                    break;
                }
            }
            if ok && subst.len() == sig.generics.len() && cmap.len() == sig.const_generics.len() {
                let resolved_args: Vec<Type> = sig
                    .gen_order
                    .iter()
                    .map(|gname| {
                        if let Some(v) = cmap.get(gname) {
                            Type::ConstValue(*v)
                        } else {
                            subst[gname].clone()
                        }
                    })
                    .collect();
                gen_matches.push((fid, resolved_args));
            }
        }
        if gen_matches.is_empty() && explicit_generics.is_empty() {
            for &fid in &cands {
                let sig = &self.func_sigs[fid];
                if !sig.const_generics.is_empty() && sig.params.len() == arg_tys.len() {
                    self.error(
                        "E0452",
                        format!(
                            "call to '{}' requires explicit const generic arguments (e.g. {}::<4>(...))",
                            self.interner.resolve(fn_name),
                            self.interner.resolve(fn_name)
                        ),
                        span,
                    );
                    return Type::Error;
                }
            }
        }

        if gen_matches.len() == 1 {
            let (fid, type_args) = gen_matches.pop().unwrap();
            let sig = self.func_sigs[fid].clone();
            let type_only_args: Vec<Type> = sig
                .gen_order
                .iter()
                .zip(type_args.iter())
                .filter(|(gname, _)| {
                    !sig.const_generics.iter().any(|(cn, _)| cn == *gname)
                })
                .map(|(_, t)| t.clone())
                .collect();
            let const_only_map: HashMap<Sym, u32> = sig
                .gen_order
                .iter()
                .zip(type_args.iter())
                .filter_map(|(gname, t)| match t {
                    Type::ConstValue(v) => Some((*gname, *v)),
                    _ => None,
                })
                .collect();
            // Check generic constraints (E0419)
            for ((_, constraint), concrete) in sig.generics.iter().zip(type_only_args.iter()) {
                if !self.satisfies_constraint(concrete, *constraint) {
                    self.error(
                        "E0419",
                        format!("type '{concrete}' does not satisfy generic constraint"),
                        span,
                    );
                    return Type::Error;
                }
            }

            let mut subst = HashMap::new();
            for ((gname, _), concrete) in sig.generics.iter().zip(type_only_args.iter()) {
                subst.insert(*gname, concrete.clone());
            }
            let inst_params: Vec<(Sym, Passing, Type)> = sig
                .params
                .iter()
                .map(|(n, p, t)| {
                    (
                        *n,
                        *p,
                        t.substitute(&subst).substitute_consts(&const_only_map),
                    )
                })
                .collect();
            let inst_ret = sig
                .ret
                .substitute(&subst)
                .substitute_consts(&const_only_map);

            // C6: check call args with concrete substituted types (triggers E0405 if > 64B)
            self.check_call_args(&inst_params, args, span, scopes);

            // Monomorphize & cache
            let mono_idx = self.instantiate_mono(fid, type_args.clone(), inst_params, inst_ret.clone());
            let mangled_name = self.mono_instances[mono_idx].mangled_name.clone();
            let is_rt = self.mono_instances[mono_idx].is_realtime;
            self.note_call(FnKey::Mono(fid, type_args.clone()), span, scopes);
            self.set_call_target(
                (span.lo, span.hi),
                CallTarget::Free {
                    mangled_name,
                    is_realtime: is_rt,
                },
            );
            return self.record_expr_ty(span, inst_ret);
        } else if gen_matches.len() > 1 {
            self.error(
                "E0420",
                format!("ambiguous generic call to '{}'", self.interner.resolve(fn_name)),
                span,
            );
            return Type::Error;
        }

        self.error(
            "E0403",
            format!("no matching overload for '{}'", self.interner.resolve(fn_name)),
            span,
        );
        Type::Error
    }

    fn check_imported_call(
        &mut self,
        owner: &str,
        ifunc: &ImportedFunc,
        generics: &[TypeExpr],
        args: &[Arg],
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) -> Type {
        let explicit_generics: Vec<Type> =
            generics.iter().map(|g| self.resolve_type(g)).collect();
        if ifunc.gen_order.is_empty() {
            if !explicit_generics.is_empty() {
                self.error(
                    "E0403",
                    format!(
                        "function '{}' does not take generic arguments",
                        self.interner.resolve(ifunc.name)
                    ),
                    span,
                );
                return Type::Error;
            }
            self.add_effect(ifunc.effects);
            self.check_call_args(&ifunc.params, args, span, scopes);
            self.set_call_target(
                (span.lo, span.hi),
                CallTarget::Free {
                    mangled_name: ifunc.mangled_name.clone(),
                    is_realtime: ifunc.is_realtime,
                },
            );
            return self.record_expr_ty(span, ifunc.ret.clone());
        }
        if args.len() != ifunc.params.len() {
            self.error(
                "E0403",
                format!(
                    "expected {} arguments, found {}",
                    ifunc.params.len(),
                    args.len()
                ),
                span,
            );
            return Type::Error;
        }
        if !explicit_generics.is_empty() && explicit_generics.len() != ifunc.gen_order.len() {
            self.error(
                "E0403",
                format!("no matching overload for '{}'", self.interner.resolve(ifunc.name)),
                span,
            );
            return Type::Error;
        }
        let arg_tys: Vec<Type> = args
            .iter()
            .map(|a| match &a.value {
                Expr::Unary {
                    op: UnOp::Addr,
                    operand,
                    ..
                } => self.infer_expr(operand, scopes),
                e => self.infer_expr(e, scopes),
            })
            .collect();
        let const_names: HashSet<Sym> =
            ifunc.const_generics.iter().map(|(n, _)| *n).collect();
        let mut subst: HashMap<Sym, Type> = HashMap::new();
        let mut cmap: HashMap<Sym, u32> = HashMap::new();
        let mut bad_explicit = false;
        if !explicit_generics.is_empty() {
            for (gname, gt) in ifunc.gen_order.iter().zip(explicit_generics.iter()) {
                if const_names.contains(gname) {
                    match gt {
                        Type::ConstValue(v) if *v >= 1 => {
                            cmap.insert(*gname, *v);
                        }
                        _ => {
                            self.error(
                                "E0452",
                                "const generic argument must be a positive integer literal",
                                span,
                            );
                            bad_explicit = true;
                        }
                    }
                } else if matches!(gt, Type::ConstValue(_)) {
                    self.error(
                        "E0452",
                        "type generic argument must be a type, not an integer literal",
                        span,
                    );
                    bad_explicit = true;
                } else {
                    subst.insert(*gname, gt.clone());
                }
            }
            if bad_explicit {
                return Type::Error;
            }
        }
        let mut ok = true;
        for (at, (_, _, pt)) in arg_tys.iter().zip(ifunc.params.iter()) {
            let pt2 = pt.substitute_consts(&cmap);
            if !Self::unify_param(&pt2, at, &mut subst) {
                ok = false;
                break;
            }
        }
        if !ok || subst.len() != ifunc.generics.len() || cmap.len() != ifunc.const_generics.len() {
            if explicit_generics.is_empty() && cmap.len() != ifunc.const_generics.len() {
                self.error(
                    "E0452",
                    format!(
                        "call to '{}' requires explicit const generic arguments",
                        self.interner.resolve(ifunc.name)
                    ),
                    span,
                );
            } else {
                self.error(
                    "E0403",
                    format!("no matching overload for '{}'", self.interner.resolve(ifunc.name)),
                    span,
                );
            }
            return Type::Error;
        }
        let resolved_args: Vec<Type> = ifunc
            .gen_order
            .iter()
            .map(|gname| {
                if let Some(v) = cmap.get(gname) {
                    Type::ConstValue(*v)
                } else {
                    subst[gname].clone()
                }
            })
            .collect();
        let type_only_args: Vec<Type> = ifunc
            .gen_order
            .iter()
            .zip(resolved_args.iter())
            .filter(|(gname, _)| !const_names.contains(gname))
            .map(|(_, t)| t.clone())
            .collect();
        for ((_, constraint), concrete) in ifunc.generics.iter().zip(type_only_args.iter()) {
            if !self.satisfies_constraint(concrete, *constraint) {
                self.error(
                    "E0419",
                    format!("type '{concrete}' does not satisfy generic constraint"),
                    span,
                );
                return Type::Error;
            }
        }
        let mut subst_map = HashMap::new();
        for ((gname, _), concrete) in ifunc.generics.iter().zip(type_only_args.iter()) {
            subst_map.insert(*gname, concrete.clone());
        }
        let inst_params: Vec<(Sym, Passing, Type)> = ifunc
            .params
            .iter()
            .map(|(n, p, t)| {
                (
                    *n,
                    *p,
                    t.substitute(&subst_map).substitute_consts(&cmap),
                )
            })
            .collect();
        let inst_ret = ifunc
            .ret
            .substitute(&subst_map)
            .substitute_consts(&cmap);
        self.check_call_args(&inst_params, args, span, scopes);
        self.requested_func_monos.push((
            owner.to_string(),
            FuncMonoKey {
                name: ifunc.name,
                type_args: resolved_args.clone(),
            },
        ));
        let eff = ifunc
            .mono_effects
            .get(&resolved_args)
            .copied()
            .unwrap_or(ifunc.effects);
        self.add_effect(eff);
        let base = mangle_pascal_ident(self.interner.resolve(ifunc.name));
        let codes: Vec<String> = resolved_args
            .iter()
            .map(|t| t.mangle_code(self.interner))
            .collect();
        let mangled_name = format!("{base}__g{}", codes.join("_"));
        self.set_call_target(
            (span.lo, span.hi),
            CallTarget::Free {
                mangled_name,
                is_realtime: ifunc.is_realtime,
            },
        );
        self.record_expr_ty(span, inst_ret)
    }

    fn instantiate_mono(
        &mut self,
        fid: FuncId,
        type_args: Vec<Type>,
        params: Vec<(Sym, Passing, Type)>,
        ret: Type,
    ) -> usize {
        let key = (fid, type_args.clone());
        if let Some(&idx) = self.mono_map.get(&key) {
            return idx;
        }
        let sig = self.func_sigs[fid].clone();
        let base = mangle_pascal_ident(self.interner.resolve(sig.name));
        let codes: Vec<String> = type_args
            .iter()
            .map(|t| t.mangle_code(self.interner))
            .collect();
        let mangled_name = format!("{base}__g{}", codes.join("_"));
        let idx = self.mono_instances.len();
        self.mono_instances.push(MonoInstance {
            func_id: fid,
            type_args: type_args.clone(),
            mangled_name,
            params,
            ret,
            is_realtime: sig.is_realtime,
            is_inline: sig.is_inline,
        });
        self.mono_map.insert(key, idx);

        let fn_key = FnKey::Mono(fid, type_args.clone());
        self.fn_spans.insert(fn_key.clone(), sig.span);
        if sig.is_realtime {
            self.rt_funcs.insert(fn_key);
        }
        if let Some(body) = self.func_bodies.get(&fid).cloned() {
            self.check_func_body(fid, &body, Some(type_args));
        }
        idx
    }

    fn arg_matches_param(arg: &Type, param: &Type) -> bool {
        if *arg == Type::Error || *param == Type::Error {
            return true;
        }
        if arg == param {
            return true;
        }
        if *arg == Type::IntLiteral && (param.is_int() || param.is_float()) {
            return true;
        }
        if *arg == Type::FloatLiteral && param.is_float() {
            return true;
        }
        false
    }

    fn unify_param(param: &Type, arg: &Type, subst: &mut HashMap<Sym, Type>) -> bool {
        if *arg == Type::Error {
            return true;
        }
        match param {
            Type::GenericParam { name, .. } => {
                if let Some(existing) = subst.get(name) {
                    Self::arg_matches_param(arg, existing)
                } else if !matches!(arg, Type::IntLiteral | Type::FloatLiteral) {
                    subst.insert(*name, arg.clone());
                    true
                } else {
                    false
                }
            }
            Type::Array { elem: pe, len: pl } => {
                if let Type::Array { elem: ae, len: al } = arg {
                    pl == al && Self::unify_param(pe, ae, subst)
                } else {
                    false
                }
            }
            Type::StructParam {
                base: pb,
                type_args: pta,
                params: pp,
                const_params: _,
                ..
            } => match arg {
                Type::StructMono {
                    base: ab,
                    type_args: ata,
                    args: ac,
                    ..
                } if pb == ab && pta.len() == ata.len() && pp.len() == ac.len() => {
                    if !pta
                        .iter()
                        .zip(ata.iter())
                        .all(|(p, a)| Self::unify_param(p, a, subst))
                    {
                        return false;
                    }
                    for (p, a) in pp.iter().zip(ac.iter()) {
                        if let Type::ConstValue(v) = p {
                            if *v != *a {
                                return false;
                            }
                        }
                    }
                    true
                }
                Type::StructParam {
                    base: ab,
                    type_args: ata,
                    params: ap,
                    ..
                } if pb == ab && pta.len() == ata.len() && pp.len() == ap.len() => {
                    if !pta
                        .iter()
                        .zip(ata.iter())
                        .all(|(p, a)| Self::unify_param(p, a, subst))
                    {
                        return false;
                    }
                    for (p, a) in pp.iter().zip(ap.iter()) {
                        if let (Type::ConstValue(pv), Type::ConstValue(av)) = (p, a) {
                            if pv != av {
                                return false;
                            }
                        }
                    }
                    true
                }
                _ => false,
            },
            _ => Self::arg_matches_param(arg, param),
        }
    }

    fn check_call_args(
        &mut self,
        params: &[(Sym, Passing, Type)],
        args: &[Arg],
        span: Span,
        scopes: &[HashMap<Sym, VarInfo>],
    ) {
        if args.len() != params.len() {
            self.error(
                "E0403",
                format!("expected {} arguments, found {}", params.len(), args.len()),
                span,
            );
            return;
        }
        self.check_inout_aliasing(params, args, scopes);
        for (arg, (_, passing, pty)) in args.iter().zip(params.iter()) {
            match passing {
                Passing::InOut => match &arg.value {
                    Expr::Unary {
                        op: UnOp::Addr,
                        operand,
                        span: addr_sp,
                    } => {
                        if !self.is_mutable_lvalue(operand, scopes) {
                            self.error(
                                "E0429",
                                "inout argument '&' requires a mutable lvalue",
                                *addr_sp,
                            );
                        }
                        // Passing a backing store '&' while a borrow of it is
                        // live lets the callee mutate under the borrow.
                        let backing = self.root_and_decl(operand, scopes);
                        self.check_borrow_mutation(backing, *addr_sp, scopes);
                        self.check_match_mutation(backing, *addr_sp, scopes);
                        if let Some((root, decl)) = backing {
                            if decl == 0 && self.is_global_root(root, scopes) {
                                self.check_global_write(root, *addr_sp);
                            }
                        }
                        let prev = self.suppress_shared_read;
                        self.suppress_shared_read = true;
                        self.check_expr(operand, pty, scopes);
                        self.suppress_shared_read = prev;
                    }
                    _ => {
                        self.error(
                            "E0429",
                            "inout parameter requires '&' at call site",
                            arg.span,
                        );
                        self.check_expr(&arg.value, pty, scopes);
                    }
                },
                Passing::Const => {
                    self.check_expr(&arg.value, pty, scopes);
                }
                Passing::Value => {
                    self.check_expr(&arg.value, pty, scopes);
                    self.check_copy_size(pty, "E0405", arg.span);
                }
            }
        }
    }
}

/// Heuristic scan of raw `@pas` text for identifiers that are written via
/// `:=`, `Inc`/`Dec`/`FillChar`/`SetLength`/`Delete`/`Insert`/`Read`/`ReadLn`
/// or the destination of `Move`. Comments and string literals are skipped.
/// Returns the root identifier of each written lvalue chain.
fn pas_written_roots(code: &str) -> Vec<String> {
    #[derive(Debug, Clone, PartialEq)]
    enum Tk {
        Ident(String),
        Sym(&'static str),
        Other,
    }
    let bytes = code.as_bytes();
    let mut i = 0usize;
    let mut toks: Vec<Tk> = Vec::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'\'' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\'' {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
            toks.push(Tk::Other);
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'{' {
            while i < bytes.len() && bytes[i] != b'}' {
                i += 1;
            }
            i = (i + 1).min(bytes.len());
            continue;
        }
        if b == b'(' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b')') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            toks.push(Tk::Ident(code[start..i].to_string()));
            continue;
        }
        if b == b':' && i + 1 < bytes.len() && bytes[i + 1] == b'=' {
            toks.push(Tk::Sym(":="));
            i += 2;
            continue;
        }
        match b {
            b'.' => toks.push(Tk::Sym(".")),
            b'^' => toks.push(Tk::Sym("^")),
            b'[' => toks.push(Tk::Sym("[")),
            b']' => toks.push(Tk::Sym("]")),
            b'(' => toks.push(Tk::Sym("(")),
            b')' => toks.push(Tk::Sym(")")),
            b',' => toks.push(Tk::Sym(",")),
            _ => toks.push(Tk::Other),
        }
        i += 1;
    }

    // Root identifier of an lvalue chain ending at token index `end` (inclusive).
    fn chain_root(toks: &[Tk], mut j: usize) -> Option<String> {
        let mut root: Option<String> = None;
        loop {
            match toks.get(j) {
                Some(Tk::Ident(s)) => {
                    root = Some(s.clone());
                    if j == 0 {
                        break;
                    }
                    j -= 1;
                }
                Some(Tk::Sym(".")) | Some(Tk::Sym("^")) => {
                    if j == 0 {
                        break;
                    }
                    j -= 1;
                }
                Some(Tk::Sym("]")) => {
                    // Skip a balanced [...] index expression.
                    let mut depth = 0i32;
                    loop {
                        match toks.get(j) {
                            Some(Tk::Sym("]")) => depth += 1,
                            Some(Tk::Sym("[")) => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            None => break,
                            _ => {}
                        }
                        if j == 0 {
                            break;
                        }
                        j -= 1;
                    }
                    if j == 0 {
                        break;
                    }
                    j -= 1;
                }
                _ => break,
            }
        }
        root
    }

    // Root identifier of the first token of argument `arg_idx` of a call
    // whose `(` is at index `open`.
    fn call_arg_root(toks: &[Tk], open: usize, arg_idx: usize) -> Option<String> {
        let mut depth = 0i32;
        let mut cur = 0usize;
        let mut i = open;
        while i < toks.len() {
            match toks.get(i) {
                Some(Tk::Sym("(")) | Some(Tk::Sym("[")) => {
                    if depth == 0 && i != open {
                        // nested bracket handled by depth below
                    }
                    depth += 1;
                }
                Some(Tk::Sym(")")) | Some(Tk::Sym("]")) => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                Some(Tk::Sym(",")) if depth == 1 => {
                    cur += 1;
                }
                Some(Tk::Ident(s)) if depth == 1 && cur == arg_idx => {
                    // Only accept if this is the first token of the argument.
                    let first = !matches!(toks.get(i.wrapping_sub(1)), Some(Tk::Sym(".")) | Some(Tk::Sym("^")) | Some(Tk::Sym("]")));
                    if first {
                        return chain_root_end_forward(toks, i);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        None
    }

    // Follow an identifier forward through `.field`/`[idx]` chain: the root
    // is the first identifier itself.
    fn chain_root_end_forward(_toks: &[Tk], i: usize) -> Option<String> {
        match _toks.get(i) {
            Some(Tk::Ident(s)) => Some(s.clone()),
            _ => None,
        }
    }

    let mut out: Vec<String> = Vec::new();
    for idx in 0..toks.len() {
        match &toks[idx] {
            Tk::Sym(":=") => {
                if idx > 0 {
                    if let Some(r) = chain_root(&toks, idx - 1) {
                        out.push(r);
                    }
                }
            }
            Tk::Ident(s) => {
                let lower = s.to_ascii_lowercase();
                if matches!(toks.get(idx + 1), Some(Tk::Sym("("))) {
                    let muting: &[usize] = match lower.as_str() {
                        "inc" | "dec" | "fillchar" | "setlength" | "delete" | "insert" => &[0],
                        "move" => &[1],
                        "read" | "readln" => &[0, 1, 2, 3],
                        _ => &[],
                    };
                    for &ai in muting {
                        if let Some(r) = call_arg_root(&toks, idx + 1, ai) {
                            out.push(r);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn expr_contains_propagate(expr: &Expr) -> bool {
    match expr {
        Expr::Propagate { .. } => true,
        Expr::Unary { operand, .. }
        | Expr::Cast { expr: operand, .. }
        | Expr::Unwrap { operand, .. }
        | Expr::Index { base: operand, .. }
        | Expr::Member { base: operand, .. } => expr_contains_propagate(operand),
        Expr::Binary { lhs, rhs, .. } => {
            expr_contains_propagate(lhs) || expr_contains_propagate(rhs)
        }
        Expr::Call { callee, args, .. } => {
            expr_contains_propagate(callee)
                || args.iter().any(|a| expr_contains_propagate(&a.value))
        }
        Expr::Range { start, end, .. } => {
            expr_contains_propagate(start) || expr_contains_propagate(end)
        }
        Expr::ArrayLit { elems, .. } => elems.iter().any(expr_contains_propagate),
        Expr::StrInterp { parts, .. } => parts.iter().any(|p| match p {
            StrInterpPart::Expr { expr, .. } => expr_contains_propagate(expr),
            _ => false,
        }),
        _ => false,
    }
}

/// Collect every `Ident` use (name, lo offset) in a block, not descending
/// into `fn` literals (they cannot capture, so their uses are their own).
fn collect_ident_uses_block(blk: &Block, out: &mut Vec<(Sym, u32)>) {
    for stmt in &blk.stmts {
        collect_ident_uses_stmt(stmt, out);
    }
}

fn collect_ident_uses_stmt(stmt: &Stmt, out: &mut Vec<(Sym, u32)>) {
    match stmt {
        Stmt::Let { init, .. } | Stmt::Var { init, .. } => {
            if let Some(e) = init {
                collect_ident_uses_expr(e, out);
            }
        }
        Stmt::Assign { lhs, rhs, .. } => {
            collect_ident_uses_expr(lhs, out);
            collect_ident_uses_expr(rhs, out);
        }
        Stmt::Expr { expr, .. } => collect_ident_uses_expr(expr, out),
        Stmt::If {
            cond,
            then_blk,
            else_blk,
            ..
        } => {
            collect_ident_uses_expr(cond, out);
            collect_ident_uses_block(then_blk, out);
            if let Some(eb) = else_blk {
                collect_ident_uses_stmt(eb, out);
            }
        }
        Stmt::While { cond, body, .. } => {
            collect_ident_uses_expr(cond, out);
            collect_ident_uses_block(body, out);
        }
        Stmt::For { iter, body, .. } => {
            collect_ident_uses_expr(iter, out);
            collect_ident_uses_block(body, out);
        }
        Stmt::Match {
            scrutinee, arms, ..
        } => {
            collect_ident_uses_expr(scrutinee, out);
            for arm in arms {
                collect_ident_uses_block(&arm.body, out);
            }
        }
        Stmt::Return { value, .. } => {
            if let Some(e) = value {
                collect_ident_uses_expr(e, out);
            }
        }
        Stmt::Block(b) | Stmt::Unsafe { body: b, .. } => collect_ident_uses_block(b, out),
        Stmt::Defer { expr, .. } => collect_ident_uses_expr(expr, out),
        Stmt::Break(_) | Stmt::Continue(_) | Stmt::Pas { .. } | Stmt::Error(_) => {}
    }
}

fn collect_ident_uses_expr(expr: &Expr, out: &mut Vec<(Sym, u32)>) {
    match expr {
        Expr::Ident { name, span } => out.push((*name, span.lo)),
        Expr::FnLit { .. } => {}
        Expr::Unary { operand, .. } => collect_ident_uses_expr(operand, out),
        Expr::Binary { lhs, rhs, .. } => {
            collect_ident_uses_expr(lhs, out);
            collect_ident_uses_expr(rhs, out);
        }
        Expr::Call { callee, args, .. } => {
            collect_ident_uses_expr(callee, out);
            for a in args {
                collect_ident_uses_expr(&a.value, out);
            }
        }
        Expr::Index { base, index, .. } => {
            collect_ident_uses_expr(base, out);
            collect_ident_uses_expr(index, out);
        }
        Expr::Member { base, .. } => collect_ident_uses_expr(base, out),
        Expr::Range { start, end, .. } => {
            collect_ident_uses_expr(start, out);
            collect_ident_uses_expr(end, out);
        }
        Expr::ArrayLit { elems, .. } => {
            for e in elems {
                collect_ident_uses_expr(e, out);
            }
        }
        Expr::Cast { expr, .. } => collect_ident_uses_expr(expr, out),
        Expr::Unwrap { operand, .. } | Expr::Propagate { operand, .. } => {
            collect_ident_uses_expr(operand, out)
        }
        Expr::StrInterp { parts, .. } => {
            for p in parts {
                if let StrInterpPart::Expr { expr, .. } = p {
                    collect_ident_uses_expr(expr, out);
                }
            }
        }
        _ => {}
    }
}
