use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use pawift::compile_source;
use pawift::multiunit::compile_project;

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

#[test]
fn mpsc_ring_single_thread_wrap_e2e() {
    let dir = tmp_dir("mpsc_wrap");
    let src = dir.join("main.sw");
    fs::write(
        &src,
        r#"
module main;
import sync;

@shared
var g_q: MpscRingBufferF32;

@realtime
func prod(v: f32) -> bool {
  return g_q.push(v);
}

@realtime
func cons(fb: f32) -> f32 {
  return g_q.pop_or(fb);
}

func main() -> i32 {
  sync.mpsc_ring_f32_init(&g_q);
  var round: i32 = 0;
  while round < 5 {
    var i: i32 = 0;
    while i < 1024 {
      if !sync.mpsc_ring_f32_push(&g_q, i as f32) { return 1; }
      i = i + 1;
    }
    if sync.mpsc_ring_f32_available(&g_q) != 1024 { return 2; }
    if sync.mpsc_ring_f32_push(&g_q, -1.0f32) { return 3; }
    i = 0;
    while i < 1024 {
      let v: f32 = sync.mpsc_ring_f32_pop_or(&g_q, -1.0f32);
      if v != (i as f32) { return 4; }
      i = i + 1;
    }
    let e: f32 = sync.mpsc_ring_f32_pop_or(&g_q, -42.0f32);
    if e != -42.0f32 { return 5; }
    round = round + 1;
  }
  if !prod(1.0f32) || !prod(2.0f32) { return 6; }
  if cons(-1.0f32) != 1.0f32 { return 7; }
  if cons(-1.0f32) != 2.0f32 { return 8; }
  return 0;
}
"#,
    )
    .unwrap();
    let out = Command::new(pawift_bin())
        .args(["run", src.to_str().unwrap()])
        .output()
        .expect("failed to run mpsc wrap e2e");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "mpsc wrap e2e failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn mpsc_ring_multithread_e2e() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = tmp_dir("mpsc_mt");
    let root = dir.join("app.sw");
    fs::write(&root, "module app;\nimport sync;\nfunc main() -> i32 { return 0; }\n").unwrap();
    let out = compile_project(&root, &[manifest.join("lib/core"), manifest.join("lib/vendor")], true);
    assert!(!out.has_errors(), "unexpected diagnostics: {:?}", out.diags);
    for (name, pas) in &out.units {
        fs::write(dir.join(format!("{name}.pas")), pas).unwrap();
    }
    let driver = dir.join("drv.pas");
    fs::write(
        &driver,
        r#"
program drv;
{$mode objfpc}{$H+}
uses cthreads, Classes, SysUtils, sync, s2p_rt;

const
  NPROD = 4;
  WORK = 25000;
  BASE = 100000;

var
  q: TMpscRingBufferF32;
  received: Int64 = 0;
  checksum: Int64 = 0;

type
  TProducer = class(TThread)
    Pid: LongInt;
    procedure Execute; override;
  end;
  TConsumer = class(TThread)
    procedure Execute; override;
  end;

procedure TProducer.Execute;
var
  k: LongInt;
  v: LongInt;
begin
  for k := 0 to WORK - 1 do
  begin
    v := Pid * BASE + k;
    while not mpsc_ring_f32_push(q, Single(v)) do
      Sleep(0);
  end;
end;

procedure TConsumer.Execute;
var
  v: Single;
  iv: LongInt;
  expected: Int64;
begin
  expected := Int64(NPROD) * Int64(WORK);
  while received < expected do
  begin
    v := mpsc_ring_f32_pop_or(q, -1.0);
    if v < 0.0 then
    begin
      Sleep(0);
      Continue;
    end;
    iv := Trunc(v);
    Inc(checksum, iv);
    Inc(received);
  end;
end;

var
  producers: array[0..NPROD-1] of TProducer;
  consumer: TConsumer;
  i: LongInt;
  expected_sum: Int64;
begin
  mpsc_ring_f32_init(q);
  consumer := TConsumer.Create(true);
  for i := 0 to NPROD - 1 do
  begin
    producers[i] := TProducer.Create(true);
    producers[i].Pid := i + 1;
  end;
  consumer.Start;
  for i := 0 to NPROD - 1 do
    producers[i].Start;
  for i := 0 to NPROD - 1 do
    producers[i].WaitFor;
  consumer.WaitFor;
  expected_sum := 0;
  for i := 1 to NPROD do
    expected_sum := expected_sum + Int64(WORK) * Int64(i * BASE)
      + Int64(WORK) * Int64(WORK - 1) div 2;
  if (received <> Int64(NPROD) * Int64(WORK)) or (checksum <> expected_sum) then
    Halt(1);
  WriteLn('mpsc ok');
end.
"#,
    )
    .unwrap();
    let fpc_out = Command::new("fpc")
        .args([
            "-O3",
            "-CfSSE42",
            "-Cr-",
            "-Sew",
            "-dS2P_RT_GUARD",
            &format!("-Fu{}", manifest.join("runtime").display()),
            &format!("-Fu{}", dir.display()),
            &format!("-FE{}", dir.display()),
        ])
        .arg(&driver)
        .output()
        .expect("failed to invoke fpc");
    assert!(
        fpc_out.status.success(),
        "fpc failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&fpc_out.stdout),
        String::from_utf8_lossy(&fpc_out.stderr)
    );
    let run = Command::new(dir.join("drv"))
        .output()
        .expect("failed to run mpsc driver");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        run.status.code(),
        Some(0),
        "mpsc driver failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("mpsc ok"));
}

