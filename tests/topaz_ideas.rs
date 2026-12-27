use std::fs;
use std::path::PathBuf;
use std::process::Command;

use pawift::compile_source;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

#[test]
fn topaz_features_e2e_runs_with_rt_guard() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ex = manifest.join("examples/ex11_topaz_features.sw");
    let out = Command::new(pawift_bin())
        .args(["run", ex.to_str().unwrap()])
        .output()
        .expect("failed to run ex11_topaz_features.sw");
    assert!(
        out.status.success(),
        "ex11_topaz_features failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("All 6 Topaz-inspired features verified"),
        "unexpected stdout: {stdout}"
    );
}

#[test]
fn realtime_defer_emits_zero_try_finally() {
    let src = r#"
@realtime
func bump(x: inout i32) { x = x + 1; }

@realtime
func rtWork(x: inout i32) -> i32 {
  defer bump(&x);
  return x;
}
"#;
    let out = compile_source("rt_defer_zero_exc", src, true);
    assert!(!out.has_errors(), "unexpected errors: {:?}", out.diags);
    let pas = out.pascal.expect("expected emitted Pascal");
    assert!(
        !pas.contains("finally"),
        "@realtime defer must NOT emit try..finally:\n{pas}"
    );
}

#[test]
fn realtime_defer_rejects_non_realtime_call_e0301() {
    let src = r#"
@realtime
func bad(x: i32) -> i32 {
  defer println(x);
  return x;
}
"#;
    let out = compile_source("rt_defer_bad", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == "E0301"),
        "expected E0301, got: {:?}",
        out.diags
    );
}

#[test]
fn sourcemap_reverse_maps_fpc_error_to_sw_file() {
    let tmp = std::env::temp_dir().join("pawift_sourcemap_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let sw = tmp.join("bad_pas.sw");
    fs::write(
        &sw,
        "module bad_pas;\n\nfunc main() -> i32 {\n  @pas {\n    bogus_undeclared_xyz := 1;\n  }\n  return 0;\n}\n",
    )
    .unwrap();
    let out = Command::new(pawift_bin())
        .args(["build", sw.to_str().unwrap()])
        .output()
        .expect("failed to invoke pawift build");
    assert!(!out.status.success(), "expected fpc error");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("bad_pas.sw:5"),
        "expected reverse-mapped .sw line 5 in stderr:\n{stderr}"
    );
    let _ = fs::remove_dir_all(&tmp);
}
