// Standard library: Track B (@cold) whole-file I/O
module fs;

@pas_uses("Classes");

@pub
enum IoError {
  open_failed,
  read_failed,
  write_failed,
}

@pub
@cold
@pas_effect(exception, alloc)
func read_text(path: String) -> Result<String, IoError> {
  var status: i32 = 0;
  var out: String = "";
  @pas {
    status := 0;
    try
      with TFileStream.Create(path, fmOpenRead) do
      try
        System.SetLength(out, Size);
        if Size > 0 then
          try
            ReadBuffer(out[1], Size);
          except
            status := 2;
          end;
      finally
        Free;
      end;
    except
      status := 1;
    end;
  }
  if status == 1 { return err(IoError.open_failed); }
  if status == 2 { return err(IoError.read_failed); }
  return ok(out);
}

@pub
@cold
@pas_effect(exception, alloc)
func write_text(path: String, text: String) -> Result<bool, IoError> {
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
  if status != 0 { return err(IoError.write_failed); }
  return ok(true);
}
