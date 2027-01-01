use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use pawift::multiunit::{compile_project, compile_units_in_memory};

#[test]
fn s4_units_golden_l1_to_l5() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest.join("tests/s4_units");
    let root = dir.join("app.sw");
    let expect_filters = fs::read_to_string(dir.join("expect_filters.pas")).unwrap();
    let expect_app = fs::read_to_string(dir.join("expect_app.pas")).unwrap();

    // L1: 0 diagnostics
    let out = compile_project(&root, &[], true);
    assert!(
        out.diags.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diags
    );
    assert_eq!(out.units.len(), 2);
    assert_eq!(out.units[0].0, "filters");
    assert_eq!(out.units[1].0, "app");

    // L2: Byte-for-byte golden match for both filters.pas and app.pas
    assert_eq!(out.units[0].1, expect_filters, "filters.pas mismatch");
    assert_eq!(out.units[1].1, expect_app, "app.pas mismatch");

    // L3, L4, L5: Compile with fpc -Sew -dS2P_RT_GUARD and run -> ExitCode = 0
    let tmp = std::env::temp_dir().join("pawift_s4_units_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    for (name, pas) in &out.units {
        fs::write(tmp.join(format!("{name}.pas")), pas).unwrap();
    }

    let rt_dir = manifest.join("runtime");
    let fpc_out = Command::new("fpc")
        .args([
            "-O3",
            "-CfSSE42",
            "-Cr-",
            "-Sew",
            "-dS2P_RT_GUARD",
            &format!("-Fu{}", rt_dir.display()),
            &format!("-Fu{}", tmp.display()),
            &format!("-FE{}", tmp.display()),
        ])
        .arg(tmp.join("app.pas"))
        .output()
        .expect("failed to invoke fpc");
    assert!(
        fpc_out.status.success(),
        "fpc failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&fpc_out.stdout),
        String::from_utf8_lossy(&fpc_out.stderr)
    );

    let run_status = Command::new(tmp.join("app"))
        .status()
        .expect("failed to execute app");
    let _ = fs::remove_dir_all(&tmp);
    assert_eq!(
        run_status.code(),
        Some(0),
        "app exited with non-zero code (99 means RealtimeGuard caught an allocation)"
    );
}

