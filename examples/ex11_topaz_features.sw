// 11: Topaz-inspired features showcase:
//   1. @pas_uses (via lib/time.sw)
//   2. Global forward hoisting (main() at top + mutual recursion isEven/isOdd)
//   3. Sibling-block local variable mangling (same name, different types)
//   4. defer (Zero-Exception @realtime inline + Track B try..finally)
//   5. lib/sync (atomics + RingBufferF32), lib/rand (RngState), lib/time, lib/fixed_map (freeze + @realtime lookup)
module ex11_topaz_features;

import sync;
import rand;
import time;
import fixed_map;

@align(16)
var g_arena_buf: [u8; 2048];
var g_rb: RingBufferF32;
var g_map: FixedMapI32F32;

// 2. main() placed at the TOP (calls helpers declared below via auto forward;)
func main() -> i32 {
  let t0: u64 = time.monotonic_ms();

  // 2. Mutual recursion
  if !isEven(8) || isEven(7) { return 1; }

  // 3. Sibling-block locals with same name & different types
  if siblingLocalTest(true) != 10.0f32 { return 2; }
  if siblingLocalTest(false) != 2.5f32 { return 3; }

  // 4. @realtime defer (Zero-Exception inline arena.reset() on early return)
  var arena: Arena = Arena(g_arena_buf.span());
  if rtDeferTest(&arena, true) != 1.0f32 { return 4; }
  if arena.remaining() != 2048 { return 5; }

  // 4b. Track B defer (LIFO order via try..finally)
  var log_code: i32 = 0;
  coldDeferOrder(&log_code);
  // First defer adds 10, second defer multiplies by 2 -> LIFO: (1 * 2) + 10 = 12
  if log_code != 12 { return 6; }

  // 5a. lib/sync atomics + RingBufferF32 (@realtime)
  sync.ring_f32_init(&g_rb);
  if !rtSyncTest(&g_rb) { return 7; }

  // 5b. lib/rand xorshift64* (@realtime)
  if !rtRandTest() { return 8; }

  // 5c. lib/fixed_map: populate in Track B -> freeze() -> O(1) @realtime lookup
  fixed_map.fixed_map_init(&g_map);
  if !g_map.set(60, 261.63f32) { return 9; }
  if !g_map.set(69, 440.0f32) { return 9; }
  g_map.freeze();
  // After freeze, set() returns false
  if g_map.set(72, 523.25f32) { return 9; }
  if rtMapLookup(g_map) != 440.0f32 { return 10; }

  let t1: u64 = time.monotonic_ms();
  if t1 < t0 { return 11; }

  println("[OK] All 6 Topaz-inspired features verified (elapsed=\(t1 - t0)ms)");
  return 0;
}

@realtime
func isEven(n: i32) -> bool {
  if n == 0 { return true; }
  return isOdd(n - 1);
}

@realtime
func isOdd(n: i32) -> bool {
  if n == 0 { return false; }
  return isEven(n - 1);
}

@realtime
func siblingLocalTest(pick_int: bool) -> f32 {
  if pick_int {
    let val: i32 = 10;
    return val as f32;
  } else {
    let val: f32 = 2.5f32;
    return val;
  }
}

@realtime
func rtDeferTest(arena: inout Arena, early: bool) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(4);
  defer arena.reset();
  tmp[0] = 1.0f32;
  if early {
    return tmp[0];
  }
  return 0.0f32;
}

func addTen(x: inout i32) { x = x + 10; }
func mulTwo(x: inout i32) { x = x * 2; }

func coldDeferOrder(x: inout i32) {
  x = 1;
  defer addTen(&x);
  defer mulTwo(&x);
}

@realtime
func rtSyncTest(rb: inout RingBufferF32) -> bool {
  var counter: i32 = 10;
  let prev: i32 = sync.atomic_add_i32(&counter, 5);
  if prev != 10 || sync.atomic_load_i32(&counter) != 15 { return false; }
  if !sync.atomic_cas_i32(&counter, 15, 20) { return false; }
  if sync.atomic_load_i32(&counter) != 20 { return false; }

  if !rb.push(0.25f32) || !rb.push(0.75f32) { return false; }
  if rb.available() != 2 { return false; }
  if rb.pop_or(-1.0f32) != 0.25f32 { return false; }
  if rb.pop_or(-1.0f32) != 0.75f32 { return false; }
  if rb.pop_or(-1.0f32) != -1.0f32 { return false; }
  return true;
}

@realtime
func rtRandTest() -> bool {
  var rng: RngState = rand.rng_seed(12345);
  let a: f32 = rng.next_f32();
  let b: f32 = rng.next_f32();
  if a < 0.0f32 || a >= 1.0f32 || b < 0.0f32 || b >= 1.0f32 { return false; }
  if a == b { return false; }
  let r: i32 = rng.range_i32(10, 20);
  if r < 10 || r >= 20 { return false; }
  return true;
}

@realtime
func rtMapLookup(const m: FixedMapI32F32) -> f32 {
  if !m.has(69) || m.has(99) { return -1.0f32; }
  return m.get_or(69, -1.0f32);
}
