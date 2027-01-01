// Standard library: atomics, SPSC/MPSC ring buffers, and blocking synchronization primitives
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

@intrinsic("rt_atomic_load_i32_ord")
@effect(none)
@realtime
func intrinsic_atomic_load_i32_ord(target: inout i32, order: i32) -> i32;

@intrinsic("rt_atomic_store_i32_ord")
@effect(none)
@realtime
func intrinsic_atomic_store_i32_ord(target: inout i32, val: i32, order: i32);

@intrinsic("rt_atomic_add_i32_ord")
@effect(none)
@realtime
func intrinsic_atomic_add_i32_ord(target: inout i32, delta: i32, order: i32) -> i32;

@intrinsic("rt_atomic_cas_i32_ord")
@effect(none)
@realtime
func intrinsic_atomic_cas_i32_ord(target: inout i32, expected: i32, desired: i32, order: i32) -> bool;

@intrinsic("rt_atomic_exchange_i32")
@effect(none)
@realtime
func intrinsic_atomic_exchange_i32(target: inout i32, val: i32) -> i32;

@intrinsic("rt_atomic_fence")
@effect(none)
@realtime
func intrinsic_atomic_fence(order: i32);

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

@pub
enum AtomicOrdering {
  relaxed,
  acquire,
  release,
  acq_rel,
  seq_cst,
}

@realtime
func atomic_order_code(order: AtomicOrdering) -> i32 {
  match order {
    AtomicOrdering.relaxed => { return 0; }
    AtomicOrdering.acquire => { return 1; }
    AtomicOrdering.release => { return 2; }
    AtomicOrdering.acq_rel => { return 3; }
    AtomicOrdering.seq_cst => { return 4; }
  }
}

@pub
@realtime
func atomic_load_i32_ord(target: inout i32, order: AtomicOrdering) -> i32 {
  return intrinsic_atomic_load_i32_ord(&target, atomic_order_code(order));
}

@pub
@realtime
func atomic_store_i32_ord(target: inout i32, val: i32, order: AtomicOrdering) {
  intrinsic_atomic_store_i32_ord(&target, val, atomic_order_code(order));
}

@pub
@realtime
func atomic_add_i32_ord(target: inout i32, delta: i32, order: AtomicOrdering) -> i32 {
  return intrinsic_atomic_add_i32_ord(&target, delta, atomic_order_code(order));
}

@pub
@realtime
func atomic_cas_i32_ord(target: inout i32, expected: i32, desired: i32, order: AtomicOrdering) -> bool {
  return intrinsic_atomic_cas_i32_ord(&target, expected, desired, atomic_order_code(order));
}

@pub
@realtime
func atomic_exchange_i32(target: inout i32, val: i32) -> i32 {
  return intrinsic_atomic_exchange_i32(&target, val);
}

