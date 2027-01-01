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
  if write_text("{}", "hello fs\n") != fs.IO_OK {{ return 2; }}
  var text: String = "";
  if read_text("{}", &text) != fs.IO_OK {{ return 3; }}
  if text == "hello fs\n" {{ return 0; }}
  return 4;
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
  var text: String = "";
  let code: i32 = read_text("{}", &text);
  if code == fs.IO_OPEN_FAILED {{ return 0; }}
  return 1;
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
