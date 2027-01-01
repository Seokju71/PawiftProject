# 0001. 투트랙(Two-Track) 전략

> 역할: 투트랙 언어 설계 채택의 배경 기록(현재 규범 아님)
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [decisions README](README.md), [architecture](../architecture.md), [memory-model](../memory-model.md), [effects-ffi](../effects-ffi.md)

## 배경

Pawift는 하나의 언어에서 상반된 두 요구를 함께 해결해야 했다.

- **Track A (`@realtime`)**: 실시간 DSP/게임 핫 경로에서 할당 0, 예측 가능한 메모리·수치 동작, 제로 예외 정리가 필요하다.
- **Track B (일반/`@cold`)**: 초기화·로딩·설정·툴링에서는 문자열, 동적 배열, `Result`/`T?`, 지연 `let` 같은 문법적 슈가와 작성 편의성이 필요하다.

## 결정

- 하나의 언어 안에서 두 영역을 effect 시스템으로 분리하고, Track B 기능이 `@realtime` 경로로 누수되지 않도록 effect 전파 경계를 엄격히 유지한다.
- 현재 규칙의 정본은 [architecture.md](../architecture.md), [memory-model.md](../memory-model.md), [effects-ffi.md](../effects-ffi.md), [types.md](../types.md)다.

## 대안 및 이유 기록 범위

- 원문에는 투트랙 대안(단일 모드 언어, 별도 언어 등)의 검토 기록과 정량적 결정 근거가 남아 있지 않다(원문 미기록).
- 이 문서는 현재 스펙의 규칙을 반복하지 않는다.
