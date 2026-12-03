# Value parameters

Types take only types today. Open question 11.3.6 asks whether they should
take numbers too, as in a fixed-length `[Array T N]`. These notes record
the decided shape: **value parameters** of kind `usize` or `bool`, declared
`(N : usize)` beside type parameters, with a very closed set of built-in
arithmetic and two built-in range bounds. Nearly everything past that is
open (§4).

The type that motivates this, `[Array T N]`, is used in examples but is not
designed here (§4.8).

A plain number, such as 7.5.7.4, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 The model, as decided
- §2 Decisions and their reasoning
- §3 What changes in the spec
- §4 Open questions, most consequential first
- §5 Constraints on value parameters

## Decisions

Settled on 2026-12-01. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Declaration (§2.1) | A forall list or type header may declare `(N : usize)` or `(B : bool)` beside its type parameters. |
| Kinds (§2.2) | `usize` and `bool` are the built-in kinds. |
| Arithmetic (§2.3) | `+`, `min` and `max`, plus `-` and `dec` (§2.5). Nothing else. |
| No nesting (§2.3) | An expression is one operator over literals and value parameters. `(+ (+ N M) L)` is an error. |
| Bounds (§2.4) | `[Lt N M]` (N < M) and `[Le N M]` (N ≤ M) are built in. A program writes no impls of them. |
| No equality bound (§2.6) | There is none. Two values that must be equal are one parameter. |
| No Gt or Ge (§2.7) | There are none. Swap the arguments of Lt or Le. |
| Overflow (§2.8) | A result outside its kind's range is a compile error. |
| Underflow hint (§2.8) | An underflow error from `-` or `dec` suggests the Lt or Le bound that rules it out. |
| - and dec in generic code (§4.1a) | An error unless a bound in scope proves `[Le M N]` or `[Lt 0 N]`. A type header has no bounds, so its fields may not use `-` or `dec`. |
| + in generic code (§4.1b) | Needs no bound. An overflow is a compile error at the call that makes the numbers concrete, the one exception to 7.3.6. |
| Comparing expressions (§4.3d) | Equal when normal forms match: sorted operands of `+`, `min`, `max`; literals folded; `(+ N 0)`, `(min N N)`, `(max N N)` to N; `(dec N)` to `(- N 1)`. Bounds play no part. |
| Expression positions (§4.3a) | Types in signatures and fields, and type arguments. Never in impl headers or bounds. |
| Reasoning from bounds (§4.2a) | Difference constraints between atoms, an interval per parameter, and a fixed rule per operator for obligations over expressions. Nothing else is proved. |
| Size in lookup (§4.4d) | A literal or a value parameter counts 1. Expressions need no size. |
| Values from parameters (§4.5a) | `(value_of [N])` gives a value parameter's value, typed by its kind. A bare `N` is never a value. |

---

## 1. The model, as decided

A **value parameter** is a parameter whose argument is a value, not a
type. Its **kind** is the type of that value: `usize` or `bool`. It is
declared in a forall list (7.3) or a type header (7.2), beside type
parameters, with its kind written out.

```
(struct [Ring T (N : usize)] |items : [Array T N] start : usize|)
{fn [forall T (N : usize)] |xs : [Array T N] -> T| ...}
```

- A value argument is a literal of the parameter's kind, a value parameter
  in scope, or one **expression**: a built-in operator applied to literals
  and value parameters.

  ```
  [Array u8 16]          ; a literal
  [Array T N]            ; a parameter in scope
  [Array T (+ N M)]      ; one expression
  [Array T (max N 4)]    ; one expression, with a literal operand
  [Array T (+ (+ N M) L)]  ; error: expressions do not nest
  ```

- The operators are `+`, `min`, `max`, `-` and `dec`. `(dec N)` is N minus
  one.
- `[Lt N M]` holds when N < M, and `[Le N M]` when N ≤ M. They are written
  in a forall list's bounds like any bound (7.5.4).

  ```
  {fn append [forall T (N : usize) (M : usize)]
      |start : [Array T N] end : [Array T M] -> [Array T (+ N M)]| ...}
  {fn rest [forall T (N : usize) with [Lt 0 N]]
      |xs : [Array T N] -> [Array T (dec N)]| ...}
  {fn zip [forall A B (N : usize)]
      |xs : [Array A N] ys : [Array B N] -> [Array [Pair A B] N]| ...}
      ; one N: the lengths are equal
  ```

