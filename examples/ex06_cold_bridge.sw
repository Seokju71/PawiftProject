// 06: Track B (@cold) dynamic array [T] + clone() + zero-copy .span() bridge to @realtime
module ex06_cold_bridge;

@realtime
func scaleInPlace(buf: inout Span<f32>, k: f32) -> f32 {
  var sum: f32 = 0.0;
  for i: i32 in 0..<buf.len {
    buf[i] = buf[i] * k;
    sum = sum + buf[i];
  }
  return sum;
}

func greeting() -> String {
  return "pawift-two-track";
}

func main() -> i32 {
  let _label: String = greeting();

  var a: [f32];
  a.push(1.0f32);
  a.push(2.0f32);
  a.push(3.0f32);
  if a.len != 3 { return 1; }

  // Explicit deep copy (prevents FPC dynamic array aliasing)
  var b: [f32] = a.clone();
  a[0] = 99.0f32;
  if b[0] != 1.0f32 { return 2; }

  // Bridge Track B -> Track A with zero copy
  var sp: Span<f32> = b.span();
  let sum: f32 = scaleInPlace(&sp, 2.0f32);
  if sum != 12.0f32 { return 3; }
  if b[2] != 6.0f32 { return 4; }

  a.clear();
  if a.len != 0 { return 5; }
  return 0;
}
