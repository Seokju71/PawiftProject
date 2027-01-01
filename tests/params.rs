use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use pawift::multiunit::compile_project;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

fn run_pawift_src(name: &str, src: &str) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("pawift_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("main.sw");
    fs::write(&file, src).unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", file.to_str().unwrap()])
        .output()
        .expect("failed to run pawift");
    let _ = fs::remove_dir_all(&dir);
    (
        out.status.code(),
        format!(
            "stdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn params_parse_dont_validate_e2e() {
    let src = r#"
module main;
import params;

@cold
func check_sr(hz: i32, want: i32) -> bool {
  match params.sample_rate(hz) {
    ok(let sr) => { return sr.hz() == want; }
    err(let e) => { return false; }
  }
}

@cold
func sr_rejected(hz: i32) -> bool {
  match params.sample_rate(hz) {
    ok(let sr) => { return false; }
    err(let e) => {
      match e {
        ParamError.invalid_sample_rate => { return true; }
        ParamError.invalid_frame_count => { return false; }
        ParamError.invalid_cutoff => { return false; }
      }
    }
  }
}

@cold
func check_frames(n: i32, want: i32) -> bool {
  match params.frame_count(n) {
    ok(let fc) => { return fc.frames() == want; }
    err(let e) => { return false; }
  }
}

@cold
func frames_rejected(n: i32) -> bool {
  match params.frame_count(n) {
    ok(let fc) => { return false; }
    err(let e) => {
      match e {
        ParamError.invalid_frame_count => { return true; }
        ParamError.invalid_sample_rate => { return false; }
        ParamError.invalid_cutoff => { return false; }
      }
    }
  }
}

@cold
func check_cutoff(hz: f32, sr: SampleRate) -> bool {
  match params.cutoff_hz(hz, sr) {
    ok(let fc) => {
      let fc_rate: i32 = fc.sample_rate_hz();
      let sr_rate: i32 = sr.hz();
      if fc_rate != sr_rate { return false; }
      let norm: f32 = fc.normalized();
      return norm > 0.0f32 && norm < 0.5f32;
    }
    err(let e) => { return false; }
  }
}

@cold
func cutoff_rejected(hz: f32, sr: SampleRate) -> bool {
  match params.cutoff_hz(hz, sr) {
    ok(let fc) => { return false; }
    err(let e) => {
      match e {
        ParamError.invalid_cutoff => { return true; }
        ParamError.invalid_sample_rate => { return false; }
        ParamError.invalid_frame_count => { return false; }
      }
    }
  }
}

func main() -> i32 {
  if !check_sr(1, 1) || !check_sr(48000, 48000) || !check_sr(768000, 768000) { return 1; }
  if !sr_rejected(0) || !sr_rejected(-48000) || !sr_rejected(768001) { return 2; }
  if !check_frames(1, 1) || !check_frames(1024, 1024) || !check_frames(1048576, 1048576) { return 3; }
  if !frames_rejected(0) || !frames_rejected(-256) || !frames_rejected(1048577) { return 4; }
  match params.sample_rate(48000) {
    ok(let sr) => {
      if !check_cutoff(0.5f32, sr) || !check_cutoff(1000.0f32, sr) || !check_cutoff(23999.5f32, sr) { return 5; }
      if !cutoff_rejected(0.0f32, sr) || !cutoff_rejected(-100.0f32, sr) { return 6; }
      if !cutoff_rejected(24000.0f32, sr) || !cutoff_rejected(24001.0f32, sr) { return 7; }
    }
    err(let e) => { return 8; }
  }
  return 0;
}
"#;
    let (code, logs) = run_pawift_src("params_parse_e2e", src);
    assert_eq!(code, Some(0), "params parse e2e failed:\n{}", logs);
}

#[test]
fn params_opaque_realtime_accessors_e2e() {
    let src = r#"
module main;
import params;

@realtime
func dsp_use(sr: SampleRate, fc: CutoffHz, n: FrameCount) -> f32 {
  let rate: i32 = sr.hz();
  let frames: i32 = n.frames();
  if rate <= 0 || frames <= 0 { rt_trap(); }
  if fc.sample_rate_hz() != rate { rt_trap(); }
  return fc.normalized();
}

func main() -> i32 {
  match params.sample_rate(48000) {
    ok(let sr) => {
      match params.frame_count(256) {
        ok(let n) => {
          match params.cutoff_hz(1000.0f32, sr) {
            ok(let fc) => {
              let x: f32 = dsp_use(sr, fc, n);
              if x > 0.0208f32 && x < 0.0209f32 { return 0; }
              return 1;
            }
            err(let e) => { return 2; }
          }
        }
        err(let e) => { return 3; }
      }
    }
    err(let e) => { return 4; }
  }
}
"#;
    let (code, logs) = run_pawift_src("params_realtime_e2e", src);
    assert_eq!(code, Some(0), "params realtime accessors e2e failed:\n{}", logs);
}

#[test]
fn opaque_params_fields_and_literals_rejected_e0442() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("pawift_opaque_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let bad = dir.join("bad.sw");
    fs::write(
        &bad,
        r#"
module bad;
import params;

func main() -> i32 {
  match params.sample_rate(48000) {
    ok(let sr) => {
      let r: i32 = sr.value;
      var sr2: SampleRate = SampleRate(value: 1);
      sr2.value = 2;
      return r;
    }
    err(let e) => { return 0; }
  }
}
"#,
    )
    .unwrap();
    let out = compile_project(&bad, &[manifest.join("lib/core"), manifest.join("lib/vendor")], false);
    let e0442: Vec<_> = out
        .diags
        .iter()
        .filter(|(u, d)| u == "bad" && d.code == "E0442")
        .collect();
    assert!(
        e0442.len() >= 3,
        "expected E0442 for opaque field read/write and struct literal, got: {:?}",
        out.diags
    );

    let ok = dir.join("okapp.sw");
    fs::write(
        &ok,
        r#"
module okapp;
import params;

func main() -> i32 {
  match params.sample_rate(48000) {
    ok(let sr) => {
      if sr.hz() == 48000 { return 0; }
      return 1;
    }
    err(let e) => { return 2; }
  }
}
"#,
    )
    .unwrap();
    let ok_out = compile_project(&ok, &[manifest.join("lib/core"), manifest.join("lib/vendor")], false);
    assert!(
        !ok_out.has_errors(),
        "unexpected diagnostics for opaque method use: {:?}",
        ok_out.diags
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn opaque_generic_struct_cross_unit_e0442() {
    let dir = std::env::temp_dir().join(format!("pawift_opaque_generic_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("seal.sw"),
        r#"
module seal;

@pub
@opaque
struct Boxed<T> {
  value: T;

  @pub
  @realtime
  @inline
  func get() -> T {
    return value;
  }
}

@pub
@cold
func box_i32(v: i32) -> Boxed<i32> {
  return Boxed<i32>(value: v);
}
"#,
    )
    .unwrap();
    let app_bad = dir.join("appbad.sw");
    fs::write(
        &app_bad,
        r#"
module appbad;
import seal;

func main() -> i32 {
  var b: Boxed<i32> = Boxed<i32>(value: 9);
  let x: i32 = b.value;
  b.value = 1;
  return x;
}
"#,
    )
    .unwrap();
    let out = compile_project(&app_bad, &[dir.clone()], false);
    let e0442: Vec<_> = out
        .diags
        .iter()
        .filter(|(u, d)| u == "appbad" && d.code == "E0442")
        .collect();
    assert!(
        e0442.len() >= 3,
        "expected E0442 for opaque generic field/literal, got: {:?}",
        out.diags
    );

    let app_ok = dir.join("appok.sw");
    fs::write(
        &app_ok,
        r#"
module appok;
import seal;

func main() -> i32 {
  let b: Boxed<i32> = seal.box_i32(5);
  if b.get() == 5 { return 0; }
  return 1;
}
"#,
    )
    .unwrap();
    let ok_out = compile_project(&app_ok, &[dir.clone()], false);
    assert!(
        !ok_out.has_errors(),
        "unexpected diagnostics for opaque generic method use: {:?}",
        ok_out.diags
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn realtime_boundary_remains_strict_e0301() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("pawift_rt_boundary_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let app = dir.join("app.sw");
    fs::write(
        &app,
        r#"
module app;
import params;
import str;

@realtime
func bad_print(sr: SampleRate) {
  println("rate=", sr.hz());
}

@realtime
func bad_builder() -> i32 {
  var b: StringBuilder = str.sb_new();
  return b.len();
}

@realtime
func bad_field(sr: SampleRate) -> i32 {
  return sr.value;
}

func main() -> i32 { return 0; }
"#,
    )
    .unwrap();
    let out = compile_project(&app, &[manifest.join("lib/core"), manifest.join("lib/vendor")], false);
    assert!(
        out.diags
            .iter()
            .any(|(u, d)| u == "app" && d.code == "E0301"),
        "expected E0301 for @realtime boundary violation, got: {:?}",
        out.diags
    );
    assert!(
        out.diags
            .iter()
            .any(|(u, d)| u == "app" && d.code == "E0442"),
        "expected E0442 for opaque field access, got: {:?}",
        out.diags
    );
    let _ = fs::remove_dir_all(&dir);
}