- A result outside the kind's range is a compile error. An underflow from
  `-` or `dec` names the bound that would prevent it.

  ```
  [Array u8 (- 2 5)]     ; error: (- 2 5) underflows
  (rest [u8] empty)      ; with empty : [Array u8 0]
      ; error: [Lt 0 0] does not hold
  ```

- A body reads a value parameter with `(value_of [N])`, a `usize` or a
  `bool` by N's kind. N itself is never a value (§4.5a).

  ```
  {fn len [forall T (N : usize)] |xs : [Array T N] -> usize| (value_of [N])}
  ```

---

## 2. Decisions and their reasoning

### 2.1 Value parameters are declared with their kind

- [x] A value parameter is declared as `(N : usize)` or `(B : bool)` in a
  forall list or a type header. A bare name is always a type parameter.
  - Why: the kind is written even where only one kind could fit, so adding
    kinds later (§4.7) changes no existing program.
  - Why not infer the kind from use: a parameter's meaning would then
    depend on its body, and a reader of the header could not tell a type
    from a number.
  - Cost accepted: `( )` now appear inside `[ ]`. 2.4.1.1 needs an
    exception (§3).

### 2.2 The built-in kinds are usize and bool

- [x] `usize` and `bool` are the kinds available by default.
  - Why usize: it is the type for sizes, counts and offsets (3.1.9), which
    is what a length in a type is. It matches indices if they move to usize
    (11.3.7), so an array's length and its indices share a type. One
    numeric kind means a literal in a type needs no suffix.
  - Why bool: a flag in a type, such as whether a buffer may grow, needs
    no number.
  - Cost accepted: no negative values, so no `[Fixed i32 -3]`-style
    exponents.
  - Rejected: every integer type as a kind (each needs its own literal and
    overflow rules, and nothing needs them yet); usize alone (bool flags
    would be encoded as 0 and 1).

### 2.3 Arithmetic is a closed set of single-level expressions

- [x] The operators are `+`, `min` and `max`, and `-` and `dec` under the
  conditions of §2.5. A program cannot add operators.
- [x] An expression is one operator over operands that are literals or
  value parameters. An operand may not itself be an expression.
  - Why closed: every operator is a law the compiler must reason with,
    when it unifies types and when it checks bounds. `+`, `min` and `max`
    are commutative and never decrease when an operand grows, so bounds
    carry through them simply.
  - Why no nesting: every type-level number is one step from parameters a
    reader can see. Equality of two expressions stays close to syntax
    (§4.3d), while nested terms need algebra such as associativity and
    how `min` distributes over `+`.
  - Why not relations only, such as a `[Sum N M K]` bound: `append` would
    need a third parameter that callers give, and every generic caller
    would carry the bound up.
  - Cost accepted: some sizes cannot be written in one step, such as
    `N + M + L`. They need an extra parameter, or a variadic `+` (§4.3c).
  - Rejected: unrestricted arithmetic (unification turns into equation
    solving, and impl lookup can loop at a constant size: 7.5.7.4).

### 2.4 The range bounds are Lt and Le

- [x] `[Lt N M]` holds when N < M, and `[Le N M]` when N ≤ M. They are
  built in. They are written like trait bounds, but a program cannot write
  impls of them: the compiler decides them.
  - Why: they say what an operation needs, such as `[Lt 0 N]` for an
    array that has a first element, or `[Le M N]` for `(- N M)` (§2.5).
  - Why built in: an impl for every pair of numbers cannot be written,
    and a program impl could claim that 5 < 3.
  - Cost accepted: `Lt` and `Le` become top-level names that no program
    may reuse (7.5.1.7).

### 2.5 - and dec are usable because of the bounds

- [x] `(- N M)` and `(dec N)` are in the operator set. They are the only
  operators that can underflow, and the bounds of §2.4 are how a program
  rules that out.
  - Why: removing an element, or taking a prefix, needs a length that
    shrinks. Without bounds those operations could not be made safe.
  - Cost accepted: generic code may use them only where a bound in scope
    proves them safe, so a type header's fields may not use them (§4.1a).

### 2.6 There is no equality bound

