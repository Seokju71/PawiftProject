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

fn assert_no_diag(src: &str, forbidden_code: &str) {
    let out = compile_source("pos", src, false);
    assert!(
        !out.diags.iter().any(|d| d.code == forbidden_code),
        "unexpected diagnostic {forbidden_code}: {:?}",
        out.diags
    );
}

#[test]
fn match_scrutinee_reassign_while_binding_live_e0448() {
    assert_diag(
        r#"
func main() -> i32 {
  var r: Result<f32, i32> = ok(1.0f32);
  match r {
    ok(let v) => { r = err(0); if v == 1.0f32 { return 0; } }
    err(let e) => { return 2; }
  }
  return 1;
}
"#,
        "E0448",
    );
}

#[test]
fn match_scrutinee_inout_while_binding_live_e0448() {
    assert_diag(
        r#"
func touch(r: inout Result<f32, i32>) {
  r = err(1);
}
func main() -> i32 {
  var r: Result<f32, i32> = ok(1.0f32);
  match r {
    ok(let v) => { touch(&r); if v == 1.0f32 { return 0; } }
    err(let e) => { return 2; }
  }
  return 1;
}
"#,
        "E0448",
    );
}

#[test]
fn match_scrutinee_mutation_after_last_use_clean() {
    assert_no_diag(
        r#"
func main() -> i32 {
  var r: Result<f32, i32> = ok(1.0f32);
  match r {
    ok(let v) => { if v == 1.0f32 { r = err(0); } }
    err(let e) => { return 2; }
  }
  return 1;
}
"#,
        "E0448",
    );
}

#[test]
fn eval_order_two_independent_calls_e0449() {
    assert_diag(
        r#"
func get() -> f32 { return 1.0f32; }
func main() -> i32 {
  let r: f32 = get() + get();
  if r == 2.0f32 { return 0; }
  return 1;
}
"#,
        "E0449",
    );
}

#[test]
fn eval_order_two_call_args_e0449() {
    assert_diag(
        r#"
func get() -> f32 { return 1.0f32; }
func add2(a: f32, b: f32) -> f32 { return a + b; }
func main() -> i32 {
  let r: f32 = add2(get(), get());
  if r == 2.0f32 { return 0; }
  return 1;
}
"#,
        "E0449",
    );
}

#[test]
fn eval_order_short_circuit_clean() {
    assert_no_diag(
        r#"
func getb() -> bool { return true; }
func main() -> i32 {
  if !getb() || getb() { return 0; }
  return 1;
}
"#,
        "E0449",
    );
}

#[test]
fn eval_order_chain_clean() {
    assert_no_diag(
        r#"
func get() -> f32 { return 1.0f32; }
func main() -> i32 {
  let r: f32 = clamp(get(), -1.0f32, 2.0f32);
  let s: f32 = get() + 1.0f32;
  if r == 1.0f32 && s == 2.0f32 { return 0; }
  return 1;
}
"#,
        "E0449",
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
fn numeric_guards_trap_in_debug_build() {
    let cases: Vec<(&str, &str)> = vec![
        (
            "num_idiv0",
            "func main() -> i32 { var z: i32 = 0; let q: i32 = idiv(10, z); if q == 0 { return 0; } return 1; }",
        ),
        (
            "num_mod0",
            "func main() -> i32 { var z: i32 = 0; let q: i32 = 10 % z; if q == 0 { return 0; } return 1; }",
        ),
        (
            "num_shift32",
            "func main() -> i32 { var n: i32 = 32; let s: i32 = 1 << n; if s == 0 { return 0; } return 1; }",
        ),
        (
            "num_shiftneg",
            "func main() -> i32 { var n: i32 = 0 - 1; let s: i32 = 1 << n; if s == 0 { return 0; } return 1; }",
        ),
        (
            "num_cast_over",
            "func main() -> i32 { let v: i32 = 3000000000.0f64 as i32; if v == 0 { return 0; } return 1; }",
        ),
    ];
    for (name, src) in cases {
        let code = run_pawift_src(name, src);
        assert_eq!(code, Some(1), "case {name} expected trap exit 1, got {code:?}");
    }
}

#[test]
fn numeric_guards_in_range_clean() {
    let src = r#"
func main() -> i32 {
  var ten: i32 = 10;
  var three: i32 = 3;
  let q: i32 = idiv(ten, three);
  let m: i32 = 10 % 3;
  let s: i32 = 1 << 5;
  let v: i32 = 42.9f64 as i32;
  if q == 3 && m == 1 && s == 32 && v == 42 { return 0; }
  return 1;
}
"#;
    assert_eq!(run_pawift_src("num_clean", src), Some(0));
}
