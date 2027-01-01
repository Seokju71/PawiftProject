// Standard library: Track B (@cold) string utilities and StringBuilder
module str;

@pub
enum ParseError {
  invalid,
}

// Compiler intrinsics (no @pas blocks in the stdlib).
@intrinsic("str_copy")
@effect(none)
@cold
func intrinsic_str_copy(s: String, start: i32, count: i32) -> String;

@intrinsic("str_pos")
@effect(none)
@cold
func intrinsic_str_pos(needle: String, haystack: String) -> i32;

@intrinsic("str_val_i32")
@effect(none)
@cold
func intrinsic_str_val_i32(s: String, v: inout i32, code: inout i32);

@intrinsic("str_val_f32")
@effect(none)
@cold
func intrinsic_str_val_f32(s: String, v: inout f32, code: inout i32);

@intrinsic("str_val_i64")
@effect(none)
@cold
func intrinsic_str_val_i64(s: String, v: inout i64, code: inout i32);

@intrinsic("str_from_u8_array")
@effect(alloc)
@cold
func intrinsic_str_from_u8_array(const data: [u8]) -> String;

@pub
@cold
func trim(s: String) -> String {
  let bytes: Span<u8> = s.bytes();
  var i: i32 = 1;
  var j: i32 = s.len;
  while i <= j {
    let c: u8 = bytes[i - 1];
    if (c == 32) || (c == 9) || (c == 10) || (c == 13) {
      i = i + 1;
    } else {
      break;
    }
  }
  while j >= i {
    let c: u8 = bytes[j - 1];
    if (c == 32) || (c == 9) || (c == 10) || (c == 13) {
      j = j - 1;
    } else {
      break;
    }
  }
  if i <= j {
    return intrinsic_str_copy(s, i, j - i + 1);
  }
  return "";
}

@pub
@cold
func to_upper(s: String) -> String {
  let src: Span<u8> = s.bytes();
  var out: [u8];
  for i: i32 in 0..<src.len {
    let b: u8 = src[i];
    if (b >= 97) && (b <= 122) {
      out.push((b - 32) as u8);
    } else {
      out.push(b);
    }
  }
  return intrinsic_str_from_u8_array(out);
}

@pub
@cold
func to_lower(s: String) -> String {
  let src: Span<u8> = s.bytes();
  var out: [u8];
  for i: i32 in 0..<src.len {
    let b: u8 = src[i];
    if (b >= 65) && (b <= 90) {
      out.push((b + 32) as u8);
    } else {
      out.push(b);
    }
  }
  return intrinsic_str_from_u8_array(out);
}

@pub
@cold
func contains(haystack: String, needle: String) -> bool {
  if needle.is_empty {
    return true;
  }
  return intrinsic_str_pos(needle, haystack) > 0;
}

@pub
@cold
func starts_with(s: String, prefix: String) -> bool {
  if prefix.len > s.len {
    return false;
  }
  if prefix.is_empty {
    return true;
  }
  return intrinsic_str_copy(s, 1, prefix.len) == prefix;
}

@pub
@cold
func ends_with(s: String, suffix: String) -> bool {
  if suffix.len > s.len {
    return false;
  }
  if suffix.is_empty {
    return true;
  }
  let start: i32 = s.len - suffix.len + 1;
  return intrinsic_str_copy(s, start, suffix.len) == suffix;
}

@pub
@cold
func replace(s: String, from_s: String, to_s: String) -> String {
  if from_s.is_empty {
    return s;
  }
  var rest: String = s;
  var out: String = "";
  var p: i32 = intrinsic_str_pos(from_s, rest);
  while p > 0 {
    out = out + intrinsic_str_copy(rest, 1, p - 1) + to_s;
    rest = intrinsic_str_copy(rest, p + from_s.len, rest.len);
    p = intrinsic_str_pos(from_s, rest);
  }
  out = out + rest;
  return out;
}

