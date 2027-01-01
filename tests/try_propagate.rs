use std::fs;
use std::process::Command;

use pawift::compile_source;

fn assert_diag(src: &str, expected_code: &str) {
    let out = compile_source("neg", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == expected_code),
        "expected diagnostic {expected_code}, got: {:?}",
        out.diags
    );
}

#[test]
fn try_requires_matching_result_return() {
    assert_diag(
        r#"
func step(x: i32) -> Result<i32, i32> {
  if x < 0 { return err(-1); }
  return ok(x);
}
func bad(x: i32) -> Result<i32, f32> {
  let v: i32 = step(x)?;
  return ok(v);
}
func main() -> i32 { return 0; }
"#,
        "E0403",
    );
}

#[test]
fn try_on_non_union_e0403() {
    assert_diag(
        r#"
func bad(x: i32) -> i32 {
  let v: i32 = x?;
  return v;
}
func main() -> i32 { return 0; }
"#,
        "E0403",
    );
}

#[test]
fn try_in_short_circuit_rhs_e0403() {
    assert_diag(
        r#"
func check(x: i32) -> Result<bool, i32> {
  if x < 0 { return err(-1); }
  return ok(true);
}
func f(flag: bool, x: i32) -> Result<bool, i32> {
  if flag && check(x)? { return ok(true); }
  return ok(false);
}
func main() -> i32 { return 0; }
"#,
        "E0403",
    );
}

#[test]
fn try_propagate_e2e() {
    let dir = std::env::temp_dir().join(format!("pawift_try_e2e_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("main.sw");
    fs::write(
        &src,
        r#"
module main;
func step(x: i32) -> Result<i32, i32> {
  if x < 0 { return err(-1); }
  return ok(x + 1);
}
func chain(x: i32) -> Result<i32, i32> {
  let v: i32 = step(x)?;
  let w: i32 = step(v)?;
  return ok(w);
}
func optStep(x: i32) -> i32? {
  if x < 0 { return none; }
  return some(x + 1);
}
func optChain(x: i32) -> i32? {
  let v: i32 = optStep(x)?;
  let w: i32 = optStep(v)?;
  return some(w);
}
func main() -> i32 {
  match chain(1) {
    ok(let v) => { if v != 3 { return 1; } }
    err(let e) => { return 2; }
  }
  match chain(-1) {
    ok(let v) => { return 3; }
    err(let e) => { if e != -1 { return 4; } }
  }
  match optChain(1) {
    some(let v) => { if v != 3 { return 5; } }
    none => { return 6; }
  }
  match optChain(-1) {
    some(let v) => { return 7; }
    none => { }
  }
  return 0;
}
"#,
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pawift"))
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("failed to run try e2e");
    assert!(
        out.status.success(),
        "try e2e failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn try_propagate_realtime_clean() {
    let src = r#"
@realtime
func rtstep(x: i32) -> Result<i32, i32> {
  if x < 0 { return err(-1); }
  return ok(x + 1);
}
@realtime
func rtchain(x: i32) -> Result<i32, i32> {
  let v: i32 = rtstep(x)?;
  return ok(v + 1);
}
func main() -> i32 { return 0; }
"#;
    let out = compile_source("rt", src, true);
    assert!(!out.has_errors(), "unexpected diagnostics: {:?}", out.diags);
    let pas = out.pascal.expect("expected emitted Pascal");
    assert!(pas.contains("Result := TRes_i32_i32_err("), "missing early err return:\n{pas}");
}
