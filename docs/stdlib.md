# 빌트인과 표준 라이브러리

> 역할: 빌트인 함수·메서드 표와 `/lib/` 표준 모듈 API를 정의
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [types](types.md), [memory-model](memory-model.md), [effects-ffi](effects-ffi.md)

## 1. 빌트인 함수·메서드

| 빌트인 | 시그니처 / 사용법 | `@realtime` | 비고 |
| :--- | :--- | :---: | :--- |
| `idiv(a, b)` | `(Int, Int) -> Int` | 예 | 정수 나눗셈(`div`); `/`는 부동소수점 전용 |
| `some(v)` / `none` | `T -> T?` / `T?` | 예 | 옵셔널 생성자 |
| `ok(v)` / `err(e)` | `T -> Result<T, E>` / `E -> Result<T, E>` | 예 | Result 생성자 |
| `min(a, b)` / `max(a, b)` | `<T: Numeric>(T, T) -> T` | 예 | 다형적 min/max |
| `clamp(x, lo, hi)` | `<T: Numeric>(T, T, T) -> T` | 예 | `x`를 `[lo, hi]`로 클램프 |
| `fma(a, b, c)` | `(f32, f32, f32) -> f32` (또는 `f64`) | 예 | AVX2 타깃 필요(아니면 `E0413`) |
| `bitcast<T>(x)` | 동일 크기 스칼라 비트 재해석 | 예 | 예: `bitcast<u32>(1.0f32)` |
| `copy(&dst, src)` | 겹침 안전 명시적 제자리 복사(`Move`) | 예 | `E0404`/`E0405`를 의도적으로 우회 |
| `null_ptr()` | `-> Ptr<T>` 또는 `MutPtr<T>` | 예 | 타입 있는 `nil` raw pointer |
| `span_from_raw(p, n)` | `(Ptr<T>\|MutPtr<T>, i32) -> Span<T>` | 예 | `unsafe` 필요(`E0437`) |
| `enable_ftz_daz()` | `() -> void` | 예 | x86_64 MXCSR `$8040` 설정(비-x86_64 no-op) |
| `Arena(buf)` / `.alloc<T>(n)` / `.reset()` / `.remaining()` / `.claim()` | 스크래치 범프 할당기 | 예 | 16B 정렬; 오버플로 `rt_trap`; `claim()`은 스레드 소유권 이전(가드 검사) |
| `thread_id()` | `() -> u64` | 예 | 호출 스레드를 식별하는 TLS-anchor 주소 |
| `rt_trap()` | `() -> void` | 예 | 즉시 `Halt(1)`(가드 검사용) |
| `arr.span()` / `da.span()` / `b"..."` | `-> Span<T>` / `Span<u8>` | 예 | 비소유 뷰 / 정적 ROM 바이트 |
| `print(...)` / `println(...)` | `String`, `bool`, 수치 인자(`Io`) | **아니오** | stdout `Write` / `WriteLn` 방출(`@realtime`에서 `E0301`) |
| `eprint(...)` / `eprintln(...)` | `String`, `bool`, 수치 인자(`Io`) | **아니오** | stderr `StdErr`로 `Write` / `WriteLn` 방출(`@realtime`에서 `E0301`) |
| `s.len` / `s.is_empty` / `s.bytes()` / `s.c_str()` | `String` 프로퍼티·브리지 | **아니오** | UTF-8 바이트 길이 / `Span<u8>` / `Ptr<u8>` |
| `da.push(v)` / `.resize(n)` / `.clear()` / `.clone()` | `@cold` `[T]` 메서드(`Alloc`) | **아니오** | `@realtime`에서 `E0301` |

### 1.1 문자열·바이트 브리지 요약

