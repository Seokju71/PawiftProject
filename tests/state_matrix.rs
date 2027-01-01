use pawift::compile_source;

fn has_code(src: &str, code: &str) -> bool {
    let out = compile_source("matrix", src, false);
    out.diags.iter().any(|d| d.code == code)
}

fn assert_diag(src: &str, code: &str) {
    assert!(has_code(src, code), "expected {code} for:\n{src}");
}

fn assert_clean(src: &str) -> String {
    let out = compile_source("matrix", src, true);
    assert!(
        out.diags.is_empty(),
        "unexpected diagnostics for:\n{src}\n{:?}",
        out.diags
    );
    out.pascal.unwrap_or_default()
}

#[test]
fn axis_effect_managed_values_forbidden_in_realtime() {
    assert_diag(
        r#"
@realtime
func hot() -> i32 {
  let s: String = "x";
  return s.len;
}
func main() -> i32 { return 0; }
"#,
        "E0301",
    );
    assert_diag(
        r#"
@realtime
func hot() -> i32 {
  var a: [i32];
  a.push(1);
  return a.len;
}
func main() -> i32 { return 0; }
"#,
        "E0301",
    );
}

#[test]
fn axis_effect_result_and_optional_are_realtime_safe() {
    assert_clean(
        r#"
@realtime
func parse(x: i32) -> Result<i32, i32> {
  if x > 0 { return ok(x); }
  return err(-1);
}
@realtime
func hot(x: i32) -> i32 {
  match parse(x) {
    ok(let v) => { return v; }
    err(let e) => { return e; }
  }
}
func main() -> i32 { return hot(1); }
"#,
    );
}

#[test]
fn axis_defer_realtime_inlines_and_cold_uses_try_finally() {
    let rt_pas = assert_clean(
        r#"
@realtime
func touch(buf: inout Span<f32>) {
  buf[0] = 1.0f32;
}
@realtime
func hot(buf: inout Span<f32>) -> f32 {
  defer touch(&buf);
  return buf[0] + 1.0f32;
}
func main() -> i32 { return 0; }
"#,
    );
    assert!(!rt_pas.contains("finally"), "realtime defer emitted try/finally");
    let cold_pas = assert_clean(
        r#"
@realtime
func touch(buf: inout Span<f32>) {
  buf[0] = 1.0f32;
}
func cold(buf: inout Span<f32>) -> f32 {
  defer touch(&buf);
  return buf[0] + 1.0f32;
}
func main() -> i32 { return 0; }
"#,
    );
    assert!(cold_pas.contains("try") && cold_pas.contains("finally"));
}

#[test]
fn axis_arena_span_borrow_and_defer_reset_allowed() {
    assert_clean(
        r#"
@realtime
func work(arena: inout Arena) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(4);
  defer arena.reset();
  tmp[0] = 0.5f32;
  return tmp[0];
}
func main() -> i32 { return 0; }
"#,
    );
    assert_diag(
        r#"
@realtime
func work(arena: inout Arena) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(4);
  tmp[0] = 0.5f32;
  arena.reset();
  return tmp[0];
}
func main() -> i32 { return 0; }
"#,
        "E0445",
    );
}

#[test]
fn axis_borrow_match_binding_blocks_scrutinee_mutation() {
    assert_diag(
        r#"
enum E { a(i32), b }
func main() -> i32 {
  var e: E = E.a(1);
  match e {
    E.a(let v) => { e = E.b; if v == 1 { return 0; } }
    E.b => { return 1; }
  }
  return 2;
}
"#,
        "E0448",
    );
}

#[test]
fn axis_borrow_dyn_backing_scope_lifetime() {
    assert_diag(
        r#"
interface I { @realtime func f() -> i32; }
struct A : I { v: i32; @realtime func f() -> i32 { return v; } }
func main() -> i32 {
  var d: dyn I;
  {
    var a: A = A(v: 1);
    d = &a as dyn I;
  }
  return d.f();
}
"#,
        "E0447",
    );
}

#[test]
fn axis_alias_inout_overlap_vs_disjoint_fields() {
    assert_diag(
        r#"
struct P { x: f32; y: f32; }
func bump(a: inout f32, b: inout f32) { a = a + b; }
func main() -> i32 {
  var p: P = P(x: 1.0f32, y: 2.0f32);
  bump(&p.x, &p.x);
  return 0;
}
"#,
        "E0446",
    );
    assert_diag(
        r#"
struct P { x: f32; y: f32; }
func bump(a: inout P, b: inout f32) { a.x = a.x + b; }
func main() -> i32 {
  var p: P = P(x: 1.0f32, y: 2.0f32);
  bump(&p, &p.x);
  return 0;
}
"#,
        "E0446",
    );
    assert_clean(
        r#"
struct P { x: f32; y: f32; }
func bump(a: inout f32, b: inout f32) { a = a + b; }
func main() -> i32 {
  var p: P = P(x: 1.0f32, y: 2.0f32);
  bump(&p.x, &p.y);
  return 0;
}
"#,
    );
}

#[test]
fn axis_global_ownership_and_realtime_access() {
    assert_diag(
        r#"
var g: i32 = 0;
@realtime
func hot() -> i32 { g = g + 1; return g; }
func main() -> i32 { return hot(); }
"#,
        "E0453",
    );
    assert_clean(
        r#"
@thread_local
var g: i32 = 0;
@realtime
func hot() -> i32 { g = g + 1; return g; }
func main() -> i32 { return hot(); }
"#,
    );
    assert_diag(
        r#"
@shared
var g: String = "x";
func main() -> i32 { return 0; }
"#,
        "E0454",
    );
}

#[test]
fn axis_pas_effect_and_global_write_contracts() {
    assert_diag(
        r#"
@pas_effect(alloc)
func cold() { }
@realtime
func hot() -> i32 { cold(); return 0; }
func main() -> i32 { return 0; }
"#,
        "E0301",
    );
    assert_diag(
        r#"
@thread_local
var g: i32 = 0;
@realtime
func hot() -> i32 {
  @pas { g := 1; }
  return g;
}
func main() -> i32 { return 0; }
"#,
        "E0450",
    );
}

#[test]
fn axis_send_sync_generic_constraint_matrix() {
    assert_diag(
        r#"
func share<T: Sync>(x: T) { }
func main() -> i32 { share<String>("s"); return 0; }
"#,
        "E0419",
    );
    assert_clean(
        r#"
func share<T: Sync>(x: T) { }
func main() -> i32 { share<i32>(1); return 0; }
"#,
    );
}
