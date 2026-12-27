module filters;

func helper() -> f32 {
  return 0.0f32;
}

@pub
struct OnePole {
  y: f32;
  a: f32;

  @realtime
  mutating func step(x: f32) -> f32 {
    y = y + a * (x - y);
    return y;
  }
}

@pub
func makeOnePole(a: f32) -> OnePole {
  return OnePole(y: helper(), a: a);
}

@pub
func label() -> String {
  return "f";
}