- 보간·멀티라인·Raw 리터럴 문법은 [syntax.md](syntax.md)를 참조한다.
- `s.bytes()`는 UTF-8 바이트 `Span<u8>`을 반환해 Track A로 0-복사 전달한다.
- `s.c_str()`는 C ABI용 `Ptr<u8>`을 반환한다.
- `b"..."`는 `@realtime`에서 힙 할당 없이 정적 바이트 슬라이스(`Span<u8>`)를 제공한다.
- `FixedStr64`는 64B 스택 버퍼다(아래 `fixed_str` 참조).

## 2. 표준 라이브러리 모듈 (`lib/core/`, `-I` 없이 자동 import)

표준 모듈은 `lib/core/`에, 서드파티 C 라이브러리 바인딩은 `lib/vendor/`에 둔다. 두 디렉터리는 모두 자동 import 검색 경로에 포함된다(검색 순서는 [cli-and-build.md](cli-and-build.md) 참조).

- **`import str;`** (`@cold`): `ParseError`, `trim`, `to_upper`, `to_lower`, `contains`, `starts_with`, `ends_with`, `replace`, `split(s, sep, &out)`, `parse_i32`, `parse_i64`, `parse_f32`, `from_i32`, `from_bool`, `join(const parts: [String], sep: String)`. 파싱 함수는 `Result<T, ParseError>`를 반환한다. 문자열 빌더 `StringBuilder`(`sb_new()`, `sb_from(s)`, `push_byte`, `push_bytes`, `push_str`, `push_i32`, `len`, `is_empty`, `clear`, `build() -> String`)를 포함하며, `[u8]` 백킹으로 `Alloc` effect를 가져 `@realtime`에서 호출하면 `E0301`이다.
- **`import test;`** (`@cold`): fail-fast 테스트 단언 모듈. `assert_true`, `assert_false`, `assert_eq_bool`, `assert_eq_i32`, `assert_ne_i32`, `assert_eq_f32`, `assert_near_f32(actual, expected, eps)`, `assert_eq_str`, `fail(message)`. 실패 시 진단을 출력하고 `rt_trap()`(종료 코드 1)으로 즉시 중단한다. `pawift test` 또는 `pawift run`에서 종료 코드로 성공/실패를 판정한다. `@realtime`에서 호출하면 `E0301`이다.
- **`import fixed_str;`** (`@realtime`): `FixedStr64`(64B 스택), `fixed_str64_empty()`, `.clear()`, `.push_byte(b)`, `.push_bytes(Span<u8>)`, `.equals(Span<u8>)`.
- **`import math;`** (`@realtime`, 외부 의존성 0):
  - 상수: `PI_F32`, `TAU_F32`, `HALF_PI_F32`, `LN2_F32`, `LN10_F32`, `PI_F64`, `TAU_F64`
  - 함수: `abs_*`, `sqrt_*`, `floor_*`, `ceil_*`, `round_*`, `trunc_*`, `sin_*`, `cos_*`, `tan_f32`, `atan_f32`, `atan2_f32`, `exp_*`, `ln_*`, `log10_f32`, `pow_*`, `tanh_f32`, `lerp_*`, `smoothstep_f32`, `db_to_linear_f32`, `linear_to_db_f32`, `midi_to_hz_f32`, `fast_tanh_f32`, `fast_sin_f32`
