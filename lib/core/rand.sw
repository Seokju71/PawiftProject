// Standard library: @realtime xorshift64* PRNG (zero allocation)
module rand;

@realtime
func xorshift64_step(state: inout u64) -> u64 {
  var x: u64 = state;
  if x == 0 {
    x = 0x9E3779B97F4A7C15 as u64;
  }
  x = x ^ (x >> 12);
  x = x ^ (x << 25);
  x = x ^ (x >> 27);
  state = x;
  return x * (0x2545F4914F6CDD1D as u64);
}

@pub
struct RngState {
  state: u64;

  @pub
  @realtime
  mutating func next_u64() -> u64 {
    return xorshift64_step(&state);
  }

  @pub
  @realtime
  mutating func next_f32() -> f32 {
    let r: u64 = xorshift64_step(&state);
    let mant: u32 = ((r >> 40) & 16777215) as u32;
    return (mant as f32) / 16777216.0f32;
  }

  @pub
  @realtime
  mutating func range_i32(lo: i32, hi: i32) -> i32 {
    if hi <= lo {
      return lo;
    }
    let span: u64 = (hi - lo) as u64;
    let r: u64 = xorshift64_step(&state) % span;
    return lo + (r as i32);
  }
}

@pub
@realtime
func rng_seed(seed: u64) -> RngState {
  var s: u64 = seed;
  if s == 0 {
    s = 88172645463325252;
  }
  return RngState(state: s);
}
