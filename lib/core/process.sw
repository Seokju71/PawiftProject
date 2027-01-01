// Standard library: Track B (@cold) process control
module process;

@intrinsic("rt_process_exit")
@effect(io, syscall)
@cold
func intrinsic_exit(code: i32);

@pub
@cold
func exit(code: i32) {
  intrinsic_exit(code);
}
