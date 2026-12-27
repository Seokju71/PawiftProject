use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use pawift::compile_source;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

fn tmp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pawift_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn sync_guard_single_thread_e2e() {
    let dir = tmp_dir("sync_guard");
    let src = dir.join("main.sw");
    fs::write(
        &src,
        r#"
module main;
import sync;

@align(16)
var g_scratch: [u8; 4096];
var g_rb: RingBufferF32;

func main() -> i32 {
  ring_f32_init(&g_rb);
  if !g_rb.push(0.5f32) { return 1; }
  let v: f32 = g_rb.pop_or(-1.0f32);
  var arena: Arena = Arena(g_scratch.span());
  arena.claim();
  var tmp: Span<f32> = arena.alloc<f32>(4);
  tmp[0] = v;
  let stored: f32 = tmp[0];
  arena.reset();
  let t1: u64 = thread_id();
  let t2: u64 = thread_id();
  if t1 == t2 && t1 != 0 && stored == 0.5f32 { return 0; }
  return 1;
}
"#,
    )
    .unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("failed to run pawift guard e2e");
    assert!(
        out.status.success(),
        "guard e2e failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn arena_cross_thread_alloc_traps_in_guard_build() {
    run_thread_program(false, Some(1));
}

#[test]
fn arena_claim_then_alloc_in_worker_clean() {
    run_thread_program(true, Some(0));
}

fn run_thread_program(claim: bool, expected_code: Option<i32>) {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = tmp_dir(if claim { "arena_claim" } else { "arena_trap" });
    let claim_line = if claim { "rt_arena_claim(arena);" } else { "" };
    let pas_src = format!(
        r#"
program t;
{{$mode objfpc}}{{$H+}}
uses cthreads, Classes, s2p_rt;
var buf: array[0..255] of Byte;
var arena: TS2pArena;
type
  TWorker = class(TThread)
    procedure Execute; override;
  end;
procedure TWorker.Execute;
var s: Pointer;
begin
  {claim_line}
  s := rt_arena_alloc(arena, 16, 16);
  if s = nil then Halt(3);
end;
var w: TWorker;
begin
  arena := rt_arena_init(@buf[0], 256);
  w := TWorker.Create(false);
  w.WaitFor;
  writeln('done');
end.
"#
    );
    let pas_path = dir.join("t.pas");
    fs::write(&pas_path, pas_src).unwrap();
    let fpc_out = Command::new("fpc")
        .args([
            "-O2",
            "-Sew",
            "-dS2P_RT_GUARD",
            &format!("-Fu{}", manifest.join("runtime").display()),
            &format!("-FE{}", dir.display()),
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
    let run = Command::new(dir.join("t")).output().expect("failed to run t");
    assert_eq!(
        run.status.code(),
        expected_code,
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn arena_claim_on_immutable_e0427() {
    let out = compile_source(
        "neg",
        r#"
func main() -> i32 {
  let arena: Arena = Arena(b"abcd");
  arena.claim();
  return 0;
}
"#,
        false,
    );
    // Arena(b"...") with a ByteStr span may itself be fine; claim on let must error.
    assert!(
        out.diags.iter().any(|d| d.code == "E0427" || d.code == "E0403"),
        "expected E0427/E0403, got: {:?}",
        out.diags
    );
}

#[test]
fn thread_id_wrong_args_e0403() {
    let out = compile_source(
        "neg",
        "func main() -> i32 { let t: u64 = thread_id(1); return 0; }",
        false,
    );
    assert!(
        out.diags.iter().any(|d| d.code == "E0403"),
        "expected E0403, got: {:?}",
        out.diags
    );
}
