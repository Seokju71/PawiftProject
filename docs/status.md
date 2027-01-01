# Pawift 현황 및 재개 가이드

> 역할: 현재 진행 상태 스냅샷, 남은 과제, 재개 방법, 핵심 파일 맵을 기록
> 기준 버전: v0.1.0 (2026-12-27 스냅샷)
> 연관 문서: [index](index.md), [decisions/history](decisions/history.md), [cli-and-build](cli-and-build.md)

## 1. 현재 상태 요약

- **테스트**: 전체 테스트 통과(`cargo test`, 2027-01-01 갱신: 177개), 빌드 경고 0.
- **FPC 검증**: 생성 코드는 **FPC 3.2.2**와 **3.2.4** 양쪽에서 경고 0 확인(Linux x86_64).
- **플랫폼 표기**: `fpc >= 3.2.2`, `x86_64-linux`를 검증 기준선으로 둔다. macOS/Windows 실검증은 보류(CI에서 macOS 잡 비활성).
- **버전 관리**: git 저장소 초기화. 원격 `https://github.com/Seokju71/PawiftProject`(public), `main` 푸시 완료(2027-01-01 갱신), 로컬 작업 트리 클린.
- **CI**: Linux 레그(`ubuntu-22.04`/`ubuntu-24.04`)만 활성. macOS/Windows 레그는 보류로 주석 처리.

> 위 수치는 2026-12-27 `STATUS.md` 스냅샷이며, 그 이후 변경 사항은 git 이력과 최신 테스트 실행 결과를 기준으로 갱신한다. 완료 단계별 상세 이력은 [decisions/history.md](decisions/history.md)에 보관한다.

## 2. 현재 남은 UB(신뢰 경계)

남은 UB는 전부 **신뢰 경계**로 명시된 것뿐이다: `@effect`/`@pas_effect` 거짓 선언, `@pas` 내부 의미(휴리스틱 스캔을 우회하는 전역 쓰기 포함), 릴리스 빌드의 수치 UB(`--guard`로 완화 가능), 완전한 `Send`/`Sync` 부재, 링버퍼 MPSC 오용. 상세 규칙은 [runtime-constraints.md](runtime-constraints.md)와 [effects-ffi.md](effects-ffi.md)를 참조한다.

## 3. 완료된 개선(2027-01-01)과 남은 과제

완료:
- macOS/Windows 실검증 보류를 CI·문서에 반영한 Linux x86_64 기준선 정리.
- `enum`/`match` 페이로드에서 파생된 `Span`/포인터의 백킹 추적(`E0445`).
- `@pas` 블록 전역 쓰기 탐지: `@realtime`에서는 `E0450`, 일반 함수에서는 `W0451`(경고)+교차 함수 borrow 기록.
- 전역 소유권 모델: `@thread_local`/`@shared` 속성과 `E0453` 검사(직접 접근 금지, `@shared`는 `&g`로 원자 헬퍼에 전달).
- 릴리스 `--guard` 플래그.
- `lib/fs.sw` 파일 읽기/쓰기(Track B, 상태 코드 반환).
- `Result` 비변형 레코드 전환으로 관리형 payload(`Result<String, E>`) 지원, 다중 유닛 구조적 타입 별칭 전역 소유자 규칙으로 교차 유닛 타입 동일성 확보(`lib/fs.sw`는 `Result<String, IoError>` API).
- `?` 전파 연산자(`Result`/`Optional`, 조기 반환, `E0403` 조건부 위치 제한)와 typed IR 도입 범위 결정([decisions/0006](decisions/0006-typed-ir-scope.md)).
- Phase 1a typed HIR/MIR: `src/ir.rs` 데이터 모델 + `src/lower.rs` 하향, `src/emit.rs`가 IR만 소비(호출 대상·표현식/지역 타입·구조적 타입 별칭·모노 본문·상수 메타데이터 내장). `tests/ir.rs` 3개 추가.
- `pawift fmt`는 여전히 트레일링 공백 정리 수준(후속 과제).

범용 언어 방향 결정: [decisions/0005-general-purpose-direction.md](decisions/0005-general-purpose-direction.md)(ARC Track B, FPC+IR 후 C 실험, `Result`/교차 유닛 타입 동일성 우선, Track B 한정 문법 완화, CLI/개발도구 타깃). Phase 0 결과와 Phase 1a 범위는 [decisions/0006-typed-ir-scope.md](decisions/0006-typed-ir-scope.md) 참조.

