// Standard library: @realtime lock-free atomics, SPSC RingBufferF32, and MPSC MpscRingBufferF32
module sync;

@intrinsic("rt_atomic_load_i32")
@effect(none)
@realtime
func intrinsic_atomic_load_i32(target: inout i32) -> i32;

@intrinsic("rt_atomic_store_i32")
@effect(none)
@realtime
func intrinsic_atomic_store_i32(target: inout i32, val: i32);

@intrinsic("rt_atomic_add_i32")
@effect(none)
@realtime
func intrinsic_atomic_add_i32(target: inout i32, delta: i32) -> i32;

@intrinsic("rt_atomic_cas_i32")
@effect(none)
@realtime
func intrinsic_atomic_cas_i32(target: inout i32, expected: i32, desired: i32) -> bool;

@pub
@realtime
func atomic_load_i32(target: inout i32) -> i32 {
  return intrinsic_atomic_load_i32(&target);
}

@pub
@realtime
func atomic_store_i32(target: inout i32, val: i32) {
  intrinsic_atomic_store_i32(&target, val);
}

@pub
@realtime
func atomic_add_i32(target: inout i32, delta: i32) -> i32 {
  return intrinsic_atomic_add_i32(&target, delta);
}

@pub
@realtime
func atomic_cas_i32(target: inout i32, expected: i32, desired: i32) -> bool {
  return intrinsic_atomic_cas_i32(&target, expected, desired);
}

// 1024-slot lock-free SPSC audio sample ring buffer (mask = 1023)
// Thread ownership (debug guard): the first push() claims the producer
// thread, the first pop_or() claims the consumer thread; calls from any
// other thread trap via rt_trap(). Same-thread push+pop is allowed.
// reset() clears both claims and must only be called before publishing
// the buffer to another thread.
@pub
@send
@sync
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

// 1024-slot bounded lock-free MPSC audio sample ring buffer (single consumer,
// multiple producers), following the Vyukov bounded queue sequence algorithm.
// Producers may be any thread; the first pop_or() claims the single consumer
// thread and calls from other consumer threads trap via rt_trap(). Same-thread
// producer/consumer is allowed. reset() clears all state and must only be
// called before publishing the buffer to other threads.
@pub
@send
@sync
struct MpscRingBufferF32 {
  data: [f32; 1024];
  seq: [i32; 1024];
  enq: i32;
  deq: i32;
  cons_owner: i32;

  @pub
  @realtime
  mutating func reset() {
    for i: i32 in 0..<1024 {
      seq[i] = i;
    }
    atomic_store_i32(&enq, 0);
    atomic_store_i32(&deq, 0);
    atomic_store_i32(&cons_owner, 0);
  }

  @pub
  @realtime
  mutating func push(sample: f32) -> bool {
    var pos: i32 = atomic_load_i32(&enq);
    var won: bool = false;
    while !won {
      let cell: i32 = pos & 1023;
      let s: i32 = atomic_load_i32(&seq[cell]);
      let diff: i32 = s - pos;
      if diff == 0 {
        if atomic_cas_i32(&enq, pos, pos + 1) {
          won = true;
        } else {
          pos = atomic_load_i32(&enq);
        }
      } else if diff < 0 {
        return false; // full
      } else {
        pos = atomic_load_i32(&enq);
      }
    }
    let slot: i32 = pos & 1023;
    data[slot] = sample;
    atomic_store_i32(&seq[slot], pos + 1);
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
    var pos: i32 = atomic_load_i32(&deq);
    var won: bool = false;
    while !won {
      let cell: i32 = pos & 1023;
      let s: i32 = atomic_load_i32(&seq[cell]);
      let diff: i32 = s - (pos + 1);
      if diff == 0 {
        if atomic_cas_i32(&deq, pos, pos + 1) {
          won = true;
        } else {
          pos = atomic_load_i32(&deq);
        }
      } else if diff < 0 {
        return fallback; // empty
      } else {
        pos = atomic_load_i32(&deq);
      }
    }
    let slot: i32 = pos & 1023;
    let v: f32 = data[slot];
    atomic_store_i32(&seq[slot], pos + 1024);
    return v;
  }

  @pub
  @realtime
  mutating func available() -> i32 {
    let e: i32 = atomic_load_i32(&enq);
    let d: i32 = atomic_load_i32(&deq);
    return e - d;
  }
}

@pub
@realtime
func mpsc_ring_f32_init(rb: inout MpscRingBufferF32) {
  rb.reset();
}

@pub
@realtime
func mpsc_ring_f32_push(rb: inout MpscRingBufferF32, sample: f32) -> bool {
  return rb.push(sample);
}

@pub
@realtime
func mpsc_ring_f32_pop_or(rb: inout MpscRingBufferF32, fallback: f32) -> f32 {
  return rb.pop_or(fallback);
}

@pub
@realtime
func mpsc_ring_f32_available(rb: inout MpscRingBufferF32) -> i32 {
  return rb.available();
}
