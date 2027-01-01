# Swift와 Pawift의 차이

> 역할: Swift 경험자가 흔히 가정하는 문법·의미를 Pawift 규칙과 대조하는 안티-할루시네이션 표
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [syntax](syntax.md), [types](types.md), [memory-model](memory-model.md), [diagnostics](diagnostics.md)

| 기능 | Swift | Pawift (v0.1.0) |
| :--- | :--- | :--- |
| 세미콜론 | 선택 | 모든 비블록 문장/필드에 **필수**(`E0103`) |
| 메서드 내 필드 접근 | `self.x` 또는 `x` | **`x`만**(`self.`는 파싱 에러 `E0101`) |
| 메서드에서 다른 메서드 호출 | `self.helper()` 또는 `helper()` | 자유 헬퍼 호출 `helper(&field)` (`self.method()` 없음) |
| 정수 나눗셈 | `10 / 3` | **`idiv(10, 3)`** (`/`는 부동소수점 전용, `E0403`) |
| 수치 리터럴 | 접미사 없음(`0.5 as Float`) | `0.5f32`, `0.5f64`, 또는 문맥 타입(`let x = 0.5;` → `E0416`) |
| `var` 타입 주석 | 선택(`var x = 1`) | **항상 필수**(`var x: i32 = 1;`) |
| `match` / `if` | 표현식 허용 | **문장 전용**(지연 `let x: T;` 사용) |
| 클로저 | 캡처 클로저 | **순수 8B `fn(...)`만**(캡처 → `E0436`) |
| 튜플 / `?.` / 기본 인자 | 지원 | **제거(L13)** |
| 대소문자 | 대소문자 구분 | 같은 스코프 ASCII 대소문자 충돌은 **`E0415`** |
| `String` 보간 포맷 | 커스텀 `String(format:)` | 내장 `\(x:.2f)`, `\(n:04d)`, `\(n:x)`, `\(n:X)` |
| `String` 인덱싱 | `String.Index` | 없음; `s.bytes()`(`Span<u8>`) 또는 `import str;` 사용 |
| 큰 값 복사(`> 64B`) | 암묵 복사 | **컴파일 에러 `E0404`/`E0405`**(`const`, `inout`, `copy(&dst, src)` 사용) |
| 제네릭 정수 제약 | `BinaryInteger` | `Integer`, `SignedInt`, `UnsignedInt`, `Numeric`, `Float` |

폐기된 구문의 배경은 [decisions/0003-l13-grammar-diet.md](decisions/0003-l13-grammar-diet.md)를 참조한다.
