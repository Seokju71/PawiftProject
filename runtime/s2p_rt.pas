unit s2p_rt;
{$mode objfpc}{$H+}
{$ASMMODE INTEL}
{$POINTERMATH ON}

interface

var
  rt_heap_blocks_live: Int64 = 0;
  rt_heap_bytes_live: Int64 = 0;
  rt_heap_allocs_total: Int64 = 0;
  rt_heap_frees_total: Int64 = 0;

threadvar
  rt_depth: LongInt;
  rt_alloc_count: Int64;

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
function rt_atomic_load_i32_ord(var target: LongInt; order: LongInt): LongInt;
procedure rt_atomic_store_i32_ord(var target: LongInt; val: LongInt; order: LongInt);
function rt_atomic_add_i32_ord(var target: LongInt; delta: LongInt; order: LongInt): LongInt;
function rt_atomic_cas_i32_ord(var target: LongInt; expected: LongInt; desired: LongInt; order: LongInt): Boolean;
function rt_atomic_exchange_i32(var target: LongInt; val: LongInt): LongInt;
procedure rt_atomic_fence(order: LongInt);
function rt_thread_spawn(entry: Pointer): QWord;
function rt_thread_join(handle: QWord): LongInt;
function rt_mutex_new: QWord;
procedure rt_mutex_lock(handle: QWord);
function rt_mutex_try_lock(handle: QWord): Boolean;
procedure rt_mutex_unlock(handle: QWord);
procedure rt_mutex_free(handle: QWord);
function rt_rwlock_new: QWord;
procedure rt_rwlock_read_lock(handle: QWord);
function rt_rwlock_try_read_lock(handle: QWord): Boolean;
procedure rt_rwlock_write_lock(handle: QWord);
function rt_rwlock_try_write_lock(handle: QWord): Boolean;
procedure rt_rwlock_unlock(handle: QWord);
procedure rt_rwlock_free(handle: QWord);
function rt_condvar_new: QWord;
procedure rt_condvar_wait(cond: QWord; mutex: QWord);
procedure rt_condvar_signal(cond: QWord);
procedure rt_condvar_broadcast(cond: QWord);
procedure rt_condvar_free(cond: QWord);
function rt_channel_new(capacity: LongInt): QWord;
function rt_channel_send(handle: QWord; val: LongInt): Boolean;
function rt_channel_try_send(handle: QWord; val: LongInt): Boolean;
function rt_channel_recv(handle: QWord; var out_val: LongInt): Boolean;
function rt_channel_try_recv(handle: QWord; var out_val: LongInt): Boolean;
procedure rt_channel_close(handle: QWord);
procedure rt_channel_free(handle: QWord);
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
function rt_fs_exists(const path: AnsiString): Boolean;
function rt_fs_create_dir(const path: AnsiString): LongInt;
function rt_fs_remove_file(const path: AnsiString): LongInt;
function rt_fs_remove_dir(const path: AnsiString): LongInt;
function rt_fs_rename(const old_path: AnsiString; const new_path: AnsiString): LongInt;
function rt_fs_current_dir(var out_path: AnsiString): LongInt;
function rt_fs_set_current_dir(const path: AnsiString): LongInt;
function rt_env_param_count: LongInt;
function rt_env_param_str(index: LongInt): AnsiString;
function rt_env_get(const name: AnsiString; var value: AnsiString): LongInt;
function rt_io_read_line(var line: AnsiString): LongInt;
function rt_io_read_all(var data: AnsiString): LongInt;
procedure rt_process_exit(code: LongInt);

implementation

uses cthreads;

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


function rt_atomic_load_i32_ord(var target: LongInt; order: LongInt): LongInt;
begin
  case order of
    1: begin
      System.ReadBarrier;
      Result := target;
    end;
    2: Result := target;
    3: begin
      System.ReadBarrier;
      Result := target;
    end;
    4: begin
      System.ReadBarrier;
      Result := System.InterlockedExchangeAdd(target, 0);
    end;
  else
    Result := target;
  end;
end;

procedure rt_atomic_store_i32_ord(var target: LongInt; val: LongInt; order: LongInt);
var
  dummy: LongInt;
