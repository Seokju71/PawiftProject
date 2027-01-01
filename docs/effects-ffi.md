# 속성·Effect·`defer`·FFI

> 역할: 속성 표, effect 시스템, `defer`/`forward`/SourceMap, `@pas` 계약, `@extern`/`@export`/`@effect`/`@pas_effect`를 정의
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [memory-model](memory-model.md), [runtime-constraints](runtime-constraints.md), [diagnostics](diagnostics.md)

## 1. 속성

| 속성 | 대상 | 정확한 문법과 의미 |
| :--- | :--- | :--- |
| `@realtime` | `func`, 메서드, 인터페이스 시그니처, `func(...)` 타입 | 제로 할당 정적 보장(`Alloc`/`StringOp`/`Exception`/`Io`/`Blocking`/`Syscall`/`Lock`에 `E0301`) + 디버그 `RealtimeGuard` |
| `@cold` | `func`, 메서드 | 비실시간 코드용 문서화 표식(미주석 함수와 같은 추론 effect 규칙) |
| `@pub` | 최상위 `func`, `struct`, `enum`, `interface`, `const`, `typealias` | FPC 유닛 `interface` 섹션으로 export. (최상위 `var`는 대상 목록에 없음) |
| `@inline` | `func`, 메서드 | FPC `inline;` 방출 |
| `@align(16)` / `@align(32)` | `struct`, 최상위 `var` | `{$PUSH}{$CODEALIGN RECORDMIN=N}` / `VARMIN=N` 방출(다른 값은 `E0403`) |
| `@pas_uses("UnitA", "linux:Linux", ...);` | 최상위 독립 선언 | 무조건 또는 `{$ifdef cond}Unit, {$endif}`를 Pascal `uses`에 주입 |
| `@extern(name: "...", lib: "...", cc: cdecl)` | 본문 없는 `func ...;` (본문 있으면 `E0435`) | C ABI 외부 선언. **별도 `@effect(...)` 필수**(`E0433`) |
| `@export(name: "...", cc: cdecl)` | 비제네릭 본문 있는 `func` (`E0434`/`E0435`) | C ABI 심볼 export. **별도 `@effect(...)` 필수**(`E0433`) |
| `@effect(none \| alloc \| stringop \| exception \| io \| blocking \| syscall \| lock)` | `func`/메서드(`@extern`/`@export`/`@intrinsic` 포함) | 직접 effect 계약 선언(모르는 이름은 `E0433`). `blocking`/`syscall`/`lock`도 `@realtime`에서 `E0301`로 차단됨. 거짓 주장은 **UB** |
| `@intrinsic("...")` | 본문 없는 `func ...;` | 표준/런타임 내장 함수 선언. `@effect(...)` 필수이며 알려진 내장 이름만 허용(`E0435`) |
| `@cfg(os: "...")` / `@cfg(target_os: "...")`, `@cfg(arch: "...")` | 최상위 선언 | 컴파일 대상 플랫폼에 맞지 않는 선언을 타입체커 전에 제거. 지원 키/값이 아니면 `E0456` |
| `@thread_local` | 최상위 `var` | `@realtime`에서 직접 읽고 쓸 수 있는 단일 스레드 소유 전역임을 표시 |
| `@shared` | 최상위 `var` | 여러 스레드가 공유하는 전역. 타입이 `Sync`여야 한다(`E0454`). 스칼라는 `@realtime`에서 직접 읽기·쓰기 금지(`E0453`)이며 `&g`를 `atomic_*` 헬퍼에 전달해 접근. `@sync` struct 타입은 내부 동기화를 신뢰해 직접 접근 허용 |
| `@opaque` | `struct` | 필드 접근과 구조체 리터럴 생성을 정의 유닛으로 제한(`E0442`). 다른 유닛에서는 타입 이름·전달·반환·메서드 호출만 가능. `@opaque struct Handle;`처럼 본문 없는 핸들 타입 선언을 허용하며 C 헤더에는 전방 선언(`typedef struct Handle Handle;`)이 방출된다. `@opaque @repr(C)` 빈 선언은 `E0455`. 검증된 도메인 타입의 불변식을 생성자에 가두는 용도 |
| `@repr(C)` | 비제네릭 `struct` | C ABI 레코드 레이아웃(`{$packrecords C}`)과 C 호환 필드 타입을 선언. `@extern`/`@export` 시그니처의 구조체는 `@repr(C)`여야 함(`E0455`). 잘못된 형식·제네릭·비호환 필드는 `E0455` |
| `@send` | `struct` | 구조체가 `Send` 타입 능력을 가진다고 선언(제네릭 타입 인수도 `Send`여야 함). 교차 스레드 전송 안전성에 대한 신뢰 마커이며 거짓 선언은 UB |
| `@sync` | `struct` | 구조체가 `Sync` 타입 능력을 가진다고 선언(제네릭 타입 인수도 `Sync`여야 함). 내부 동기화로 `@shared` 전역 공유가 가능함을 나타내는 신뢰 마커이며 거짓 선언은 UB |
| `@pas_effect(none \| alloc \| stringop \| exception \| io \| blocking \| syscall \| lock)` | `@pas`를 품은 `func`/메서드 | 함수의 `@pas` 블록 effect 계약 선언(모르는 이름은 `E0450`). 함수의 직접 effect에 합집합되어 `@realtime` 호출자가 `E0301`로 검사된다. `@realtime` 함수에 금지 effect를 선언하면 `E0450`. 거짓 주장은 **UB** |

