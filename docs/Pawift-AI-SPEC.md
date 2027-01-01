# Pawift Language & Compiler Specification for AI Agents (v0.1.0)

> **Purpose**: Single-file, self-contained specification of the **Pawift** programming language (`v0.1.0`), its Two-Track (`@realtime` vs general/`@cold`) static semantics, Rust compiler (`std`-only Rust → Free Pascal `>= 3.2.2` backend, verified with `3.2.2` and `3.2.4-rc2`), runtime (`s2p_rt.pas`), standard library (`/lib/`), CLI/install layout, and exact code-generation invariants. Supported targets: `x86_64-linux` and Intel `x86_64-macos`.
> An AI given **only this file** should be able to write valid, zero-warning Pawift code on the first try without hallucinating Swift semantics.

---

## 1. Design Philosophy & Architecture Overview

- **Identity**: Statically typed, GC-free, Swift-inspired systems & realtime audio DSP language transpiling to Free Pascal (`{$mode objfpc}{$H+}`).
- **Two-Track Strategy**:
  - **Track A (`@realtime` hot path)**: Zero heap allocation (`Alloc | StringOp | Exception | Io` statically rejected with `E0301` + debug runtime `RealtimeGuard`), fixed-width numerics, 64-byte implicit copy prohibition (`E0404`/`E0405`), `Span<T>`, scratch `Arena`, `@align(16|32)`, FTZ/DAZ denormal flush, `Ptr<T>`/`MutPtr<T>`, Zero-Exception `defer`, and `@pas { ... }` escape hatch.
  - **Track B (general / `@cold` path)**: Ergonomic syntax for setup, loading, and tooling (`String` with interpolation/multiline/raw, `[T]` dynamic arrays, `Result<T, E>`, `T?` + `??`, deferred `let`, `print`/`println`). Effect propagation prevents Track B features from leaking into `@realtime`.
- **Compilation Pipeline**:
  ```text
  .sw source(s)
    → Lexer (src/lexer.rs)
    → Hand-written LL(1) + Speculative-Generic Recursive-Descent Parser (src/parser.rs)
    → Typechecker + Effect/Copy/Definite-Assign/Escape Verifier (src/typecheck.rs)
    → Multi-Unit DAG Loader & Topological Compiler (src/multiunit.rs)
    → Free Pascal Emitter (src/emit.rs)
    → Free Pascal Compiler (fpc >= 3.2.2, -Sew) → Native Binary
  ```
- **Standard FPC Flags**:
  - Debug (default): `fpc -O1 -CfSSE42 -Cr- -Sew -dS2P_RT_GUARD`
  - Release (`--release`): `fpc -O3 -CfSSE42 -Cr- -Sew`
  - **`-Sew` (warnings as errors)** is always enabled: emitted Pascal must have **zero warnings**.

---

## 2. Lexical Specification

### 2.1 Comments & Identifiers
- Line comments: `// ...`
- Block comments: `/* ... */` (nestable)
- Identifiers: `[A-Za-z_][A-Za-z0-9_]*`
  - **Case-insensitive collision check (`E0415`)**: Because Free Pascal is case-insensitive, declaring two symbols in the same scope differing only by ASCII case (`foo` vs `Foo`) is a compile-time error (`E0415`). Exact duplicate declaration is `E0421`.
  - Pascal reserved words (`label`, `set`, `result`, `end`, `begin`, `type`, `unit`, `var`, `string`, `in`, `mod`, `div`, `shl`, `shr`, etc.) are mangled with a trailing `_` in emitted Pascal.

### 2.2 Literals
- **Integer**: Decimal (`42`, `1_000`), hex (`0xFF`), binary (`0b1010`), octal (`0o755`).
  - Unsuffixed integers (`IntLiteral`) unify with expected integer types (`i8`..`i64`, `u8`..`u64`); unconstrained `let x = 42;` fails with `E0416` (annotate type). Overflow against target width fails with `E0403`.
- **Float**: `3.14`, `1e-5`, with optional width suffix `f32` or `f64` (`1.0f32`, `0.5f64`).
  - Unsuffixed float literals (`FloatLiteral`) adopt contextual `f32`/`f64` from annotations, parameters, returns, or binary partner. Unconstrained `let x = 1.0;` fails with **`E0416`** — annotate or suffix (`1.0f32` / `1.0f64`).
- **String (`@cold`, `Alloc | StringOp`)**:
  - Standard: `"hello\n"` (escapes: `\n`, `\r`, `\t`, `\"`, `\\`, `\0`).
  - **Interpolation**: `"gain=\(g:.2f), n=\(n:04d), hex=\(v:x)/\(v:X), ok=\(flag)"`. Supported format specifiers: `:.Nf`, `:0Nd`, `:x`, `:X` (unsupported spec → `E0403`).
  - **Multiline**: `"""..."""` (strips optional leading newline and closing-delimiter line indentation; supports escapes, no interpolation).
  - **Raw**: `#"C:\path "hi""#` (or `##"..."##`; no escape or interpolation processing).
- **Byte String (`@realtime` safe)**: `b"gain"` → static ROM `Span<u8>` (zero heap allocation, `Alloc`-free; supports `\n`, `\r`, `\t`, `\"`, `\\`, `\0`).
- **Boolean**: `true`, `false`.

### 2.3 Exact Keyword Set (31 Keywords)
```text
module   import   typealias  const     var      let
func     struct   enum       interface extension
match    return   if         else      while    for      in
break    continue defer      unsafe    as       fn       inout
true     false    self       dyn       mutating
```
- **Logical operators**: C-style `&&`, `||`, `!` (NOT `and`, `or`, `not`).
- **Range operators**: `a..<b` (exclusive end), `a...b` (inclusive end).
- **Semicolons**: Required after all non-block declarations and statements (`module`, `import`, `@pas_uses`, `const`, `typealias`, `let`, `var`, struct fields, interface method signatures, `return`, `break`, `continue`, `defer`, assignments, expression statements). Omit `;` after `{ ... }` blocks.

