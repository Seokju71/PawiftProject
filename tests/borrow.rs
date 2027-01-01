use pawift::compile_source;

fn assert_diag(src: &str, expected_code: &str) {
    let out = compile_source("neg", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == expected_code),
        "expected diagnostic {expected_code}, got: {:?}",
        out.diags
    );
}

fn assert_clean(src: &str) {
    let out = compile_source("pos", src, false);
    assert!(
        out.diags.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diags
    );
}

#[test]
fn borrow_dyn_push_while_span_live_e0445() {
    assert_diag(
        r#"
func main() -> i32 {
  var a: [f32];
  a.push(1.0f32);
  var sp: Span<f32> = a.span();
  a.push(2.0f32);
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_dyn_clear_while_span_live_e0445() {
    assert_diag(
        r#"
func main() -> i32 {
  var a: [f32];
  a.push(1.0f32);
  var sp: Span<f32> = a.span();
  a.clear();
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_dyn_resize_while_span_live_e0445() {
    assert_diag(
        r#"
func main() -> i32 {
  var a: [f32];
  a.push(1.0f32);
  var sp: Span<f32> = a.span();
  a.resize(4);
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_string_reassign_while_bytes_live_e0445() {
    assert_diag(
        r#"
func main() -> i32 {
  var s: String = "abc";
  var b: Span<u8> = s.bytes();
  s = "longer";
  if b.len == 3 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_arena_reset_while_alloc_live_e0445() {
    assert_diag(
        r#"
@realtime
func work(arena: inout Arena) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(4);
  arena.reset();
  return tmp[0];
}
func main() -> i32 { return 0; }
"#,
        "E0445",
    );
}

#[test]
fn borrow_inout_pass_while_span_live_e0445() {
    assert_diag(
        r#"
func bump(a: inout [f32]) {
  a.push(9.0f32);
}
func main() -> i32 {
  var a: [f32];
  a.push(1.0f32);
  var sp: Span<f32> = a.span();
  bump(&a);
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_cstr_escape_into_struct_e0418() {
    assert_diag(
        r#"
struct Holder { p: Ptr<u8>; }
func main() -> i32 {
  var s: String = "hi";
  var p: Ptr<u8> = s.c_str();
  let h: Holder = Holder(p: p);
  if h.p.is_null() { return 1; }
  return 0;
}
"#,
        "E0418",
    );
}

#[test]
fn borrow_cstr_string_reassign_while_ptr_live_e0445() {
    assert_diag(
        r#"
func main() -> i32 {
  var s: String = "hi";
  var p: Ptr<u8> = s.c_str();
  s = "bye";
  unsafe {
    let c: u8 = p.read();
    if c == 104 { return 0; }
  }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_slice_copy_push_e0445() {
    assert_diag(
        r#"
func main() -> i32 {
  var a: [f32];
  a.push(1.0f32);
  a.push(2.0f32);
  var sp: Span<f32> = a.span();
  var sub: Span<f32> = sp[0..<1];
  a.push(3.0f32);
  if sub[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_loop_carried_push_e0445() {
    assert_diag(
        r#"
func main() -> i32 {
  var a: [f32];
  a.push(1.0f32);
  var sp: Span<f32> = a.span();
  var i: i32 = 0;
  while i < 2 {
    a.push(sp[0]);
    i = i + 1;
  }
  return 0;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_push_after_last_use_clean() {
    assert_clean(
        r#"
func main() -> i32 {
  var a: [f32];
  a.push(1.0f32);
  var sp: Span<f32> = a.span();
  let x: f32 = sp[0];
  a.push(2.0f32);
  if x == 1.0f32 { return 0; }
  return 1;
}
"#,
    );
}

#[test]
fn borrow_defer_arena_reset_clean() {
    assert_clean(
        r#"
@realtime
func scratchSum(arena: inout Arena) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(4);
  defer arena.reset();
  tmp[0] = 0.25f32;
  tmp[1] = 0.25f32;
  tmp[2] = 0.25f32;
  tmp[3] = 0.25f32;
  return tmp[0] + tmp[1] + tmp[2] + tmp[3];
}
func main() -> i32 { return 0; }
"#,
    );
}

#[test]
fn borrow_cross_function_direct_e0445() {
    assert_diag(
        r#"
var gbuf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
func touch() {
  gbuf[0] = 9.0f32;
}
func main() -> i32 {
  var sp: Span<f32> = gbuf.span();
  touch();
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_cross_function_transitive_e0445() {
    assert_diag(
        r#"
var gbuf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
func touch() {
  gbuf[0] = 9.0f32;
}
func mid() { touch(); }
func main() -> i32 {
  var sp: Span<f32> = gbuf.span();
  mid();
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_cross_function_dead_borrow_clean() {
    assert_clean(
        r#"
var gbuf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
func touch() {
  gbuf[0] = 9.0f32;
}
func main() -> i32 {
  var sp: Span<f32> = gbuf.span();
  if sp[0] == 1.0f32 {
    touch();
    return 5;
  }
  return 1;
}
"#,
    );
}

#[test]
fn borrow_cross_function_other_global_clean() {
    assert_clean(
        r#"
var gbuf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
var gother: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
func touch() {
  gother[0] = 9.0f32;
}
func main() -> i32 {
  var sp: Span<f32> = gbuf.span();
  touch();
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
    );
}

#[test]
fn borrow_cross_function_dyn_push_e0445() {
    assert_diag(
        r#"
var garr: [f32];
func touch() { garr.push(9.0f32); }
func main() -> i32 {
  garr.push(1.0f32);
  var sp: Span<f32> = garr.span();
  touch();
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_cross_function_method_mutation_e0445() {
    assert_diag(
        r#"
struct Counter {
  vals: [f32; 4];
  mutating func bump() { vals[0] = 9.0f32; }
}
var gctr: Counter = Counter(vals: [1.0f32, 2.0f32, 3.0f32, 4.0f32]);
func touch() { gctr.bump(); }
func main() -> i32 {
  var sp: Span<f32> = gctr.vals.span();
  touch();
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_cross_function_callee_after_caller_e0445() {
    assert_diag(
        r#"
var gbuf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
func main() -> i32 {
  var sp: Span<f32> = gbuf.span();
  touch();
  if sp[0] == 1.0f32 { return 0; }
  return 1;
}
func touch() {
  gbuf[0] = 9.0f32;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_span_derived_from_enum_payload_e0445() {
    assert_diag(
        r#"
enum Msg { data([f32]) }
func make() -> Msg {
  var a: [f32];
  a.push(1.0f32);
  return Msg.data(a);
}
func main() -> i32 {
  var m: Msg = make();
  match m {
    Msg.data(let d) => {
      let sp: Span<f32> = d.span();
      m = make();
      if sp[0] == 1.0f32 { return 0; }
    }
  }
  return 1;
}
"#,
        "E0445",
    );
}

#[test]
fn borrow_span_derived_from_enum_payload_after_last_use_clean() {
    assert_clean(
        r#"
enum Msg { data([f32]) }
func make() -> Msg {
  var a: [f32];
  a.push(1.0f32);
  return Msg.data(a);
}
func main() -> i32 {
  var m: Msg = make();
  var acc: f32 = 0.0f32;
  match m {
    Msg.data(let d) => {
      let sp: Span<f32> = d.span();
      acc = sp[0];
      m = make();
    }
  }
  if acc == 1.0f32 { return 0; }
  return 1;
}
"#,
    );
}
