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

#[test]
fn pas_realtime_forbidden_token_e0450() {
    assert_diag(
        r#"
@realtime
func f(x: f32) -> f32 {
  var out: f32 = x;
  @pas {
    out := out + 1.0;
    System.Writeln(out);
  }
  return out;
}
func main() -> i32 { return 0; }
"#,
        "E0450",
    );
}

#[test]
fn pas_realtime_alloc_token_e0450() {
    assert_diag(
        r#"
@realtime
func f(x: f32) -> f32 {
  var out: f32 = x;
  @pas {
    out := out + 1.0;
    p := System.GetMem(16);
  }
  return out;
}
func main() -> i32 { return 0; }
"#,
        "E0450",
    );
}

#[test]
fn pas_realtime_clean_block_ok() {
    assert_no_diag(
        r#"
@realtime
func f(x: f32) -> f32 {
  var out: f32 = x;
  @pas {
    out := out * 2.0;
  }
  return out;
}
func main() -> i32 { return 0; }
"#,
        "E0450",
    );
}

#[test]
fn pas_cold_forbidden_token_ok() {
    assert_no_diag(
        r#"
func f(x: f32) -> f32 {
  var out: f32 = x;
  @pas {
    System.Sleep(1);
    out := out * 2.0;
  }
  return out;
}
func main() -> i32 { return 0; }
"#,
        "E0450",
    );
}

#[test]
fn pas_effect_forbidden_on_realtime_e0450() {
    assert_diag(
        r#"
@pas_effect(io)
@realtime
func f(x: f32) -> f32 {
  var out: f32 = x;
  @pas {
    out := out + 1.0;
  }
  return out;
}
func main() -> i32 { return 0; }
"#,
        "E0450",
    );
}

#[test]
fn pas_effect_unknown_name_e0450() {
    assert_diag(
        r#"
@pas_effect(bogus)
func f(x: f32) -> f32 {
  var out: f32 = x;
  @pas {
    out := out + 1.0;
  }
  return out;
}
func main() -> i32 { return 0; }
"#,
        "E0450",
    );
}

#[test]
fn pas_effect_propagates_to_realtime_caller_e0301() {
    assert_diag(
        r#"
@pas_effect(io)
func noisy(x: f32) -> f32 {
  var out: f32 = x;
  @pas {
    out := out + 1.0;
  }
  return out;
}
@realtime
func rt(x: f32) -> f32 { return noisy(x); }
func main() -> i32 { return 0; }
"#,
        "E0301",
    );
}

#[test]
fn global_write_in_realtime_requires_annotation_e0453() {
    assert_diag(
        r#"
var g_count: i32 = 0;
@realtime
func bump() {
  g_count = g_count + 1;
}
func main() -> i32 { return 0; }
"#,
        "E0453",
    );
}

#[test]
fn thread_local_global_write_in_realtime_clean() {
    assert_no_diag(
        r#"
@thread_local
var g_count: i32 = 0;
@realtime
func bump() {
  g_count = g_count + 1;
}
func main() -> i32 { return 0; }
"#,
        "E0453",
    );
}

#[test]
fn shared_global_direct_write_in_realtime_e0453() {
    assert_diag(
        r#"
@shared
var g_count: i32 = 0;
@realtime
func bump() {
  g_count = 1;
}
func main() -> i32 { return 0; }
"#,
        "E0453",
    );
}

#[test]
fn shared_global_direct_read_in_realtime_e0453() {
    assert_diag(
        r#"
@shared
var g_count: i32 = 0;
@realtime
func peek() -> i32 {
  return g_count;
}
func main() -> i32 { return 0; }
"#,
        "E0453",
    );
}

#[test]
fn pas_global_write_in_realtime_e0450() {
    assert_diag(
        r#"
var g_count: i32 = 0;
@realtime
func bump() {
  var local: i32 = 0;
  @pas {
    g_count := g_count + 1;
    local := 1;
  }
}
func main() -> i32 { return 0; }
"#,
        "E0450",
    );
}

#[test]
fn pas_global_write_in_cold_warns_w0451() {
    assert_diag(
        r#"
var g_count: i32 = 0;
func bump() {
  @pas {
    g_count := g_count + 1;
  }
}
func main() -> i32 { return 0; }
"#,
        "W0451",
    );
}

#[test]
fn global_write_in_cold_clean() {
    assert_no_diag(
        r#"
var g_count: i32 = 0;
func bump() {
  g_count = g_count + 1;
}
func main() -> i32 { return 0; }
"#,
        "W0451",
    );
}

#[test]
fn local_write_in_realtime_clean() {
    assert_no_diag(
        r#"
@realtime
func bump() {
  var local: i32 = 0;
  local = local + 1;
}
func main() -> i32 { return 0; }
"#,
        "W0451",
    );
}
