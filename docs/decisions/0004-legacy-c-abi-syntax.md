# 0004. 구 C ABI 문법 (`@extern("C", effects: ...)`)

> 역할: 구 MANUAL에 남아 있던 폐기 C ABI 문법을 현재 스펙과 분리해 기록
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [decisions README](README.md), [effects-ffi](../effects-ffi.md), [diagnostics](../diagnostics.md)

## 폐기된 문법

구 `MANUAL.md` §8.2에는 다음 형태의 C ABI 선언이 실려 있었다.

```swift
@extern("C", effects: "none")
func sinf(x: f32) -> f32;

@export("C", name: "pawift_gain", effects: "none")
@realtime
func pawiftGain(x: f32, g: f32) -> f32 {
  return x * g;
}
```

## 현재 문법

현재 정본은 [effects-ffi.md](../effects-ffi.md) §1이다.

- `@extern(name: "...", lib: "...", cc: cdecl)` + 별도 `@effect(none|alloc|stringop|exception|io)`
- `@export(name: "...", cc: cdecl)` + 별도 `@effect(...)`
- `@effect` 누락은 `E0433`, `@export` 대상/본문 위반은 `E0434`/`E0435`다.

## 격리 이유

- 구 문법은 effect를 문자열 인자 `effects:`로 직접 받았으나, 현행 스펙은 `@effect(...)`를 별도 속성으로 요구하고 거짓 주장을 UB로 명시한다. 두 문법은 양립하지 않으므로 구 문법을 현재 문서에서 제거하고 이 결정 기록에만 보존한다.
- 구 문법의 상세 변경 사유가 원문에 별도로 기록되어 있지는 않다(원문 미기록). 현행 규칙의 근거는 `effects-ffi.md`의 effect 계약 설명을 따른다.
