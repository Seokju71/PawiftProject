# 런타임·플랫폼 제약과 보장 범위

> 역할: 지원 OS/아키텍처, FPC 버전·플래그, 백엔드 불변식, 런타임 가드, 동시성 규칙, 보장하지 않는 UB를 정의
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [architecture](architecture.md), [effects-ffi](effects-ffi.md), [cli-and-build](cli-and-build.md)

## 1. 빌드 요구사항과 플랫폼

- **구현 언어**: Rust (`rustc` / `cargo`), 컴파일러는 `std`-only Rust다.
- **타깃 컴파일러**: Free Pascal `fpc >= 3.2.2`, `{$mode objfpc}{$H+}`.
- **검증 FPC 버전**: `3.2.2` 및 `3.2.4-rc2` (SPEC/AGENTS 기준). 과거 `STATUS.md`/`README.md`의 `3.2.4` 표기는 같은 3.2.4 계열의 실측 기록이다.
- **검증 기준선**: `x86_64-linux`. macOS(Intel)와 Windows 실검증은 보류 상태다. Apple Silicon(ARM64)은 미지원이며 FTZ/DAZ asm은 준비되지 않았다.
- **CI 매트릭스** (`.github/workflows/ci.yml`): Linux `ubuntu-22.04`(FPC 3.2.2 패키지)와 `ubuntu-24.04`(더 새로운 FPC)만 실행한다. 각 레그에서 `fpc -iV` 후 `cargo test`. macOS/Windows 잡은 보류로 주석 처리되어 있다.
- **FPC 3.2.2 재검증 팁**(과거 작업 기록): Debian 패키지(`fp-compiler/fp-units-*-3.2.2`)를 추출해 `-n` + `-Fu` 경로 shim을 만들 수 있다. `gcc -print-file-name=crtbegin.o` 경로를 `-Fl`에 넣는 것이 핵심이다. 이전 작업본은 `/tmp/opencode/fpc322/bin/fpc`였으나 새 세션/기계에는 없을 수 있다.

## 2. FPC 플래그와 백엔드 불변식

### 2.1 표준 FPC 플래그

- Debug (기본): `fpc -O1 -CfSSE42 -Cr- -Sew -dS2P_RT_GUARD`
- Release (`--release`): `fpc -O3 -CfSSE42 -Cr- -Sew` (`--guard` 추가 시 `-dS2P_RT_GUARD` 포함)
- `-Sew`(warning as errors)는 항상 활성화되며, 방출 Pascal은 **경고 0**이어야 한다.
- `-CfSSE42`는 x86_64 전용 FPC 플래그이므로 비-x86_64 호스트에서는 CLI가 생략한다(현재 지원 대상은 x86_64뿐).

### 2.2 FPC 백엔드 불변식

`fpc 3.2.2`/`3.2.4-rc2`, `x86_64-linux`에서 검증된다. macOS/Windows는 실검증 보류다.

- `{$modeswitch pointermath}`/`{$modeswitch scopedenums}` 금지 → 필요 시 `{$POINTERMATH ON}`만 사용.
- 고정 배열 `[T; N]`은 `TA<N><elem>` 타입 별칭으로 hoist한다(함수 매개변수/반환 위치에 익명 고정 배열 금지).
- exhaustive `case` 꼬리와 지연 초기화 `let`에는 `-Sew` 미초기화 경고 방지를 위해 `Default(T)`를 방출한다.
- 기본 타입 `TSpan_*`/`TDynArr_*`/`P*`는 `runtime/s2p_rt.pas`에서 공유한다.
- Pascal 예약어는 대소문자 무시 비교 후 `_` 접미사로 망글링한다.

## 3. 런타임 가드와 수치/메모리 트랩

- `RealtimeGuard`: 디버그(`S2P_RT_GUARD`) 빌드에서 `@realtime` 경로의 할당을 런타임에 이중 감시하고 `rt_alloc_count`를 유지한다. `rt_depth`와 `rt_alloc_count`는 `threadvar`(스레드별)라 다른 스레드의 `@realtime` 진입이 메인 스레드의 메모리 관리자 훅/누수 판정에 섞이지 않는다. `@pas` 내부 범위는 [effects-ffi.md](effects-ffi.md) §3-6을 따른다.
- `rt_trap()`: 즉시 `Halt(1)`으로 프로세스를 종료한다. `Arena` 오버플로/음수 크기, 디버그 `Span` 경계 초과, `opt!`의 `none`, `S2P_RT_GUARD` 수치 가드(0 나눗셈, 잘못된 시프트, float→int 범위)에서 호출된다.
- 릴리스 빌드에서는 수치 UB(범위 밖 float→int, 0 나눗셈, 잘못된 시프트), `Span` 경계 검사가 생략된다. 정적 규칙은 [memory-model.md](memory-model.md), [types.md](types.md)를 따른다.
- `enable_ftz_daz()`: 오디오 스레드 시작 시 호출해 x86_64 MXCSR의 FTZ/DAZ 비트를 켜서 IIR 필터의 denormal CPU 스파이크를 차단한다. 비-x86_64에서는 no-op이다. Apple Silicon용 FPCR 기반 구현은 남은 과제다.

