use pawift::compile_source;

fn assert_diag(src: &str, expected_code: &str) {
    let out = compile_source("neg", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == expected_code),
        "expected diagnostic {expected_code}, got: {:?}",
        out.diags
    );
}

fn assert_no_diag(src: &str, forbidden_code: &str) {
    let out = compile_source("pos", src, false);
    assert!(
        !out.diags.iter().any(|d| d.code == forbidden_code),
        "unexpected diagnostic {forbidden_code}: {:?}",
        out.diags
    );
}

#[test]
fn alias_duplicate_inout_e0446() {
    assert_diag(
        r#"
func twice(a: inout f32, b: inout f32) {
  a = a + b;
}
func main() -> i32 {
  var x: f32 = 1.0f32;
  twice(&x, &x);
  return 0;
}
"#,
        "E0446",
    );
}

#[test]
fn alias_const_inout_e0446() {
    assert_diag(
        r#"
func mix(const a: f32, b: inout f32) {
  b = a;
}
func main() -> i32 {
  var x: f32 = 1.0f32;
  mix(x, &x);
  return 0;
}
"#,
        "E0446",
    );
}

#[test]
fn alias_mutating_receiver_field_e0446() {
    assert_diag(
        r#"
struct Counter {
  y: f32;
  mutating func step(v: inout f32) {
    y = y + v;
  }
}
func main() -> i32 {
  var c: Counter = Counter(y: 1.0f32);
  c.step(&c.y);
  return 0;
}
"#,
        "E0446",
    );
}

#[test]
fn alias_inout_prefix_overlap_e0446() {
    assert_diag(
        r#"
struct Pair {
  a: f32;
  b: f32;
}
func both(p: inout Pair, x: inout f32) {
  x = p.a;
}
func main() -> i32 {
  var p: Pair = Pair(a: 1.0f32, b: 2.0f32);
  both(&p, &p.a);
  return 0;
}
"#,
        "E0446",
    );
}

#[test]
fn alias_index_wildcard_e0446() {
    assert_diag(
        r#"
func both(a: inout f32, b: inout f32) {
  a = b;
}
func main() -> i32 {
  var arr: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  both(&arr[0], &arr[1]);
  return 0;
}
"#,
        "E0446",
    );
}

#[test]
fn alias_distinct_fields_clean() {
    assert_no_diag(
        r#"
struct Pair {
  a: f32;
  b: f32;
}
func both(x: inout f32, y: inout f32) {
  x = y;
}
func main() -> i32 {
  var p: Pair = Pair(a: 1.0f32, b: 2.0f32);
  both(&p.a, &p.b);
  if p.a == 2.0f32 { return 0; }
  return 1;
}
"#,
        "E0446",
    );
}

#[test]
fn alias_sequential_calls_clean() {
    assert_no_diag(
        r#"
func inc(x: inout f32) {
  x = x + 1.0f32;
}
func main() -> i32 {
  var x: f32 = 1.0f32;
  inc(&x);
  inc(&x);
  if x == 3.0f32 { return 0; }
  return 1;
}
"#,
        "E0446",
    );
}

#[test]
fn alias_copy_overlap_safe_clean() {
    assert_no_diag(
        r#"
struct Big {
  data: [f32; 32];
}
func main() -> i32 {
  var b: Big = Big(data: [0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32]);
  copy(&b, b);
  return 0;
}
"#,
        "E0446",
    );
}
