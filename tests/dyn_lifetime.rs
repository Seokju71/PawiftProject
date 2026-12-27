use pawift::compile_source;

fn assert_diag(src: &str, expected_code: &str) {
    let out = compile_source("neg", src, false);
    assert!(
        out.diags.iter().any(|d| d.code == expected_code),
        "expected diagnostic {expected_code}, got: {:?}",
        out.diags
    );
}

fn assert_no_diag(src: &str, forbidden_code: &str) {
    let out = compile_source("pos", src, false);
    assert!(
        !out.diags.iter().any(|d| d.code == forbidden_code),
        "unexpected diagnostic {forbidden_code}: {:?}",
        out.diags
    );
}

const PRELUDE: &str = r#"
interface Proc {
  func gain() -> f32;
}
struct Amp : Proc {
  g: f32;
  func gain() -> f32 { return g; }
}
"#;

#[test]
fn dyn_inner_block_backing_e0447() {
    let src = format!(
        r#"{PRELUDE}
func main() -> i32 {{
  var outer: Amp = Amp(g: 1.0f32);
  var p: dyn Proc = &outer as dyn Proc;
  {{
    var inner: Amp = Amp(g: 0.5f32);
    p = &inner as dyn Proc;
  }}
  if p.gain() == 0.5f32 {{ return 0; }}
  return 1;
}}
"#
    );
    assert_diag(&src, "E0447");
}

#[test]
fn dyn_if_branch_backing_e0447() {
    let src = format!(
        r#"{PRELUDE}
func main() -> i32 {{
  var outer: Amp = Amp(g: 1.0f32);
  var p: dyn Proc = &outer as dyn Proc;
  if true {{
    var inner: Amp = Amp(g: 0.5f32);
    p = &inner as dyn Proc;
  }}
  if p.gain() == 0.5f32 {{ return 0; }}
  return 1;
}}
"#
    );
    assert_diag(&src, "E0447");
}

#[test]
fn dyn_loop_body_backing_e0447() {
    let src = format!(
        r#"{PRELUDE}
func main() -> i32 {{
  var outer: Amp = Amp(g: 1.0f32);
  var p: dyn Proc = &outer as dyn Proc;
  var i: i32 = 0;
  while i < 1 {{
    var inner: Amp = Amp(g: 0.5f32);
    p = &inner as dyn Proc;
    i = i + 1;
  }}
  if p.gain() == 0.5f32 {{ return 0; }}
  return 1;
}}
"#
    );
    assert_diag(&src, "E0447");
}

#[test]
fn dyn_same_scope_clean() {
    let src = format!(
        r#"{PRELUDE}
func main() -> i32 {{
  var a: Amp = Amp(g: 0.5f32);
  var p: dyn Proc = &a as dyn Proc;
  if p.gain() == 0.5f32 {{ return 0; }}
  return 1;
}}
"#
    );
    assert_no_diag(&src, "E0447");
}

#[test]
fn dyn_rebound_to_outer_before_exit_clean() {
    let src = format!(
        r#"{PRELUDE}
func main() -> i32 {{
  var outer: Amp = Amp(g: 1.0f32);
  var p: dyn Proc = &outer as dyn Proc;
  {{
    var inner: Amp = Amp(g: 0.5f32);
    p = &inner as dyn Proc;
    if p.gain() != 0.5f32 {{ return 1; }}
    p = &outer as dyn Proc;
  }}
  if p.gain() == 1.0f32 {{ return 0; }}
  return 1;
}}
"#
    );
    assert_no_diag(&src, "E0447");
}

#[test]
fn dyn_backing_reassign_clean() {
    let src = format!(
        r#"{PRELUDE}
func main() -> i32 {{
  var a: Amp = Amp(g: 1.0f32);
  var p: dyn Proc = &a as dyn Proc;
  a = Amp(g: 2.0f32);
  if p.gain() == 2.0f32 {{ return 0; }}
  return 1;
}}
"#
    );
    assert_no_diag(&src, "E0447");
}