@pub
@realtime
func atomic_fence(order: AtomicOrdering) {
  intrinsic_atomic_fence(atomic_order_code(order));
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

// Blocking synchronization primitives backed by the runtime (pthread mutex,
// rwlock, condvar) and a bounded blocking i32 channel. Handles are opaque.
// The runtime traps on use of a nil handle for lock operations; channel
// operations return false when the channel is nil, closed, or would block
// in a try_* call.

@intrinsic("rt_mutex_new")
@effect(none)
@cold
func intrinsic_mutex_new() -> u64;

@intrinsic("rt_mutex_lock")
@effect(none)
@cold
func intrinsic_mutex_lock(handle: u64);

@intrinsic("rt_mutex_try_lock")
@effect(none)
@cold
func intrinsic_mutex_try_lock(handle: u64) -> bool;

@intrinsic("rt_mutex_unlock")
@effect(none)
@cold
func intrinsic_mutex_unlock(handle: u64);

@intrinsic("rt_mutex_free")
@effect(none)
@cold
func intrinsic_mutex_free(handle: u64);

@intrinsic("rt_rwlock_new")
@effect(none)
@cold
func intrinsic_rwlock_new() -> u64;

@intrinsic("rt_rwlock_read_lock")
@effect(none)
@cold
func intrinsic_rwlock_read_lock(handle: u64);

@intrinsic("rt_rwlock_try_read_lock")
@effect(none)
@cold
func intrinsic_rwlock_try_read_lock(handle: u64) -> bool;

@intrinsic("rt_rwlock_write_lock")
@effect(none)
@cold
func intrinsic_rwlock_write_lock(handle: u64);

@intrinsic("rt_rwlock_try_write_lock")
@effect(none)
@cold
func intrinsic_rwlock_try_write_lock(handle: u64) -> bool;

@intrinsic("rt_rwlock_unlock")
@effect(none)
@cold
func intrinsic_rwlock_unlock(handle: u64);

@intrinsic("rt_rwlock_free")
@effect(none)
@cold
func intrinsic_rwlock_free(handle: u64);

@intrinsic("rt_condvar_new")
@effect(none)
@cold
func intrinsic_condvar_new() -> u64;

@intrinsic("rt_condvar_wait")
@effect(none)
@cold
func intrinsic_condvar_wait(cond: u64, mutex: u64);

@intrinsic("rt_condvar_signal")
@effect(none)
@cold
func intrinsic_condvar_signal(cond: u64);

@intrinsic("rt_condvar_broadcast")
@effect(none)
@cold
func intrinsic_condvar_broadcast(cond: u64);

@intrinsic("rt_condvar_free")
@effect(none)
@cold
func intrinsic_condvar_free(cond: u64);

@intrinsic("rt_thread_spawn")
@effect(alloc, syscall)
@cold
func intrinsic_thread_spawn(entry: func() -> i32) -> u64;

@intrinsic("rt_thread_join")
@effect(blocking, syscall)
@cold
func intrinsic_thread_join(handle: u64) -> i32;

@intrinsic("rt_channel_new")
@effect(alloc)
@cold
func intrinsic_channel_new(capacity: i32) -> u64;

@intrinsic("rt_channel_send")
@effect(lock, blocking)
@cold
func intrinsic_channel_send(handle: u64, val: i32) -> bool;

@intrinsic("rt_channel_try_send")
@effect(lock)
@cold
func intrinsic_channel_try_send(handle: u64, val: i32) -> bool;

@intrinsic("rt_channel_recv")
@effect(lock, blocking)
@cold
func intrinsic_channel_recv(handle: u64, out_val: inout i32) -> bool;

@intrinsic("rt_channel_try_recv")
@effect(lock)
@cold
func intrinsic_channel_try_recv(handle: u64, out_val: inout i32) -> bool;

@intrinsic("rt_channel_close")
@effect(lock)
@cold
func intrinsic_channel_close(handle: u64);

@intrinsic("rt_channel_free")
@effect(alloc)
@cold
func intrinsic_channel_free(handle: u64);

@pub
@opaque
@send
@sync
struct Mutex {
  handle: u64;

  @pub
  @cold
  @effect(lock, blocking)
  func lock() {
    intrinsic_mutex_lock(handle);
  }

  @pub
  @cold
  @effect(lock)
  func try_lock() -> bool {
    return intrinsic_mutex_try_lock(handle);
  }

  @pub
  @cold
  @effect(lock)
  func unlock() {
    intrinsic_mutex_unlock(handle);
  }

  @pub
  @cold
  @effect(alloc)
  mutating func free() {
    if handle != 0 {
      intrinsic_mutex_free(handle);
      handle = 0;
    }
  }
}

@pub
@cold
@effect(alloc)
func mutex_new() -> Mutex {
  return Mutex(handle: intrinsic_mutex_new());
}

@pub
@opaque
@send
@sync
struct RwLock {
  handle: u64;

  @pub
  @cold
  @effect(lock, blocking)
  func read_lock() {
    intrinsic_rwlock_read_lock(handle);
  }

  @pub
  @cold
  @effect(lock)
  func try_read_lock() -> bool {
    return intrinsic_rwlock_try_read_lock(handle);
  }

  @pub
  @cold
  @effect(lock, blocking)
  func write_lock() {
    intrinsic_rwlock_write_lock(handle);
  }

  @pub
  @cold
  @effect(lock)
  func try_write_lock() -> bool {
    return intrinsic_rwlock_try_write_lock(handle);
  }

  @pub
  @cold
  @effect(lock)
  func unlock() {
    intrinsic_rwlock_unlock(handle);
  }

  @pub
  @cold
  @effect(alloc)
  mutating func free() {
    if handle != 0 {
      intrinsic_rwlock_free(handle);
      handle = 0;
    }
  }
}

@pub
@cold
@effect(alloc)
func rwlock_new() -> RwLock {
  return RwLock(handle: intrinsic_rwlock_new());
}

@pub
@opaque
@send
@sync
struct Condvar {
  handle: u64;

  @pub
  @cold
  @effect(lock, blocking)
  func wait(m: inout Mutex) {
    intrinsic_condvar_wait(handle, m.handle);
  }

  @pub
  @cold
  @effect(lock)
  func signal() {
    intrinsic_condvar_signal(handle);
  }

  @pub
  @cold
  @effect(lock)
  func broadcast() {
    intrinsic_condvar_broadcast(handle);
  }

  @pub
  @cold
  @effect(alloc)
  mutating func free() {
    if handle != 0 {
      intrinsic_condvar_free(handle);
      handle = 0;
    }
  }
}

@pub
@cold
@effect(alloc)
func condvar_new() -> Condvar {
  return Condvar(handle: intrinsic_condvar_new());
}

@pub
@opaque
@send
@sync
struct ThreadHandle {
  handle: u64;

  @pub
  @cold
  @effect(blocking, syscall)
  mutating func join() -> i32 {
    let code: i32 = intrinsic_thread_join(handle);
    handle = 0;
    return code;
  }
}

@pub
@cold
@effect(alloc, syscall)
func thread_spawn(entry: func() -> i32) -> ThreadHandle {
  return ThreadHandle(handle: intrinsic_thread_spawn(entry));
}

@pub
@opaque
@send
@sync
struct Channel {
  handle: u64;

  @pub
  @cold
  @effect(lock, blocking)
  func send(v: i32) -> bool {
    return intrinsic_channel_send(handle, v);
  }

  @pub
  @cold
  @effect(lock)
  func try_send(v: i32) -> bool {
    return intrinsic_channel_try_send(handle, v);
  }

  @pub
  @cold
  @effect(lock, blocking)
  func recv(out: inout i32) -> bool {
    return intrinsic_channel_recv(handle, &out);
  }

  @pub
  @cold
  @effect(lock)
  func try_recv(out: inout i32) -> bool {
    return intrinsic_channel_try_recv(handle, &out);
  }

  @pub
  @cold
  @effect(lock)
  func close() {
    intrinsic_channel_close(handle);
  }

  @pub
  @cold
  @effect(alloc)
  mutating func free() {
    if handle != 0 {
      intrinsic_channel_free(handle);
      handle = 0;
    }
  }
}

@pub
@cold
@effect(alloc)
func channel_new(capacity: i32) -> Channel {
  return Channel(handle: intrinsic_channel_new(capacity));
}
