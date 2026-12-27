// 04: Optional (T?, ??, !) and Result<T, E> (including >64B zero-copy match)
module ex04_optional_result;

const ONES17: [f32; 17] = [
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
];

struct BigPayload {
  v: [f32; 17]; // 68 bytes (> 64B)
}

@realtime
func safeDiv(a: f32, b: f32) -> f32? {
  if b == 0.0f32 {
    return none;
  }
  return some(a / b);
}

@realtime
func validateGain(g: f32) -> Result<f32, i32> {
  if g < 0.0f32 {
    return err(-1);
  }
  return ok(g * 2.0f32);
}

@realtime
func wrapBig(const b: BigPayload) -> Result<BigPayload, i32> {
  return ok(b);
}

func main() -> i32 {
  let fallback: f32 = safeDiv(10.0f32, 0.0f32) ?? -1.0f32;
  if fallback != -1.0f32 { return 1; }

  let exact: f32 = safeDiv(10.0f32, 2.0f32)!;
  if exact != 5.0f32 { return 2; }

  match validateGain(0.5f32) {
    ok(let g)  => { if g != 1.0f32 { return 3; } }
    err(let e) => { return 4; }
  }

  match validateGain(-2.0f32) {
    ok(let g)  => { return 5; }
    err(let e) => { if e != -1 { return 6; } }
  }

  let bp: BigPayload = BigPayload(v: ONES17);
  match wrapBig(bp) {
    ok(let b)  => { if b.v[16] != 1.0f32 { return 7; } }
    err(let e) => { return 8; }
  }

  return 0;
}
