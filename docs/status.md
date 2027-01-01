# Pawift 현황 및 재개 가이드

> 역할: 현재 진행 상태 스냅샷, 남은 과제, 재개 방법, 핵심 파일 맵을 기록
> 기준 버전: v0.1.0 (2026-12-27 스냅샷)
> 연관 문서: [index](index.md), [decisions/history](decisions/history.md), [cli-and-build](cli-and-build.md)

## 1. 현재 상태 요약

- **테스트**: 전체 테스트 통과(`cargo test`, 2027-01-02 갱신: 247개), 빌드 경고 0.
- **FPC 검증**: 생성 코드는 **FPC 3.2.2**와 **3.2.4** 양쪽에서 경고 0 확인(Linux x86_64).
- **플랫폼 표기**: `fpc >= 3.2.2`, `x86_64-linux`를 검증 기준선으로 둔다. macOS/Windows 실검증은 보류(CI에서 macOS 잡 비활성).
- **버전 관리**: git 저장소 초기화. 원격 `https://github.com/Seokju71/PawiftProject`(public), `main` 푸시 완료(2027-01-01 갱신), 로컬 작업 트리 클린.
- **CI**: Linux 레그(`ubuntu-22.04`/`ubuntu-24.04`)만 활성. macOS/Windows 레그는 보류로 주석 처리.

> 위 수치는 2026-12-27 `STATUS.md` 스냅샷이며, 그 이후 변경 사항은 git 이력과 최신 테스트 실행 결과를 기준으로 갱신한다. 완료 단계별 상세 이력은 [decisions/history.md](decisions/history.md)에 보관한다.

## 2. 현재 남은 UB(신뢰 경계)

남은 UB는 전부 **신뢰 경계**로 명시된 것뿐이다: `@effect`/`@pas_effect` 거짓 선언, `@send`/`@sync` 마커의 거짓 선언, 비원자적 공유 메모리 동시 접근(데이터 레이스), `@pas` 내부 의미(휴리스틱 스캔을 우회하는 전역 쓰기 포함), 릴리스 빌드의 수치 UB(`--guard`로 완화 가능), MPMC(다중 소비자) 및 링버퍼 직접 필드 조작. 상세 규칙은 [runtime-constraints.md](runtime-constraints.md)와 [effects-ffi.md](effects-ffi.md)를 참조한다.

## 3. 완료된 개선(2027-01-01)과 남은 과제