- **`import sync;`** (원자적 API는 `@realtime`, 블로킹 API는 `@cold`):
  - 원자적 연산: `atomic_load_i32`, `atomic_store_i32`, `atomic_add_i32`, `atomic_cas_i32`(기존 seq_cst 래퍼), `AtomicOrdering`(`relaxed`/`acquire`/`release`/`acq_rel`/`seq_cst`), 순서 지정 변형 `atomic_load_i32_ord`, `atomic_store_i32_ord`, `atomic_add_i32_ord`, `atomic_cas_i32_ord`, `atomic_exchange_i32`, `atomic_fence`.
  - 링버퍼: SPSC `RingBufferF32`(`ring_f32_init`), MPSC `MpscRingBufferF32`(`mpsc_ring_f32_init`, `mpsc_ring_f32_push`, `mpsc_ring_f32_pop_or`, `mpsc_ring_f32_available` 및 동명 메서드). 두 버퍼 모두 `@send @sync` 마커 struct다. `MpscRingBufferF32`는 1024슬롯 bounded queue로 다중 생산자와 단일 소비자를 지원하며 첫 소비자 호출이 소비자 스레드를 claim한다.
  - 기본 동기화/스레드/채널(`@cold`, `@opaque @send @sync` 핸들): `Mutex`(`mutex_new`, `lock`/`try_lock`/`unlock`/`free`), `RwLock`(`rwlock_new`, `read_lock`/`try_read_lock`/`write_lock`/`try_write_lock`/`unlock`/`free`), `Condvar`(`condvar_new`, `wait(m: inout Mutex)`/`signal`/`broadcast`/`free`), `ThreadHandle`(`thread_spawn(entry: func() -> i32)`, `join() -> i32`), `Channel`(`channel_new(capacity)`, `send`/`try_send`/`recv(out: inout i32)`/`try_recv`/`close`/`free`). 블로킹/락 메서드는 `lock`/`blocking`/`syscall` effect를 가지므로 `@realtime`에서 호출하면 `E0301`이다. 런타임은 `cthreads`와 pthread를 사용한다.
- **`import rand;`** (`@realtime`): xorshift64* `RngState` (`rng_seed`, `next_u64`, `next_f32`, `range_i32`).
- **`import time;`**: `monotonic_ms()`, `monotonic_us()` (`@realtime`), `sleep_ms(ms)` (`@cold`, `blocking`) via `@pas_uses`.
- **`import fixed_map;`**: 64슬롯 `FixedMapI32F32` (`fixed_map_init`, `@cold` `set`/`freeze`, `@realtime` O(1) `get_or`/`has`).
- **`import vec;`** (`@cold`): 제네릭 가변 시퀀스 `Vec<T>`와 생성 함수 `vec_new<T>()`. API: `push`, `len`, `is_empty`, `get`, `get_or`, `set`, `clear`, `pop_or`, `contains`, `index_of`, `first_or`, `last_or`, `clone`, `insert`, `remove`. 동적 배열 `[T]`를 백킹하므로 `Alloc` effect를 가지며 `@realtime`에서 호출하면 `E0301`이다. 여러 타입 인스턴스(`Vec<i32>`, `Vec<String>` 등)를 같은 프로그램/교차 유닛에서 모노모픽화해 사용할 수 있다. 생성 예: `var v: Vec<i32> = vec.vec_new::<i32>();`
- **`import map;`** (`@cold`): 제네릭 삽입 순서 보존 선형 스캔 맵 `Map<K, V>`와 생성 함수 `map_new<K, V>()`. API: `set`, `get_or`, `has`, `len`, `is_empty`, `key_at`, `val_at`, `clear`, `remove`, `clone`. 키 비교는 `K`의 `==`를 사용하며 조회는 O(n)이다(`@realtime` O(1) 조회는 `fixed_map` 사용). `vec`와 마찬가지로 여러 타입 인스턴스를 모노모픽화하며 `@realtime` 호출은 `E0301`이다. 생성 예: `var m: Map<i32, String> = map.map_new::<i32, String>();`
- **`import params;`** (`@cold` 파서 + `@realtime` 접근자): Parse, Don't Validate용 핵심 DSP 파라미터 타입. 모두 `@opaque`이라 정의 유닛 밖에서 필드 접근·리터럴 생성이 `E0442`로 금지된다.
  - `sample_rate(hz) -> Result<SampleRate, ParamError>`: `1..=768000` Hz. `SampleRate.hz()` (`@realtime @inline`)
  - `frame_count(frames) -> Result<FrameCount, ParamError>`: `1..=1048576` 프레임. `FrameCount.frames()` (`@realtime @inline`)
  - `cutoff_hz(hz, sr: SampleRate) -> Result<CutoffHz, ParamError>`: `0 < hz < sr/2`(Nyquist 미만, NaN/무한대 거부). `CutoffHz.hz()`, `.sample_rate_hz()`, `.normalized()` (`@realtime @inline`)
  - `ParamError`는 `invalid_sample_rate`/`invalid_frame_count`/`invalid_cutoff` 열거형이다. `@opaque struct Handle;` 같은 본문 없는 핸들 선언도 지원된다. 검증은 cold 경계에서 한 번 수행하고, `@realtime` DSP에는 검증된 값만 전달한다.