begin
  case order of
    1: target := val;
    2: begin
      System.WriteBarrier;
      target := val;
    end;
    3: begin
      System.WriteBarrier;
      target := val;
    end;
    4: begin
      System.WriteBarrier;
      dummy := System.InterlockedExchange(target, val);
      if dummy = 0 then ;
    end;
  else
    target := val;
  end;
end;

function rt_atomic_add_i32_ord(var target: LongInt; delta: LongInt; order: LongInt): LongInt;
begin
  if order = 4 then System.WriteBarrier;
  Result := System.InterlockedExchangeAdd(target, delta);
end;

function rt_atomic_cas_i32_ord(var target: LongInt; expected: LongInt; desired: LongInt; order: LongInt): Boolean;
begin
  if order = 4 then System.WriteBarrier;
  Result := System.InterlockedCompareExchange(target, desired, expected) = expected;
end;

function rt_atomic_exchange_i32(var target: LongInt; val: LongInt): LongInt;
begin
  Result := System.InterlockedExchange(target, val);
end;

var
  rt_atomic_fence_sink: LongInt = 0;

procedure rt_atomic_fence(order: LongInt);
begin
  case order of
    1: System.ReadBarrier;
    2: System.WriteBarrier;
    3: begin
      System.ReadBarrier;
      System.WriteBarrier;
    end;
    4: begin
      System.WriteBarrier;
      System.InterlockedExchangeAdd(rt_atomic_fence_sink, 0);
    end;
  end;
end;

type
  TS2pThreadEntry = function(): LongInt;
  PS2pThreadRec = ^TS2pThreadRec;
  TS2pThreadRec = record
    ThreadId: TThreadID;
    Entry: TS2pThreadEntry;
    Code: LongInt;
  end;

function rt_thread_worker(p: Pointer): PtrInt;
var
  rec: PS2pThreadRec;
  fn: TS2pThreadEntry;
begin
  rec := PS2pThreadRec(p);
  fn := rec^.Entry;
  rec^.Code := fn();
  Result := 0;
end;

function rt_thread_spawn(entry: Pointer): QWord;
var
  rec: PS2pThreadRec;
begin
  if entry = nil then rt_trap;
  New(rec);
  rec^.Entry := TS2pThreadEntry(entry);
  rec^.Code := 0;
  rec^.ThreadId := BeginThread(@rt_thread_worker, Pointer(rec));
  Result := QWord(PtrUInt(rec));
end;

function rt_thread_join(handle: QWord): LongInt;
var
  rec: PS2pThreadRec;
begin
  if handle = 0 then rt_trap;
  rec := PS2pThreadRec(PtrUInt(handle));
  WaitForThreadTerminate(rec^.ThreadId, 0);
  Result := rec^.Code;
  Dispose(rec);
end;

type
  TRtSyncObj = record
    W: array[0..7] of QWord;
  end;
  PRtSyncObj = ^TRtSyncObj;

function rt_pthread_mutex_init(m: Pointer; attr: Pointer): LongInt; cdecl; external 'c' name 'pthread_mutex_init';
function rt_pthread_mutex_destroy(m: Pointer): LongInt; cdecl; external 'c' name 'pthread_mutex_destroy';
function rt_pthread_mutex_lock(m: Pointer): LongInt; cdecl; external 'c' name 'pthread_mutex_lock';
function rt_pthread_mutex_trylock(m: Pointer): LongInt; cdecl; external 'c' name 'pthread_mutex_trylock';
function rt_pthread_mutex_unlock(m: Pointer): LongInt; cdecl; external 'c' name 'pthread_mutex_unlock';
function rt_pthread_cond_init(c: Pointer; attr: Pointer): LongInt; cdecl; external 'c' name 'pthread_cond_init';
function rt_pthread_cond_destroy(c: Pointer): LongInt; cdecl; external 'c' name 'pthread_cond_destroy';
function rt_pthread_cond_wait(c: Pointer; m: Pointer): LongInt; cdecl; external 'c' name 'pthread_cond_wait';
function rt_pthread_cond_signal(c: Pointer): LongInt; cdecl; external 'c' name 'pthread_cond_signal';
function rt_pthread_cond_broadcast(c: Pointer): LongInt; cdecl; external 'c' name 'pthread_cond_broadcast';
function rt_pthread_rwlock_init(l: Pointer; attr: Pointer): LongInt; cdecl; external 'c' name 'pthread_rwlock_init';
function rt_pthread_rwlock_destroy(l: Pointer): LongInt; cdecl; external 'c' name 'pthread_rwlock_destroy';
function rt_pthread_rwlock_rdlock(l: Pointer): LongInt; cdecl; external 'c' name 'pthread_rwlock_rdlock';
function rt_pthread_rwlock_tryrdlock(l: Pointer): LongInt; cdecl; external 'c' name 'pthread_rwlock_tryrdlock';
function rt_pthread_rwlock_wrlock(l: Pointer): LongInt; cdecl; external 'c' name 'pthread_rwlock_wrlock';
function rt_pthread_rwlock_trywrlock(l: Pointer): LongInt; cdecl; external 'c' name 'pthread_rwlock_trywrlock';
function rt_pthread_rwlock_unlock(l: Pointer): LongInt; cdecl; external 'c' name 'pthread_rwlock_unlock';

