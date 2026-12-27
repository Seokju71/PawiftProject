program s2_dyn;
{$mode objfpc}{$H+}
{$modeswitch advancedrecords}
{$BOOLEVAL OFF}

uses s2p_rt;

type
  TA4f32 = array[0..3] of Single;

  TVTable_Processor = record
      gain: function(Data: Pointer): Single;
      bump: function(Data: Pointer): Single;
    end;
  PVTable_Processor = ^TVTable_Processor;
  TDynProcessor = record
      VTable: Pointer;
      Data: Pointer;
    end;

  TGain = record
      g: Single;
      function gain: Single;
      function bump: Single;
    end;
  PGain = ^TGain;

  TFixed = record
      v: Single;
      function gain: Single;
      function bump: Single;
    end;
  PFixed = ^TFixed;

const
  _c_a_0: TA4f32 = (1.0, 2.0, 3.0, 4.0);
  _c_b_0: TA4f32 = (1.0, 1.0, 1.0, 1.0);

function TGain_init(g: Single): TGain; inline;
begin
  Result.g := g;
end;

function TFixed_init(v: Single): TFixed; inline;
begin
  Result.v := v;
end;

function TGain.gain: Single;
begin
  Result := Self.g;
end;

function TGain.bump: Single;
begin
  Self.g := Self.g + 0.25;
  Result := Self.g;
end;

function TFixed.gain: Single;
begin
  Result := Self.v * 2.0;
end;

function TFixed.bump: Single;
begin
  Result := Self.v;
end;

function thunk_TGain_Processor_gain(Data: Pointer): Single;
var
  P: PGain;
begin
  P := PGain(Data);
  Result := P^.gain;
end;

function thunk_TGain_Processor_bump(Data: Pointer): Single;
var
  P: PGain;
begin
  P := PGain(Data);
  Result := P^.bump;
end;

function thunk_TFixed_Processor_gain(Data: Pointer): Single;
var
  P: PFixed;
begin
  P := PFixed(Data);
  Result := P^.gain;
end;

function thunk_TFixed_Processor_bump(Data: Pointer): Single;
var
  P: PFixed;
begin
  P := PFixed(Data);
  Result := P^.bump;
end;

const
  VTable_TGain_Processor: TVTable_Processor = (gain: @thunk_TGain_Processor_gain; bump: @thunk_TGain_Processor_bump);
  VTable_TFixed_Processor: TVTable_Processor = (gain: @thunk_TFixed_Processor_gain; bump: @thunk_TFixed_Processor_bump);

function TDynProcessor_make(VTable: Pointer; Data: Pointer): TDynProcessor; inline;
begin
  Result.VTable := VTable;
  Result.Data := Data;
end;

function sumGain(s: TDynProcessor): Single;
begin
  Result := PVTable_Processor(s.VTable)^.gain(s.Data);
end;

function sumStatic__gSGain(a: TGain): Single;
begin
  Result := a.gain;
end;

function dot__gf32(a: TA4f32; b: TA4f32): Single;
var
  acc: Single;
  i: LongInt;
begin
  acc := 0;
  for i := 0 to 3 do
  begin
    acc := acc + a[i] * b[i];
  end;
  Result := acc;
end;

function scale__f32(x: Single): Single;
begin
  Result := x * 2.0;
end;

function scale__f32_f32(x: Single; k: Single): Single;
begin
  Result := x * k;
end;

function main: LongInt;
var
  out: Single;
  g: TGain;
  f: TFixed;
  a: TA4f32;
  b: TA4f32;
  _t0: TDynProcessor;
  _t1: TDynProcessor;
begin
  out := 0.0;
  g := TGain_init(0.5);
  f := TFixed_init(0.25);
  _t0 := TDynProcessor_make(@VTable_TGain_Processor, @g);
  rt_enter;
  out := sumGain(_t0);
  rt_leave;
  if out <> 0.5 then
  begin
    Result := 1;
    Exit;
  end;
  _t1 := TDynProcessor_make(@VTable_TFixed_Processor, @f);
  rt_enter;
  out := sumGain(_t1);
  rt_leave;
  if out <> 0.5 then
  begin
    Result := 2;
    Exit;
  end;
  rt_enter;
  out := sumStatic__gSGain(g);
  rt_leave;
  if out <> 0.5 then
  begin
    Result := 3;
    Exit;
  end;
  a := _c_a_0;
  b := _c_b_0;
  rt_enter;
  out := dot__gf32(a, b);
  rt_leave;
  if out <> 10.0 then
  begin
    Result := 4;
    Exit;
  end;
  if scale__f32(3.0) <> 6.0 then
  begin
    Result := 5;
    Exit;
  end;
  if scale__f32_f32(3.0, 2.0) <> 6.0 then
  begin
    Result := 6;
    Exit;
  end;
  Result := 0;
end;

begin
  ExitCode := main();
  {$ifdef S2P_RT_GUARD}
  if rt_alloc_count <> 0 then ExitCode := 99;
  {$endif}
end.
