// 01: Basics, const folding, loops, enum match, and deferred let initialization
module ex01_basics_control;

const BASE_COUNT: i32 = 4;
const DOUBLE_COUNT: i32 = BASE_COUNT * 2;

enum Mode {
  bypass,
  half,
  invert,
}

@realtime
func pickGain(m: Mode) -> f32 {
  let g: f32;
  match m {
    Mode.bypass => { g = 1.0f32; }
    Mode.half   => { g = 0.5f32; }
    Mode.invert => { g = -1.0f32; }
  }
  return g;
}

func main() -> i32 {
  // for ..< (exclusive) and for ... (inclusive)
  var sum_excl: i32 = 0;
  for i: i32 in 0..<DOUBLE_COUNT {
    sum_excl = sum_excl + i;
  }
  if sum_excl != 28 { return 1; }

  var sum_incl: i32 = 0;
  for i: i32 in 1...4 {
    sum_incl = sum_incl + i;
  }
  if sum_incl != 10 { return 2; }

  // while + explicit numeric cast
  var n: i32 = 0;
  while n < 3 {
    n = n + 1;
  }
  let nf: f32 = (n as f32) * pickGain(Mode.half);
  if nf != 1.5f32 { return 3; }

  if pickGain(Mode.invert) != -1.0f32 { return 4; }
  return 0;
}
