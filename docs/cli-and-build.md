# CLI·설치·빌드·다중 유닛

> 역할: 설치 레이아웃, `runtime/`·`lib/` 탐색 우선순위, CLI 명령, 다중 유닛 규칙, 빌드 명령과 산출물을 정의
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [architecture](architecture.md), [runtime-constraints](runtime-constraints.md), [quick-reference](quick-reference.md)

## 1. 설치 (`pawift install`)

```bash
cargo build --release
./target/release/pawift install
```

기본 설치 위치는 `~/.pawift/`이며 `~/.local/bin/pawift` 심볼릭 링크가 생성된다:

```text
~/.pawift/
  ├── bin/pawift
  ├── runtime/s2p_rt.pas
  └── lib/
      ├── core/     (표준 라이브러리 모듈)
      └── vendor/   (서드파티 바인딩)
```

옵션:

- `--prefix <dir>`: 설치 위치 지정
- `--no-symlink`: `~/.local/bin/pawift` 심볼릭 링크 생략

`make install`은 릴리스 빌드 후 설치하며 `PREFIX=<dir>`로 위치를 바꿀 수 있다.

## 2. `runtime/` 및 `lib/` 탐색 우선순위

1. `$PAWIFT_HOME/{runtime,lib}` (`PAWIFT_HOME` 환경변수)
2. 실행 중인 `pawift` 바이너리 기준 상대 경로 (`<canonicalized current_exe>/../{runtime,lib}`)
3. 개발 저장소 폴백 (`CARGO_MANIFEST_DIR/{runtime,lib}`)

해석된 `lib/` 아래에서 import는 `lib/core/` → `lib/vendor/` → `lib/`(레거시/사용자 flat 모듈 폴백) 순으로 탐색한다.

## 3. CLI 명령

| 명령 | 설명 |
| :--- | :--- |
| `pawift init [name] [--lib]` | `pawift.toml`과 `src/main.sw`(또는 `src/lib.sw`) 프로젝트 생성 |
| `pawift run [file.sw] [-- args...]` | 디버그(`RealtimeGuard` 활성) 빌드 후 즉시 실행 |
| `pawift build [file.sw] [--debug\|--release\|--guard\|--emit-pas\|--emit-header <file.h>\|-I <dir>\|-o <path>\|-v]` | 네이티브 바이너리 빌드(`--emit-pas`는 `.pas`만 생성, `--emit-header`는 `@export`/`@repr(C)`용 C99 헤더 생성, `--guard`는 릴리스에서도 `-dS2P_RT_GUARD` 유지) |
| `pawift check [file.sw] [-I <dir>]` | 타입 검사 및 `@realtime` effect 검사만 수행 |
| `pawift test [file.sw]` | `.sw` 테스트 파일들을 `RealtimeGuard`와 함께 실행 |
| `pawift fmt [--check] [path]` | 소스 포매팅(2-space 들여쓰기, CRLF/trailing 공백 정리, 멀티라인 문자열·`@pas` 블록 원문 보존) |
| `pawift lsp [-I <dir>]` | stdio JSON-RPC Language Server(진단, hover, completion, definition, documentSymbol, formatting) |
| `pawift clean [--all]` | `.pawift/` 빌드 산출물 삭제 |
| `pawift install [--prefix <dir>] [--no-symlink]` | 컴파일러·런타임·표준 라이브러리 설치 |
| `pawift version` / `pawift help` | 버전 / 도움말 |

- 단일 파일 빌드(`pawift build hello.sw`)는 실행 파일 `hello`를 소스 폴더에 바로 생성하고, 중간 산출물(`.pas`, `.o`, `.ppu`, `build-manifest`)은 같은 폴더의 `.pawift/` 안에 격리한다.
- `.pawift/build-manifest`는 Pawift/FPC 버전, debug/release/guard 옵션, include 경로, 런타임 해시, 유닛별 방출 `.pas` 해시와 프로젝트 의존성을 기록한다. 옵션/런타임/유닛이 바뀌면 역의존 유닛까지 `.ppu`/`.o`를 무효화하며, 빌드 실패 시에는 갱신하지 않는다.
- FPC 진단은 Emitter가 생성한 구조적 소스맵(패스칼 줄 범위 → `.sw` span)으로 원본 파일·줄·컬럼에 역매핑하고, 매핑이 없는 컴파일러 보일러플레이트만 함수명/줄 매칭 폴백을 쓴다.
- FPC 플래그와 `-CfSSE42` 조건은 [runtime-constraints.md](runtime-constraints.md)를 따른다.

## 4. 다중 유닛과 모듈

### 4.1 규칙

- 파일 stem은 `module <name>;`과 **정확히 일치**해야 한다(불일치/누락 import: `E0443`).
- `import` 탐색 순서: (1) 진입 파일과 같은 폴더 → (2) `-I <dir>` → (3) 해석된 `lib/core`, `lib/vendor`, `lib/`(폴백).
- 유닛 간에는 `@pub` 항목만 보인다(비공개 접근: `E0442`).
- 순환 import는 `E0440`.
- 비루트 유닛의 `main` 정의는 `E0441`.
- 전역 `@pub` 망글링 이름 충돌은 `E0444`.

### 4.2 예

```swift
// filters.sw
module filters;

@pub
@realtime
func onePole(x: f32, z1: f32, a: f32) -> f32 {
  return z1 + a * (x - z1);
}
```

```swift
// app.sw
module app;
import filters;

func main() -> i32 {
  let y: f32 = filters.onePole(1.0f32, 0.0f32, 0.5f32);
  if y == 0.5f32 { return 0; }
  return 1;
}
```

## 5. 빌드·테스트·예제 명령

```bash
make build      # cargo build → target/debug/pawift
make release    # cargo build --release → target/release/pawift
make install    # 릴리스 빌드 후 ~/.pawift 설치 (PREFIX=<dir> 가능)
make test       # cargo test (전체 Rust + FPC 테스트)
make examples   # examples/ 샘플 전체 실행
make snake      # raylib 인터랙티브 스네이크 예제 실행
make vsix       # VS Code .vsix와 TextMate 문법 재빌드
make clean      # cargo clean 및 .pawift 산출물 삭제
```

- 특정 테스트만: `cargo test --test borrow --test stage7`
- `make examples`가 실행하는 샘플 목록: `examples/ex01_basics_control.sw`, `ex02_struct_generics_ext.sw`, `ex03_interface_dyn_fn.sw`, `ex04_optional_result.sw`, `ex05_realtime_dsp.sw`, `ex06_cold_bridge.sw`, `ex07_multiunit/main.sw`, `ex08_strings.sw`, `ex09_dsp_preset_parser.sw`, `ex10_math_dsp.sw`, `ex11_topaz_features.sw` (실행 후 `examples/.pawift` 및 `examples/ex07_multiunit/.pawift` 삭제). `examples/ex12_raylib_snake.sw`는 창을 띄우는 인터랙티브 예제라 `make examples`에서 제외되며 `make snake`(또는 `pawift run examples/ex12_raylib_snake.sw`)로 실행한다.
- `make vsix`는 `editors/vscode/syntaxes/pawift.tmLanguage.json`을 읽어 `editors/textmate/Pawift.tmbundle/Syntaxes/Pawift.tmLanguage`를 갱신하고 `editors/vscode/build-vsix.py`를 실행한다.
