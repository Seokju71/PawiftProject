use std::collections::HashMap;
use std::fmt;

use crate::span::{Interner, Sym};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    Bool,
    String,
    Unit,
    Array { elem: Box<Type>, len: u32 },
    ParamArray { elem: Box<Type>, param: Sym },
    ConstValue(u32),
    StructMono {
        base: Sym,
        type_args: Vec<Type>,
        args: Vec<u32>,
        fields: Vec<(Sym, Type)>,
    },
    StructParam {
        base: Sym,
        type_args: Vec<Type>,
        params: Vec<Type>,
        const_params: Vec<Sym>,
        fields: Vec<(Sym, Type)>,
    },
    DynArray(Box<Type>),
    Span(Box<Type>),
    Ptr(Box<Type>),
    MutPtr(Box<Type>),
    Arena,
    Result { ok: Box<Type>, err: Box<Type> },
    FuncPtr {
        is_realtime: bool,
        params: Vec<Type>,
        ret: Box<Type>,
    },
    Struct(Sym),
    Enum(Sym),
    Optional(Box<Type>),
    DynInterface(Sym),
    GenericParam { name: Sym, constraint: Option<Sym> },
    IntLiteral,
    FloatLiteral,
    Error,
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: Sym,
    pub ifaces: Vec<Sym>,
    pub fields: Vec<(Sym, Type)>,
    pub methods: HashMap<Sym, MethodSig>,
    pub type_params: Vec<Sym>,
    pub type_param_constraints: Vec<Option<Sym>>,
    pub const_params: Vec<Sym>,
    /// Declaration order of struct generic parameters: (name, is_const).
    pub generic_order: Vec<(Sym, bool)>,
    /// Explicit cross-thread marker attributes (`@send` / `@sync`).
    pub is_send: bool,
    pub is_sync: bool,
    /// `@opaque`: fields are private to the defining unit; other units may
    /// name the type and call its public methods but cannot construct it with
    /// a struct literal or read/write its fields.
    pub is_opaque: bool,
    /// `@repr(C)`: C ABI record layout and C-compatible field types.
    pub is_repr_c: bool,
}

#[derive(Debug, Clone)]
pub struct MethodSig {
    pub name: Sym,
    pub is_mutating: bool,
    pub is_realtime: bool,
    pub is_cold: bool,
    pub is_inline: bool,
    pub params: Vec<(Sym, crate::ast::Passing, Type)>,
    pub ret: Type,
    pub generics: Vec<(Sym, Option<Sym>)>,
    pub const_generics: Vec<(Sym, Option<Sym>)>,
    pub gen_order: Vec<Sym>,
}

#[derive(Debug, Clone)]
pub struct InterfaceDef {
    pub name: Sym,
    pub methods: Vec<InterfaceMethodSig>,
}

#[derive(Debug, Clone)]
pub struct InterfaceMethodSig {
    pub name: Sym,
    pub is_mutating: bool,
    pub is_realtime: bool,
    pub params: Vec<(Sym, crate::ast::Passing, Type)>,
    pub ret: Type,
}

#[derive(Debug, Clone)]
pub struct EnumDef {
    pub name: Sym,
    pub cases: Vec<(Sym, Vec<Type>)>,
    pub has_payload: bool,
}

impl Type {
    pub fn is_int(&self) -> bool {
        matches!(
            self,
            Type::I8
                | Type::I16
                | Type::I32
                | Type::I64
                | Type::U8
                | Type::U16
                | Type::U32
                | Type::U64
        )
    }

    pub fn is_signed_int(&self) -> bool {
        matches!(self, Type::I8 | Type::I16 | Type::I32 | Type::I64)
    }

    pub fn is_unsigned_int(&self) -> bool {
        matches!(self, Type::U8 | Type::U16 | Type::U32 | Type::U64)
    }

    pub fn is_float(&self) -> bool {
        matches!(self, Type::F32 | Type::F64)
    }

    pub fn is_numeric(&self) -> bool {
        self.is_int() || self.is_float()
    }

    pub fn contains_dyn(&self) -> bool {
        match self {
            Type::DynInterface(_) | Type::Span(_) => true,
            Type::Array { elem, .. } | Type::ParamArray { elem, .. } | Type::DynArray(elem) | Type::Optional(elem) => {
                elem.contains_dyn()
            }
            Type::Result { ok, err } => ok.contains_dyn() || err.contains_dyn(),
            _ => false,
        }
    }

