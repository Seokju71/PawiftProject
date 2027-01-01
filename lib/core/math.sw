// Standard library: Cross-platform zero-dependency hybrid math & DSP module
// All functions are @realtime safe (zero heap allocation, domain-guarded).
module math;

@pub const PI_F32: f32 = 3.14159265f32;
@pub const TAU_F32: f32 = 6.28318530f32;
@pub const HALF_PI_F32: f32 = 1.57079632f32;
@pub const LN2_F32: f32 = 0.69314718f32;
@pub const LN10_F32: f32 = 2.30258509f32;

@pub const PI_F64: f64 = 3.14159265358979323846f64;
@pub const TAU_F64: f64 = 6.28318530717958647692f64;

// Compiler intrinsics (no @pas blocks in the stdlib).
@intrinsic("math_sqrt_f32")
@effect(none)
@realtime
func intrinsic_math_sqrt_f32(x: f32) -> f32;

@intrinsic("math_sqrt_f64")
@effect(none)
@realtime
func intrinsic_math_sqrt_f64(x: f64) -> f64;

@intrinsic("math_trunc_f32")
@effect(none)
@realtime
func intrinsic_math_trunc_f32(x: f32) -> f32;

@intrinsic("math_trunc_f64")
@effect(none)
@realtime
func intrinsic_math_trunc_f64(x: f64) -> f64;

@intrinsic("math_sin_f32")
@effect(none)
@realtime
func intrinsic_math_sin_f32(x: f32) -> f32;

@intrinsic("math_sin_f64")
@effect(none)
@realtime
func intrinsic_math_sin_f64(x: f64) -> f64;

@intrinsic("math_cos_f32")
@effect(none)
@realtime
func intrinsic_math_cos_f32(x: f32) -> f32;

@intrinsic("math_cos_f64")
@effect(none)
@realtime
func intrinsic_math_cos_f64(x: f64) -> f64;

@intrinsic("math_atan_f32")
@effect(none)
@realtime
func intrinsic_math_atan_f32(x: f32) -> f32;

@intrinsic("math_exp_f32")
@effect(none)
@realtime
func intrinsic_math_exp_f32(x: f32) -> f32;

@intrinsic("math_exp_f64")
@effect(none)
@realtime
func intrinsic_math_exp_f64(x: f64) -> f64;

@intrinsic("math_ln_f32")
@effect(none)
@realtime
func intrinsic_math_ln_f32(x: f32) -> f32;

@intrinsic("math_ln_f64")
@effect(none)
@realtime
func intrinsic_math_ln_f64(x: f64) -> f64;

// --- 1. Basic Hardware Operations ---

@pub
@inline
@realtime
func abs_f32(x: f32) -> f32 {
  if x < 0.0f32 { return -x; }
  return x;
}

@pub
@inline
@realtime
func abs_f64(x: f64) -> f64 {
  if x < 0.0f64 { return -x; }
  return x;
}

@pub
@inline
@realtime
func abs_i32(x: i32) -> i32 {
  if x < 0 { return -x; }
  return x;
}

@pub
@inline
@realtime
func sqrt_f32(x: f32) -> f32 {
  if x <= 0.0f32 { return 0.0f32; }
  return intrinsic_math_sqrt_f32(x);
}

@pub
@inline
@realtime
func sqrt_f64(x: f64) -> f64 {
  if x <= 0.0f64 { return 0.0f64; }
  return intrinsic_math_sqrt_f64(x);
}

@pub
@inline
@realtime
func trunc_f32(x: f32) -> f32 {
  return intrinsic_math_trunc_f32(x);
}

@pub
@inline
@realtime
func floor_f32(x: f32) -> f32 {
  let t: f32 = trunc_f32(x);
  if x < t { return t - 1.0f32; }
  return t;
}

@pub
@inline
@realtime
func ceil_f32(x: f32) -> f32 {
  let t: f32 = trunc_f32(x);
  if x > t { return t + 1.0f32; }
  return t;
}

@pub
@inline
@realtime
func round_f32(x: f32) -> f32 {
  if x >= 0.0f32 { return floor_f32(x + 0.5f32); }
  return ceil_f32(x - 0.5f32);
}

@pub
@inline
@realtime
func trunc_f64(x: f64) -> f64 {
  return intrinsic_math_trunc_f64(x);
}

@pub
@inline
@realtime
func floor_f64(x: f64) -> f64 {
  let t: f64 = trunc_f64(x);
  if x < t { return t - 1.0f64; }
  return t;
}

@pub
@inline
@realtime
func ceil_f64(x: f64) -> f64 {
  let t: f64 = trunc_f64(x);
  if x > t { return t + 1.0f64; }
  return t;
}

@pub
@inline
@realtime
func round_f64(x: f64) -> f64 {
  if x >= 0.0f64 { return floor_f64(x + 0.5f64); }
  return ceil_f64(x - 0.5f64);
}

// --- 2. Precision Transcendentals (FPC System, exception-guarded) ---

@pub
@realtime
func sin_f32(x: f32) -> f32 {
  return intrinsic_math_sin_f32(x);
}

@pub
@realtime
func cos_f32(x: f32) -> f32 {
  return intrinsic_math_cos_f32(x);
}

