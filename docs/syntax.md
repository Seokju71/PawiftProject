# 어휘·문법

> 역할: 어휘 규칙, 리터럴, 키워드, 연산자 우선순위, EBNF 문법을 정의
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [index](index.md), [types](types.md), [effects-ffi](effects-ffi.md), [diagnostics](diagnostics.md)

## 1. 주석과 식별자

- 한 줄 주석: `// ...`
- 블록 주석: `/* ... */` (중첩 가능)
- 식별자: `[A-Za-z_][A-Za-z0-9_]*`
- **대소문자 무시 충돌 검사(`E0415`)**: Free Pascal이 대소문자를 구분하지 않으므로, 같은 스코프에서 ASCII 대소문자만 다른 두 심볼(`foo` vs `Foo`) 선언은 컴파일 타임 에러(`E0415`)다. 정확히 같은 이름의 중복 선언은 `E0421`이다.
- Pascal 예약어(`label`, `set`, `result`, `end`, `begin`, `type`, `unit`, `var`, `string`, `in`, `mod`, `div`, `shl`, `shr` 등)는 방출 Pascal에서 대소문자 무시 비교 후 `_` 접미사로 망글링한다.

## 2. 리터럴

### 2.1 정수와 부동소수점

- **정수**: 10진수(`42`, `1_000`), 16진수(`0xFF`), 2진수(`0b1010`), 8진수(`0o755`).
  - 접미사 없는 정수(`IntLiteral`)는 기대 정수 타입(`i8`..`i64`, `u8`..`u64`)으로 통일된다. 기대 타입이 없는 `let x = 42;`는 `E0416`(타입 주석 필요)으로 실패한다. 목표 폭을 넘는 오버플로는 `E0403`이다.
- **부동소수점**: `3.14`, `1e-5`, 선택적 폭 접미사 `f32`/`f64`(`1.0f32`, `0.5f64`).
  - 접미사 없는 부동소수점 리터럴(`FloatLiteral`)은 주석·매개변수·반환 타입·이항 연산 상대편에서 `f32`/`f64` 문맥 타입을 채택한다. 문맥이 없는 `let x = 1.0;`은 `E0416`으로 실패하므로 타입을 주석하거나 접미사를 붙인다(`1.0f32`/`1.0f64`).
  - 과거 `MANUAL.md`의 `E0402` 표기는 실제 진단 표에 존재하지 않으며 `E0416`으로 정정한다.

### 2.2 문자열 (`@cold`, `Alloc | StringOp`)

- **표준**: `"hello\n"` (이스케이프: `\n`, `\r`, `\t`, `\"`, `\\`, `\0`).
- **보간**: `"gain=\(g:.2f), n=\(n:04d), hex=\(v:x)/\(v:X), ok=\(flag)"`. 지원 포맷 지정자: `:.Nf`, `:0Nd`, `:x`, `:X` (미지원 지정자는 `E0403`).
- **멀티라인**: `"""..."""` (선택적 선행 개행과 닫는 구분자 줄의 들여쓰기를 제거하며, 이스케이프를 지원하고 보간은 지원하지 않는다).
- **Raw**: `#"C:\path "hi""#` 또는 `##"..."##` (이스케이프·보간 처리 없음).
- **Byte String (`@realtime` 안전)**: `b"gain"` → 정적 ROM `Span<u8>` (힙 할당 없음, `Alloc`-free; `\n`, `\r`, `\t`, `\"`, `\\`, `\0` 지원).
- **불리언**: `true`, `false`.

문자열 보간·출력 예:

```swift
let msg: String = "\(name): n=\(count:04d), g=\(gain:.2f), hex=\(255:x)";
println(msg); // print / println은 @cold (Io effect)
```

### 2.3 키워드 집합 (30개)

원본 스펙 제목의 “31 Keywords”는 나열된 30개 및 `src/lexer.rs`의 `match_kw`와 불일치하므로 30개로 정정한다.

```text
module   import   typealias  const     var      let
func     struct   enum       interface extension
match    return   if         else      while    for      in
break    continue defer      unsafe    as       fn       inout
true     false    self       dyn       mutating
```

- **논리 연산자**: C 스타일 `&&`, `||`, `!` (`and`, `or`, `not` 아님).
- **범위 연산자**: `a..<b` (반개방), `a...b` (폐구간).
- **세미콜론**: 모든 비블록 선언·문장 뒤에 필수(`module`, `import`, `@pas_uses`, `const`, `typealias`, `let`, `var`, 구조체 필드, 인터페이스 메서드 시그니처, `return`, `break`, `continue`, `defer`, 대입, 표현식 문장). `{ ... }` 블록 뒤에는 `;`를 생략한다.

