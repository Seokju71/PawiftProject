use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

fn tmp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pawift_practical_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_program(dir: &Path, name: &str, src: &str) -> PathBuf {
    let file = dir.join(name);
    fs::write(&file, src).unwrap();
    file
}

#[test]
fn eprint_print_streams_e2e() {
    let dir = tmp_dir("streams");
    let src = write_program(
        &dir,
        "main.sw",
        r#"
module main;
func main() -> i32 {
  print("out");
  println(":", 42);
  eprint("err");
  eprintln(":", true);
  return 0;
}
"#,
    );
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("failed to run streams e2e");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "out:42\n");
    assert_eq!(String::from_utf8_lossy(&out.stderr), "err:TRUE\n");
}

#[test]
fn io_read_line_and_read_all_e2e() {
    let dir = tmp_dir("io");
    let src = write_program(
        &dir,
        "main.sw",
        r#"
module main;
import io;
import str;
func main() -> i32 {
  var first: String = "";
  match io.read_line() {
    ok(let line) => { first = line; }
    err(let e) => { return 1; }
  }
  if first != "first" { return 2; }
  var rest: String = "";
  match io.read_all() {
    ok(let data) => { rest = data; }
    err(let e) => { return 3; }
  }
  if str.trim(rest) != "second\nthird" { return 4; }
  match io.read_line() {
    ok(let line) => { return 5; }
    err(let e) => {
      match e {
        ReadError.eof => { return 0; }
        _ => { return 6; }
      }
    }
  }
}
"#,
    );
    let mut child = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn io e2e");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"first\nsecond\nthird\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        out.status.code(),
        Some(0),
        "io e2e failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn env_args_and_vars_e2e() {
    let dir = tmp_dir("env");
    let src = write_program(
        &dir,
        "main.sw",
        r#"
module main;
import env;
func main() -> i32 {
  if env.arg_count() != 3 { return 1; }
  if env.arg(1) != "alpha" { return 2; }
  if env.arg(2) != "beta" { return 3; }
  if env.arg(9) != "" { return 4; }
  let all: [String] = env.args();
  if all.len != 3 { return 5; }
  match env.get("PAWIFT_TEST_VAR") {
    some(let v) => { if v != "hello-env" { return 6; } }
    none => { return 7; }
  }
  if env.get_or("PAWIFT_NO_SUCH_VAR", "fallback") != "fallback" { return 8; }
  return 0;
}
"#,
    );
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap(), "--", "alpha", "beta"])
        .env("PAWIFT_TEST_VAR", "hello-env")
        .output()
        .expect("failed to run env e2e");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "env e2e failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn str_practical_helpers_e2e() {
    let dir = tmp_dir("str");
    let src = write_program(
        &dir,
        "main.sw",
        r#"
module main;
import str;
func main() -> i32 {
  if str.from_i32(0) != "0" { return 1; }
  if str.from_i32(-12345) != "-12345" { return 2; }
  if str.from_i32(2147483647) != "2147483647" { return 3; }
  if str.from_i32(-2147483648) != "-2147483648" { return 4; }
  if str.from_bool(true) != "true" { return 5; }
  if str.from_bool(false) != "false" { return 6; }
  var parts: [String];
  parts.push("a");
  parts.push("b");
  parts.push("c");
  if str.join(parts, "-") != "a-b-c" { return 7; }
  var empty: [String];
  if str.join(empty, "-") != "" { return 8; }
  match str.parse_i64("-9223372036854775808") {
    ok(let v) => { if v != -9223372036854775808 { return 9; } }
    err(let e) => { return 10; }
  }
  match str.parse_i64("not-a-number") {
    ok(let v) => { return 11; }
    err(let e) => { return 0; }
  }
}
"#,
    );
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("failed to run str helpers e2e");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "str helpers e2e failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn process_exit_code_e2e() {
    let dir = tmp_dir("exit");
    let src = write_program(
        &dir,
        "main.sw",
        r#"
module main;
import process;
func main() -> i32 {
  process.exit(7);
  return 99;
}
"#,
    );
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("failed to run exit e2e");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(7));
}

#[test]
fn realtime_rejects_practical_stdlib_e0301() {
    let dir = tmp_dir("realtime");
    let src = write_program(
        &dir,
        "main.sw",
        r#"
module main;
import env;
import fs;
import io;
import process;
import str;

@realtime
func bad() {
  fs.exists("x");
  let c: i32 = env.arg_count();
  io.read_line();
  str.from_i32(1);
  process.exit(0);
}

func main() -> i32 { return 0; }
"#,
    );
    let out = Command::new(pawift_bin())
        .args(["check", src.to_str().unwrap()])
        .output()
        .expect("failed to run realtime check");
    let _ = fs::remove_dir_all(&dir);
    assert!(!out.status.success(), "expected E0301 rejection");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("E0301"),
        "expected E0301, got:\n{}",
        stderr
    );
}