- [x] No `[Eq N M]` or `[Same N M]` bound exists. Two values that must be
  equal are written as one parameter, as in `zip` (§1).
  - Why: a bound of N = M says nothing that one name does not say better.
    Equality with a literal is the literal itself.
  - Why not keep it for convenience: there would be two ways to write the
    same signature. `Eq` is also taken by the comparison traits (8.3.5).
  - Cost accepted: equality between two expressions, such as
    `(+ A B) = (+ C D)`, cannot be stated. It only matters if bounds take
    expressions (§4.3a). `[Le N M] [Le M N]` also states equality
    indirectly (§4.2c).

### 2.7 There is no Gt or Ge

- [x] `[Gt N M]` is written `[Lt M N]`, and `[Ge N M]` is `[Le M N]`.
  - Why: two names cover all four comparisons. As with the missing
    equality bound, one meaning gets one spelling.
  - Cost accepted: a reader turns some bounds around in their head.

### 2.8 Overflow and underflow are compile errors

- [x] An expression whose result does not fit its kind is a compile
  error.
  - Why: at run time an integer overflow panics (8.2.8). In a type, every
    value is known at compile time, so the same failure is an error.
- [x] An underflow error from `-` or `dec` suggests the bound that rules
  it out: `[Le M N]` for `(- N M)`, and `[Lt 0 N]` for `(dec N)`.
  - Why: the bound is the fix. It moves the error to every call that
    passes too small a value, where the caller can see it.

---

## 3. What changes in the spec

These edits apply once the open questions they depend on are settled.

- 11.3.6 "Should types take numbers as well as types..." closes in part:
  value parameters of kind usize and bool, with the arithmetic and bounds
  of §1. The open parts move to 11.3 as the questions of §4.
- 7.1 gains a rule: a forall list or type header may declare a value
  parameter as `(N : usize)` or `(B : bool)`. 7.1.2 to 7.1.4 apply to its
  name (§2.1, §4.5b).
- 2.4.1.1 "[ ] never wrap an expression" gains an exception: a value
  argument, which is a literal, a value parameter or one expression
  (§2.3, §4.5c).
- 7.4.3 "Each [ ] holds exactly one type" becomes "Each [ ] holds exactly
  one type or one value argument" (§4.5c).
- 7.5.4 gains the built-in bounds Lt and Le, which no program implements
  (§2.4). 7.5.4.2 "Every bound must name at least one type parameter"
  becomes "...at least one type or value parameter".
- 7.5.1.7 and 4.1.7 gain Lt and Le as reserved top-level names (§2.4).
- 7.2.5 and 7.3.8 gain the edges for value parameters inside expressions
  (§4.4e).
- 7.5.7.2 gains the size of a value literal and a value parameter, 1
  (§4.4d).
- 7.3.6 gains one exception: an overflow of `+` over value parameters is
  reported at the call that makes the numbers concrete (§4.1b).
- 7.5.4 gains the rules by which bounds on value parameters are derived
  and proved (§4.2a).
- 7.5.3 and 7.5.4 gain a rule: an impl header or a bound holds no
  expression, only literals and value parameters (§4.3a).
- 3.1.10 extends to value arguments: the width a usize kind is checked at
  (§4.1c).
- Section 8 gains `value_of`, a built-in function (8.1.1) that takes one
  value argument and returns its value, typed by its kind. Its typing is
  special, like list's (8.1.4), and it becomes a built-in name (4.1.7)
  (§4.5a).

---

## 4. Open questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 Where an overflow or underflow is caught

A generic body is checked once, before any call (7.3.6). An expression
over abstract parameters may fail only for some arguments.

- [x] **a. - and dec in generic code.** In a generic signature or body,
  `(- N M)` is an error unless the bounds in scope prove `[Le M N]`, and
  `(dec N)` unless they prove `[Lt 0 N]`. The hint of §2.8 appears there.

  ```
  {fn rest [forall T (N : usize)] |xs : [Array T N] -> [Array T (dec N)]| ...}
      ; error: (dec N) may underflow; add [Lt 0 N]
  (struct [Shorter T (N : usize)] |xs : [Array T (dec N)]|)
      ; error: a type header has no bounds, so (dec N) cannot be proved
  ```

  - Why: it keeps 7.3.6 and §5.2. A fault in the callee is reported in
    the callee, and the signature says what a caller must give.
  - Cost accepted: a type header has no bounds (7.2.6, 7.5.4.3), so a
    field may use only `+`, `min` and `max`. A struct that needs a shorter
    length takes it as its own parameter.
  - Rejected: checking at each call (it breaks 7.3.6, and Lt and Le would
    lose their purpose); implied bounds from a type header's fields (a
    requirement that no signature shows).
  - Later: type headers may get bounds one day. A header such as
    `[Shorter T (N : usize) with [Lt 0 N]]` would then let a field use
    `(dec N)`. That would add to this rule without breaking code written
    under it.
