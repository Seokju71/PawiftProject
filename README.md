# Pawift

> 역할: 저장소 소개와 문서 진입점만 제공하는 프로젝트 루트 README
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [docs/index.md](docs/index.md), [AGENTS.md](AGENTS.md), [docs/status.md](docs/status.md)

Swift 스타일의 정적 타입 트랜스파일러이자 실시간 DSP 언어 **Pawift**의 저장소다. 컴파일러는 Rust로 구현되어 `.sw` 소스를 Free Pascal(`{$mode objfpc}{$H+}`)로 변환하고 `fpc`로 네이티브 바이너리를 만든다.

- 문서 전체 목차: [docs/index.md](docs/index.md)
- 설계·아키텍처·투트랙: [docs/architecture.md](docs/architecture.md)
- 문법·타입·메모리·effect·표준 라이브러리: [docs/index.md](docs/index.md)의 정본 문서 표 참조
- 빌드·설치·CLI·예제 명령: [docs/cli-and-build.md](docs/cli-and-build.md)
- 현재 상태·재개: [docs/status.md](docs/status.md)
- 작업 시 상시 규칙: [AGENTS.md](AGENTS.md)
- 과거 결정·폐기안·이력: [docs/decisions/README.md](docs/decisions/README.md)
- 분할 전 원본 스펙(보존용, 비정본): [docs/Pawift-AI-SPEC.md](docs/Pawift-AI-SPEC.md)
