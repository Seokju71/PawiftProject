use std::collections::HashMap;
use std::fs;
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
fn repr_c_struct_and_export_generate_header_and_pack_records() {
    let src = r#"module app;
@pub
@repr(C)
struct Vec2 {
  x: f32;
  y: f32;
}

@export(name: "vec2_add", cc: cdecl)
@effect(none)
func vec2Add(a: Vec2, b: Vec2) -> Vec2 {
  return Vec2(x: a.x + b.x, y: a.y + b.y);
}

func main() -> i32 { return 0; }
"#;
    let mut sources = HashMap::new();
    sources.insert("app".to_string(), src.to_string());
    let out = compile_units_in_memory("app", &sources, true);
    assert!(!out.has_errors(), "unexpected diags: {:?}", out.diags);
    let pas = &out.units[0].1;
    assert!(pas.contains("{$packrecords C}"), "missing C record packing:\n{pas}");
    assert!(pas.contains("{$push}") && pas.contains("{$pop}"));

    let header = out.c_headers.get("app").expect("header generated");
    assert!(header.contains("typedef struct Vec2 {"));
    assert!(header.contains("float x;"));
    assert!(header.contains("Vec2 vec2_add(Vec2 a, Vec2 b);"));

    // Syntax-check the generated header with the host C compiler when present.
    if Command::new("cc").arg("--version").output().is_ok() {
        let dir = std::env::temp_dir().join(format!("pawift_hdr_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let h = dir.join("app.h");
        let wrapped = format!(
            "#include <stdint.h>\n#include <stdbool.h>\n{header}\nint main(void){{return 0;}}\n"
        );
        fs::write(&h, wrapped).unwrap();
        let st = Command::new("cc")
            .args(["-std=c99", "-fsyntax-only", h.to_str().unwrap()])
            .status()
            .expect("run cc");
        let _ = fs::remove_dir_all(&dir);
        assert!(st.success(), "generated C header failed cc syntax check");
    }
}

#[test]
fn extern_requires_repr_c_for_struct_parameters_e0455() {
    assert_diag(
        r#"
struct Raw { a: i32; }
@extern(name: "f", lib: "m", cc: cdecl)
@effect(none)
func f(x: Raw) -> i32;
func main() -> i32 { return 0; }
"#,
        "E0455",
    );
}

#[test]
fn repr_c_rejects_non_c_fields_generics_and_bad_form_e0455() {
    assert_diag(
        r#"
@repr(C)
struct Bad { s: String; }
func main() -> i32 { return 0; }
"#,
        "E0455",
    );
    assert_diag(
        r#"
@repr(C)
struct Box<T: Numeric> { v: T; }
func main() -> i32 { return 0; }
"#,
        "E0455",
    );
    assert_diag(
        r#"
@repr(Rust)
struct Bad { x: i32; }
func main() -> i32 { return 0; }
"#,
        "E0455",
    );
}

#[test]
fn extern_with_scalar_and_repr_c_struct_is_accepted() {
    let src = r#"
@repr(C)
struct Pair { a: i32; b: f32; }
@extern(name: "pair_sum", lib: "m", cc: cdecl)
@effect(none)
func pairSum(p: Pair) -> f32;
func main() -> i32 { return 0; }
"#;
    let out = compile_source("ok", src, false);
    assert!(out.diags.is_empty(), "unexpected diags: {:?}", out.diags);
}
