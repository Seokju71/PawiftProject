# Pawift 언어 매뉴얼 (v0.1.0)

Pawift는 **Swift 스타일의 간결한 문법**으로 작성해 **Free Pascal (`fpc >= 3.2.2`) 네이티브 바이너리**로 컴파일하는 정적 타입 시스템·실시간 DSP 언어입니다. 지원 플랫폼은 **Linux x86_64**와 **macOS Intel(x86_64)**입니다 (Apple Silicon 실측 FTZ/DAZ asm은 준비돼 있지 않습니다).

---

## 1. 핵심 철학: 투트랙(Two-Track) 설계

Pawift는 하나의 언어 안에서 두 영역의 요구를 명확히 분리합니다.

- **Track A — `@realtime` (오디오 콜백, 실시간 DSP, 게임 핫 경로)**
  - **할당 0 보장**: 힙 할당(`Alloc`), 문자열 연산(`StringOp`), 예외(`Exception`), I/O(`Io`)를 컴파일 타임(`E0301`)에 차단하고, 디버그 빌드에서는 `RealtimeGuard`가 런타임 할당 횟수(`rt_alloc_count`)를 이중 감시합니다.
  - **예측 가능한 메모리**: 64바이트 초과 값의 암묵 복사 금지(`E0404`/`E0405`), 비소유 슬라이스 `Span<T>`, O(1) 스크래치 `Arena`, `@align(16|32)` 정렬, `enable_ftz_daz()` denormal 차단, `@pas { ... }` 저수준 탈출구를 제공합니다.
- **Track B — 일반 / `@cold` (초기화, 로딩, 설정, 툴링)**
  - `String`, 동적 배열 `[T]`, `Result<T, E>`, `T?` + `??`, `let` 지연 초기화 등 작성 편의성을 우선합니다.
  - Track B에서 준비한 동적 배열 `[T]`는 `.span()`으로 0-복사 변환해 Track A(`@realtime`)로 안전하게 전달할 수 있습니다.

---

## 2. 설치 및 CLI 사용법

### 2.1 설치 (`pawift install`)
```bash
cargo build --release
./target/release/pawift install
```
기본으로 `~/.pawift/` 아래에 다음 구조로 설치되며 `~/.local/bin/pawift` 심볼릭 링크가 생성됩니다:
```text
~/.pawift/
  ├── bin/pawift
  ├── runtime/s2p_rt.pas
  └── lib/
```
옵션:
- `--prefix <dir>`: 설치 위치 지정
- `--no-symlink`: `~/.local/bin/pawift` 심볼릭 링크 생략

### 2.2 `runtime/` 및 `lib/` 탐색 우선순위
1. `PAWIFT_HOME` 환경변수 (`$PAWIFT_HOME/runtime`, `$PAWIFT_HOME/lib`)
2. 실행 중인 `pawift` 바이너리 기준 상대 경로 (`<exe>/../runtime`, `<exe>/../lib`)
3. 개발 저장소 폴백 (`CARGO_MANIFEST_DIR/runtime`, `CARGO_MANIFEST_DIR/lib`)

### 2.3 주요 CLI 명령
| 명령 | 설명 |
| :--- | :--- |
| `pawift init [name] [--lib]` | `pawift.toml`과 `src/main.sw`(또는 `src/lib.sw`) 프로젝트 생성 |
| `pawift run [file.sw] [-- args...]` | 디버그(`RealtimeGuard` 활성) 빌드 후 즉시 실행 |
| `pawift build [file.sw] [--release]` | 네이티브 바이너리 빌드 (`--emit-pas`로 `.pas`만 생성 가능) |
| `pawift check [file.sw] [-I <dir>]` | 타입 검사 및 `@realtime` effect 검사만 수행 |
| `pawift test [file.sw]` | `.sw` 테스트 파일들을 `RealtimeGuard`와 함께 실행 |
| `pawift fmt [--check] [path]` | 소스 포매팅 |
| `pawift clean [--all]` | `.pawift/` 빌드 부산물 삭제 |

> 단일 파일 빌드(`pawift build hello.sw`)는 실행 파일 `hello`를 소스 폴더에 바로 생성하고, 중간 산출물(`.pas`, `.o`, `.ppu`)은 같은 폴더의 `.pawift/` 안에 격리합니다.

---

## 3. 기본 문법

