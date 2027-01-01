# 메모리 모델·수명·앨리어싱

> 역할: 64B 복사 규칙, `Span`/`Arena`/`Ptr`/`[T]` 메모리 규칙, 수명·무효화·`inout` 앨리어싱·`match` 0-복사 규칙을 정의
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [types](types.md), [stdlib](stdlib.md), [runtime-constraints](runtime-constraints.md), [diagnostics](diagnostics.md)

## 1. 값 의미론과 64바이트 복사 규칙 (`E0404`/`E0405`)

- 구조체와 고정 배열(`[T; N]`)은 값 타입이다. 구조체 크기는 필드 정렬을 포함해 재귀적으로 계산한다(`src/ty.rs:201`).
- **임계값**: **64바이트 허용, 65바이트 이상(`> 64`)**이 암묵 복사 시 컴파일 타임 에러다.
  - `E0404`: 64B 초과 lvalue를 대입·초기화할 때. RVO 예외: 직접 `Expr::ArrayLit` 또는 `Expr::Call` 초기화/반환은 `E0404`를 우회한다.
  - `E0405`: 64B 초과 값을 값 전달 매개변수에 넘길 때(제네릭도 모노모픽화 후 검사).
- **64B 초과 값 처리**:
  - `const x: Big` 또는 `x: inout Big`으로 전달(호출부 `&x`), 또는 `copy(&dst, src)`로 명시 복사.
  - 허용: `func sum(const b: Big) -> f32` / 금지(`E0405`): `func sum(b: Big) -> f32`
- **배열 리터럴 규칙**: `[...]` 리터럴은 구조체 생성자에 인라인으로 넣지 말고 `let`/`var`/`const`에 바인딩한 뒤 전달한다(인라인 배열 리터럴은 Emitter가 승격하지 않는다).
- 64B 초과 구조체·배열에는 `const` 또는 `inout` 사용을 권장한다:

```swift
struct Big { data: [f32; 32]; } // 128 bytes (> 64B)

@realtime
func sumBig(const b: Big) -> f32 {
  var s: f32 = 0.0;
  for i: i32 in 0..<32 { s = s + b.data[i]; }
  return s;
}

@realtime
func scale(x: inout f32, k: f32) {
  x = x * k;
}
// 호출: scale(&val, 0.5f32);
```

## 2. 메모리 타입 의미론

### 2.1 `Span<T>`

- 16B fat pointer(`Ptr: ^T`, `Len: LongInt`), `@realtime` 안전, 힙 할당 0.
- 읽기 전용(`let s: Span<T>` / `buf: Span<T>`)과 쓰기 가능(`var s: Span<T>` / `buf: inout Span<T>`)을 구분한다. 읽기 전용 span을 통해 쓰면 `E0411`.
- **탈출(`E0418`)**: 구조체 필드, 반환 타입(내장 `arena.alloc<T>(n)` 반환 제외), 배열 원소에 저장 금지.
- 생성: `arr.span()`, `da.span()`, `s.bytes()`, `b"..."`, `sp[a..<b]`, `unsafe { span_from_raw(p, n) }`.
- 경계 검사: `sp[i]`와 `sp[a..<b]`는 `-dS2P_RT_GUARD`에서 `rt_trap`(`Halt(1)`)으로 트랩하고 `--release`에서는 생략된다.
- 슬라이스 `sp[a..<b]` 및 `var`/`let` 수령자 규칙은 위 타입·가변성 규칙을 따른다.

```swift
@realtime
func gainBlock(buf: inout Span<f32>, g: f32) {
  for i: i32 in 0..<buf.len {
    buf[i] = clamp(buf[i] * g, -1.0f32, 1.0f32);
  }
}
```

### 2.2 `Arena`

- 24B `TS2pArena`(`Base`, `Cap`, `Offset`; 디버그 가드 빌드는 `Owner` 스레드 ID 필드 추가), `@realtime` 안전, 힙 할당 0.
- 생성: `Arena(g_scratch.span())`.
- API: `arena.alloc<T>(n) -> Span<T>`, `arena.reset()`, `arena.remaining() -> i32`, `arena.claim()`(스레드 소유권 이전, [runtime-constraints.md](runtime-constraints.md) 참조).
- `arena.alloc<T>(n)`은 v0.1.0에서 **절대 주소 기준 16바이트 고정 정렬**을 보장한다. `@align(32)`는 `arena.alloc`이 보장하지 않는다.
- 오버플로 또는 `n < 0`은 `rt_trap`(`Halt(1)`, 즉시 복구 불가 종료)을 호출한다.
- 예:

```swift
@align(16)
var g_scratch: [u8; 4096];

@realtime
func work(arena: inout Arena) -> f32 {
  var tmp: Span<f32> = arena.alloc<f32>(64); // 16B 정렬 보장
  tmp[0] = 1.0f32;
  let r: f32 = tmp[0];
  arena.reset(); // O(1) 일괄 해제
  return r;
}
```

### 2.3 `Ptr<T>` / `MutPtr<T>`

