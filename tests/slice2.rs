use std::fs;
use std::path::Path;
use std::process::Command;

use pawift::compile_source;

#[test]
fn s2_dyn_golden_l1_to_l5() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = fs::read_to_string(manifest.join("tests/s2_dyn/source.sw")).unwrap();
    let expect = fs::read_to_string(manifest.join("tests/s2_dyn/expect.pas")).unwrap();

    // L1: 0 diagnostics
    let out = compile_source("s2_dyn", &src, true);
    assert!(
        out.diags.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diags
    );

    // L2: Byte-for-byte golden match
    let pas = out.pascal.expect("expected emitted Pascal");
    assert_eq!(pas, expect, "emitted Pascal does not match expect.pas");

    // L3, L4, L5: Compile with fpc -Sew -dS2P_RT_GUARD and run -> ExitCode = 0 (rt_alloc_count = 0)
    let tmp = std::env::temp_dir().join("pawift_s2_dyn_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let pas_path = tmp.join("s2_dyn.pas");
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

    let run_status = Command::new(tmp.join("s2_dyn"))
        .status()
        .expect("failed to execute s2_dyn");
    let _ = fs::remove_dir_all(&tmp);
    assert_eq!(
        run_status.code(),
        Some(0),
        "s2_dyn exited with non-zero code (99 means RealtimeGuard caught an allocation)"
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
fn s2_w01_generic_constraint_violation() {
    assert_diag(
        r#"
        func f<T: Float>(x: T) -> T { return x; }
        func main() -> i32 { let r: i32 = f<i32>(1); return r; }
        "#,
        "E0419",
    );
}

#[test]
fn s2_w02_empty_struct() {
    assert_diag("struct Empty {}", "E0432");
}

#[test]
fn s2_w03_generic_c6_large_copy() {
    assert_diag(
        r#"
        struct Big { a: [f32; 32]; }
        var big: Big;
        func id<T>(x: T) -> T { return x; }
        func main() -> i32 { let r: Big = id(big); return 0; }
        "#,
        "E0405",
    );
}

#[test]
fn s2_w04_ambiguous_overload_literal() {
    assert_diag(
        r#"
        func h(x: f32) -> f32 { return x; }
        func h(x: i32) -> i32 { return x; }
        func main() -> i32 { let r: i32 = h(1); return r; }
        "#,
        "E0420",
    );
}

#[test]
fn s2_w05_duplicate_signature() {
    assert_diag(
        r#"
        func h(x: f32) -> f32 { return x; }
        func h(x: f32) -> f32 { return x; }
        "#,
        "E0421",
    );
}

#[test]
fn s2_w06_missing_interface_method() {
    assert_diag(
        r#"
        interface Processor {
          func gain() -> f32;
          mutating func bump() -> f32;
        }
        struct S: Processor {
          g: f32;
          func gain() -> f32 { return g; }
        }
        "#,
        "E0417",
    );
}

#[test]
fn s2_w07_dyn_in_struct_field() {
    assert_diag(
        r#"
        interface Processor { func gain() -> f32; }
        struct S { d: dyn Processor; }
        "#,
        "E0418",
    );
}

#[test]
fn s2_w08_dyn_as_return_type() {
    assert_diag(
        r#"
        interface Processor { func gain() -> f32; }
        func f(d: dyn Processor) -> dyn Processor { return d; }
        "#,
        "E0418",
    );
}

#[test]
fn s2_w09_dyn_cast_on_let() {
    assert_diag(
        r#"
        interface Processor { func gain() -> f32; }
        struct Gain: Processor { g: f32; func gain() -> f32 { return g; } }
        func use_p(d: dyn Processor) -> f32 { return d.gain(); }
        func main() -> i32 {
          let g: Gain = Gain(g: 0.5f32);
          let r: f32 = use_p(&g as dyn Processor);
          return 0;
        }
        "#,
        "E0429",
    );
}

#[test]
fn s2_w10_mutating_on_let() {
    assert_diag(
        r#"
        struct Gain {
          g: f32;
          mutating func bump() -> f32 { g = g + 1.0f32; return g; }
        }
        func main() -> i32 {
          let g: Gain = Gain(g: 0.5f32);
          let r: f32 = g.bump();
          return 0;
        }
        "#,
        "E0427",
    );
}

#[test]
fn s2_w11_float_literal_for_numeric_generic() {
    assert_diag(
        "func f<T: Numeric>(x: T) -> T { var y: T = 0.5; return y; }",
        "E0403",
    );
}

#[test]
fn s2_w12_unknown_method_on_other_struct() {
    assert_diag(
        r#"
        struct A { x: f32; func f() -> f32 { return x; } }
        struct B { x: f32; }
        func main() -> i32 {
          let b: B = B(x: 1.0f32);
          let r: f32 = b.f();
          return 0;
        }
        "#,
        "E0401",
    );
}

#[test]
fn s2_w13_generic_arg_type_mismatch() {
    assert_diag(
        r#"
        func dot<T: Numeric>(a: [T; 4], b: [T; 4]) -> T { return a[0]; }
        func main() -> i32 {
          let a: [i32; 4] = [1, 2, 3, 4];
          let b: [i32; 4] = [1, 1, 1, 1];
          let r: f32 = dot<f32>(a, b);
          return 0;
        }
        "#,
        "E0403",
    );
}

#[test]
fn s2_w14_interface_signature_mismatch() {
    assert_diag(
        r#"
        interface Processor { func gain() -> f32; }
        struct Gain: Processor { g: f64; func gain() -> f64 { return g; } }
        "#,
        "E0417",
    );
}

#[test]
fn s2_l4_dyn_non_realtime_method_in_realtime_fn() {
    assert_diag(
        r#"
        interface Named { func label() -> String; }
        @realtime func bad(n: dyn Named) -> i32 { let s: String = n.label(); return 0; }
        "#,
        "E0301",
    );
}