### 3.1 변수와 상수
```swift
const SR: f32 = 48000.0f32;   // 컴파일 타임 상수 (상수 폴딩만 허용)
let gain: f32 = 0.5f32;       // 불변 지역 변수
var acc: f32 = 0.0;           // 가변 지역 변수 (타입 애노테이션이 있으면 0.0 -> f32 추론)
```
- **세미콜론(`;`)**: 선언·대입·표현식 문장 끝에는 `;`을 붙이고, `{ ... }` 블록 뒤에는 붙이지 않습니다.
- **대소문자 충돌 금지**: Free Pascal 백엔드가 대소문자를 구분하지 않으므로, 같은 스코프에 `gain`과 `Gain`을 함께 선언하면 `E0401` 에러가 발생합니다.

### 3.2 스칼라 타입과 명시적 캐스팅
- 정수: `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`
- 부동소수점: `f32`, `f64`
- 논리/문자열: `bool` (`true`, `false`), `String` (`@cold` 전용)

암묵적 숫자 변환은 허용되지 않으며 항상 `as`로 명시합니다:
```swift
let n: i32 = 4;
let f: f32 = (n as f32) * 0.25f32;
```

### 3.3 제어문과 `let` 지연 초기화
논리 연산자는 `&&`, `||`, `!`를 사용합니다. `for`는 반개방(`..<`)과 폐구간(`...`) 범위를 지원합니다.
```swift
for i: i32 in 0..<8 {
  // 0, 1, 2, 3, 4, 5, 6, 7
}
for i: i32 in 1...4 {
  // 1, 2, 3, 4
}
```

`if`와 `match`는 문장 전용이며, 분기마다 값을 정해 불변 변수에 넣고 싶을 때는 **`let` 지연 초기화**를 사용합니다:
```swift
enum Mode { bypass, half, mute }

@realtime
func pickGain(m: Mode) -> f32 {
  let g: f32;
  match m {
    Mode.bypass => { g = 1.0f32; }
    Mode.half   => { g = 0.5f32; }
    Mode.mute   => { g = 0.0f32; }
  }
  return g;
}
```
모든 경로에서 초기화하지 않고 읽으면 `E0425`, 루프 안이나 이미 초기화된 경로에서 재대입하면 `E0411`로 차단됩니다.

---

## 4. 함수, 매개변수 전달, 순수 함수 포인터

### 4.1 매개변수 모드 (`const`, `inout`)
- 기본값: 값 전달 (64바이트 이하)
- `const x: Big`: 읽기 전용 참조 전달 (복사 0, 64바이트 초과 구조체·배열에 권장)
- `x: inout T`: 가변 참조 전달 (호출부에서 `&x` 명시 필수)

```swift
struct Big { data: [f32; 32]; } // 128 bytes (> 64B)

@realtime
func sumBig(const b: Big) -> f32 {
  var s: f32 = 0.0;
  for i: i32 in 0..<32 { s = s + b.data[i]; }
  return s;
}

@realtime
func scale(x: inout f32, k: f32) {
  x = x * k;
}
// 호출: scale(&val, 0.5f32);
```
> 64바이트를 초과하는 값을 의도적으로 복사해야 할 때는 `copy(&dst, src)`를 명시합니다.

### 4.2 순수 함수 포인터 `fn`과 `@realtime func(...)`
익명 함수 `fn(...)`은 외부 지역 변수를 캡처하지 않는 **8바이트 순수 함수 포인터**입니다. `@realtime` 함수 타입을 명시하면 실시간 안전성이 정적으로 보장됩니다.
```swift
@realtime
func apply(x: f32, op: @realtime func(f32) -> f32) -> f32 {
  return op(x);
}

// 호출:
let y: f32 = apply(2.0f32, fn(v: f32) -> f32 { return v * 3.0f32; });
```

---

## 5. 구조체, 열거형, 인터페이스, 제네릭

### 5.1 `struct`와 `mutating` 메서드
```swift
struct OnePole {
  a: f32;
  z1: f32;

  @realtime
  mutating func process(x: f32) -> f32 {
    z1 = z1 + a * (x - z1);
    return z1;
  }
}
```
- 메서드 본문에서는 구조체 필드에 `self.` 없이 직접 이름으로 접근합니다(`z1`, `a`).
- 필드를 수정하는 메서드는 반드시 `mutating`을 붙여야 하며, `var` 바인딩에서만 호출할 수 있습니다.
- `extension ConcreteType { ... }`으로 구체 타입에 메서드를 추가할 수 있습니다.

