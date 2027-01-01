// Standard library: Track A (@realtime) zero-allocation fixed-capacity stack string
module fixed_str;

const ZERO64: [u8; 64] = [
  0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
  0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
  0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
  0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

@pub
struct FixedStr64 {
  data: [u8; 64];
  len: i32;

  @pub
  @realtime
  mutating func clear() {
    len = 0;
  }

  @pub
  @realtime
  mutating func push_byte(b: u8) -> bool {
    if len >= 64 {
      return false;
    }
    data[len] = b;
    len = len + 1;
    return true;
  }

  @pub
  @realtime
  mutating func push_bytes(src: Span<u8>) -> bool {
    if len + src.len > 64 {
      return false;
    }
    for i: i32 in 0..<src.len {
      data[len + i] = src[i];
    }
    len = len + src.len;
    return true;
  }

  @pub
  @realtime
  func equals(other: Span<u8>) -> bool {
    if len != other.len {
      return false;
    }
    for i: i32 in 0..<len {
      if data[i] != other[i] {
        return false;
      }
    }
    return true;
  }
}

@pub
@realtime
func fixed_str64_empty() -> FixedStr64 {
  return FixedStr64(data: ZERO64, len: 0);
}
