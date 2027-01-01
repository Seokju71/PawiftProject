// Standard library: Track B (@cold) whole-file I/O.
// Functions return an i32 status code: 0 = ok, non-zero = IO_* error.
module fs;

@pas_uses("Classes");

@pub
const IO_OK: i32 = 0;
@pub
const IO_OPEN_FAILED: i32 = 1;
@pub
const IO_READ_FAILED: i32 = 2;
@pub
const IO_WRITE_FAILED: i32 = 3;

@pub
@cold
@pas_effect(exception, alloc)
func read_text(path: String, out: inout String) -> i32 {
  var status: i32 = 0;
  @pas {
    status := 0;
    try
      with TFileStream.Create(path, fmOpenRead) do
      try
        System.SetLength(out, Size);
        if Size > 0 then
          ReadBuffer(out[1], Size);
      finally
        Free;
      end;
    except
      status := 1;
    end;
  }
  if status == 1 { return IO_OPEN_FAILED; }
  return IO_OK;
}

@pub
@cold
@pas_effect(exception, alloc)
func write_text(path: String, text: String) -> i32 {
  var status: i32 = 0;
  var n: i32 = text.len;
  @pas {
    status := 0;
    try
      with TFileStream.Create(path, fmCreate) do
      try
        if n > 0 then
          WriteBuffer(text[1], n);
      finally
        Free;
      end;
    except
      status := 1;
    end;
  }
  if status != 0 { return IO_WRITE_FAILED; }
  return IO_OK;
}