### 1.1 `@extern` 허용 예

```swift
@extern(name: "sinf", lib: "m", cc: cdecl)
@effect(none)
func c_sinf(x: f32) -> f32;
```

### 1.2 `@extern` 금지 예 (`E0433`)

```swift
@extern(name: "sinf") func c_sinf(x: f32) -> f32;
```

별도 `@effect(...)`가 없다.

### 1.3 C ABI 예

```swift
@export(name: "pawift_gain", cc: cdecl)
@effect(none)
@realtime
func pawiftGain(x: f32, g: f32) -> f32 {
  return x * g;
}
```

구 `MANUAL.md`의 `@extern("C", effects: "none")` / `@export("C", name: ..., effects: "none")` 문법은 폐기된 것으로 [decisions/0004-legacy-c-abi-syntax.md](decisions/0004-legacy-c-abi-syntax.md)에 격리한다.

### 1.4 C ABI 레이아웃과 가변인자 정책

- `@extern`/`@export` 함수의 매개변수·반환 타입은 스칼라, `Ptr<T>`/`MutPtr<T>`, 또는 `@repr(C)` 구조체여야 한다. 그 밖의 타입(`String`, `[T]`, `Span`, `Result`, `T?`, `dyn I`, 제네릭/열거형 등)은 `E0455`다.
- `@repr(C)` 구조체의 필드는 스칼라, `Ptr`/`MutPtr`, 다른 `@repr(C)` 구조체, 그 고정 배열만 허용한다. Emitter는 해당 레코드를 `{$push}{$packrecords C}`/`{$pop}`으로 감싼다.
- `@export` 함수 선언은 `pawift build ... --emit-header <file.h>`로 C99 헤더로 방출할 수 있다. 헤더에는 같은 컴파일 범위의 `@repr(C)` 구조체 정의와 `@export` 프로토타입이 포함된다.
- **C 가변인자 함수(`printf`, `snprintf` 등)는 선언할 수 없다.** 가변인자 `@extern` 문법을 의도적으로 제공하지 않으므로 ABI 오용을 피하고, 필요한 경우 비가변인자 C 래퍼 함수를 `@extern`으로 선언하거나 `@pas` 경계 안에서 호출한다.
- OS별 구조체 레이아웃·상수 차이는 벤더 바인딩에서 분리해 관리한다(예: `lib/vendor/`, 조건부 `@pas_uses`).

## 2. `defer`, `forward;` 호이스팅, Sibling Locals, SourceMap

- **`defer <expr>;`**: 블록 종료 시 LIFO 정리.
  - `@realtime` (**Zero-Exception**): 모든 `return`, `break`, `continue`, 정상 블록 종료 전에 인라인 확장된다 — **절대 `try..finally`를 방출하지 않는다**. `@realtime` `defer` 안에서 비-`@realtime` 호출 시 `E0301`.
  - 일반/`@cold`: 중첩된 `try ... finally ... end;`로 방출.
- **전역 `forward;` 호이스팅**: 선언 전 호출(맨 위 `main()`), 상호 재귀, 구조체 메서드→비공개 헬퍼 호출에 대해 `forward;` 프로토타입을 자동 방출한다.
- **Sibling-block locals**: 서로 다른 형제 블록이 같은 이름을 다른 타입으로 선언하면 자동으로 `x`, `x__1` 등으로 망글링된다.
- **SourceMap 진단**: CLI는 Pawift 에러에 `.sw:line:col` 캐럿 스니펫을 출력하고, FPC `.pas(line,col)` 에러를 `.sw` 줄로 역매핑한다.

## 3. `@pas { ... }` 탈출구 계약

