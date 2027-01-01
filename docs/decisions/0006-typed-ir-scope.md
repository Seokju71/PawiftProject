# 0006. typed HIR/MIR 도입 범위

> 역할: 범용화 Phase 0의 "typed HIR/MIR 도입 범위 결정" 기록과 후속 구현 핸드오프
> 기준 버전: v0.1.0 (2027-01-01 결정)
> 연관 문서: [decisions README](README.md), [0005-general-purpose-direction](0005-general-purpose-direction.md), [architecture](../architecture.md), [status](../status.md)

## 배경

현재 파이프라인은 AST → 타입체커(부수 효과 있는 `CheckedProgram`의 span 키 맵: `expr_types`, `call_targets`, `local_types`, `mono_instances`, `struct_monos`, `mono_method_instances` 등) → 문자열 방출기(`src/emit.rs`)다. Phase 0에서 다음 한계가 실제 버그로 드러났다.

- 방출기가 타입을 쓰기 전에 별도로 다시 수집해야 한다(`collect_array_type`, `type_alias_names`, `res_types`/`opt_types` 맵).
- 구조적 타입 별칭이 유닛별로 따로 선언되어 동일 소스 타입이 FPC에서 다른 타입이 되었다(Phase 0에서 전역 소유자 규칙으로 임시 해결).
- const-generic struct의 모노모픽화와 메서드 방출이 "현재 유닛 AST에 struct 선언과 메서드 본문이 존재"한다는 가정에 의존해 교차 유닛에서 실패한다.
- FPC 의미론(variant record의 관리형 타입 제약, 대소문자 무시, 유닛별 타입 정체성)이 AST 방출 코드에 직접 스며들어 있다.

## 결정

Phase 1에서 **typed HIR/MIR(이하 typed IR)**을 단계적으로 도입한다. 범위는 다음과 같이 제한한다.

1. **Phase 1a — IR 데이터 모델과 하향(lowering)**
   - 타입체크 이후 AST + `CheckedProgram`을 한 번만 typed IR로 하향한다. IR에는 해소된 호출 대상, 인스턴스화된 제네릭/모노 타입, 구조적 타입 별칭, 유닛 간 의존이 명시적으로 들어간다.
   - FPC 방출기는 IR만 소비하도록 포팅한다. 기존 타입·효과·borrow 검사는 타입체커에 남기고 IR는 그 결과를 소비한다.
   - 기존 골든 테스트가 통과해야 하며, 방출 텍스트가 의도치 않게 바뀌면 골든을 갱신하고 이유를 기록한다.
2. **Phase 1b — 모노모픽화와 유닛 경계 정리**
   - 제네릭 함수/const-generic struct/메서드의 모노모픽화를 IR 빌더에서 전역 단위로 수행한다. 교차 유닛 const-generic struct의 타입·생성자·메서드 방출을 IR가 담당한다.
   - 구조적 타입 별칭의 전역 소유자 규칙을 IR 수준으로 흡수해 방출기의 임시 맵/후처리를 제거한다.
3. **Phase 1c — 후속 백엔드/패스의 기반**
   - FPC 방출기는 typed IR의 첫 소비자로 유지한다. 이후 C 백엔드 실험과 간단한 최적화 패스는 같은 IR 위에서 수행한다.

### 초기 범위에서 제외

- 최적화 패스, IR 직렬화/외부 ABI, incremental compilation 캐시.
- effect/borrow 검사 로직의 IR 이전(당분간 타입체커에 유지).
- 새로운 언어 기능(제네릭 타입 파라미터·클로저 등)은 Phase 1 기능 작업에서 다루며, IR 도입과 동시에 설계하지 않는다.

## 진행 현황

### Phase 1a 완료 (2027-01-01)

- `src/ir.rs`: typed IR 데이터 모델 추가.
  - `ir::Unit`이 선언·타입 정의·모노모픽 인스턴스·함수 리터럴·구조적 타입 별칭·정적 상수 목록을 소유한다.
  - 각 `ir::Expr` 노드는 해소된 타입(`ExprMeta.ty`), 호출 대상(`call_target`), `@realtime` 호출 여부, `dyn` 캐스트, 암묵적 Optional 래핑, 로컬 배열/바이트 문자열 상수 참조를 직접 보관한다.
  - 각 `ir::Stmt::Let`/`Var`/`For`는 지역 타입을 직접 보관해 방출기의 `local_types`/`local_decl_types` 이중 조회를 제거했다.
  - `ir::MonoInstance`/`MonoMethodInstance`가 하향된 본문과 const 치환 맵을 직접 들고 있어 방출기가 AST 선언을 역검색하지 않는다.
  - 구조적 타입 별칭 수집을 `src/lower.rs`의 `AliasCollector`로 이동하고 `ir::Unit::type_alias_names()`로 노출해 `emit`의 `collect_all_types`/`collect_array_type` 재수집을 제거했다.