완료:
- 표준 라이브러리 최소 실사용 세트: `eprint`/`eprintln` 빌트인(stderr), 표준 `io`(`read_line`/`read_all`), `env`(`arg_count`/`arg`/`args`/`get`/`get_or`), `process`(`exit`), `fs` 확장(`exists`/`create_dir`/`remove_file`/`remove_dir`/`rename`/`current_dir`/`set_current_dir`), `str` 보강(`parse_i64`/`from_i32`/`from_bool`/`join`). `match` scrutinee가 식별자가 아니면 임시 변수에 1회만 평가하도록 Emitter를 수정해 `match io.read_line()` 같은 부수효과 호출의 중복 평가를 제거했다. `tests/practical.rs`(6개)와 `tests/fs.rs` 확장 테스트(1개) 추가.
- P0 `@pas` 축소 기반: 표준 라이브러리 math/str/sync/time/fs/rand의 `@pas`를 `@intrinsic` 선언으로 대체하고, `@cfg(os/arch)` 조건부 선언 필터를 도입.
- 우선순위 2 동시성 메모리 모델·기본 동기화 API: `sync`에 `AtomicOrdering`과 순서 지정 원자 연산(`atomic_load_i32_ord`/`atomic_store_i32_ord`/`atomic_add_i32_ord`/`atomic_cas_i32_ord`/`atomic_exchange_i32`/`atomic_fence`), pthread 기반 `Mutex`/`RwLock`/`Condvar`, `thread_spawn`/`ThreadHandle.join`, bounded blocking `Channel`을 추가했다. 블로킹/락 API는 `@effect(lock/blocking/syscall)`로 `@realtime` 경계에서 `E0301`로 차단되며, `@effect`가 메서드/확장 메서드의 직접 effect로도 전파되도록 타입체커를 보강했다. 런타임 가드의 `rt_depth`/`rt_alloc_count`를 `threadvar`로 바꿔 멀티스레드에서의 누수 오판을 제거했고, `cthreads`와 libc `clock_gettime`/`nanosleep`로 RTL `Math` 유닛 충돌을 피했다. `tests/concurrency.rs`에 순서 지정 원자 연산, E0301 거부, 뮤텍스/조건변수/RW락 멀티스레드 스트레스, 채널 try/close/멀티스레드 E2E 4개를 추가했다.
- P1 FFI/effect/힙 확장: `@opaque struct Handle;` 본문 없는 핸들 타입과 C 전방 선언, `blocking`/`syscall`/`lock` effect의 `@realtime` 전파 차단, `heap_alloc<T>`/`heap_free<T>` 빌트인과 `heap` 표준 모듈(`Box<T>`, `Rc<T>`, `Arc<T>`).
- 우선순위 1 메모리 소유권 안전성: `heap_free<T>`가 해제 전 `Finalize(p^)`로 관리형 필드를 정리하고, 디버그 가드 빌드는 할당 헤더·레지스트리·`$DD` 포이즈닝으로 이중 해제와 해제 후 접근을 탐지한다. `heap_check_access<T>` 빌트인과 `live_blocks`/`live_bytes`/`total_allocs`/`total_frees` 통계를 추가하고, `Box<T>`/`Rc<T>`/`Arc<T>`를 `@opaque`으로 전환해 외부 필드 접근을 차단하며 안전 메서드가 해제 후 접근을 검사한다. `tests/p1.rs`에 3개 회귀 테스트 추가.
- 구조적 소스맵 도입: Emitter가 문장 span 마커를 방출해 `.pas` 줄 범위 → `.sw` span 매핑을 만들고(출력에서는 마커 제거), FPC 진단 역매핑이 매핑을 우선 사용하며 미매핑 보일러플레이트만 기존 폴백을 쓴다.
- C ABI/레이아웃 계약: `@repr(C)` 구조체(`{$packrecords C}`, C 호환 필드 검증 `E0455`)와 `@extern`/`@export` 시그니처 C ABI 검증, `--emit-header <file.h>` C99 헤더 생성, raylib 벤더 타입 `@repr(C)` 적용, C 가변인자 미지원 정책 문서화.
- 증분 빌드 매니페스트 `.pawift/build-manifest`: Pawift/FPC 버전·옵션·include 경로·런타임/유닛 `.pas` 해시·의존성 기반 무효화와 실패 시 미갱신. 릴리스 감사 테스트(`tests/release_audit.rs`)로 `@realtime` 생성 코드의 할당/가드 토큰 부재와 릴리스 바이너리 가드 심볼 부재 검증.
- 상태 축 정리: `docs/state-model.md`에 effect·borrow·alias·가변성·전역 소유권·Send/Sync·ABI 축과 조합 매트릭스를 정리하고 `tests/state_matrix.rs`로 조합 회귀 테스트 추가.
- macOS/Windows 실검증 보류를 CI·문서에 반영한 Linux x86_64 기준선 정리.
- `enum`/`match` 페이로드에서 파생된 `Span`/포인터의 백킹 추적(`E0445`).
- `@pas` 블록 전역 쓰기 탐지: `@realtime`에서는 `E0450`, 일반 함수에서는 `W0451`(경고)+교차 함수 borrow 기록.
- 전역 소유권 모델: `@thread_local`/`@shared` 속성과 `E0453` 검사(직접 접근 금지, `@shared`는 `&g`로 원자 헬퍼에 전달).
- 릴리스 `--guard` 플래그.
- `lib/fs.sw` 파일 읽기/쓰기(Track B, 상태 코드 반환).
- `Result` 비변형 레코드 전환으로 관리형 payload(`Result<String, E>`) 지원, 다중 유닛 구조적 타입 별칭 전역 소유자 규칙으로 교차 유닛 타입 동일성 확보(`lib/fs.sw`는 `Result<String, IoError>` API).
- `?` 전파 연산자(`Result`/`Optional`, 조기 반환, `E0403` 조건부 위치 제한)와 typed IR 도입 범위 결정([decisions/0006](decisions/0006-typed-ir-scope.md)).
- Phase 1a typed HIR/MIR: `src/ir.rs` 데이터 모델 + `src/lower.rs` 하향, `src/emit.rs`가 IR만 소비(호출 대상·표현식/지역 타입·구조적 타입 별칭·모노 본문·상수 메타데이터 내장).
- Phase 1b IR 전역 링크: `lower::link_project()`가 교차 유닛 const-generic struct의 모노 타입·생성자·메서드 인스턴스를 정의 유닛으로 귀속하고, 구조적 타입 별칭 전역 소유권과 전이 `uses` 의존을 IR(`local_type_aliases`/`alias_uses`)에 고정. 소비 유닛에서 요청된 모노 인스턴스는 정의 유닛 재검사 시드(`UnitContext` seeds)로 본문까지 생성. `multiunit.rs`의 `alias_provider`/`skip_type_aliases`/`extra_uses` 제거, `EmitOptions`는 가시성 옵션만 유지. 교차 유닛 const-generic 골든/실행 테스트와 IR 링크 테스트 추가(`tests/ir.rs` 4개, `tests/multiunit.rs` 14개).
- const-generic/타입 파라미터 struct 확장: 메서드 레벨 타입/const 제네릭, 타입 파라미터 struct(`Box<T>`), generic struct의 interface 구현·`dyn` 캐스트(모노 타입별 thunk/vtable, 교차 유닛 포함) 지원. 모노 인스턴스 키를 수령자 타입/const 인수 + 메서드 인수로 확장하고 교차 유닛 시드/`link_project`에 반영. `tests/stage7.rs`(12개), `tests/multiunit.rs`(15개) 검증 확대.
- 표준 라이브러리 제네릭 컬렉션: `lib/core/vec.sw`(`Vec<T>`, `vec_new<T>`)와 `lib/core/map.sw`(`Map<K, V>`, `map_new<K, V>`) 추가. 교차 유닛 제네릭 자유 함수 모노모픽화(`FuncMonoKey` 시드, `ImportedFunc` 제네릭 메타·인스턴스별 effect 전파)와 제네릭 함수/메서드 본문의 함수별 메타데이터(표현식 타입·호출 대상·지역 변수 타입·dyn 캐스트) 분리로 같은 템플릿의 다중 타입 인스턴스(`Vec<i32>`/`Vec<String>`, `Map<i32, String>`/`Map<String, i32>`)가 교차 유닛에서도 올바르게 방출된다. `tests/collections.rs`(3개), `tests/multiunit.rs`(17개) 검증 확대.
- 동시성 심화: 정적 `Send`/`Sync` 타입 능력과 제네릭 제약(`<T: Send>`/`<T: Sync>`, 위반 `E0419`), struct 마커 `@send`/`@sync`, `@shared` 전역의 `Sync` 강제(`E0454`) 및 `@sync` struct의 `@realtime` 공유 접근 허용을 구현. `lib/core/sync.sw`에 1024슬롯 bounded lock-free MPSC `MpscRingBufferF32`(Vyukov sequence 알고리즘, 단일 소비자 claim, `@send @sync`, init/push/pop/available 래퍼)를 추가하고 SPSC `RingBufferF32`도 마커 부여. 단일 스레드 wrap·4생산자/1소비자 멀티스레드 E2E, Send/Sync 제약·교차 유닛 마커·`@shared` `E0454` 테스트 추가(`tests/concurrency.rs` 9개, `tests/multiunit.rs` 18개).
- 표준 라이브러리 확장: `lib/core/str.sw`에 `StringBuilder`(`sb_new`/`sb_from`, `push_byte`/`push_bytes`/`push_str`/`push_i32`, `len`/`is_empty`/`clear`, `build`) 추가, `lib/core/test.sw`에 fail-fast 테스트 단언 모듈(`assert_true`/`assert_false`/`assert_eq_bool`/`assert_eq_i32`/`assert_ne_i32`/`assert_eq_f32`/`assert_near_f32`/`assert_eq_str`/`fail`) 추가. 둘 다 `@cold`이며 `@realtime` 호출은 `E0301`. `tests/stdlib.rs`(3개) 검증 추가.
- 로컬 고정 배열 리터럴 승격 수정: 구조체/확장 메서드, 제네릭 함수, 제네릭 구조체 메서드, 함수 리터럴 본문에도 `_c_*` 상수 승격을 적용하고 이름을 함수별로 고유화(`_c_a_0`, `_c_a_1`)해 메서드 내 `[0, ...]` 리터럴이 `0`으로 방출되던 문제와 동명 로컬 충돌을 해결. `tests/ir.rs`(5개), `tests/stage7.rs`(13개) 검증 확대.
- Parse, Don't Validate 1차 적용: `@opaque struct` 속성(정의 유닛 밖 필드 접근·리터럴 생성 `E0442`, 메서드/전달은 허용)을 언어에 추가하고 `lib/core/params.sw`에 핵심 파라미터 타입 `SampleRate`(`1..=768000`), `FrameCount`(`1..=1048576`), `CutoffHz`(`0 < hz < sr/2`)와 `Result<T, ParamError>` 파서, `@realtime @inline` 접근자를 구현. `@realtime` 경계 규칙은 완화하지 않고 유지하며, 접근자는 `@realtime`에서 동작하고 금지 effect(`E0301`)와 `@opaque` 필드 접근(`E0442`)은 계속 거부됨을 회귀 검증. `tests/params.rs`(5개) 추가.
- 툴링 1차: `pawift lsp` stdio LSP 서버 추가(실제 멀티유닛 타입체커 기반 진단, hover, completion, definition(교차 유닛 포함), documentSymbol, full-document formatting), `src/fmt.rs` 보수적 포매터(2-space 중첩 들여쓰기, trailing 공백/CRLF 정리, 멀티라인 문자열·`@pas` 블록 원문 보존) 도입. VS Code 확장을 LSP 클라이언트로 갱신(진단/호버/완성/정의/개요/포맷팅, 서버 재시작·문서 포맷 명령)하고 문법/스니펫 갱신 후 `.vsix`·TextMate 번들 재빌드. `tests/tooling.rs`(3개) 검증 추가.