- [x] **b. + in generic code.** Generic code may use `+` with no bound.
  When a call makes the numbers concrete and a sum does not fit its kind,
  it is a compile error at that call, with a trace through the generic
  calls. This is the one exception to 7.3.6.

  ```
  {fn append [forall T (N : usize) (M : usize)]
      |a : [Array T N] b : [Array T M] -> [Array T (+ N M)]| ...}  ; ok
  (append big big)   ; with big : [Array u8 4294967295]
      ; error: (+ N M) overflows at N = M = 4294967295, in append
  ```

  - Why: the difference between `+` and `-` comes from the type, not
    from the operations. An unsigned integer starts at zero and goes up
    to a high number. Zero is close to every real value, so going down is
    the risky direction. The top is far from every real value, so going up
    is not. By contrast, an i32 starts at zero with room in both
    directions, so neither direction would be riskier.
  - Cost accepted: an error can land in a caller's code for an
    expression in the callee (§5.2).
  - Rejected: proving `+` like `-` (every generic `+` would need arbitrary
    caps such as `[Le N 1000000]`, spreading to every caller); a default
    cap on each parameter (a hidden limit that `[Array u8 100000]` would
    hit).
- [ ] **c. The width.** Does a usize kind overflow at 32 bits on every
  target, as usize literals are checked (3.1.10)? Or at the target's
  width? Likely 32 bits, so that a type means the same on every target.

### 4.2 What the compiler derives from bounds

- [x] **a. Reasoning.** The compiler derives facts from the bounds in
  scope by a fixed, listed set of rules, and rejects what they do not
  prove:
  - Bounds between atoms are difference constraints (`x + c ≤ y`). Lt
    gives Le, transitivity holds, and literal facts follow, by paths in a
    graph.
  - Each value parameter has an interval, from its kind's range and the
    literal bounds on it.
  - An obligation over an expression is broken down by a rule for each
    operator. `(+ N c)` and `(dec N)` are N with an offset. `(+ N M)` is
    at least N and at least M, and its interval is the sum of theirs.
    `(min N M)` is at most N and at most M, and at least c when both are.
    `max` is the reverse. `(- N M)` is at most N.

  ```
  with [Lt 1 N]             ; proves [Lt 0 N], [Le 2 N], [Lt 0 (dec N)]
  with [Lt 0 N]             ; proves [Lt 0 (+ N M)], [Le N (+ N M)]
  with [Le M N]             ; proves (- N M) safe, [Le (- N M) N]
  with [Le N 32] [Le M 32]  ; proves [Le (+ N M) 64], by intervals
  ```

  - Why: decidable and cheap (§5.4), and the spec can list every rule, so
    a reader can predict what is proved. It covers what §4.1a and §4.3a
    need: proving `-` and `dec` safe, obligations from calls, and disjoint
    ranges (§4.4c).
  - Cost accepted: incomplete by design. A true fact outside the rules is
    not proved, and the rule list is spec text to maintain.
  - Rejected: atoms only (`(first (append xs ys))` would fail
    generically); a full linear-arithmetic procedure (a theorem prover,
    which §5.4 rules out).
- [ ] **b. Contradictions.** Are unsatisfiable bounds, such as
  `[Lt N N]`, an error at the declaration, or a warning like lint
  uninhabited (3.7.6)?
- [ ] **c. Equality through Le.** Does `[Le N M] [Le M N]` warn, saying
  to use one parameter (§2.6)?

### 4.3 Where expressions may appear, and how they compare