function rt_sync_obj_new: PRtSyncObj;
begin
  New(Result);
  FillChar(Result^, SizeOf(TRtSyncObj), 0);
end;

function rt_sync_from_handle(handle: QWord): PRtSyncObj; inline;
begin
  if handle = 0 then rt_trap;
  Result := PRtSyncObj(PtrUInt(handle));
end;

function rt_mutex_new: QWord;
var
  p: PRtSyncObj;
begin
  p := rt_sync_obj_new();
  if rt_pthread_mutex_init(p, nil) <> 0 then rt_trap;
  Result := QWord(PtrUInt(p));
end;

procedure rt_mutex_lock(handle: QWord);
var
  p: PRtSyncObj;
begin
  p := rt_sync_from_handle(handle);
  if rt_pthread_mutex_lock(p) <> 0 then rt_trap;
end;

function rt_mutex_try_lock(handle: QWord): Boolean;
var
  p: PRtSyncObj;
begin
  p := rt_sync_from_handle(handle);
  Result := rt_pthread_mutex_trylock(p) = 0;
end;

procedure rt_mutex_unlock(handle: QWord);
var
  p: PRtSyncObj;
begin
  p := rt_sync_from_handle(handle);
  if rt_pthread_mutex_unlock(p) <> 0 then rt_trap;
end;

procedure rt_mutex_free(handle: QWord);
var
  p: PRtSyncObj;
begin
  if handle = 0 then Exit;
  p := PRtSyncObj(PtrUInt(handle));
  if rt_pthread_mutex_destroy(p) <> 0 then rt_trap;
  Dispose(p);
end;

function rt_rwlock_new: QWord;
var
  p: PRtSyncObj;
begin
  p := rt_sync_obj_new();
  if rt_pthread_rwlock_init(p, nil) <> 0 then rt_trap;
  Result := QWord(PtrUInt(p));
end;

procedure rt_rwlock_read_lock(handle: QWord);
var
  p: PRtSyncObj;
begin
  p := rt_sync_from_handle(handle);
  if rt_pthread_rwlock_rdlock(p) <> 0 then rt_trap;
end;

function rt_rwlock_try_read_lock(handle: QWord): Boolean;
var
  p: PRtSyncObj;
begin
  p := rt_sync_from_handle(handle);
  Result := rt_pthread_rwlock_tryrdlock(p) = 0;
end;

procedure rt_rwlock_write_lock(handle: QWord);
var
  p: PRtSyncObj;
begin
  p := rt_sync_from_handle(handle);
  if rt_pthread_rwlock_wrlock(p) <> 0 then rt_trap;
end;

function rt_rwlock_try_write_lock(handle: QWord): Boolean;
var
  p: PRtSyncObj;
begin
  p := rt_sync_from_handle(handle);
  Result := rt_pthread_rwlock_trywrlock(p) = 0;
end;

procedure rt_rwlock_unlock(handle: QWord);
var
  p: PRtSyncObj;
begin
  p := rt_sync_from_handle(handle);
  if rt_pthread_rwlock_unlock(p) <> 0 then rt_trap;
end;

procedure rt_rwlock_free(handle: QWord);
var
  p: PRtSyncObj;
begin
  if handle = 0 then Exit;
  p := PRtSyncObj(PtrUInt(handle));
  if rt_pthread_rwlock_destroy(p) <> 0 then rt_trap;
  Dispose(p);