- 라이브러리 구조 분리: 표준 라이브러리를 `lib/core/`로 이동하고 `lib/vendor/`를 추가. import 탐색 순서에 `lib/core` → `lib/vendor` → `lib`(레거시/사용자 flat 폴백)를 반영하고 설치·LSP·테스트 경로를 갱신. 첫 벤더 바인딩으로 raylib 5.x C ABI 래퍼(`lib/vendor/raylib.sw`: 타입 9종, 키/플래그/팔레트 상수, 윈도·입력·2D/3D 그리기·텍스처/이미지·색·랜덤·충돌 함수)를 추가. 모든 C 호출은 `@extern(lib: "raylib")` + `@effect(io)`라 `{$linklib raylib}`가 방출되고 `@realtime` 호출은 `E0301`이며, 팔레트/rgba 도우미만 순수 `@realtime`이다. `tests/vendor.rs`(3개)로 타입체크/링크 지시자/effect 경계/실제 raylib 링크 E2E(미설치 시 스킵)를 검증하고 설치 테스트에 core 모듈 import를 추가.

범용 언어 방향 결정: [decisions/0005-general-purpose-direction.md](decisions/0005-general-purpose-direction.md)(ARC Track B, FPC+IR 후 C 실험, `Result`/교차 유닛 타입 동일성 우선, Track B 한정 문법 완화, CLI/개발도구 타깃). Phase 0 결과와 Phase 1a 범위는 [decisions/0006-typed-ir-scope.md](decisions/0006-typed-ir-scope.md) 참조.