@pub
@cold
func split(s: String, sep: String, out: inout [String]) {
  out.clear();
  if sep.is_empty {
    out.push(s);
    return;
  }
  var rest: String = s;
  var part: String = "";
  var p: i32 = intrinsic_str_pos(sep, rest);
  while p > 0 {
    part = intrinsic_str_copy(rest, 1, p - 1);
    rest = intrinsic_str_copy(rest, p + sep.len, rest.len);
    p = intrinsic_str_pos(sep, rest);
    out.push(part);
  }
  out.push(rest);
}

@pub
@cold
func parse_i32(s: String) -> Result<i32, ParseError> {
  var v: i32 = 0;
  var code: i32 = 0;
  intrinsic_str_val_i32(s, &v, &code);
  if code != 0 {
    return err(ParseError.invalid);
  }
  return ok(v);
}

@pub
@cold
func parse_f32(s: String) -> Result<f32, ParseError> {
  var v: f32 = 0.0;
  var code: i32 = 0;
  intrinsic_str_val_f32(s, &v, &code);
  if code != 0 {
    return err(ParseError.invalid);
  }
  return ok(v);
}

@pub
@cold
func parse_i64(s: String) -> Result<i64, ParseError> {
  var v: i64 = 0;
  var code: i32 = 0;
  intrinsic_str_val_i64(s, &v, &code);
  if code != 0 {
    return err(ParseError.invalid);
  }
  return ok(v);
}

// Growable UTF-8 byte builder. Like [T] it carries the Alloc effect, so all
// methods are @cold. Use build() once at the end to materialize a String.
@pub
struct StringBuilder {
  data: [u8];

  @pub
  @cold
  mutating func clear() {
    data.clear();
  }

  @pub
  @cold
  func len() -> i32 {
    return data.len;
  }

  @pub
  @cold
  func is_empty() -> bool {
    return data.len == 0;
  }

  @pub
  @cold
  mutating func push_byte(b: u8) {
    data.push(b);
  }

  @pub
  @cold
  mutating func push_bytes(src: Span<u8>) {
    for i: i32 in 0..<src.len {
      data.push(src[i]);
    }
  }

  @pub
  @cold
  mutating func push_str(s: String) {
    let src: Span<u8> = s.bytes();
    for i: i32 in 0..<src.len {
      data.push(src[i]);
    }
  }

  @pub
  @cold
  mutating func push_i32(v: i32) {
    if v == 0 {
      data.push(48);
      return;
    }
    var n: i32 = v;
    if n < 0 {
      data.push(45);
      if n == -2147483648 {
        let min_digits: Span<u8> = "2147483648".bytes();
        for i: i32 in 0..<min_digits.len {
          data.push(min_digits[i]);
        }
        return;
      }
      n = -n;
    }
    var digits: [u8; 10] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let base: i32 = 10;
    var count: i32 = 0;
    while n > 0 {
      let q: i32 = idiv(n, base);
      let d: i32 = n - q * base;
      digits[count] = (48 + d) as u8;
      count = count + 1;
      n = q;
    }
    while count > 0 {
      count = count - 1;
      data.push(digits[count]);
    }
  }

  @pub
  @cold
  func build() -> String {
    return intrinsic_str_from_u8_array(data);
  }
}

@pub
@cold
func sb_new() -> StringBuilder {
  var d: [u8];
  return StringBuilder(data: d);
}

@pub
@cold
func sb_from(s: String) -> StringBuilder {
  var b: StringBuilder = sb_new();
  b.push_str(s);
  return b;
}

@pub
@cold
func from_i32(v: i32) -> String {
  var b: StringBuilder = sb_new();
  b.push_i32(v);
  return b.build();
}

@pub
@cold
func from_bool(v: bool) -> String {
  if v {
    return "true";
  }
  return "false";
}

@pub
@cold
func join(const parts: [String], sep: String) -> String {
  var b: StringBuilder = sb_new();
  for i: i32 in 0..<parts.len {
    if i > 0 {
      b.push_str(sep);
    }
    b.push_str(parts[i]);
  }
  return b.build();
}