### 5.2 `enum` (단순 / 페이로드)
```swift
enum Shape {
  circle(f32),
  rect(f32, f32),
}

func area(s: Shape) -> f32 {
  match s {
    Shape.circle(let r) => { return 3.141592f32 * r * r; }
    Shape.rect(let w, let h) => { return w * h; }
  }
}
```

### 5.3 `interface`와 `dyn I`
인터페이스 메서드마다 `@realtime` 여부를 지정할 수 있습니다.
```swift
interface Processor {
  @realtime func gain() -> f32;
  @realtime mutating func bump() -> f32;
  func label() -> String;
}

struct Amp : Processor {
  g: f32;
  @realtime func gain() -> f32 { return g; }
  @realtime mutating func bump() -> f32 { g = g + 1.0f32; return g; }
  func label() -> String { return "amp"; }
}

@realtime
func runProc(p: dyn Processor) -> f32 {
  return p.bump(); // @realtime 메서드이므로 허용 (호출: runProc(&amp as dyn Processor))
}
```
- `dyn I`는 함수 매개변수 전용(16B 스택 fat pointer)이며, 구조체 필드나 반환 타입으로 탈출할 수 없습니다(`E0418`).

### 5.4 제네릭 (`<T: Constraint>`)
타입 제약으로 `Numeric`, `Float`, `Int`, 또는 사용자 `interface`를 사용할 수 있습니다.
```swift
@realtime
func lerp<T: Numeric>(a: T, b: T, t: T) -> T {
  return a + (b - a) * t;
}
```

**Const 제네릭 (`E0452`)**: `<const N: i32>`로 정수 파라미터를 선언할 수 있습니다. `struct`는 const 파라미터만 지원하며, 사용할 때 인자를 반드시 명시합니다. 메서드는 const 인수 튜플별로 모노마이즈되며 본문에서 `N`을 값/배열 길이로 쓸 수 있고 `mutating`·`@realtime`도 가능합니다 (메서드 자체의 제네릭 파라미터와 interface 구현은 `E0452`). 함수는 타입·const 파라미터를 섞을 수 있으며 const 인수는 호출 시 명시합니다:

```swift
struct Arr<const N: i32> { data: [f32; N]; }

func sumArr<const N: i32>(a: Arr<N>) -> f32 {
  var s: f32 = 0.0f32;
  for i: i32 in 0..<N { s = s + a.data[i]; }
  return s;
}
// 호출: sumArr::<4>(a)
```

---

## 6. 안전한 값 처리: `T?`와 `Result<T, E>`

### 6.1 옵셔널 `T?`
```swift
func safeDiv(a: f32, b: f32) -> f32? {
  if b == 0.0f32 { return none; }
  return some(a / b);
}

let v: f32 = safeDiv(10.0f32, 2.0f32) ?? 0.0f32;
```
- `match`로 `some(let x)` / `none`을 빠짐없이 처리하거나, `??`로 기본값을 지정하고, 확신할 때만 `opt!`로 언랩합니다(`none`이면 `rt_trap`).

### 6.2 `Result<T, E>`
`Result<T, E>`는 FPC variant record로 방출되어 `@realtime`에서도 복사·할당 없이 사용할 수 있습니다.
```swift
@realtime
func parseGain(x: f32) -> Result<f32, i32> {
  if x < 0.0f32 { return err(-1); }
  return ok(x);
}

match parseGain(0.8f32) {
  ok(let g)  => { /* g 사용 (64B 초과 타입도 0-복사 참조) */ }
  err(let e) => { /* 에러 처리 */ }
}
```

---

## 7. Track A: `@realtime` 실시간 DSP 프로그래밍

### 7.1 `Span<T>` (비소유 가변 길이 슬라이스)
- 16바이트 fat pointer(`Ptr`, `Len`), 힙 할당 0, `@realtime` 완전 허용.
- `let s: Span<f32>`는 읽기 전용, `var s: Span<f32>` / `inout Span<f32>`는 쓰기 가능.
- `arr.span()`, `sp[a..<b]`로 생성하며, 구조체 필드나 함수 반환으로 탈출할 수 없습니다(`E0418`).

