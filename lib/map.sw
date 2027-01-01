// Standard library: @cold generic insertion-ordered linear-scan map Map<K, V>
//
// Key comparison uses `==` on K, so K may be any equality-comparable type
// (numeric, bool, String, small structs). Lookup is O(n) linear scan; use
// lib/fixed_map.sw for @realtime hot-path O(1) lookup. All operations carry
// the Alloc effect via the backing [K]/[V] arrays and are @cold.
module map;

@pub
struct Map<K, V> {
  keys: [K];
  vals: [V];

  // Update the existing key, or append a new key/value pair.
  @pub
  @cold
  mutating func set(key: K, val: V) {
    for i: i32 in 0..<keys.len {
      if keys[i] == key {
        vals[i] = val;
        return;
      }
    }
    keys.push(key);
    vals.push(val);
  }

  @pub
  @cold
  func get_or(key: K, fallback: V) -> V {
    for i: i32 in 0..<keys.len {
      if keys[i] == key {
        return vals[i];
      }
    }
    return fallback;
  }

  @pub
  @cold
  func has(key: K) -> bool {
    for i: i32 in 0..<keys.len {
      if keys[i] == key {
        return true;
      }
    }
    return false;
  }

  @pub
  @cold
  func len() -> i32 {
    return keys.len;
  }

  @pub
  @cold
  func is_empty() -> bool {
    return keys.len == 0;
  }

  // Caller must ensure 0 <= i < len().
  @pub
  @cold
  func key_at(i: i32) -> K {
    return keys[i];
  }

  // Caller must ensure 0 <= i < len().
  @pub
  @cold
  func val_at(i: i32) -> V {
    return vals[i];
  }

  @pub
  @cold
  mutating func clear() {
    keys.clear();
    vals.clear();
  }

  // Remove key and preserve order of remaining entries.
  @pub
  @cold
  mutating func remove(key: K) -> bool {
    for i: i32 in 0..<keys.len {
      if keys[i] == key {
        var j: i32 = i;
        while j + 1 < keys.len {
          keys[j] = keys[j + 1];
          vals[j] = vals[j + 1];
          j = j + 1;
        }
        keys.resize(keys.len - 1);
        vals.resize(vals.len - 1);
        return true;
      }
    }
    return false;
  }

  @pub
  @cold
  func clone() -> Map<K, V> {
    return Map<K, V>(keys: keys.clone(), vals: vals.clone());
  }
}

// Construct an empty Map<K, V>. Type arguments must be explicit:
//   var m: Map<i32, String> = map.map_new::<i32, String>();
@pub
@cold
func map_new<K, V>() -> Map<K, V> {
  var ks: [K];
  var vs: [V];
  return Map<K, V>(keys: ks, vals: vs);
}
