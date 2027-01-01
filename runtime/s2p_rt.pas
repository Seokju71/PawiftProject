unit s2p_rt;
{$mode objfpc}{$H+}
{$ASMMODE INTEL}
{$POINTERMATH ON}

interface

var
  rt_depth: LongInt = 0;
  rt_alloc_count: Int64 = 0;
  rt_heap_blocks_live: Int64 = 0;
  rt_heap_bytes_live: Int64 = 0;
  rt_heap_allocs_total: Int64 = 0;
  rt_heap_frees_total: Int64 = 0;

type
  Pi8 = ^ShortInt;
  Pi16 = ^SmallInt;
  Pi32 = ^LongInt;
  Pi64 = ^Int64;
  Pu8 = ^Byte;
  Pu16 = ^Word;
  Pu32 = ^LongWord;
  Pu64 = ^QWord;
  Pf32 = ^Single;
  Pf64 = ^Double;
  Pbool = ^Boolean;
  PString = ^AnsiString;
  PPtrInt = ^PtrInt;

  TSpan_i8 = record Ptr: Pi8; Len: LongInt; end;
  TSpan_i16 = record Ptr: Pi16; Len: LongInt; end;
  TSpan_i32 = record Ptr: Pi32; Len: LongInt; end;
  TSpan_i64 = record Ptr: Pi64; Len: LongInt; end;
  TSpan_u8 = record Ptr: Pu8; Len: LongInt; end;
  TSpan_u16 = record Ptr: Pu16; Len: LongInt; end;
  TSpan_u32 = record Ptr: Pu32; Len: LongInt; end;
  TSpan_u64 = record Ptr: Pu64; Len: LongInt; end;
  TSpan_f32 = record Ptr: Pf32; Len: LongInt; end;
  TSpan_f64 = record Ptr: Pf64; Len: LongInt; end;
  TSpan_bool = record Ptr: Pbool; Len: LongInt; end;

  TDynArr_i8 = array of ShortInt;
  TDynArr_i16 = array of SmallInt;
  TDynArr_i32 = array of LongInt;
  TDynArr_i64 = array of Int64;
  TDynArr_u8 = array of Byte;
  TDynArr_u16 = array of Word;
  TDynArr_u32 = array of LongWord;
  TDynArr_u64 = array of QWord;
  TDynArr_f32 = array of Single;
  TDynArr_f64 = array of Double;
  TDynArr_bool = array of Boolean;
  TDynArr_String = array of AnsiString;

  TS2pArena = record
      Base: PByte;
      Cap: PtrInt;
      Offset: PtrInt;
{$ifdef S2P_RT_GUARD}
      Owner: PtrUInt;
{$endif}
    end;

procedure rt_enter; inline;
procedure rt_leave; inline;
procedure rt_trap;
procedure rt_enable_ftz_daz;
function rt_thread_id: PtrUInt; inline;
function rt_arena_init(Base: Pointer; Cap: PtrInt): TS2pArena; inline;
function rt_arena_alloc(var a: TS2pArena; Bytes: PtrInt; Align: PtrInt): Pointer; inline;
procedure rt_arena_reset(var a: TS2pArena); inline;
procedure rt_arena_claim(var a: TS2pArena); inline;
procedure rt_guard_nonzero_i8(v: ShortInt);
procedure rt_guard_nonzero_i16(v: SmallInt);
procedure rt_guard_nonzero_i32(v: LongInt);
procedure rt_guard_nonzero_i64(v: Int64);
procedure rt_guard_nonzero_u8(v: Byte);
procedure rt_guard_nonzero_u16(v: Word);
procedure rt_guard_nonzero_u32(v: LongWord);
procedure rt_guard_nonzero_u64(v: QWord);
procedure rt_guard_shift_i8(v: ShortInt; w: LongInt);
procedure rt_guard_shift_i16(v: SmallInt; w: LongInt);
procedure rt_guard_shift_i32(v: LongInt; w: LongInt);
procedure rt_guard_shift_i64(v: Int64; w: LongInt);
procedure rt_guard_shift_u8(v: Byte; w: LongInt);
procedure rt_guard_shift_u16(v: Word; w: LongInt);
procedure rt_guard_shift_u32(v: LongWord; w: LongInt);
procedure rt_guard_shift_u64(v: QWord; w: LongInt);
procedure rt_guard_f2i_i8(x: Double);
procedure rt_guard_f2i_i16(x: Double);
procedure rt_guard_f2i_i32(x: Double);
procedure rt_guard_f2i_i64(x: Double);
procedure rt_guard_f2i_u8(x: Double);
procedure rt_guard_f2i_u16(x: Double);
procedure rt_guard_f2i_u32(x: Double);
procedure rt_guard_f2i_u64(x: Double);

