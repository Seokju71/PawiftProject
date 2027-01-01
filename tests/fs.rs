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
