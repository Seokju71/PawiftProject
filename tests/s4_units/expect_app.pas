program app;
{$mode objfpc}{$H+}
{$modeswitch advancedrecords}
{$BOOLEVAL OFF}

uses s2p_rt, filters;

function main: LongInt;
var
  s: TOnePole;
  acc: Single;
  i: LongInt;
begin
  s := makeOnePole(0.5);
  acc := 0.0;
  for i := 0 to 7 do
  begin
    rt_enter;
    acc := s.step(1.0);
    rt_leave;
  end;
  if (acc > 0.99) and (acc < 1.01) then
  begin
    Result := 0;
    Exit;
  end;
  Result := 1;
end;

begin
  ExitCode := main();
  {$ifdef S2P_RT_GUARD}
  if rt_alloc_count <> 0 then ExitCode := 99;
  {$endif}
end.