### 2.4 Operators & Precedence (Lowest → Highest)
1. `??` (optional nil-coalescing, right-associative)
2. `||` (logical OR — short-circuit guaranteed via `{$BOOLEVAL OFF}`)
3. `&&` (logical AND — short-circuit guaranteed via `{$BOOLEVAL OFF}`)
4. `|` (bitwise OR)
5. `^` (bitwise XOR)
6. `&` (bitwise AND)
7. `==` `!=` `<` `<=` `>` `>=`
8. `..<` `...` (range)
9. `<<` `>>` (bit shift)
10. `+` `-`
11. `*` `/` `%` (`/` is **float-only**; use `idiv(a, b)` for integer division)
12. `as` (explicit numeric cast, or `&x as dyn I`)
13. Prefix unary: `-`, `!`, `~`, `&` (only for `inout` call-site args, `copy(&dst, src)`, or `&x as dyn I`)
14. Postfix: `call(...)`, `genericCall<T>(...)`, `index[i]`, `slice[a..<b]`, `field.x`, `method(...)`, `unwrap!`

---

## 3. Formal Grammar (Synchronized with `src/parser.rs`)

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
FieldDecl     = IDENT ":" Type ";" ;   (* field initializers rejected with E0414 *)

EnumDecl      = "enum" IDENT "{" EnumCase { "," EnumCase } [ "," ] "}" ;
EnumCase      = IDENT [ "(" Type { "," Type } ")" ] ;

InterfaceDecl = "interface" IDENT "{" { { Attr } [ "mutating" ] FuncSig ";" } "}" ;
ExtensionDecl = "extension" Type "{" { MethodDecl } "}" ;   (* concrete types only *)

FuncDecl      = "func" IDENT [ GenericParams ] "(" [ ParamList ] ")" [ "->" Type ]
                ( Block | ";" ) ;     (* ";" only for @extern *)
FuncSig       = "func" IDENT [ GenericParams ] "(" [ ParamList ] ")" [ "->" Type ] ;
MethodDecl    = { Attr } [ "mutating" ] FuncDecl ;

GenericParams = "<" GenericParam { "," GenericParam } ">" ;
GenericParam  = [ "const" ] IDENT [ ":" IDENT { "+" IDENT } ] ;  (* "const" form: integer-valued parameter *)
TypeArg       = Type | INT_LIT ;                                  (* in Named<...> and call::<...> argument lists *)

ParamList     = Param { "," Param } ;
Param         = [ "const" | "inout" ] IDENT ":" [ "inout" ] Type ;

Type          = TypePrimary [ "?" ] ;
TypePrimary   = IDENT [ "." IDENT ] [ "<" Type { "," Type } ">" ]
              | "[" Type ";" Expr "]"        (* fixed array, compile-time len >= 1 *)
              | "[" Type "]"                 (* @cold dynamic array *)
              | "dyn" IDENT                  (* interface fat pointer *)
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
(* Precedence climbing per §2.4: ?? → || → && → | → ^ → & → cmp → range → shift → add → mul → as → unary → postfix *)
PostfixExpr   = PrimaryExpr { CallSuffix | IndexSuffix | MemberSuffix | "!" } ;
CallSuffix    = [ "<" Type { "," Type } ">" ] "(" [ Arg { "," Arg } ] ")" ;
Arg           = [ IDENT ":" ] Expr ;
IndexSuffix   = "[" Expr "]" ;
MemberSuffix  = "." IDENT ;
PrimaryExpr   = INT_LIT | FLOAT_LIT | "true" | "false" | STR_LIT | BYTE_STR_LIT
              | STR_INTERP | IDENT | "(" Expr ")"
              | "[" [ Expr { "," Expr } [ "," ] ] "]"
              | "fn" "(" [ ParamList ] ")" [ "->" Type ] Block ;
