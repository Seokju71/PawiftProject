// Standard library: managed heap allocation and explicit reference-counted pointers.
//
// Raw heap memory is zeroed by heap_alloc<T>(). heap_free<T> finalizes managed
// fields (for example String) before releasing storage. Debug builds track live
// blocks and trap on double/invalid free; release builds omit those checks.
module heap;

@intrinsic("rt_atomic_load_ptr_i32")
@effect(none)
@cold
func intrinsic_atomic_load_ptr_i32(p: MutPtr<i32>) -> i32;

@intrinsic("rt_atomic_add_ptr_i32")
@effect(none)
@cold
func intrinsic_atomic_add_ptr_i32(p: MutPtr<i32>, delta: i32) -> i32;

@intrinsic("rt_heap_live_blocks")
@effect(none)
@cold
func intrinsic_heap_live_blocks() -> i64;

@intrinsic("rt_heap_live_bytes")
@effect(none)
@cold
func intrinsic_heap_live_bytes() -> i64;

@intrinsic("rt_heap_total_allocs")
@effect(none)
@cold
func intrinsic_heap_total_allocs() -> i64;

@intrinsic("rt_heap_total_frees")
@effect(none)
@cold
func intrinsic_heap_total_frees() -> i64;

@pub
@opaque
struct Box<T> {
  ptr: MutPtr<T>;

  @pub
  @cold
  func get() -> T {
    unsafe {
      heap_check_access<T>(ptr);
      return ptr.read();
    }
  }

  @pub
  @cold
  mutating func set(v: T) {
    unsafe {
      heap_check_access<T>(ptr);
      ptr.write(v);
    }
  }

  @pub
  @cold
  func is_null() -> bool {
    return ptr.is_null();
  }

  @pub
  @cold
  mutating func free() {
    if !ptr.is_null() {
      unsafe {
        heap_free<T>(ptr);
      }
      let np: MutPtr<T> = null_ptr();
      ptr = np;
    }
  }
}

@pub
@cold
func box_new<T>(v: T) -> Box<T> {
  let p: MutPtr<T> = heap_alloc<T>();
  if p.is_null() {
    rt_trap();
  }
  unsafe {
    p.write(v);
  }
  return Box<T>(ptr: p);
}

@pub
@opaque
struct Rc<T> {
  ptr: MutPtr<T>;
  count: MutPtr<i32>;

  @pub
  @cold
  func get() -> T {
    unsafe {
      heap_check_access<T>(ptr);
      return ptr.read();
    }
  }

  @pub
  @cold
  func strong_count() -> i32 {
    unsafe {
      heap_check_access<i32>(count);
      return count.read();
    }
  }
}

@pub
@cold
func rc_new<T>(v: T) -> Rc<T> {
  let p: MutPtr<T> = heap_alloc<T>();
  if p.is_null() {
    rt_trap();
  }
  let c: MutPtr<i32> = heap_alloc<i32>();
  if c.is_null() {
    unsafe {
      heap_free<T>(p);
    }
    rt_trap();
  }
  unsafe {
    p.write(v);
    c.write(1);
  }
  return Rc<T>(ptr: p, count: c);
}

@pub
@cold
func rc_retain<T>(r: Rc<T>) {
  unsafe {
    heap_check_access<i32>(r.count);
    let n: i32 = r.count.read();
    r.count.write(n + 1);
  }
}

@pub
@cold
func rc_release<T>(r: Rc<T>) {
  if r.count.is_null() {
    return;
  }
  unsafe {
    heap_check_access<i32>(r.count);
    let n: i32 = r.count.read() - 1;
    r.count.write(n);
    if n <= 0 {
      heap_free<T>(r.ptr);
      heap_free<i32>(r.count);
    }
  }
}

@pub
@opaque
struct Arc<T> {
  ptr: MutPtr<T>;
  count: MutPtr<i32>;

  @pub
  @cold
  func get() -> T {
    unsafe {
      heap_check_access<T>(ptr);
      return ptr.read();
    }
  }

  @pub
  @cold
  func strong_count() -> i32 {
    unsafe {
      heap_check_access<i32>(count);
      return intrinsic_atomic_load_ptr_i32(count);
    }
  }
}

@pub
@cold
func arc_new<T>(v: T) -> Arc<T> {
  let p: MutPtr<T> = heap_alloc<T>();
  if p.is_null() {
    rt_trap();
  }
  let c: MutPtr<i32> = heap_alloc<i32>();
  if c.is_null() {
    unsafe {
      heap_free<T>(p);
    }
    rt_trap();
  }
  unsafe {
    p.write(v);
    c.write(1);
  }
  return Arc<T>(ptr: p, count: c);
}

@pub
@cold
func arc_retain<T>(a: Arc<T>) {
  unsafe {
    heap_check_access<i32>(a.count);
    let _old: i32 = intrinsic_atomic_add_ptr_i32(a.count, 1);
  }
}

@pub
@cold
func arc_release<T>(a: Arc<T>) {
  if a.count.is_null() {
    return;
  }
  unsafe {
    heap_check_access<i32>(a.count);
    let old: i32 = intrinsic_atomic_add_ptr_i32(a.count, -1);
    if old == 1 {
      heap_free<T>(a.ptr);
      heap_free<i32>(a.count);
    }
  }
}

@pub
@cold
func live_blocks() -> i64 {
  return intrinsic_heap_live_blocks();
}

@pub
@cold
func live_bytes() -> i64 {
  return intrinsic_heap_live_bytes();
}

@pub
@cold
func total_allocs() -> i64 {
  return intrinsic_heap_total_allocs();
}

@pub
@cold
func total_frees() -> i64 {
  return intrinsic_heap_total_frees();
}