@pub
@realtime
func tan_f32(x: f32) -> f32 {
  let c: f32 = cos_f32(x);
  if abs_f32(c) < 1.0e-7f32 {
    if sin_f32(x) >= 0.0f32 { return 1.0e7f32; }
    return -1.0e7f32;
  }
  return sin_f32(x) / c;
}

@pub
@realtime
func atan_f32(x: f32) -> f32 {
  return intrinsic_math_atan_f32(x);
}

@pub
@realtime
func atan2_f32(y: f32, x: f32) -> f32 {
  if x > 0.0f32 {
    return atan_f32(y / x);
  }
  if x < 0.0f32 {
    if y >= 0.0f32 { return atan_f32(y / x) + PI_F32; }
    return atan_f32(y / x) - PI_F32;
  }
  if y > 0.0f32 { return HALF_PI_F32; }
  if y < 0.0f32 { return -HALF_PI_F32; }
  return 0.0f32;
}

@pub
@realtime
func exp_f32(x: f32) -> f32 {
  let clamped: f32 = clamp(x, -88.0f32, 88.0f32);
  return intrinsic_math_exp_f32(clamped);
}

@pub
@realtime
func ln_f32(x: f32) -> f32 {
  if x <= 0.0f32 { return -88.0f32; }
  return intrinsic_math_ln_f32(x);
}

@pub
@realtime
func log10_f32(x: f32) -> f32 {
  return ln_f32(x) / LN10_F32;
}

@pub
@realtime
func pow_f32(base: f32, exponent: f32) -> f32 {
  if base <= 0.0f32 {
    if exponent == 0.0f32 { return 1.0f32; }
    return 0.0f32;
  }
  return exp_f32(exponent * ln_f32(base));
}

@pub
@realtime
func tanh_f32(x: f32) -> f32 {
  if x > 10.0f32 { return 1.0f32; }
  if x < -10.0f32 { return -1.0f32; }
  let e2: f32 = exp_f32(2.0f32 * x);
  return (e2 - 1.0f32) / (e2 + 1.0f32);
}

@pub
@realtime
func sin_f64(x: f64) -> f64 {
  return intrinsic_math_sin_f64(x);
}

@pub
@realtime
func cos_f64(x: f64) -> f64 {
  return intrinsic_math_cos_f64(x);
}

@pub
@realtime
func exp_f64(x: f64) -> f64 {
  let clamped: f64 = clamp(x, -700.0f64, 700.0f64);
  return intrinsic_math_exp_f64(clamped);
}

@pub
@realtime
func ln_f64(x: f64) -> f64 {
  if x <= 0.0f64 { return -700.0f64; }
  return intrinsic_math_ln_f64(x);
}

@pub
@realtime
func pow_f64(base: f64, exponent: f64) -> f64 {
  if base <= 0.0f64 {
    if exponent == 0.0f64 { return 1.0f64; }
    return 0.0f64;
  }
  return exp_f64(exponent * ln_f64(base));
}

// --- 3. Pure Pawift DSP Utilities & Fast Approximations ---

@pub
@inline
@realtime
func lerp_f32(a: f32, b: f32, t: f32) -> f32 {
  return a + (b - a) * t;
}

@pub
@inline
@realtime
func lerp_f64(a: f64, b: f64, t: f64) -> f64 {
  return a + (b - a) * t;
}

@pub
@inline
@realtime
func smoothstep_f32(edge0: f32, edge1: f32, x: f32) -> f32 {
  if edge1 == edge0 { return 0.0f32; }
  let t: f32 = clamp((x - edge0) / (edge1 - edge0), 0.0f32, 1.0f32);
  return t * t * (3.0f32 - 2.0f32 * t);
}

@pub
@inline
@realtime
func db_to_linear_f32(db: f32) -> f32 {
  return exp_f32(db * (LN10_F32 * 0.05f32));
}

@pub
@inline
@realtime
func linear_to_db_f32(lin: f32) -> f32 {
  if lin <= 1.0e-12f32 { return -240.0f32; }
  return 20.0f32 * log10_f32(lin);
}

@pub
@inline
@realtime
func midi_to_hz_f32(note: f32) -> f32 {
  return 440.0f32 * exp_f32(((note - 69.0f32) / 12.0f32) * LN2_F32);
}

// Pade [3/2] rational approximation of tanh(x), clamped to [-3, 3]
// Fast, branch-minimal, ideal for @realtime audio saturation.
@pub
@inline
@realtime
func fast_tanh_f32(x: f32) -> f32 {
  let c: f32 = clamp(x, -3.0f32, 3.0f32);
  let x2: f32 = c * c;
  return c * (27.0f32 + x2) / (27.0f32 + 9.0f32 * x2);
}

// Fast sine approximation (max error ~0.0011) for LFOs & oscillators
@pub
@inline
@realtime
func fast_sin_f32(x: f32) -> f32 {
  // Wrap x into [-PI, PI]
  let k: f32 = floor_f32((x + PI_F32) / TAU_F32);
  let r: f32 = x - k * TAU_F32;
  let b: f32 = 1.27323954f32;  // 4 / PI
  let c: f32 = -0.40528473f32; // -4 / PI^2
  let y: f32 = b * r + c * r * abs_f32(r);
  return 0.225f32 * (y * abs_f32(y) - y) + y;
}
