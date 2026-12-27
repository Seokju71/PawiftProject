// 03: Interfaces with per-method @realtime, dyn dispatch, and pure @realtime fn pointers
module ex03_interface_dyn_fn;

interface Processor {
  @realtime func gain() -> f32;
  @realtime mutating func bump() -> f32;
  func tag() -> String;
}

struct Amp : Processor {
  g: f32;

  @realtime
  func gain() -> f32 {
    return g;
  }

  @realtime
  mutating func bump() -> f32 {
    g = g + 0.5f32;
    return g;
  }

  func tag() -> String {
    return "amp";
  }
}

@realtime
func runDyn(p: dyn Processor) -> f32 {
  let before: f32 = p.gain();
  let after: f32 = p.bump();
  return before + after;
}

@realtime
func applyOp(x: f32, op: @realtime func(f32) -> f32) -> f32 {
  return op(x);
}

func main() -> i32 {
  var amp: Amp = Amp(g: 1.0f32);
  let r: f32 = runDyn(&amp as dyn Processor);
  if r != 2.5f32 { return 1; }
  if amp.gain() != 1.5f32 { return 2; }

  let doubled: f32 = applyOp(3.0f32, fn(x: f32) -> f32 { return x * 2.0f32; });
  if doubled != 6.0f32 { return 3; }
  return 0;
}
