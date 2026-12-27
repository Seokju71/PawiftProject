// 05: Track A @realtime DSP — Span<T>, Arena, @align(16), clamp, FTZ/DAZ, Ptr/unsafe, @pas
module ex05_realtime_dsp;

@align(16)
struct SimdQuad {
  v: [f32; 4];
}

@align(16)
var g_scratch: [u8; 4096];

@realtime
func saturateBlock(buf: inout Span<f32>, drive: f32) -> f32 {
  var acc: f32 = 0.0;
  for i: i32 in 0..<buf.len {
    buf[i] = clamp(buf[i] * drive, -1.0f32, 1.0f32);
    acc = acc + buf[i];
  }
  return acc;
}

@realtime
func arenaMix(arena: inout Arena) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(4);
  for i: i32 in 0..<4 {
    tmp[i] = 0.5f32;
  }
  var total: f32 = 0.0;
  @pas {
    total := tmp.Ptr[0] + tmp.Ptr[1] + tmp.Ptr[2] + tmp.Ptr[3];
  }
  arena.reset();
  return total;
}

@realtime
func pokeViaPtr(buf: inout Span<f32>, idx: i32, val: f32) -> f32 {
  let np: Ptr<f32> = null_ptr();
  if !np.is_null() { return -1.0f32; }

  var p: MutPtr<f32> = buf.ptr();
  unsafe {
    let target: MutPtr<f32> = p.add(idx);
    target.write(val);
    return target.read();
  }
}

func main() -> i32 {
  enable_ftz_daz();

  let init_v: [f32; 4] = [0.25f32, 0.5f32, 2.0f32, -2.0f32];
  var quad: SimdQuad = SimdQuad(v: init_v);
  var sp: Span<f32> = quad.v.span();
  var mid: Span<f32> = sp[1..<3];
  let s: f32 = saturateBlock(&mid, 2.0f32);
  // mid becomes [1.0, 1.0] -> sum = 2.0
  if s != 2.0f32 { return 1; }

  var arena: Arena = Arena(g_scratch.span());
  if arenaMix(&arena) != 2.0f32 { return 2; }
  if arena.remaining() != 4096 { return 3; }

  if pokeViaPtr(&sp, 0, 0.75f32) != 0.75f32 { return 4; }
  if quad.v[0] != 0.75f32 { return 5; }

  if min(1.0f32, 3.0f32) != 1.0f32 || max(1.0f32, 3.0f32) != 3.0f32 { return 6; }
  return 0;
}