```

> **Removed / Unsupported Constructs (L13 Grammar Diet)**:
> - No default parameter values (`func f(x: i32 = 0)`), no optional chaining (`a?.b`), no tuples (`(i32, f32)`), no `if`/`match` expressions, no capturing closures (`fn` capture → `E0436`).

---

## 4. Type System & Semantic Rules

### 4.1 Scalar Types & Arithmetic
| Pawift | Free Pascal | Size | Notes |
| :--- | :--- | :---: | :--- |
| `i8`, `i16`, `i32`, `i64` | `ShortInt`, `SmallInt`, `LongInt`, `Int64` | 1, 2, 4, 8B | Signed integers |
| `u8`, `u16`, `u32`, `u64` | `Byte`, `Word`, `LongWord`, `QWord` | 1, 2, 4, 8B | Unsigned integers |
| `f32`, `f64` | `Single`, `Double` | 4, 8B | IEEE 754 float |
| `bool` | `Boolean` | 1B | `true` / `false` |
| `String` | `AnsiString` (`{$H+}`) | 8B ptr | Managed refcounted (`@cold` only) |
| `void` | (procedure) | 0B | Omit `-> Type` on void functions |

- **No implicit numeric conversions**: all numeric conversions require `expr as TargetType`.
  - `as` converts **numeric ↔ numeric only** (casting `enum` with `as` is rejected with `E0423`).
  - Float → integer `as` truncates toward zero via FPC `Trunc()` (out-of-range float→int is **UB in release**; in `S2P_RT_GUARD` debug builds the source value is range-checked first — NaN, below-min, or at/above-max+1 traps via `rt_trap`).
- **Integer division & remainder**:
  - `/` is **float-only** (using `/` on integers is rejected with `E0403`). Use `idiv(a, b)` for integer division (emits Pascal `div`) and `%` for remainder (`mod`).
  - Allowed: `let a: i32 = 10; let b: i32 = 3; let q: i32 = idiv(a, b);` (requires typed integer operands) | Forbidden (`E0403`): `let q: i32 = a / b;`
- **Integer overflow**:
  - `i8`/`u8`/`i16`/`u16` `+`, `-`, `*` emit explicit bit-masked wrapping (`and $FF` / `and $FFFF`).
  - `i32`/`u32`/`i64`/`u64` compile with `-Cr-` (two's-complement wrapping).
  - Division/modulo by zero and negative or `>= width` bit shifts are **UB in release**; in `S2P_RT_GUARD` debug builds the divisor/shift count is checked first and traps via `rt_trap` (the check is emitted as `{$ifdef S2P_RT_GUARD}` statements around temp operands, so release code is unchanged).
- **Short-circuiting**: `&&` and `||` are guaranteed short-circuit (`{$BOOLEVAL OFF}`).

### 4.2 Value Semantics & 64-Byte Copy Rule (`E0404` / `E0405`)
- Structs and fixed arrays (`[T; N]`) are value types. Struct size is computed recursively with field alignment (`src/ty.rs:201`).
- **Threshold**: **64 bytes is allowed; `> 64` bytes (65B+)** triggers compile-time error on implicit copy:
  - `E0404`: assigning or initializing from an lvalue `> 64B` (RVO exception: direct `Expr::ArrayLit` or `Expr::Call` initializers/returns bypass `E0404`).
  - `E0405`: passing a `> 64B` value to a by-value parameter (also checked post-monomorphization for generics).
- **Handling `> 64B` values**:
  - Pass via `const x: Big` or `x: inout Big` (call site `&x`), or copy explicitly via `copy(&dst, src)`.
  - Allowed: `func sum(const b: Big) -> f32` | Forbidden (`E0405`): `func sum(b: Big) -> f32`
- **Array literal rule**: Bind `[...]` literals to a `let`/`var`/`const` before passing to struct constructors (inline array literals inside `Struct(v: [...])` are not promoted by the emitter).

### 4.3 `Span<T>`, `Arena`, `Ptr<T>`/`MutPtr<T>`, `[T]`, `T?`, `Result<T, E>`
- **`Span<T>`**: 16B fat pointer (`Ptr: ^T`, `Len: LongInt`), `@realtime` safe.
  - Read-only (`let s: Span<T>` / `buf: Span<T>`) vs writable (`var s: Span<T>` / `buf: inout Span<T>`). Writing through read-only span → `E0411`.
  - Escape (`E0418`): forbidden in struct fields, return types (except built-in `arena.alloc<T>(n)`), and array elements.
  - Creation: `arr.span()`, `da.span()`, `s.bytes()`, `b"..."`, `sp[a..<b]`, `unsafe { span_from_raw(p, n) }`.
  - Bounds checks: `sp[i]` and `sp[a..<b]` trap via `rt_trap` (`Halt(1)`) under `-dS2P_RT_GUARD`; omitted in `--release`.
- **`Arena`**: 24B `TS2pArena` (`Base`, `Cap`, `Offset`; debug-guard builds add an `Owner` thread-id field), `@realtime` safe, zero heap allocation.
  - `Arena(g_scratch.span())`, `arena.alloc<T>(n) -> Span<T>` (**16-byte fixed alignment** on absolute address in v0.1.0; `@align(32)` is not guaranteed by `arena.alloc`), `arena.reset()`, `arena.remaining() -> i32`, `arena.claim()` (thread-ownership transfer, §8.1).
  - Overflow or `n < 0` calls `rt_trap` (`Halt(1)` — immediate unrecoverable process termination).
- **`Ptr<T>` / `MutPtr<T>`**: 8B nullable raw pointers. `null_ptr()`, `p.is_null()`, `buf.ptr()` are safe; `p.read()`, `p.write(v)` (`MutPtr` only, else `E0427`), `p.add(n)`, `span_from_raw(p, n)` require `unsafe { ... }` (`E0437`). `unsafe` does NOT relax `@realtime`, 64B, or definite assignment.
- **`[T]` (`@cold` dynamic array)**: `Alloc` effect (`E0301` in `@realtime`). Implicit copy/value-pass forbidden (`E0404`/`E0405`); use `.clone()`, `const`, `inout`, or `.span()`. API: `.len`, `.push(v)`, `.resize(n)`, `.clear()`, `.clone()`, `.span()`.
- **`T?` & `Result<T, E>`**:
  - `T?`: `some(v)`, `none`, `opt ?? def`, `opt!` (`rt_trap` if `none`), exhaustive `match` (`some(let v)` / `none`).
  - `Result<T, E>`: explicit `ok(v)` / `err(e)`, zero-overhead variant record (`@realtime` safe), exhaustive `match` (`ok(let v)` / `err(let e)`, missing arm → `E0409`). `let` payload bindings use zero-copy field-reference substitution.

### 4.4 Structs, Enums, Methods, `extension`, `interface`, `dyn I`, Generics, `fn`, `let`
- **Structs**: Non-empty (`E0432`), no default field initializers (`E0414`), named construction `Point(x: 1.0f32, y: 2.0f32)`.
- **Methods**: Inside `struct` or `extension ConcreteType`. Access fields **directly by name** (do NOT write `self.field` — `self` is not a valid expression). Mutating methods require `mutating` and a `var`/`inout` receiver (`E0427`).
- **Interfaces & `dyn I`**:
  - Per-method `@realtime` in `interface`; implementing struct must satisfy `@realtime` (`E0417`/`E0301`).
  - `dyn I` is rejected (`E0418`) in struct fields, return types, and array elements; allowed in function parameters (`p: dyn I`, no `inout`) and local bindings. Cast via `&x as dyn I` (`x` must be mutable `var`/`inout`, else `E0429`).
- **Generics**: Constraints are `Numeric`, `Integer`, `SignedInt`, `UnsignedInt`, `Float`, or any user `interface`. Monomorphized per concrete `T`.
- **Const generics** (`<const N: i32>`, `E0452` on misuse): integer-valued parameters, monomorphized per positive integer literal argument. On `struct`: only const parameters are supported (type parameters → `E0452`), and every use must supply arguments (`Arr<4>`, construction `Arr<4>(...)`); a const parameter may size fixed arrays (`[f32; N]`) and may be used as an `i32` value inside generic function and method bodies (`0..<N`). Methods on a const-generic struct are monomorphized per const-argument tuple at call sites (receiver type `StructMono`, cached per `(struct, method, args)`; `mutating`/`@realtime` supported, body checked once per instantiation). Method-level generic parameters and interface conformance on const-generic structs remain `E0452`. On `func`: type and const parameters may be mixed in declaration order; const arguments must be given **explicitly at the call site** (`sumArr::<4>(a)`) since they cannot be inferred from value arguments. Each distinct argument tuple monomorphizes to a distinct Pascal type (`TArr__c4`, `sumArr__gc4`).
- **Pure `fn`**: `fn(x: f32) -> f32 { return x * 2.0f32; }` is an 8B function pointer with **no capture** (`E0436`). `@realtime func(...)` accepts only effect-free functions; calling non-`@realtime` `func(...)` inside `@realtime` is `E0301`.
- **`let` / `var` annotations & deferred `let`**:
  - `var x: T [= expr];` always requires `: T`.
  - `let x = expr;` allows omitting `: T` when `expr` has a concrete type; unsuffixed numeric literals (`let x = 1.0;`) and deferred `let x: T;` require `: T` (`E0416`).
  - Deferred `let x: T;` must be initialized on all paths before read (`E0425`), and cannot be re-assigned (`E0411`).

---

## 5. Lifetime & Invalidation Rules

Span/pointer invalidation is **statically checked (E0445)** by lexical borrow analysis: the typechecker tracks each `Span<T>`/`c_str` pointer's backing store (root variable) and rejects mutating that backing store while the borrow is still live. Liveness ends at the borrow's **last textual use** in the enclosing function (loop-carried uses inside a loop body count as live for the whole loop). Mutations inside `defer` are judged at enclosing-block exit: allowed iff the borrow's last use is inside that block (loop-carried uses excepted). Passing the backing store as `&` (`inout`) while a borrow is live is likewise `E0445`. The check also crosses call boundaries for **global** backing stores: each function's directly mutated globals (assignments, mutating-method receivers, `inout` passes, `push`/`resize`/`clear`) are computed and propagated transitively over the call graph, and a call site is `E0445` if the callee's transitive mutated-global set intersects the caller's live global borrows at that point (dyn/function-pointer calls are treated conservatively as mutating any global). Mutation via `@pas`/raw pointers and spans derived through enum/match payloads are not tracked (see Known limits below).

| Resource | Invalidation Condition | Enforcement |
| :--- | :--- | :--- |
| `Span<T>` from `[T]` | Calling `.push()`, `.resize()`, or `.clear()` on the backing `[T]`, or passing it `&` (`inout`), while a derived `Span` is live | **Static `E0445`** |
| `Span<T>` from `[T; N]` | Backing array goes out of scope (prevented across functions by `E0418`); overwriting array mutates what the span observes | Escape: `E0418`; mutation: valid shared view |
| `Span<u8>` from `s.bytes()` | Reassigning the backing `String` while the `Span<u8>` is live | **Static `E0445`** |
| `Ptr<u8>` from `s.c_str()` | Reassigning the backing `String` while the pointer is live; storing the pointer into a struct field, return value, or array element | **Static `E0445` / escape `E0418`** |
| `Span<T>` from `arena.alloc<T>` | Calling `arena.reset()` while an allocated `Span` is live, or passing `&arena` (`inout`) while one is live (covers callee-side `reset()`) | **Static `E0445`** |
| `dyn I` from `&x as dyn I` | Backing struct `x` must outlive the `dyn I` fat pointer. When the block scope that declared `x` ends, any outer-scope `dyn` variable still bound to `x` dangles | Escape: `E0418`; scope exit: **static `E0447`** (reassigning `x`'s value while a `dyn` points at it is not dangling and stays allowed) |

- **Allowed**:
  ```swift
  var a: [f32];
  a.push(1.0f32);
  var sp: Span<f32> = a.span();
  sp[0] = 2.0f32; // a is not reallocated while sp is used
  a.push(2.0f32); // allowed only after sp's last use
  ```
- **Forbidden (static `E0445`)**:
  ```swift
  var a: [f32];
  a.push(1.0f32);
  var sp: Span<f32> = a.span();
  a.push(2.0f32); // may reallocate; sp is now dangling!
  let _x: f32 = sp[0]; // E0445 at the push above
  ```
- Known limits: tracking is by root symbol (globals/fields/params included) and crosses call boundaries only for global backing stores (see above); mutation via `@pas`/raw pointers and spans derived through enum/match payloads are not tracked.

---

## 6. Aliasing Rules

Inout aliasing within a single call site is **statically rejected (`E0446`)**. Locations are compared by root variable (incl. decl identity) + field path; an index segment is a conservative wildcard (`arr[i]` may overlap `arr[j]`), and a path overlaps any path it prefixes (`&obj` vs `&obj.y`).

- **Duplicate `inout` (`foo(&x, &x)`)**: **Static `E0446`**. Applies to every call form routed through argument checking (free functions, methods, `dyn`/generic methods, imported unit functions, function pointers).
- **`const` + `inout` on the same object (`foo(x, &x)`)**: **Static `E0446`** (FPC may pass `const` by reference).
- **`mutating` method + receiver field as `inout` (`obj.step(&obj.y)`)**: **Static `E0446`** — the receiver path is checked against every `inout` argument path (struct, extension, `dyn`, and generic-constraint methods).
- **Not checked (documented limits)**: aliasing created by nested calls inside an argument (`foo(&x, bar(&x))` — argument evaluation order is unspecified, §8.2), by `@pas` blocks, or through raw pointers/`unsafe`. Sequential calls reusing the same variable are fine.
- **`copy(&dst, src)`**: Emits FPC `System.Move(src, dst, SizeOf(dst))` — **overlap-safe** (like C `memmove`); exempt from `E0446`.
- **`match` zero-copy `let v` bindings**: `v` is immutable (`E0411` on write) and aliases the scrutinee's payload field directly. Mutating the scrutinee while `v` is still live (until its last use in the arm) — by assignment to the scrutinee path, a mutating method call on it, or passing it `&` (`inout`) — is **static `E0448`**. Mutation after `v`'s last use in the arm is allowed.

---

## 7. Attributes, Effects, `defer`, & `@pas` Contract

### 7.1 Attributes
| Attribute | Target | Exact Syntax & Meaning |
| :--- | :--- | :--- |
| `@realtime` | `func`, method, iface sig, `func(...)` type | Zero-alloc static guarantee (`E0301` on `Alloc`/`StringOp`/`Exception`/`Io`) + debug `RealtimeGuard` |
| `@cold` | `func`, method | Documentary marker for non-realtime code (same inferred effect rules as unannotated functions) |
| `@pub` | top-level `func`, `struct`, `enum`, `interface`, `const`, `typealias` | Exported in FPC unit `interface` section |
| `@inline` | `func`, method | Emits FPC `inline;` |
| `@align(16)` / `@align(32)` | `struct`, top-level `var` | Emits `{$PUSH}{$CODEALIGN RECORDMIN=N}` / `VARMIN=N` (other values → `E0403`) |
| `@pas_uses("UnitA", "linux:Linux", ...);` | top-level standalone decl | Injects unconditional or `{$ifdef cond}Unit, {$endif}` into Pascal `uses` |
| `@extern(name: "...", lib: "...", cc: cdecl)` | bodyless `func ...;` (`E0435` if body) | C ABI external declaration; **requires separate `@effect(...)`** (`E0433`) |
| `@export(name: "...", cc: cdecl)` | non-generic `func` with body (`E0434`/`E0435`) | Exports C ABI symbol; **requires separate `@effect(...)`** (`E0433`) |
| `@effect(none \| alloc \| stringop \| exception \| io)` | `@extern` / `@export` `func` | Declares FFI effect contract (unknown name → `E0433`). False claim is **UB** |
| `@pas_effect(none \| alloc \| stringop \| exception \| io)` | `func` / method containing `@pas` | Declares the effect contract of the function's `@pas` blocks (unknown name → `E0450`). Unioned into the function's direct effects, so `@realtime` callers are `E0301`-checked against it; declaring a forbidden effect on an `@realtime` function is `E0450`. False claim is **UB** |

- **Allowed `@extern`**:
  ```swift
  @extern(name: "sinf", lib: "m", cc: cdecl)
  @effect(none)
  func c_sinf(x: f32) -> f32;
  ```
- **Forbidden (`E0433`)**: `@extern(name: "sinf") func c_sinf(x: f32) -> f32;` (missing `@effect(...)`).

### 7.2 `defer`, `forward;` Hoisting, Sibling Locals, SourceMap
- **`defer <expr>;`**: LIFO cleanup at block exit.
  - `@realtime` (**Zero-Exception**): expanded inline before every `return`, `break`, `continue`, and normal block exit — **never** emits `try..finally`. Non-`@realtime` calls inside `@realtime` `defer` → `E0301`.
  - General / `@cold`: emitted via nested `try ... finally ... end;`.
- **Global `forward;` hoisting**: Call-before-declare (`main()` at top), mutual recursion, and struct-method → private-helper calls automatically emit `forward;` prototypes.
- **Sibling-block locals**: Distinct sibling blocks declaring the same name with different types automatically mangle to `x`, `x__1`, etc.
- **SourceMap diagnostics**: CLI prints `.sw:line:col` caret snippets for Pawift errors and reverse-maps FPC `.pas(line,col)` errors back to `.sw` lines.

### 7.3 `@pas { ... }` Escape Hatch Contract
- Statement-level raw Pascal block; automatically treated as `unsafe`.
- **Typechecker trusts `@pas` semantics**: beyond the `@realtime` token scan (§7.3 rule 7) and the `@pas_effect` declaration (§7.1), it does NOT verify effects, 64B copy rules, definite assignment, or span escape inside `@pas { ... }`. Violating Pawift invariants inside `@pas` is **UB**.
- **Rules inside `@pas { ... }`**:
  1. **No `var` declarations inside `begin..end`**: declare locals in Pawift before `@pas { ... }`.
  2. **Variable names**: Pawift emits raw text verbatim (no interpolation). Use mangled Pascal names for Pascal reserved words (`label_`, `set_`, `result_`) or sibling-mangled locals (`x__1`).
  3. **RTL qualification**: prefer `System.*` / `SysUtils.*` to avoid name shadowing.
  4. **Intentional integer wrap**: wrap hashing/PRNG arithmetic in `{$push}{$Q-}{$R-} ... {$pop}`.
  5. **Exceptions & `defer`**: in Track B, an FPC exception inside `@pas` triggers enclosing `defer` (`try..finally`) before terminating the process; in `@realtime`, `try..finally` is not emitted so exceptions bypass `defer` and terminate.
  6. **`RealtimeGuard` scope**: under `-dS2P_RT_GUARD`, `RealtimeGuard` catches **only FPC heap allocations** (`GetMem`/`AllocMem`/`ReAllocMem`) inside `@realtime` `@pas` blocks. It does **NOT** catch OS locks, blocking I/O, syscalls, or C `malloc`.
  7. **Static token scan in `@realtime`**: the raw block text is token-scanned; `GetMem`/`AllocMem`/`ReAllocMem`/`FreeMem`, `WriteLn`/`ReadLn`, `Sleep`, `EnterCriticalSection`/`LeaveCriticalSection`, `Synchronize`, `WaitFor`, `Halt` (case-insensitive, token-boundary matched) are rejected with `E0450`. This is a heuristic backstop, not verification — renamed locals that collide with a token are rejected too (rename the local), and concealment via strings/comments is not detected. Non-`@realtime` `@pas` blocks are not scanned.
  8. **`@pas_effect` declaration**: declare the effects your `@pas` blocks perform (see §7.1). The declaration feeds effect inference for callers; lying is UB.

---

## 8. Concurrency & Explicit Non-Guarantees

### 8.1 Concurrency
- **No static `Send`/`Sync` checking** (the language has no thread-spawn construct to check against; threads are created via `@pas`/FFI): unsynchronized cross-thread sharing of globals, structs, `[T]`, or `String` is **UB [unchecked]**. What *is* checked is thread ownership of the two single-threaded runtime objects below, in debug (`S2P_RT_GUARD`) builds only.
- **Thread identity**: builtins `thread_id() -> u64` (TLS-anchor address, unique per thread, allocation-free) and `rt_trap()` (immediate `Halt(1)`).
- **`Arena`**: strictly **single-threaded** (`a.Offset` is non-atomic). `rt_arena_init` records the creating thread as owner; `alloc`/`reset` from any other thread `rt_trap` in guard builds. Transfer ownership explicitly with `arena.claim()` on the target thread before first use there (e.g. main-thread init → `claim()` at audio-thread entry). Release builds perform no check.
- **`String`**: FPC `AnsiString` uses atomic refcounting, but concurrent mutation without synchronization is **UB**.
- **`import sync;`**: `atomic_load_i32`, `atomic_store_i32`, `atomic_add_i32`, `atomic_cas_i32` use `ReadBarrier`/`WriteBarrier` + `Interlocked*` (full barrier on x86_64). `RingBufferF32` is strictly **SPSC** (single producer, single consumer); the first `push()` CAS-claims the producer thread id and the first `pop_or()` claims the consumer id — calls from any other thread `rt_trap` in guard builds (claiming is best-effort debug detection, not synchronization, and the checks run unconditionally in the `@realtime` lib code but cost only a few atomic loads). Same-thread push+pop is allowed. `reset()` clears both claims and `head`/`tail`; call it only before publishing the buffer. MPSC/MPMC use remains **UB**.

### 8.2 What Pawift Does Not Guarantee (Summary)
- **Evaluation order** inside one expression is unspecified (delegated to FPC) and order-dependent code is rejected statically: an expression (statement init/assignment/return/condition/defer) containing two or more *independent* effectful calls — neither sequenced after the other by data dependence — is `E0449`. A chain such as `f(g(x))` is fine (one independent effect); pure builtins (`min`/`max`/`clamp`/`bitcast`/`idiv`/`thread_id`, span/string view methods) and unit-qualified library calls without `Io`/inout parameters do not count as effectful. Sequence such calls in separate statements.
- **Exact `String` copy / refcount timing** beyond FPC `AnsiString` COW semantics.
- **Recovery from OOM or unhandled FPC exceptions** in Track B: terminates the process (`defer` runs via `try..finally` on unwind).
- **Recovery from `rt_trap`** (`Arena` overflow, debug `Span` OOB, `none!` unwrap): calls `Halt(1)` immediately.
- **Effects outside `Alloc | StringOp | Exception | Io`**: mutex locks and syscalls are not tracked by `EffectSet` (inside `@realtime` `@pas` blocks the common tokens are statically rejected, `E0450`; declare the rest with `@pas_effect`). Global mutation is not effect-tracked either, but assigning to a global inside an `@realtime` function emits warning `W0451`.

---

## 9. Built-in Functions, Methods & Standard Library (`/lib/`)

| Built-in | Signature / Usage | `@realtime` | Notes |
| :--- | :--- | :---: | :--- |
| `idiv(a, b)` | `(Int, Int) -> Int` | Yes | Integer division (`div`); `/` is float-only |
| `some(v)` / `none` | `T -> T?` / `T?` | Yes | Optional constructors |
| `ok(v)` / `err(e)` | `T -> Result<T, E>` / `E -> Result<T, E>` | Yes | Result constructors |
| `min(a, b)` / `max(a, b)` | `<T: Numeric>(T, T) -> T` | Yes | Polymorphic min/max |
| `clamp(x, lo, hi)` | `<T: Numeric>(T, T, T) -> T` | Yes | Clamps `x` to `[lo, hi]` |
| `fma(a, b, c)` | `(f32, f32, f32) -> f32` (or `f64`) | Yes | Requires AVX2 target (`E0413` otherwise) |
| `bitcast<T>(x)` | same-size scalar bit reinterpret | Yes | E.g. `bitcast<u32>(1.0f32)` |
| `copy(&dst, src)` | explicit overlap-safe in-place copy (`Move`) | Yes | Bypasses `E0404`/`E0405` intentionally |
| `null_ptr()` | `-> Ptr<T>` or `MutPtr<T>` | Yes | Typed `nil` raw pointer |
| `span_from_raw(p, n)` | `(Ptr<T>\|MutPtr<T>, i32) -> Span<T>` | Yes | Requires `unsafe` (`E0437`) |
| `enable_ftz_daz()` | `() -> void` | Yes | Sets x86_64 MXCSR `$8040` (no-op on non-x86_64) |
| `Arena(buf)` / `.alloc<T>(n)` / `.reset()` / `.remaining()` / `.claim()` | scratch bump allocator | Yes | 16B aligned; `rt_trap` on overflow; `claim()` transfers thread ownership (guard-checked) |
| `thread_id()` | `() -> u64` | Yes | TLS-anchor address identifying the calling thread |
| `rt_trap()` | `() -> void` | Yes | Immediate `Halt(1)` (used by guard checks) |
| `arr.span()` / `da.span()` / `b"..."` | `-> Span<T>` / `Span<u8>` | Yes | Non-owning view / static ROM bytes |
| `print(...)` / `println(...)` | `String`, `bool`, numeric args (`Io`) | **No** | Emits `Write` / `WriteLn` (`E0301` in `@realtime`) |
| `s.len` / `s.is_empty` / `s.bytes()` / `s.c_str()` | `String` props & bridges | **No** | UTF-8 byte len / `Span<u8>` / `Ptr<u8>` |
| `da.push(v)` / `.resize(n)` / `.clear()` / `.clone()` | `@cold` `[T]` methods (`Alloc`) | **No** | `E0301` in `@realtime` |

### Standard Library Modules (`/lib/`, auto-imported without `-I`)
- **`import str;`** (`@cold`): `ParseError`, `trim`, `to_upper`, `to_lower`, `contains`, `starts_with`, `ends_with`, `replace`, `split(s, sep, &out)`, `parse_i32`, `parse_f32`.
- **`import fixed_str;`** (`@realtime`): `FixedStr64` (64B stack), `fixed_str64_empty()`, `.clear()`, `.push_byte(b)`, `.push_bytes(Span<u8>)`, `.equals(Span<u8>)`.
- **`import math;`** (`@realtime`, 0 external deps): `PI_F32`/`TAU_F32`/`HALF_PI_F32`/`LN2_F32`/`LN10_F32`/`PI_F64`/`TAU_F64`, `abs_*`, `sqrt_*`, `floor_*`, `ceil_*`, `round_*`, `trunc_*`, `sin_*`, `cos_*`, `tan_f32`, `atan_f32`, `atan2_f32`, `exp_*`, `ln_*`, `log10_f32`, `pow_*`, `tanh_f32`, `lerp_*`, `smoothstep_f32`, `db_to_linear_f32`, `linear_to_db_f32`, `midi_to_hz_f32`, `fast_tanh_f32`, `fast_sin_f32`.
- **`import sync;`** (`@realtime`): `atomic_load_i32`, `atomic_store_i32`, `atomic_add_i32`, `atomic_cas_i32`, SPSC `RingBufferF32`.
- **`import rand;`** (`@realtime`): xorshift64* `RngState` (`rng_seed`, `next_u64`, `next_f32`, `range_i32`).
- **`import time;`**: `monotonic_ms()`, `monotonic_us()` (`@realtime`), `sleep_ms(ms)` (`@cold`) via `@pas_uses`.
- **`import fixed_map;`**: 64-slot `FixedMapI32F32` (`fixed_map_init`, `@cold` `set`/`freeze`, `@realtime` O(1) `get_or`/`has`).

---

## 10. Multi-Unit, CLI, & FPC Backend Invariants

- **Multi-unit**: File stem MUST match `module <name>;` (`E0443`). Search order: entry dir → `-I` dirs → resolved `lib/`. Only `@pub` items are visible across units (`E0442`). Cyclic imports → `E0440`. Non-root `main` → `E0441`. Global `@pub` mangled collision → `E0444`.
- **CLI (`pawift.toml`)**: `init`, `build [--debug|--release|--emit-pas|-I|-o|-v]`, `run [-- args...]`, `check`, `test`, `fmt [--check]`, `clean [--all]`, `install [--prefix <dir>] [--no-symlink]`, `version`.
- **Path priority**: (1) `$PAWIFT_HOME/{runtime,lib}` → (2) `<canonicalized current_exe>/../{runtime,lib}` → (3) `CARGO_MANIFEST_DIR/{runtime,lib}`.
- **FPC invariants (verified on 3.2.2 and 3.2.4-rc2, x86_64-linux; x86_64-macos Intel supported)**: No `{$modeswitch pointermath}`/`scopedenums` (use `{$POINTERMATH ON}` only when needed); hoist `[T; N]` to `TA<N><elem>`; emit `Default(T)` for exhaustive `case` tails & deferred `let`; share primitive `TSpan_*`/`TDynArr_*`/`P*` types in `runtime/s2p_rt.pas`. The CLI passes `-CfSSE42` only on x86_64 hosts.

---

## 11. Diagnostic Codes (Synchronized with `src/`)

| Code | Meaning |
| :--- | :--- |
| `E0101` / `E0103` | Parse error (unexpected token) / missing `;` |
| `E0107`–`E0110` | Dangling attribute / invalid pattern / expected type / >100 parse errors |
| `E0201`–`E0204` | Invalid char / invalid numeric literal / unterminated string or comment / integer literal out of range |
| `E0301` | `@realtime` effect violation (`Alloc`, `StringOp`, `Exception`, `Io`, non-`@realtime` call / `dyn I` / `func` ptr / `defer`) |
| `E0401` | Undefined identifier, type, method, field, or enum case |
| `E0403` | Type mismatch, arity mismatch, integer `/`, invalid `@align` or format spec, int overflow |
| `E0404` / `E0405` | Implicit copy `> 64B` or `[T]` aliasing (assign/return vs by-value arg) |
| `E0407` | Missing `return` on non-void function path |
| `E0409` | Non-exhaustive `match` (`enum`, `Optional`, `Result`, or missing `_`) |
| `E0411` | Assignment to immutable `let`, `const`, loop counter, read-only `Span<T>`, or deferred `let` re-assignment |
| `E0413` | `fma` requires AVX2 target |
| `E0414` | Struct field default initializer not allowed |
| `E0415` | Case-insensitive symbol collision in same scope (FPC compatibility) |
| `E0416` | Missing type annotation (unsuffixed literal `let x = 1.0;`, deferred `let`, empty array literal `[]`) |
| `E0417` | Interface conformance error (missing/mismatched method, non-struct `dyn` cast) |
| `E0418` | Escape of `Span<T>`, `dyn I`, or a `String.c_str()`-derived pointer into struct field, return type/value, or array element |
| `E0445` | Mutating a span/pointer's backing store (`[T].push/resize/clear`, `String` reassign, `Arena.reset()`, or `&` `inout` pass) while the derived `Span`/`c_str` pointer is still live (until its last use; loop-carried uses included); also a call whose callee transitively mutates a global backing store while the caller's borrow of that global is live |
| `E0446` | Aliased arguments in one call: same/overlapping location passed to two `inout` params, as `const` + `inout`, or as mutating-method receiver + `inout` arg (field-path comparison; index = wildcard) |
| `E0447` | `dyn I` variable outlives its backing value: the block scope declaring the `&x as dyn I` backing store ended while an outer-scope `dyn` local still references it |
| `E0448` | Mutating a `match` scrutinee (assign, mutating-method receiver, or `&` pass) while a zero-copy `let` binding of it is still live in the arm |
| `E0449` | One expression contains two or more independent effectful calls; evaluation order is unspecified, so sequence them in separate statements |
| `E0450` | `@pas` contract violation: forbidden token in an `@realtime` `@pas` block, unknown `@pas_effect` name, or `@pas_effect` declaring realtime-forbidden effects on an `@realtime` function |
| `W0451` | Assignment to a global variable inside an `@realtime` function (warning only; mutation is not effect-tracked) |
| `E0452` | Const-generic misuse: non-positive/non-literal const argument, missing const arguments, type parameter on a struct, generic parameters on a const-generic struct's method, interface conformance on a const-generic struct, or explicit-argument kind mismatch |
| `E0419` | Generic constraint violation |
| `E0420` | Ambiguous overload resolution |
| `E0421` / `E0422` | Duplicate declaration / redefinition of built-in name |
| `E0423` | Invalid `as` cast or `bitcast` type/size mismatch |
| `E0424` | Duplicate function/method signature |
| `E0425` | Variable used before initialization (including incomplete deferred `let`) |
| `E0427` | Mutating method/operation on immutable receiver (`let` struct, `Ptr<T>.write`, `Arena`, `[T]`) |
| `E0428` | Mutating struct field inside non-`mutating` method |
| `E0429` | Invalid `&` usage (missing `&` on `inout`/`copy`/`as dyn`, or `&` on non-mutable/rvalue) |
| `E0432` | Empty struct not allowed |
| `E0433`–`E0435` | `@extern`/`@export` missing or invalid `@effect(...)` / generic `@export` / body mismatch |
| `E0436` | Capturing outer variable inside `fn(...)` |
| `E0437` | `Ptr`/`MutPtr` `read`/`write`/`add` or `span_from_raw` outside `unsafe` |
| `E0440`–`E0444` | Multi-unit: cycle (`E0440`), non-root `main` (`E0441`), private access (`E0442`), missing import / stem mismatch (`E0443`), global `@pub` collision (`E0444`) |
| `W0430` / `W0431` | Discarding non-void return value / unreachable `match` arm |

---

## 12. Swift vs Pawift Differences (Anti-Hallucination Table)

| Feature | Swift | Pawift (v0.1.0) |
| :--- | :--- | :--- |
| Semicolons | Optional | **Required** on all non-block statements/fields (`E0103`) |
| Field access in methods | `self.x` or `x` | **`x` only** (`self.` is a parse error `E0101`) |
| Method-to-method call | `self.helper()` or `helper()` | Call free helper `helper(&field)` (no `self.method()`) |
| Integer division | `10 / 3` | **`idiv(10, 3)`** (`/` is float-only, `E0403`) |
| Numeric literals | No suffixes (`0.5 as Float`) | `0.5f32`, `0.5f64`, or contextual type (`let x = 0.5;` → `E0416`) |
| `var` type annotation | Optional (`var x = 1`) | **Always required** (`var x: i32 = 1;`) |
| `match` / `if` | Expressions allowed | **Statements only** (use deferred `let x: T;`) |
| Closures | Capturing closures | **Pure 8B `fn(...)` only** (capture → `E0436`) |
| Tuples / `?.` / default args | Supported | **Removed (L13)** |
| Case sensitivity | Case-sensitive | Same-scope ASCII case collision is **`E0415`** |
| `String` interpolation format | Custom `String(format:)` | Built-in `\(x:.2f)`, `\(n:04d)`, `\(n:x)`, `\(n:X)` |
| `String` indexing | `String.Index` | None; use `s.bytes()` (`Span<u8>`) or `import str;` |
| Large value copies (`> 64B`) | Implicit copy | **Compile error `E0404`/`E0405`** (use `const`, `inout`, `copy(&dst, src)`) |
| Generics int constraint | `BinaryInteger` | `Integer`, `SignedInt`, `UnsignedInt`, `Numeric`, `Float` |

---

## 13. AI Vibe-Coding Checklist & Verified Reference Example

Before emitting Pawift code, ALWAYS verify:
1. **Types & Literals**: Always annotate `var x: T = ...;` and any unsuffixed literal (`let x: f32 = 1.0;`); use `as` for numeric casts and `idiv(a, b)` for integer division.
2. **Semicolons**: `;` on non-block statements/fields/imports/`defer`; NO `;` after `{ ... }` blocks.
3. **Methods & `dyn I`**: Access struct fields directly (`g`, NOT `self.g`). Declare `dyn` params as `p: dyn I` (no `inout`) and pass `&val as dyn I`.
4. **Large Values (`> 64B`) & `[T]`**: Pass via `const` or `inout` (`&x`); copy with `copy(&dst, src)` or `.clone()`. Bind `[...]` literals to a `let`/`var`/`const` before struct constructors.
5. **Realtime & Lifetimes**: Inside `@realtime`, use `Span<T>`, `[T; N]`, `Arena`, `b"..."`, `Result<T, E>`, `T?`, `@realtime func(...)`, `@realtime` interface methods, and Zero-Exception `defer`. Mutating/reallocating `[T]`/`String`, calling `arena.reset()`, or passing the backing store `&` while an existing `Span`/`c_str` view is still live is a compile error (`E0445`) — mutate after the view's last use or inside `defer`. Never alias `inout` arguments.
6. **FFI**: `@extern`/`@export` always require a separate `@effect(...)` attribute.
7. **No Swift Hallucinations**: No tuples, no `?.`, no default params, no `self.x`, no integer `/`, no capturing closures, no `match`/`if` expressions.

### Complete Verified Two-Track Example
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
