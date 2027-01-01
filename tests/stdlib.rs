use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use pawift::multiunit::compile_project;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

fn run_pawift_src(name: &str, src: &str) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("pawift_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("main.sw");
    fs::write(&file, src).unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", file.to_str().unwrap()])
        .output()
        .expect("failed to run pawift");
    let _ = fs::remove_dir_all(&dir);
    (
        out.status.code(),
        format!(
            "stdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn str_builder_e2e() {
    let src = r#"
module main;
import str;

func main() -> i32 {
  var b: StringBuilder = str.sb_new();
  if !b.is_empty() || b.len() != 0 { return 1; }
  b.push_str("hi");
  b.push_byte(32);
  b.push_i32(0);
  b.push_byte(32);
  b.push_i32(-42);
  b.push_byte(32);
  b.push_i32(-2147483648);
  b.push_byte(32);
  b.push_i32(2147483647);
  let s: String = b.build();
  if s != "hi 0 -42 -2147483648 2147483647" {
    println("got: ", s);
    return 2;
  }
  if b.len() != s.len { return 3; }
  b.clear();
  if !b.is_empty() { return 4; }
  if b.build() != "" { return 5; }

  var b2: StringBuilder = str.sb_from("abc");
  b2.push_bytes("def".bytes());
  b2.push_str("é");
  if b2.build() != "abcdefé" { return 6; }
  if b2.len() != 8 { return 7; }
  return 0;
}
"#;
    let (code, logs) = run_pawift_src("str_builder_e2e", src);
    assert_eq!(code, Some(0), "str builder e2e failed:\n{}", logs);
}

#[test]
fn test_assertions_e2e() {
    let pass_src = r#"
module main;
import test;

func main() -> i32 {
  test.assert_true(true);
  test.assert_false(false);
  test.assert_eq_bool(true, true);
  test.assert_eq_bool(false, false);
  test.assert_eq_i32(3, 3);
  test.assert_eq_i32(-7, -7);
  test.assert_ne_i32(3, 4);
  test.assert_eq_f32(1.5f32, 1.5f32);
  test.assert_near_f32(1.0f32, 1.0000001f32, 0.001f32);
  test.assert_near_f32(1.0f32, 0.999f32, 0.001f32);
  test.assert_eq_str("abc", "abc");
  test.assert_eq_str("", "");
  return 0;
}
"#;
    let (code, logs) = run_pawift_src("test_assert_pass", pass_src);
    assert_eq!(code, Some(0), "test assert pass run failed:\n{}", logs);

    let fail_src = r#"
module main;
import test;

func main() -> i32 {
  test.assert_eq_i32(1, 2);
  return 0;
}
"#;
    let (code, logs) = run_pawift_src("test_assert_fail", fail_src);
    assert_eq!(code, Some(1), "expected failing assert exit 1:\n{}", logs);
    assert!(
        logs.contains("assert_eq_i32 failed: actual=1 expected=2"),
        "missing diagnostic:\n{}",
        logs
    );

    let near_fail_src = r#"
module main;
import test;

func main() -> i32 {
  test.assert_near_f32(1.0f32, 1.5f32, 0.1f32);
  return 0;
}
"#;
    let (code, logs) = run_pawift_src("test_assert_near_fail", near_fail_src);
    assert_eq!(code, Some(1), "expected failing near assert exit 1:\n{}", logs);
    assert!(
        logs.contains("assert_near_f32 failed"),
        "missing diagnostic:\n{}",
        logs
    );
}

#[test]
fn stdlib_str_test_realtime_call_rejected_e0301() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("pawift_stdlib_rt_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("app.sw");
    fs::write(
        &src,
        r#"
module app;
import str;
import test;

@realtime
func bad_builder() -> i32 {
  var b: StringBuilder = str.sb_new();
  return b.len();
}

@realtime
func bad_assert() {
  test.assert_true(true);
}

func main() -> i32 { return 0; }
"#,
    )
    .unwrap();
    let out = compile_project(&src, &[manifest.join("lib/core"), manifest.join("lib/vendor")], false);
    let rt_diags: Vec<_> = out
        .diags
        .iter()
        .filter(|(u, d)| u == "app" && d.code == "E0301")
        .collect();
    assert!(
        rt_diags.len() >= 2,
        "expected E0301 for StringBuilder/test assert in @realtime, got: {:?}",
        out.diags
    );
    let _ = fs::remove_dir_all(&dir);
}
