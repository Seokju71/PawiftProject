// Standard library: Cross-platform monotonic clock & sleep using @pas_uses
module time;

@pas_uses("unix:BaseUnix", "unix:Unix", "windows:Windows", "SysUtils");

@pub
@realtime
func monotonic_ms() -> u64 {
  var out: u64 = 0;
  @pas {
    out := QWord(SysUtils.GetTickCount64);
  }
  return out;
}

@pub
@realtime
func monotonic_us() -> u64 {
  var out: u64 = 0;
  @pas {
    {$ifdef unix}
    out := QWord(SysUtils.GetTickCount64) * 1000;
    {$else}
    out := QWord(SysUtils.GetTickCount64) * 1000;
    {$endif}
  }
  return out;
}

@pub
@cold
func sleep_ms(ms: u32) {
  @pas {
    SysUtils.Sleep(ms);
  }
}
