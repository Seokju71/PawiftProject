//@ run: true
//@ expect.exit: 0

const COEF: [f32; 4] = [0.25f32, 0.25f32, 0.25f32, 0.25f32];

var buf: [f32; 4] = [0.0f32, 0.0f32, 0.0f32, 0.0f32];
var pos: i32 = 0;

@inline
func push(x: f32) -> f32 {
  buf[pos] = x;
  var sum: f32 = 0.0;
  for i: i32 in 0..<4 {
    let j: i32 = (pos - i + 4) % 4;
    sum += buf[j] * COEF[i];
  }
  pos = (pos + 1) % 4;
  return sum;
}

func addU8(a: u8, b: u8) -> u8 {
  return a + b;
}

func main() -> i32 {
  if addU8(200, 100) != 44 {
    return 2;
  }
  var acc: f32 = 0.0;
  for n: i32 in 0..<8 {
    acc = push(1.0);
  }
  if acc > 0.99f32 && acc < 1.01f32 {
    return 0;
  }
  return 1;
}
