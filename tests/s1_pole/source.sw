//@ run: true
//@ expect.exit: 0
//@ realtime: true

enum Mode { bypass, lowpass, hold }

enum Command { set(f32), reset }

struct OnePole {
  y: f32;
  a: f32;

  @realtime
  mutating func step(x: f32) -> f32 {
    y = y + a * (x - y);
    return y;
  }
}

@realtime
func apply(cmd: Command, s: inout OnePole) -> f32 {
  match cmd {
    Command.set(let v) => { s.a = v; return v; }
    Command.reset => { s.a = 0.5f32; return 0.0f32; }
  }
}

@realtime
func process(mode: Mode, s: inout OnePole, x: f32) -> f32 {
  match mode {
    Mode.bypass => { return x; }
    Mode.lowpass => { return s.step(x); }
    Mode.hold => { return s.y; }
  }
}

@cold
func tag() -> String {
  return "samples" + "=" + "4";
}

func main() -> i32 {
  var s: OnePole = OnePole(y: 0.0f32, a: 0.5f32);
  var acc: f32 = 0.0;
  for i: i32 in 0..<8 {
    acc = process(Mode.lowpass, &s, 1.0);
  }
  if acc < 0.99f32 || acc > 1.01f32 {
    return 1;
  }
  apply(Command.set(0.25f32), &s);
  acc = process(Mode.lowpass, &s, 1.0);
  if acc > 1.0f32 || acc < 0.5f32 {
    return 2;
  }
  if tag() != "samples=4" {
    return 3;
  }
  return 0;
}
