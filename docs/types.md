# 타입 시스템과 언어 규칙

> 역할: 스칼라 타입, 산술·캐스트, 값 타입과 구조체·열거형·인터페이스·제네릭·`fn`·`let`, `T?`·`Result` 규칙을 정의
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [syntax](syntax.md), [memory-model](memory-model.md), [diagnostics](diagnostics.md)

## 1. 스칼라 타입과 산술

### 1.1 타입 표

| Pawift | Free Pascal | 크기 | 비고 |
| :--- | :--- | :---: | :--- |
| `i8`, `i16`, `i32`, `i64` | `ShortInt`, `SmallInt`, `LongInt`, `Int64` | 1, 2, 4, 8B | 부호 있는 정수 |
| `u8`, `u16`, `u32`, `u64` | `Byte`, `Word`, `LongWord`, `QWord` | 1, 2, 4, 8B | 부호 없는 정수 |
| `f32`, `f64` | `Single`, `Double` | 4, 8B | IEEE 754 부동소수점 |
| `bool` | `Boolean` | 1B | `true` / `false` |
| `String` | `AnsiString` (`{$H+}`) | 8B ptr | 관리형 참조 카운트(`@cold` 전용) |
| `void` | (procedure) | 0B | void 함수에서는 `-> Type` 생략 |

### 1.2 암묵적 변환과 캐스트

- **암묵적 수치 변환 없음**: 모든 수치 변환은 `expr as TargetType`이 필요하다.

```swift
let n: i32 = 4;
let f: f32 = (n as f32) * 0.25f32;
```
- `as`는 **수치 ↔ 수치 전용**이다(`enum`을 `as`로 캐스팅하면 `E0423`).
- Float → integer `as`는 FPC `Trunc()`로 0 방향 절단한다. 범위 밖 float→int는 릴리스에서 **UB**이며, `S2P_RT_GUARD` 디버그 빌드에서는 소스 값을 먼저 범위 검사해 NaN, 최솟값 미만, 최댓값+1 이상이면 `rt_trap`으로 트랩한다.

### 1.3 정수 나눗셈과 나머지

- `/`는 **부동소수점 전용**이다(정수에 `/` 사용은 `E0403`).
- 정수 나눗셈은 `idiv(a, b)`를 사용한다(Pascal `div` 방출). 나머지는 `%`(`mod`)다.
- 허용: `let a: i32 = 10; let b: i32 = 3; let q: i32 = idiv(a, b);`
- 금지(`E0403`): `let q: i32 = a / b;`

### 1.4 정수 오버플로

- `i8`/`u8`/`i16`/`u16`의 `+`, `-`, `*`는 명시적 비트 마스킹 랩어라운드(`and $FF` / `and $FFFF`)를 방출한다.
- `i32`/`u32`/`i64`/`u64`는 `-Cr-`로 컴파일되어 2의 보수 랩어라운드로 동작한다.
- 0으로 나누기와 음수 또는 폭 이상의 비트 시프트는 릴리스에서 **UB**다. `S2P_RT_GUARD` 디버그 빌드에서는 나눗셈/시프트 카운트를 먼저 검사해 `rt_trap`으로 트랩한다(검사는 `{$ifdef S2P_RT_GUARD}` 문장으로 임시 피연산자 주위에 방출되어 릴리스 코드는 변하지 않는다).

### 1.5 단락 평가

- `&&`와 `||`는 `{$BOOLEVAL OFF}`로 단락 평가가 보장된다.

## 2. 구조체, 열거형, 메서드, 확장, 인터페이스

### 2.1 구조체와 생성