    pub fn substitute(&self, map: &HashMap<Sym, Type>) -> Type {
        match self {
            Type::GenericParam { name, .. } => {
                map.get(name).cloned().unwrap_or_else(|| self.clone())
            }
            Type::Array { elem, len } => Type::Array {
                elem: Box::new(elem.substitute(map)),
                len: *len,
            },
            Type::DynArray(elem) => Type::DynArray(Box::new(elem.substitute(map))),
            Type::Span(elem) => Type::Span(Box::new(elem.substitute(map))),
            Type::Ptr(elem) => Type::Ptr(Box::new(elem.substitute(map))),
            Type::MutPtr(elem) => Type::MutPtr(Box::new(elem.substitute(map))),
            Type::Optional(inner) => Type::Optional(Box::new(inner.substitute(map))),
            Type::Result { ok, err } => Type::Result {
                ok: Box::new(ok.substitute(map)),
                err: Box::new(err.substitute(map)),
            },
            Type::ParamArray { elem, param } => Type::ParamArray {
                elem: Box::new(elem.substitute(map)),
                param: *param,
            },
            Type::StructMono { base, type_args, args, fields } => Type::StructMono {
                base: *base,
                type_args: type_args.iter().map(|t| t.substitute(map)).collect(),
                args: args.clone(),
                fields: fields.iter().map(|(n, t)| (*n, t.substitute(map))).collect(),
            },
            Type::StructParam { base, type_args, params, const_params, fields } => {
                let new_targs: Vec<Type> = type_args.iter().map(|t| t.substitute(map)).collect();
                let fields2: Vec<(Sym, Type)> = fields
                    .iter()
                    .map(|(n, t)| (*n, t.substitute(map)))
                    .collect();
                if params.is_empty()
                    && const_params.is_empty()
                    && !new_targs.iter().any(|t| t.contains_generic())
                {
                    Type::StructMono {
                        base: *base,
                        type_args: new_targs,
                        args: Vec::new(),
                        fields: fields2,
                    }
                } else {
                    Type::StructParam {
                        base: *base,
                        type_args: new_targs,
                        params: params.iter().map(|t| t.substitute(map)).collect(),
                        const_params: const_params.clone(),
                        fields: fields2,
                    }
                }
            }
            _ => self.clone(),
        }
    }

    pub fn contains_generic(&self) -> bool {
        match self {
            Type::GenericParam { .. } => true,
            Type::ParamArray { elem, .. } => elem.contains_generic(),
            Type::Array { elem, .. }
            | Type::DynArray(elem)
            | Type::Span(elem)
            | Type::Ptr(elem)
            | Type::MutPtr(elem)
            | Type::Optional(elem) => elem.contains_generic(),
            Type::Result { ok, err } => ok.contains_generic() || err.contains_generic(),
            Type::StructMono { type_args, fields, .. }
            | Type::StructParam { type_args, fields, .. } => {
                type_args.iter().any(|t| t.contains_generic())
                    || fields.iter().any(|(_, t)| t.contains_generic())
            }
            Type::FuncPtr { params, ret, .. } => {
                params.iter().any(|t| t.contains_generic()) || ret.contains_generic()
            }
            _ => false,
        }
    }

