//@ run: true
//@ expect.exit: 0
//@ realtime: true

interface Processor {
  @realtime func gain() -> f32;
  @realtime mutating func bump() -> f32;
}

struct Gain: Processor {
  g: f32;

  func gain() -> f32 {
    return g;
  }

  mutating func bump() -> f32 {
    g = g + 0.25f32;
    return g;
  }
}

struct Fixed: Processor {
  v: f32;

  func gain() -> f32 {
    return v * 2.0f32;
  }

  mutating func bump() -> f32 {
    return v;
  }
}

@realtime
func sumGain(s: dyn Processor) -> f32 {
  return s.gain();
}

@realtime
func sumStatic<T: Processor>(a: T) -> f32 {
  return a.gain();
}

@realtime
func dot<T: Numeric>(a: [T; 4], b: [T; 4]) -> T {
  var acc: T = 0;
  for i: i32 in 0..<4 {
    acc = acc + a[i] * b[i];
  }
  return acc;
}

func scale(x: f32) -> f32 {
  return x * 2.0f32;
}

func scale(x: f32, k: f32) -> f32 {
  return x * k;
}

func main() -> i32 {
  var out: f32 = 0.0;
  var g: Gain = Gain(g: 0.5f32);
  var f: Fixed = Fixed(v: 0.25f32);

  out = sumGain(&g as dyn Processor);
  if out != 0.5f32 { return 1; }

  out = sumGain(&f as dyn Processor);
  if out != 0.5f32 { return 2; }

  out = sumStatic(g);
  if out != 0.5f32 { return 3; }

  let a: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  let b: [f32; 4] = [1.0f32, 1.0f32, 1.0f32, 1.0f32];
  out = dot<f32>(a, b);
  if out != 10.0f32 { return 4; }

  if scale(3.0f32) != 6.0f32 { return 5; }
  if scale(3.0f32, 2.0f32) != 6.0f32 { return 6; }

  return 0;
}