- 구조체는 비어 있을 수 없으며(`E0432`), 필드 기본 초기화를 허용하지 않는다(`E0414`).
- 생성은 이름 있는 생성자 구문을 쓴다: `Point(x: 1.0f32, y: 2.0f32)`.
- `@opaque`은 `struct`에 붙는 속성이다. 필드 접근과 구조체 리터럴 생성은 **정의 유닛 안에서만** 허용되며, 다른 유닛에서는 타입 이름·전달·반환·`@pub` 메서드 호출만 가능하다. 정의 유닛 밖에서 필드 읽기/쓰기나 리터럴 생성을 하면 `E0442`다. `@pas`로 우회하는 것은 검사하지 않는 신뢰 경계다. 검증된 도메인 타입(`lib/core/params.sw`의 `SampleRate` 등)의 불변식을 생성자에 가두는 데 사용한다.
- 구조체와 고정 배열의 크기·복사 규칙 및 `mutating` 수령자 제약은 [memory-model.md](memory-model.md)를 참조한다.

### 2.2 메서드와 `extension`

- 메서드는 `struct` 내부 또는 `extension ConcreteType`에 정의한다.
- 메서드 본문에서 필드는 **이름만으로 직접 접근**한다. `self.field`를 쓰지 말 것 — `self`는 유효한 표현식이 아니다.
- 상태를 바꾸는 메서드는 `mutating`을 붙여야 하며 `var`/`inout` 수령자에서만 호출 가능하다(`E0427`).
- 예: `extension ConcreteType { ... }`으로 구체 타입에 메서드를 추가한다.

```swift
struct OnePole {
  a: f32;
  z1: f32;

  @realtime
  mutating func process(x: f32) -> f32 {
    z1 = z1 + a * (x - z1);
    return z1;
  }
}
```

### 2.3 열거형

- 단순 열거형과 페이로드 열거형을 지원한다. 페이로드는 `EnumCase = IDENT [ "(" Type { "," Type } ")" ]`, 선택적 정수 판별자 `= INT_LIT`도 문법에 있다.
- `match`는 열거형·`Optional`·`Result`에서 빠짐없이 처리해야 하며 누락 시 `E0409`다.

```swift
enum Shape {
  circle(f32),
  rect(f32, f32),
}

func area(s: Shape) -> f32 {
  match s {
    Shape.circle(let r) => { return 3.141592f32 * r * r; }
    Shape.rect(let w, let h) => { return w * h; }
  }
}
```

### 2.4 인터페이스와 `dyn I`

- 인터페이스 메서드마다 `@realtime` 여부를 지정할 수 있다. 구현 구조체는 그 `@realtime` 계약을 만족해야 한다(`E0417`/`E0301`).
- `dyn I`는 구조체 필드, 반환 타입, 배열 원소에서 `E0418`로 금지된다. 함수 매개변수(`p: dyn I`, `inout` 아님)와 지역 바인딩에서 허용된다.
- 캐스트는 `&x as dyn I`이며 `x`는 가변 `var`/`inout`이어야 한다(아니면 `E0429`).
- `dyn I`는 16B fat pointer이며 탈출 규칙은 [memory-model.md](memory-model.md)를 따른다.

```swift
interface Processor {
  @realtime func gain() -> f32;
  @realtime mutating func bump() -> f32;
  func label() -> String;
}

struct Amp : Processor {
  g: f32;
  @realtime func gain() -> f32 { return g; }
  @realtime mutating func bump() -> f32 { g = g + 1.0f32; return g; }
  func label() -> String { return "amp"; }
}

@realtime
func runProc(p: dyn Processor) -> f32 {
  return p.bump(); // @realtime 메서드이므로 허용 (호출: runProc(&amp as dyn Processor))
}
```

## 3. 제네릭과 const 제네릭

### 3.1 타입 제네릭

