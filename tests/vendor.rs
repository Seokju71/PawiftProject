use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use pawift::multiunit::compile_project;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

fn lib_dirs(manifest: &Path) -> Vec<PathBuf> {
    vec![manifest.join("lib/core"), manifest.join("lib/vendor")]
}

fn raylib_available() -> bool {
    if let Ok(status) = Command::new("pkg-config")
        .args(["--exists", "raylib"])
        .status()
    {
        if status.success() {
            return true;
        }
    }
    if let Ok(out) = Command::new("ldconfig").arg("-p").output() {
        if String::from_utf8_lossy(&out.stdout).contains("libraylib") {
            return true;
        }
    }
    false
}

#[test]
fn vendor_raylib_wrapper_typechecks_and_emits_linklib() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("pawift_vendor_emit_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("app.sw");
    fs::write(
        &src,
        r#"
module app;
import params;
import raylib;

func main() -> i32 {
  let red: Color = raylib.rgba(255, 0, 0, 255);
  let v: Vector2 = Vector2(x: 0.5f32, y: 0.5f32);
  let r: Rectangle = Rectangle(x: 0.0f32, y: 0.0f32, width: 1.0f32, height: 1.0f32);
  if !raylib.check_collision_point_rec(v, r) { return 1; }
  if raylib.color_to_int(red) == 0 { return 2; }
  match params.sample_rate(48000) {
    ok(let sr) => { if sr.hz() != 48000 { return 3; } }
    err(let e) => { return 4; }
  }
  return 0;
}
"#,
    )
    .unwrap();
    let out = compile_project(&src, &lib_dirs(manifest), true);
    assert!(!out.has_errors(), "unexpected diagnostics: {:?}", out.diags);
    let raylib_pas = out
        .units
        .iter()
        .find(|(name, _)| name == "raylib")
        .map(|(_, pas)| pas)
        .expect("raylib unit should be emitted");
    assert!(
        raylib_pas.contains("{$linklib raylib}"),
        "expected linklib directive"
    );
    assert!(
        raylib_pas.contains("external 'raylib' name 'InitWindow'"),
        "expected InitWindow extern"
    );
    assert!(
        raylib_pas.contains("external 'raylib' name 'DrawText'"),
        "expected DrawText extern"
    );
    assert!(
        raylib_pas.contains("function color_to_int("),
        "expected wrapper function"
    );
    assert!(
        raylib_pas.contains("function fade("),
        "expected struct wrapper function"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn vendor_raylib_io_effect_blocks_realtime() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("pawift_vendor_rt_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("app.sw");
    fs::write(
        &src,
        r#"
module app;
import raylib;

@realtime
func bad_draw() {
  raylib.clear_background(raylib.color_black());
}

@realtime
func pure_palette() -> Color {
  return raylib.color_raywhite();
}

func main() -> i32 {
  let c: Color = pure_palette();
  if c.r == 245 { return 0; }
  return 1;
}
"#,
    )
    .unwrap();
    let out = compile_project(&src, &lib_dirs(manifest), false);
    let rt_errors: Vec<_> = out
        .diags
        .iter()
        .filter(|(u, d)| u == "app" && d.code == "E0301")
        .collect();
    assert_eq!(
        rt_errors.len(),
        1,
        "expected exactly one E0301 for raylib I/O call in @realtime: {:?}",
        out.diags
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn vendor_raylib_e2e_link_and_struct_abi() {
    if !raylib_available() {
        eprintln!("skipping raylib E2E: system raylib not installed");
        return;
    }
    let dir = std::env::temp_dir().join(format!("pawift_vendor_e2e_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("app.sw");
    fs::write(
        &src,
        r#"
module app;
import raylib;

func main() -> i32 {
  let red: Color = raylib.rgba(255, 0, 0, 255);
  if raylib.color_to_int(red) != -16776961 { return 1; }
  let pal: Color = raylib.color_red();
  if pal.r != 230 || pal.g != 41 || pal.b != 55 || pal.a != 255 { return 2; }
  let faded: Color = raylib.fade(red, 0.5f32);
  if faded.a != 127 { return 3; }
  let white: Color = raylib.color_raywhite();
  if white.r != 245 || white.g != 245 || white.b != 245 || white.a != 255 { return 4; }
  let n: Vector4 = raylib.color_normalize(red);
  if n.x != 1.0f32 || n.y != 0.0f32 || n.z != 0.0f32 || n.w != 1.0f32 { return 5; }
  let v: Vector2 = Vector2(x: 0.5f32, y: 0.5f32);
  let r: Rectangle = Rectangle(x: 0.0f32, y: 0.0f32, width: 1.0f32, height: 1.0f32);
  if !raylib.check_collision_point_rec(v, r) { return 6; }
  return 0;
}
"#,
    )
    .unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("run raylib e2e");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "raylib e2e failed (exit={:?}):\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
