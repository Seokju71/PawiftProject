// Standard library: Track B (@cold) standard input reading
module io;

@pub
enum ReadError {
  eof,
  read_failed,
}

@intrinsic("rt_io_read_line")
@effect(io, alloc, blocking, syscall)
@cold
func intrinsic_read_line(line: inout String) -> i32;

@intrinsic("rt_io_read_all")
@effect(io, alloc, blocking, syscall)
@cold
func intrinsic_read_all(data: inout String) -> i32;

@pub
@cold
func read_line() -> Result<String, ReadError> {
  var line: String = "";
  let status: i32 = intrinsic_read_line(&line);
  if status == 1 { return err(ReadError.eof); }
  if status != 0 { return err(ReadError.read_failed); }
  return ok(line);
}

@pub
@cold
func read_all() -> Result<String, ReadError> {
  var data: String = "";
  let status: i32 = intrinsic_read_all(&data);
  if status != 0 { return err(ReadError.read_failed); }
  return ok(data);
}