#[test]
fn send_sync_generic_constraints_accept_and_reject() {
    let ok = compile_source(
        "ok",
        r#"
@send
struct Token { id: i32; }
@send @sync
struct SyncCell { value: i32; }

@cold
func send_it<T: Send>(x: T) -> T { return x; }
@cold
func share_it<T: Sync>(x: T) -> T { return x; }

func main() -> i32 {
  let t: Token = Token(id: 5);
  let t2: Token = send_it::<Token>(t);
  let c: SyncCell = SyncCell(value: 1);
  let c2: SyncCell = share_it::<SyncCell>(c);
  let x: i32 = send_it::<i32>(3);
  let y: f32 = share_it::<f32>(1.5f32);
  let s: String = send_it::<String>("hi");
  if t2.id == 5 && c2.value == 1 && x == 3 && y == 1.5f32 && s == "hi" { return 0; }
  return 1;
}
"#,
        false,
    );
    assert!(ok.diags.is_empty(), "unexpected diagnostics: {:?}", ok.diags);


    let neg_sync = compile_source(
        "neg_sync",
        r#"
@cold
func share_it<T: Sync>(x: T) -> T { return x; }
func main() -> i32 { let s: String = share_it::<String>("x"); return 0; }
"#,
        false,
    );
    assert!(
        neg_sync.diags.iter().any(|d| d.code == "E0419"),
        "expected E0419 for String: Sync, got: {:?}",
        neg_sync.diags
    );

    let neg_send = compile_source(
        "neg_send",
        r#"
@cold
func send_it<T: Send>(x: T) -> T { return x; }
func main() -> i32 {
  var b: [u8; 4] = [1, 2, 3, 4];
  let sp: Span<u8> = b.span();
  let sp2: Span<u8> = send_it::<Span<u8>>(sp);
  return 0;
}
"#,
        false,
    );
    assert!(
        neg_send.diags.iter().any(|d| d.code == "E0419"),
        "expected E0419 for Span: Send, got: {:?}",
        neg_send.diags
    );

    let neg_unmarked = compile_source(
        "neg_unmarked",
        r#"
struct Plain { x: i32; }
@cold
func send_it<T: Send>(x: T) -> T { return x; }
func main() -> i32 {
  let p: Plain = Plain(x: 1);
  let p2: Plain = send_it::<Plain>(p);
  return 0;
}
"#,
        false,
    );
    assert!(
        neg_unmarked.diags.iter().any(|d| d.code == "E0419"),
        "expected E0419 for unmarked struct: Send, got: {:?}",
        neg_unmarked.diags
    );
}

#[test]
fn shared_global_requires_sync_e0454() {
    for src in [
        "@shared var g: String = \"\";\nfunc main() -> i32 { return 0; }",
        "@shared var g: [i32];\nfunc main() -> i32 { return 0; }",
        "struct Plain { x: i32; }\n@shared var g: Plain;\nfunc main() -> i32 { return 0; }",
    ] {
        let out = compile_source("neg_shared", src, false);
        assert!(
            out.diags.iter().any(|d| d.code == "E0454"),
            "expected E0454, got: {:?}",
            out.diags
        );
    }

    let ok = compile_source(
        "ok_shared",
        r#"
@send @sync
struct SyncCell { value: i32; }
@shared
var g: SyncCell;
@shared
var g_scalar: i32 = 0;
func main() -> i32 { return 0; }
"#,
        false,
    );
    assert!(ok.diags.is_empty(), "unexpected diagnostics: {:?}", ok.diags);
}
