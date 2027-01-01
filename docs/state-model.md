# 상태 축과 조합 검증

> 역할: Pawift 정적 검사 모델을 직교하는 상태 축으로 정리하고, 축 간 조합 회귀 테스트 매트릭스를 제공
> 기준 버전: v0.1.0 (2027-01-01 갱신)
> 연관 문서: [index](index.md), [memory-model](memory-model.md), [effects-ffi](effects-ffi.md), [runtime-constraints](runtime-constraints.md), [diagnostics](diagnostics.md)

## 1. 직교 상태 축

Pawift의 검사기는 하나의 거대한 상태가 아니라, 서로 다른 축을 독립적으로 추적한 뒤 호출 경계·분기 합류에서 합칩니다.

| 축 | 값 | 전이/합류 규칙 | 대표 진단 |
| :--- | :--- | :--- | :--- |
| Effect | `Alloc`, `StringOp`, `Exception`, `Io`, `none` | 함수 직접 effect + `@pas_effect` + 호출 그래프 전이 폐쇄의 합집합. `@realtime` 경계에서 금지 effect 차단 | `E0301`, `E0450` |
| Realtime 여부 | `@realtime`, 일반(`@cold` 포함) | `@realtime`에서 비-`@realtime` 호출·`dyn`/함수 포인터 호출 차단. `defer`는 인라인 정리 | `E0301` |
| 소유권/빌림 | 값 타입, `Span<T>`, `c_str` 포인터, `Arena` 할당, `dyn I` | 어휘적 마지막 사용까지 live. 루프 본문 사용은 루프 전체 live, 지연 `defer`는 블록 종료 기준. 백킹 변이·호출 경계 전역 변이와 겹치면 거부 | `E0445`, `E0447`, `E0448` |
| 가변성 | `let`(불변), `var`/`inout`, `mutating` 수령자 | 불변 위치 쓰기·`mutating` 호출 거부. `match let`은 불변 0복사 바인딩 | `E0411`, `E0427`, `E0428` |
| 앨리어싱 | 루트 변수 + 필드 경로, 인덱스 와일드카드 | 한 호출에서 겹치는 두 `inout`, `const`+`inout`, 수령자+`inout` 거부. 인덱스 세그먼트는 보수적 겹침 | `E0446` |
| 크기/복사 | 64B 이하, 64B 초과 | 64B 초과 lvalue 암묵 복사·값 전달 거부. `const`/`inout`/`copy` 또는 RVO만 허용 | `E0404`, `E0405` |
| 전역 소유권 | `@thread_local`, `@shared`, 미주석 | `@realtime` 접근은 주석 필수. `@shared`는 `Sync` 타입만 허용, 스칼라 직접 접근 금지 | `E0453`, `E0454` |
| 동시성 능력 | `Send`, `Sync` | 기본 타입 규칙 + `@send`/`@sync` struct 마커. 제네릭 제약은 모노모픽화 후 검사 | `E0419` |
| 탈출구/신뢰 경계 | `unsafe`, `@pas`, `@extern`, `@effect`, `@pas_effect` | 명시 계약 없이는 거부. `@pas` 토큰 스캔·전역 쓰기 탐지는 보조 검사이며 거짓 선언은 UB | `E0433`, `E0437`, `E0450`, `W0451` |
| ABI 레이아웃 | 스칼라/Ptr/`@repr(C)` struct, 비-C 타입 | `@extern`/`@export` 시그니처와 `@repr(C)` 필드는 C 호환 타입만 허용 | `E0455` |

### 1.1 진단 우선순위(요약)

한 표현식/문장이 여러 축을 위반하면 다음 순서로 먼저 보고하는 것을 의도합니다.

1. 이름/타입/제약 해석 (`E0401`, `E0403`, `E0419`, `E0452`, `E0455`)
2. effect·realtime 경계 (`E0301`, `E0450`, `E0453`)
3. 소유·빌림·앨리어싱·가변성 (`E0445`–`E0448`, `E0446`, `E0411`, `E0427`)
4. 크기/복사 (`E0404`, `E0405`)
5. 경고 (`W0430`, `W0431`, `W0451`)

## 2. 조합 회귀 테스트 매트릭스

`tests/state_matrix.rs`가 축 조합을 고정하고, 나머지는 기존 단계별 테스트가 담당합니다.

| 조합 | 기대 | 테스트 |
| :--- | :--- | :--- |
| Effect × Realtime × 관리형 값 | `String`/`[T]`는 `@realtime`에서 `E0301` | `axis_effect_managed_values_forbidden_in_realtime` |
| Effect × `Result`/`Optional` | 힙 없는 `Result`/`?`는 `@realtime` 허용 | `axis_effect_result_and_optional_are_realtime_safe` |
| `defer` × Realtime/일반 | `@realtime` defer는 인라인(try 없음), 일반은 `try..finally` | `axis_defer_realtime_inlines_and_cold_uses_try_finally` |
| `Span`/`Arena` × borrow × defer | 마지막 사용 후 reset/defer reset 허용, live 중 reset은 `E0445` | `axis_arena_span_borrow_and_defer_reset_allowed` |
| `match let` × 스크루티니 변이 | live 바인딩 중 변이 `E0448` | `axis_borrow_match_binding_blocks_scrutinee_mutation` |
| `dyn I` × 스코프 수명 | 백킹 스코프 종료 후 사용 `E0447` | `axis_borrow_dyn_backing_scope_lifetime` |
| `inout` × 필드 경로 앨리어싱 | 같은 필드/겹치는 경로 `E0446`, 서로 다른 필드 허용 | `axis_alias_inout_overlap_vs_disjoint_fields` |
| 전역 소유권 × `@realtime` | 미주석 `E0453`, `@thread_local` 허용, 비-`Sync` `@shared` `E0454` | `axis_global_ownership_and_realtime_access` |
| `@pas_effect`/`@pas` × effect/전역 | effect 누수 `E0301`, `@realtime` 전역 쓰기 `E0450` | `axis_pas_effect_and_global_write_contracts` |
| 제네릭 제약 × `Send`/`Sync` | `String`을 `Sync` 제약에 전달 시 `E0419`, 스칼라 허용 | `axis_send_sync_generic_constraint_matrix` |

관련 기존 테스트: `tests/borrow.rs`, `tests/aliasing.rs`, `tests/dyn_lifetime.rs`, `tests/concurrency.rs`, `tests/twotrack.rs`, `tests/multiunit.rs`.
