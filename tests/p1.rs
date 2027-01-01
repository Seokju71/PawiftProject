use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use pawift::compile_source;
use pawift::multiunit::compile_units_in_memory;

fn assert_diag(src: &str, code: &str) {
    let out = compile_source("neg", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == code),
        "expected {code}, got {:?}",
        out.diags
    );
}

#[test]
fn opaque_handle_bodyless_struct_with_extern_and_export() {
    let src = r#"module app;
@pub
@opaque
struct Handle;

@extern(name: "handle_open", lib: "c", cc: cdecl)
@effect(syscall)
func handle_open() -> MutPtr<Handle>;

@extern(name: "handle_close", lib: "c", cc: cdecl)
@effect(syscall)
func handle_close(h: MutPtr<Handle>);

@export(name: "app_wrap_open", cc: cdecl)
@effect(syscall)
func app_wrap_open() -> MutPtr<Handle> {
  return handle_open();
}

@export(name: "app_wrap_close", cc: cdecl)
@effect(syscall)
func app_wrap_close(h: MutPtr<Handle>) {
  handle_close(h);
}

func main() -> i32 { return 0; }
"#;
    let mut sources = HashMap::new();
    sources.insert("app".to_string(), src.to_string());
    let out = compile_units_in_memory("app", &sources, true);
    assert!(!out.has_errors(), "unexpected diags: {:?}", out.diags);
    let header = out.c_headers.get("app").expect("header generated");
    assert!(header.contains("typedef struct Handle Handle;"), "missing forward decl:\n{header}");
    assert!(header.contains("Handle* app_wrap_open(void);"), "missing open decl:\n{header}");
    assert!(header.contains("void app_wrap_close(Handle *h);"), "missing close decl:\n{header}");
    if Command::new("cc").arg("--version").output().is_ok() {
        let wrapped = format!(
            "#include <stdint.h>\n#include <stdbool.h>\n{header}\nint main(void){{return 0;}}\n"
        );
        let path = std::env::temp_dir().join(format!("pawift_p1_hdr_{}.c", std::process::id()));
        std::fs::write(&path, wrapped).unwrap();
        let st = Command::new("cc")
            .args(["-std=c99", "-fsyntax-only", path.to_str().unwrap()])
            .status()
            .expect("run cc");
        let _ = std::fs::remove_file(&path);
        assert!(st.success(), "generated C header failed cc syntax check");
    }
}

#[test]
fn opaque_handle_cannot_be_constructed_outside_defining_unit() {
    let handle = r#"module handle;
@pub
@opaque
struct H;
"#;
    let app = r#"module app;
import handle;
func main() -> i32 {
  let h: H = H();
  return 0;
}
"#;
    let mut sources = HashMap::new();
    sources.insert("handle".to_string(), handle.to_string());
    sources.insert("app".to_string(), app.to_string());
    let out = compile_units_in_memory("app", &sources, false);
    assert!(
        out.diags.iter().any(|(u, d)| u == "app" && d.code == "E0442"),
        "expected E0442 for opaque construction, got {:?}",
        out.diags
    );
}

#[test]
fn opaque_empty_with_repr_c_rejected_e0455() {
    assert_diag(
        r#"
@opaque
@repr(C)
struct H;
func main() -> i32 { return 0; }
"#,
        "E0455",
    );
}

#[test]
fn cfg_filters_platform_declarations() {
    let src = r#"
@cfg(os: "windows")
func platform() -> i32 { return 1; }

@cfg(os: "linux")
func platform() -> i32 { return 2; }

func main() -> i32 { return platform(); }
"#;
    let out = compile_source("app", src, false);
    assert!(out.diags.is_empty(), "unexpected diags: {:?}", out.diags);
}

#[test]
fn new_effects_forbidden_on_realtime_and_pas_effect_e0450() {
    for eff in ["blocking", "syscall", "lock"] {
        let src = format!(
            r#"
@pas_effect({eff})
@realtime
func f(x: f32) -> f32 {{
  var out: f32 = x;
  @pas {{ out := out + 1.0; }}
  return out;
}}
func main() -> i32 {{ return 0; }}
"#
        );
        assert_diag(&src, "E0450");
    }
}

#[test]
fn blocking_effect_propagates_to_realtime_caller_e0301() {
    assert_diag(
        r#"
@pas_effect(blocking)
func wait_op(x: f32) -> f32 {
  var out: f32 = x;
  @pas { out := out + 1.0; }
  return out;
}
@realtime
func rt(x: f32) -> f32 { return wait_op(x); }
func main() -> i32 { return 0; }
"#,
        "E0301",
    );
    assert_diag(
        r#"
@pas_effect(syscall)
func syscall_op(x: f32) -> f32 {
  var out: f32 = x;
  @pas { out := out + 1.0; }
  return out;
}
@realtime
func rt(x: f32) -> f32 { return syscall_op(x); }
func main() -> i32 { return 0; }
"#,
        "E0301",
    );
    assert_diag(
        r#"
@pas_effect(lock)
func lock_op(x: f32) -> f32 {
  var out: f32 = x;
  @pas { out := out + 1.0; }
  return out;
}
@realtime
func rt(x: f32) -> f32 { return lock_op(x); }
func main() -> i32 { return 0; }
"#,
        "E0301",
    );
}