    pub fn substitute_consts(&self, map: &HashMap<Sym, u32>) -> Type {
        match self {
            Type::ParamArray { elem, param } => {
                let e = elem.substitute_consts(map);
                match map.get(param) {
                    Some(n) => Type::Array { elem: Box::new(e), len: *n },
                    None => Type::ParamArray { elem: Box::new(e), param: *param },
                }
            }
            Type::Array { elem, len } => Type::Array {
                elem: Box::new(elem.substitute_consts(map)),
                len: *len,
            },
            Type::DynArray(elem) => Type::DynArray(Box::new(elem.substitute_consts(map))),
            Type::Span(elem) => Type::Span(Box::new(elem.substitute_consts(map))),
            Type::Ptr(elem) => Type::Ptr(Box::new(elem.substitute_consts(map))),
            Type::MutPtr(elem) => Type::MutPtr(Box::new(elem.substitute_consts(map))),
            Type::Optional(inner) => Type::Optional(Box::new(inner.substitute_consts(map))),
            Type::Result { ok, err } => Type::Result {
                ok: Box::new(ok.substitute_consts(map)),
                err: Box::new(err.substitute_consts(map)),
            },
            Type::StructMono { base, type_args, args, fields } => Type::StructMono {
                base: *base,
                type_args: type_args.iter().map(|t| t.substitute_consts(map)).collect(),
                args: args.clone(),
                fields: fields.iter().map(|(n, t)| (*n, t.substitute_consts(map))).collect(),
            },
            Type::StructParam { base, type_args, params, const_params, fields } => {
                let new_targs: Vec<Type> = type_args.iter().map(|t| t.substitute_consts(map)).collect();
                let mut field_map: HashMap<Sym, u32> = HashMap::new();
                let mut vals: Vec<u32> = Vec::new();
                let mut all_known = true;
                for (cname, pty) in const_params.iter().zip(params.iter()) {
                    let resolved = match pty {
                        Type::ConstValue(v) => Some(*v),
                        Type::GenericParam { name, .. } => map.get(name).copied(),
                        other => match other.substitute_consts(map) {
                            Type::ConstValue(v) => Some(v),
                            _ => None,
                        },
                    };
                    match resolved {
                        Some(v) => {
                            field_map.insert(*cname, v);
                            vals.push(v);
                        }
                        None => {
                            all_known = false;
                            vals.push(0);
                        }
                    }
                }
                let new_fields: Vec<(Sym, Type)> = fields
                    .iter()
                    .map(|(n, t)| (*n, t.substitute_consts(&field_map).substitute_consts(map)))
                    .collect();
                if all_known
                    && const_params.len() == params.len()
                    && !new_targs.iter().any(|t| t.contains_generic())
                {
                    Type::StructMono {
                        base: *base,
                        type_args: new_targs,
                        args: vals,
                        fields: new_fields,
                    }
                } else {
                    Type::StructParam {
                        base: *base,
                        type_args: new_targs,
                        params: params.iter().map(|t| t.substitute_consts(map)).collect(),
                        const_params: const_params.clone(),
                        fields: new_fields,
                    }
                }
            },
            Type::FuncPtr { is_realtime, params, ret } => Type::FuncPtr {
                is_realtime: *is_realtime,
                params: params.iter().map(|t| t.substitute_consts(map)).collect(),
                ret: Box::new(ret.substitute_consts(map)),
            },
            _ => self.clone(),
        }
    }

    pub fn align_of(
        &self,
        structs: &HashMap<Sym, StructDef>,
        enums: &HashMap<Sym, EnumDef>,
    ) -> Option<usize> {
        Some(match self {
            Type::Bool | Type::I8 | Type::U8 => 1,
            Type::I16 | Type::U16 => 2,
            Type::I32 | Type::U32 | Type::F32 => 4,
            Type::I64
            | Type::U64
            | Type::F64
            | Type::String
            | Type::DynInterface(_)
            | Type::Span(_)
            | Type::Ptr(_)
            | Type::MutPtr(_)
            | Type::Arena
            | Type::DynArray(_)
            | Type::FuncPtr { .. } => 8,
            Type::Unit => 1,
            Type::Array { elem, .. } | Type::ParamArray { elem, .. } => elem.align_of(structs, enums)?,
            Type::StructMono { fields, .. } | Type::StructParam { fields, .. } => {
                let mut max_a = 1usize;
                for (_, ft) in fields {
                    max_a = max_a.max(ft.align_of(structs, enums)?);
                }
                max_a
            }
            Type::Optional(inner) => inner.align_of(structs, enums)?,
            Type::Result { ok, err } => {
                ok.align_of(structs, enums)?.max(err.align_of(structs, enums)?)
            }
            Type::Struct(sym) => {
                let def = structs.get(sym)?;
                let mut max_a = 1usize;
                for (_, ft) in &def.fields {
                    max_a = max_a.max(ft.align_of(structs, enums)?);
                }
                max_a
            }
            Type::Enum(sym) => {
                let def = enums.get(sym)?;
                if !def.has_payload {
                    return Some(1);
                }
                let mut max_a = 1usize;
                for (_, payload) in &def.cases {
                    for pt in payload {
                        max_a = max_a.max(pt.align_of(structs, enums)?);
                    }
                }
                max_a
            }
            Type::GenericParam { .. } | Type::ConstValue(_) | Type::IntLiteral | Type::FloatLiteral | Type::Error => {
                return None
            }
        })
    }