- 문장 수준 raw Pascal 블록이며 자동으로 `unsafe` 취급된다.
- **타입체커는 `@pas` 의미를 신뢰한다**: `@realtime` 토큰 스캔(아래 7항), `@pas` 블록의 전역 쓰기 탐지(`E0450`/`W0451`), `@pas_effect` 선언(§1) 외에는 effect, 64B 복사, 확정 할당, span 탈출을 검증하지 않는다. `@pas { ... }` 안에서 Pawift 불변식을 위반하면 **UB**다.

### `@pas { ... }` 내부 규칙

1. **`begin..end` 안에 `var` 선언 금지**: 지역 변수는 Pawift에서 `@pas { ... }` 앞에 선언한다.
2. **변수 이름**: Pawift는 raw 텍스트를 그대로 방출한다(보간 없음). Pascal 예약어는 망글링된 Pascal 이름(`label_`, `set_`, `result_`)을, 형제 블록 충돌 시 `x__1`을 사용한다.
3. **RTL Qualification**: 이름 가림을 피하려면 `System.*`/`SysUtils.*`를 선호한다.
4. **의도적 정수 랩어라운드**: 해싱/PRNG 산술을 `{$push}{$Q-}{$R-} ... {$pop}`로 감싼다.
5. **예외와 `defer`**: Track B에서 `@pas` 내부 FPC 예외는 종료 전에 감싸는 `defer`(`try..finally`)를 트리거한다. `@realtime`에서는 `try..finally`를 방출하지 않으므로 예외가 `defer`를 우회하고 프로세스를 종료한다.
6. **`RealtimeGuard` 범위**: `-dS2P_RT_GUARD`에서 `RealtimeGuard`는 `@realtime` `@pas` 블록 안의 **FPC 힙 할당만**(`GetMem`/`AllocMem`/`ReAllocMem`) 잡는다. OS 락, 블로킹 I/O, syscall, C `malloc`은 잡지 않는다.
7. **`@realtime` 정적 토큰 스캔**: raw 블록 텍스트를 토큰 스캔하여 `GetMem`/`AllocMem`/`ReAllocMem`/`FreeMem`, `WriteLn`/`ReadLn`, `Sleep`, `EnterCriticalSection`/`LeaveCriticalSection`, `Synchronize`, `WaitFor`, `Halt`(대소문자 무시, 토큰 경계 일치)를 `E0450`으로 거부한다. 이는 휴리스틱 백스톱이며 검증이 아니다 — 토큰과 충돌하는 이름의 지역 변수도 거부되므로 이름을 바꾸고, 문자열/주석 안 은닉은 탐지하지 않는다. 비-`@realtime` `@pas` 블록은 스캔하지 않는다.
8. **`@pas_effect` 선언**: `@pas` 블록이 수행하는 effect를 선언한다(§1). 선언은 호출자 effect 추론에 공급되며 거짓말은 UB다.
9. **전역 쓰기 탐지**: `@pas` 텍스트에서 `:=` 좌변, `Inc`/`Dec`/`FillChar`/`SetLength`/`Delete`/`Insert`/`Read`/`ReadLn`/`Move`의 대상 같은 식별자 체인을 스캔해 전역 변수와 대소문자 무시 매칭한다. `@realtime` 함수에서는 `E0450`, 일반 함수에서는 `W0451`(경고)로 보고하고 교차 함수 borrow 분석에 기록한다. 이는 휴리스틱이며 문자열/주석 안 은닉과 간접 포인터 쓰기는 탐지하지 않는다.

### `@pas`와 `unsafe` 예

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

## 4. `@realtime` 안전성과 effect 경계

- `@realtime`은 `Alloc`, `StringOp`, `Exception`, `Io`, `Blocking`, `Syscall`, `Lock` effect와 비-`@realtime` 호출/`dyn I`/`func` 포인터/`defer` 예외 경로를 `E0301`으로 차단한다.
- `blocking`/`syscall`/`lock`은 `@effect`·`@pas_effect`·`@intrinsic` 계약에 명시할 수 있으며, 호출 그래프의 `@realtime` 경계까지 전파된다. `@effect`는 자유 함수뿐 아니라 메서드/확장 메서드의 직접 effect에도 합집합된다. 표준 `sleep_ms`는 `blocking`, 파일 I/O는 `io, exception, alloc, blocking, syscall`로, `sync`의 블로킹/락 API는 `lock`/`blocking`/`syscall`로 선언된다. 전역 변이는 여전히 effect 추적 대상이 아니며, `@realtime` 함수에서 전역에 대입하면 경고 `W0451`만 방출한다.
- 런타임 가드·트랩·동시성 보장과 미보장 목록은 [runtime-constraints.md](runtime-constraints.md)가 정본이다.
