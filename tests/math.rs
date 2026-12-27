use std::path::PathBuf;
use std::process::Command;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

#[test]
fn math_dsp_e2e_runs_with_rt_guard() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ex = manifest.join("examples/ex10_math_dsp.sw");
    let out = Command::new(pawift_bin())
        .args(["run", ex.to_str().unwrap()])
        .output()
        .expect("failed to run ex10_math_dsp.sw");
    assert!(
        out.status.success(),
        "ex10_math_dsp failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("math.sw verified"),
        "unexpected stdout: {stdout}"
    );
}
