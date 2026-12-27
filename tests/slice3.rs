use std::fs;
use std::path::Path;
use std::process::Command;

use pawift::compile_source;

#[test]
fn s3_opt_golden_l1_to_l5() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = fs::read_to_string(manifest.join("tests/s3_opt/source.sw")).unwrap();
    let expect = fs::read_to_string(manifest.join("tests/s3_opt/expect.pas")).unwrap();

    // L1: 0 diagnostics
    let out = compile_source("s3_opt", &src, true);
    assert!(
        out.diags.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diags
    );

    // L2: Byte-for-byte golden match
    let pas = out.pascal.expect("expected emitted Pascal");
    assert_eq!(pas, expect, "emitted Pascal does not match expect.pas");

    // L3, L4, L5: Compile with fpc -Sew -dS2P_RT_GUARD and run -> ExitCode = 0 (rt_alloc_count = 0)
    let tmp = std::env::temp_dir().join("pawift_s3_opt_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let pas_path = tmp.join("s3_opt.pas");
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

    let run_status = Command::new(tmp.join("s3_opt"))
        .status()
        .expect("failed to execute s3_opt");
    let _ = fs::remove_dir_all(&tmp);
    assert_eq!(
        run_status.code(),
        Some(0),
        "s3_opt exited with non-zero code (99 means RealtimeGuard caught an allocation)"
    );
}

#[test]
fn s3_export_emits_cdecl_and_exports() {
    let src = r#"
        @export(name: "s3_mul", cc: cdecl)
        @effect(none)
        func mul(a: f32, b: f32) -> f32 {
          return a * b;
        }
    "#;
    let out = compile_source("s3_exp", src, true);
    assert!(!out.has_errors(), "unexpected errors: {:?}", out.diags);
    let pas = out.pascal.unwrap();
    assert!(pas.contains("function mul(a: Single; b: Single): Single; cdecl;"));
    assert!(pas.contains("exports mul name 's3_mul';"));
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
fn s3_x01_extern_missing_effect() {
    assert_diag(
        r#"@extern(name: "fabsf", lib: "m", cc: cdecl) func fabsf(x: f32) -> f32;"#,
        "E0433",
    );
}

#[test]
fn s3_x02_extern_with_body() {
    assert_diag(
        r#"@extern(name: "f", lib: "m") @effect(none) func f(x: f32) -> f32 { return x; }"#,
        "E0435",
    );
}

#[test]
fn s3_x03_export_missing_effect() {
    assert_diag(
        r#"@export(name: "s3_mul", cc: cdecl) func mul(a: f32, b: f32) -> f32 { return a * b; }"#,
        "E0433",
    );
}

#[test]
fn s3_x04_duplicate_export_name() {
    assert_diag(
        r#"
        @export(name: "dup", cc: cdecl) @effect(none) func f1(x: f32) -> f32 { return x; }
        @export(name: "dup", cc: cdecl) @effect(none) func f2(x: f32) -> f32 { return x; }
        "#,
        "E0434",
    );
}

#[test]
fn s3_x05_unknown_effect_name() {
    assert_diag(
        r#"@extern(name: "f") @effect(bogus) func f(x: f32) -> f32;"#,
        "E0433",
    );
}

#[test]
fn s3_x06_invalid_bitcast_combo() {
    assert_diag(
        r#"func main() -> i32 { let x: i64 = bitcast<i64>(1.0f32); return 0; }"#,
        "E0423",
    );
}

#[test]
fn s3_x07_fma_requires_avx2() {
    assert_diag(
        r#"func main() -> i32 { let x: f32 = fma(1.0f32, 2.0f32, 3.0f32); return 0; }"#,
        "E0413",
    );
}

#[test]
fn s3_x08_unwrap_in_realtime_allowed() {
    let out = compile_source(
        "ok_rt_unwrap",
        r#"
        @realtime
        func f() -> f32 {
          let x: f32? = none;
          let y: f32 = x!;
          return y;
        }
        "#,
        false,
    );
    assert!(!out.has_errors(), "unexpected errors: {:?}", out.diags);
}

#[test]
fn s3_x09_optional_match_missing_none() {
    assert_diag(
        r#"
        func f(o: f32?) -> f32 {
          match o {
            some(let v) => { return v; }
          }
          return 0.0f32;
        }
        "#,
        "E0409",
    );
}

#[test]
fn s3_x10_big_struct_copy() {
    assert_diag(
        r#"
        const ONES: [f32; 17] = [1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
                                 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
                                 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32];
        struct Big { v: [f32; 17]; }
        func main() -> i32 {
          let z: Big = Big(v: ONES);
          let w: Big = z;
          return 0;
        }
        "#,
        "E0404",
    );
}

#[test]
fn s3_x11_copy_type_mismatch() {
    assert_diag(
        r#"
        func main() -> i32 {
          var y: f32 = 0.0f32;
          let z: i32 = 1;
          copy(&y, z);
          return 0;
        }
        "#,
        "E0423",
    );
}

#[test]
fn s3_x12_redefine_builtin_some_none() {
    assert_diag("func some() -> i32 { return 0; }", "E0422");
    assert_diag("func none() -> i32 { return 0; }", "E0422");
}

#[test]
fn s3_x13_mutating_ext_method_on_let() {
    assert_diag(
        r#"
        struct Pair { a: f32; b: f32; }
        extension Pair {
          mutating func scale(k: f32) { a = a * k; }
        }
        func main() -> i32 {
          let p: Pair = Pair(a: 1.0f32, b: 2.0f32);
          p.scale(2.0f32);
          return 0;
        }
        "#,
        "E0427",
    );
}
