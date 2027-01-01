# Pawift 문서 인덱스

> 역할: 분할된 모든 문서의 역할·기준 버전·상태를 한눈에 안내하는 목차
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [AGENTS.md](../AGENTS.md), [status](status.md), [decisions](decisions/README.md)

## 정본 문서

| 문서 | 역할 | 기준 버전 | 상태 / 최신성 |
|---|---|---|---|
| [AGENTS.md](../AGENTS.md) | 상시 적용 빌드·검증 명령, 환경 제약, 금지 규칙, 작업 원칙 | v0.1.0 | 정본(항상 적용) / 분할 반영 |
| [architecture.md](architecture.md) | 정체성, 투트랙 철학, 컴파일 파이프라인, 모듈 구조 | v0.1.0 | 정본 / 분할 반영 |
| [syntax.md](syntax.md) | 어휘, 리터럴, 키워드, 연산자, EBNF 문법 | v0.1.0 | 정본 / 분할 반영 |
| [types.md](types.md) | 스칼라 타입, 산술·캐스트, 구조체·열거형·제네릭·`fn`·`let`, `T?`·`Result` | v0.1.0 | 정본 / 분할 반영 |
| [memory-model.md](memory-model.md) | 64B 복사 규칙, `Span`/`Arena`/`Ptr`/`[T]` 메모리 규칙, 수명·무효화·앨리어싱 | v0.1.0 | 정본 / 분할 반영 |
| [effects-ffi.md](effects-ffi.md) | 속성, effect 시스템, `defer`, `@pas` 계약, `@extern`/`@export` | v0.1.0 | 정본 / 분할 반영 |
| [runtime-constraints.md](runtime-constraints.md) | 지원 OS/FPC 버전·플래그, 백엔드 불변식, 런타임 가드, 동시성, UB | v0.1.0 | 정본 / 분할 반영 |
| [state-model.md](state-model.md) | 정적 상태 축(effect·borrow·alias·소유권·Sync·ABI) 표와 조합 회귀 매트릭스 | v0.1.0 | 정본 / 분할 반영 |
| [stdlib.md](stdlib.md) | 빌트인 함수·메서드, `/lib/` 표준 모듈 API | v0.1.0 | 정본 / 분할 반영 |
| [cli-and-build.md](cli-and-build.md) | 설치 레이아웃, 탐색 우선순위, CLI, 다중 유닛, 빌드·예제 명령 | v0.1.0 | 정본 / 분할 반영 |
| [diagnostics.md](diagnostics.md) | 진단 코드 총람과 자주 만나는 컴파일 에러 해결법 | v0.1.0 | 정본 / 분할 반영 |
| [swift-differences.md](swift-differences.md) | Swift와 Pawift의 차이(안티-할루시네이션 표) | v0.1.0 | 정본 / 분할 반영 |
| [quick-reference.md](quick-reference.md) | 작성 전 체크리스트와 검증된 Two-Track 예제 | v0.1.0 | 정본 / 분할 반영 |
| [status.md](status.md) | 현재 진행 상태 스냅샷, 남은 과제, 재개 방법, 핵심 파일 맵 | v0.1.0 (2026-12-27) | 상태 기록 / 변경 시 갱신 |

## 이력·결정 기록

| 문서 | 역할 | 기준 버전 | 상태 / 최신성 |
|---|---|---|---|
| [decisions/README.md](decisions/README.md) | ADR·과거 논의·폐기안 문서의 인덱스와 작성 규칙 | v0.1.0 | 이력 / 현재 구현 스펙 아님 |
| [decisions/0001-two-track.md](decisions/0001-two-track.md) | 투트랙 전략 채택 배경과 기록 범위 | v0.1.0 | 이력 / 현재 구현 스펙 아님 |
| [decisions/0002-64b-copy-threshold.md](decisions/0002-64b-copy-threshold.md) | 64B 복사 임계값의 결정 기록과 미기록 사유 | v0.1.0 | 이력 / 현재 구현 스펙 아님 |
| [decisions/0003-l13-grammar-diet.md](decisions/0003-l13-grammar-diet.md) | L13 Grammar Diet로 폐기된 문법 목록 | v0.1.0 | 이력 / 현재 구현 스펙 아님 |
| [decisions/0004-legacy-c-abi-syntax.md](decisions/0004-legacy-c-abi-syntax.md) | 구 MANUAL의 폐기된 C ABI 문법 | v0.1.0 | 이력 / 현재 구현 스펙 아님 |
| [decisions/0005-general-purpose-direction.md](decisions/0005-general-purpose-direction.md) | 범용 언어 방향 결정과 Phase 0 핸드오프 | v0.1.0 | 결정 기록 / 구현 규범 아님 |
| [decisions/0006-typed-ir-scope.md](decisions/0006-typed-ir-scope.md) | typed HIR/MIR 도입 범위 결정 | v0.1.0 | 결정 기록 / 구현 규범 아님 |
| [decisions/history.md](decisions/history.md) | 완료 단계 이력과 과거 상태 스냅샷 | v0.1.0 | 이력 / 현재 구현 스펙 아님 |

## 보존·리다이렉트 문서

| 문서 | 역할 | 기준 버전 | 상태 / 최신성 |
|---|---|---|---|
| [Pawift-AI-SPEC.md](Pawift-AI-SPEC.md) | 분할 전 단일 스펙 원본 | v0.1.0 | 원본 보존(비정본, 수정 금지); 내용은 분할 문서가 정본 |
| [MANUAL.md](MANUAL.md) | 기존 한국어 매뉴얼 진입점 | v0.1.0 | 리다이렉트 / 본문은 분할 문서로 이전 |
| [STATUS.md](STATUS.md) | 기존 상태 문서 진입점 | v0.1.0 (2026-12-27) | 리다이렉트 / 본문은 `status.md`·`decisions/history.md`로 이전 |

## 상태 요약

- 본 문서들의 기준 버전은 `v0.1.0`이며, 상태 수치는 2027-01-01 갱신 스냅샷(전체 테스트 통과, 빌드 경고 0, Linux x86_64에서 FPC 3.2.2/3.2.4 계열 경고 0 확인, macOS/Windows 실검증은 보류)을 기준으로 한다.
- 구현 변경 후에는 [status.md](status.md)와 해당 책임 문서만 갱신하고, 폐기안·과거 논의는 [decisions/](decisions/README.md)에 격리한다.
