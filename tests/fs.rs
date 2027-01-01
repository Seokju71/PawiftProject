use std::fs;
use std::process::Command;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

#[test]
fn fs_read_write_text_e2e() {
    let dir = std::env::temp_dir().join(format!("pawift_fs_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let data = dir.join("data.txt");
    let src = dir.join("main.sw");
    fs::write(
        &src,
        format!(
            r#"
module main;
import fs;
func main() -> i32 {{
  match write_text("{}", "hello fs\n") {{
    ok(let done) => {{ if !done {{ return 2; }} }}
    err(let e) => {{ return 3; }}
  }}
  match read_text("{}") {{
    ok(let text) => {{ if text == "hello fs\n" {{ return 0; }} return 4; }}
    err(let e) => {{ return 5; }}
  }}
}}
"#,
            data.display(),
            data.display()
        ),
    )
    .unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("failed to run fs e2e");
    assert!(
        out.status.success(),
        "fs e2e failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(fs::read_to_string(&data).unwrap(), "hello fs\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fs_extended_ops_e2e() {
    let dir = std::env::temp_dir().join(format!("pawift_fs_ext_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let canonical = fs::canonicalize(&dir).unwrap();
    let sub = dir.join("sub");
    let file_a = dir.join("a.txt");
    let file_b = dir.join("b.txt");
    let src = dir.join("main.sw");
    fs::write(
        &src,
        format!(
            r#"
module main;
import fs;
func main() -> i32 {{
  match create_dir("{}") {{
    ok(let done) => {{ if !done {{ return 1; }} }}
    err(let e) => {{ return 2; }}
  }}
  if !exists("{}") {{ return 3; }}
  match write_text("{}", "x") {{
    ok(let done) => {{ if !done {{ return 4; }} }}
    err(let e) => {{ return 5; }}
  }}
  match rename("{}", "{}") {{
    ok(let done) => {{ if !done {{ return 6; }} }}
    err(let e) => {{ return 7; }}
  }}
  if exists("{}") {{ return 8; }}
  if !exists("{}") {{ return 9; }}
  match remove_file("{}") {{
    ok(let done) => {{ if !done {{ return 10; }} }}
    err(let e) => {{ return 11; }}
  }}
  match remove_dir("{}") {{
    ok(let done) => {{ if !done {{ return 12; }} }}
    err(let e) => {{ return 13; }}
  }}
  if exists("{}") {{ return 14; }}
  match current_dir() {{
    ok(let cwd) => {{ if cwd.len == 0 {{ return 15; }} }}
    err(let e) => {{ return 16; }}
  }}
  match set_current_dir("{}") {{
    ok(let done) => {{ if !done {{ return 17; }} }}
    err(let e) => {{ return 18; }}
  }}
  match current_dir() {{
    ok(let cwd) => {{ if cwd != "{}" {{ return 19; }} }}
    err(let e) => {{ return 20; }}
  }}
  return 0;
}}
"#,
            sub.display(),
            sub.display(),
            file_a.display(),
            file_a.display(),
            file_b.display(),
            file_a.display(),
            file_b.display(),
            file_b.display(),
            sub.display(),
            sub.display(),
            canonical.display(),
            canonical.display()
        ),
    )
    .unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("failed to run fs extended e2e");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "fs extended e2e failed (code {:?}):\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn fs_read_missing_file_returns_error_code() {
    let dir = std::env::temp_dir().join(format!("pawift_fs_missing_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("main.sw");
    let missing = dir.join("nope.txt");
    fs::write(
        &src,
        format!(
            r#"
module main;
import fs;
func main() -> i32 {{
  match read_text("{}") {{
    ok(let text) => {{ return 1; }}
    err(let e) => {{
      match e {{
        IoError.open_failed => {{ return 0; }}
        _ => {{ return 2; }}
      }}
    }}
  }}
}}
"#,
            missing.display()
        ),
    )
    .unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("failed to run fs missing-file e2e");
    assert!(
        out.status.success(),
        "fs missing-file e2e failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}