- **`import fs;`** (`@cold`): `read_text(path) -> Result<String, IoError>`, `write_text(path, text) -> Result<bool, IoError>`, `exists(path) -> bool`, `create_dir(path)`, `remove_file(path)`, `remove_dir(path)`, `rename(old_path, new_path)`, `current_dir() -> Result<String, IoError>`, `set_current_dir(path) -> Result<bool, IoError>`. 파일 변경 함수는 `Result<bool, IoError>`를 반환하고 `IoError`는 `open_failed`/`read_failed`/`write_failed`/`create_dir_failed`/`remove_failed`/`rename_failed`/`cwd_failed`/`chdir_failed` 열거형이다. 내부 I/O 호출은 `io, blocking, syscall` 계열 effect를 가진다.
- **`import env;`** (`@cold`): 프로세스 인자와 환경 변수. `arg_count() -> i32`(프로그램 이름 포함), `arg(index) -> String`(범위 밖은 빈 문자열), `args() -> [String]`, `get(name) -> String?`(없으면 `none`), `get_or(name, fallback) -> String`.
- **`import io;`** (`@cold`): 표준 입력. `ReadError`(`eof`/`read_failed`), `read_line() -> Result<String, ReadError>`(개행 제거, EOF에서 `eof`), `read_all() -> Result<String, ReadError>`(EOF까지 전체 읽기).
- **`import process;`** (`@cold`): `exit(code: i32)`로 프로세스 종료 코드를 지정해 즉시 종료한다.
- **`import heap;`** (`@cold`): 관리 힙 할당과 수동 참조 카운팅 포인터. 빌트인 `heap_alloc<T>() -> MutPtr<T>`(0으로 초기화된 원시 힙 메모리, `Alloc`)와 `heap_free<T>(p)`(`unsafe` 필수, `E0437`) 위에 제네릭 `Box<T>`(`box_new<T>(v)`, `get`, `set`, `is_null`, `free`), `Rc<T>`(`rc_new<T>(v)`, `get`, `strong_count`, `rc_retain`, `rc_release`), `Arc<T>`(`arc_new<T>(v)`, `get`, `strong_count`, `arc_retain`, `arc_release`, 원자적 카운트)를 제공한다. `Box`/`Rc`/`Arc`는 `@opaque`이라 외부에서 필드에 직접 접근할 수 없고, 해제된 포인터를 안전 메서드에 넘기면 디버그 가드 빌드에서 즉시 트랩된다. `heap_free<T>(p)`는 할당 해제 전에 `Finalize(p^)`로 `String` 등 관리형 필드의 참조를 정리한다(참조 카운트 해제는 여전히 명시적이며 자동 Drop은 없다). 디버그 가드 빌드는 이중 해제·해제 후 접근을 레지스트리와 `$DD` 포이즈닝으로 탐지한다. `heap_check_access<T>(p)`(`unsafe` 필수, `E0437`)로 수동 검사할 수 있고, `live_blocks()`/`live_bytes()`/`total_allocs()`/`total_frees()`(`i64`) 통계를 제공한다. `@realtime`에서 호출하면 `E0301`이다.

## 3. 벤더 바인딩 (`lib/vendor/`)

