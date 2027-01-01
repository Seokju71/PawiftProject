// Standard library: Track B (@cold) whole-file and directory I/O
module fs;

@pub
enum IoError {
  open_failed,
  read_failed,
  write_failed,
  create_dir_failed,
  remove_failed,
  rename_failed,
  cwd_failed,
  chdir_failed,
}

@intrinsic("rt_fs_read_text")
@effect(io, exception, alloc, blocking, syscall)
@cold
func intrinsic_fs_read_text(path: String, data: inout String) -> i32;

@intrinsic("rt_fs_write_text")
@effect(io, exception, alloc, blocking, syscall)
@cold
func intrinsic_fs_write_text(path: String, text: String) -> i32;

@intrinsic("rt_fs_exists")
@effect(io, blocking, syscall)
@cold
func intrinsic_fs_exists(path: String) -> bool;

@intrinsic("rt_fs_create_dir")
@effect(io, blocking, syscall)
@cold
func intrinsic_fs_create_dir(path: String) -> i32;

@intrinsic("rt_fs_remove_file")
@effect(io, blocking, syscall)
@cold
func intrinsic_fs_remove_file(path: String) -> i32;

@intrinsic("rt_fs_remove_dir")
@effect(io, blocking, syscall)
@cold
func intrinsic_fs_remove_dir(path: String) -> i32;

@intrinsic("rt_fs_rename")
@effect(io, blocking, syscall)
@cold
func intrinsic_fs_rename(old_path: String, new_path: String) -> i32;

@intrinsic("rt_fs_current_dir")
@effect(io, alloc, blocking, syscall)
@cold
func intrinsic_fs_current_dir(out_path: inout String) -> i32;

@intrinsic("rt_fs_set_current_dir")
@effect(io, blocking, syscall)
@cold
func intrinsic_fs_set_current_dir(path: String) -> i32;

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

@pub
@cold
func exists(path: String) -> bool {
  return intrinsic_fs_exists(path);
}

@pub
@cold
func create_dir(path: String) -> Result<bool, IoError> {
  let status: i32 = intrinsic_fs_create_dir(path);
  if status != 0 { return err(IoError.create_dir_failed); }
  return ok(true);
}

@pub
@cold
func remove_file(path: String) -> Result<bool, IoError> {
  let status: i32 = intrinsic_fs_remove_file(path);
  if status != 0 { return err(IoError.remove_failed); }
  return ok(true);
}

@pub
@cold
func remove_dir(path: String) -> Result<bool, IoError> {
  let status: i32 = intrinsic_fs_remove_dir(path);
  if status != 0 { return err(IoError.remove_failed); }
  return ok(true);
}

@pub
@cold
func rename(old_path: String, new_path: String) -> Result<bool, IoError> {
  let status: i32 = intrinsic_fs_rename(old_path, new_path);
  if status != 0 { return err(IoError.rename_failed); }
  return ok(true);
}

@pub
@cold
func current_dir() -> Result<String, IoError> {
  var out: String = "";
  let status: i32 = intrinsic_fs_current_dir(&out);
  if status != 0 { return err(IoError.cwd_failed); }
  return ok(out);
}

@pub
@cold
func set_current_dir(path: String) -> Result<bool, IoError> {
  let status: i32 = intrinsic_fs_set_current_dir(path);
  if status != 0 { return err(IoError.chdir_failed); }
  return ok(true);
}