    pub fn size_of(
        &self,
        structs: &HashMap<Sym, StructDef>,
        enums: &HashMap<Sym, EnumDef>,
    ) -> Option<usize> {
        Some(match self {
            Type::Bool | Type::I8 | Type::U8 => 1,
            Type::I16 | Type::U16 => 2,
            Type::I32 | Type::U32 | Type::F32 => 4,
            Type::I64
            | Type::U64
            | Type::F64
            | Type::String
            | Type::Ptr(_)
            | Type::MutPtr(_)
            | Type::DynArray(_)
            | Type::FuncPtr { .. } => 8,
            Type::DynInterface(_) | Type::Span(_) => 16,
            Type::Arena => 24,
            Type::Unit => 0,
            Type::Array { elem, len } => elem.size_of(structs, enums)? * (*len as usize),
            Type::Optional(inner) => {
                let a = inner.align_of(structs, enums)?;
                let s = inner.size_of(structs, enums)?;
                align_up(1, a) + s
            }
            Type::Result { ok, err } => {
                // Matches the emitted non-variant record: IsOk tag, Ok_, Err_.
                let ok_a = ok.align_of(structs, enums)?;
                let err_a = err.align_of(structs, enums)?;
                let a = ok_a.max(err_a);
                let ok_s = ok.size_of(structs, enums)?;
                let err_s = err.size_of(structs, enums)?;
                let mut off = align_up(1, a);
                off = align_up(off, ok_a) + ok_s;
                off = align_up(off, err_a) + err_s;
                align_up(off, a)
            }
            Type::Struct(sym) => {
                let def = structs.get(sym)?;
                let mut offset = 0usize;
                let mut max_a = 1usize;
                for (_, ft) in &def.fields {
                    let a = ft.align_of(structs, enums)?;
                    let s = ft.size_of(structs, enums)?;
                    max_a = max_a.max(a);
                    offset = align_up(offset, a) + s;
                }
                align_up(offset, max_a)
            }
            Type::Enum(sym) => {
                let def = enums.get(sym)?;
                if !def.has_payload {
                    return Some(1);
                }
                let mut max_a = 1usize;
                let mut max_payload = 0usize;
                for (_, payload) in &def.cases {
                    let mut p_off = 0usize;
                    for pt in payload {
                        let a = pt.align_of(structs, enums)?;
                        let s = pt.size_of(structs, enums)?;
                        max_a = max_a.max(a);
                        p_off = align_up(p_off, a) + s;
                    }
                    max_payload = max_payload.max(p_off);
                }
                align_up(align_up(1, max_a) + max_payload, max_a)
            }
            Type::StructMono { fields, .. } | Type::StructParam { fields, .. } => {
                let mut offset = 0usize;
                let mut max_a = 1usize;
                for (_, ft) in fields {
                    let a = ft.align_of(structs, enums)?;
                    let sz = ft.size_of(structs, enums)?;
                    max_a = max_a.max(a);
                    offset = align_up(offset, a) + sz;
                }
                align_up(offset, max_a)
            }
            Type::ParamArray { .. } | Type::GenericParam { .. } | Type::ConstValue(_) | Type::IntLiteral | Type::FloatLiteral | Type::Error => {
                return None
            }
        })
    }

    pub fn int_range_ok(&self, val: u128, neg: bool) -> bool {
        if neg {
            match self {
                Type::I8 => val <= 128,
                Type::I16 => val <= 32768,
                Type::I32 => val <= 2147483648,
                Type::I64 => val <= (1u128 << 63),
                _ => false,
            }
        } else {
            match self {
                Type::I8 => val <= i8::MAX as u128,
                Type::I16 => val <= i16::MAX as u128,
                Type::I32 => val <= i32::MAX as u128,
                Type::I64 => val <= i64::MAX as u128,
                Type::U8 => val <= u8::MAX as u128,
                Type::U16 => val <= u16::MAX as u128,
                Type::U32 => val <= u32::MAX as u128,
                Type::U64 => val <= u64::MAX as u128,
                _ => false,
            }
        }
    }

