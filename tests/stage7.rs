use std::fs;
use std::path::PathBuf;
use std::process::Command;

use pawift::compile_source;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

fn assert_diag(src: &str, expected_code: &str) {
    let out = compile_source("neg", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == expected_code),
        "expected diagnostic {expected_code}, got: {:?}",
        out.diags
    );
}

#[test]
fn const_struct_zero_arg_e0452() {
    assert_diag(
        r#"
struct Arr<const N: i32> { data: [f32; N]; }
func main() -> i32 {
  var a: Arr<0> = Arr<0>(data: [1.0f32]);
  return 0;
}
"#,
        "E0452",
    );
}

#[test]
fn const_struct_missing_args_e0452() {
    assert_diag(
        r#"
struct Arr<const N: i32> { data: [f32; N]; }
func main() -> i32 {
  var a: Arr = Arr(data: [1.0f32]);
  return 0;
}
"#,
        "E0452",
    );
}

#[test]
fn type_param_struct_e2e() {
    let src = r#"
struct Box<T: Numeric> {
  value: T;
  func get() -> T { return value; }
  mutating func set(v: T) { value = v; }
  func pick<U: Numeric>(x: U, y: U) -> U { return x; }
}
func wrap<T: Numeric>(v: T) -> Box<T> {
  return Box<T>(value: v);
}
func main() -> i32 {
  var b: Box<i32> = Box<i32>(value: 5);
  b.set(7);
  let r: i32 = b.get();
  let p: f32 = b.pick::<f32>(1.5f32, 2.5f32);
  var c: Box<f32> = wrap::<f32>(2.5f32);
  let r2: f32 = c.get();
  if r == 7 && p == 1.5f32 && r2 == 2.5f32 { return 0; }
  return 1;
}
"#;
    assert_eq!(run_pawift_src("type_param_struct", src), Some(0));
}

#[test]
fn type_param_struct_constraint_rejected_e0419() {
    assert_diag(
        r#"
struct Box<T: Numeric> { value: T; }
func main() -> i32 {
  let b: Box<String> = Box<String>(value: "x");
  return 0;
}
"#,
        "E0419",
    );
}

#[test]
fn const_struct_method_generics_e2e() {
    let src = r#"
struct Arr<const N: i32> {
  data: [f32; N];
  func pick<T: Numeric>(x: T) -> T { return x; }
}
struct Calc {
  base: i32;
  func id<T: Numeric>(x: T) -> T { return x; }
  func plus<const M: i32>(x: i32) -> i32 { return x + M; }
}
func main() -> i32 {
  var buf: [f32; 2] = [1.0f32, 2.0f32];
  var a: Arr<2> = Arr<2>(data: buf);
  let x: i32 = a.pick::<i32>(4);
  let y: f32 = 1.5f32;
  let z: f32 = a.pick(y);
  let c: Calc = Calc(base: 1);
  let u: i32 = c.id::<i32>(5);
  let v: i32 = c.plus::<3>(4);
  if x == 4 && z == 1.5f32 && u == 5 && v == 7 { return 0; }
  return 1;
}
"#;
    assert_eq!(run_pawift_src("method_generics", src), Some(0));
}

#[test]
fn const_struct_iface_conformance_e2e() {
    let src = r#"
interface SumI {
  func sum() -> f32;
}
struct Arr<const N: i32>: SumI {
  data: [f32; N];
  func sum() -> f32 {
    var s: f32 = 0.0f32;
    for i: i32 in 0..<N { s = s + data[i]; }
    return s;
  }
}
func main() -> i32 {
  var buf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  var a: Arr<4> = Arr<4>(data: buf);
  let d: dyn SumI = &a as dyn SumI;
  if d.sum() == 10.0f32 { return 0; }
  return 1;
}
"#;
    assert_eq!(run_pawift_src("const_iface_dyn", src), Some(0));
}

#[test]
fn const_struct_mutating_on_let_rejected_e0427() {
    assert_diag(
        r#"
struct Arr<const N: i32> {
  data: [f32; N];
  mutating func set(i: i32, v: f32) { data[i] = v; }
}
func main() -> i32 {
  var buf: [f32; 2] = [1.0f32, 2.0f32];
  let a: Arr<2> = Arr<2>(data: buf);
  a.set(0, 9.0f32);
  return 0;
}
"#,
        "E0427",
    );
}

#[test]
fn const_func_requires_explicit_e0452() {
    assert_diag(
        r#"
struct Arr<const N: i32> { data: [f32; N]; }
func firstOf<const N: i32>(a: Arr<N>) -> f32 { return a.data[0]; }
func main() -> i32 {
  var buf: [f32; 2] = [1.0f32, 2.0f32];
  var a: Arr<2> = Arr<2>(data: buf);
  let x: f32 = firstOf(a);
  return 0;
}
"#,
        "E0452",
    );
}