end;

function rt_condvar_new: QWord;
var
  p: PRtSyncObj;
begin
  p := rt_sync_obj_new();
  if rt_pthread_cond_init(p, nil) <> 0 then rt_trap;
  Result := QWord(PtrUInt(p));
end;

procedure rt_condvar_wait(cond: QWord; mutex: QWord);
var
  c: PRtSyncObj;
  m: PRtSyncObj;
begin
  c := rt_sync_from_handle(cond);
  m := rt_sync_from_handle(mutex);
  if rt_pthread_cond_wait(c, m) <> 0 then rt_trap;
end;

procedure rt_condvar_signal(cond: QWord);
var
  c: PRtSyncObj;
begin
  c := rt_sync_from_handle(cond);
  if rt_pthread_cond_signal(c) <> 0 then rt_trap;
end;

procedure rt_condvar_broadcast(cond: QWord);
var
  c: PRtSyncObj;
begin
  c := rt_sync_from_handle(cond);
  if rt_pthread_cond_broadcast(c) <> 0 then rt_trap;
end;

procedure rt_condvar_free(cond: QWord);
var
  c: PRtSyncObj;
begin
  if cond = 0 then Exit;
  c := PRtSyncObj(PtrUInt(cond));
  if rt_pthread_cond_destroy(c) <> 0 then rt_trap;
  Dispose(c);
end;

type
  TS2pChannel = record
    Lock: TRtSyncObj;
    NotEmpty: TRtSyncObj;
    NotFull: TRtSyncObj;
    Buf: array of LongInt;
    Cap: LongInt;
    Head: LongInt;
    Tail: LongInt;
    Count: LongInt;
    Closed: Boolean;
  end;
  PS2pChannel = ^TS2pChannel;

function rt_channel_from_handle(handle: QWord): PS2pChannel; inline;
begin
  if handle = 0 then rt_trap;
  Result := PS2pChannel(PtrUInt(handle));
end;

function rt_channel_new(capacity: LongInt): QWord;
var
  ch: PS2pChannel;
begin
  if capacity <= 0 then Exit(0);
  New(ch);
  FillChar(ch^, SizeOf(TS2pChannel), 0);
  if rt_pthread_mutex_init(@ch^.Lock, nil) <> 0 then rt_trap;
  if rt_pthread_cond_init(@ch^.NotEmpty, nil) <> 0 then rt_trap;
  if rt_pthread_cond_init(@ch^.NotFull, nil) <> 0 then rt_trap;
  ch^.Cap := capacity;
  SetLength(ch^.Buf, capacity);
  Result := QWord(PtrUInt(ch));
end;

function rt_channel_send(handle: QWord; val: LongInt): Boolean;
var
  ch: PS2pChannel;
begin
  if handle = 0 then Exit(False);
  ch := PS2pChannel(PtrUInt(handle));
  if rt_pthread_mutex_lock(@ch^.Lock) <> 0 then rt_trap;
  while (ch^.Count = ch^.Cap) and not ch^.Closed do
    if rt_pthread_cond_wait(@ch^.NotFull, @ch^.Lock) <> 0 then rt_trap;
  if ch^.Closed then begin
    rt_pthread_mutex_unlock(@ch^.Lock);
    Exit(False);
  end;
  ch^.Buf[ch^.Tail] := val;
  ch^.Tail := (ch^.Tail + 1) mod ch^.Cap;
  Inc(ch^.Count);
  rt_pthread_cond_signal(@ch^.NotEmpty);
  rt_pthread_mutex_unlock(@ch^.Lock);
  Result := True;
end;

function rt_channel_try_send(handle: QWord; val: LongInt): Boolean;
var
  ch: PS2pChannel;
begin
  if handle = 0 then Exit(False);
  ch := PS2pChannel(PtrUInt(handle));
  if rt_pthread_mutex_lock(@ch^.Lock) <> 0 then rt_trap;
  if ch^.Closed or (ch^.Count = ch^.Cap) then begin
    rt_pthread_mutex_unlock(@ch^.Lock);
    Exit(False);
  end;
  ch^.Buf[ch^.Tail] := val;
  ch^.Tail := (ch^.Tail + 1) mod ch^.Cap;
  Inc(ch^.Count);
  rt_pthread_cond_signal(@ch^.NotEmpty);
  rt_pthread_mutex_unlock(@ch^.Lock);
  Result := True;
