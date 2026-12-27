use std::fs;
use std::path::Path;
use std::process::Command;

use pawift::compile_source;

#[test]
fn s0_fir_golden_l1_to_l4() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = fs::read_to_string(manifest.join("tests/s0_fir/source.sw")).unwrap();
    let expect = fs::read_to_string(manifest.join("tests/s0_fir/expect.pas")).unwrap();

    // L1: Lex + Parse + Typecheck with 0 diagnostics
    let out = compile_source("fir", &src, true);
    assert!(
        out.diags.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diags
    );

    // L2: Byte-for-byte golden match
    let pas = out.pascal.expect("expected emitted Pascal");
    assert_eq!(pas, expect, "emitted Pascal does not match expect.pas");

    // L3 & L4: Compile with fpc -Sew -dS2P_RT_GUARD and run -> ExitCode = 0
    let tmp = std::env::temp_dir().join("pawift_s0_fir_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let pas_path = tmp.join("fir.pas");
    fs::write(&pas_path, &pas).unwrap();

    let rt_dir = manifest.join("runtime");
    let fpc_out = Command::new("fpc")
        .args([
            "-O3",
            "-CfSSE42",
            "-Cr-",
            "-Sew",
            "-dS2P_RT_GUARD",
            &format!("-Fu{}", rt_dir.display()),
            &format!("-FE{}", tmp.display()),
        ])
        .arg(&pas_path)
        .output()
        .expect("failed to invoke fpc");
    assert!(
        fpc_out.status.success(),
        "fpc failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&fpc_out.stdout),
        String::from_utf8_lossy(&fpc_out.stderr)
    );

    let run_status = Command::new(tmp.join("fir"))
        .status()
        .expect("failed to execute fir");
    let _ = fs::remove_dir_all(&tmp);
    assert_eq!(run_status.code(), Some(0), "fir exited with non-zero code");
}

fn assert_diag(src: &str, expected_code: &str) {
    let out = compile_source("neg", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == expected_code),
        "expected diagnostic {expected_code}, got: {:?}",
        out.diags
    );
}

#[test]
fn s0_negative_t01_untyped_literal() {
    assert_diag("func main() -> i32 { let x = 1; return 0; }", "E0416");
}

#[test]
fn s0_negative_t02_f64_to_f32() {
    assert_diag("func main() -> i32 { let x: f32 = 0.99f64; return 0; }", "E0403");
}

#[test]
fn s0_negative_t03_case_insensitive_collision() {
    assert_diag(
        "func foo() -> i32 { return 0; } func Foo() -> i32 { return 1; }",
        "E0415",
    );
}

#[test]
fn s0_negative_t04_large_copy() {
    assert_diag(
        "var big: [f32; 32]; func main() -> i32 { let b: [f32; 32] = big; return 0; }",
        "E0404",
    );
}

#[test]
fn s0_negative_t05_uninitialized_read() {
    assert_diag("func main() -> f32 { var x: f32; return x; }", "E0425");
}

#[test]
fn s0_negative_t06_missing_return() {
    assert_diag("func f() -> i32 { if true { return 0; } }", "E0424");
}

#[test]
fn s0_negative_t07_int_literal_overflow() {
    assert_diag("func main() -> i32 { let x: u8 = 300; return 0; }", "E0407");
}

#[test]
fn s0_negative_t08_empty_return_in_value_fn() {
    assert_diag("func f() -> i32 { return; }", "E0403");
}

#[test]
fn s0_negative_t09_index_and_assign_mismatch() {
    assert_diag(
        "var buf: [f32; 4]; func f(pos: u8, x: f64) { buf[pos] = x; }",
        "E0403",
    );
}

#[test]
fn s0_negative_t10_array_to_scalar() {
    assert_diag(
        "var b: [f32; 4]; func main() -> i32 { let x: f32 = b; return 0; }",
        "E0403",
    );
}
