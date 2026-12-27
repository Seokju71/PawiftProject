// 02: Structs, mutating methods, extension, generics, and >64B copy rules
module ex02_struct_generics_ext;

struct OnePole {
  a: f32;
  z1: f32;

  @realtime
  mutating func process(x: f32) -> f32 {
    z1 = z1 + a * (x - z1);
    return z1;
  }
}

extension OnePole {
  @realtime
  mutating func reset() {
    z1 = 0.0f32;
  }
}

// Generic function with Numeric constraint (monomorphized per T)
@realtime
func lerp<T: Numeric>(a: T, b: T, t: T) -> T {
  return a + (b - a) * t;
}

const ONES20: [f32; 20] = [
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
  1.0f32, 1.0f32, 1.0f32, 1.0f32, 1.0f32,
];

struct BigFrame {
  samples: [f32; 20]; // 80 bytes (> 64B threshold)
}

@realtime
func sumBig(const frame: BigFrame) -> f32 {
  var s: f32 = 0.0;
  for i: i32 in 0..<20 {
    s = s + frame.samples[i];
  }
  return s;
}

func main() -> i32 {
  var flt: OnePole = OnePole(a: 0.5f32, z1: 0.0f32);
  let y1: f32 = flt.process(2.0f32);
  if y1 != 1.0f32 { return 1; }
  flt.reset();
  if flt.z1 != 0.0f32 { return 2; }

  let mid_f32: f32 = lerp<f32>(0.0f32, 10.0f32, 0.25f32);
  if mid_f32 != 2.5f32 { return 3; }
  let mid_f64: f64 = lerp<f64>(0.0f64, 10.0f64, 0.5f64);
  if mid_f64 != 5.0f64 { return 4; }

  let bf: BigFrame = BigFrame(samples: ONES20);
  var bf2: BigFrame = BigFrame(samples: ONES20);
  copy(&bf2, bf);
  if sumBig(bf2) != 20.0f32 { return 5; }
  return 0;
}