function rt_atomic_load_i32(var target: LongInt): LongInt;
procedure rt_atomic_store_i32(var target: LongInt; val: LongInt);
function rt_atomic_add_i32(var target: LongInt; delta: LongInt): LongInt;
function rt_atomic_cas_i32(var target: LongInt; expected: LongInt; desired: LongInt): Boolean;
function rt_atomic_load_ptr_i32(p: Pointer): LongInt;
function rt_atomic_add_ptr_i32(p: Pointer; delta: LongInt): LongInt;
function rt_heap_alloc(bytes: PtrInt): Pointer;
procedure rt_heap_check_free(p: Pointer);
procedure rt_heap_free(p: Pointer);
procedure rt_heap_check_access(p: Pointer);
function rt_heap_live_blocks: Int64;
function rt_heap_live_bytes: Int64;
function rt_heap_total_allocs: Int64;
function rt_heap_total_frees: Int64;
function rt_monotonic_ms: QWord;
function rt_monotonic_us: QWord;
procedure rt_sleep_ms(ms: LongWord);
function rt_str_from_dyn_u8(const data: TDynArr_u8): AnsiString;
function rt_fs_read_text(const path: AnsiString; var data: AnsiString): LongInt;
function rt_fs_write_text(const path: AnsiString; const text: AnsiString): LongInt;

implementation

uses SysUtils;

procedure rt_enter; inline;
begin
  Inc(rt_depth);
end;

procedure rt_leave; inline;
begin
  if rt_depth > 0 then Dec(rt_depth);
end;

procedure rt_trap;
begin
  Halt(1);
end;

threadvar
  rt_tls_anchor: Byte;

function rt_thread_id: PtrUInt; inline;
begin
  Result := PtrUInt(@rt_tls_anchor);
end;

function rt_atomic_load_i32(var target: LongInt): LongInt;
begin
  System.ReadBarrier;
  Result := System.InterlockedExchangeAdd(target, 0);
end;

procedure rt_atomic_store_i32(var target: LongInt; val: LongInt);
var
  dummy: LongInt;
begin
  System.WriteBarrier;
  dummy := System.InterlockedExchange(target, val);
  if dummy = 0 then ; // keep compiler quiet about unused result
end;

function rt_atomic_add_i32(var target: LongInt; delta: LongInt): LongInt;
begin
  Result := System.InterlockedExchangeAdd(target, delta);
end;

function rt_atomic_cas_i32(var target: LongInt; expected: LongInt; desired: LongInt): Boolean;
begin
  Result := System.InterlockedCompareExchange(target, desired, expected) = expected;
end;

function rt_atomic_load_ptr_i32(p: Pointer): LongInt;
begin
  System.ReadBarrier;
  Result := System.InterlockedExchangeAdd(Pi32(p)^, 0);
end;

function rt_atomic_add_ptr_i32(p: Pointer; delta: LongInt): LongInt;
begin
  Result := System.InterlockedExchangeAdd(Pi32(p)^, delta);
end;

const
  RT_HEAP_HDR = 16;

{$ifdef S2P_RT_GUARD}
type
  TS2pHeapEntry = record
    Ptr: Pointer;
    Size: PtrInt;
    State: Byte;
  end;

var
  rt_heap_entries: array of TS2pHeapEntry;
  rt_heap_entry_len: PtrInt = 0;
  rt_heap_entry_cap: PtrInt = 0;

procedure rt_heap_entries_ensure;
begin
  if rt_heap_entry_len >= rt_heap_entry_cap then begin
    if rt_heap_entry_cap = 0 then rt_heap_entry_cap := 64
    else rt_heap_entry_cap := rt_heap_entry_cap * 2;
    SetLength(rt_heap_entries, rt_heap_entry_cap);
  end;