- 8B nullable raw pointer.
- 안전한 연산: `null_ptr()`, `p.is_null()`, `buf.ptr()`
- `unsafe { ... }`가 필요한 연산(`E0437`): `p.read()`, `p.write(v)`(`MutPtr` 전용, 아니면 `E0427`), `p.add(n)`, `span_from_raw(p, n)`.
- `unsafe`는 `@realtime`·64B·확정 할당 규칙을 완화하지 않는다.

### 2.4 `[T]` (`@cold` 동적 배열)

- `Alloc` effect를 가지므로 `@realtime`에서 `E0301`.
- FPC `array of T`의 암묵적 참조 공유(앨리어싱)를 막기 위해 암묵 복사/값 전달(`E0404`/`E0405`)이 금지된다. `.clone()`, `const`, `inout`, `.span()`을 사용한다.
- API: `.len`, `.push(v)`, `.resize(n)`, `.clear()`, `.clone()`, `.span()`.
- 예:

```swift
func loadAndProcess() -> f32 {
  var buf: [f32];
  buf.push(0.25f32);
  buf.push(0.75f32);

  var copyBuf: [f32] = buf.clone(); // 독립 복사
  var view: Span<f32> = copyBuf.span();
  gainBlock(&view, 2.0f32);         // Track A(@realtime) 호출
  buf.clear();
  return view[0] + view[1];
}
```

### 2.5 `String`과 바이트 브리지

- `String`은 `@cold` 전용이며 `s.bytes() -> Span<u8>`으로 Track A에 0-복사 전달하고, `s.c_str() -> Ptr<u8>`으로 C ABI에 넘긴다.
- `b"..."`는 정적 ROM `Span<u8>`, `FixedStr64`는 64B 스택 버퍼다. 상세 API는 [stdlib.md](stdlib.md) 참조.

### 2.6 관리 힙 (`heap` / `heap_alloc` / `heap_free`)

- `heap_alloc<T>()`는 0으로 초기화된 요청 크기(내부 16B 헤더 포함)를 할당하고 `MutPtr<T>`를 반환한다. `heap_free<T>(p)`는 `nil`이면 무시하고, 디버그 가드 빌드에서 유효성을 검사한 뒤 `Finalize(p^)`로 관리형 필드(`String`/`[T]` 등)를 정리하고 해제한다. 참조 카운트 포인터(`Box`/`Rc`/`Arc`)의 자동 Drop은 없으며 해제는 명시적이다.
- 디버그 가드 빌드(`S2P_RT_GUARD`)는 할당 레지스트리로 이중 해제·해제 후 접근을 트랩하고 해제 메모리를 `$DD`로 채운다. 릴리스 빌드의 헤더 검사는 이중 해제만 탐지하며 해제 후 접근은 탐지하지 않는다(신뢰 경계). `heap_check_access<T>(p)`는 `unsafe`에서 디버그 레지스트리를 조회하는 수동 검사이고, `live_blocks`/`live_bytes`/`total_allocs`/`total_frees`는 프로세스 누적 통계를 반환한다.
- `@realtime`에서는 사용할 수 없다(`E0301`, `Alloc`). 이 규칙은 `unsafe`나 `@pas`로 우회할 수 없다.

## 3. 수명과 무효화 규칙 (`E0445`)

Span/포인터 무효화는 어휘적 borrow 분석으로 **정적으로 검사(`E0445`)**한다. 타입체커는 각 `Span<T>`/`c_str` 포인터의 백킹 스토어(루트 변수)를 추적하고, borrow가 살아있는 동안 백킹 스토어 변이를 거부한다.
- 수명은 감싸는 함수 안에서 borrow의 **마지막 텍스트 사용 지점**까지다(루프 본문 안 사용은 루프 전체에 걸쳐 live로 간주).
- `defer` 안 변이는 감싸는 블록 종료 시점 기준으로 판정한다: borrow의 마지막 사용이 그 블록 안이면 허용(루프 전달 사용 제외).
- 백킹 스토어를 borrow가 살아있는 동안 `&`(`inout`)로 넘기는 것도 `E0445`다.
- **전역 백킹 스토어**는 호출 경계도 넘는다. 각 함수의 직접 변이 전역(대입, `mutating` 메서드 수령자, `inout` 전달, `push`/`resize`/`clear`)을 계산해 호출 그래프로 전이 폐쇄를 전파하고, 호출 지점에서 피호출자의 전이 폐쇄 변이 전역 집합이 호출자의 live 전역 borrow와 겹치면 `E0445`다(`dyn`/함수 포인터 호출은 보수적으로 모든 전역 변이 가능으로 취급).
- `enum`/`match` 페이로드에서 파생된 `Span`/포인터도 스크루티니 루트까지 추적한다. `@pas`/raw pointer 변이는 추적하지 않는다(아래 한계 참조).

