// Standard library: Track B (@cold) parsed DSP domain parameters.
//
// Parse, Don't Validate: untrusted numbers (CLI/config/host ABI) are parsed
// once at a cold boundary into opaque validated types; @realtime DSP code then
// receives already-validated values and only needs zero-allocation accessors.
// Construction and field access are private to this module via @opaque.
module params;

@pub
enum ParamError {
  invalid_sample_rate,
  invalid_frame_count,
  invalid_cutoff,
}

// Validated audio sample rate in Hz: 1..=768000.
@pub
@opaque
struct SampleRate {
  value: i32;

  @pub
  @realtime
  @inline
  func hz() -> i32 {
    return value;
  }
}

// Validated buffer size in frames: 1..=1048576.
@pub
@opaque
struct FrameCount {
  value: i32;

  @pub
  @realtime
  @inline
  func frames() -> i32 {
    return value;
  }
}

// Cutoff frequency validated against a SampleRate: 0 < hz < sr / 2 (Nyquist).
@pub
@opaque
struct CutoffHz {
  value: f32;
  rate_hz: i32;

  @pub
  @realtime
  @inline
  func hz() -> f32 {
    return value;
  }

  @pub
  @realtime
  @inline
  func sample_rate_hz() -> i32 {
    return rate_hz;
  }

  // Cutoff as a fraction of the sample rate (0 < normalized < 0.5).
  @pub
  @realtime
  @inline
  func normalized() -> f32 {
    return value / (rate_hz as f32);
  }
}

@pub
@cold
func sample_rate(hz: i32) -> Result<SampleRate, ParamError> {
  if hz < 1 || hz > 768000 {
    return err(ParamError.invalid_sample_rate);
  }
  return ok(SampleRate(value: hz));
}

@pub
@cold
func frame_count(frames: i32) -> Result<FrameCount, ParamError> {
  if frames < 1 || frames > 1048576 {
    return err(ParamError.invalid_frame_count);
  }
  return ok(FrameCount(value: frames));
}

@pub
@cold
func cutoff_hz(hz: f32, sr: SampleRate) -> Result<CutoffHz, ParamError> {
  let nyquist: f32 = (sr.hz() as f32) * 0.5f32;
  let above_zero: bool = hz > 0.0f32;
  let below_nyquist: bool = hz < nyquist;
  if !above_zero || !below_nyquist {
    return err(ParamError.invalid_cutoff);
  }
  return ok(CutoffHz(value: hz, rate_hz: sr.hz()));
}