#[test]
fn const_func_wrong_arg_kind_e0452() {
    assert_diag(
        r#"
struct Arr<const N: i32> { data: [f32; N]; }
func firstOf<const N: i32>(a: Arr<N>) -> f32 { return a.data[0]; }
func main() -> i32 {
  var buf: [f32; 2] = [1.0f32, 2.0f32];
  var a: Arr<2> = Arr<2>(data: buf);
  let x: f32 = firstOf::<f32>(a);
  return 0;
}
"#,
        "E0452",
    );
}

fn run_pawift_src(name: &str, src: &str) -> Option<i32> {
    let dir = std::env::temp_dir().join(format!("pawift_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("main.sw");
    fs::write(&file, src).unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", file.to_str().unwrap()])
        .output()
        .expect("failed to run pawift");
    if !out.status.success() {
        eprintln!(
            "stdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    out.status.code()
}

#[test]
fn const_generics_e2e() {
    let src = r#"
struct Arr<const N: i32> {
  data: [f32; N];
}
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
  var buf2: [f32; 2] = [5.0f32, 6.0f32];
  var b: Arr<2> = Arr<2>(data: buf2);
  let r1: f32 = sumArr::<4>(a);
  let r2: f32 = sumArr::<2>(b);
  if r1 == 10.0f32 && r2 == 11.0f32 { return 0; }
  return 1;
}
"#;
    assert_eq!(run_pawift_src("cg_e2e", src), Some(0));
}

#[test]
fn const_struct_methods_e2e() {
    let src = r#"
struct Arr<const N: i32> {
  data: [f32; N];
  @realtime
  func first() -> f32 { return data[0]; }
  @realtime
  func sum() -> f32 {
    var s: f32 = 0.0f32;
    for i: i32 in 0..<N { s = s + data[i]; }
    return s;
  }
  mutating func set(i: i32, v: f32) { data[i] = v; }
}
@realtime
func sumViaMethod<const N: i32>(a: Arr<N>) -> f32 { return a.sum(); }
func main() -> i32 {
  var buf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  var a: Arr<4> = Arr<4>(data: buf);
  var buf2: [f32; 2] = [5.0f32, 6.0f32];
  var b: Arr<2> = Arr<2>(data: buf2);
  b.set(1, 60.0f32);
  if a.first() == 1.0f32 && a.sum() == 10.0f32 && b.sum() == 65.0f32 && sumViaMethod::<4>(a) == 10.0f32 { return 0; }
  return 1;
}
"#;
    assert_eq!(run_pawift_src("cg_methods", src), Some(0));
}

#[test]
fn const_mixed_type_and_const_params_e2e() {
    let src = r#"
struct Arr<const N: i32> {
  data: [f32; N];
}
func scale<const N: i32, T: Numeric>(a: Arr<N>, base: T, k: T) -> T {
  return k;
}
func main() -> i32 {
  var buf: [f32; 2] = [1.0f32, 2.0f32];
  var a: Arr<2> = Arr<2>(data: buf);
  let r: f32 = scale::<2, f32>(a, 0.0f32, 2.5f32);
  if r == 2.5f32 { return 0; }
  return 1;
}
"#;
    assert_eq!(run_pawift_src("cg_mixed", src), Some(0));
}


#[test]
fn local_array_literals_in_methods_and_generics_e2e() {
    let src = r#"
struct M {
  v: i32;
  @cold
  mutating func f() -> i32 {
    var digits: [u8; 10] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    digits[0] = 65;
    if digits[0] == 65 && digits[9] == 0 { return 1; }
    return 0;
  }
}
func f() -> i32 {
  var a: [i32; 2] = [1, 2];
  return a[0] + a[1];
}
func g() -> i32 {
  var a: [i32; 2] = [3, 4];
  return a[0] + a[1];
}
@cold
func gen<T: Numeric>() -> i32 {
  var vals: [i32; 3] = [0, 0, 0];
  vals[1] = 8;
  return vals[0] + vals[1] + vals[2];
}
struct Box<T> {
  value: T;
  @cold
  mutating func sum() -> i32 {
    var arr: [i32; 2] = [5, 6];
    return arr[0] + arr[1];
  }
}
func main() -> i32 {
  var m: M = M(v: 0);
  if m.f() != 1 { return 1; }
  if f() != 3 || g() != 7 { return 2; }
  if gen::<i32>() != 8 || gen::<f32>() != 8 { return 3; }
  var b: Box<i32> = Box<i32>(value: 1);
  if b.sum() != 11 { return 4; }
  return 0;
}
"#;
    assert_eq!(run_pawift_src("local_arr_lit_e2e", src), Some(0));
}
