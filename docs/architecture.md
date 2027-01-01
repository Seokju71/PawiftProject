# 아키텍처 개요

> 역할: Pawift의 정체성, 투트랙 설계 철학, 컴파일 파이프라인, 저장소 모듈 구조를 정의
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [runtime-constraints](runtime-constraints.md), [memory-model](memory-model.md), [effects-ffi](effects-ffi.md)

## 1. 정체성

- **정적 타입, GC 없는 Swift 영감의 시스템·실시간 오디오 DSP 언어**이며 Free Pascal(`{$mode objfpc}{$H+}`)로 트랜스파일한다.
- 컴파일러는 Rust(`std`-only)로 구현되고, 코드 생성 백엔드는 Free Pascal `fpc >= 3.2.2`이며 생성 코드는 `-Sew` 경고 0을 강제한다.
- 지원 대상과 빌드 제약의 정본은 [runtime-constraints.md](runtime-constraints.md)다.

## 2. 투트랙(Two-Track) 전략

Pawift는 하나의 언어 안에서 두 영역의 요구를 명확히 분리한다.

### Track A — `@realtime` (실시간 DSP / 게임 핫 경로)

- **할당 0 보장**: 힙 할당(`Alloc`), 문자열 연산(`StringOp`), 예외(`Exception`), I/O(`Io`)를 컴파일 타임(`E0301`)에 차단하고, 디버그 빌드에서는 `RealtimeGuard`가 런타임 할당 횟수(`rt_alloc_count`)를 이중 감시한다.
- **예측 가능한 메모리·수치 동작**: 고정 폭 수치, 64바이트 초과 값의 암묵 복사 금지(`E0404`/`E0405`), 비소유 슬라이스 `Span<T>`, O(1) 스크래치 `Arena`, `@align(16|32)`, `enable_ftz_daz()` denormal 차단, `Ptr<T>`/`MutPtr<T>`, Zero-Exception `defer`, `@pas { ... }` 저수준 탈출구.
- 상세 규칙은 [memory-model.md](memory-model.md)와 [effects-ffi.md](effects-ffi.md)를 따른다.

### Track B — 일반 / `@cold` (초기화·로딩·설정·툴링·로직)

- 문법적 슈가와 작성 편의성을 우선한다: `String`(보간·멀티라인·Raw), 동적 배열 `[T]`와 최소 컨테이너 API, `Result<T, E>`, `T?` + `??`, `let` 지연 초기화, `print`/`println`.
- Track B에서 준비한 동적 배열 `[T]`는 `.span()`으로 0-복사 변환해 Track A(`@realtime`)로 전달할 수 있다.
- 일반/편의 기능이 `@realtime` 경로로 누수되지 않도록 effect 전파 경계만 엄격히 지킨다.

## 3. 컴파일 파이프라인

```text
.sw source(s)
  → Lexer (src/lexer.rs)
  → Hand-written LL(1) + Speculative-Generic Recursive-Descent Parser (src/parser.rs)
  → Typechecker + Effect/Copy/Definite-Assign/Escape Verifier (src/typecheck.rs)
  → Multi-Unit DAG Loader & Topological Compiler (src/multiunit.rs)
  → Typed IR Lowering (HIR/MIR, src/ir.rs + src/lower.rs)
  → Free Pascal Emitter (src/emit.rs)
  → Free Pascal Compiler (fpc >= 3.2.2, -Sew) → Native Binary
```

- 표준 FPC 플래그(Debug/Release), `-CfSSE42` 조건, FPC 백엔드 불변식은 [runtime-constraints.md](runtime-constraints.md)에 정의한다.
- 다중 유닛 로딩·CLI·빌드 산출물은 [cli-and-build.md](cli-and-build.md)에 정의한다.

## 4. 저장소 모듈 구조

```text
src/        Rust 컴파일러 (lexer, parser, typecheck, ir/lower, emit, multiunit, main)
runtime/    s2p_rt.pas — 런타임 (Arena, Span/DynArray 헬퍼, 수치 가드, RealtimeGuard)
lib/core/   표준 라이브러리 .sw 모듈 (math, str, sync, time, rand, fixed_str, fixed_map, vec, map, params, test, fs)
lib/vendor/ 서드파티 C 라이브러리 바인딩 (raylib 등)
examples/   실행 가능한 샘플 12개
tests/      골든·부정·E2E 테스트 (단계별: borrow, aliasing, dyn_lifetime, concurrency, stage5~7 등)
editors/    VS Code 확장 및 TextMate/Geany 문법 (`make vsix`)
spec/       언어 설계 원본 자료
docs/       분할된 스펙·매뉴얼·상태·결정 기록
.github/    CI (linux × FPC {3.2.2, 최신}; macOS/Windows 검증은 보류)
```

- 핵심 소스 파일별 책임 맵은 [status.md](status.md)의 “핵심 파일 맵”을 참조한다.
