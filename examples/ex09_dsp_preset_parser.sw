// 09: Practical Two-Track Preset Parser + Realtime Label Builder
// Exercises: """...""", #"..."#, \(expr:spec), print/println, .len/.is_empty/.bytes()/.c_str(),
//            lib/str (split/trim/replace/parse_i32/parse_f32), b"...", and lib/fixed_str (FixedStr64)
module ex09_dsp_preset_parser;

import str;
import fixed_str;

struct Preset {
  gain: f32;
  sr: i32;
}

// Track A (@realtime): zero-allocation tag formatting & comparison
@realtime
func buildRtTag(prefix: Span<u8>, mode: Span<u8>, expected: Span<u8>) -> bool {
  var buf: FixedStr64 = fixed_str.fixed_str64_empty();
  if !buf.push_bytes(prefix) { return false; }
  if !buf.push_bytes(b"::") { return false; }
  if !buf.push_bytes(mode) { return false; }
  return buf.equals(expected);
}

// Track B (@cold): parse a multiline key=value preset text
func parsePreset(const raw_text: String) -> Result<Preset, ParseError> {
  var lines: [String];
  str.split(raw_text, "\n", &lines);

  var gain: f32 = 1.0f32;
  var sr: i32 = 48000;

  for i: i32 in 0..<lines.len {
    let line: String = str.trim(lines[i]);
    if line.is_empty || str.starts_with(line, "#") {
      continue;
    }
    var kv: [String];
    str.split(line, "=", &kv);
    if kv.len != 2 {
      return err(ParseError.invalid);
    }
    let key: String = str.to_lower(str.trim(kv[0]));
    let val: String = str.trim(kv[1]);

    if key == "gain" {
      match str.parse_f32(val) {
        ok(let g)  => { gain = g; }
        err(let e) => { return err(e); }
      }
    } else if key == "sr" {
      match str.parse_i32(val) {
        ok(let r)  => { sr = r; }
        err(let e) => { return err(e); }
      }
    }
  }
  return ok(Preset(gain: gain, sr: sr));
}

func main() -> i32 {
  let preset_doc: String = """
    # Audio DSP Preset
    GAIN = 0.625
    SR   = 44100
    """;

  let win_path: String = #"C:\Users\Audio\Presets\"warm_lead.cfg""#;
  let unix_path: String = str.replace(win_path, "\\", "/");
  if !str.contains(unix_path, "warm_lead.cfg") { return 1; }
  if !str.ends_with(unix_path, "\"") { return 2; }

  let p: Preset;
  match parsePreset(preset_doc) {
    ok(let parsed) => { p = parsed; }
    err(let e)     => {
      println("Preset parse error!");
      return 3;
    }
  }

  if p.gain != 0.625f32 || p.sr != 44100 { return 4; }

  // Bridge String -> @realtime Span<u8> and C pointer
  let engine: String = str.to_upper("pawift");
  let engine_bytes: Span<u8> = engine.bytes();
  if engine.len != 6 || engine_bytes.len != 6 { return 5; }
  let cptr: Ptr<u8> = engine.c_str();
  if cptr.is_null() { return 6; }

  if !buildRtTag(engine_bytes, b"DSP", b"PAWIFT::DSP") { return 7; }

  // Swift-style interpolation + format specifiers + print/println
  let flags: i32 = 254;
  print("[OK] ");
  println("\(engine) preset loaded: gain=\(p.gain:.3f), sr=\(p.sr:06d), flags=0x\(flags:X)/0x\(flags:x)");
  println("     path=\(unix_path)");
  return 0;
}
