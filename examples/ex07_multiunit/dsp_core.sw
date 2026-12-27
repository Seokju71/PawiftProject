// 07: Multi-unit library module
module dsp_core;

@pub
struct GainStage {
  gain: f32;

  @pub
  @realtime
  func apply(x: f32) -> f32 {
    return x * gain;
  }
}

@pub
@realtime
func makeGain(g: f32) -> GainStage {
  return GainStage(gain: g);
}
