//! Typed HIR/MIR-style intermediate representation (Phase 1a).
//!
//! Lowering (`crate::lower`) consumes the parsed AST plus the type checker's
//! `CheckedProgram` once and produces an `ir::Unit`. Every expression carries
//! its resolved type and call resolution metadata; structural type aliases and
//! static constant collections are precomputed. The FPC emitter only reads
//! this IR.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::ast::{AssignOp, BinOp, FloatWidth, GenericParam, Passing, Pattern, UnOp};
use crate::span::{Span, Sym};
use crate::ty::{EnumDef, InterfaceDef, InterfaceMethodSig, StructDef, Type};

pub type FuncId = usize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallTarget {
    Free {
        mangled_name: String,
        is_realtime: bool,
    },
    Intrinsic {
        name: String,
        is_realtime: bool,
    },
    Method {
        name: String,
        is_realtime: bool,
    },
    DynMethod {
        iface: Sym,
        method: Sym,
        is_realtime: bool,
    },
    ExtMethod {
        mangled_name: String,
        is_realtime: bool,
    },
    BuiltinSome {
        inner: Type,
    },
    BuiltinBitcast {
        dst: Type,
        src: Type,
    },
    BuiltinCopy,
    BuiltinIdiv,
    FnPtrCall {
        is_realtime: bool,
    },
    SpanFromArray {
        elem: Type,
        len: u32,
    },
    SpanPtr {
        elem: Type,
    },
    SpanFromRaw {
        elem: Type,
    },
    ArenaInit,
    ArenaAlloc {
        elem: Type,
    },
    ArenaReset,
    ArenaClaim,
    ArenaRemaining,
    HeapAlloc {
        elem: Type,
    },
    HeapFree {
        elem: Type,
    },
    HeapCheckAccess,
    PtrRead,
    PtrWrite,
    PtrAdd,
    PtrIsNull,
    NullPtr,
    ResultOk {
        ok: Type,
        err: Type,
    },
    ResultErr {
        ok: Type,
        err: Type,
    },
    DynArrPush {
        elem: Type,
    },
    DynArrResize {
        elem: Type,
    },
    DynArrClear {
        elem: Type,
    },
    DynArrClone {
        elem: Type,
    },
    DynArrSpan {
        elem: Type,
    },
    BuiltinThreadId,
    BuiltinRtTrap,
    BuiltinMin,
    BuiltinMax,
    BuiltinClamp,
    BuiltinEnableFtzDaz,
    BuiltinPrint {
        newline: bool,
        stderr: bool,
    },
    StringBytes,
    StringCStr,
}

/// Resolution metadata attached to every lowered expression node.
#[derive(Debug, Clone)]
pub struct ExprMeta {
    pub ty: Type,
    /// For an implicit `T -> T?` coercion, the inner type `T`.
    pub implicit_wrap: Option<Type>,
    /// Resolved dynamic-interface cast: (receiver struct type, iface_sym).
    pub dyn_cast: Option<(Type, Sym)>,
    /// Local array-literal constant substitution (e.g. `_c_buf_0`).
    pub local_const: Option<String>,
    /// Resolved call target for `Call` expressions.
    pub call_target: Option<CallTarget>,
    /// True when the call may allocate/raise and needs the debug guard.
    pub is_rt_call: bool,
    /// Byte-string literal constant: (Pascal const name, byte length).
    pub byte_const: Option<(String, usize)>,
    /// Resolved name of a hoisted function literal (`_fn_N`).
    pub fn_lit_name: Option<String>,
}

