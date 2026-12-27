module app;

import filters;

func main() -> i32 {
  var s: OnePole = filters.makeOnePole(0.5f32);
  var acc: f32 = 0.0;
  for i: i32 in 0..<8 {
    acc = s.step(1.0);
  }
  if acc > 0.99f32 && acc < 1.01f32 {
    return 0;
  }
  return 1;
}
