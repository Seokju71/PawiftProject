use std::path::PathBuf;
use std::process::Command;

use pawift::compile_source;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

#[test]
fn strings_e2e_example_runs_with_rt_guard() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ex = manifest.join("examples/ex08_strings.sw");
    let out = Command::new(pawift_bin())
        .args(["run", ex.to_str().unwrap()])
        .output()
        .expect("failed to run ex08_strings.sw");
    assert!(
        out.status.success(),
        "ex08_strings failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("All string checks passed: Pawift"),
        "unexpected stdout: {stdout}"
    );
}

#[test]
fn strings_interp_forbidden_in_realtime_e0301() {
    let src = r#"
@realtime
func bad(x: i32) -> i32 {
  let _s: String = "val=\(x)";
  return x;
}
"#;
    let out = compile_source("rt_interp_bad", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == "E0301"),
        "expected E0301, got: {:?}",
        out.diags
    );
}

#[test]
fn strings_println_forbidden_in_realtime_e0301() {
    let src = r#"
@realtime
func bad(x: i32) -> i32 {
  println(x);
  return x;
}
"#;
    let out = compile_source("rt_println_bad", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == "E0301"),
        "expected E0301, got: {:?}",
        out.diags
    );
}

#[test]
fn strings_invalid_format_spec_rejected() {
    let src = r#"
func bad(x: i32) -> String {
  return "\(x:zzz)";
}
"#;
    let out = compile_source("bad_fmt", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == "E0403"),
        "expected E0403, got: {:?}",
        out.diags
    );
}