    pub fn mangle_code(&self, interner: &Interner) -> String {
        match self {
            Type::I8 => "i8".into(),
            Type::I16 => "i16".into(),
            Type::I32 => "i32".into(),
            Type::I64 => "i64".into(),
            Type::U8 => "u8".into(),
            Type::U16 => "u16".into(),
            Type::U32 => "u32".into(),
            Type::U64 => "u64".into(),
            Type::F32 => "f32".into(),
            Type::F64 => "f64".into(),
            Type::Bool => "b".into(),
            Type::String => "s".into(),
            Type::Unit => "v".into(),
            Type::Array { elem, len } => format!("A{}{}", len, elem.mangle_code(interner)),
            Type::ParamArray { elem, param } => format!("PA{}_{}", interner.resolve(*param), elem.mangle_code(interner)),
            Type::ConstValue(v) => format!("c{v}"),
            Type::StructParam { base, type_args, params, .. } => {
                let mut s = format!("S{}__p{}", interner.resolve(*base), params.len());
                if !type_args.is_empty() {
                    s.push_str("__g");
                    s.push_str(
                        &type_args
                            .iter()
                            .map(|t| t.mangle_code(interner))
                            .collect::<Vec<_>>()
                            .join("_"),
                    );
                }
                s
            }
            Type::StructMono { base, type_args, args, .. } => {
                mono_struct_mangle_code(interner.resolve(*base), type_args, args, interner)
            }
            Type::DynArray(elem) => format!("DA{}", elem.mangle_code(interner)),
            Type::Span(elem) => format!("Sp{}", elem.mangle_code(interner)),
            Type::Ptr(elem) => format!("P{}", elem.mangle_code(interner)),
            Type::MutPtr(elem) => format!("MP{}", elem.mangle_code(interner)),
            Type::Arena => "Arena".into(),
            Type::Result { ok, err } => {
                format!("R{}_{}", ok.mangle_code(interner), err.mangle_code(interner))
            }
            Type::FuncPtr { params, ret, .. } => {
                let ps: Vec<String> = params.iter().map(|p| p.mangle_code(interner)).collect();
                format!("Fn_{}_to_{}", ps.join("_"), ret.mangle_code(interner))
            }
            Type::Struct(sym) => format!("S{}", interner.resolve(*sym)),
            Type::Enum(sym) => format!("E{}", interner.resolve(*sym)),
            Type::Optional(inner) => format!("O{}", inner.mangle_code(interner)),
            Type::DynInterface(sym) => format!("D{}", interner.resolve(*sym)),
            Type::GenericParam { name, .. } => interner.resolve(*name).into(),
            Type::IntLiteral | Type::FloatLiteral | Type::Error => "err".into(),
        }
    }

    pub fn pascal_type(&self, interner: &Interner) -> String {
        match self {
            Type::I8 => "ShortInt".into(),
            Type::I16 => "SmallInt".into(),
            Type::I32 => "LongInt".into(),
            Type::I64 => "Int64".into(),
            Type::U8 => "Byte".into(),
            Type::U16 => "Word".into(),
            Type::U32 => "LongWord".into(),
            Type::U64 => "QWord".into(),
            Type::F32 => "Single".into(),
            Type::F64 => "Double".into(),
            Type::Bool => "Boolean".into(),
            Type::String => "AnsiString".into(),
            Type::Unit => "".into(),
            Type::Array { elem, len } => format!("TA{}{}", len, elem.mangle_code(interner)),
            Type::ParamArray { elem, .. } => format!("TAparam_{}", elem.mangle_code(interner)),
            Type::ConstValue(_) => "LongInt".into(),
            Type::StructParam { base, .. } => format!("T{}", interner.resolve(*base)),
            Type::StructMono { base, type_args, args, .. } => mono_struct_pascal_name(
                interner.resolve(*base),
                type_args,
                args,
                interner,
            ),
            Type::DynArray(elem) => format!("TDynArr_{}", elem.mangle_code(interner)),
            Type::Span(elem) => format!("TSpan_{}", elem.mangle_code(interner)),
            Type::Ptr(elem) | Type::MutPtr(elem) => format!("TPtr_{}", elem.mangle_code(interner)),
            Type::Arena => "TS2pArena".into(),
            Type::Result { ok, err } => {
                format!(
                    "TRes_{}_{}",
                    ok.mangle_code(interner),
                    err.mangle_code(interner)
                )
            }
            Type::FuncPtr { params, ret, .. } => {
                let ps: Vec<String> = params.iter().map(|p| p.mangle_code(interner)).collect();
                format!("TFn_{}_to_{}", ps.join("_"), ret.mangle_code(interner))
            }
            Type::Struct(sym) | Type::Enum(sym) => format!("T{}", interner.resolve(*sym)),
            Type::Optional(inner) => format!("TOpt_{}", inner.mangle_code(interner)),
            Type::DynInterface(sym) => format!("TDyn{}", interner.resolve(*sym)),
            Type::GenericParam { .. } | Type::IntLiteral | Type::FloatLiteral | Type::Error => {
                "LongInt".into()
            }
        }
    }
}

