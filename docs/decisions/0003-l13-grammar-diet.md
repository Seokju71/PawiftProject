# 0003. L13 Grammar Diet — 폐기된 문법

> 역할: L13 Grammar Diet로 제거된 언어 구문과 그 배경을 격리 기록(현재 규범 아님)
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [decisions README](README.md), [syntax](../syntax.md), [swift-differences](../swift-differences.md), [quick-reference](../quick-reference.md)

## 폐기된 구문

L13 Grammar Diet에서 다음 구문을 제거/미지원으로 확정했다.

- 기본 매개변수 값: `func f(x: i32 = 0)` 불허
- 옵셔널 체이닝: `a?.b` 불허
- 튜플: `(i32, f32)` 불허
- `if`/`match` 표현식: 문장 전용
- 캡처 클로저: `fn`의 외부 지역 변수 캡처 불허(`E0436`)
- Swift와의 차이 표에 기록된 기타 항목: 세미콜론 필수, `self.` 불허, 정수 `/` 불허 등은 [swift-differences.md](../swift-differences.md) 참조

## 현재 취급

- 현재 문법에서의 금지 규칙은 [syntax.md](../syntax.md) §4.2가 정본이다.
- 작성 체크리스트의 “No Swift Hallucinations” 항목은 [quick-reference.md](../quick-reference.md)에 유지한다.

## 이유 기록 범위

- 원문은 이 묶음을 “L13 Grammar Diet”로 명명했지만, 각 구문을 제거한 상세 이유(파서 단순화, 코드 생성 복잡도 등)는 개별적으로 기록하지 않았다(원문 미기록).
- 추후 근거가 확인되면 이 문서에 결정 이유를 보강하고, 현재 규범 문서에는 규칙만 유지한다.
