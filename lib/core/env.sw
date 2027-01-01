// Standard library: Track B (@cold) command-line arguments and environment
module env;

@intrinsic("rt_env_param_count")
@effect(none)
@cold
func intrinsic_param_count() -> i32;

@intrinsic("rt_env_param_str")
@effect(alloc)
@cold
func intrinsic_param_str(index: i32) -> String;

@intrinsic("rt_env_get")
@effect(syscall)
@cold
func intrinsic_get(name: String, value: inout String) -> i32;

@pub
@cold
func arg_count() -> i32 {
  return intrinsic_param_count();
}

@pub
@cold
func arg(index: i32) -> String {
  return intrinsic_param_str(index);
}

@pub
@cold
func args() -> [String] {
  var out: [String];
  let n: i32 = arg_count();
  for i: i32 in 0..<n {
    out.push(arg(i));
  }
  return out;
}

@pub
@cold
func get(name: String) -> String? {
  var value: String = "";
  let found: i32 = intrinsic_get(name, &value);
  if found != 0 {
    return some(value);
  }
  return none;
}

@pub
@cold
func get_or(name: String, fallback: String) -> String {
  var value: String = "";
  let found: i32 = intrinsic_get(name, &value);
  if found != 0 {
    return value;
  }
  return fallback;
}