### 2.4 변수·상수와 제어문 예

```swift
const SR: f32 = 48000.0f32;   // 컴파일 타임 상수 (상수 폴딩만 허용)
let gain: f32 = 0.5f32;       // 불변 지역 변수
var acc: f32 = 0.0;           // 가변 지역 변수 (타입 애노테이션이 있으면 0.0 -> f32 추론)
```

- 논리 연산자는 `&&`, `||`, `!`를 사용한다.
- `for`는 반개방(`..<`)과 폐구간(`...`) 범위를 지원한다.
- 접미 `?`는 `Result<T, E>`/`T?`를 풀어 `Ok`/`some` 값을 내고, `err`/`none`이면 현재 함수에서 같은 `E`의 `err(..)`/`none`을 반환한다. `&&`/`||`/`??`의 우변처럼 조건부 평가되는 위치에는 쓸 수 없다(`E0403`).

```swift
for i: i32 in 0..<8 {
  // 0, 1, 2, 3, 4, 5, 6, 7
}
for i: i32 in 1...4 {
  // 1, 2, 3, 4
}
```

## 3. 연산자와 우선순위 (낮음 → 높음)

1. `??` (옵셔널 nil-coalescing, 우결합)
2. `||` (논리 OR — `{$BOOLEVAL OFF}`로 단락 평가 보장)
3. `&&` (논리 AND — `{$BOOLEVAL OFF}`로 단락 평가 보장)
4. `|` (비트 OR)
5. `^` (비트 XOR)
6. `&` (비트 AND)
7. `==` `!=` `<` `<=` `>` `>=`
8. `..<` `...` (범위)
9. `<<` `>>` (비트 시프트)
10. `+` `-`
11. `*` `/` `%` (`/`는 **부동소수점 전용**; 정수 나눗셈은 `idiv(a, b)`)
12. `as` (명시적 수치 캐스트, 또는 `&x as dyn I`)
13. 접두 단항: `-`, `!`, `~`, `&` (`inout` 호출 인자, `copy(&dst, src)`, `&x as dyn I`에만 사용)
14. 접미: `call(...)`, `genericCall<T>(...)`, `index[i]`, `slice[a..<b]`, `field.x`, `method(...)`, `unwrap!`, `propagate?`

## 4. 정식 문법 (EBNF)

