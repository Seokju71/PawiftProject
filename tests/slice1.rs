use std::fs;
use std::path::Path;
use std::process::Command;

use pawift::compile_source;
use pawift::diag::Severity;

#[test]
fn s1_pole_golden_l1_to_l5() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = fs::read_to_string(manifest.join("tests/s1_pole/source.sw")).unwrap();
    let expect = fs::read_to_string(manifest.join("tests/s1_pole/expect.pas")).unwrap();

    // L1: 0 errors, expected W0430 warning on discarded apply(...)
    let out = compile_source("s1_pole", &src, true);
    assert!(!out.has_errors(), "unexpected errors: {:?}", out.diags);
    assert!(
        out.diags
            .iter()
            .any(|d| d.code == "W0430" && d.severity == Severity::Warning),
        "expected W0430 warning for discarded apply(), got: {:?}",
        out.diags
    );

    // L2: Byte-for-byte golden match
    let pas = out.pascal.expect("expected emitted Pascal");
    assert_eq!(pas, expect, "emitted Pascal does not match expect.pas");

    // L3, L4, L5: Compile with fpc -Sew -dS2P_RT_GUARD and run -> ExitCode = 0 (rt_alloc_count = 0)
    let tmp = std::env::temp_dir().join("pawift_s1_pole_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let pas_path = tmp.join("s1_pole.pas");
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

    let run_status = Command::new(tmp.join("s1_pole"))
        .status()
        .expect("failed to execute s1_pole");
    let _ = fs::remove_dir_all(&tmp);
    assert_eq!(
        run_status.code(),
        Some(0),
        "s1_pole exited with non-zero code (99 means RealtimeGuard caught an allocation)"
    );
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
fn s1_u01_transitive_effect() {
    assert_diag(
        r#"
        @cold func tag() -> String { return "x"; }
        @realtime func bad() -> i32 { let s: String = tag(); return 0; }
        "#,
        "E0301",
    );
}

#[test]
fn s1_u02_direct_string_in_realtime() {
    assert_diag(
        r#"@realtime func bad2() -> String { return "x"; }"#,
        "E0301",
    );
}

#[test]
fn s1_u03_struct_field_initializer() {
    assert_diag("struct S { y: f32 = 0.0f32; }", "E0414");
}

#[test]
fn s1_u04_mutating_on_let() {
    assert_diag(
        r#"
        struct OnePole {
          y: f32;
          mutating func step(x: f32) -> f32 { y = x; return y; }
        }
        func main() -> i32 {
          let s: OnePole = OnePole(y: 0.0f32);
          let r: f32 = s.step(1.0);
          return 0;
        }
        "#,
        "E0427",
    );
}

#[test]
fn s1_u05_mutate_in_non_mutating_method() {
    assert_diag(
        r#"
        struct OnePole {
          y: f32;
          func bad() -> f32 { y = 1.0f32; return y; }
        }
        "#,
        "E0428",
    );
}

#[test]
fn s1_u06_inout_missing_amp() {
    assert_diag(
        r#"
        struct S { y: f32; }
        func f(s: inout S) { s.y = 1.0f32; }
        func main() -> i32 { var s: S = S(y: 0.0f32); f(s); return 0; }
        "#,
        "E0429",
    );
}

#[test]
fn s1_u07_inout_temp_rvalue() {
    assert_diag(
        r#"
        func f(x: inout f32) { x = 1.0f32; }
        func main() -> i32 { f(&1.0f32); return 0; }
        "#,
        "E0429",
    );
}

#[test]
fn s1_u08_non_exhaustive_match() {
    assert_diag(
        r#"
        enum Mode { bypass, lowpass, hold }
        func f(m: Mode) -> i32 {
          match m {
            Mode.bypass => { return 0; }
          }
          return 1;
        }
        "#,
        "E0409",
    );
}

#[test]
fn s1_u09_struct_copy_size_threshold() {
    // 8B struct copy passes
    let ok = compile_source(
        "ok8",
        r#"
        struct Small { a: f32; b: f32; }
        func main() -> i32 {
          let s: Small = Small(a: 1.0f32, b: 2.0f32);
          let b: Small = s;
          return 0;
        }
        "#,
        false,
    );
    assert!(!ok.has_errors(), "8B struct copy should succeed: {:?}", ok.diags);

    // 68B struct copy fails with E0404
    assert_diag(
        r#"
        struct Big { a: [f32; 17]; }
        var g: Big;
        func main() -> i32 { let b: Big = g; return 0; }
        "#,
        "E0404",
    );
}

#[test]
fn s1_u10_unreachable_match_arm() {
    assert_diag(
        r#"
        enum Mode { bypass, lowpass }
        func f(m: Mode) -> i32 {
          match m {
            Mode.bypass => { return 0; }
            Mode.lowpass => { return 1; }
            _ => { return 2; }
          }
        }
        "#,
        "W0431",
    );
}

#[test]
fn s1_u11_enum_payload_arity() {
    assert_diag(
        r#"
        enum Command { set(f32), reset }
        func main() -> i32 {
          let c: Command = Command.set(1.0f32, 2.0f32);
          return 0;
        }
        "#,
        "E0403",
    );
}

#[test]
fn s1_u12_struct_missing_field() {
    assert_diag(
        r#"
        struct OnePole { y: f32; a: f32; }
        func main() -> i32 {
          let s: OnePole = OnePole(y: 0.0f32);
          return 0;
        }
        "#,
        "E0403",
    );
}

#[test]
fn s1_u13_discard_non_void_warning() {
    let out = compile_source(
        "w430",
        r#"
        func f() -> i32 { return 1; }
        func main() -> i32 { f(); return 0; }
        "#,
        false,
    );
    assert!(!out.has_errors());
    assert!(out.diags.iter().any(|d| d.code == "W0430"));
}