```swift
@realtime
func gainBlock(buf: inout Span<f32>, g: f32) {
  for i: i32 in 0..<buf.len {
    buf[i] = clamp(buf[i] * g, -1.0f32, 1.0f32);
  }
}
```

**Span 수명 규칙 (`E0445`)**: `Span`이 살아있는 동안(마지막 사용 지점까지) 그 백킹 스토어를 뮤테이션하면 컴파일 에러입니다. 즉 `arr.span()`으로 만든 Span의 마지막 사용 전에 `arr.push(...)`/`resize(...)`/`clear(...)`를 호출하거나, `s.bytes()`/`s.c_str()`에서 얻은 뷰가 살아있는 동안 `s`를 재대입하거나, `arena.alloc`으로 얻은 Span이 살아있는 동안 `arena.reset()`을 호출하거나, 백킹 변수를 `&`로 `inout` 전달하면 `E0445`입니다. 마지막 사용 이후의 뮤테이션과, `defer` 안에서의 뮤테이션(블록 종료 시 실행되어 블록 내부 사용 이후에 일어남)은 허용됩니다. 루프 안에서 Span을 사용하면서 백킹을 뮤테이션하는 것도 다음 반복에서 dangling이 되므로 금지됩니다. 전역 백킹 스토어에 대해서는 이 검사가 호출 경계도 넘어갑니다: 어떤 함수가 (직접이든 다른 함수를 거쳐서든) 전역 스토어를 뮤테이션한다면, 그 전역 스토어의 Span이 살아있는 동안 그 함수를 호출하는 것도 `E0445`입니다 (`dyn`/함수 포인터 호출은 전역 뮤테이션 가능성이 있는 것으로 보수적으로 취급).

### 7.2 `Arena` (스크래치 범프 할당기)
`@cold`에서 미리 확보한 바이트 버퍼를 넘겨 `@realtime` 안에서 O(1) 임시 버퍼를 할당·일괄 해제합니다.
```swift
@align(16)
var g_scratch: [u8; 4096];

@realtime
func work(arena: inout Arena) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(64); // 16B+ 정렬 보장
  tmp[0] = 1.0f32;
  let r: f32 = tmp[0];
  arena.reset(); // O(1) 일괄 해제
  return r;
}
```

> **스레드 소유권 (디버그 가드)**: `Arena`는 디버그 빌드에서 생성한 스레드만 `alloc`/`reset`할 수 있습니다. 다른 스레드(예: 오디오 스레드)에서 쓰려면 그 스레드 진입점에서 `arena.claim()`으로 소유권을 넘기세요. 소유권 위반은 `rt_trap`으로 즉시 종료됩니다. `import sync;`의 `RingBufferF32`도 첫 `push`/`pop_or` 호출 스레드를 생산자/소비자로 고정하고, 다른 스레드에서 호출하면 trap합니다.

### 7.3 정렬, 수학 빌트인, Denormal 방지
- `@align(16)` / `@align(32)`: 구조체 및 전역 `var`의 메모리 정렬 보장.
- `min(a, b)`, `max(a, b)`, `clamp(x, lo, hi)`: `Numeric` 타입에서 사용 가능한 `@realtime` 빌트인.
- `enable_ftz_daz()`: 오디오 스레드 시작 시 호출하여 x86_64 MXCSR의 FTZ/DAZ 비트를 켜서 IIR 필터의 denormal CPU 스파이크를 원천 차단합니다.

### 7.4 `Ptr<T>` / `MutPtr<T>`, `unsafe`, `@pas { ... }`
```swift
@realtime
func writeFirst(buf: inout Span<f32>, v: f32) {
  var p: MutPtr<f32> = buf.ptr();
  if !p.is_null() {
    unsafe { p.write(v); }
  }
}

@realtime
func rawAdd(a: f32, b: f32) -> f32 {
  var out: f32 = 0.0;
  @pas {
    out := a + b;
  }
  return out;
}
```
`@pas { ... }`는 자동으로 `unsafe` 경계로 취급되며, `@realtime` 함수 안에서는 디버그 `RealtimeGuard`가 런타임 할당 0을 검증합니다. 추가로 `@realtime` 안의 `@pas` 블록은 정적으로 토큰 스캔되어 `GetMem`/`AllocMem` 등 할당, `Sleep`/락, `WriteLn` 같은 I/O 토큰이 있으면 `E0450`으로 거부됩니다. `@pas` 블록의 효과를 `@pas_effect(io)`처럼 선언하면 호출자의 `@realtime` 검사가 그 효과를 반영합니다.