남은 과제 (우선순위 순):
1. **Phase 1b 교차 유닛 모노모픽화**: 다른 유닛에 정의된 const-generic struct의 타입·생성자·메서드 방출과 모노모픽화를 IR 전역 단계로 정리(현재 교차 유닛 const-generic 메서드는 미해결). 구조적 타입 별칭 전역 소유권 규칙도 IR로 흡수.
2. **const-generic struct 확장**: 메서드 레벨 제네릭(`func m<T>(...)`), interface 구현/`dyn` 적합성, 타입 파라미터 struct(`Box<T>`) — 현재 모두 `E0452`.
3. **동시성 심화**: 전역 공유의 완전한 `Send`/`Sync` 개념, 링버퍼 MPSC.
4. **표준 라이브러리 확장**: 컬렉션/문자열 빌더/테스트 assert 모듈. `fs`는 `Result<String, IoError>` API를 사용한다(비변형 `Result` 레코드).
5. **툴링**: 실질적 포매터, LSP, 패키지 의존성.
6. **Apple Silicon(ARM64)**: `-CfSSE42` 생략은 완료. 남은 것: FPCR 기반 FTZ/DAZ asm, ARM64 실측.

## 4. 재개 방법

```bash
git pull                                      # 다른 환경에서 재개할 때 (원격: Seokju71/PawiftProject)
cargo test                                    # 전체 177개 (FPC 필요: 테스트가 fpc 호출)
cargo test --test borrow --test stage7        # 특정 단계만 빠르게
```

재개 직후 확인할 것: GitHub Actions의 Linux 레그 결과. macOS/Windows 실검증은 보류 상태이며 Phase 3에서 재개한다([decisions/0005](decisions/0005-general-purpose-direction.md)).

- FPC 3.2.2 재검증이 필요하면 Debian 패키지(`fp-compiler/fp-units-*-3.2.2`)를 추출해 `-n` + `-Fu` 경로 shim을 만들 수 있다(이전 작업본은 `/tmp/opencode/fpc322/bin/fpc` — 새 세션/기계에서는 없을 수 있음). 핵심은 `gcc -print-file-name=crtbegin.o` 경로를 `-Fl`로 넣는 것이다.
- 작업 원칙(수직 절단 순서, 골든 테스트, `fpc -Sew` 실측 선행)은 [AGENTS.md](../AGENTS.md) §5를 따른다. 단계별 질의응답으로 범위를 정하고 진행하는 방식이 지금까지의 관행이다.

## 5. 핵심 파일 맵

| 파일 | 내용 |
| :--- | :--- |
| `src/typecheck.rs` | borrow/앨리어싱/dyn 수명/match·평가순서/`@pas` 분석(`E0445`~`E0452`, `W0451`), const 제네릭 모노마이저, 교차 함수 전역 뮤테이션 클로저(`verify_borrow_calls`) |
| `src/ty.rs` | `ParamArray`, `StructMono`, `StructParam`, `ConstValue` 타입 표현, 크기/망글링 |
| `src/ir.rs` | typed HIR/MIR 데이터 모델(해소된 타입·호출 대상·모노 인스턴스·구조적 타입 별칭·상수 메타데이터) |
| `src/lower.rs` | AST + `CheckedProgram` → `ir::Unit` 하향, 별칭/정적 상수 사전 수집 |
| `src/emit.rs` | `ir::Unit`만 소비하는 Free Pascal 방출기(수치 가드, 모노 struct/func/메서드, const 치환) |
| `src/parser.rs` / `src/ast.rs` | `const` 제네릭 파라미터, `TypeExpr::ConstArg` 파싱 |
| `src/main.rs` | fpc 호출 플래그(x86_64에서만 `-CfSSE42`) |
| `runtime/s2p_rt.pas` | TLS thread id, Arena Owner/claim, `rt_guard_*` 헬퍼 |
| `lib/sync.sw` | `RingBufferF32` 스레드 소유권 claim |
| `lib/fs.sw` | Track B 파일 읽기/쓰기(`read_text`/`write_text`, 상태 코드) |
| `tests/borrow.rs` (19), `tests/aliasing.rs` (8), `tests/dyn_lifetime.rs` (6), `tests/concurrency.rs` (5), `tests/stage5.rs` (9), `tests/stage6.rs` (10), `tests/stage7.rs` (11), `tests/ir.rs` (3) | 단계별 신규 테스트 |
| `.github/workflows/ci.yml` | Linux FPC 버전 매트릭스 CI(macOS/Windows 보류) |
