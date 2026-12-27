// Standard library: Track B (@cold) string utilities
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
