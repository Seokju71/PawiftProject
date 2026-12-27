//@ run: true
//@ expect.exit: 0
//@ realtime: true

@extern(name: "fabsf", lib: "m", cc: cdecl)
@effect(none)
func fabsf(x: f32) -> f32;

struct Pair {
  a: f32;
  b: f32;
}

extension Pair {
  func sum() -> f32 {
    return a + b;
  }

  mutating func scale(k: f32) {
    a = a * k;
    b = b * k;
  }
}

const ONES: [f32; 17] = [1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
                         1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
                         1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32];

struct Big {
  v: [f32; 17];
}

@realtime
func safeDiv(num: f32, den: f32) -> f32? {
  if den == 0.0f32 {
    return none;
  }
  return num / den;
}

func main() -> i32 {
  var p: Pair = Pair(a: 1.0f32, b: 2.0f32);
  if p.sum() != 3.0f32 { return 1; }
  p.scale(2.0f32);
  if p.sum() != 6.0f32 { return 2; }

  let o: f32? = safeDiv(1.0f32, 0.0f32);
  match o {
    some(let v) => { return 3; }
    none => { }
  }

  let q: f32? = some(4.0f32);
  if q! != 4.0f32 { return 4; }
  if (safeDiv(6.0f32, 3.0f32) ?? 0.0f32) != 2.0f32 { return 5; }
  if fabsf(-1.5f32) != 1.5f32 { return 6; }

  let b0: u32 = bitcast<u32>(1.0f32);
  if bitcast<f32>(b0) != 1.0f32 { return 7; }

  var x: Big = Big(v: ONES);
  var y: Big = Big(v: ONES);
  copy(&y, x);
  if y.v[16] != 1.0f32 { return 8; }

  return 0;
}
