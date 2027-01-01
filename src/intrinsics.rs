//! Built-in compiler intrinsics used by the standard library.
//!
//! An intrinsic is declared as a bodyless function marked with `@intrinsic`
//! and an `@effect(...)` contract. The emitter maps the intrinsic name directly
//! to Pascal expressions/runtime helpers instead of generating a function body.

pub const NAMES: &[&str] = &[
    "math_sqrt_f32",
    "math_sqrt_f64",
    "math_trunc_f32",
    "math_trunc_f64",
    "math_sin_f32",
    "math_sin_f64",
    "math_cos_f32",
    "math_cos_f64",
    "math_atan_f32",
    "math_exp_f32",
    "math_exp_f64",
    "math_ln_f32",
    "math_ln_f64",
    "str_copy",
    "str_pos",
    "str_val_i32",
    "str_val_f32",
    "str_from_u8_array",
    "rt_atomic_load_i32",
    "rt_atomic_store_i32",
    "rt_atomic_add_i32",
    "rt_atomic_cas_i32",
    "rt_atomic_load_ptr_i32",
    "rt_atomic_add_ptr_i32",
    "rt_monotonic_ms",
    "rt_monotonic_us",
    "rt_sleep_ms",
    "rt_fs_read_text",
    "rt_fs_write_text",
    "rt_heap_live_blocks",
    "rt_heap_live_bytes",
    "rt_heap_total_allocs",
    "rt_heap_total_frees",
];

pub fn is_known(name: &str) -> bool {
    NAMES.contains(&name)
}