- 제약은 `Numeric`, `Integer`, `SignedInt`, `UnsignedInt`, `Float`, `Send`, `Sync`, 또는 사용자 `interface`다. (구 MANUAL의 `Int` 표기는 `Integer`로 정정한다.)
- `Send`/`Sync`는 동시성 타입 능력 제약이다. 수치·`bool`·함수 포인터는 둘 다 만족하고, `String`은 `Send`만, `[T]`·`Span`·`Ptr`·`Arena`·`dyn I`는 둘 다 아니다. 사용자 `struct`는 `@send`/`@sync` 마커로 opt-in하며 제네릭 타입 인수도 같은 능력을 만족해야 한다. `@shared` 전역은 `Sync` 타입만 허용한다(`E0454`). 상세 규칙은 [runtime-constraints.md](runtime-constraints.md) §4.1을 따른다.
- 각 구체 타입 `T`에 대해 모노모픽화된다. 제약 위반은 `E0419`, 중복/모호성은 `E0421`/`E0420`/`E0424`다.
- 타입 파라미터는 함수뿐 아니라 struct(`Box<T>`, `Box<i32>`)와 메서드(`func pick<T: Numeric>(...)`)에도 사용할 수 있다. struct 타입 인자는 선언·생성 시 명시하며(`Box<i32>(value: ...)`), 메서드 타입 인자는 호출 시 추론하거나 `::<T>`로 명시한다.

```swift
@realtime
func lerp<T: Numeric>(a: T, b: T, t: T) -> T {
  return a + (b - a) * t;
}

struct Box<T: Numeric> {
  value: T;
  func get() -> T { return value; }
}
```

### 3.2 const 제네릭 (`E0452`)

- 선언: `<const N: i32>`. 정수값 파라미터이며 양의 정수 리터럴 인수별로 모노모픽화된다. 제약은 `i32`/`u32`/`i64`/`u64` 정수 타입이어야 한다.
- 오용은 `E0452`: 비양수/비리터럴 const 인수, const 인수 누락, 명시적 인수 종류 불일치.
- **struct**: const·타입 파라미터를 선언 순서대로 혼합할 수 있으며, 사용할 때마다 인자를 반드시 명시한다(`Arr<4>`, 생성 `Arr<4>(...)`). const 파라미터는 고정 배열 길이(`[f32; N]`)를 정할 수 있고, 제네릭 함수·메서드 본문 안에서 `i32` 값으로도 쓸 수 있다(`0..<N`).
- **struct 메서드**: 수령자 struct의 타입/const 인수와 메서드 자체의 타입/const 제네릭 인수 튜플별로 모노모픽화된다(수령자 타입 `StructMono`, `(struct, method, args)` 단위 캐시). `mutating`/`@realtime`을 지원하며 본문은 인스턴스화당 한 번 검사한다.
- **interface/`dyn`**: const-generic·타입 파라미터 struct도 interface를 구현하고 `&x as dyn I`로 캐스트할 수 있다. 모노 타입별 thunk/vtable이 생성되며 교차 유닛 모노 타입도 동작한다.
- **함수**: 타입·const 파라미터를 선언 순서대로 혼합 가능하다. const 인수는 값 인자에서 추론할 수 없으므로 호출 시 명시한다: `sumArr::<4>(a)`. 각 인수 튜플은 별도 Pascal 타입으로 모노모픽화된다(`TArr__c4`, `TBox__gi32`, `sumArr__gc4`).

```swift
struct Arr<const N: i32> { data: [f32; N]; }

func sumArr<const N: i32>(a: Arr<N>) -> f32 {
  var s: f32 = 0.0f32;
  for i: i32 in 0..<N { s = s + a.data[i]; }
  return s;
}
// 호출: sumArr::<4>(a)
```

## 4. 순수 함수 포인터 `fn`

- `fn(x: f32) -> f32 { return x * 2.0f32; }`는 외부 지역 변수를 캡처하지 않는 **8B 함수 포인터**다(캡처 시 `E0436`).
- `@realtime func(...)` 타입은 effect-free 함수만 받으며, `@realtime` 안에서 비-`@realtime` `func(...)`를 호출하면 `E0301`이다.

```swift
@realtime
func apply(x: f32, op: @realtime func(f32) -> f32) -> f32 {
  return op(x);
}

// 호출:
let y: f32 = apply(2.0f32, fn(v: f32) -> f32 { return v * 3.0f32; });
```

## 5. `let`/`var` 주석과 지연 초기화

