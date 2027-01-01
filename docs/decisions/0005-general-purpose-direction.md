# 0005. 범용 언어 방향과 핸드오프

> 역할: DSP 특화 언어에서 범용 언어로 확장하기 위한 전략 결정 기록과 후속 작업 핸드오프
> 기준 버전: v0.1.0 (2027-01-01 결정)
> 연관 문서: [decisions README](README.md), [status](../status.md), [architecture](../architecture.md), [memory-model](../memory-model.md)

## 배경

Pawift는 `@realtime`(Track A)과 일반/`@cold`(Track B) 투트랙, 정적 effect·borrow·Span 검사, FPC 백엔드로 실시간 DSP에 특화되어 있다. 범용 언어로 확장하려는 요구가 제기되어 2027-01-01 질의응답으로 방향을 결정했다.

현재 범용화의 핵심 병목(실측/조사):
- FPC variant record 제약으로 `Result<String, E>`가 컴파일되지 않아 `lib/fs.sw`도 out-param+상태 코드로 우회한다.
- 교차 유닛 `Result`/제네릭 반환 타입이 유닛마다 별도 `TRes_*`를 방출해 타입이 불일치한다(예: `main`에서 `fs`의 `Result` 반환 사용 시 FPC "Incompatible types").
- 타입 파라미터 struct(`Box<T>`), 메서드 레벨 제네릭, 제네릭 인터페이스가 `E0452`로 막혀 있어 일반 컬렉션 stdlib를 만들 수 없다.
- 소유 힙 타입(`Box`/`Vec`/`Map`), 스레드/채널, 실질적 포매터/LSP/패키지 관리자가 없다.

## 결정 (질의응답 결과)

1. **메모리 모델**: Track B는 **ARC 기반 관리형 힙**으로 확장한다(`Box<T>`, `Rc<T>`, `Arc<T>`, `Weak<T>`). Track A는 기존 0-할당(`Span`/`Arena`/`Ptr`)을 유지한다.
   - 이유: FPC의 문자열/인터페이스 참조 카운트 메커니즘과 결이 맞고, 추적 GC 없이 "GC 없는 시스템/DSP 언어" 정체성을 유지할 수 있다. 순환은 `Weak<T>`로 명시 해결한다.
2. **백엔드**: 당분간 **FPC 유지 + typed HIR/MIR 도입**, IR 안정화 후 **C 백엔드를 실험적으로 추가**한다.
   - 이유: 지금 백엔드를 갈아엎는 비용이 크고, FPC가 Windows/macOS/ARM64 코드젠을 대신 제공한다. 다만 Pascal 의미론 누수(variant record, 대소문자 무시, 유닛별 타입 동일성)는 IR 계층에서 흡수해야 한다.
3. **Phase 0 첫 기술 과제**: **`Result` 레이아웃 재설계 + 교차 유닛 타입 동일성**을 먼저 한다.
   - 이유: 모든 stdlib와 제네릭 컬렉션의 전제이며, 현재 실제로 컴파일이 실패하는 지점이다.
4. **Grammar Diet**: **Track B 한정 단계적 완화**. 우선순위는 캡처 클로저 → `for-in` 컬렉션 프로토콜 → `if`/`match` 식 → 튜플/기본 인자. Track A의 금지는 유지한다.
   - 이유: 편의성은 일반 코드에서 필요하지만, `@realtime`의 정적 보장(할당 0, 캡처 금지)을 깨지 않기 위해서다.
5. **첫 타깃 도메인**: **CLI/개발도구**. macOS/Windows 실검증은 **Phase 3 생태계 단계에서 복원**한다.
   - 이유: 파일·문자열·컬렉션·테스트가 핵심이라 현재 로드맵과 정렬되며, 플랫폼 검증은 stdlib/패키지가 갖춰진 뒤에 재개하는 편이 효율적이다.

## 단계별 로드맵

- **Phase 0**: `Result` 레이아웃(관리형 payload 지원) + `?` 전파 연산자 설계, 교차 유닛 타입 동일성(유닛 한정 타입 이름/공유 `Result` 타입), typed HIR/MIR 도입 범위 결정.
- **Phase 1**: 타입 파라미터 struct/enum + 메서드 제네릭, `Box<T>`/`Vec<T>`/`Map<K,V>`/`StringBuilder`, UTF-8 문자열/포맷, Track B 전용 복사 규칙 완화, 캡처 클로저·for-in.
- **Phase 2**: allocator 계층 + ARC, OS 모듈(env/args/dir/process/fs 확장), 스레드/뮤텍스/채널, `Send`/`Sync`, 증분 컴파일.
- **Phase 3**: 패키지 매니저(`pawift.toml` 의존성+락), 실질적 포매터, LSP, 테스트 프레임워크/문서 생성, Windows→macOS→ARM64 CI 복원.
- **Phase 4**: Dogfooding 기준: "`@pas` 0줄로 작성된 비-DSP CLI 앱이 의존성·테스트를 갖추고 Linux+다른 OS에서 빌드·실행된다."

