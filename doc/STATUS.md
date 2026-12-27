# Pawift 현황 및 재개 가이드 (2026-12-27)

> 이 문서는 작업을 일시 종료하며, 다음에 이어서 진행할 때 현재 상태와 남은 과제를 한눈에 파악하기 위한 기록이다.
> 언어 규칙의 기준 문서는 `doc/Pawift-AI-SPEC.md`(영문 규격)와 `doc/MANUAL.md`(한국어 매뉴얼)이며, 이 문서는 그 위에 얹는 진행 상태 기록이다.

## 1. 현재 상태 요약

- **테스트**: 전체 **158개 통과** (`cargo test`), 빌드 경고 0.
- **FPC 검증**: 생성 코드는 **FPC 3.2.2**와 **3.2.4** 양쪽에서 경고 0 확인 (Linux x86_64).
- **플랫폼 표기**: `fpc >= 3.2.2`, `x86_64-linux` + **macOS Intel(x86_64)** 지원으로 선언. 단 macOS 실기 검증은 미실행 (아래 §3-1).
- **버전 관리**: 이 디렉터리는 **git 저장소가 아니다**. `.github/workflows/ci.yml`은 작성돼 있으나 push 전에는 실행되지 않는다.

## 2. 완료된 작업

| 단계 | 내용 | 진단/핵심 |
|---|---|---|
| 1단계 | Span 무효화 정적 검사 (로컬 백킹 뮤테이션·`c_str` 탈출·`inout` 전달) | `E0445`/`E0418` |
| 2단계 | `inout` 앨리어싱 (필드 경로 단위) | `E0446` |
| 3단계 | `dyn I` 스코프 이탈 차단 | `E0447` |
| 4단계 | 스레드 소유권 가드 + `arena.claim()`, `RingBufferF32` claim, `thread_id()`/`rt_trap()` | 디버그 trap |
| 5단계 | `match` 스크루티니 뮤테이션·평가 순서 정적 차단, 수치 가드(debug trap) | `E0448`/`E0449` |
| 6단계 | `@pas` 토큰 스캔 + `@pas_effect` 선언, 전역 쓰기 경고 | `E0450`/`W0451` |
| 7단계 | const 제네릭: 데이터 전용 struct + 함수(타입 혼합, 명시적 인수) | `E0452` |
| 플랫폼 | FPC 하한 3.2.2 선언, `-CfSSE42` x86_64 호스트 분기, CI 매트릭스(linux × FPC {3.2.2, 최신} + macos-13), 문서 표기 갱신 | — |
| 8단계 | const-generic struct **메서드**: const 튜플별 모노마이즈 + 본문 1회 검사·캐시, `mutating`/`@realtime` 지원 | `FnKey::MonoMethod` |
| 확장 | **교차 함수 전역 백킹 뮤테이션**: 함수별 직접 뮤테이션 전역 집합 → 호출 그래프 전이 클로저 → 호출 지점의 살아있는 전역 borrow와 겹치면 차단 (`dyn`/함수 포인터는 보수적) | `E0445` 확장 |

남은 UB는 전부 **신뢰 경계**로 명시된 것뿐이다: `@effect`/`@pas_effect` 거짓 선언, `@pas` 내부 의미·전역 쓰기, release 빌드의 수치 UB, `Send`/`Sync` 없는 전역 공유, 링버퍼 MPSC 오용.

## 3. 남은 과제 (우선순위 순)

1. **CI 첫 실행 + macOS Intel 실검증** — git init/push 후 `.github/workflows/ci.yml`의 macos-13 레그 확인. 새로 발견될 수 있는 것: `{$linklib m}` 연결, Darwin 링커 차이. 주의: GitHub의 Intel 러너 `macos-13`는 수명 종료 예정이라 장기적으로 실기/자체 러너 이전이 후속 과제.
2. **교차 유닛 모노**: 다른 유닛에 정의된 const-generic struct의 메서드 호출, 교차 유닛 모노 생성자 프로토타입 (현재 단일 유닛 경로 중심).
3. **`@pas` 내부 전역 쓰기 추적** — 현재 신뢰 경계. `@pas` 블록의 Pascal 대입에서 전역 이름 탐지 정도가 현실적 범위.
4. **enum/match 페이로드 경유 Span 추적** — 현재 추적 제외.
5. **const-generic struct 확장**: 메서드 레벨 제네릭(`func m<T>(...)`), interface 구현/`dyn` 적합성, 타입 파라미터 struct(`Box<T>`) — 현재 모두 `E0452`.
6. **Apple Silicon(ARM64)**: `-CfSSE42` 생략은 완료. 남은 것: FPCR 기반 FTZ/DAZ asm, ARM64 실측.
7. **동시성 심화**: 전역 공유의 `Send`/`Sync` 개념, 링버퍼 MPSC.

## 4. 재개 방법

```bash
cargo test                                   # 전체 158개 (FPC 필요: 테스트가 fpc 호출)
cargo test --test borrow --test stage7       # 특정 단계만 빠르게
```

- FPC 3.2.2 재검증이 필요하면 Debian 패키지(`fp-compiler/fp-units-*-3.2.2`)를 추출해 `-n` + `-Fu` 경로 shim을 만들 수 있다 (이전 작업본은 `/tmp/opencode/fpc322/bin/fpc` — 새 세션/기계에서는 없을 수 있음). 핵심은 `gcc -print-file-name=crtbegin.o` 경로를 `-Fl`로 넣는 것이다.
- 작업 원칙(수직 절단 순서, 골든 테스트, `fpc -Sew` 실측 선행)은 `AGENTS.md` §4를 따른다. 단계별 질의응답으로 범위를 정하고 진행하는 방식이 지금까지의 관행이다.

## 5. 핵심 파일 맵

| 파일 | 내용 |
|---|---|
| `src/typecheck.rs` | borrow/앨리어싱/dyn 수명/match·평가순서/@pas 분석(`E0445`~`E0452`, `W0451`), const 제네릭 모노마이저, 교차 함수 전역 뮤테이션 클로저(`verify_borrow_calls`) |
| `src/ty.rs` | `ParamArray`, `StructMono`, `StructParam`, `ConstValue` 타입 표현, 크기/망글링 |
| `src/emit.rs` | 수치 가드 호출, 모노 struct record/ctor/메서드 방출, 모노 함수 const 치환 |
| `src/parser.rs` / `src/ast.rs` | `const` 제네릭 파라미터, `TypeExpr::ConstArg` 파싱 |
| `src/main.rs` | fpc 호출 플래그(x86_64에서만 `-CfSSE42`) |
| `runtime/s2p_rt.pas` | TLS thread id, Arena Owner/claim, `rt_guard_*` 헬퍼 |
| `lib/sync.sw` | `RingBufferF32` 스레드 소유권 claim |
| `tests/borrow.rs` (19), `tests/aliasing.rs` (8), `tests/dyn_lifetime.rs` (6), `tests/concurrency.rs` (5), `tests/stage5.rs` (9), `tests/stage6.rs` (10), `tests/stage7.rs` (11) | 단계별 신규 테스트 |
| `.github/workflows/ci.yml` | 플랫폼/FPC 버전 매트릭스 CI (미실행) |
