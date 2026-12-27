// 08: Strings — interpolation, multiline, raw, core API, lib/str, and @realtime b"..." / FixedStr64
module ex08_strings;

import str;
import fixed_str;

@realtime
func checkRealtimeBytes(expected: Span<u8>) -> bool {
  let tag: Span<u8> = b"gain";
  var fs: FixedStr64 = fixed_str.fixed_str64_empty();
  if !fs.push_bytes(tag) { return false; }
  if !fs.push_byte(58) { return false; } // ':'
  if !fs.push_bytes(b"ok") { return false; }
  return fs.equals(expected);
}

func main() -> i32 {
  // 1. Swift-style interpolation + format specifiers
  let name: String = "Pawift";
  let count: i32 = 7;
  let gain: f32 = 0.75f32;
  let flag: bool = true;
  let msg: String = "\(name): n=\(count:04d), g=\(gain:.2f), hex=\(255:x)/\(255:X), ok=\(flag)";
  if msg != "Pawift: n=0007, g=0.75, hex=ff/FF, ok=true" { return 1; }

  // 2. Multiline """...""" with closing-indent stripping + Raw #"..."#
  let multi: String = """
    line1
    line2
    """;
  if multi != "line1\nline2" { return 2; }

  let raw: String = #"C:\dsp\gain "hi""#;
  if raw != "C:\\dsp\\gain \"hi\"" { return 3; }

  // 3. Core String properties & bridges (.len, .is_empty, .bytes(), .c_str())
  if name.len != 6 || name.is_empty { return 4; }
  let empty: String = "";
  if !empty.is_empty { return 5; }
  let sp: Span<u8> = name.bytes();
  if sp.len != 6 || sp[0] != 80 { return 6; } // 'P' = 80
  let cp: Ptr<u8> = name.c_str();
  if cp.is_null() { return 7; }

  // 4. Standard library /lib/str.sw
  if str.trim("  hi \t\n") != "hi" { return 8; }
  if str.to_upper("abC") != "ABC" { return 9; }
  if str.to_lower("AbC") != "abc" { return 10; }
  if !str.contains("pawift dsp", "dsp") { return 11; }
  if !str.starts_with("pawift", "paw") || !str.ends_with("pawift", "ift") { return 12; }
  if str.replace("a-b-c", "-", "_") != "a_b_c" { return 13; }

  var parts: [String];
  str.split("one,two,three", ",", &parts);
  if parts.len != 3 || parts[1] != "two" { return 14; }

  match str.parse_i32("123") {
    ok(let n)  => { if n != 123 { return 15; } }
    err(let e) => { return 16; }
  }
  match str.parse_i32("bad") {
    ok(let n)  => { return 17; }
    err(let e) => {}
  }

  // 5. Track A @realtime zero-alloc byte string + FixedStr64
  if !checkRealtimeBytes(b"gain:ok") { return 18; }

  // 6. Track B println
  println("All string checks passed: \(name)");
  return 0;
}
