// Standard library: Track B (@cold) string utilities and StringBuilder
module str;

@pub
enum ParseError {
  invalid,
}

@pub
@cold
func trim(s: String) -> String {
  var i: i32 = 1;
  var j: i32 = s.len;
  var out: String = "";
  @pas {
    while (i <= j) and (s[i] in [' ', #9, #10, #13]) do Inc(i);
    while (j >= i) and (s[j] in [' ', #9, #10, #13]) do Dec(j);
    if i <= j then out := System.Copy(s, i, j - i + 1) else out := '';
  }
  return out;
}

@pub
@cold
func to_upper(s: String) -> String {
  var out: String = s;
  var i: i32 = 1;
  var n: i32 = s.len;
  @pas {
    System.UniqueString(out);
    for i := 1 to n do
      if (out[i] >= 'a') and (out[i] <= 'z') then
        out[i] := Chr(Ord(out[i]) - 32);
  }
  return out;
}

@pub
@cold
func to_lower(s: String) -> String {
  var out: String = s;
  var i: i32 = 1;
  var n: i32 = s.len;
  @pas {
    System.UniqueString(out);
    for i := 1 to n do
      if (out[i] >= 'A') and (out[i] <= 'Z') then
        out[i] := Chr(Ord(out[i]) + 32);
  }
  return out;
}

@pub
@cold
func contains(haystack: String, needle: String) -> bool {
  if needle.is_empty {
    return true;
  }
  var found: bool = false;
  @pas {
    found := System.Pos(needle, haystack) > 0;
  }
  return found;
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
  var ok_flag: bool = false;
  @pas {
    ok_flag := System.Copy(s, 1, System.Length(prefix)) = prefix;
  }
  return ok_flag;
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
  var ok_flag: bool = false;
  @pas {
    ok_flag := System.Copy(s, System.Length(s) - System.Length(suffix) + 1, System.Length(suffix)) = suffix;
  }
  return ok_flag;
}

@pub
@cold
func replace(s: String, from_s: String, to_s: String) -> String {
  if from_s.is_empty {
    return s;
  }
  var rest: String = s;
  var out: String = "";
  var p: i32 = 0;
  @pas {
    p := System.Pos(from_s, rest);
    while p > 0 do
    begin
      out := out + System.Copy(rest, 1, p - 1) + to_s;
      rest := System.Copy(rest, p + System.Length(from_s), System.Length(rest));
      p := System.Pos(from_s, rest);
    end;
    out := out + rest;
  }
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
  var p: i32 = 0;
  @pas {
    p := System.Pos(sep, rest);
  }
  while p > 0 {
    @pas {
      part := System.Copy(rest, 1, p - 1);
      rest := System.Copy(rest, p + System.Length(sep), System.Length(rest));
      p := System.Pos(sep, rest);
    }
    out.push(part);
  }
  out.push(rest);
}

@pub
@cold
func parse_i32(s: String) -> Result<i32, ParseError> {
  var v: i32 = 0;
  var code: i32 = 0;
  @pas {
    System.Val(s, v, code);
  }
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
  @pas {
    System.Val(s, v, code);
  }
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
    var out: String = "";
    let n: i32 = data.len;
    @pas {
      System.SetLength(out, n);
      if n > 0 then
        System.Move(data[0], out[1], n);
    }
    return out;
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