## 4. 동시성

### 4.1 동시성 규칙 (`E`/가드)

- **정적 `Send`/`Sync` 모델**: `Send`(값을 다른 스레드로 이전 가능)와 `Sync`(다른 스레드와 공유 가능)는 빌트인 타입 능력이자 제네릭 제약(`<T: Send>`, `<T: Sync>`)이며, 위반은 `E0419`다.
  - 기본 규칙: 수치 타입·`bool`·`func(...)` 포인터·페이로드 없는 enum은 `Send + Sync`다. `String`은 `Send`만이고 `Sync`가 아니다(FPC `AnsiString`은 원자적 참조 카운트를 쓰지만 동시 변이는 UB). 고정 배열 `[T; N]`, `T?`, `Result<T, E>`, 페이로드 enum은 원소/페이로드 특성을 전파한다. `[T]` 동적 배열, `Span<T>`, `Ptr<T>`, `MutPtr<T>`, `Arena`, `dyn I`는 보수적으로 `Send`/`Sync` 모두 아니다.
  - 사용자 `struct`는 `@send`/`@sync` 속성으로 명시적으로 opt-in한다. 제네릭 struct는 각 타입 인수도 해당 능력을 만족해야 한다(`@send struct Box<T>`의 `Box<i32>`는 Send, `Box<Span<u8>>`는 아님). 마커는 내부 동기화·전송 안전성에 대한 신뢰 선언이며 거짓 선언은 **UB**다.
  - `@shared` 전역은 `Sync` 타입만 허용한다(`E0454`). 스칼라·비마커 `Sync` 타입은 `@realtime`에서 직접 읽기·쓰기가 금지되고(`E0453`) `&g`를 `atomic_*` 헬퍼에 넘겨 접근한다. 전역 타입이 `@sync` 마커 struct이면 그 마커가 내부 동기화를 보장한다는 전제로 `@realtime`에서 메서드 호출·필드 접근·`&g` 전달을 허용한다.