- `var x: T [= expr];`는 항상 `: T`가 필요하다.
- `let x = expr;`는 `expr`에 구체 타입이 있으면 `: T`를 생략할 수 있다. 접미사 없는 수치 리터럴(`let x = 1.0;`)과 지연 `let x: T;`는 `: T`가 필요하다(`E0416`).
- 지연 `let x: T;`는 읽기 전에 모든 경로에서 초기화되어야 하며(`E0425`), 재대입할 수 없다(`E0411`).
- `if`/`match`는 문장 전용이므로 분기별 값은 지연 `let`에 넣는다.

```swift
enum Mode { bypass, half, mute }

@realtime
func pickGain(m: Mode) -> f32 {
  let g: f32;
  match m {
    Mode.bypass => { g = 1.0f32; }
    Mode.half   => { g = 0.5f32; }
    Mode.mute   => { g = 0.0f32; }
  }
  return g;
}
```

## 6. `T?`와 `Result<T, E>`

### 6.1 옵셔널 `T?`

- 생성·검사: `some(v)`, `none`, `opt ?? def`, `opt!` (`none`이면 `rt_trap`), `match`의 `some(let v)`/`none` 빠짐없는 처리.
- `@realtime` 안전하며 힙 할당이 없다.

```swift
func safeDiv(a: f32, b: f32) -> f32? {
  if b == 0.0f32 { return none; }
  return some(a / b);
}

let v: f32 = safeDiv(10.0f32, 2.0f32) ?? 0.0f32;
```

### 6.1.1 `?` 전파 연산자

- `expr?`는 `expr`이 `Result<T, E>`이면 `Ok`의 `T`를, `T?`이면 `some`의 `T`를 내고, 실패·`none`이면 현재 함수에서 즉시 반환한다.
- `Result`의 경우 현재 함수 반환 타입이 같은 오류 타입 `E`를 가진 `Result<_, E>`여야 하고, `Optional`의 경우 현재 함수가 `Optional` 반환이어야 한다(아니면 `E0403`). 오류 페이로드는 `err(e)`로, `none`은 그대로 반환된다.
- `&&`/`||`/`??`의 우변처럼 조건부로만 평가되는 위치에는 쓸 수 없다(즉시 반환이 무조건 실행되는 것을 막기 위한 `E0403`).
- `@realtime` 함수에서도 허용되며 `defer` 정리 규칙을 따른다.

### 6.2 `Result<T, E>`

- 명시적 생성 `ok(v)` / `err(e)`, 빠짐없는 `match`(`ok(let v)` / `err(let e)`, 누락 시 `E0409`).
- 표현은 FPC **비변형(non-variant) 레코드**(`IsOk` 태그 + `Ok_`/`Err_` 필드)다. 두 페이로드 필드가 항상 존재하므로 `Result<String, E>`나 `Result<[f32], E>`처럼 관리형(heap-managed) payload도 허용되며, 비활성 필드는 `Default(T)`로 초기화된다. 변형 레코드에 관리형 타입을 넣을 수 없는 FPC 제약을 피하기 위한 트레이드오프로, 크기는 두 페이로드 크기의 합에 가깝다.
- `let` 페이로드 바인딩은 0-복사 필드 참조 치환을 사용한다. 수명·변이 제약은 [memory-model.md](memory-model.md)를 참조한다.
- `Result`/`Optional`/`Span` 등 구조적 타입 별칭은 다중 유닛 빌드에서 전역으로 하나만 선언된다(먼저 필요로 한 유닛이 소유, 소비 유닛은 그 타입을 재사용하고 FPC `uses`에 소유 유닛을 추가; 소유권은 IR `local_type_aliases`/`alias_uses`에 고정). 유닛 간 `Result` 타입은 동일 타입으로 호환된다.
- 교차 유닛 const-generic struct의 모노 타입·생성자·메서드는 정의 유닛이 소유해 방출하고, 소비 유닛은 동일한 모노 타입을 참조한다.

```swift
@realtime
func parseGain(x: f32) -> Result<f32, i32> {
  if x < 0.0f32 { return err(-1); }
  return ok(x);
}

match parseGain(0.8f32) {
  ok(let g)  => { /* g 사용 (64B 초과 타입도 0-복사 참조) */ }
  err(let e) => { /* 에러 처리 */ }
}
```