end;

function rt_channel_recv(handle: QWord; var out_val: LongInt): Boolean;
var
  ch: PS2pChannel;
begin
  if handle = 0 then Exit(False);
  ch := PS2pChannel(PtrUInt(handle));
  if rt_pthread_mutex_lock(@ch^.Lock) <> 0 then rt_trap;
  while (ch^.Count = 0) and not ch^.Closed do
    if rt_pthread_cond_wait(@ch^.NotEmpty, @ch^.Lock) <> 0 then rt_trap;
  if ch^.Count = 0 then begin
    rt_pthread_mutex_unlock(@ch^.Lock);
    Exit(False);
  end;
  out_val := ch^.Buf[ch^.Head];
  ch^.Head := (ch^.Head + 1) mod ch^.Cap;
  Dec(ch^.Count);
  rt_pthread_cond_signal(@ch^.NotFull);
  rt_pthread_mutex_unlock(@ch^.Lock);
  Result := True;
end;

function rt_channel_try_recv(handle: QWord; var out_val: LongInt): Boolean;
var
  ch: PS2pChannel;
begin
  if handle = 0 then Exit(False);
  ch := PS2pChannel(PtrUInt(handle));
  if rt_pthread_mutex_lock(@ch^.Lock) <> 0 then rt_trap;
  if ch^.Count = 0 then begin
    rt_pthread_mutex_unlock(@ch^.Lock);
    Exit(False);
  end;
  out_val := ch^.Buf[ch^.Head];
  ch^.Head := (ch^.Head + 1) mod ch^.Cap;
  Dec(ch^.Count);
  rt_pthread_cond_signal(@ch^.NotFull);
  rt_pthread_mutex_unlock(@ch^.Lock);
  Result := True;
end;

procedure rt_channel_close(handle: QWord);
var
  ch: PS2pChannel;
begin
  if handle = 0 then Exit;
  ch := PS2pChannel(PtrUInt(handle));
  if rt_pthread_mutex_lock(@ch^.Lock) <> 0 then rt_trap;
  ch^.Closed := True;
  rt_pthread_cond_broadcast(@ch^.NotEmpty);
  rt_pthread_cond_broadcast(@ch^.NotFull);
  rt_pthread_mutex_unlock(@ch^.Lock);
end;

procedure rt_channel_free(handle: QWord);
var
  ch: PS2pChannel;
begin
  if handle = 0 then Exit;
  ch := PS2pChannel(PtrUInt(handle));
  rt_pthread_cond_destroy(@ch^.NotEmpty);
  rt_pthread_cond_destroy(@ch^.NotFull);
  rt_pthread_mutex_destroy(@ch^.Lock);
  SetLength(ch^.Buf, 0);
  Dispose(ch);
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

type
  TS2pTimespec = record
    tv_sec: Int64;
    tv_nsec: Int64;
  end;
  PS2pTimespec = ^TS2pTimespec;

function c_clock_gettime(clk_id: LongInt; tp: PS2pTimespec): LongInt; cdecl; external 'c' name 'clock_gettime';
function c_nanosleep(req: PS2pTimespec; rem: PS2pTimespec): LongInt; cdecl; external 'c' name 'nanosleep';

function rt_monotonic_ms: QWord;
var
  ts: TS2pTimespec;
begin
  if c_clock_gettime(1, @ts) <> 0 then
    Result := 0
  else
    Result := QWord(ts.tv_sec) * 1000 + QWord(ts.tv_nsec) div 1000000;
end;

function rt_monotonic_us: QWord;
var
  ts: TS2pTimespec;
begin
  if c_clock_gettime(1, @ts) <> 0 then
    Result := 0
  else
    Result := QWord(ts.tv_sec) * 1000000 + QWord(ts.tv_nsec) div 1000;
end;

procedure rt_sleep_ms(ms: LongWord);
var
  req: TS2pTimespec;
begin
  req.tv_sec := Int64(ms) div 1000;
  req.tv_nsec := (Int64(ms) mod 1000) * 1000000;
  c_nanosleep(@req, nil);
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