- **전역 소유권 주석**: `@realtime` 함수에서 가변 전역을 쓰려면 선언에 `@thread_local`(단일 스레드 상태) 또는 `@shared`(공유)를 붙여야 한다(`E0453`). `@shared` 전역의 타입은 위 `Sync` 규칙을 만족해야 한다(`E0454`). 일반 함수의 `@pas` 전역 쓰기는 `W0451` 경고이며 borrow 분석에 기록된다.
- **스레드 식별**: 빌트인 `thread_id() -> u64`(TLS-anchor 주소, 스레드마다 고유, 할당 없음)와 `rt_trap()`(즉시 `Halt(1)`).
- **`Arena`**: 엄격히 **단일 스레드**다(`a.Offset`은 비원자적). `rt_arena_init`이 생성 스레드를 소유자로 기록하고, 다른 스레드에서 `alloc`/`reset`하면 가드 빌드에서 `rt_trap`한다. 다른 스레드에서 처음 쓰기 전에 그 스레드에서 `arena.claim()`으로 소유권을 명시 이전한다(예: 메인 스레드 초기화 → 오디오 스레드 진입점에서 `claim()`). 릴리스 빌드는 검사하지 않는다.
- **`String`**: FPC `AnsiString`은 원자적 참조 카운트를 쓰지만 동기화 없는 동시 변이는 **UB**다.
- **메모리 모델**: 비원자적 메모리에 두 스레드가 동시에 접근하고 최소 하나가 쓰기이면 데이터 레이스로 **UB**다. 동기화가 필요하면 `sync`의 원자 연산 또는 `Mutex`/`RwLock`/`Condvar`/`Channel`을 사용한다. `AtomicOrdering.relaxed`는 단일 객체 원자성만 보장하고 다른 메모리 접근의 순서를 보장하지 않는다. `acquire`는 이후 읽기/쓰기를, `release`는 이전 읽기/쓰기를 가시화하며, `acq_rel`은 둘을 함께, `seq_cst`는 `Interlocked*`/전역 배리어로 단일 총순서를 제공한다. x86_64에서 `acquire`/`release`는 `ReadBarrier`/`WriteBarrier` + 평범한 로드/스토어로 방출된다.
- **기본 동기화 API**: `Mutex`, `RwLock`, `Condvar`는 런타임의 pthread 객체를 감싼 `@opaque @send @sync` 핸들이고, `Channel`은 뮤텍스+조건변수 기반의 bounded i32 큐다. `ThreadHandle`은 `thread_spawn`으로 OS 스레드를 만들고 `join()`이 종료를 기다린 뒤 스레드 레코드를 해제한다. 모든 핸들은 `free()` 전까지 유효해야 하며, 사용 후 해제한 핸들을 다시 사용하는 것은 UB다. `Condvar.wait()`는 호출자가 해당 `Mutex`를 잠근 상태에서 호출해야 한다(내부적으로 pthread cond wait가 원자적으로 해제/재획득). `Channel`의 `send`/`recv`는 블로킹, `try_*`는 즉시 false, `close` 후 버퍼에 남은 값은 `recv`로 소진한 뒤 false를 반환한다.
- **`import sync;` 원자 헬퍼**: 기존 `atomic_load_i32`, `atomic_store_i32`, `atomic_add_i32`, `atomic_cas_i32`와 `atomic_exchange_i32`는 `ReadBarrier`/`WriteBarrier` + `Interlocked*`(x86_64에서 full barrier)를 사용한다.
  - `RingBufferF32`는 엄격히 **SPSC**(단일 생산자, 단일 소비자)다. 첫 `push()`가 생산자 스레드 ID를 CAS로 claim하고 첫 `pop_or()`가 소비자 ID를 claim하며, 다른 스레드 호출은 `rt_trap`한다(검사는 lib 코드에서 무조건 실행되지만 원자적 로드 몇 번만 든다). 같은 스레드의 push+pop은 허용. `reset()`은 두 claim과 `head`/`tail`을 지우며 버퍼 공개 전에만 호출한다.
  - `MpscRingBufferF32`는 엄격히 **MPSC**(다중 생산자, 단일 소비자)인 1024슬롯 bounded queue이며 Vyukov sequence-number 알고리즘을 사용한다. 생산자는 임의의 스레드에서 `push()` 가능하고, 첫 `pop_or()`가 단일 소비자 스레드 ID를 claim하며 다른 소비자 스레드 호출은 `rt_trap`한다. `available()`은 근사치다. `reset()`은 `seq`/`enq`/`deq`/`cons_owner`를 초기화하며 버퍼 공개 전에만 호출한다. 둘 다 `@send @sync` 마커 struct다. 다중 소비자(MPMC)나 생산자/소비자 외 직접 필드 조작은 지원하지 않는다.

### 4.2 보장하지 않는 것 (명시적 UB/신뢰 경계)

- **표현식 내 평가 순서**: FPC에 위임되어 미지정이며, 순서 의존 코드는 정적으로 거부된다. 문장 초기화/대입/반환/조건/`defer` 표현식에 서로 *독립적인* effectful 호출이 둘 이상(데이터 의존으로 순서가 결정되지 않음) 있으면 `E0449`다. `f(g(x))` 같은 체인은 독립 effect 1회이므로 허용된다. 순수 빌트인(`min`/`max`/`clamp`/`bitcast`/`idiv`/`thread_id`, span/string 뷰 메서드)과 `Io`/`inout` 매개변수가 없는 유닛 한정 라이브러리 호출은 effectful로 세지 않는다. 이런 호출은 별도 문장으로 분리한다.
- **`String` 복사/참조 카운트 시점**: FPC `AnsiString` COW 의미론 외의 정확한 타이밍.
- **OOM 또는 처리되지 않은 FPC 예외 복구**: Track B에서 프로세스 종료(해제 중 `defer`는 `try..finally`로 실행).
- **`rt_trap` 복구**: `Arena` 오버플로, 디버그 `Span` OOB, `none!` 언랩은 즉시 복구 불가(`Halt(1)`).
- **`blocking`/`syscall`/`lock` effect**: `@effect`/`@intrinsic`/`@pas_effect`로 선언되고 호출 그래프의 `@realtime` 경계까지 전파된다. 다만 RealtimeGuard는 OS 락/syscall 자체를 런타임에서 감지하지 않으므로, 라이브러리/`@pas`가 effect를 거짓 선언하면 정적 검사를 우회한다. 전역 변이는 `@realtime`에서 `E0453`(소유권 주석)으로 검사되고, 일반 함수의 `@pas` 전역 쓰기는 `W0451` 경고다.
- **신뢰 경계**: `@effect`/`@pas_effect` 거짓 선언, `@send`/`@sync` 마커의 거짓 선언, 비원자적 공유 메모리 동시 접근(데이터 레이스), `@pas` 내부 의미(휴리스틱 스캔을 우회하는 전역 쓰기 포함), 릴리스 수치 UB, MPMC(다중 소비자) 및 링버퍼 직접 필드 조작은 남은 UB다.
