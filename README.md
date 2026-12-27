# Pawift

Swift 스타일의 간결한 문법을 **Free Pascal 네이티브 바이너리**로 컴파일하는 정적 타입 트랜스파일러이자 실시간 DSP 언어입니다. Rust로 구현된 컴파일러(렉서 → 파서 → 타입체커 → Pascal 방출기)가 `.sw` 소스를 `{$mode objfpc}{$H+}` Pascal로 변환하고 FPC를 호출해 실행 파일을 만듭니다.

## 투트랙(Two-Track) 설계

언어는 두 영역의 요구를 효과 시스템으로 분리합니다.

- **Track A — `@realtime`** (실시간 DSP / 게임 핫 경로): 할당 0 — `Alloc | StringOp | Exception | Io` 효과를 정적으로 차단(`E0301`)하고 디버그 빌드에서는 `RealtimeGuard`가 런타임에 이중 검증합니다. 고정 폭 수치, `Span<T>`, `Arena` 스크래치 할당, `@align`, FTZ/DAZ가 기본입니다.
- **Track B — 일반 / `@cold`** (초기화·로딩·툴링·로직): 문법적 슈가와 편의성을 우선합니다 — `String`, 동적 배열과 최소 컨테이너 API, `Result<T, E>`, `Optional` + `??`, `let` 지연 초기화 등.

그 외에도 Span 무효화(`E0445`, 교차 함수 전역 백킹 뮤테이션 포함), `inout` 앨리어싱(`E0446`), `dyn` 수명(`E0447`), 스레드 소유권 가드, `match` 스크루티니 뮤테이션(`E0448`), 평가 순서(`E0449`), `@pas` 탈출구 스캔(`E0450`)까지 정적 검사로 강제합니다. const 제네릭(`<const N: i32>`)과 그 struct의 메서드도 지원합니다.

## 요구 사항

- **Rust** (`cargo`) — 컴파일러 빌드
- **Free Pascal** `fpc >= 3.2.2` — 코드 생성 백엔드
- 플랫폼: **Linux x86_64**, **macOS Intel(x86_64)** (Apple Silicon은 아직 미지원)

## 빌드 및 설치

```bash
make build      # 디버그 컴파일러 (target/debug/pawift)
make release    # 릴리스 컴파일러 (target/release/pawift)
make install    # ~/.pawift 에 설치 (PREFIX=<dir> 로 변경 가능)
make test       # 전체 테스트 스위트 (cargo test, 158개)
make examples   # examples/ 샘플 실행
```

## 빠른 시작

```swift
struct Arr<const N: i32> {
  data: [f32; N];
  @realtime
  func sum() -> f32 {
    var s: f32 = 0.0f32;
    for i: i32 in 0..<N { s = s + data[i]; }
    return s;
  }
}

func main() -> i32 {
  var buf: [f32; 4] = [1.0f32, 2.0f32, 3.0f32, 4.0f32];
  var a: Arr<4> = Arr<4>(data: buf);
  if a.sum() == 10.0f32 { return 0; }
  return 1;
}
```

```bash
pawift run main.sw        # 빌드하고 실행 (디버그: RealtimeGuard 활성)
pawift build main.sw      # 네이티브 바이너리 생성
pawift build main.sw --release --emit-pas   # 릴리스로 .pas만 방출
pawift check main.sw      # 타입체크 + @realtime 효과 검증만
```

## CLI

| 명령 | 설명 |
|---|---|
| `init [name] [--lib]` | 새 Pawift 프로젝트 생성 (`pawift.toml` + `src/`) |
| `build [file.sw]` | `.sw` 또는 프로젝트를 네이티브 바이너리로 컴파일 (`--debug`/`--release`/`--emit-pas`/`-I`/`-o`) |
| `run [file.sw] [-- args...]` | 빌드 후 실행 |
| `check [file.sw]` | 타입체크와 `@realtime` 효과 검증만 수행 |
| `test [file.sw]` | 테스트 파일 빌드·실행 (RealtimeGuard 활성) |
| `fmt [--check] [path]` | `.sw` 소스 포맷 |
| `clean [--all]` | 빌드 산출물(`.pawift/`) 제거 |
| `install [--prefix <dir>]` | 컴파일러·런타임·표준 라이브러리를 설치 (기본 `~/.pawift`) |
| `version` / `help` | 버전/도움말 |

## 예제

`examples/`에 11개의 실행 가능한 샘플이 있습니다: 기본 문법(ex01), struct·mutating 메서드·제네릭·확장(ex02), interface·`dyn` 디스패치(ex03), `Optional`/`Result`(ex04), 실시간 DSP(ex05), `@cold` 브리지(ex06), 다중 유닛(ex07), 문자열(ex08), 프리셋 파서(ex09), DSP 수학(ex10), 언어 기능 모음(ex11). `make examples`로 한 번에 실행할 수 있습니다.

## 프로젝트 구조

```
src/        Rust 컴파일러 (lexer, parser, typecheck, emit, multiunit, main)
runtime/    s2p_rt.pas — 런타임 (Arena, Span/DynArray 헬퍼, 수치 가드, RealTimeGuard)
lib/        표준 라이브러리 .sw 모듈 (math, str, sync, time, rand, fixed_str, fixed_map)
examples/   실행 가능한 샘플 11개
tests/      골든·부정·E2E 테스트 (단계별: borrow, aliasing, dyn_lifetime, concurrency, stage5~7 등)
editors/    VS Code 확장 및 TextMate/Geany 문법 (`make vsix`)
spec/       언어 설계 원본 자료
doc/        MANUAL.md · Pawift-AI-SPEC.md · STATUS.md
.github/    CI (linux × FPC {3.2.2, 최신} + macos-13 Intel)
```

## 문서

- [doc/MANUAL.md](doc/MANUAL.md) — 한국어 매뉴얼 (언어 기능·진단 코드 총람)
- [doc/Pawift-AI-SPEC.md](doc/Pawift-AI-SPEC.md) — 단일 파일 영문 규격 (EBNF, 효과 시스템, 방출 규칙)
- [doc/STATUS.md](doc/STATUS.md) — 진행 상태와 남은 과제 (작업 재개 시 먼저 확인)
- [AGENTS.md](AGENTS.md) — 설계 원칙·검증 환경·작업 원칙

## 상태

- 테스트 **158개 통과**, FPC 3.2.2 / 3.2.4 양쪽에서 경고 0 확인 (Linux).
- macOS Intel은 CI(`macos-13`) 정의까지 완료됐으나 이 저장소는 아직 git에 올라가지 않아 실기 검증은 첫 CI 실행에서 이뤄집니다.
- 버전: `0.1.0` (목적 범위 내 완성도 ~90–95%로 평가; 상세는 [doc/STATUS.md](doc/STATUS.md) 참조)