---

## 8. Track B: `@cold` 동적 배열과 C ABI

### 8.1 문자열 (Track B 보간·멀티라인·Raw·`/lib/str` & Track A `b"..."`·`FixedStr64`)
- **문자열 보간 (`@cold`)**: Swift 스타일 `"\(expr)"` 및 포맷 지정자(`:.Nf`, `:0Nd`, `:x`, `:X`) 지원.
  ```swift
  let msg: String = "\(name): n=\(count:04d), g=\(gain:.2f), hex=\(255:x)";
  println(msg); // print / println은 @cold (Io effect)
  ```
- **멀티라인 / Raw 리터럴**: `"""..."""` (닫는 `"""` 들여쓰기 자동 제거), `#"C:\path "hi""#` (이스케이프 무시).
- **코어 프로퍼티·브리지**: `s.len`, `s.is_empty`, `s.bytes() -> Span<u8>` (Track A 0-복사 전달), `s.c_str() -> Ptr<u8>` (C ABI).
- **표준 모듈**:
  - `import str;`: `trim`, `to_upper`, `to_lower`, `contains`, `starts_with`, `ends_with`, `replace`, `split(s, sep, &out)`, `parse_i32`, `parse_f32` (`Result<T, ParseError>`).
  - `import fixed_str;` + `b"..."`: `@realtime`에서 힙 할당 0으로 정적 바이트 슬라이스(`b"gain"` → `Span<u8>`)와 스택 버퍼 `FixedStr64`를 사용합니다.

### 8.2 동적 배열 `[T]`
`[T]`는 힙을 사용하므로 `@cold`/일반 함수에서만 사용할 수 있습니다. FPC `array of T`의 암묵적 참조 공유(알리어싱)를 막기 위해 대입·값 전달이 금지되며, 복사는 `.clone()`, 실시간 전달은 `.span()`을 사용합니다.
```swift
func loadAndProcess() -> f32 {
  var buf: [f32];
  buf.push(0.25f32);
  buf.push(0.75f32);

  var copyBuf: [f32] = buf.clone(); // 독립 복사
  var view: Span<f32> = copyBuf.span();
  gainBlock(&view, 2.0f32);         // Track A(@realtime) 호출
  buf.clear();
  return view[0] + view[1];
}
```

### 8.2 C ABI (`@extern`, `@export`)
```swift
@extern("C", effects: "none")
func sinf(x: f32) -> f32;

@export("C", name: "pawift_gain", effects: "none")
@realtime
func pawiftGain(x: f32, g: f32) -> f32 {
  return x * g;
}
```

---

## 9. 다중 모듈 구성

파일명(`filters.sw`)과 모듈 선언(`module filters;`)은 일치해야 합니다. 외부에 공개할 선언에만 `@pub`을 붙입니다.

```swift
// filters.sw
module filters;

@pub
@realtime
func onePole(x: f32, z1: f32, a: f32) -> f32 {
  return z1 + a * (x - z1);
}
```
```swift
// app.sw
module app;
import filters;

func main() -> i32 {
  let y: f32 = filters.onePole(1.0f32, 0.0f32, 0.5f32);
  if y == 0.5f32 { return 0; }
  return 1;
}
```
`import` 탐색 순서: (1) 진입 파일과 같은 폴더 → (2) `-I <dir>` → (3) 설치된 `lib/` 폴더.

---

## 10. 자주 만나는 컴파일 에러 해결법

