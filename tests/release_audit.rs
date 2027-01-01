use std::collections::HashMap;
use std::fs;
use std::process::Command;

use pawift::multiunit::compile_units_in_memory;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

fn function_body<'a>(pas: &'a str, header: &str) -> &'a str {
    let start = pas.find(header).expect("function emitted");
    let rest = &pas[start..];
    let end = rest.find("\nend;\n").expect("function end");
    &rest[..end]
}

#[test]
fn release_audit_realtime_generated_code_has_no_alloc_or_guard() {
    let src = r#"module app;
@realtime
func hot(x: f32) -> f32 {
  var acc: f32 = 0.0f32;
  for i: i32 in 0..<4 {
    acc = acc + x * (i as f32);
  }
  return acc;
}
func main() -> i32 { return 0; }
"#;
    let mut sources = HashMap::new();
    sources.insert("app".to_string(), src.to_string());
    let out = compile_units_in_memory("app", &sources, true);
    assert!(!out.has_errors(), "unexpected diags: {:?}", out.diags);
    let pas = &out.units[0].1;
    let body = function_body(pas, "function hot(");
    for forbidden in [
        "SetLength",
        "GetMem",
        "rt_enter",
        "rt_leave",
        "rt_alloc_count",
        "AnsiString",
        "try",
        "finally",
    ] {
        assert!(
            !body.contains(forbidden),
            "realtime function contains forbidden token '{forbidden}':\n{body}"
        );
    }
}

#[test]
fn release_audit_binary_builds_runs_and_omits_realtime_guard_symbols() {
    let dir = std::env::temp_dir().join(format!("pawift_rel_audit_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("main.sw");
    fs::write(
        &src,
        r#"module main;
@realtime
func hot(x: f32) -> f32 {
  return x * 2.0f32;
}
func main() -> i32 {
  if hot(2.0f32) == 4.0f32 { return 0; }
  return 1;
}
"#,
    )
    .unwrap();
    let out = Command::new(pawift_bin())
        .args(["build", src.to_str().unwrap(), "--release", "-o", dir.join("app").to_str().unwrap()])
        .output()
        .expect("release build");
    assert!(
        out.status.success(),
        "release build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bin = dir.join("app");
    let run = Command::new(&bin).status().expect("run release binary");
    assert!(run.success(), "release binary returned failure");

    // Release builds must not carry the debug allocation guard.
    let strings = Command::new("strings").arg(&bin).output();
    if let Ok(o) = strings {
        let s = String::from_utf8_lossy(&o.stdout);
        assert!(
            !s.contains("rt_alloc_count"),
            "release binary unexpectedly carries rt_alloc_count"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