남은 과제 (우선순위 순):
1. **툴링**: 패키지 의존성(`pawift.toml` 의존성+락). 포매터·LSP·VS Code 연동은 1차 완료.
2. **Apple Silicon(ARM64)**: `-CfSSE42` 생략은 완료. 남은 것: FPCR 기반 FTZ/DAZ asm, ARM64 실측.

표준 라이브러리는 `Vec<T>`/`Map<K, V>` 제네릭 컬렉션, `fs`(텍스트 I/O + 디렉터리/경로 조작), `env`/`io`/`process`(CLI 실사용), `sync`(SPSC/MPSC 링버퍼, `Send`/`Sync`, 순서 지정 원자 연산, Mutex/RwLock/Condvar/ThreadHandle/Channel), `StringBuilder`, `test` 단언 모듈, `params` 검증 타입까지 완료.

## 4. 재개 방법

```bash
git pull                                      # 다른 환경에서 재개할 때 (원격: Seokju71/PawiftProject)
cargo test                                    # 전체 247개 (FPC 필요: 테스트가 fpc 호출)
cargo test --test borrow --test stage7        # 특정 단계만 빠르게
```

재개 직후 확인할 것: GitHub Actions의 Linux 레그 결과. macOS/Windows 실검증은 보류 상태이며 Phase 3에서 재개한다([decisions/0005](decisions/0005-general-purpose-direction.md)).

