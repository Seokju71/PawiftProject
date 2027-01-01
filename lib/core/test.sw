// Standard library: Track B (@cold) fail-fast test assertions.
//
// Each assertion prints a diagnostic and traps (exit code 1) on failure,
// so test programs exit 0 only when every assertion holds. Intended for use
// with `pawift test` or `pawift run`; not callable from @realtime.
module test;

@pub
@cold
func fail(message: String) {
  println("FAIL: ", message);
  rt_trap();
}

@pub
@cold
func assert_true(cond: bool) {
  if !cond {
    println("assert_true failed");
    rt_trap();
  }
}

@pub
@cold
func assert_false(cond: bool) {
  if cond {
    println("assert_false failed");
    rt_trap();
  }
}

@pub
@cold
func assert_eq_bool(actual: bool, expected: bool) {
  if actual != expected {
    println("assert_eq_bool failed: actual=", actual, " expected=", expected);
    rt_trap();
  }
}

@pub
@cold
func assert_eq_i32(actual: i32, expected: i32) {
  if actual != expected {
    println("assert_eq_i32 failed: actual=", actual, " expected=", expected);
    rt_trap();
  }
}

@pub
@cold
func assert_ne_i32(actual: i32, unexpected: i32) {
  if actual == unexpected {
    println("assert_ne_i32 failed: both=", actual);
    rt_trap();
  }
}

@pub
@cold
func assert_eq_f32(actual: f32, expected: f32) {
  if actual != expected {
    println("assert_eq_f32 failed: actual=", actual, " expected=", expected);
    rt_trap();
  }
}

@pub
@cold
func assert_near_f32(actual: f32, expected: f32, eps: f32) {
  var diff: f32 = actual - expected;
  if diff < 0.0f32 {
    diff = -diff;
  }
  let ok_range: bool = diff <= eps;
  if !ok_range {
    println("assert_near_f32 failed: actual=", actual, " expected=", expected);
    rt_trap();
  }
}

@pub
@cold
func assert_eq_str(actual: String, expected: String) {
  if actual != expected {
    println("assert_eq_str failed: actual='", actual, "' expected='", expected, "'");
    rt_trap();
  }
}