end;

function rt_heap_find(p: Pointer): PtrInt;
var
  i: PtrInt;
begin
  Result := -1;
  for i := rt_heap_entry_len - 1 downto 0 do
    if rt_heap_entries[i].Ptr = p then Exit(i);
end;

procedure rt_heap_track(p: Pointer; bytes: PtrInt);
var
  i: PtrInt;
begin
  i := rt_heap_find(p);
  if i >= 0 then begin
    rt_heap_entries[i].Size := bytes;
    rt_heap_entries[i].State := 0;
    Exit;
  end;
  rt_heap_entries_ensure;
  i := rt_heap_entry_len;
  Inc(rt_heap_entry_len);
  rt_heap_entries[i].Ptr := p;
  rt_heap_entries[i].Size := bytes;
  rt_heap_entries[i].State := 0;
end;
{$endif}

function rt_heap_alloc(bytes: PtrInt): Pointer;
var
  raw: Pointer;
begin
  if bytes <= 0 then bytes := 1;
  GetMem(raw, bytes + RT_HEAP_HDR);
  if raw = nil then Exit(nil);
  FillChar(PByte(raw)^, bytes + RT_HEAP_HDR, 0);
  PPtrInt(PByte(raw))^ := bytes;
  Result := Pointer(PByte(raw) + RT_HEAP_HDR);
  Inc(rt_heap_blocks_live);
  Inc(rt_heap_bytes_live, bytes);
  Inc(rt_heap_allocs_total);
  {$ifdef S2P_RT_GUARD}
  rt_heap_track(Result, bytes);
  {$endif}
end;

procedure rt_heap_check_free(p: Pointer);
{$ifdef S2P_RT_GUARD}
var
  idx: PtrInt;
{$endif}
begin
  if p = nil then Exit;
  {$ifdef S2P_RT_GUARD}
  idx := rt_heap_find(p);
  if idx < 0 then rt_trap;
  if rt_heap_entries[idx].State <> 0 then rt_trap;
  {$endif}
end;

procedure rt_heap_free(p: Pointer);
var
  sz: PtrInt;
  {$ifdef S2P_RT_GUARD}
  idx: PtrInt;
  {$endif}
begin
  if p = nil then Exit;
  {$ifdef S2P_RT_GUARD}
  idx := rt_heap_find(p);
  if idx < 0 then rt_trap;
  if rt_heap_entries[idx].State <> 0 then rt_trap;
  sz := rt_heap_entries[idx].Size;
  FillChar(PByte(p)^, sz, $DD);
  rt_heap_entries[idx].State := 1;
  {$else}
  sz := PPtrInt(PByte(p) - RT_HEAP_HDR)^;
  {$endif}
  if rt_heap_blocks_live > 0 then Dec(rt_heap_blocks_live);
  if rt_heap_bytes_live >= sz then Dec(rt_heap_bytes_live, sz)
  else rt_heap_bytes_live := 0;
  Inc(rt_heap_frees_total);
  FreeMem(PByte(p) - RT_HEAP_HDR);
end;

procedure rt_heap_check_access(p: Pointer);
{$ifdef S2P_RT_GUARD}
var
  idx: PtrInt;
{$endif}
begin
  {$ifdef S2P_RT_GUARD}
  if p = nil then rt_trap;
  idx := rt_heap_find(p);
  if idx >= 0 then begin
    if rt_heap_entries[idx].State <> 0 then rt_trap;
  end;
  {$endif}
end;

function rt_heap_live_blocks: Int64; inline;
begin
  Result := rt_heap_blocks_live;
end;

function rt_heap_live_bytes: Int64; inline;
begin
  Result := rt_heap_bytes_live;
end;

function rt_heap_total_allocs: Int64; inline;
begin
  Result := rt_heap_allocs_total;
end;

function rt_heap_total_frees: Int64; inline;
begin
  Result := rt_heap_frees_total;
end;

function rt_monotonic_ms: QWord;
begin
  Result := QWord(SysUtils.GetTickCount64);
end;

function rt_monotonic_us: QWord;
begin
  Result := QWord(SysUtils.GetTickCount64) * 1000;
end;

procedure rt_sleep_ms(ms: LongWord);
begin
  SysUtils.Sleep(ms);
end;

