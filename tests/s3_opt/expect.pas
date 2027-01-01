program s3_opt;
{$mode objfpc}{$H+}
{$modeswitch advancedrecords}
{$BOOLEVAL OFF}
{$linklib m}

uses s2p_rt;

type
  TA17f32 = array[0..16] of Single;

  TOpt_f32 = record
      present: Boolean;
      value: Single;
    end;

  TPair = record
      a: Single;
      b: Single;
    end;
  PPair = ^TPair;

  TBig = record
      v: TA17f32;
    end;
  PBig = ^TBig;

const
  ONES: TA17f32 = (1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0);

function fabsf(x: Single): Single; cdecl; external 'm' name 'fabsf';

function TOpt_f32_some(v: Single): TOpt_f32; inline;
begin
  Result := Default(TOpt_f32);
  Result.present := True;
  Result.value := v;
end;

function TOpt_f32_none: TOpt_f32; inline;
begin
  Result := Default(TOpt_f32);
  Result.present := False;
end;

function TPair_init(a: Single; b: Single): TPair; inline;
begin
  Result.a := a;
  Result.b := b;
end;

function TBig_init(const v: TA17f32): TBig; inline;
begin
  Result.v := v;
end;

function TPair_sum(const self: TPair): Single;
begin
  Result := self.a + self.b;
end;

procedure TPair_scale(var self: TPair; k: Single);
begin
  self.a := self.a * k;
  self.b := self.b * k;
end;

function bitcast_u32_f32(x: Single): LongWord; inline;
var
  r: LongWord absolute x;
begin
  Result := r;
end;

function bitcast_f32_u32(x: LongWord): Single; inline;
var
  r: Single absolute x;
begin
  Result := r;
end;

function safeDiv(num: Single; den: Single): TOpt_f32;
begin
  if den = 0.0 then
  begin
    Result := TOpt_f32_none;
    Exit;
  end;
  Result := TOpt_f32_some(num / den);
end;

function main: LongInt;
var
  p: TPair;
  o: TOpt_f32;
  q: TOpt_f32;
  b0: LongWord;
  x: TBig;
  y: TBig;
  _t0: TOpt_f32;
  _t1: Single;
begin
  p := TPair_init(1.0, 2.0);
  if TPair_sum(p) <> 3.0 then
  begin
    Result := 1;
    Exit;
  end;
  TPair_scale(p, 2.0);
  if TPair_sum(p) <> 6.0 then
  begin
    Result := 2;
    Exit;
  end;
  rt_enter;
  o := safeDiv(1.0, 0.0);
  rt_leave;
  if o.present then
  begin
    Result := 3;
    Exit;
  end;
  q := TOpt_f32_some(4.0);
  if not q.present then rt_trap;
  if q.value <> 4.0 then
  begin
    Result := 4;
    Exit;
  end;
  rt_enter;
  _t0 := safeDiv(6.0, 3.0);
  rt_leave;
  if _t0.present then _t1 := _t0.value else _t1 := 0.0;
  if _t1 <> 2.0 then
  begin
    Result := 5;
    Exit;
  end;
  if fabsf(-1.5) <> 1.5 then
  begin
    Result := 6;
    Exit;
  end;
  b0 := bitcast_u32_f32(1.0);
  if bitcast_f32_u32(b0) <> 1.0 then
  begin
    Result := 7;
    Exit;
  end;
  x := TBig_init(ONES);
  y := TBig_init(ONES);
  Move(x, y, SizeOf(y));
  if y.v[16] <> 1.0 then
  begin
    Result := 8;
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
