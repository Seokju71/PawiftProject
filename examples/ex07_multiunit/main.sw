// 07: Multi-unit entry module importing dsp_core
module main;

import dsp_core;

@realtime
func processSample(x: f32) -> f32 {
  let st: GainStage = dsp_core.makeGain(0.5f32);
  return st.apply(x);
}

func main() -> i32 {
  if processSample(4.0f32) != 2.0f32 {
    return 1;
  }
  return 0;
}
