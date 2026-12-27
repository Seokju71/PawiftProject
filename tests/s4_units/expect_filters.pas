unit filters;
{$mode objfpc}{$H+}
{$modeswitch advancedrecords}
{$BOOLEVAL OFF}

interface

uses s2p_rt;

type
  TOnePole = record
      y: Single;
      a: Single;
      function step(x: Single): Single;
    end;
  POnePole = ^TOnePole;

function TOnePole_init(y: Single; a: Single): TOnePole;
function makeOnePole(a: Single): TOnePole;
function label_: AnsiString;

implementation

function TOnePole_init(y: Single; a: Single): TOnePole; inline;
begin
  Result.y := y;
  Result.a := a;
end;

function TOnePole.step(x: Single): Single;
begin
  Self.y := Self.y + Self.a * (x - Self.y);
  Result := Self.y;
end;

function helper: Single;
begin
  Result := 0.0;
end;

function makeOnePole(a: Single): TOnePole;
begin
  Result := TOnePole_init(helper, a);
end;

function label_: AnsiString;
begin
  Result := 'f';
end;

end.