pub fn mono_struct_pascal_name(
    base: &str,
    type_args: &[Type],
    const_args: &[u32],
    interner: &Interner,
) -> String {
    let mut s = format!("T{base}");
    if !const_args.is_empty() {
        s.push_str("__c");
        s.push_str(
            &const_args
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join("_"),
        );
    }
    if !type_args.is_empty() {
        s.push_str("__g");
        s.push_str(
            &type_args
                .iter()
                .map(|t| t.mangle_code(interner))
                .collect::<Vec<_>>()
                .join("_"),
        );
    }
    s
}

pub fn mono_struct_mangle_code(
    base: &str,
    type_args: &[Type],
    const_args: &[u32],
    interner: &Interner,
) -> String {
    let mut s = format!("S{base}");
    if !const_args.is_empty() {
        s.push_str("__c");
        s.push_str(
            &const_args
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join("_"),
        );
    }
    if !type_args.is_empty() {
        s.push_str("__g");
        s.push_str(
            &type_args
                .iter()
                .map(|t| t.mangle_code(interner))
                .collect::<Vec<_>>()
                .join("_"),
        );
    }
    s
}

fn align_up(offset: usize, align: usize) -> usize {
    (offset + align - 1) & !(align - 1)
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::I8 => write!(f, "i8"),
            Type::I16 => write!(f, "i16"),
            Type::I32 => write!(f, "i32"),
            Type::I64 => write!(f, "i64"),
            Type::U8 => write!(f, "u8"),
            Type::U16 => write!(f, "u16"),
            Type::U32 => write!(f, "u32"),
            Type::U64 => write!(f, "u64"),
            Type::F32 => write!(f, "f32"),
            Type::F64 => write!(f, "f64"),
            Type::Bool => write!(f, "bool"),
            Type::String => write!(f, "String"),
            Type::Unit => write!(f, "()"),
            Type::Array { elem, len } => write!(f, "[{elem}; {len}]"),
            Type::ParamArray { elem, .. } => write!(f, "[{elem}; const]"),
            Type::ConstValue(v) => write!(f, "{v}"),
            Type::StructMono { .. } | Type::StructParam { .. } => write!(f, "struct"),
            Type::DynArray(elem) => write!(f, "[{elem}]"),
            Type::Span(elem) => write!(f, "Span<{elem}>"),
            Type::Ptr(elem) => write!(f, "Ptr<{elem}>"),
            Type::MutPtr(elem) => write!(f, "MutPtr<{elem}>"),
            Type::Arena => write!(f, "Arena"),
            Type::Result { ok, err } => write!(f, "Result<{ok}, {err}>"),
            Type::FuncPtr {
                is_realtime,
                params,
                ret,
            } => {
                if *is_realtime {
                    write!(f, "@realtime ")?;
                }
                write!(f, "func(")?;
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{p}")?;
                }
                write!(f, ") -> {ret}")
            }
            Type::Struct(_) => write!(f, "struct"),
            Type::Enum(_) => write!(f, "enum"),
            Type::Optional(inner) => write!(f, "{inner}?"),
            Type::DynInterface(_) => write!(f, "dyn interface"),
            Type::GenericParam { .. } => write!(f, "generic"),
            Type::IntLiteral => write!(f, "{{integer}}"),
            Type::FloatLiteral => write!(f, "{{float}}"),
            Type::Error => write!(f, "<error>"),
        }
    }
}

pub fn mangle_pascal_ident(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    const RESERVED: &[&str] = &[
        "and",
        "array",
        "as",
        "asm",
        "begin",
        "case",
        "class",
        "const",
        "constructor",
        "destructor",
        "div",
        "do",
        "downto",
        "else",
        "end",
        "except",
        "exit",
        "exports",
        "file",
        "finalization",
        "finally",
        "for",
        "function",
        "goto",
        "if",
        "implementation",
        "in",
        "inherited",
        "initialization",
        "inline",
        "interface",
        "is",
        "label",
        "library",
        "mod",
        "nil",
        "not",
        "object",
        "of",
        "on",
        "operator",
        "or",
        "packed",
        "procedure",
        "program",
        "property",
        "raise",
        "record",
        "repeat",
        "result",
        "self",
        "set",
        "shl",
        "shr",
        "string",
        "then",
        "threadvar",
        "to",
        "try",
        "type",
        "unit",
        "until",
        "uses",
        "var",
        "while",
        "with",
        "xor",
    ];
    if RESERVED.contains(&lower.as_str()) {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

pub fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

pub fn enum_case_pascal_name(enum_name: &str, case_name: &str) -> String {
    format!("e{}{}", enum_name, capitalize_first(case_name))
}

pub fn variant_field_pascal_name(case_name: &str) -> String {
    mangle_pascal_ident(&capitalize_first(case_name))
}
