use std::collections::HashMap;

use pawift::multiunit::compile_units_in_memory;

#[test]
fn structural_source_map_tracks_nested_statements_and_strips_markers() {
    let src = r#"module app;
func main() -> i32 {
  var x: i32 = 1;
  if x == 1 {
    x = x + 2;
  }
  return x;
}
"#;
    let mut sources = HashMap::new();
    sources.insert("app".to_string(), src.to_string());
    let out = compile_units_in_memory("app", &sources, true);
    assert!(!out.has_errors(), "unexpected diags: {:?}", out.diags);
    let pas = &out.units[0].1;
    assert!(
        !pas.contains("@pawift-s:") && !pas.contains("{@pawift-e}"),
        "source markers leaked into emitted Pascal:\n{pas}"
    );
    let map = out.source_maps.get("app").expect("source map emitted");

    let lines: Vec<&str> = pas.lines().collect();
    let add_line = lines
        .iter()
        .position(|l| l.contains("x := x + 2"))
        .expect("assignment emitted") as u32
        + 1;
    let span = map.lookup(add_line).expect("assignment line mapped");
    let src_line = src[..span.lo as usize].bytes().filter(|&b| b == b'\n').count() + 1;
    assert_eq!(src_line, 5, "assignment mapped to wrong source line");

    let if_line = lines
        .iter()
        .position(|l| l.contains("if x = 1 then"))
        .expect("if emitted") as u32
        + 1;
    let if_span = map.lookup(if_line).expect("if line mapped");
    let if_src_line = src[..if_span.lo as usize].bytes().filter(|&b| b == b'\n').count() + 1;
    assert_eq!(if_src_line, 4, "if mapped to wrong source line");

    // Barski boilerplate before the first statement has no source range.
    assert!(map.lookup(1).is_none());
}
