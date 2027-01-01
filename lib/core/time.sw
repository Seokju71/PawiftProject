// Standard library: Cross-platform monotonic clock & sleep
module time;

@intrinsic("rt_monotonic_ms")
@effect(none)
@realtime
func intrinsic_monotonic_ms() -> u64;

@intrinsic("rt_monotonic_us")
@effect(none)
@realtime
func intrinsic_monotonic_us() -> u64;

@intrinsic("rt_sleep_ms")
@effect(blocking)
@cold
func intrinsic_sleep_ms(ms: u32);

@pub
@realtime
func monotonic_ms() -> u64 {
  return intrinsic_monotonic_ms();
}

@pub
@realtime
func monotonic_us() -> u64 {
  return intrinsic_monotonic_us();
}

@pub
@cold
func sleep_ms(ms: u32) {
  intrinsic_sleep_ms(ms);
}
