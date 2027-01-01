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

#[test]
fn mu_cross_unit_type_param_struct_generic_methods_and_dyn() {
    let out = compile_units_in_memory(
        "app",
        &units(&[
            (
                "libmod",
                r#"module libmod;
@pub
interface SumI {
  func sum() -> f32;
}

@pub
struct Box<T: Numeric> {
  value: T;
  @pub
  func get() -> T { return value; }
  @pub
  mutating func set(v: T) { value = v; }
  @pub
  func pick<U: Numeric>(x: U, y: U) -> U { return x; }
}

@pub
struct Arr<const N: i32>: SumI {
  data: [f32; N];
  @pub
  func sum() -> f32 {
    var s: f32 = 0.0f32;
    for i: i32 in 0..<N { s = s + data[i]; }
    return s;
  }
  @pub
  func add<T: Numeric>(x: T) -> T { return x; }
}

@pub
func makeBox() -> Box<i32> {
  return Box<i32>(value: 2);
}

@pub
func makeArr4() -> Arr<4> {
  var b: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  return Arr<4>(data: b);
}"#,
            ),
            (
                "app",
                r#"module app;
import libmod;
func main() -> i32 {
  var b: Box<i32> = libmod.makeBox();
  b.set(5);
  let r: i32 = b.get();
  let p: f32 = b.pick::<f32>(1.5f32, 2.5f32);
  var a: Arr<4> = libmod.makeArr4();
  let d: dyn SumI = &a as dyn SumI;
  let s: f32 = d.sum();
  let x: i32 = a.add::<i32>(4);
  if r == 5 && p == 1.5f32 && s == 10.0f32 && x == 4 { return 0; }
  return 1;
}"#,
            ),
        ]),
        true,
    );
    assert!(!out.has_errors(), "unexpected diagnostics: {:?}", out.diags);
    let lib_pas = out
        .units
        .iter()
        .find(|(n, _)| n == "libmod")
        .map(|(_, p)| p.as_str())
        .expect("libmod unit emitted");
    let app_pas = out
        .units
        .iter()
        .find(|(n, _)| n == "app")
        .map(|(_, p)| p.as_str())
        .expect("app unit emitted");
    assert!(lib_pas.contains("TBox__gi32 = record"), "{lib_pas}");
    assert!(lib_pas.contains("TArr__c4 = record"), "{lib_pas}");
    assert!(!app_pas.contains("TBox__gi32 = record"), "{app_pas}");
    assert!(!app_pas.contains("TArr__c4 = record"), "{app_pas}");

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp = std::env::temp_dir().join(format!("pawift_mu_generic_{}", std::process::id()));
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

#[test]
fn mu_cross_unit_const_generic_struct_mono_and_methods() {
    let out = compile_units_in_memory(
        "app",
        &units(&[
            (
                "libmod",
                r#"module libmod;
func scale(v: f32) -> f32 { return v * 2.0f32; }

@pub
struct Arr<const N: i32> {
  data: [f32; N];

  @pub
  @realtime
  func sum() -> f32 {
    var s: f32 = 0.0f32;
    for i: i32 in 0..<N { s = s + data[i]; }
    return s;
  }

  @pub
  mutating func set(i: i32, v: f32) { data[i] = scale(v); }
}

@pub
func make4() -> Arr<4> {
  var buf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  return Arr<4>(data: buf);
}"#,
            ),
            (
                "app",
                r#"module app;
import libmod;
func main() -> i32 {
  var a: Arr<4> = libmod.make4();
  var buf2: [f32; 2] = [5.0f32, 6.0f32];
  var b: Arr<2> = Arr<2>(data: buf2);
  b.set(1, 10.0f32);
  let s1: f32 = a.sum();
  let s2: f32 = b.sum();
  if s1 == 10.0f32 && s2 == 25.0f32 { return 0; }
  return 1;
}"#,
            ),
        ]),
        true,
    );
    assert!(!out.has_errors(), "unexpected diagnostics: {:?}", out.diags);
    let lib_pas = out
        .units
        .iter()
        .find(|(n, _)| n == "libmod")
        .map(|(_, p)| p.as_str())
        .expect("libmod unit emitted");
    let app_pas = out
        .units
        .iter()
        .find(|(n, _)| n == "app")
        .map(|(_, p)| p.as_str())
        .expect("app unit emitted");

    // The defining unit owns the monomorphic record, constructor, and methods.
    assert!(lib_pas.contains("TArr__c4 = record"), "{lib_pas}");
    assert!(lib_pas.contains("TArr__c2 = record"), "{lib_pas}");
    assert!(
        lib_pas.contains("function TArr__c4.sum: Single;"),
        "{lib_pas}"
    );
    assert!(
        lib_pas.contains("procedure TArr__c2.set_(i: LongInt; v: Single);"),
        "{lib_pas}"
    );
    assert!(
        lib_pas.contains("function TArr__c4_init(data: TA4f32): TArr__c4;"),
        "{lib_pas}"
    );
    // Consumers reuse the owner's type and structural alias instead of
    // redeclaring distinct FPC types.
    assert!(!app_pas.contains("TArr__c4 = record"), "{app_pas}");
    assert!(!app_pas.contains("TArr__c2 = record"), "{app_pas}");
    assert!(!app_pas.contains("TA4f32 = array"), "{app_pas}");
    assert!(!app_pas.contains("TA2f32 = array"), "{app_pas}");

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp = std::env::temp_dir().join(format!("pawift_mu_cg_{}", std::process::id()));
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

#[test]
fn mu_cross_unit_generic_function_multiple_instantiations() {
    let out = compile_units_in_memory(
        "app",
        &units(&[
            (
                "libgen",
                r#"module libgen;
@pub
func first_of<T>(a: T, b: T) -> T { return a; }

@pub
func wrap<T>(v: T) -> Box<T> { return Box<T>(value: v); }

@pub
struct Box<T> {
  value: T;
  @pub
  func get() -> T { return value; }
}"#,
            ),
            (
                "app",
                r#"module app;
import libgen;
func main() -> i32 {
  let a: i32 = libgen.first_of::<i32>(1, 2);
  let s: String = libgen.first_of::<String>("x", "y");
  var b: Box<i32> = libgen.wrap::<i32>(7);
  let v: i32 = b.get();
  if a == 1 && s == "x" && v == 7 { return 0; }
  return 1;
}"#,
            ),
        ]),
        true,
    );
    assert!(!out.has_errors(), "unexpected diagnostics: {:?}", out.diags);
    let lib_pas = out
        .units
        .iter()
        .find(|(n, _)| n == "libgen")
        .map(|(_, p)| p.as_str())
        .expect("libgen unit emitted");
    let app_pas = out
        .units
        .iter()
        .find(|(n, _)| n == "app")
        .map(|(_, p)| p.as_str())
        .expect("app unit emitted");
    assert!(lib_pas.contains("function first_of__gi32("), "{lib_pas}");
    assert!(lib_pas.contains("function first_of__gs("), "{lib_pas}");
    assert!(lib_pas.contains("function wrap__gi32("), "{lib_pas}");
    assert!(app_pas.contains("first_of__gi32("), "{app_pas}");
    assert!(app_pas.contains("first_of__gs("), "{app_pas}");
    // The generic template itself must not be emitted in the interface.
    assert!(!lib_pas.contains("function first_of("), "{lib_pas}");

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp = std::env::temp_dir().join(format!("pawift_mu_gfunc_{}", std::process::id()));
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

#[test]
fn mu_cross_unit_generic_effects_propagate() {
    let out = compile_units_in_memory(
        "app",
        &units(&[
            (
                "libeff",
                r#"module libeff;
@pub
struct Box<T> {
  value: T;
  @pub
  func tag() -> String { return "box"; }
}

@pub
func alloc_tag<T>(x: T) -> String { return "tag"; }"#,
            ),
            (
                "app",
                r#"module app;
import libeff;
@realtime
func bad_fn(b: Box<i32>) -> i32 {
  let s: String = libeff.alloc_tag::<i32>(1);
  return 0;
}
@realtime
func bad_method(b: Box<i32>) -> i32 {
  let s: String = b.tag();
  return 0;
}
func main() -> i32 { return 0; }"#,
            ),
        ]),
        false,
    );
    let rt_diags: Vec<_> = out
        .diags
        .iter()
        .filter(|(u, d)| u == "app" && d.code == "E0301")
        .collect();
    assert!(
        rt_diags.len() >= 2,
        "expected E0301 for generic function and method effects, got: {:?}",
        out.diags
    );
}

#[test]
fn mu_cross_unit_send_sync_markers() {
    let ok = compile_units_in_memory(
        "app",
        &units(&[
            (
                "libss",
                r#"module libss;
@pub
@send
@sync
struct SyncToken { value: i32; }

@send
struct SendOnly { value: i32; }

@pub
struct Plain { value: i32; }"#,
            ),
            (
                "app",
                r#"module app;
import libss;
@cold
func send_it<T: Send>(x: T) -> T { return x; }
@cold
func share_it<T: Sync>(x: T) -> T { return x; }
@shared
var g: SyncToken;
func main() -> i32 {
  let t: SyncToken = SyncToken(value: 3);
  let t2: SyncToken = send_it::<SyncToken>(t);
  let t3: SyncToken = share_it::<SyncToken>(t2);
  return t3.value - 3;
}"#,
            ),
        ]),
        false,
    );
    assert!(!ok.has_errors(), "unexpected diagnostics: {:?}", ok.diags);

    let bad = compile_units_in_memory(
        "app",
        &units(&[
            (
                "libss",
                r#"module libss;
@pub
struct Plain { value: i32; }"#,
            ),
            (
                "app",
                r#"module app;
import libss;
@cold
func send_it<T: Send>(x: T) -> T { return x; }
func main() -> i32 {
  let p: Plain = Plain(value: 1);
  let p2: Plain = send_it::<Plain>(p);
  return 0;
}"#,
            ),
        ]),
        false,
    );
    assert!(
        bad.diags
            .iter()
            .any(|(u, d)| u == "app" && d.code == "E0419"),
        "expected E0419 for unmarked imported struct, got: {:?}",
        bad.diags
    );
}