- FPC 3.2.2 재검증이 필요하면 Debian 패키지(`fp-compiler/fp-units-*-3.2.2`)를 추출해 `-n` + `-Fu` 경로 shim을 만들 수 있다(이전 작업본은 `/tmp/opencode/fpc322/bin/fpc` — 새 세션/기계에서는 없을 수 있음). 핵심은 `gcc -print-file-name=crtbegin.o` 경로를 `-Fl`로 넣는 것이다.
- 작업 원칙(수직 절단 순서, 골든 테스트, `fpc -Sew` 실측 선행)은 [AGENTS.md](../AGENTS.md) §5를 따른다. 단계별 질의응답으로 범위를 정하고 진행하는 방식이 지금까지의 관행이다.

## 5. 핵심 파일 맵

| 파일 | 내용 |
| :--- | :--- |
| `src/typecheck.rs` | borrow/앨리어싱/dyn 수명/match·평가순서/`@pas` 분석(`E0445`~`E0454`, `W0451`), `Send`/`Sync` 타입 능력, const 제네릭 모노마이저, 교차 함수 전역 뮤테이션 클로저(`verify_borrow_calls`) |
| `src/ty.rs` | `ParamArray`, `StructMono`, `StructParam`, `ConstValue` 타입 표현, `StructDef` `@send`/`@sync`/`@opaque` 플래그, 크기/망글링 |
| `src/ir.rs` | typed HIR/MIR 데이터 모델(해소된 타입·호출 대상·모노 인스턴스·구조적 타입 별칭·상수 메타데이터) |
| `src/lower.rs` | AST + `CheckedProgram` → `ir::Unit` 하향, 별칭/정적 상수 사전 수집, `link_project` 전역 모노/별칭 소유권 귀속 |
| `src/emit.rs` | `ir::Unit`만 소비하는 Free Pascal 방출기(수치 가드, 모노 struct/func/메서드, const 치환) |
| `src/parser.rs` / `src/ast.rs` | `const` 제네릭 파라미터, `TypeExpr::ConstArg` 파싱 |
| `src/main.rs` | fpc 호출 플래그(x86_64에서만 `-CfSSE42`), CLI 명령(`lsp`/`fmt` 포함) |
| `src/fmt.rs` | 소스 포매터(`format_source`) |
| `src/lsp.rs` | stdio LSP 서버(JSON-RPC, 진단/hover/completion/definition/symbol/formatting) |
| `runtime/s2p_rt.pas` | TLS thread id, Arena Owner/claim, `rt_guard_*` 헬퍼 |
| `lib/core/sync.sw` | SPSC `RingBufferF32`, MPSC `MpscRingBufferF32`(Vyukov sequence, `@send @sync`), atomic helpers |
| `lib/core/str.sw` | `@cold` 문자열 유틸, `ParseError`, `StringBuilder` |
| `lib/core/test.sw` | `@cold` fail-fast 테스트 단언(`assert_*`, `fail`) |
| `lib/core/params.sw` | `@opaque` 검증 DSP 파라미터(`SampleRate`/`FrameCount`/`CutoffHz`)와 파서 |
| `lib/vendor/raylib.sw` | raylib 5.x C ABI 래퍼(`@extern`+`@effect(io)`, `{$linklib raylib}`) |
| `lib/core/fs.sw` | Track B 파일 읽기/쓰기와 디렉터리/경로 조작(`read_text`/`write_text`/`exists`/`create_dir`/`remove_*`/`rename`/`current_dir`/`set_current_dir`) |
| `lib/core/env.sw` / `io.sw` / `process.sw` | Track B CLI 실사용 모듈(인자·환경 변수, 표준 입력, 종료 코드) |
| `lib/core/vec.sw` / `lib/core/map.sw` | Track B 제네릭 컬렉션 `Vec<T>` / 선형 스캔 `Map<K, V>` |
| `tests/borrow.rs` (19), `tests/aliasing.rs` (8), `tests/dyn_lifetime.rs` (6), `tests/concurrency.rs` (9), `tests/stage5.rs` (9), `tests/stage6.rs` (10), `tests/stage7.rs` (13), `tests/ir.rs` (5), `tests/multiunit.rs` (18), `tests/collections.rs` (3), `tests/stdlib.rs` (3), `tests/params.rs` (5), `tests/tooling.rs` (3), `tests/vendor.rs` (3) | 단계별 신규 테스트 |
| `.github/workflows/ci.yml` | Linux FPC 버전 매트릭스 CI(macOS/Windows 보류) |