## 진행 상황 (Phase 0 첫 과제 완료)

- `Result`를 FPC 비변형 레코드(`IsOk`/`Ok_`/`Err_`)로 변경하고 생성자를 `Default(T)` 초기화하도록 수정 → `Result<String, E>` 등 관리형 payload 지원. `size_of`도 새 레이아웃에 맞춤.
- 다중 유닛 구조적 타입 별칭(`Result`/`Optional`/`Span`/`Ptr`/고정·동적 배열/함수 포인터)에 전역 소유자 규칙 도입: 먼저 필요한 유닛이 선언하고 이후 유닛은 재선언을 건너뛰고 `uses`에 소유자를 추가(전이 의존 포함). `lib/fs.sw`를 `Result<String, IoError>` API로 되돌림.
- 테스트: `tests/multiunit.rs::mu_cross_unit_managed_result_type_identity`(직접/전이 유닛 + 관리형 Result 반환·로컬 생성, FPC 실행까지), `tests/fs.rs` Result 기반으로 갱신.
- `?` 전파 연산자 구현: `Result<T,E>`(같은 오류 타입 반환 함수)와 `T?`(Optional 반환 함수)에서 성공/`some` 값 추출, 실패 시 `err(e)`/`none`으로 조기 반환. `&&`/`||`/`??` 우변은 `E0403`으로 금지. `@realtime`·조기 반환 시 `defer` 정리 지원. 테스트 `tests/try_propagate.rs`(5개).
- typed IR 도입 범위 결정: [0006-typed-ir-scope.md](0006-typed-ir-scope.md).
- Phase 1a typed HIR/MIR 구현 완료: `src/ir.rs` 데이터 모델 + `src/lower.rs` 하향, `src/emit.rs`는 IR만 소비(호출 대상/표현식 타입/지역 타입/별칭/모노 본문 내장). 자세한 내용은 [0006-typed-ir-scope.md](0006-typed-ir-scope.md).
- 다음 작업: Phase 1b 교차 유닛 모노모픽화·별칭 소유권 정리, 그 후 Phase 1 제네릭 타입(`Box<T>`)·컬렉션.

## 결과와 주의점

- Track B 코드가 ARC와 관리형 컬렉션을 쓰더라도 Track A 경계(`E0301`, `@realtime`에서 `Box`/클로저 금지)는 그대로 유지한다.
- `Result` 재설계는 기존 `Result<T,E>` 레이아웃/ABI와 `match` 방출, 테스트 스냅샷에 영향을 준다. 마이그레이션 테스트를 함께 추가한다.
- FPC variant record 제약은 `Optional<String>`/`dyn I` 등 다른 관리형 유니온에도 해당할 수 있으므로 같은 레이아웃 전략으로 함께 해결한다.
- 세부 설계는 추가 질의응답으로 결정한다(예: `?` 연산자 문법, `Rc`/`Arc` 원자성 기본값, HIR 범위).

## 핸드오프(다음 세션)

- 현재 기준선: `main` 커밋 `9d55ee5`(2027-01-01), 테스트 168개 통과, 예제 11개 통과, Linux x86_64/FPC 3.2.2·최신 CI만 활성.
- 먼저 읽을 문서: [status.md](../status.md), [types.md](../types.md)(§6 `Result`), [memory-model.md](../memory-model.md), [architecture.md](../architecture.md)(파이프라인), [diagnostics.md](../diagnostics.md).
- Phase 0 착수 지점:
  - `src/ty.rs`의 `Type::Result`/`Optional` 레이아웃과 `pascal_type()` — variant record 방출을 태그+비변형 레코드(또는 포인터 간접)로 바꿀 위치.
  - `src/emit.rs`의 `TRes_*`/`TOpt_*` 타입/생성자/`match` 방출 — 유닛 간 공유 타입 이름 규칙.
  - `src/multiunit.rs`의 `ImportedUnit`/`CheckedProgram` 전달 — 교차 유닛 `Result`/제네릭 타입 동일성.
  - 테스트: `tests/topaz_ideas.rs`, `tests/strings.rs`, `tests/multiunit.rs`, `tests/fs.rs`의 `Result`/교차 유닛 케이스에 관리형 payload 회귀 테스트 추가.
- 작업 원칙: [AGENTS.md](../../AGENTS.md) §5(수직 절단, 골든 테스트, `fpc -Sew` 실측 선행), 기능별 질의응답으로 범위 확정.
