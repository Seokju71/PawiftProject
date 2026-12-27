// Standard library: Fixed-capacity open-addressing map with freeze() for @realtime O(1) lookup
module fixed_map;

const CAP: i32 = 64;
const MASK: i32 = 63;

@pub
struct FixedMapI32F32 {
  keys: [i32; 64];
  vals: [f32; 64];
  used: [u8; 64];
  frozen: bool;

  @pub
  @realtime
  mutating func clear() {
    for i: i32 in 0..<64 {
      used[i] = 0;
    }
    frozen = false;
  }

  @pub
  @cold
  mutating func set(key: i32, val: f32) -> bool {
    if frozen {
      return false;
    }
    var idx: i32 = (key * 31) & MASK;
    if idx < 0 { idx = -idx & MASK; }
    for step: i32 in 0..<64 {
      let slot: i32 = (idx + step) & MASK;
      if used[slot] == 0 || keys[slot] == key {
        used[slot] = 1;
        keys[slot] = key;
        vals[slot] = val;
        return true;
      }
    }
    return false; // full
  }

  @pub
  @cold
  mutating func freeze() {
    frozen = true;
  }

  @pub
  @realtime
  func get_or(key: i32, fallback: f32) -> f32 {
    var idx: i32 = (key * 31) & MASK;
    if idx < 0 { idx = -idx & MASK; }
    for step: i32 in 0..<64 {
      let slot: i32 = (idx + step) & MASK;
      if used[slot] == 0 {
        return fallback;
      }
      if keys[slot] == key {
        return vals[slot];
      }
    }
    return fallback;
  }

  @pub
  @realtime
  func has(key: i32) -> bool {
    var idx: i32 = (key * 31) & MASK;
    if idx < 0 { idx = -idx & MASK; }
    for step: i32 in 0..<64 {
      let slot: i32 = (idx + step) & MASK;
      if used[slot] == 0 {
        return false;
      }
      if keys[slot] == key {
        return true;
      }
    }
    return false;
  }
}

@pub
@realtime
func fixed_map_init(m: inout FixedMapI32F32) {
  m.clear();
}