fn units(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn assert_mu_diag(root: &str, pairs: &[(&str, &str)], expected_code: &str) {
    let out = compile_units_in_memory(root, &units(pairs), false);
    assert!(
        out.diags.iter().any(|(_, d)| d.code == expected_code),
        "expected {expected_code}, got: {:?}",
        out.diags
    );
}

#[test]
fn mu_n01_cyclic_import() {
    assert_mu_diag(
        "a",
        &[("a", "import b;"), ("b", "import a;")],
        "E0440",
    );
}

#[test]
fn mu_n02_non_root_main() {
    assert_mu_diag(
        "app",
        &[
            ("filters", "func main() -> i32 { return 0; }"),
            ("app", "import filters; func main() -> i32 { return 0; }"),
        ],
        "E0441",
    );
}

#[test]
fn mu_n03_private_helper_access() {
    assert_mu_diag(
        "app",
        &[
            ("filters", "func helper() -> f32 { return 0.0f32; }"),
            ("app", "import filters; func main() -> i32 { let x: f32 = helper(); return 0; }"),
        ],
        "E0442",
    );
}

#[test]
fn mu_n04_missing_import() {
    assert_mu_diag("app", &[("app", "import nosuch;")], "E0443");
}

#[test]
fn mu_n05_module_stem_mismatch() {
    assert_mu_diag("filters", &[("filters", "module other;")], "E0443");
}

#[test]
fn mu_n06_global_pub_collision() {
    assert_mu_diag(
        "app",
        &[
            ("u1", "@pub struct Gain { g: f32; }"),
            ("u2", "@pub struct Gain { g: f32; }"),
            ("app", "import u1, u2; func main() -> i32 { return 0; }"),
        ],
        "E0444",
    );
}

#[test]
fn mu_n07_pub_fn_exposes_private_type() {
    assert_mu_diag(
        "filters",
        &[(
            "filters",
            "struct Hidden { x: f32; } @pub func leak() -> Hidden { return Hidden(x: 0.0f32); }",
        )],
        "E0442",
    );
}

#[test]
fn mu_n08_duplicate_pub_ignored() {
    let out = compile_units_in_memory(
        "app",
        &units(&[
            ("u1", "@pub @pub func ok() -> i32 { return 1; }"),
            ("app", "import u1; func main() -> i32 { return ok(); }"),
        ]),
        false,
    );
    assert!(!out.has_errors(), "unexpected errors: {:?}", out.diags);
}

#[test]
fn mu_n09_cross_unit_effect_propagation() {
    assert_mu_diag(
        "app",
        &[
            ("filters", r#"@pub func label() -> String { return "f"; }"#),
            (
                "app",
                "import filters; @realtime func bad() -> i32 { let s: String = filters.label(); return 0; }",
            ),
        ],
        "E0301",
    );
}

#[test]
fn mu_n10_duplicate_import_ignored() {
    let out = compile_units_in_memory(
        "app",
        &units(&[
            ("filters", "@pub func ok() -> i32 { return 0; }"),
            ("app", "import filters; import filters; func main() -> i32 { return ok(); }"),
        ]),
        false,
    );
    assert!(!out.has_errors(), "unexpected errors: {:?}", out.diags);
}

#[test]
fn mu_n11_qualified_private_access() {
    assert_mu_diag(
        "app",
        &[
            ("filters", "func priv_fn() -> i32 { return 0; }"),
            ("app", "import filters; func main() -> i32 { return filters.priv_fn(); }"),
        ],
        "E0442",
    );
}

#[test]
fn mu_cross_unit_managed_result_type_identity() {
    let out = compile_units_in_memory(
        "app",
        &units(&[
            (
                "a",
                r#"@pub func pick(okflag: bool) -> Result<String, f32> { if okflag { return ok("hello"); } return err(-1.0f32); }"#,
            ),
            (
                "b",
                r#"import a; @pub func forward(okflag: bool) -> Result<String, f32> { return a.pick(okflag); }"#,
            ),
            (
                "app",
                r#"import b;
func local() -> Result<String, f32> { return ok("local"); }
func main() -> i32 {
  match b.forward(true) {
    ok(let s) => { if s == "hello" { return 0; } return 1; }
    err(let e) => { return 2; }
  }
  match local() {
    ok(let s) => { if s == "local" { return 0; } return 1; }
    err(let e) => { return 2; }
  }
  return 3;
}"#,
            ),
        ]),
        true,
    );
    assert!(!out.has_errors(), "unexpected diagnostics: {:?}", out.diags);
    let app = out
        .units
        .iter()
        .find(|(n, _)| n == "app")
        .map(|(_, p)| p.as_str())
        .expect("app unit emitted");
    let a_pas = out
        .units
        .iter()
        .find(|(n, _)| n == "a")
        .map(|(_, p)| p.as_str())
        .expect("a unit emitted");
    assert!(
        a_pas.contains("TRes_s_f32 = record"),
        "owner unit should declare the Result type:\n{a_pas}"
    );
    assert!(
        !app.contains("TRes_s_f32 = record"),
        "consumer unit must reuse the imported Result type:\n{app}"
    );

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp = std::env::temp_dir().join(format!("pawift_mu_res_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    for (name, pas) in &out.units {
        fs::write(tmp.join(format!("{name}.pas")), pas).unwrap();
    }
    let rt_dir = manifest.join("runtime");
    let fpc_out = Command::new("fpc")
        .args([
            "-O3",
            "-CfSSE42",
            "-Cr-",
            "-Sew",
            "-dS2P_RT_GUARD",
            &format!("-Fu{}", rt_dir.display()),
            &format!("-Fu{}", tmp.display()),
            &format!("-FE{}", tmp.display()),
        ])
        .arg(tmp.join("app.pas"))
        .output()
        .expect("failed to invoke fpc");
    assert!(
        fpc_out.status.success(),
        "fpc failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&fpc_out.stdout),
        String::from_utf8_lossy(&fpc_out.stderr)
    );
    let run = Command::new(tmp.join("app"))
        .status()
        .expect("failed to execute app");
    let _ = fs::remove_dir_all(&tmp);
    assert_eq!(run.code(), Some(0));
}