impl ExprMeta {
    pub fn new(ty: Type) -> Self {
        ExprMeta {
            ty,
            implicit_wrap: None,
            dyn_cast: None,
            local_const: None,
            call_target: None,
            is_rt_call: false,
            byte_const: None,
            fn_lit_name: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Arg {
    pub label: Option<Sym>,
    pub value: Expr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StrInterpPart {
    Lit(Sym),
    Expr { expr: Box<Expr>, spec: Option<Sym> },
}

#[derive(Debug, Clone)]
pub enum Expr {
    Int {
        value: u128,
        span: Span,
        meta: ExprMeta,
    },
    Float {
        value: f64,
        raw: String,
        width: Option<FloatWidth>,
        span: Span,
        meta: ExprMeta,
    },
    Bool {
        value: bool,
        span: Span,
        meta: ExprMeta,
    },
    Str {
        value: Sym,
        span: Span,
        meta: ExprMeta,
    },
    ByteStr {
        value: Sym,
        span: Span,
        meta: ExprMeta,
    },
    StrInterp {
        parts: Vec<StrInterpPart>,
        span: Span,
        meta: ExprMeta,
    },
    Ident {
        name: Sym,
        span: Span,
        meta: ExprMeta,
    },
    Unary {
        op: UnOp,
        operand: Box<Expr>,
        span: Span,
        meta: ExprMeta,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        span: Span,
        meta: ExprMeta,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Arg>,
        span: Span,
        meta: ExprMeta,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
        span: Span,
        meta: ExprMeta,
    },
    Member {
        base: Box<Expr>,
        name: Sym,
        span: Span,
        meta: ExprMeta,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
        span: Span,
        meta: ExprMeta,
    },
    ArrayLit {
        elems: Vec<Expr>,
        span: Span,
        meta: ExprMeta,
    },
    Cast {
        expr: Box<Expr>,
        span: Span,
        meta: ExprMeta,
    },
    Unwrap {
        operand: Box<Expr>,
        span: Span,
        meta: ExprMeta,
    },
    Propagate {
        operand: Box<Expr>,
        span: Span,
        meta: ExprMeta,
    },
    FnLit {
        body: Block,
        span: Span,
        meta: ExprMeta,
    },
    Error {
        span: Span,
        meta: ExprMeta,
    },
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::Int { span, .. }
            | Expr::Float { span, .. }
            | Expr::Bool { span, .. }
            | Expr::Str { span, .. }
            | Expr::ByteStr { span, .. }
            | Expr::StrInterp { span, .. }
            | Expr::Ident { span, .. }
            | Expr::Unary { span, .. }
            | Expr::Binary { span, .. }
            | Expr::Call { span, .. }
            | Expr::Index { span, .. }
            | Expr::Member { span, .. }
            | Expr::Range { span, .. }
            | Expr::ArrayLit { span, .. }
            | Expr::Cast { span, .. }
            | Expr::Unwrap { span, .. }
            | Expr::Propagate { span, .. }
            | Expr::FnLit { span, .. }
            | Expr::Error { span, .. } => *span,
        }
    }

    pub fn meta(&self) -> &ExprMeta {
        match self {
            Expr::Int { meta, .. }
            | Expr::Float { meta, .. }
            | Expr::Bool { meta, .. }
            | Expr::Str { meta, .. }
            | Expr::ByteStr { meta, .. }
            | Expr::StrInterp { meta, .. }
            | Expr::Ident { meta, .. }
            | Expr::Unary { meta, .. }
            | Expr::Binary { meta, .. }
            | Expr::Call { meta, .. }
            | Expr::Index { meta, .. }
            | Expr::Member { meta, .. }
            | Expr::Range { meta, .. }
            | Expr::ArrayLit { meta, .. }
            | Expr::Cast { meta, .. }
            | Expr::Unwrap { meta, .. }
            | Expr::Propagate { meta, .. }
            | Expr::FnLit { meta, .. }
            | Expr::Error { meta, .. } => meta,
        }
    }

    pub fn ty(&self) -> &Type {
        &self.meta().ty
    }
}

#[derive(Debug, Clone)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let {
        name: Sym,
        ty: Type,
        init: Option<Expr>,
        span: Span,
    },
    Var {
        name: Sym,
        ty: Type,
        init: Option<Expr>,
        span: Span,
    },
    Assign {
        lhs: Expr,
        op: AssignOp,
        rhs: Expr,
        span: Span,
    },
    Expr {
        expr: Expr,
        span: Span,
    },
    If {
        cond: Expr,
        then_blk: Block,
        else_blk: Option<Box<Stmt>>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Block,
        span: Span,
    },
    For {
        var: Sym,
        ty: Type,
        iter: Expr,
        body: Block,
        span: Span,
    },
    Match {
        scrutinee: Expr,
        arms: Vec<MatchArm>,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    Break(Span),
    Continue(Span),
    Block(Block),
    Unsafe {
        body: Block,
        span: Span,
    },
    Pas {
        code: Sym,
        body_span: Span,
        span: Span,
    },
    Defer {
        expr: Box<Expr>,
        span: Span,
    },
    Error(Span),
}

impl Stmt {
    pub fn span(&self) -> Span {
        match self {
            Stmt::Let { span, .. }
            | Stmt::Var { span, .. }
            | Stmt::Assign { span, .. }
            | Stmt::Expr { span, .. }
            | Stmt::If { span, .. }
            | Stmt::While { span, .. }
            | Stmt::For { span, .. }
            | Stmt::Match { span, .. }
            | Stmt::Return { span, .. }
            | Stmt::Break(span)
            | Stmt::Continue(span)
            | Stmt::Block(Block { span, .. })
            | Stmt::Unsafe { span, .. }
            | Stmt::Pas { span, .. }
            | Stmt::Defer { span, .. }
            | Stmt::Error(span) => *span,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PasUse {
    pub cond: Option<String>,
    pub unit: String,
}

#[derive(Debug, Clone)]
pub struct ExternInfo {
    pub sym_name: String,
    pub lib: Option<String>,
    pub cc: String,
}

#[derive(Debug, Clone)]
pub struct ExportInfo {
    pub func_id: FuncId,
    pub mangled_name: String,
    pub export_name: String,
    pub cc: String,
}

#[derive(Debug, Clone)]
pub struct FuncDecl {
    pub func_id: Option<FuncId>,
    pub name: Sym,
    pub mangled_name: String,
    pub generics: Vec<GenericParam>,
    pub gen_order: Vec<Sym>,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
    pub is_inline: bool,
    pub is_realtime: bool,
    pub is_cold: bool,
    pub body: Option<Block>,
    pub extern_info: Option<ExternInfo>,
    pub export_cc: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MethodDecl {
    pub name: Sym,
    pub generics: Vec<GenericParam>,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
    pub is_mutating: bool,
    pub is_realtime: bool,
    pub is_cold: bool,
    pub is_inline: bool,
    pub body: Option<Block>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: Sym,
    pub generics: Vec<GenericParam>,
    pub ifaces: Vec<Sym>,
    pub fields: Vec<(Sym, Type)>,
    pub methods: Vec<MethodDecl>,
    pub align: Option<u32>,
    pub is_pub: bool,
    pub is_generic: bool,
    pub is_repr_c: bool,
    pub is_opaque: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: Sym,
    pub cases: Vec<(Sym, Vec<Type>)>,
    pub has_payload: bool,
    pub is_pub: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct InterfaceDecl {
    pub name: Sym,
    pub methods: Vec<InterfaceMethodSig>,
    pub is_pub: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExtMethodDecl {
    pub name: Sym,
    pub mangled_name: String,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
    pub is_mutating: bool,
    pub is_realtime: bool,
    pub is_inline: bool,
    pub body: Option<Block>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExtDecl {
    pub target_ty: Option<Type>,
    pub methods: Vec<ExtMethodDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Decl {
    PasUses {
        units: Vec<Sym>,
        span: Span,
    },
    Const {
        name: Sym,
        ty: Type,
        value: Expr,
        span: Span,
    },
    Var {
        name: Sym,
        ty: Type,
        init: Option<Expr>,
        align: Option<u32>,
        span: Span,
    },
    Func(FuncDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Interface(InterfaceDecl),
    Extension(ExtDecl),
}

#[derive(Debug, Clone)]
pub struct StructMonoDef {
    pub pascal_name: String,
    pub base: Sym,
    pub type_args: Vec<Type>,
    pub args: Vec<u32>,
    pub fields: Vec<(Sym, Type)>,
    pub ifaces: Vec<Sym>,
    pub is_pub: bool,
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
    pub body: Option<Block>,
    pub const_subst: HashMap<Sym, String>,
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
    pub body: Option<Block>,
    pub const_subst: HashMap<Sym, String>,
}

#[derive(Debug, Clone)]
pub struct FnLit {
    pub id: usize,
    pub name: String,
    pub params: Vec<(Sym, Passing, Type)>,
    pub ret: Type,
    pub body: Block,
    pub is_realtime: bool,
}

#[derive(Debug, Clone)]
pub enum ConstExtra {
    ByteStr {
        name: String,
        bytes: Vec<u8>,
    },
    LocalArray {
        name: String,
        ty: Type,
        expr: Expr,
    },
}

/// Typed IR for one compilation unit.
pub struct Unit {
    pub name: String,
    pub has_main: bool,
    pub pub_names: HashSet<Sym>,
    pub uses_pointermath: bool,
    pub uses_sysutils: bool,
    pub imports: Vec<String>,
    pub pas_uses: Vec<PasUse>,
    pub decls: Vec<Decl>,
    pub struct_defs: HashMap<Sym, StructDef>,
    pub enum_defs: HashMap<Sym, EnumDef>,
    pub interface_defs: HashMap<Sym, InterfaceDef>,
    pub struct_monos: Vec<StructMonoDef>,
    /// Interface metadata for monomorphic struct types owned by other units
    /// but referenced here (used to emit local dyn thunks/vtables).
    pub imported_mono_ifaces: HashMap<String, Vec<Sym>>,
    pub mono_instances: Vec<MonoInstance>,
    pub mono_method_instances: Vec<MonoMethodInstance>,
    pub fn_lits: Vec<FnLit>,
    pub exports: Vec<ExportInfo>,
    pub bitcasts: Vec<(Type, Type)>,
    pub const_extras: Vec<ConstExtra>,
    // Precomputed structural type aliases. The maps hold every alias this
    // unit needs; `local_type_aliases` records the subset this unit declares
    // as the global owner of that FPC type. `alias_uses` lists transitive
    // provider units needed in the `uses` clause.
    pub local_type_aliases: HashSet<String>,
    pub alias_uses: Vec<String>,
    pub array_types: BTreeMap<String, (u32, String)>,
    pub opt_types: BTreeMap<String, Type>,
    pub ptr_types: BTreeMap<String, Type>,
    pub span_types: BTreeMap<String, Type>,
    pub dyn_arr_types: BTreeMap<String, Type>,
    pub res_types: BTreeMap<String, (Type, Type)>,
    pub fn_ptr_types: BTreeMap<String, (Vec<Type>, Type)>,
    pub minmax_types: BTreeMap<String, Type>,
}

impl Unit {
    /// Names of all structural type aliases this unit references (excluding
    /// runtime-shared aliases). Global linking decides which subset this unit
    /// actually declares in `local_type_aliases`.
    pub fn type_alias_names(&self) -> std::collections::HashSet<String> {
        let mut out = std::collections::HashSet::new();
        for k in self.array_types.keys() {
            out.insert(k.clone());
        }
        for k in self.opt_types.keys() {
            out.insert(k.clone());
        }
        for k in self.ptr_types.keys() {
            if !is_rt_shared_type(k) {
                out.insert(k.clone());
            }
        }
        for k in self.span_types.keys() {
            if !is_rt_shared_type(k) {
                out.insert(k.clone());
            }
        }
        for k in self.dyn_arr_types.keys() {
            if !is_rt_shared_type(k) {
                out.insert(k.clone());
            }
        }
        for k in self.res_types.keys() {
            out.insert(k.clone());
        }
        for k in self.fn_ptr_types.keys() {
            out.insert(k.clone());
        }
        out
    }

    /// All structural alias names, including runtime-shared ones, for the
    /// emitter's skip check.
    pub fn all_alias_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for k in self.array_types.keys() {
            out.push(k.clone());
        }
        for k in self.opt_types.keys() {
            out.push(k.clone());
        }
        for k in self.ptr_types.keys() {
            out.push(k.clone());
        }
        for k in self.span_types.keys() {
            out.push(k.clone());
        }
        for k in self.dyn_arr_types.keys() {
            out.push(k.clone());
        }
        for k in self.res_types.keys() {
            out.push(k.clone());
        }
        for k in self.fn_ptr_types.keys() {
            out.push(k.clone());
        }
        out
    }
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