- [x] **a. Positions.** Expressions appear in types in signatures and
  fields, and in type arguments. They may not appear in impl headers
  (7.5.3) or in bounds. Those hold only literals and value parameters.

  ```
  {fn f [forall T (N : usize) (M : usize) with [Lt 0 N]]
      |xs : [Array T N] ys : [Array T M] -> T| (first (append xs ys))}
      ; ok: [Lt 0 (+ N M)] follows from [Lt 0 N] (§4.2a)
  {fn g [forall (N : usize) (M : usize) with [Le (+ N M) 64]] ...}
      ; error: a bound holds no expression
  ```

  - Why: lookup, the overlap check and the size rule (7.5.7.2) then see
    only literals and parameters, as §5.1 and §5.4 assume. Either position
    can be opened later without breaking a program.
  - Cost accepted: a function cannot state a limit on a sum it builds. It
    bounds each part or takes the sum as its own parameter. A callee's
    bounds still become obligations over expressions at a call, such as
    `[Lt 0 (+ N M)]`, so §4.2a needs some facts about expressions.
  - Rejected: expressions in bounds (reasoning between expressions is
    linear arithmetic, not cycle detection); expressions in impl headers
    too (lookup would have to solve `(+ N 1)` against 5).
- [ ] **b. "One expression".** May a type hold several expressions as
  separate arguments, as in `[Matrix T (dec N) (dec M)]`? The decision is
  read here as "each value argument is at most one expression".
- [ ] **c. Arity.** Are `+`, `min` and `max` binary, or variadic? Without
  nesting, `(+ N M L)` is the only way to add three parameters in one
  step.
- [x] **d. Comparing expressions in generic code.** Two value arguments
  are equal when their normal forms are identical. The normal form sorts
  the operands of `+`, `min` and `max`, folds an expression of literals
  to a literal, turns `(+ N 0)`, `(min N N)` and `(max N N)` into N, and
  turns `(dec N)` into `(- N 1)`. Bounds play no part.

  ```
  [Array T (+ N M)]  =  [Array T (+ M N)]   ; ok
  [Array T (+ 2 3)]  =  [Array T 5]         ; ok
  [Array T (dec N)]  =  [Array T (- N 1)]   ; ok
  with [Le M N]: [Array T (max N M)] vs [Array T N]  ; error: different types
  ```

  - Why: cheap and decidable without nesting, and context-free: a type
    means the same in every scope. It gives the commutativity §2.3 chose
    `+`, `min` and `max` for.
  - Why bounds play no part: a written `(max N M)` with a known
    `[Le M N]` is poorly written code. It should be written N.
  - Rejected: simplifying by bounds (type equality would depend on scope);
    purely syntactic comparison (argument order would leak into APIs).
- [ ] **e. dec.** `(dec N)` is `(- N 1)`, which is already one
  expression. Does dec earn its place?

### 4.4 Traits and coherence

- [ ] **a. Trait parameters.** May a trait take a value parameter in its
  header, as in `[HasLen T (N : usize)]`? Traits have no associated
  constants (7.5.1.3), so this would be the only way for a trait to tie a
  number to a type.
  - If yes, `given` (7.5.1.10) treats a value parameter like a type
    parameter: it may be an input or an output, under the same coverage,
    overlap and lookup rules (7.5.3.10, 7.5.6.3, 7.5.7.6). So
    `[HasLen T (N : usize)] given T` settles N from T, and callers never
    write it.

    ```
    (trait [HasLen T (N : usize)] given T
        items : [T -> [Array u8 N]])
    (impl [HasLen Header 16] ...)
    {fn [forall T (N : usize) with [HasLen T N]] |t : T -> usize| (value_of [N])}
        ; N settled by lookup from T
    ```

- [ ] **b. Orphan rule.** Is a bare value parameter uncovered in an impl
  header, like a bare type parameter (7.5.6.1)? Likely yes.
- [ ] **c. Overlap by range.** Do `[forall T (N : usize) with [Lt N 8]]`
  and `[forall T (N : usize) with [Le 8 N]]` on the same header count as
  disjoint (7.5.6.3)? That needs the reasoning of §4.2a. No impl can be
  added to make them overlap, so 7.5.8 never warns for these bounds.
- [x] **d. Size in lookup.** A literal or a parameter counts 1 (7.5.7.2).
  An expression needs no size: it never appears in an impl header or a
  bound (§4.3a).
- [ ] **e. Recursion graph.** Does a parameter inside an expression add an
  expanding edge (7.2.5, 7.3.8), for every operator? Likely yes. A
  shrinking call such as `f [(dec N)]` is then rejected too. It would
  fail anyway: the call in the branch for 0 still counts (7.3.8), and
  `(dec 0)` underflows.