function rt_str_from_dyn_u8(const data: TDynArr_u8): AnsiString;
var
  n: LongInt;
begin
  n := Length(data);
  SetLength(Result, n);
  if n > 0 then
    System.Move(data[0], Result[1], n);
end;

function rt_fs_read_text(const path: AnsiString; var data: AnsiString): LongInt;
var
  f: File;
  size: Int64;
  n: LongInt;
begin
  data := '';
  Result := 0;
  size := 0;
  n := 0;
  {$I-}
  AssignFile(f, path);
  Reset(f, 1);
  if IOResult <> 0 then begin
    Result := 1;
    Exit;
  end;
  size := FileSize(f);
  if size < 0 then begin
    CloseFile(f);
    Result := 2;
    Exit;
  end;
  SetLength(data, size);
  if size > 0 then begin
    BlockRead(f, data[1], LongInt(size), n);
    if (IOResult <> 0) or (n <> LongInt(size)) then begin
      CloseFile(f);
      data := '';
      Result := 2;
      Exit;
    end;
  end;
  CloseFile(f);
  if IOResult <> 0 then
    Result := 2;
  {$I+}
end;

function rt_fs_write_text(const path: AnsiString; const text: AnsiString): LongInt;
var
  f: File;
  n: LongInt;
begin
  Result := 0;
  n := 0;
  {$I-}
  AssignFile(f, path);
  Rewrite(f, 1);
  if IOResult <> 0 then begin
    Result := 1;
    Exit;
  end;
  if Length(text) > 0 then begin
    BlockWrite(f, text[1], Length(text), n);
    if (IOResult <> 0) or (n <> Length(text)) then begin
      CloseFile(f);
      Result := 1;
      Exit;
    end;
  end;
  CloseFile(f);
  if IOResult <> 0 then
    Result := 1;
  {$I+}
end;

procedure rt_arena_check_owner(var a: TS2pArena); inline;
begin
{$ifdef S2P_RT_GUARD}
  if (a.Owner <> 0) and (a.Owner <> rt_thread_id()) then rt_trap;
{$else}
  System.Move(a, a, 0);
{$endif}
end;

procedure rt_arena_claim(var a: TS2pArena); inline;
begin
{$ifdef S2P_RT_GUARD}
  a.Owner := rt_thread_id();
{$else}
  System.Move(a, a, 0);
{$endif}
end;

procedure rt_enable_ftz_daz;
{$ifdef CPUX86_64}
var
  mxcsr: LongWord;
begin
  mxcsr := 0;
  asm
    stmxcsr mxcsr
    or dword ptr [mxcsr], $8040
    ldmxcsr mxcsr
  end;
end;
{$else}
begin
  // Non-x86_64 fallback (e.g., ARM64 FPCR FZ can be added here)
end;
{$endif}

function rt_arena_init(Base: Pointer; Cap: PtrInt): TS2pArena; inline;
begin
  Result.Base := PByte(Base);
  Result.Cap := Cap;
  Result.Offset := 0;
{$ifdef S2P_RT_GUARD}
  Result.Owner := rt_thread_id();
{$endif}
end;

function rt_arena_alloc(var a: TS2pArena; Bytes: PtrInt; Align: PtrInt): Pointer; inline;
var
  CurrAddr: PtrUInt;
  AlignedAddr: PtrUInt;
  NewOffset: PtrInt;
begin
  rt_arena_check_owner(a);
  CurrAddr := PtrUInt(a.Base + a.Offset);
  AlignedAddr := (CurrAddr + PtrUInt(Align - 1)) and not PtrUInt(Align - 1);
  NewOffset := PtrInt(AlignedAddr - PtrUInt(a.Base)) + Bytes;
  if (Bytes < 0) or (NewOffset > a.Cap) then rt_trap;
  Result := Pointer(AlignedAddr);
  a.Offset := NewOffset;
end;

procedure rt_arena_reset(var a: TS2pArena); inline;
begin
  rt_arena_check_owner(a);
  a.Offset := 0;
end;

