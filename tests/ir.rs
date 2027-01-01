use pawift::ir::{CallTarget, ConstExtra, Decl, Expr, Stmt};
use pawift::span::Interner;
use pawift::ty::Type;

fn lower_named(interner: &mut Interner, name: &str, src: &str) -> pawift::ir::Unit {
    let lex_out = pawift::lexer::lex(src, interner);
    assert!(lex_out.diags.is_empty(), "lex diags: {:?}", lex_out.diags);
    let parse_out = pawift::parser::parse(lex_out.tokens);
    assert!(parse_out.diags.is_empty(), "parse diags: {:?}", parse_out.diags);
    let checked = pawift::typecheck::check(&parse_out.program, interner);
    assert!(checked.diags.is_empty(), "check diags: {:?}", checked.diags);
    pawift::lower::lower(name, &parse_out.program, &checked, interner)
}

fn lower_src(src: &str) -> (Interner, pawift::ir::Unit) {
    let mut interner = Interner::new();
    let unit = lower_named(&mut interner, "main", src);
    (interner, unit)
}

fn find_func<'a>(unit: &'a pawift::ir::Unit, name: &str, interner: &Interner) -> &'a pawift::ir::FuncDecl {
    unit.decls
        .iter()
        .find_map(|d| match d {
            Decl::Func(f) if interner.resolve(f.name) == name => Some(f),
            _ => None,
        })
        .expect("function not found")
}

#[test]
fn ir_resolves_calls_and_expression_types() {
    let (interner, unit) = lower_src(
        r#"
func add(a: i32, b: i32) -> i32 { return a + b; }
func main() -> i32 {
  let x: i32 = add(2, 3);
  return x;
}
"#,
    );
    let main = find_func(&unit, "main", &interner);
    let body = main.body.as_ref().expect("main body");
    let Stmt::Let { init: Some(init), .. } = &body.stmts[0] else {
        panic!("expected let init");
    };
    assert_eq!(*init.ty(), Type::I32);
    let Expr::Call { callee, args, .. } = init else {
        panic!("expected call expr");
    };
    assert_eq!(args.len(), 2);
    assert!(matches!(
        init.meta().call_target,
        Some(CallTarget::Free { ref mangled_name, .. }) if mangled_name == "add"
    ));
    let _ = callee;
    assert!(args.iter().all(|a| *a.value.ty() == Type::I32));
}

#[test]
fn ir_attaches_mono_bodies_and_precomputed_aliases() {
    let (interner, unit) = lower_src(
        r#"
struct Arr<const N: i32> { data: [f32; N]; }
func sumArr<const N: i32>(a: Arr<N>) -> f32 {
  var s: f32 = 0.0f32;
  for i: i32 in 0..<N {
    s = s + a.data[i];
  }
  return s;
}
func main() -> i32 {
  var buf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  var a: Arr<4> = Arr<4>(data: buf);
  let r: f32 = sumArr::<4>(a);
  if r == 10.0f32 { return 0; }
  return 1;
}
"#,
    );
    assert!(!unit.mono_instances.is_empty(), "expected mono instance");
    assert!(!unit.struct_monos.is_empty(), "expected struct mono");
    for inst in &unit.mono_instances {
        assert!(inst.body.is_some(), "mono instance must carry lowered body");
        assert_eq!(inst.const_subst.len(), 1, "const N should be substituted");
    }
    assert!(unit.array_types.contains_key("TA4f32"), "expected [f32;4] alias");
    let main = find_func(&unit, "main", &interner);
    let body = main.body.as_ref().unwrap();
    // Find the sumArr::<4> call inside the let initializer.
    let mut found = false;
    for stmt in &body.stmts {
        if let Stmt::Let { init: Some(expr), .. } = stmt {
            if let Expr::Call { .. } = expr {
                assert!(matches!(
                    expr.meta().call_target,
                    Some(CallTarget::Free { ref mangled_name, .. })
                        if mangled_name.contains("sumArr")
                ));
                found = true;
            }
        }
    }
    assert!(found, "expected resolved sumArr call");
}

#[test]
fn ir_records_local_array_constants() {
    let (_interner, unit) = lower_src(
        r#"
func main() -> i32 {
  var buf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  return 0;
}
"#,
    );
    let main = find_func(&unit, "main", &_interner);
    let body = main.body.as_ref().unwrap();
    let Stmt::Var { init: Some(init), .. } = &body.stmts[0] else {
        panic!("expected var init");
    };
    assert_eq!(init.meta().local_const.as_deref(), Some("_c_buf_0"));
    assert!(matches!(
        unit.const_extras.as_slice(),
        [ConstExtra::LocalArray { name, .. }] if name == "_c_buf_0"
    ));
}

