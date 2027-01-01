# Pawift AGENTS.md

> 역할: 작업 시 상시 적용되는 빌드·검증 명령, 런타임/OS/버전 제약, 금지 규칙, 작업 원칙만 간단히 유지
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [docs/index.md](docs/index.md), [docs/runtime-constraints.md](docs/runtime-constraints.md), [docs/cli-and-build.md](docs/cli-and-build.md)

## 1. 설계 원칙(요약)

- Pawift는 `@realtime` 핫 패스를 위한 Track A와 일반/`@cold` 로직을 위한 Track B로 나뉜 투트랙 언어다.
- 규칙의 정본은 [docs/architecture.md](docs/architecture.md), [docs/memory-model.md](docs/memory-model.md), [docs/effects-ffi.md](docs/effects-ffi.md)이며, 이 파일에는 작업 절차에 필요한 최소 요약만 둔다.

## 2. 빌드·검증 명령

```bash
make build          # 디버그 컴파일러: cargo build → target/debug/pawift
make release        # 릴리스 컴파일러: cargo build --release → target/release/pawift
make test           # 전체 테스트: cargo test (FPC 호출 포함, 158개 스냅샷)
make examples       # examples/ 샘플 전체 실행
make install        # 릴리스 빌드 후 ~/.pawift 설치 (PREFIX=<dir> 가능)
```

- 특정 단계만 빠르게 검증할 때: `cargo test --test borrow --test stage7`
- 새 Pascal Lowering 패턴은 먼저 `fpc -Sew`로 실제 컴파일·실행을 검증한 뒤 Emitter에 반영한다.
- 전체 명령·옵션·탐색 규칙은 [docs/cli-and-build.md](docs/cli-and-build.md)를 따른다.

## 3. 런타임/OS/버전 제약

- 구현 언어: Rust (`rustc`/`cargo`, std-only), 타깃 백엔드: Free Pascal `fpc >= 3.2.2` (`{$mode objfpc}{$H+}`), 검증 버전 `3.2.2`/`3.2.4-rc2`.
- 플랫폼: 검증 기준선은 `x86_64-linux`. macOS(Intel)/Windows 실검증은 보류 중이며 Apple Silicon(ARM64)은 미지원, FTZ/DAZ asm도 준비되지 않았다.
- `-Sew`(warning as errors)는 항상 활성화되어 생성 Pascal의 경고가 0이어야 한다.
- Debug/Release FPC 플래그, `-CfSSE42`의 x86_64 호스트 한정 적용, CI 매트릭스는 [docs/runtime-constraints.md](docs/runtime-constraints.md)가 정본이다.

## 4. 금지 규칙

- `{$modeswitch pointermath}` / `{$modeswitch scopedenums}` 금지 → `{$POINTERMATH ON}` 사용.
- 함수 매개변수/반환 위치의 익명 고정 배열 금지 → `TA<N><elem>` 타입 별칭 필수.
- exhaustive `case` 꼬리와 지연 초기화 `let`에는 `-Sew` 경고 방지를 위해 `Default(T)`를 방출한다.
- Pascal 예약어(`label`, `set`, `result`, `end` 등)는 대소문자 무시 비교 후 `_` 접미사로 망글링한다.
- `@realtime` 경로에 할당/문자열/예외/I/O를 누설하거나, 64B 초과 암묵 복사·Span 무효화·`inout` 앨리어싱 규칙을 우회하는 구현을 추가하지 않는다. 규범은 [docs/memory-model.md](docs/memory-model.md)와 [docs/effects-ffi.md](docs/effects-ffi.md)를 따른다.

## 5. 작업 원칙

- 기능 추가·수정은 수직 절단 순서(`Slice 0 → 1 → 2 → 3 → Multiunit → L1~L13`)와 골든 테스트(L1~L5)로 검증한다.
- 구현·수정 시 [docs/index.md](docs/index.md)를 먼저 확인하고, 현재 상태·재개 정보는 [docs/status.md](docs/status.md)를 본다.
- 폐기된 안·과거 논의·변경 이유는 현재 스펙 문서에 섞지 않고 [docs/decisions/](docs/decisions/README.md)에 격리한다.

## 6.탐색 규칙
- 파일을 통째로 읽지 않는다. grep으로 심볼 위치를 찾고 해당 범위만 읽는다.
- 한 작업에서 여는 파일은 최대 5개. 넘으면 먼저 이유를 보고한다.
- generated/, testdata/, fixtures/, 스냅샷 파일은 명시 요청 없이는 열지 않는다.
- 테스트 실행 출력은 실패한 항목만 요약해서 보고한다. 전체 로그를 붙이지 않는다.
- 구조 파악이 필요하면 [docs/index.md] 를 먼저 읽는다.

