use crate::span::{Span, Sym};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatWidth {
    F32,
    F64,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub decls: Vec<Decl>,
}

#[derive(Debug, Clone)]
pub enum Decl {
    Module {
        name: Sym,
        span: Span,
    },
    Import {
        modules: Vec<Sym>,
        span: Span,
    },
    PasUses {
        units: Vec<Sym>,
        span: Span,
    },
    Const {
        attrs: Vec<Attr>,
        name: Sym,
        ty: TypeExpr,
        value: Expr,
        span: Span,
    },
    Var {
        attrs: Vec<Attr>,
        name: Sym,
        ty: TypeExpr,
        init: Option<Expr>,
        span: Span,
    },
    Func(FuncDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Interface(InterfaceDecl),
    Extension(ExtDecl),
    Error(Span),
}

#[derive(Debug, Clone)]
pub struct ExtDecl {
    pub attrs: Vec<Attr>,
    pub target: TypeExpr,
    pub methods: Vec<MethodDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct GenericParam {
    pub name: Sym,
    pub constraint: Option<Sym>,
    pub is_const: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct InterfaceDecl {
    pub attrs: Vec<Attr>,
    pub name: Sym,
    pub methods: Vec<FuncSigDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FuncSigDecl {
    pub attrs: Vec<Attr>,
    pub is_mutating: bool,
    pub name: Sym,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub attrs: Vec<Attr>,
    pub name: Sym,
    pub generics: Vec<GenericParam>,
    pub ifaces: Vec<Sym>,
    pub fields: Vec<FieldDecl>,
    pub methods: Vec<MethodDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub name: Sym,
    pub ty: TypeExpr,
    pub init: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MethodDecl {
    pub attrs: Vec<Attr>,
    pub is_mutating: bool,
    pub func: FuncDecl,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub attrs: Vec<Attr>,
    pub name: Sym,
    pub cases: Vec<EnumCase>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumCase {
    pub name: Sym,
    pub payload: Vec<TypeExpr>,
    pub discr: Option<u128>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Attr {
    pub name: Sym,
    pub args: Vec<AttrArg>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AttrArg {
    pub label: Option<Sym>,
    pub value: AttrVal,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AttrVal {
    Int(u128),
    Str(Sym),
    Ident(Sym),
}

#[derive(Debug, Clone)]
pub struct FuncDecl {
    pub attrs: Vec<Attr>,
    pub name: Sym,
    pub generics: Vec<GenericParam>,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    pub body: Option<Block>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passing {
    Value,
    Const,
    InOut,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub passing: Passing,
    pub name: Sym,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypeExpr {
    Named {
        path: Vec<Sym>,
        args: Vec<TypeExpr>,
        span: Span,
    },
    Array {
        elem: Box<TypeExpr>,
        len: Option<Box<Expr>>,
        span: Span,
    },
    Optional {
        inner: Box<TypeExpr>,
        span: Span,
    },
    Dyn {
        iface: Sym,
        span: Span,
    },
    Func {
        is_realtime: bool,
        params: Vec<TypeExpr>,
        ret: Option<Box<TypeExpr>>,
        span: Span,
    },
    ConstArg {
        value: u128,
        span: Span,
    },
    Error(Span),
}

impl TypeExpr {
    pub fn span(&self) -> Span {
        match self {
            TypeExpr::Named { span, .. }
            | TypeExpr::Array { span, .. }
            | TypeExpr::Optional { span, .. }
            | TypeExpr::Dyn { span, .. }
            | TypeExpr::Func { span, .. }
            | TypeExpr::ConstArg { span, .. }
            | TypeExpr::Error(span) => *span,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let {
        name: Sym,
        ty: Option<TypeExpr>,
        init: Option<Expr>,
        span: Span,
    },
    Var {
        name: Sym,
        ty: TypeExpr,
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
        var_ty: Option<TypeExpr>,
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

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Pattern {
    Wildcard(Span),
    Bind {
        name: Sym,
        span: Span,
    },
    Path {
        segments: Vec<Sym>,
        args: Vec<Pattern>,
        has_parens: bool,
        span: Span,
    },
    Int {
        value: u128,
        neg: bool,
        span: Span,
    },
    Bool {
        value: bool,
        span: Span,
    },
    Or {
        pats: Vec<Pattern>,
        span: Span,
    },
}

impl Pattern {
    pub fn span(&self) -> Span {
        match self {
            Pattern::Wildcard(s)
            | Pattern::Bind { span: s, .. }
            | Pattern::Path { span: s, .. }
            | Pattern::Int { span: s, .. }
            | Pattern::Bool { span: s, .. }
            | Pattern::Or { span: s, .. } => *s,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    ModAssign,
    BitAndAssign,
    BitOrAssign,
    BitXorAssign,
    ShlAssign,
    ShrAssign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    BitNot,
    Addr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Coalesce,
    Or,
    And,
    BitOr,
    BitXor,
    BitAnd,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Shl,
    Shr,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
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
    Expr {
        expr: Box<Expr>,
        spec: Option<Sym>,
    },
}

#[derive(Debug, Clone)]
pub enum Expr {
    Int {
        value: u128,
        span: Span,
    },
    Float {
        value: f64,
        raw: String,
        width: Option<FloatWidth>,
        span: Span,
    },
    Bool {
        value: bool,
        span: Span,
    },
    Str {
        value: Sym,
        span: Span,
    },
    ByteStr {
        value: Sym,
        span: Span,
    },
    StrInterp {
        parts: Vec<StrInterpPart>,
        span: Span,
    },
    Ident {
        name: Sym,
        span: Span,
    },
    Unary {
        op: UnOp,
        operand: Box<Expr>,
        span: Span,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        span: Span,
    },
    Call {
        callee: Box<Expr>,
        generics: Vec<TypeExpr>,
        args: Vec<Arg>,
        span: Span,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
        span: Span,
    },
    Member {
        base: Box<Expr>,
        name: Sym,
        span: Span,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
        span: Span,
    },
    ArrayLit {
        elems: Vec<Expr>,
        span: Span,
    },
    Cast {
        expr: Box<Expr>,
        ty: TypeExpr,
        span: Span,
    },
    Unwrap {
        operand: Box<Expr>,
        span: Span,
    },
    /// Postfix `?`: unwrap Ok/some or return the error/none from the enclosing function.
    Propagate {
        operand: Box<Expr>,
        span: Span,
    },
    FnLit {
        params: Vec<Param>,
        ret: Option<TypeExpr>,
        body: Block,
        span: Span,
    },
    Error(Span),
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
            | Expr::Error(span) => *span,
        }
    }
}