#[test]
fn ir_link_project_owns_aliases_and_monomorphizations() {
    let mut interner = Interner::new();
    let mut owner = lower_named(
        &mut interner,
        "a",
        r#"
@pub
struct Arr<const N: i32> {
  data: [f32; N];
  @pub
  func sum() -> f32 {
    var s: f32 = 0.0f32;
    for i: i32 in 0..<N { s = s + data[i]; }
    return s;
  }
}
func main() -> i32 {
  var buf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  var a: Arr<4> = Arr<4>(data: buf);
  let r: f32 = a.sum();
  if r == 10.0f32 { return 0; }
  return 1;
}
"#,
    );
    let mut consumer = lower_named(
        &mut interner,
        "b",
        r#"
func helper(x: [f32; 4]) -> f32 { return x[0]; }
func main() -> i32 { return 0; }
"#,
    );
    assert_eq!(owner.struct_monos.len(), 1);
    assert_eq!(owner.mono_method_instances.len(), 1);
    // Move the monomorphized definitions into the consumer, pretending the
    // owner has not instantiated them yet; global linking must route them
    // back to the defining unit and keep the consumer's alias reference.
    consumer.struct_monos = owner.struct_monos.clone();
    consumer.mono_method_instances = owner.mono_method_instances.clone();
    owner.struct_monos.clear();
    owner.mono_method_instances.clear();

    let linked = pawift::lower::link_project(vec![owner, consumer]);
    assert_eq!(linked[0].name, "a");
    assert_eq!(linked[0].struct_monos.len(), 1);
    assert_eq!(linked[0].mono_method_instances.len(), 1);
    assert!(linked[0].mono_method_instances[0].body.is_some());
    assert!(linked[1].struct_monos.is_empty());
    assert!(linked[1].mono_method_instances.is_empty());

    assert!(linked[0].local_type_aliases.contains("TA4f32"));
    assert!(!linked[1].local_type_aliases.contains("TA4f32"));
    assert!(linked[1].alias_uses.iter().any(|u| u == "a"));
}


#[test]
fn ir_local_array_consts_in_methods_monos_and_unique_names() {
    let (interner, unit) = lower_src(
        r#"
struct M {
  v: i32;
  @cold
  mutating func f() -> i32 {
    var digits: [u8; 3] = [0, 0, 0];
    return 0;
  }
}
func f() -> i32 {
  var a: [i32; 2] = [1, 2];
  return a[0];
}
func g() -> i32 {
  var a: [i32; 2] = [3, 4];
  return a[0];
}
@cold
func gen<T: Numeric>() -> i32 {
  var vals: [i32; 3] = [0, 0, 0];
  return vals[0];
}
struct Box<T> {
  value: T;
  @cold
  mutating func sum() -> i32 {
    var arr: [i32; 2] = [5, 6];
    return arr[0];
  }
}
func main() -> i32 {
  let x: i32 = gen::<i32>();
  var b: Box<i32> = Box<i32>(value: 1);
  let y: i32 = b.sum();
  return x + y;
}
"#,
    );
    let names: Vec<String> = unit
        .const_extras
        .iter()
        .filter_map(|e| match e {
            ConstExtra::LocalArray { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect();
    assert!(
        names.contains(&"_c_digits_0".to_string()),
        "missing method const: {:?}",
        names
    );
    assert!(
        names.contains(&"_c_a_0".to_string()) && names.contains(&"_c_a_1".to_string()),
        "expected unique names for repeated local var names: {:?}",
        names
    );
    assert!(
        names.iter().any(|n| n.starts_with("_c_vals_")),
        "missing generic free function const: {:?}",
        names
    );
    assert!(
        names.iter().any(|n| n.starts_with("_c_arr_")),
        "missing generic method const: {:?}",
        names
    );
    // Every emitted (non-template) local array literal initializer must
    // carry a local_const meta, including monomorphized bodies.
    let count_consts = |body: &pawift::ir::Block| -> usize {
        body.stmts
            .iter()
            .filter_map(|stmt| match stmt {
                Stmt::Var { init: Some(init), .. }
                | Stmt::Let { init: Some(init), .. } => Some(init),
                _ => None,
            })
            .filter(|init| matches!(init, Expr::ArrayLit { .. }))
            .map(|init| {
                assert!(init.meta().local_const.is_some());
                1
            })
            .sum()
    };
    let mut checked = 0usize;
    for decl in &unit.decls {
        if let Decl::Struct(s) = decl {
            if !s.generics.is_empty() {
                continue;
            }
            for m in &s.methods {
                if let Some(body) = &m.body {
                    checked += count_consts(body);
                }
            }
        }
        if let Decl::Func(f) = decl {
            if f.generics.is_empty() {
                if let Some(body) = &f.body {
                    checked += count_consts(body);
                }
            }
        }
    }
    for inst in &unit.mono_instances {
        if let Some(body) = &inst.body {
            checked += count_consts(body);
        }
    }
    for inst in &unit.mono_method_instances {
        if let Some(body) = &inst.body {
            checked += count_consts(body);
        }
    }
    assert_eq!(checked, 5, "expected checked local array literals");
    let _ = interner;
}