- **`import raylib;`** (`@cold`/Io, raylib 5.x C ABI): 게임·그래픽 라이브러리 raylib 래퍼. `@extern(name: ..., lib: "raylib", cc: cdecl)` + `@effect(io)`로 선언되어 생성 Pascal에 `{$linklib raylib}`가 들어가며, `@realtime`에서 호출하면 `E0301`이다. 시스템에 raylib 개발 라이브러리(`libraylib-dev` 등)가 설치되어 있어야 링크된다.
  - 타입(`@repr(C)` C 레이아웃 호환): `Vector2`, `Vector3`, `Vector4`, `Color`, `Rectangle`, `Camera2D`, `Camera3D`, `Texture2D`, `Image`
  - 상수: `FLAG_*`(윈도 플래그), `LOG_*`, `CAMERA_*`, `MOUSE_BUTTON_*`, `MOUSE_CURSOR_*`, `KEY_*`(문자/숫자/기능/방향/수정 키)
  - 윈도: `init_window`, `close_window`, `window_should_close`, `is_window_ready`, `is_window_fullscreen`, `is_window_resized`, `toggle_fullscreen`, `set_window_title`, `set_window_size`, `set_window_position`, `set_window_min_size`, `set_config_flags`, `set_exit_key`, `set_target_fps`, `get_fps`, `get_frame_time`, `get_time`, `get_screen_width`, `get_screen_height`, `set_trace_log_level`, `take_screenshot`, 모니터/윈도 위치·DPI 함수
  - 입력: `is_key_pressed/_repeat/_down/_released`, `get_char_pressed`, `is_mouse_button_pressed/_down/_released`, `get_mouse_position`, `get_mouse_delta`, `get_mouse_wheel_move`, `show_cursor`, `hide_cursor`, `set_mouse_cursor`
  - 그리기: `begin_drawing`/`end_drawing`, `clear_background`, `begin_mode_2d`/`end_mode_2d`, `begin_mode_3d`/`end_mode_3d`, `draw_pixel`, `draw_line(_v/_ex)`, `draw_circle(_v/_lines/_lines_v)`, `draw_rectangle(_v/_rec/_pro/_lines/_lines_ex/_rounded)`, `draw_triangle(_lines)`, `draw_poly`, 3D `draw_line_3d`/`draw_cube`/`draw_cube_wires`/`draw_sphere`/`draw_grid`, `draw_fps`, `draw_text`, `measure_text`, 텍스처 `load_texture`/`unload_texture`/`is_texture_valid`/`draw_texture(_v/_ex/_rec)`, 이미지 `load_image`/`unload_image`
  - 색·유틸: `color_to_int`, `color_normalize`, `fade`, `color_brightness`; `set_random_seed`, `get_random_value`; `check_collision_recs`, `check_collision_circles`, `check_collision_point_rec`
  - 순수 `@realtime` 도우미: `rgba(r, g, b, a)`와 `color_raywhite`, `color_red`, `color_blue` 등 raylib 팔레트 함수

```swift
import raylib;

func main() -> i32 {
  raylib.init_window(800, 450, "Pawift + raylib");
  raylib.set_target_fps(60);
  let bg: Color = raylib.color_raywhite();
  let fg: Color = raylib.color_darkgray();
  while !raylib.window_should_close() {
    raylib.begin_drawing();
    raylib.clear_background(bg);
    raylib.draw_text("Hello, Pawift!", 190, 200, 20, fg);
    raylib.draw_fps(10, 10);
    raylib.end_drawing();
  }
  raylib.close_window();
  return 0;
}
```

## 4. 수학·동시성 관련 참고

- `min(a, b)`, `max(a, b)`, `clamp(x, lo, hi)`는 `Numeric` 타입에서 사용 가능한 `@realtime` 빌트인이다.
- `enable_ftz_daz()`의 플랫폼·런타임 동작은 [runtime-constraints.md](runtime-constraints.md)를 참조한다.
- `Arena`, `Span`, `Ptr`의 수명·정렬·탈출 규칙은 [memory-model.md](memory-model.md)를 참조한다.
