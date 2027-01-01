# 결정 기록(ADR) 및 과거 이력 인덱스

> 역할: 현재 구현 스펙이 아닌 폐기안·과거 논의·변경 이유·완료 이력을 격리하는 문서들의 인덱스
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](../index.md), [architecture](../architecture.md), [status](../status.md)

현재 구현 규범은 [docs/index.md](../index.md)의 정본 문서가 담당한다. 이 디렉터리의 문서는 **결정 배경·폐기안·과거 기록**만 보관하며, 현재 규칙을 여기서 정의하지 않는다.

| 문서 | 내용 | 상태 |
|---|---|---|
| [0001-two-track.md](0001-two-track.md) | 투트랙(`@realtime` vs 일반/`@cold`) 전략 채택 기록 | 배경 기록 / 현재 규범은 아키텍처·메모리·effect 문서 |
| [0002-64b-copy-threshold.md](0002-64b-copy-threshold.md) | 64B 암묵 복사 임계값 결정 기록 | 배경 기록 / 현재 규범은 `memory-model.md` |
| [0003-l13-grammar-diet.md](0003-l13-grammar-diet.md) | L13 Grammar Diet로 제거된 문법 목록 | 폐기안 목록 / 현재 규범은 `syntax.md` |
| [0004-legacy-c-abi-syntax.md](0004-legacy-c-abi-syntax.md) | 구 MANUAL의 C ABI 문법 | 폐기안(구 문법) / 현재 규범은 `effects-ffi.md` |
| [0005-general-purpose-direction.md](0005-general-purpose-direction.md) | 범용 언어 방향 결정(ARC, FPC+IR, Result/교차 유닛 우선)과 핸드오프 | 결정 기록 / 세부 규범은 후속 문서 |
| [0006-typed-ir-scope.md](0006-typed-ir-scope.md) | Phase 1 typed HIR/MIR 도입 범위와 핸드오프 | 결정 기록 / Phase 1a 완료, Phase 1b 예정 |
| [history.md](history.md) | 완료 단계 이력과 과거 상태 스냅샷 | 이력 기록 |

## 작성 규칙

- 새 결정은 `NNNN-짧은-제목.md`로 추가하고, 배경·대안·결정·영향·미기록 사유를 적는다.
- 원문에 근거가 없는 이유를 추정해 쓰지 않는다. 근거가 없으면 “원문 미기록”으로 명시한다.
- 현재 구현 규칙은 해당 책임 문서에만 본문을 두고, 결정 문서에서는 상대 경로 링크로 참조한다.
