program fir;
{$mode objfpc}{$H+}
{$modeswitch advancedrecords}
{$BOOLEVAL OFF}

uses s2p_rt;

type
  TA4f32 = array[0..3] of Single;

const
  COEF: TA4f32 = (0.25, 0.25, 0.25, 0.25);
  _c_buf_0: TA4f32 = (0.0, 0.0, 0.0, 0.0);

var
  buf: TA4f32;
  pos: LongInt;

function push(x: Single): Single; inline;
var
  sum: Single;
  i: LongInt;
  j: LongInt;
  _t0: LongInt;
  _t1: LongInt;
  _t2: LongInt;
  _t3: LongInt;
begin
  buf[pos] := x;
  sum := 0.0;
  for i := 0 to 3 do
  begin
    _t0 := pos - i + 4;
    _t1 := 4;
    {$ifdef S2P_RT_GUARD}
    rt_guard_nonzero_i32(_t1);
    {$endif}
    j := _t0 mod _t1;
    sum := sum + buf[j] * COEF[i];
  end;
  _t2 := pos + 1;
  _t3 := 4;
  {$ifdef S2P_RT_GUARD}
  rt_guard_nonzero_i32(_t3);
  {$endif}
  pos := _t2 mod _t3;
  Result := sum;
end;

function addU8(a: Byte; b: Byte): Byte;
begin
  Result := Byte((LongWord(a) + LongWord(b)) and $FF);
end;

function main: LongInt;
var
  acc: Single;
  n: LongInt;
begin
  if addU8(200, 100) <> 44 then
  begin
    Result := 2;
    Exit;
  end;
  acc := 0.0;
  for n := 0 to 7 do
  begin
    acc := push(1.0);
  end;
  if (acc > 0.99) and (acc < 1.01) then
  begin
    Result := 0;
    Exit;
  end;
  Result := 1;
end;

begin
  buf := _c_buf_0;
  pos := 0;
  ExitCode := main();
  {$ifdef S2P_RT_GUARD}
  if rt_alloc_count <> 0 then ExitCode := 99;
  {$endif}
end.