function c_access(path: PAnsiChar; mode: LongInt): LongInt; cdecl; external 'c' name 'access';
function c_mkdir(path: PAnsiChar; mode: LongWord): LongInt; cdecl; external 'c' name 'mkdir';
function c_unlink(path: PAnsiChar): LongInt; cdecl; external 'c' name 'unlink';
function c_rmdir(path: PAnsiChar): LongInt; cdecl; external 'c' name 'rmdir';
function c_rename(old_path: PAnsiChar; new_path: PAnsiChar): LongInt; cdecl; external 'c' name 'rename';
function c_getcwd(buf: PAnsiChar; size: PtrUInt): PAnsiChar; cdecl; external 'c' name 'getcwd';
function c_chdir(path: PAnsiChar): LongInt; cdecl; external 'c' name 'chdir';
function c_getenv(name: PAnsiChar): PAnsiChar; cdecl; external 'c' name 'getenv';
function c_getchar: LongInt; cdecl; external 'c' name 'getchar';

function rt_fs_exists(const path: AnsiString): Boolean;
begin
  Result := c_access(PAnsiChar(path), 0) = 0;
end;

function rt_fs_create_dir(const path: AnsiString): LongInt;
begin
  if c_mkdir(PAnsiChar(path), 511) = 0 then
    Result := 0
  else
    Result := 1;
end;

function rt_fs_remove_file(const path: AnsiString): LongInt;
begin
  if c_unlink(PAnsiChar(path)) = 0 then
    Result := 0
  else
    Result := 1;
end;

function rt_fs_remove_dir(const path: AnsiString): LongInt;
begin
  if c_rmdir(PAnsiChar(path)) = 0 then
    Result := 0
  else
    Result := 1;
end;

function rt_fs_rename(const old_path: AnsiString; const new_path: AnsiString): LongInt;
begin
  if c_rename(PAnsiChar(old_path), PAnsiChar(new_path)) = 0 then
    Result := 0
  else
    Result := 1;
end;

function rt_fs_current_dir(var out_path: AnsiString): LongInt;
var
  buf: array[0..4095] of AnsiChar;
  p: PAnsiChar;
begin
  out_path := '';
  p := c_getcwd(@buf[0], SizeOf(buf));
  if p = nil then begin
    Result := 1;
    Exit;
  end;
  out_path := AnsiString(p);
  Result := 0;
end;

function rt_fs_set_current_dir(const path: AnsiString): LongInt;
begin
  if c_chdir(PAnsiChar(path)) = 0 then
    Result := 0
  else
    Result := 1;
end;

function rt_env_param_count: LongInt;
begin
  Result := ParamCount + 1;
end;

function rt_env_param_str(index: LongInt): AnsiString;
begin
  if (index < 0) or (index > ParamCount) then
    Result := ''
  else
    Result := ParamStr(index);
end;

function rt_env_get(const name: AnsiString; var value: AnsiString): LongInt;
var
  p: PAnsiChar;
begin
  value := '';
  p := c_getenv(PAnsiChar(name));
  if p = nil then begin
    Result := 0;
    Exit;
  end;
  value := AnsiString(p);
  Result := 1;
end;

function rt_io_read_line(var line: AnsiString): LongInt;
var
  ch: LongInt;
  len: PtrInt;
  got: Boolean;
begin
  line := '';
  len := 0;
  got := False;
  repeat
    ch := c_getchar;
    if ch < 0 then begin
      if not got then begin
        Result := 1;
        Exit;
      end;
      break;
    end;
    got := True;
    if ch = 10 then
      break;
    if ch <> 13 then begin
      SetLength(line, len + 1);
      line[len + 1] := AnsiChar(ch);
      Inc(len);
    end;
  until False;
  Result := 0;
end;

function rt_io_read_all(var data: AnsiString): LongInt;
var
  ch: LongInt;
  len: PtrInt;
  cap: PtrInt;
begin
  data := '';
  len := 0;
  cap := 0;
  repeat
    ch := c_getchar;
    if ch >= 0 then begin
      if len >= cap then begin
        if cap = 0 then
          cap := 4096
        else
          cap := cap * 2;
        SetLength(data, cap);
      end;
      Inc(len);
      data[len] := AnsiChar(ch);
    end;
  until ch < 0;
  SetLength(data, len);
  Result := 0;
end;

procedure rt_process_exit(code: LongInt);
begin
  Halt(code);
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