### 4.5 Values and syntax

- [x] **a. Values from parameters.** A body gets the value of a value
  parameter through the built-in `value_of`. `(value_of [N])` is a `usize`
  when N is of kind usize, and a `bool` when N is of kind bool. Its
  argument is a value argument (§4.5c), so it may also be a literal or one
  expression, and an expression is computed at compile time. A bare `N` is
  never a value.

  ```
  {fn len [forall T (N : usize)] |xs : [Array T N] -> usize| (value_of [N])}
  (value_of [(+ N M)])     ; computed at compile time; overflow as in §4.1
  (if (value_of [B]) x y)  ; B : bool; both branches are checked
  value_of [N]             ; not called: a function value, [-> usize]
  (value_of [T])           ; error: T is a type, not a value parameter
  (+ N 1_usize)            ; error: N is not a value; write (value_of [N])
  ```

  - Why: this is how the spec already turns a type argument into a value,
    as `zero [T]`, `parse [T]` and the casts do (7.4.8, 8.6.1). A value
    parameter then appears only inside `[ ]`, so 2.4.1.1 needs no
    exception for value positions. An expression inside `value_of` is
    computed at compile time, so its overflow is a compile error, as it is
    everywhere else a value argument is computed (§2.8).
  - Why not `N` directly, as in Rust and C++: N would appear in both `[ ]`
    and `( )`. `(+ N M)` in a body would be runtime arithmetic that panics
    on overflow (8.2.8), while the same expression in a type is a compile
    error. It would also force §4.5b, since a PascalCase value breaks
    1.4.2.
  - Cost accepted: `(value_of [N])` is longer than `N`. A body that uses it
    often binds it once: `(let n = (value_of [N]))`. The type of
    `value_of` cannot be written in the language, since it would need a
    forall over kinds, so its typing is special, as list's is (8.1.4). It
    is still a function (8.1.1): it has no side effects, and once its
    argument is given it can be passed.
  - Rejected: a bare `N` as a value, in PascalCase or as a
    SCREAMING_SNAKE_CASE constant (1.4.3) (the reasons above); per-type
    accessors such as `len` alone (each needs a value of the type, and none
    can give an expression; `len` is library code over `value_of`); the
    name `value` (it is the field of `Option.Some`, and a local named
    `value` would hide a built-in name, 4.1.8).
  - [ ] **Auto-binding macro.** A macro (11.8.4) may later bind each value
    parameter for a body, so that a local such as `n` stands for
    `(value_of [N])`, to remove the verbosity. Whether it comes, and how it
    names the binding, is not decided.
- [ ] **b. Naming.** Are value parameters PascalCase like type parameters,
  SCREAMING_SNAKE_CASE like constants (1.4.3), or something else? N is
  never used as a value (§4.5a), so 1.4.2 does not apply to it.
- [ ] **c. Value arguments at a call.** Are they written `[4]`, `[true]`
  and `[(+ N M)]`? Is a suffix such as `4_usize` allowed in a type?
- [ ] **d. Settling.** An argument of type `[Array i32 3]` settles N as 3
  (7.4.7). Can an argument settle N through an expression, as 4 against
  `(+ N 1)`? Likely never: that is solving, not matching.

### 4.6 bool parameters

- [ ] **a. Operators.** Which operators apply to bool? `min` and `max`
  act as and and or. Is there a not?
- [ ] **b. Bounds.** Do Lt and Le apply to bool, with false < true?
- [ ] **c. Use.** Which built-in or library type needs a bool parameter
  first?

### 4.7 More kinds

- [ ] Are other kinds possible: other integer types, char, a program's own
  enums? "By default" suggests the set may grow. Can a program declare a
  kind?

### 4.8 What uses value parameters

- [ ] **a. Arrays.** `[Array T N]` is an inline, fixed-size container. It
  is not indirection (3.7.4), so `[Array [Tree T] 2]` inside Tree is an
  error. What are its constructors, its indexing and its canonical text?
  Can `arr.3` be checked against N at compile time instead of panicking
  (3.4.2.2)?
- [ ] **b. Integers of any width.** Are `[u N]` and `[i N]` wanted? Widen
  between them needs `[Lt N M]` (8.6.2). Would `u8` become an alias of
  `[u 8]` (4.8)?