procedure rt_guard_nonzero_i8(v: ShortInt);
begin if v = 0 then rt_trap; end;
procedure rt_guard_nonzero_i16(v: SmallInt);
begin if v = 0 then rt_trap; end;
procedure rt_guard_nonzero_i32(v: LongInt);
begin if v = 0 then rt_trap; end;
procedure rt_guard_nonzero_i64(v: Int64);
begin if v = 0 then rt_trap; end;
procedure rt_guard_nonzero_u8(v: Byte);
begin if v = 0 then rt_trap; end;
procedure rt_guard_nonzero_u16(v: Word);
begin if v = 0 then rt_trap; end;
procedure rt_guard_nonzero_u32(v: LongWord);
begin if v = 0 then rt_trap; end;
procedure rt_guard_nonzero_u64(v: QWord);
begin if v = 0 then rt_trap; end;

procedure rt_guard_shift_i8(v: ShortInt; w: LongInt);
begin if (v < 0) or (v >= w) then rt_trap; end;
procedure rt_guard_shift_i16(v: SmallInt; w: LongInt);
begin if (v < 0) or (v >= w) then rt_trap; end;
procedure rt_guard_shift_i32(v: LongInt; w: LongInt);
begin if (v < 0) or (v >= w) then rt_trap; end;
procedure rt_guard_shift_i64(v: Int64; w: LongInt);
begin if (v < 0) or (v >= w) then rt_trap; end;
procedure rt_guard_shift_u8(v: Byte; w: LongInt);
begin if v >= w then rt_trap; end;
procedure rt_guard_shift_u16(v: Word; w: LongInt);
begin if v >= w then rt_trap; end;
procedure rt_guard_shift_u32(v: LongWord; w: LongInt);
begin if v >= w then rt_trap; end;
procedure rt_guard_shift_u64(v: QWord; w: LongInt);
begin if not (v < QWord(w)) then rt_trap; end;

procedure rt_guard_f2i_i8(x: Double);
begin if (x <> x) or (x <= -129.0) or (x >= 128.0) then rt_trap; end;
procedure rt_guard_f2i_i16(x: Double);
begin if (x <> x) or (x <= -32769.0) or (x >= 32768.0) then rt_trap; end;
procedure rt_guard_f2i_i32(x: Double);
begin if (x <> x) or (x <= -2147483649.0) or (x >= 2147483648.0) then rt_trap; end;
procedure rt_guard_f2i_i64(x: Double);
begin if (x <> x) or (x < -9223372036854775808.0) or (x >= 9223372036854775808.0) then rt_trap; end;
procedure rt_guard_f2i_u8(x: Double);
begin if (x <> x) or (x <= -1.0) or (x >= 256.0) then rt_trap; end;
procedure rt_guard_f2i_u16(x: Double);
begin if (x <> x) or (x <= -1.0) or (x >= 65536.0) then rt_trap; end;
procedure rt_guard_f2i_u32(x: Double);
begin if (x <> x) or (x <= -1.0) or (x >= 4294967296.0) then rt_trap; end;
procedure rt_guard_f2i_u64(x: Double);
begin if (x <> x) or (x <= -1.0) or (x >= 18446744073709551616.0) then rt_trap; end;

{$ifdef S2P_RT_GUARD}
var
  rt_old_mm: TMemoryManager;
  rt_mm: TMemoryManager;

function rt_getmem(Size: PtrUInt): Pointer;
begin
  if rt_depth > 0 then Inc(rt_alloc_count);
  Result := rt_old_mm.GetMem(Size);
end;

function rt_freemem(P: Pointer): PtrUInt;
begin
  Result := rt_old_mm.FreeMem(P);
end;

function rt_allocmem(Size: PtrUInt): Pointer;
begin
  if rt_depth > 0 then Inc(rt_alloc_count);
  Result := rt_old_mm.AllocMem(Size);
end;

function rt_reallocmem(var P: Pointer; Size: PtrUInt): Pointer;
begin
  if rt_depth > 0 then Inc(rt_alloc_count);
  Result := rt_old_mm.ReAllocMem(P, Size);
end;

initialization
  GetMemoryManager(rt_old_mm);
  rt_mm := rt_old_mm;
  rt_mm.GetMem := @rt_getmem;
  rt_mm.FreeMem := @rt_freemem;
  rt_mm.AllocMem := @rt_allocmem;
  rt_mm.ReAllocMem := @rt_reallocmem;
  SetMemoryManager(rt_mm);
{$endif}

end.
