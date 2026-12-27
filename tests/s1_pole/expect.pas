program s1_pole;
{$mode objfpc}{$H+}
{$modeswitch advancedrecords}
{$BOOLEVAL OFF}

uses s2p_rt;

type
  TMode = (eModeBypass, eModeLowpass, eModeHold);

  TCommandKind = (eCommandSet, eCommandReset);
  TCommand = record
      case Kind: TCommandKind of
        eCommandSet: (Set_: Single);
        eCommandReset: ();
      end;

  TOnePole = record
      y: Single;
      a: Single;
      function step(x: Single): Single;
    end;
  POnePole = ^TOnePole;

function TOnePole_init(y: Single; a: Single): TOnePole; inline;
begin
  Result.y := y;
  Result.a := a;
end;

function TCommand_set(v: Single): TCommand; inline;
begin
  Result.Kind := eCommandSet;
  Result.Set_ := v;
end;

function TCommand_reset: TCommand; inline;
begin
  Result.Kind := eCommandReset;
end;

function TOnePole.step(x: Single): Single;
begin
  Self.y := Self.y + Self.a * (x - Self.y);
  Result := Self.y;
end;

function apply(cmd: TCommand; var s: TOnePole): Single;
begin
  case cmd.Kind of
    eCommandSet: begin
      s.a := cmd.Set_;
      Result := cmd.Set_;
      Exit;
    end;
    eCommandReset: begin
      s.a := 0.5;
      Result := 0.0;
      Exit;
    end;
  end;
  Result := Default(Single);
end;

function process(mode: TMode; var s: TOnePole; x: Single): Single;
begin
  case mode of
    eModeBypass: begin
      Result := x;
      Exit;
    end;
    eModeLowpass: begin
      Result := s.step(x);
      Exit;
    end;
    eModeHold: begin
      Result := s.y;
      Exit;
    end;
  end;
  Result := Default(Single);
end;

function tag: AnsiString;
begin
  Result := 'samples' + '=' + '4';
end;

function main: LongInt;
var
  s: TOnePole;
  acc: Single;
  i: LongInt;
begin
  s := TOnePole_init(0.0, 0.5);
  acc := 0.0;
  for i := 0 to 7 do
  begin
    rt_enter;
    acc := process(eModeLowpass, s, 1.0);
    rt_leave;
  end;
  if (acc < 0.99) or (acc > 1.01) then
  begin
    Result := 1;
    Exit;
  end;
  rt_enter;
  apply(TCommand_set(0.25), s);
  rt_leave;
  rt_enter;
  acc := process(eModeLowpass, s, 1.0);
  rt_leave;
  if (acc > 1.0) or (acc < 0.5) then
  begin
    Result := 2;
    Exit;
  end;
  if tag <> 'samples=4' then
  begin
    Result := 3;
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
