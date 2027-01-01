# 빠른 참조: 체크리스트와 검증 예제

> 역할: Pawift 코드를 작성·검토하기 전에 확인할 체크리스트와 검증된 Two-Track 전체 예제를 제공
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [syntax](syntax.md), [types](types.md), [memory-model](memory-model.md), [effects-ffi](effects-ffi.md), [swift-differences](swift-differences.md)

## 1. 작성 전 체크리스트 (항상 검증)

1. **타입과 리터럴**: 항상 `var x: T = ...;`와 접미사 없는 리터럴(`let x: f32 = 1.0;`)에 타입을 주석한다. 수치 캐스트는 `as`, 정수 나눗셈은 `idiv(a, b)`를 쓴다.
2. **세미콜론**: 비블록 문장/필드/import/`defer`에는 `;`를 붙이고, `{ ... }` 블록 뒤에는 `;`를 붙이지 않는다.
3. **메서드와 `dyn I`**: 구조체 필드는 직접 접근한다(`g`, `self.g` 아님). `dyn` 매개변수는 `p: dyn I`(`inout` 아님)로 선언하고 `&val as dyn I`로 전달한다.
4. **큰 값(`> 64B`)과 `[T]`**: `const` 또는 `inout`(`&x`)으로 전달한다. 복사는 `copy(&dst, src)` 또는 `.clone()`을 쓴다. `[...]` 리터럴은 구조체 생성자에 넣기 전에 `let`/`var`/`const`에 바인딩한다.
5. **Realtime과 수명**: `@realtime` 안에서는 `Span<T>`, `[T; N]`, `Arena`, `b"..."`, `Result<T, E>`, `T?`, `@realtime func(...)`, `@realtime` 인터페이스 메서드, Zero-Exception `defer`를 사용한다. `Span`/`c_str` 뷰가 살아있는 동안 `[T]`/`String` 변이, `arena.reset()`, 백킹 스토어 `&` 전달은 컴파일 에러(`E0445`)다 — 뷰의 마지막 사용 이후 또는 `defer` 안에서 변이한다. `inout` 인자를 앨리어싱하지 않는다.
6. **FFI**: `@extern`/`@export`에는 항상 별도 `@effect(...)` 속성이 필요하다.
7. **Swift 환각 금지**: 튜플, `?.`, 기본 매개변수, `self.x`, 정수 `/`, 캡처 클로저, `match`/`if` 표현식은 없다.

## 2. 검증된 Two-Track 예제

```swift
module dsp_demo;

@align(16)
var g_scratch: [u8; 4096];

@realtime
func processBlock(buf: inout Span<f32>, f: @realtime func(f32) -> f32) -> f32 {
  var acc: f32 = 0.0;
  for i: i32 in 0..<buf.len {
    buf[i] = clamp(f(buf[i]), -1.0f32, 1.0f32);
    acc = acc + buf[i];
  }
  return acc;
}

@realtime
func scratchSum(arena: inout Arena) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(4);
  defer arena.reset();
  for i: i32 in 0..<4 {
    tmp[i] = 0.25f32;
  }
  return tmp[0] + tmp[1] + tmp[2] + tmp[3];
}

func main() -> i32 {
  enable_ftz_daz();

  // Track B (@cold): build dynamic buffer, bridge to Track A via .span()
  var samples: [f32];
  samples.push(0.5f32);
  samples.push(0.25f32);
  var view: Span<f32> = samples.span();
  let total: f32 = processBlock(&view, fn(x: f32) -> f32 { return x * 2.0f32; });

  // Track A (@realtime): zero-alloc scratch arena with Zero-Exception defer
  var arena: Arena = Arena(g_scratch.span());
  let s: f32 = scratchSum(&arena);
  let a: i32 = 10;
  let b: i32 = 3;
  let q: i32 = idiv(a, b);

  if total == 1.5f32 && s == 1.0f32 && arena.remaining() == 4096 && q == 3 {
    return 0;
  }
  return 1;
}
```