fn run_pawift_src(name: &str, src: &str) -> Option<i32> {
    let dir = std::env::temp_dir().join(format!("pawift_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("main.sw");
    fs::write(&file, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pawift"))
        .args(["run", file.to_str().unwrap()])
        .output()
        .expect("failed to run pawift");
    let _ = fs::remove_dir_all(&dir);
    if !out.status.success() {
        eprintln!(
            "stdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    out.status.code()
}

#[test]
fn heap_stdlib_box_rc_arc_e2e() {
    let src = r#"
module main;
import heap;

func main() -> i32 {
  var b: Box<i32> = heap.box_new::<i32>(42);
  if b.get() != 42 { return 1; }
  b.set(99);
  if b.get() != 99 { return 2; }
  if b.is_null() { return 3; }
  b.free();
  if !b.is_null() { return 4; }

  var r: Rc<i32> = heap.rc_new::<i32>(7);
  heap.rc_retain(r);
  if r.strong_count() != 2 { return 5; }
  heap.rc_release(r);
  if r.strong_count() != 1 { return 6; }
  heap.rc_release(r);

  var a: Arc<i32> = heap.arc_new::<i32>(11);
  heap.arc_retain(a);
  if a.strong_count() != 2 { return 7; }
  heap.arc_release(a);
  if a.strong_count() != 1 { return 8; }
  heap.arc_release(a);

  var bs: Box<String> = heap.box_new::<String>("hello");
  if bs.get() != "hello" { return 9; }
  bs.free();
  return 0;
}
"#;
    assert_eq!(run_pawift_src("p1_heap", src), Some(0));
}

#[test]
fn heap_free_outside_unsafe_e0437() {
    assert_diag(
        r#"
func main() -> i32 {
  let p: MutPtr<i32> = heap_alloc();
  heap_free<i32>(p);
  return 0;
}
"#,
        "E0437",
    );
}

#[test]
fn heap_free_finalizes_managed_element_codegen() {
    let src = r#"
func main() -> i32 {
  let p: MutPtr<String> = heap_alloc<String>();
  unsafe {
    p.write("managed");
    heap_free<String>(p);
  }
  return 0;
}
"#;
    let out = compile_source("heapfin", src, true);
    assert!(out.diags.is_empty(), "unexpected diagnostics: {:?}", out.diags);
    let pas = out.pascal.expect("expected emitted Pascal");
    assert!(pas.contains("Finalize(p^);"), "missing Finalize in:\n{pas}");
    assert!(pas.contains("rt_heap_check_free(p);"), "missing pre-free check:\n{pas}");
}

#[test]
fn heap_stats_and_double_free_debug_guard() {
    let stats_src = r#"
module main;
import heap;

func main() -> i32 {
  let b0: i64 = heap.live_blocks();
  let a0: i64 = heap.total_allocs();
  var b: Box<i32> = heap.box_new::<i32>(7);
  if heap.live_blocks() != b0 + 1 { return 1; }
  if heap.total_allocs() != a0 + 1 { return 2; }
  // @opaque hides raw Box fields from other units.
  b.free();
  if heap.live_blocks() != b0 { return 3; }
  if heap.live_bytes() != 0 { return 4; }
  return 0;
}
"#;
    assert_eq!(run_pawift_src("p1_heap_stats", stats_src), Some(0));

    let double_free_src = r#"
func main() -> i32 {
  let p: MutPtr<i32> = heap_alloc<i32>();
  unsafe {
    p.write(1);
    heap_free<i32>(p);
    heap_free<i32>(p);
  }
  return 0;
}
"#;
    assert_eq!(run_pawift_src("p1_double_free", double_free_src), Some(1));

    let uaf_src = r#"
func main() -> i32 {
  let p: MutPtr<i32> = heap_alloc<i32>();
  unsafe {
    p.write(1);
    heap_free<i32>(p);
    heap_check_access<i32>(p);
  }
  return 0;
}
"#;
    assert_eq!(run_pawift_src("p1_uaf_check", uaf_src), Some(1));
}

#[test]
fn heap_opaque_blocks_external_field_access() {
    let heap = r#"module heap;
@pub
@opaque
struct Box<T> {
  ptr: MutPtr<T>;
}
"#;
    let app = r#"module app;
import heap;
func main() -> i32 {
  let b: Box<i32> = Box(ptr: null_ptr());
  return 0;
}
"#;
    let mut sources = HashMap::new();
    sources.insert("heap".to_string(), heap.to_string());
    sources.insert("app".to_string(), app.to_string());
    let out = compile_units_in_memory("app", &sources, false);
    assert!(
        out.diags.iter().any(|d| d.1.code == "E0442"),
        "expected E0442, got {:?}",
        out.diags
    );
}
