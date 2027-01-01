use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use pawift::multiunit::compile_project;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

fn run_pawift_src(name: &str, src: &str) -> Option<i32> {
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
fn vec_stdlib_e2e_multiple_monomorphizations() {
    let src = r#"
module main;
import vec;

func main() -> i32 {
  var v: Vec<i32> = vec.vec_new::<i32>();
  if !v.is_empty() { return 1; }
  v.push(10);
  v.push(20);
  v.push(30);
  let len3: i32 = v.len();
  if len3 != 3 { return 2; }
  if v.get(1) != 20 { return 3; }
  v.set(1, 25);
  if v.get_or(9, -1) != -1 { return 4; }
  v.insert(1, 15);
  if v.get(1) != 15 || v.get(2) != 25 { return 5; }
  if v.index_of(25) != 2 { return 6; }
  if !v.contains(30) { return 7; }
  if v.remove(0) == false || v.get(0) != 15 { return 8; }
  let popped: i32 = v.pop_or(-1);
  if popped != 30 { return 9; }
  var copy: Vec<i32> = v.clone();
  copy.push(99);
  let vlen: i32 = v.len();
  let clen: i32 = copy.len();
  if vlen == clen { return 10; }
  let first: i32 = v.first_or(-1);
  let last: i32 = v.last_or(-1);
  if first != 15 || last != 25 { return 11; }
  v.clear();
  if !v.is_empty() { return 12; }
  let empty_first: i32 = v.first_or(42);
  let empty_pop: i32 = v.pop_or(43);
  if empty_first != 42 || empty_pop != 43 { return 13; }

  var names: Vec<String> = vec.vec_new::<String>();
  names.push("alpha");
  names.push("beta");
  names.push("gamma");
  if names.index_of("beta") != 1 { return 14; }
  if !names.contains("alpha") { return 15; }
  if names.get(2) != "gamma" { return 16; }
  names.remove(1);
  if names.get(1) != "gamma" { return 17; }
  if names.index_of("beta") != -1 { return 18; }
  return 0;
}
"#;
    assert_eq!(run_pawift_src("vec_stdlib_e2e", src), Some(0));
}

#[test]
fn map_stdlib_e2e_multiple_monomorphizations() {
    let src = r#"
module main;
import map;

func main() -> i32 {
  var m: Map<i32, String> = map.map_new::<i32, String>();
  if !m.is_empty() { return 1; }
  m.set(1, "one");
  m.set(2, "two");
  m.set(3, "three");
  m.set(2, "TWO");
  let mlen: i32 = m.len();
  if mlen != 3 { return 2; }
  if m.get_or(2, "x") != "TWO" { return 3; }
  if m.get_or(9, "x") != "x" { return 4; }
  if !m.has(3) { return 5; }
  if m.key_at(0) != 1 || m.val_at(0) != "one" { return 6; }
  if m.key_at(1) != 2 || m.val_at(1) != "TWO" { return 7; }
  var mc: Map<i32, String> = m.clone();
  if m.remove(1) == false { return 8; }
  let mlen2: i32 = m.len();
  let mclen: i32 = mc.len();
  if mlen2 != 2 || mclen != 3 { return 9; }
  if m.key_at(0) != 2 || m.val_at(0) != "TWO" { return 10; }
  if m.key_at(1) != 3 || m.val_at(1) != "three" { return 11; }
  if m.has(1) { return 12; }
  if m.remove(1) { return 13; }
  m.clear();
  if !m.is_empty() { return 14; }

  var by_name: Map<String, i32> = map.map_new::<String, i32>();
  by_name.set("x", 7);
  by_name.set("y", 9);
  by_name.set("x", 11);
  let blen: i32 = by_name.len();
  if blen != 2 { return 15; }
  if by_name.get_or("x", 0) != 11 { return 16; }
  if by_name.get_or("z", -1) != -1 { return 17; }
  if !by_name.has("y") { return 18; }
  if by_name.key_at(1) != "y" { return 19; }
  return 0;
}
"#;
    assert_eq!(run_pawift_src("map_stdlib_e2e", src), Some(0));
}

#[test]
fn collections_realtime_call_rejected_e0301() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("pawift_coll_rt_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("app.sw");
    fs::write(
        &src,
        r#"
module app;
import vec;
import map;

@realtime
func bad_vec(v: inout Vec<i32>) -> i32 {
  v.push(1);
  return v.len();
}

@realtime
func bad_map(m: inout Map<i32, String>) {
  m.set(1, "x");
}

func main() -> i32 { return 0; }
"#,
    )
    .unwrap();
    let out = compile_project(&src, &[manifest.join("lib/core"), manifest.join("lib/vendor")], false);
    let rt_diags: Vec<_> = out
        .diags
        .iter()
        .filter(|(u, d)| u == "app" && d.code == "E0301")
        .collect();
    assert!(
        rt_diags.len() >= 2,
        "expected E0301 for generic collection methods in @realtime, got: {:?}",
        out.diags
    );
    let _ = fs::remove_dir_all(&dir);
}
