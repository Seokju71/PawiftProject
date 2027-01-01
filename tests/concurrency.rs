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

fn run_pawift_src(name: &str, src: &str) -> (Option<i32>, String) {
    let dir = tmp_dir(name);
    let file = dir.join("main.sw");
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
fn ordered_atomics_and_fence_e2e() {
    let src = r#"
module main;
import sync;

@realtime
func run_atomics() -> i32 {
  var x: i32 = 10;
  if atomic_load_i32_ord(&x, AtomicOrdering.relaxed) != 10 { return 1; }
  atomic_store_i32_ord(&x, 20, AtomicOrdering.release);
  if atomic_load_i32_ord(&x, AtomicOrdering.acquire) != 20 { return 2; }
  if atomic_add_i32_ord(&x, 5, AtomicOrdering.acq_rel) != 20 { return 3; }
  if atomic_exchange_i32(&x, 99) != 25 { return 4; }
  if !atomic_cas_i32_ord(&x, 99, 7, AtomicOrdering.seq_cst) { return 5; }
  if atomic_cas_i32_ord(&x, 8, 1, AtomicOrdering.seq_cst) { return 6; }
  atomic_fence(AtomicOrdering.acquire);
  atomic_fence(AtomicOrdering.release);
  atomic_fence(AtomicOrdering.acq_rel);
  atomic_fence(AtomicOrdering.seq_cst);
  if atomic_load_i32_ord(&x, AtomicOrdering.seq_cst) != 7 { return 7; }
  return 0;
}

func main() -> i32 {
  return run_atomics();
}
"#;
    let (code, logs) = run_pawift_src("ordered_atomics_e2e", src);
    assert_eq!(code, Some(0), "ordered atomics failed:\n{}", logs);
}

#[test]
fn sync_blocking_effects_rejected_in_realtime_e0301() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = tmp_dir("sync_effects");
    let src = dir.join("app.sw");
    fs::write(
        &src,
        r#"
module app;
import sync;

@realtime
func bad_lock(m: inout Mutex) {
  m.lock();
}

@realtime
func bad_wait(m: inout Mutex, c: inout Condvar) {
  c.wait(&m);
}

@realtime
func bad_spawn() -> ThreadHandle {
  return thread_spawn(fn() -> i32 { return 0; });
}

@realtime
func bad_channel(c: inout Channel, out: inout i32) -> bool {
  let sent: bool = c.send(1);
  return c.recv(&out) && sent;
}

func main() -> i32 { return 0; }
"#,
    )
    .unwrap();
    let out = compile_project(
        &src,
        &[manifest.join("lib/core"), manifest.join("lib/vendor")],
        false,
    );
    let rt_diags: Vec<_> = out
        .diags
        .iter()
        .filter(|(u, d)| u == "app" && d.code == "E0301")
        .collect();
    assert!(
        rt_diags.len() >= 4,
        "expected E0301 for mutex/condvar/thread/channel effects, got: {:?}",
        out.diags
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mutex_condvar_rwlock_multithread_e2e() {
    let src = r#"
module main;
import sync;

@shared
var g_mu: Mutex;
@shared
var g_cv: Condvar;
@shared
var g_ready: i32 = 0;
@shared
var g_seen: i32 = 0;
@shared
var g_rw: RwLock;
@shared
var g_rw_count: i32 = 0;
@shared
var g_stress_count: i32 = 0;
@shared
var g_atomic_count: i32 = 0;

func main() -> i32 {
  var mu: Mutex = mutex_new();
  var cv: Condvar = condvar_new();
  var rw: RwLock = rwlock_new();
  g_mu = mu;
  g_cv = cv;
  g_rw = rw;

  g_mu.lock();
  var waiter: ThreadHandle = thread_spawn(fn() -> i32 {
    g_mu.lock();
    while g_ready == 0 {
      g_cv.wait(&g_mu);
    }
    g_seen = 42;
    g_mu.unlock();
    return 7;
  });
  g_ready = 1;
  g_cv.signal();
  g_mu.unlock();
  let waiter_code: i32 = waiter.join();
  if waiter_code != 7 || g_seen != 42 { return 1; }

  var w1: ThreadHandle = thread_spawn(fn() -> i32 {
    var i: i32 = 0;
    while i < 2500 {
      g_rw.write_lock();
      g_rw_count = g_rw_count + 1;
      g_rw.unlock();
      i = i + 1;
    }
    return 0;
  });
  var w2: ThreadHandle = thread_spawn(fn() -> i32 {
    var i: i32 = 0;
    while i < 2500 {
      g_rw.write_lock();
      g_rw_count = g_rw_count + 1;
      g_rw.unlock();
      i = i + 1;
    }
    return 0;
  });
  let c1: i32 = w1.join();
  let c2: i32 = w2.join();
  g_rw.read_lock();
  let rw_total: i32 = g_rw_count;
  g_rw.unlock();
  if c1 != 0 || c2 != 0 || rw_total != 5000 { return 2; }

  var t1: ThreadHandle = thread_spawn(fn() -> i32 {
    var i: i32 = 0;
    while i < 5000 {
      g_mu.lock();
      g_stress_count = g_stress_count + 1;
      g_mu.unlock();
      let old: i32 = atomic_add_i32_ord(&g_atomic_count, 1, AtomicOrdering.relaxed);
      i = i + 1;
    }
    return 0;
  });
  var t2: ThreadHandle = thread_spawn(fn() -> i32 {
    var i: i32 = 0;
    while i < 5000 {
      g_mu.lock();
      g_stress_count = g_stress_count + 1;
      g_mu.unlock();
      let old: i32 = atomic_add_i32_ord(&g_atomic_count, 1, AtomicOrdering.relaxed);
      i = i + 1;
    }
    return 0;
  });
  var t3: ThreadHandle = thread_spawn(fn() -> i32 {
    var i: i32 = 0;
    while i < 5000 {
      g_mu.lock();
      g_stress_count = g_stress_count + 1;
      g_mu.unlock();
      let old: i32 = atomic_add_i32_ord(&g_atomic_count, 1, AtomicOrdering.relaxed);
      i = i + 1;
    }
    return 0;
  });
  var t4: ThreadHandle = thread_spawn(fn() -> i32 {
    var i: i32 = 0;
    while i < 5000 {
      g_mu.lock();
      g_stress_count = g_stress_count + 1;
      g_mu.unlock();
      let old: i32 = atomic_add_i32_ord(&g_atomic_count, 1, AtomicOrdering.relaxed);
      i = i + 1;
    }
    return 0;
  });
  let j1: i32 = t1.join();
  let j2: i32 = t2.join();
  let j3: i32 = t3.join();
  let j4: i32 = t4.join();
  let s: i32 = g_stress_count;
  let a: i32 = g_atomic_count;
  g_cv.free();
  g_mu.free();
  g_rw.free();
  if j1 != 0 || j2 != 0 || j3 != 0 || j4 != 0 || s != 20000 || a != 20000 {
    return 3;
  }
  return 0;
}
"#;
    let (code, logs) = run_pawift_src("sync_mt_e2e", src);
    assert_eq!(code, Some(0), "sync multithread failed:\n{}", logs);
}

#[test]
fn channel_blocking_and_try_e2e() {
    let src = r#"
module main;
import sync;

@shared
var g_ch: Channel;
@shared
var g_sum: i32 = 0;

func main() -> i32 {
  var ch: Channel = channel_new(2);
  if ch.try_send(10) == false { return 1; }
  if ch.try_send(20) == false { return 2; }
  if ch.try_send(30) == true { return 3; }
  var out: i32 = 0;
  if !ch.try_recv(&out) || out != 10 { return 4; }
  if ch.try_send(30) == false { return 5; }
  if !ch.recv(&out) || out != 20 { return 6; }
  if !ch.recv(&out) || out != 30 { return 7; }
  if ch.try_recv(&out) { return 8; }
  ch.close();
  if ch.try_send(1) { return 9; }
  if ch.send(1) { return 10; }
  ch.free();

  var ch2: Channel = channel_new(4);
  g_ch = ch2;
  var consumer: ThreadHandle = thread_spawn(fn() -> i32 {
    var v: i32 = 0;
    while g_ch.recv(&v) {
      g_sum = g_sum + v;
    }
    return 0;
  });
  var producer: ThreadHandle = thread_spawn(fn() -> i32 {
    var i: i32 = 0;
    while i < 1000 {
      if !g_ch.send(i) { return 1; }
      i = i + 1;
    }
    return 0;
  });
  let pc: i32 = producer.join();
  g_ch.close();
  let cc: i32 = consumer.join();
  let total: i32 = g_sum;
  g_ch.free();
  if pc != 0 || cc != 0 || total != 499500 { return 11; }
  return 0;
}
"#;
    let (code, logs) = run_pawift_src("channel_e2e", src);
    assert_eq!(code, Some(0), "channel e2e failed:\n{}", logs);
}
