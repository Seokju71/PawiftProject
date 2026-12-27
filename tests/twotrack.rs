use std::fs;
use std::path::Path;
use std::process::Command;

use pawift::compile_source;

#[test]
fn twotrack_e2e_l1_to_l12_fpc_run() {
    let src = r#"
@align(16)
struct AlignedBlock {
  v: [f32; 4];
}

@align(16)
var g_block: AlignedBlock;
var g_scratch: [u8; 4096];

const BIG_ONES: [f32; 17] = [
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
];

struct Big {
  v: [f32; 17];
}

enum Mode { a, b, c }

// Track A: @realtime Span<f32> + inout + clamp + pure @realtime func ptr
@realtime
func processBlock(buf: inout Span<f32>, f: @realtime func(f32) -> f32) -> f32 {
  var acc: f32 = 0.0;
  for i: i32 in 0..<buf.len {
    buf[i] = clamp(f(buf[i]), -10.0f32, 10.0f32);
    acc = acc + buf[i];
  }
  return acc;
}

// Track A: @realtime Scratch Arena + @pas
@realtime
func arenaWork(arena: inout Arena) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(4);
  for i: i32 in 0..<4 {
    tmp[i] = 2.0f32;
  }
  var extra: f32 = 0.0;
  @pas {
    extra := tmp.Ptr[0] + tmp.Ptr[3];
  }
  arena.reset();
  return extra;
}

// Track A: Ptr<f32> / MutPtr<f32> inside unsafe
@realtime
func ptrTest(buf: inout Span<f32>) -> f32 {
  let np: Ptr<f32> = null_ptr();
  if !np.is_null() {
    return -1.0f32;
  }
  var p: MutPtr<f32> = buf.ptr();
  unsafe {
    let p1: MutPtr<f32> = p.add(1);
    p1.write(7.0f32);
    return p1.read();
  }
}

// Track B: Result<f32, i32> + Result<Big, i32> (68B zero-copy match) + deferred let
func safeRes(x: f32) -> Result<f32, i32> {
  if x < 0.0f32 {
    return err(-1);
  }
  return ok(x * 2.0f32);
}

func checkDeferredLet(m: Mode, x: f32) -> f32 {
  let gain: f32;
  match m {
    Mode.a => { gain = 1.0f32; }
    Mode.b => { gain = 0.5f32; }
    Mode.c => { gain = 0.0f32; }
  }
  return x * gain;
}

func checkBigResult(const b: Big) -> Result<Big, i32> {
  return ok(b);
}

func main() -> i32 {
  enable_ftz_daz();

  // 1. Track A: Span<f32> + subslice + pure fn + clamp
  var arr: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  var sp: Span<f32> = arr.span();
  var sub: Span<f32> = sp[1..<3];
  let sum: f32 = processBlock(&sub, fn(x: f32) -> f32 { return x * 2.0f32; });
  if sum != 10.0f32 { return 1; }
  if arr[1] != 4.0f32 || arr[2] != 6.0f32 { return 2; }

  // 2. Track A: Scratch Arena + @pas
  var arena: Arena = Arena(g_scratch.span());
  if arenaWork(&arena) != 4.0f32 { return 3; }
  if arena.remaining() != 4096 { return 4; }

  // 3. Track A: Ptr / MutPtr + unsafe
  if ptrTest(&sp) != 7.0f32 { return 5; }
  if arr[1] != 7.0f32 { return 6; }

  // 4. Track A: min / max
  if min(3.0f32, 5.0f32) != 3.0f32 { return 7; }
  if max(3.0f32, 5.0f32) != 5.0f32 { return 8; }

  // 5. Track B: Result<f32, i32> & Result<Big, i32>
  let r1: Result<f32, i32> = safeRes(3.0f32);
  match r1 {
    ok(let v) => { if v != 6.0f32 { return 9; } }
    err(let e) => { return 10; }
  }
  let big: Big = Big(v: BIG_ONES);
  let rb: Result<Big, i32> = checkBigResult(big);
  match rb {
    ok(let b) => { if b.v[16] != 1.0f32 { return 11; } }
    err(let e) => { return 12; }
  }

  // 6. Track B: deferred let
  if checkDeferredLet(Mode.b, 10.0f32) != 5.0f32 { return 13; }

  // 7. Track B -> Track A bridge: @cold [f32] push / clone / span() -> @realtime
  var da: [f32];
  da.push(1.0f32);
  da.push(2.0f32);
  var db: [f32] = da.clone();
  da[0] = 99.0f32;
  if db[0] != 1.0f32 { return 14; }
  var db_span: Span<f32> = db.span();
  let rt_sum: f32 = processBlock(&db_span, fn(x: f32) -> f32 { return x * 3.0f32; });
  if rt_sum != 9.0f32 { return 15; }
  da.clear();
  if da.len != 0 { return 16; }

  return 0;
}
"#;

    let out = compile_source("twotrack", src, true);
    assert!(
        !out.has_errors(),
        "unexpected errors: {:?}",
        out.diags
    );
    let pas = out.pascal.expect("expected emitted Pascal");

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp = std::env::temp_dir().join("pawift_twotrack_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let pas_path = tmp.join("twotrack.pas");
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
        "fpc failed:\nPAS:\n{pas}\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&fpc_out.stdout),
        String::from_utf8_lossy(&fpc_out.stderr)
    );

    let run_status = Command::new(tmp.join("twotrack"))
        .status()
        .expect("failed to execute twotrack");
    let _ = fs::remove_dir_all(&tmp);
    assert_eq!(
        run_status.code(),
        Some(0),
        "twotrack exited with non-zero code (99 means RealtimeGuard caught an allocation)"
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
fn l1_span_escape_field_e0418() {
    assert_diag("struct Bad { s: Span<f32>; }", "E0418");
}

#[test]
fn l1_span_readonly_write_e0411() {
    assert_diag("func f(s: Span<f32>) { s[0] = 1.0f32; }", "E0411");
}

#[test]
fn l2_fn_capture_forbidden_e0436() {
    assert_diag(
        r#"
        func apply(f: func(f32) -> f32) -> f32 { return f(1.0f32); }
        func main() -> i32 {
          let k: f32 = 2.0f32;
          let r: f32 = apply(fn(x: f32) -> f32 { return x * k; });
          return 0;
        }
        "#,
        "E0436",
    );
}

#[test]
fn l2_non_rt_fn_ptr_in_rt_e0301() {
    assert_diag(
        "@realtime func bad(f: func(f32) -> f32) -> f32 { return f(1.0f32); }",
        "E0301",
    );
}

#[test]
fn l3_result_match_missing_err_e0409() {
    assert_diag(
        r#"
        func f(r: Result<f32, i32>) -> f32 {
          match r {
            ok(let v) => { return v; }
          }
          return 0.0f32;
        }
        "#,
        "E0409",
    );
}

#[test]
fn l5_ptr_read_outside_unsafe_e0437() {
    assert_diag("func f(p: Ptr<f32>) -> f32 { return p.read(); }", "E0437");
}

#[test]
fn l9_dyn_array_implicit_copy_e0404() {
    assert_diag(
        r#"
        func main() -> i32 {
          var a: [f32];
          let b: [f32] = a;
          return 0;
        }
        "#,
        "E0404",
    );
}

#[test]
fn l9_dyn_array_in_realtime_e0301() {
    assert_diag(
        r#"
        @realtime func bad() -> i32 {
          var a: [f32];
          a.push(1.0f32);
          return 0;
        }
        "#,
        "E0301",
    );
}
