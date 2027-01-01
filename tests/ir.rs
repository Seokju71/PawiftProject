use pawift::ir::{CallTarget, ConstExtra, Decl, Expr, Stmt};
use pawift::span::Interner;
use pawift::ty::Type;

fn lower_src(src: &str) -> (Interner, pawift::ir::Unit) {
    let mut interner = Interner::new();
    let lex_out = pawift::lexer::lex(src, &mut interner);
    assert!(lex_out.diags.is_empty(), "lex diags: {:?}", lex_out.diags);
    let parse_out = pawift::parser::parse(lex_out.tokens);
    assert!(parse_out.diags.is_empty(), "parse diags: {:?}", parse_out.diags);
    let checked = pawift::typecheck::check(&parse_out.program, &interner);
    assert!(checked.diags.is_empty(), "check diags: {:?}", checked.diags);
    let unit = pawift::lower::lower("main", &parse_out.program, &checked, &interner);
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