- `src/lower.rs`: AST + `CheckedProgram`을 한 번 하향하는 `lower()` 구현. 바이트 문자열/로컬 배열 상수 목록도 하향 시점에 IR에 고정한다.
- `src/emit.rs`: `emit(&ir::Unit, &Interner, &EmitOptions)`로 포팅. `CheckedProgram`·span 키 맵·타입 재수집이 방출기에서 완전히 제거됐다. 기존 골든 출력은 바이트 단위로 유지된다.
- `src/multiunit.rs`/`src/lib.rs`: 유닛별로 한 번 `lower()`한 뒤 `type_alias_names()`와 `emit_with_options()`에 동일 IR을 전달한다.
- 새 테스트 `tests/ir.rs`(3개): 호출 대상·표현식 타입 해소, 모노 인스턴스 본문/const 치환/타입 별칭 사전 계산, 로컬 배열 상수 메타데이터 검증.

### Phase 1b 완료 (2027-01-01)

- 교차 유닛 const-generic struct/메서드: 소비 유닛이 요청한 모노 인스턴스(`struct_monos`/`mono_method_instances`)를 `multiunit.rs`가 수집해 정의 유닛 `UnitContext` 시드(`seeded_struct_monos`/`seeded_mono_methods`)로 전달하고, 정의 유닛 재검사에서 본문·효과를 해당 유닛 문맥으로 생성한다. `lower::link_project()`가 전역 IR 단계에서 모노 타입·생성자·메서드를 정의 유닛으로 귀속하고 소비 유닛의 중복 인스턴스를 제거한다.
- 구조적 타입 별칭 전역 소유자 규칙을 IR로 흡수: `ir::Unit::local_type_aliases`와 `alias_uses`를 전역 링크 단계에서 확정하고, 방출기는 이 정보만으로 타입 선언과 `uses`를 결정한다. `multiunit.rs`의 `alias_provider`/`skip_type_aliases`/`extra_uses`와 `EmitOptions`의 임시 필드를 제거했다.
- 교차 유닛 const-generic struct의 생성자 프로토타입을 소유 유닛 인터페이스에 방출해 소비 유닛이 동일 FPC 타입·생성자·메서드를 사용하도록 했다.
- 새 테스트: IR 전역 링크 소유권(`tests/ir.rs` 4번째), 교차 유닛 const-generic struct 모노 타입·생성자·메서드 FPC 실행(`tests/multiunit.rs` 14번째).

## 이유와 트레이드오프

- 문자열 방출기 위에 기능을 계속 얹으면 교차 유닛 모노·제네릭 컬렉션·C 백엔드가 모두 같은 구조적 한계에 부딪힌다. Phase 0에서 확인한 실제 결함이 근거다.
- 전면 재작성 대신 "타입체크 이후 하향 + 기존 방출기 포팅"으로 절단해 테스트 173개를 안전망으로 유지한다.
- IR을 내부 전용으로 두어 공개 안정성 부담을 피하고, FPC 방출 골든 테스트와 `fpc -Sew` 검증을 유지한다.

## 핸드오프

- Phase 0 완료 기준: `Result` 비변형 레이아웃 + 관리형 payload, 구조적 타입 별칭 전역 소유자 규칙, `?` 전파 연산자.
- Phase 1a 완료 기준: `cargo test` 177개 통과(FPC 포함), `make examples` 11개 통과, 골든 출력 변경 없음.
- Phase 1b 완료 기준: `cargo test` 178개 통과(FPC 포함), 교차 유닛 const-generic struct 모노 타입·생성자·메서드 방출 및 전역 별칭 소유권이 IR 링크 단계에 고정됨.
- 검증 원칙: 새 기능 추가 시 골든 갱신 근거 기록, `fpc -Sew` 경고 0 유지.
