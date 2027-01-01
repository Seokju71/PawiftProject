// Standard library: @cold generic growable sequence Vec<T>
//
// Uses Pawift's dynamic array [T] as backing storage. Because [T] carries
// the Alloc effect, every operation is @cold (not callable from @realtime).
// Elements are stored by value; prefer <= 64B element types (numeric, bool,
// pointers, String, small structs).
module vec;

@pub
struct Vec<T> {
  data: [T];

  @pub
  @cold
  mutating func push(v: T) {
    data.push(v);
  }

  @pub
  @cold
  func len() -> i32 {
    return data.len;
  }

  @pub
  @cold
  func is_empty() -> bool {
    return data.len == 0;
  }

  // Caller must ensure 0 <= i < len().
  @pub
  @cold
  func get(i: i32) -> T {
    return data[i];
  }

  @pub
  @cold
  func get_or(i: i32, fallback: T) -> T {
    if i < 0 || i >= data.len {
      return fallback;
    }
    return data[i];
  }

  // Caller must ensure 0 <= i < len().
  @pub
  @cold
  mutating func set(i: i32, v: T) {
    data[i] = v;
  }

  @pub
  @cold
  mutating func clear() {
    data.clear();
  }

  @pub
  @cold
  mutating func pop_or(fallback: T) -> T {
    if data.len == 0 {
      return fallback;
    }
    let n: i32 = data.len;
    let last: T = data[n - 1];
    data.resize(n - 1);
    return last;
  }

  @pub
  @cold
  func contains(v: T) -> bool {
    for i: i32 in 0..<data.len {
      if data[i] == v {
        return true;
      }
    }
    return false;
  }

  @pub
  @cold
  func index_of(v: T) -> i32 {
    for i: i32 in 0..<data.len {
      if data[i] == v {
        return i;
      }
    }
    return -1;
  }

  @pub
  @cold
  func first_or(fallback: T) -> T {
    if data.len == 0 {
      return fallback;
    }
    return data[0];
  }

  @pub
  @cold
  func last_or(fallback: T) -> T {
    if data.len == 0 {
      return fallback;
    }
    return data[data.len - 1];
  }

  @pub
  @cold
  func clone() -> Vec<T> {
    return Vec<T>(data: data.clone());
  }

  // Insert before index i (0 <= i <= len()); out-of-range does nothing.
  @pub
  @cold
  mutating func insert(i: i32, v: T) {
    if i < 0 || i > data.len {
      return;
    }
    data.push(v);
    var j: i32 = data.len - 1;
    while j > i {
      data[j] = data[j - 1];
      j = j - 1;
    }
    data[i] = v;
  }

  // Remove index i and preserve order of remaining elements.
  @pub
  @cold
  mutating func remove(i: i32) -> bool {
    if i < 0 || i >= data.len {
      return false;
    }
    var j: i32 = i;
    while j + 1 < data.len {
      data[j] = data[j + 1];
      j = j + 1;
    }
    data.resize(data.len - 1);
    return true;
  }
}

// Construct an empty Vec<T>. Type argument must be explicit:
//   var v: Vec<i32> = vec.vec_new::<i32>();
@pub
@cold
func vec_new<T>() -> Vec<T> {
  var d: [T];
  return Vec<T>(data: d);
}