- [ ] **c. Indices.** Do list indices move to usize alongside this
  (11.3.7)?

### 4.9 Terms

- [ ] Are "value parameter" and "kind" the right terms? Both are working
  names.

---

## 5. Constraints on value parameters

Most of the system is still to be designed. Whatever it becomes, it must
be:

1. **Terminating in lookup**, or `tsc` can hang on an impl search.
   - No goal in a lookup may grow past the starting goal (7.5.7.4).
     Impl headers and bounds hold no expressions (§4.3a), so lookup sees
     only literals and parameters.
2. **Checked once per generic body** (7.3.6), or an error appears in a
   caller's code for a fault in the callee's.
   - The one exception is `+` overflow, caught at the call that makes
     the numbers concrete (§4.1b).
3. **The same on every target**, or a program compiles on one target and
   not another (3.1.10).
4. **Decidable and cheap to unify**, or type checking needs a theorem
   prover.
   - Expressions do not nest (§2.3), bounds stay between atoms (§4.3a),
     and what is derived from them follows a fixed list of rules (§4.2a).
5. **Coherent one module at a time** (7.5.6), or two modules can write
   the same impl unnoticed.
6. **Finite under monomorphization** (7.3.8), or a program needs
   infinitely many compiled copies.

The parts still open are in §4.1 to §4.9.

---

## Notes

- 2026-12-01, value parameters: considered leaving 11.3.6 speculative,
  relations only (a `[Sum N M K]` bound), unrestricted arithmetic, and a
  closed set of single-level expressions. Chose the closed set: `append`
  can return `[Array T (+ N M)]` without a third parameter, and nothing
  needs algebra over nested terms.
- 2026-12-01, kinds: considered usize only, every integer type, and usize
  with bool. Chose usize and bool by default: usize is the type of sizes
  (3.1.9), and bool covers flags.
- 2026-12-01, operators: considered `+` alone, `+` with `*`, and `+`,
  `min` and `max`. Chose `+`, `min` and `max`, plus `-` and `dec` made
  safe by bounds.
- 2026-12-01, bounds: considered Lt, Le, Gt, Ge and an equality bound.
  Chose Lt and Le: "just use one N" for equality, and swap the arguments
  for Gt and Ge.
- 2026-12-01, overflow: chose a compile error for any result outside the
  kind's range. An underflow error suggests the Lt or Le bound that
  prevents it.
- 2026-12-02, values from parameters: considered a bare `N` as a value, a
  SCREAMING_SNAKE_CASE constant, per-type accessors only, and a built-in
  that takes a type argument. Chose `value_of [N]`: it follows `zero [T]`
  and the casts, keeps value parameters inside `[ ]`, and computes an
  expression at compile time. An auto-binding macro (11.8.4) that shortens
  it may be added later. That is not decided.
- 2026-12-02, - and dec in generic code: considered proving them by bounds
  in the generic code, checking at each call, and implied bounds from type
  headers. Chose proof by bounds: it keeps 7.3.6. Type headers may get
  bounds one day, which would let fields use `-` and `dec`.
- 2026-12-02, expression positions: considered expressions in neither
  bounds nor impl headers, in bounds only, and in both. Chose neither:
  lookup and the overlap check see only atoms, and either can be opened
  later.
- 2026-12-02, reasoning from bounds: considered atoms only, atoms with
  offsets plus a rule per operator, and a full linear-arithmetic
  procedure. Chose atoms with offsets and per-operator rules, with an
  interval per parameter so sums of capped parameters are proved. It is
  decidable, cheap and fully listable.
- 2026-12-02, + in generic code: considered checking at the concrete call,
  proving it like `-`, and a default cap per parameter. Chose the concrete
  call: the difference comes from the unsigned type, which starts at zero,
  so going down is risky and going up is not. An i32, with room both ways,
  would have no such difference.
- 2026-12-02, comparing expressions: considered a normal form without
  bounds, the same with simplification by bounds, and purely syntactic
  comparison. Chose the normal form without bounds: types stay
  context-free, and a `(max N M)` that bounds could simplify is poorly
  written code.
- 2026-12-02, trait parameters (§4.4a): still open, but
  the functional dependencies design (now 7.5.1.10) decided that if
  traits take value parameters, `given` treats them like type parameters,
  so a trait can tie a number to a type without associated constants.