| 리소스 | 무효화 조건 | 강제 |
| :--- | :--- | :--- |
| `[T]`에서 얻은 `Span<T>` | 파생 `Span`이 live인 동안 백킹 `[T]`의 `.push()`, `.resize()`, `.clear()` 호출 또는 `&`(`inout`) 전달 | **정적 `E0445`** |
| `[T; N]`에서 얻은 `Span<T>` | 백킹 배열이 스코프를 벗어남(함수 경계는 `E0418`로 차단); 배열 덮어쓰기는 span이 관찰하는 값 변경 | 탈출: `E0418`; 변이: 유효한 공유 뷰 |
| `s.bytes()`에서 얻은 `Span<u8>` | `Span<u8>`이 live인 동안 백킹 `String` 재대입 | **정적 `E0445`** |
| `s.c_str()`에서 얻은 `Ptr<u8>` | `Ptr<u8>`이 live인 동안 백킹 `String` 재대입; 포인터를 구조체 필드·반환값·배열 원소에 저장 | **정적 `E0445` / 탈출 `E0418`** |
| `arena.alloc<T>`에서 얻은 `Span<T>` | 할당된 `Span`이 live인 동안 `arena.reset()` 호출 또는 `&arena`(`inout`) 전달(피호출자 내부 `reset()` 포함) | **정적 `E0445`** |
| `&x as dyn I`에서 얻은 `dyn I` | 백킹 구조체 `x`의 스코프 종료 후 외부 스코프 `dyn` 변수가 `x`를 계속 참조 | 탈출: `E0418`; 스코프 종료: **정적 `E0447`** (`dyn`이 가리키는 동안 `x` 값 재대입은 dangling이 아니므로 허용) |

- **허용 예**:

```swift
var a: [f32];
a.push(1.0f32);
var sp: Span<f32> = a.span();
sp[0] = 2.0f32; // sp가 사용되는 동안 a는 재할당되지 않음
a.push(2.0f32); // sp의 마지막 사용 이후이므로 허용
```

- **금지 예(정적 `E0445`)**:

```swift
var a: [f32];
a.push(1.0f32);
var sp: Span<f32> = a.span();
a.push(2.0f32); // 재할당 가능; sp는 이제 dangling!
let _x: f32 = sp[0]; // 위 push에서 E0445
```

- **추적 한계**: 루트 심볼 단위 추적(전역/필드/매개변수 포함, `enum`/`match` 페이로드 경유 파생 포함), 호출 경계는 전역 백킹 스토어에만 적용, `@pas`/raw pointer 변이는 미추적. `@pas` 블록의 전역 쓰기는 휴리스틱 텍스트 스캔으로 탐지되어 `E0450`/`W0451`로 보고된다.

## 4. 앨리어싱 규칙 (`E0446`)

하나의 호출 지점에서 `inout` 앨리어싱은 **정적으로 거부(`E0446`)**된다. 위치는 루트 변수(선언 정체성 포함) + 필드 경로로 비교하고, 인덱스 세그먼트는 보수적 와일드카드(`arr[i]`는 `arr[j]`와 겹칠 수 있음)이며 경로는 자신이 접두인 모든 경로와 겹친다(`&obj` vs `&obj.y`).

- **중복 `inout`(`foo(&x, &x)`)**: **정적 `E0446`**. 인자 검사를 거치는 모든 호출 형태(자유 함수, 메서드, `dyn`/제네릭 메서드, 가져온 유닛 함수, 함수 포인터)에 적용.
- **같은 객체에 `const` + `inout`(`foo(x, &x)`)**: **정적 `E0446`**(FPC가 `const`를 참조로 전달할 수 있음).
- **`mutating` 메서드 + 수령자 필드를 `inout`(`obj.step(&obj.y)`)**: **정적 `E0446`** — 수령자 경로를 모든 `inout` 인자 경로와 비교한다(struct, extension, `dyn`, 제네릭 제약 메서드).
- **검사하지 않는 한계**: 인자 안의 중첩 호출이 만드는 앨리어싱(`foo(&x, bar(&x))` — 인자 평가 순서 미지정, [runtime-constraints.md](runtime-constraints.md) §4.2), `@pas` 블록, raw pointer/`unsafe` 경유. 같은 변수를 순차 호출에서 재사용하는 것은 허용.
- **`copy(&dst, src)`**: FPC `System.Move(src, dst, SizeOf(dst))` 방출 — **겹침 안전**(C `memmove`와 동일), `E0446` 예외.

### 4.1 `match` 0-복사 `let` 바인딩 (`E0448`)

- `match (let v)` 바인딩은 불변이며(쓰면 `E0411`) 스크루티니 페이로드 필드를 직접 앨리어싱한다(0-복사).
- `v`가 살아있는 동안(암 안 마지막 사용까지) 스크루티니를 변이하면(스크루티니 경로 대입, `mutating` 메서드 호출, `&`(`inout`) 전달) **정적 `E0448`**이다. 암 안에서 `v`의 마지막 사용 이후 변이는 허용된다.

## 5. `unchecked` / UB 경계

- `unsafe`와 `@pas`는 메모리 규칙을 완화하지 않거나 신뢰 경계가 되며, 자세한 effect·UB 목록은 [effects-ffi.md](effects-ffi.md)와 [runtime-constraints.md](runtime-constraints.md)를 참조한다.
