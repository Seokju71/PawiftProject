// 10: Hybrid cross-platform /lib/math.sw + @realtime DSP math verification
module ex10_math_dsp;

import math;

@realtime
func approxEq(a: f32, b: f32, eps: f32) -> bool {
  return math.abs_f32(a - b) <= eps;
}

@realtime
func verifyRealtimeMath() -> i32 {
  // 1. Hardware ops & domain guards (zero exceptions!)
  if !approxEq(math.sqrt_f32(9.0f32), 3.0f32, 1.0e-5f32) { return 1; }
  if math.sqrt_f32(-4.0f32) != 0.0f32 { return 2; }
  if math.floor_f32(-1.2f32) != -2.0f32 || math.ceil_f32(1.2f32) != 2.0f32 { return 3; }
  if math.round_f32(2.6f32) != 3.0f32 || math.round_f32(-2.6f32) != -3.0f32 { return 4; }

  // 2. Precision transcendentals
  if !approxEq(math.sin_f32(math.HALF_PI_F32), 1.0f32, 1.0e-5f32) { return 5; }
  if !approxEq(math.cos_f32(math.PI_F32), -1.0f32, 1.0e-5f32) { return 6; }
  if !approxEq(math.atan2_f32(1.0f32, 1.0f32), math.PI_F32 * 0.25f32, 1.0e-5f32) { return 7; }
  if !approxEq(math.pow_f32(2.0f32, 10.0f32), 1024.0f32, 1.0e-3f32) { return 8; }
  if !approxEq(math.log10_f32(1000.0f32), 3.0f32, 1.0e-5f32) { return 9; }

  // 3. DSP utilities
  if !approxEq(math.lerp_f32(10.0f32, 20.0f32, 0.25f32), 12.5f32, 1.0e-5f32) { return 10; }
  if !approxEq(math.smoothstep_f32(0.0f32, 1.0f32, 0.5f32), 0.5f32, 1.0e-5f32) { return 11; }

  // -6.0206 dB ~= 0.5 linear, A4 (MIDI 69) = 440 Hz, A5 (MIDI 81) = 880 Hz
  let half_lin: f32 = math.db_to_linear_f32(-6.0206f32);
  if !approxEq(half_lin, 0.5f32, 1.0e-3f32) { return 12; }
  if !approxEq(math.linear_to_db_f32(half_lin), -6.0206f32, 1.0e-2f32) { return 13; }
  if !approxEq(math.midi_to_hz_f32(69.0f32), 440.0f32, 1.0e-3f32) { return 14; }
  if !approxEq(math.midi_to_hz_f32(81.0f32), 880.0f32, 1.0e-3f32) { return 15; }

  // 4. Fast approximations vs exact
  if !approxEq(math.fast_tanh_f32(0.5f32), math.tanh_f32(0.5f32), 5.0e-3f32) { return 16; }
  if !approxEq(math.fast_sin_f32(1.0f32), math.sin_f32(1.0f32), 2.0e-3f32) { return 17; }
  if !approxEq(math.fast_sin_f32(math.TAU_F32 + 1.0f32), math.sin_f32(1.0f32), 2.0e-3f32) { return 18; }

  return 0;
}

func main() -> i32 {
  enable_ftz_daz();
  let code: i32 = verifyRealtimeMath();
  if code != 0 {
    println("Math check failed at step \(code)");
    return code;
  }
  let a4: f32 = math.midi_to_hz_f32(69.0f32);
  let sat: f32 = math.fast_tanh_f32(1.0f32);
  println("[OK] math.sw verified (@realtime alloc=0): A4=\(a4:.1f)Hz, fast_tanh(1.0)=\(sat:.4f)");
  return 0;
}