```ebnf
File          = { TopDecl } ;

TopDecl       = "module" IDENT ";"
              | "import" IDENT { "," IDENT } ";"
              | "@" "pas_uses" "(" AttrArg { "," AttrArg } ")" ";"
              | { Attr } ( StructDecl | EnumDecl | InterfaceDecl | ExtensionDecl
                         | FuncDecl | TypeAliasDecl | ConstDecl | VarDecl ) ;

Attr          = "@" IDENT [ "(" [ AttrArg { "," AttrArg } ] ")" ] ;
AttrArg       = [ IDENT ":" ] ( STR_LIT | INT_LIT | IDENT ) ;

TypeAliasDecl = "typealias" IDENT "=" Type ";" ;
ConstDecl     = "const" IDENT ":" Type "=" Expr ";" ;
VarDecl       = "var" IDENT ":" Type [ "=" Expr ] ";" ;

StructDecl    = "struct" IDENT [ GenericParams ] [ ":" TypeList ]
                "{" { FieldDecl | MethodDecl } "}" ;
FieldDecl     = IDENT ":" Type ";" ;   (* 필드 초기화는 E0414로 거부 *)

EnumDecl      = "enum" IDENT "{" EnumCase { "," EnumCase } [ "," ] "}" ;
EnumCase      = IDENT [ "(" Type { "," Type } ")" ] ;

InterfaceDecl = "interface" IDENT "{" { { Attr } [ "mutating" ] FuncSig ";" } "}" ;
ExtensionDecl = "extension" Type "{" { MethodDecl } "}" ;   (* 구체 타입 전용 *)

FuncDecl      = "func" IDENT [ GenericParams ] "(" [ ParamList ] ")" [ "->" Type ]
                ( Block | ";" ) ;     (* ";"는 @extern 전용 *)
FuncSig       = "func" IDENT [ GenericParams ] "(" [ ParamList ] ")" [ "->" Type ] ;
MethodDecl    = { Attr } [ "mutating" ] FuncDecl ;

GenericParams = "<" GenericParam { "," GenericParam } ">" ;
GenericParam  = [ "const" ] IDENT [ ":" IDENT { "+" IDENT } ] ;  (* "const" 형: 정수값 파라미터 *)
TypeArg       = Type | INT_LIT ;                                  (* Named<...> 및 호출 인자 목록 *)

ParamList     = Param { "," Param } ;
Param         = [ "const" | "inout" ] IDENT ":" [ "inout" ] Type ;

Type          = TypePrimary [ "?" ] ;
TypePrimary   = IDENT [ "." IDENT ] [ "<" Type { "," Type } ">" ]
              | "[" Type ";" Expr "]"        (* 고정 배열, 컴파일 타임 길이 >= 1 *)
              | "[" Type "]"                 (* @cold 동적 배열 *)
              | "dyn" IDENT                  (* 인터페이스 fat pointer *)
              | [ "@realtime" ] "func" "(" [ Type { "," Type } ] ")" [ "->" Type ] ;

Block         = "{" { Stmt } "}" ;
Stmt          = LetStmt | VarStmt | AssignStmt | ReturnStmt
              | IfStmt | WhileStmt | ForStmt | MatchStmt
              | DeferStmt | UnsafeBlock | PasBlock | Block
              | "break" ";" | "continue" ";" | Expr ";" ;

LetStmt       = "let" IDENT [ ":" Type ] [ "=" Expr ] ";" ;
VarStmt       = "var" IDENT ":" Type [ "=" Expr ] ";" ;
AssignStmt    = Expr ( "=" | "+=" | "-=" | "*=" | "/=" | "%="
                     | "&=" | "|=" | "^=" | "<<=" | ">>=" ) Expr ";" ;
ReturnStmt    = "return" [ Expr ] ";" ;
DeferStmt     = "defer" Expr ";" ;
IfStmt        = "if" Expr Block [ "else" ( IfStmt | Block ) ] ;
WhileStmt     = "while" Expr Block ;
ForStmt       = "for" IDENT [ ":" Type ] "in" Expr Block ;
MatchStmt     = "match" Expr "{" { Pattern "=>" Block } "}" ;
UnsafeBlock   = "unsafe" Block ;
PasBlock      = "@pas" "{" <raw Pascal code> "}" ;

Pattern       = PatternAtom { "|" PatternAtom } ;
PatternAtom   = "_"
              | "let" IDENT
              | IDENT { "." IDENT } [ "(" [ Pattern { "," Pattern } ] ")" ]
              | [ "-" ] INT_LIT
              | "true" | "false" ;

Expr          = CoalesceExpr ;
(* 우선순위 상승: §3의 ?? → || → && → | → ^ → & → cmp → range → shift → add → mul → as → unary → postfix *)
PostfixExpr   = PrimaryExpr { CallSuffix | IndexSuffix | MemberSuffix | "!" | "?" } ;
CallSuffix    = [ [ "::" ] "<" TypeArg { "," TypeArg } ">" ]
                "(" [ Arg { "," Arg } ] ")" ;
Arg           = [ IDENT ":" ] Expr ;
IndexSuffix   = "[" Expr "]" ;
MemberSuffix  = "." IDENT ;
PrimaryExpr   = INT_LIT | FLOAT_LIT | "true" | "false" | STR_LIT | BYTE_STR_LIT
              | STR_INTERP | IDENT | "(" Expr ")"
              | "[" [ Expr { "," Expr } [ "," ] ] "]"
              | "fn" "(" [ ParamList ] ")" [ "->" Type ] Block ;
```

### 4.1 제네릭 호출 표기

- 타입 추론이 가능한 호출은 `f<T>(...)` 형태의 추론적 제네릭 인자를 허용한다.
- const 제네릭 인자는 값 인자에서 추론할 수 없으므로 호출부에서 명시한다: `sumArr::<4>(a)`.
- EBNF의 `CallSuffix`는 `[ "::" ]` 선택 접두를 포함해 두 표기를 모두 표현한다.

### 4.2 제거/미지원 구문 (L13 Grammar Diet)

- 기본 매개변수 값 없음(`func f(x: i32 = 0)` 금지)
- 옵셔널 체이닝 없음(`a?.b` 금지)
- 튜플 없음(`(i32, f32)` 금지)
- `if`/`match` 표현식 없음(문장 전용)
- 캡처 클로저 없음(`fn` 캡처 → `E0436`)
- 배경과 전체 목록은 [decisions/0003-l13-grammar-diet.md](decisions/0003-l13-grammar-diet.md)를 참조한다.

## 5. Swift와의 문법 차이

세미콜론 필수, 메서드 내 필드 직접 접근, `self.` 금지, `idiv`, 리터럴 접미사, `var` 타입 주석 필수 등 문법 차이의 전체 표는 [swift-differences.md](swift-differences.md)를 참조한다.
