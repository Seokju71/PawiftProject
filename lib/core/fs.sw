// Standard library: Track B (@cold) whole-file I/O
module fs;

@pub
enum IoError {
  open_failed,
  read_failed,
  write_failed,
}

@intrinsic("rt_fs_read_text")
@effect(io, exception, alloc, blocking, syscall)
@cold
func intrinsic_fs_read_text(path: String, data: inout String) -> i32;

@intrinsic("rt_fs_write_text")
@effect(io, exception, alloc, blocking, syscall)
@cold
func intrinsic_fs_write_text(path: String, text: String) -> i32;

@pub
@cold
func read_text(path: String) -> Result<String, IoError> {
  var status: i32 = 0;
  var out: String = "";
  status = intrinsic_fs_read_text(path, &out);
  if status == 1 { return err(IoError.open_failed); }
  if status == 2 { return err(IoError.read_failed); }
  return ok(out);
}

@pub
@cold
func write_text(path: String, text: String) -> Result<bool, IoError> {
  let n: i32 = text.len;
  let status: i32 = intrinsic_fs_write_text(path, text);
  if (n >= 0) && (status != 0) { return err(IoError.write_failed); }
  return ok(true);
}
