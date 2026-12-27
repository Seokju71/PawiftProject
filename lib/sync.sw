// Standard library: @realtime lock-free atomics and SPSC RingBufferF32
module sync;

@pub
@realtime
func atomic_load_i32(target: inout i32) -> i32 {
  var out: i32 = 0;
  @pas {
    System.ReadBarrier;
    out := System.InterlockedExchangeAdd(target, 0);
  }
  return out;
}

@pub
@realtime
func atomic_store_i32(target: inout i32, val: i32) {
  @pas {
    System.WriteBarrier;
    System.InterlockedExchange(target, val);
  }
}

@pub
@realtime
func atomic_add_i32(target: inout i32, delta: i32) -> i32 {
  var prev: i32 = 0;
  @pas {
    prev := System.InterlockedExchangeAdd(target, delta);
  }
  return prev;
}

@pub
@realtime
func atomic_cas_i32(target: inout i32, expected: i32, desired: i32) -> bool {
  var prev: i32 = 0;
  @pas {
    prev := System.InterlockedCompareExchange(target, desired, expected);
  }
  return prev == expected;
}

// 1024-slot lock-free SPSC audio sample ring buffer (mask = 1023)
// Thread ownership (debug guard): the first push() claims the producer
// thread, the first pop_or() claims the consumer thread; calls from any
// other thread trap via rt_trap(). Same-thread push+pop is allowed.
// reset() clears both claims and must only be called before publishing
// the buffer to another thread.
@pub
struct RingBufferF32 {
  data: [f32; 1024];
  head: i32;
  tail: i32;
  prod_owner: i32;
  cons_owner: i32;

  @pub
  @realtime
  mutating func reset() {
    atomic_store_i32(&head, 0);
    atomic_store_i32(&tail, 0);
    atomic_store_i32(&prod_owner, 0);
    atomic_store_i32(&cons_owner, 0);
  }

  @pub
  @realtime
  mutating func available() -> i32 {
    let h: i32 = atomic_load_i32(&head);
    let t: i32 = atomic_load_i32(&tail);
    return (h - t) & 1023;
  }

  @pub
  @realtime
  mutating func push(sample: f32) -> bool {
    let tid: i32 = thread_id() as i32;
    if atomic_load_i32(&prod_owner) == 0 {
      let _claimed_p: bool = atomic_cas_i32(&prod_owner, 0, tid);
    }
    if atomic_load_i32(&prod_owner) != tid { rt_trap(); }
    let h: i32 = atomic_load_i32(&head);
    let next_h: i32 = (h + 1) & 1023;
    let t: i32 = atomic_load_i32(&tail);
    if next_h == t {
      return false; // full
    }
    data[h] = sample;
    atomic_store_i32(&head, next_h);
    return true;
  }

  @pub
  @realtime
  mutating func pop_or(fallback: f32) -> f32 {
    let tid: i32 = thread_id() as i32;
    if atomic_load_i32(&cons_owner) == 0 {
      let _claimed_c: bool = atomic_cas_i32(&cons_owner, 0, tid);
    }
    if atomic_load_i32(&cons_owner) != tid { rt_trap(); }
    let t: i32 = atomic_load_i32(&tail);
    let h: i32 = atomic_load_i32(&head);
    if t == h {
      return fallback; // empty
    }
    let v: f32 = data[t];
    atomic_store_i32(&tail, (t + 1) & 1023);
    return v;
  }
}

@pub
@realtime
func ring_f32_init(rb: inout RingBufferF32) {
  rb.reset();
}
