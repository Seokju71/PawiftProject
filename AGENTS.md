# Pawift (Swift-Style → Free Pascal Transpiler) — AGENTS.md

## 1. 핵심 설계 원칙: 투트랙(Two-Track) 전략

> **이 트랜스파일러의 목적 중 `@realtime` 관련 항목과 일반 구문에선 문법적 슈가나 편의성을 우선으로 하는 투트랙 방식으로 구성한다.**

- **Track A — `@realtime` (실시간 DSP / 게임 핫 경로)**:
  - 할당 0 (`Alloc | StringOp | Exception | Io` 정적 차단 E0301 + 디버그 `RealtimeGuard` 이중 검증).
  - 예측 가능한 메모리·수치 동작: 고정 폭 수치, 64바이트 암묵 복사 금지(E0404/E0405), `Span<T>`, `Arena` 스크래치 할당, `@align(16|32)`, FTZ/DAZ, `@pas { ... }` 탈출구.
- **Track B — 일반 / `@cold` 구문 (초기화·로딩·툴링·로직)**:
  - 문법적 슈가와 작성 편의성을 우선한다 (`String`, 동적 배열 `[T]` + 최소 컨테이너 API, `Result<T, E>`, `Optional` + `??`, `let` 지연 초기화 등).
  - 일반/편의 기능이 `@realtime` 경로로 누수되지 않도록 effect 전파 경계만 엄격히 지킨다.

---

## 2. 기술 스택 및 검증 환경

- **구현 언어**: Rust (`rustc` / `cargo`) — `enum` + exhaustive `match` 기반 AST, 손수 재귀 하강 파서.
- **타깃 컴파일러**: Free Pascal (`fpc >= 3.2.2`, 검증 버전 `3.2.2` / `3.2.4-rc2`; 플랫폼 `x86_64-linux`, `x86_64-macos` Intel), `{$mode objfpc}{$H+}`.
- **표준 FPC 검증 플래그**: `-O3 -CfSSE42 -Cr- -Sew -dS2P_RT_GUARD` (경고 0 강제; `-CfSSE42`는 x86_64 전용이라 비-x86_64 호스트에서는 CLI가 생략).
- **FPC 실측 주의사항**:
  - `{$modeswitch pointermath}` / `{$modeswitch scopedenums}` 금지 → `{$POINTERMATH ON}` 사용.
  - 함수 매개변수/반환 위치에 익명 고정 배열 금지 → `TA<N><elem>` 타입 별칭 필수.
  - exhaustive `case` 꼬리 및 지연 초기화 `let`은 `-Sew` 미초기화 경고 방지를 위해 `Default(T)` 방출.
  - Pascal 예약어(`label`, `set`, `result`, `end` 등)는 대소문자 무시 비교 후 `_` 접미사 망글링.

---

## 3. 규격 문서 (Single Source of Truth)

구현 및 수정 시 아래 문서를 기준으로 삼는다:

- [doc/Pawift-AI-SPEC.md](doc/Pawift-AI-SPEC.md) — 단일 파일 규격: 어휘·EBNF·연산자 우선순위, 토큰·렉서·파서 결정표, 타입·심볼·오버로드·제네릭·`dyn`·effect·복사 규칙, 방출 순서·temp 풀·lowering·골든 테스트, 다중 유닛(`import`, `@pub`, `program` 방출), 확정된 언어 설계(`L1`~`L13`), 수직 절단 슬라이스 골든 및 부정 테스트
- [doc/MANUAL.md](doc/MANUAL.md) — 한국어 매뉴얼 (언어 기능·진단 코드 총람)
- [doc/STATUS.md](doc/STATUS.md) — 현재 진행 상태, 완료 단계, 남은 과제 및 재개 가이드 (작업 재개 시 가장 먼저 확인)

---

## 4. 작업 원칙

- 기능 추가·수정은 반드시 수직 절단(Slice 0 → 1 → 2 → 3 → Multiunit → L1~L13) 순서와 골든 테스트(L1~L5)로 검증한다.
- 새로운 Pascal Lowering 패턴을 도입할 때는 먼저 `fpc -Sew`로 실제 컴파일·실행을 검증한 뒤 Emitter에 반영한다.