- **`E0301` (`@realtime` 위반)**: `@realtime` 함수 안에서 `String`, `[T].push`/`.clone`, 또는 `@realtime`이 없는 함수/`dyn I` 메서드/함수 포인터를 호출했습니다. 버퍼는 `Span<T>`나 `Arena`로, 콜백은 `@realtime func(...)`로 바꾸세요.
- **`E0402` (부동소수점 리터럴 타입 모호)**: `1.0` 대신 `1.0f32`처럼 접미사를 붙이거나 변수 타입을 명시하세요.
- **`E0404` / `E0405` (64B 초과 복사 또는 `[T]` 알리어싱)**: 매개변수를 `const x: T` 또는 `x: inout T`로 바꾸거나, 의도적 복사라면 `copy(&dst, src)` / `arr.clone()`을 사용하세요.
- **`E0418` (`Span<T>` / `dyn I` 탈출 금지)**: `Span<T>`와 `dyn I`는 구조체 필드나 반환 타입에 저장할 수 없습니다. 호출자가 버퍼를 소유하고 `Span<T>`를 인자로 넘기는 구조로 설계하세요. `String.c_str()`로 얻은 `Ptr<u8>`도 같은 규칙으로, 구조체 필드·반환값·배열 원소에 저장할 수 없습니다.
- **`E0445` (살아있는 Span/포인터의 백킹 뮤테이션)**: Span(또는 `c_str()` 포인터)의 마지막 사용 전에 백킹 `[T]`를 `push`/`resize`/`clear`하거나, 백킹 `String`을 재대입하거나, `arena.reset()`을 호출하거나, 백킹 변수를 `&`로 `inout` 전달했습니다. 전역 백킹을 (다른 함수를 경유해서라도) 뮤테이션하는 함수를 Span이 살아있는 동안 호출하는 경우도 포함됩니다. 뮤테이션을 마지막 사용 이후로 옮기거나, `defer`로 감싸세요.
- **`E0446` (`inout` 앨리어싱)**: 한 호출에서 겹치는 위치를 두 `inout` 매개변수에 넘겼거나(`foo(&x, &x)`, `foo(&obj, &obj.y)`), `const`와 `inout`에 함께 넘겼거나(`foo(x, &x)`), `mutating` 메서드의 수령자 필드를 `inout` 인자로 넘겼습니다(`obj.step(&obj.y)`). 서로 다른 필드(`&obj.a`, `&obj.b`)는 허용됩니다. `copy(&dst, src)`는 겹쳐도 안전합니다.
- **`E0447` (`dyn I` 수명 만료)**: `dyn I` 변수가 가리키는 백킹 값이 선언된 블록 스코프를 벗어났습니다(예: 블록 안에서 `p = &inner as dyn I` 한 뒤 블록 밖에서 `p` 사용). 백킹은 `dyn` 변수보다 바깥 스코프에 선언하거나, 블록을 벗어나기 전에 `dyn` 변수를 다른 백킹으로 재결합하세요.
- **`E0448` (`match` 스크루티니 뮤테이션)**: `match` 암의 0-복사 `let` 바인딩이 아직 살아있는 동안 스크루티니 변수에 쓰거나, `mutating` 메서드를 호출하거나, `&`로 넘겼습니다. 뮤테이션을 바인딩의 마지막 사용 이후로 옮기세요.
- **`E0449` (평가 순서 의존)**: 한 식 안에 서로 독립적인 부수효과 호출이 둘 이상 있습니다(예: `get() + get()`, `add2(get(), get())`). 평가 순서는 명세되지 않으므로 별도 문장으로 분리하세요. `f(g(x))` 같은 단일 체인과 순수 빌트인(`clamp`, `idiv` 등)은 허용됩니다.
- **`E0450` (`@pas` 계약 위반)**: `@realtime` 함수 안의 `@pas` 블록에 할당(`GetMem` 등)·블로킹(`Sleep`/락)·I/O(`WriteLn`) 토큰이 들어 있거나, `@pas_effect` 선언이 틀렸습니다(모르는 효과 이름, `@realtime` 함수에 금지 효과 선언).
- **`W0451` (`@realtime` 전역 쓰기)**: `@realtime` 함수에서 전역 변수에 대입했습니다. 에러는 아니지만 효과 시스템이 전역 뮤테이션을 추적하지 않으므로, 해당 전역이 단일 스레드 소유인지 확인하세요.
- **`E0452` (const 제네릭 오용)**: const 인수가 양의 정수 리터럴이 아니거나(0 포함), struct에 타입 파라미터를 썼거나, const 제네릭 struct의 메서드에 자체 제네릭 파라미터를 선언했거나 interface를 구현했거나, const 제네릭 함수의 const 인수를 명시하지 않았습니다.
- **`E0436` (`fn` 캡처 금지)**: `fn(...)` 안에서 바깥 지역 변수를 참조했습니다. 상태가 필요하면 `struct` + `interface` + `dyn I` 패턴을 사용하세요.
