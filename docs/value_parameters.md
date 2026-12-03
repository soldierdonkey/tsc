# Value parameters

Types take only types today. Open question 11.3.5 asks whether they should
take numbers too, as in a fixed-length `[Array T N]`. These notes record
the decided shape: **value parameters** of kind `usize` or `bool`, declared
`(N : usize)` beside type parameters, with a very closed set of built-in
arithmetic and two built-in range bounds. The questions past that are in
§4, all settled, including gaps a review found on 2026-12-03.

The type that motivates this, `[Array T N]`, is used in examples but is
designed in a separate plan, `docs/arrays.md` (§4.8a).

A plain number, such as 7.5.7.4, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 The model, as decided
- §2 Decisions and their reasoning
- §3 What changes in the spec
- §4 Questions, most consequential first
- §5 Constraints on value parameters

## Decisions

Settled 2026-12-01 to 2026-12-03. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Declaration (§2.1) | A forall list, type header or trait header may declare `(N : usize)` or `(B : bool)` beside its type parameters. |
| Kinds (§2.2) | `usize` and `bool` are the built-in kinds. |
| Arithmetic (§2.3) | On usize: `+`, `min` and `max`, plus `-` (§2.5). On bool: `and`, `or` and `not` (§4.6a). Nothing else. There is no `dec` (§4.3e). |
| No nesting (§2.3) | An expression is one operator over literals and value parameters. `(+ (+ N M) L)` is an error. |
| Bounds (§2.4) | `[Lt N M]` (N < M) and `[Le N M]` (N ≤ M) are built in. A program writes no impls of them. |
| No equality bound (§2.6) | There is none. Two values that must be equal are one parameter. |
| No Gt or Ge (§2.7) | There are none. Swap the arguments of Lt or Le. |
| Overflow (§2.8) | A result outside its kind's range is a compile error. |
| Underflow hint (§2.8) | An underflow error from `-` suggests the Le bound that rules it out. |
| - in generic code (§4.1a) | `(- N M)` is an error unless a bound in scope proves `[Le M N]`. A type header has no bounds, so its fields may not use `-`. |
| + in generic code (§4.1b) | Needs no bound. An overflow is a compile error at the call that makes the numbers concrete, the one exception to 7.3.6. |
| Trait parameters (§4.4a) | A trait header may declare value parameters, as inputs or outputs under given, with the rules type parameters follow. |
| Width (§4.1c) | A usize kind overflows at 32 bits on every target, as usize literals do (3.1.10). |
| Arity (§4.3c) | `+`, `min` and `max` are variadic (two or more operands). `-` is binary. |
| Integers of any width (§4.8b) | Designed in a separate plan, `docs/int_widths.md` (to write). |
| Indices (§4.8c) | Decided in `docs/arrays.md`, beside array indexing (11.3.6). |
| Several expressions (§4.3b) | Each value argument is independently a literal, a parameter or one expression. |
| No dec (§4.3e) | There is no `dec`. Write `(- N 1)`. |
| Recursion graph (§4.4e) | A value parameter inside any expression adds an expanding edge (7.2.5, 7.3.8). |
| Naming (§4.5b) | Value parameters are PascalCase, like type parameters. |
| Value arguments (§4.5c) | Written in `[ ]`: `[4]`, `[true]`, `[(+ N M)]`. A literal there takes no suffix. |
| Parameter order (§4.5e) | Value and type parameters may be mixed in any order. |
| Type aliases (§4.5f) | An alias may declare value parameters. A use whose expansion nests is flattened (§4.3f), or an error if it cannot be (4.8.1). |
| Runtime checks (§4.2f) | Never add a bound. Accepted; arrays' way out is in `docs/arrays.md`. A compile-time branch on a bound, for any bound, is the likely later addition (11.3 item). |
| Nesting from substitution (§4.3f) | Flattened when it fits one expression: the same operator merges, literal offsets combine. Otherwise an error. Written expressions still never nest. |
| Bool operators (§4.6a) | `and`, `or` (variadic) and `not` (unary), on bool only. `min` and `max` are usize only. |
| Bool bounds (§4.6b) | Lt and Le apply only to usize. |
| Bool use (§4.6c) | No built-in type uses a bool parameter yet. The kind is there for libraries. |
| Auto-binding macro (§4.5a) | Left to the macro work (11.8.4, `docs/macro_tokens.md`). |
| Terms (§4.9) | "Value parameter" and "kind". |
| Settling (§4.5d) | By a bare N in an argument's type, or by a functional dependency. Never through an expression. |
| More kinds (§4.7) | None for now. Other kinds are an open question in 11.3. |
| Arrays (§4.8a) | Designed in a separate plan, `docs/arrays.md` (to write). This plan fixes only that `[Array T N]` is inline, not indirection. |
| Comparing expressions (§4.3d) | Equal when normal forms match: sorted operands of `+`, `min`, `max`; literals folded; `(+ N 0)`, `(- N 0)`, `(min N N)`, `(max N N)` to N; `and` and `or` likewise (§4.6a). Bounds play no part. |
| Contradictory bounds (§4.2b) | Bounds that §4.2a proves unsatisfiable are an error at the declaration. |
| Equality through Le (§4.2c) | Bounds that make two parameters equal, or pin one to a literal, are an error that says to use one parameter or the literal. |
| Simplifiable expressions (§4.2d) | A warning that suggests the simpler form, such as N for `(max N M)` under `[Le M N]`. |
| Expression positions (§4.3a) | Types in signatures and fields, and type arguments. Also an impl header's output positions under given. Never in bounds or in an impl header's input positions. |
| Reasoning from bounds (§4.2a) | Difference constraints between atoms, an interval per parameter, and a fixed rule per operator for obligations over expressions. Nothing else is proved. |
| Orphan rule (§4.4b) | A bare value parameter is never uncovered, and a value literal is never local. |
| Overlap by range (§4.4c) | Impls kept apart by Lt and Le bounds that §4.2a proves contradictory are disjoint, with no 7.5.8 warning. |
| Lt and Le as supertraits (§4.4f) | Allowed, over literals and the trait's own value parameters: an exception to 7.5.5.2. Impls prove them; bounds imply them. |
| Intervals (§4.2e) | Standard interval rules for `+`, `min`, `max` and `-`; a literal is a one-point interval; a sum past 2^32 − 1 is capped there. |
| Literal bounds (§4.2g) | A lint prefers Lt for a lower literal limit (`[Lt 0 N]`, not `[Le 1 N]`) and Le for an upper one (`[Le N 7]`, not `[Lt N 8]`). |
| Full normal form (§4.3g) | Repeated operands of `min`, `max`, `and`, `or` merge; literals fold; fixed values such as `(max N 0)` simplify; operands sort literals first, then names alphabetically. |
| Kind mismatch (§4.5g) | An error naming what was expected and found, with a fix hint where one is likely, such as swapped arguments. |
| Operator names (§4.5h) | Fixed syntax inside a value argument, never looked up in scope. |
| Spec placement (§4.10) | A new section 7.6, "value parameters", for the expression rules; the rest in the nearest sections (§3). |
| Size in lookup (§4.4d) | A literal or a value parameter counts 1. Expressions need no size. |
| Values from parameters (§4.5a) | `(value_of [N])` gives a value parameter's value, typed by its kind. A bare `N` is never a value. |

---

## 1. The model, as decided

A **value parameter** is a parameter whose argument is a value, not a
type. Its **kind** is the type of that value: `usize` or `bool`. It is
declared in a forall list (7.3), a type header (7.2) or a trait header
(7.5.1), beside type parameters, with its kind written out.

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
  [Array T (+ N M L)]    ; one expression: + is variadic (§4.3c)
  [Array T (+ (+ N M) L)]  ; error: expressions do not nest
  ```

- The operators are `+`, `min`, `max` and `-` on usize, and `and`, `or`
  and `not` on bool (§4.6a).
- `[Lt N M]` holds when N < M, and `[Le N M]` when N ≤ M. They are written
  in a forall list's bounds like any bound (7.5.4).

  ```
  {fn append [forall T (N : usize) (M : usize)]
      |start : [Array T N] end : [Array T M] -> [Array T (+ N M)]| ...}
  {fn rest [forall T (N : usize) with [Lt 0 N]]
      |xs : [Array T N] -> [Array T (- N 1)]| ...}
  {fn zip [forall A B (N : usize)]
      |xs : [Array A N] ys : [Array B N] -> [Array [Pair A B] N]| ...}
      ; one N: the lengths are equal
  ```

- A result outside the kind's range is a compile error. An underflow from
  `-` names the bound that would prevent it.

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
  forall list, a type header or a trait header (§4.4a). A bare name is always a type parameter.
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
    (11.3.6), so an array's length and its indices share a type. One
    numeric kind means a literal in a type needs no suffix.
  - Why bool: a flag in a type, such as whether a buffer may grow, needs
    no number.
  - Cost accepted: no negative values, so no `[Fixed i32 -3]`-style
    exponents.
  - Rejected: every integer type as a kind (each needs its own literal and
    overflow rules, and nothing needs them yet); usize alone (bool flags
    would be encoded as 0 and 1).

### 2.3 Arithmetic is a closed set of single-level expressions

- [x] The operators are `+`, `min` and `max`, and `-` under the
  conditions of §2.5. bool has `and`, `or` and `not` (§4.6a). A program cannot add operators.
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
    `N + (min M L)`. They need an extra parameter. A sum or a min or max
    of several operands is one step, since those operators are variadic
    (§4.3c).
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

### 2.5 - is usable because of the bounds

- [x] `(- N M)` is in the operator set. It is the only operator that can
  underflow, and the bounds of §2.4 are how a program rules that out.
  - Why: removing an element, or taking a prefix, needs a length that
    shrinks. Without bounds those operations could not be made safe.
  - Cost accepted: generic code may use it only where a bound in scope
    proves it safe, so a type header's fields may not use it (§4.1a).

### 2.6 There is no equality bound

- [x] No `[Eq N M]` or `[Same N M]` bound exists. Two values that must be
  equal are written as one parameter, as in `zip` (§1).
  - Why: a bound of N = M says nothing that one name does not say better.
    Equality with a literal is the literal itself.
  - Why not keep it for convenience: there would be two ways to write the
    same signature. `Eq` is also taken by the comparison traits (8.3.5).
    The spec already does this for outputs: two bounds with the same
    inputs and different outputs are an error, "so they are one
    parameter" (7.5.4.7).
  - Cost accepted: equality between two expressions, such as
    `(+ A B) = (+ C D)`, cannot be stated. It only matters if bounds take
    expressions (§4.3a). Equality stated indirectly, as
    `[Le N M] [Le M N]`, is an error (§4.2c).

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
- [x] An underflow error from `-` suggests the bound that rules it out:
  `[Le M N]` for `(- N M)`. For `(- N 1)` that is `[Lt 0 N]`, the
  spelling §4.2g prefers for `[Le 1 N]`.
  - Why: the bound is the fix. It moves the error to every call that
    passes too small a value, where the caller can see it.

---

## 3. What changes in the spec

Every question these edits depend on is settled.

- 11.3.5 "Should types take numbers as well as types..." closes: value
  parameters of kind usize and bool, as decided here. 11.3 gains an item
  for more kinds (§4.7), and one for branching at compile time on
  whether a bound holds, for any bound, not only on value parameters
  (§4.2f). Arrays and `[u N]` continue in their own plans (§4.8).
- 7.1 gains a rule: a forall list, type header or trait header may
  declare a value parameter as `(N : usize)` or `(B : bool)`. 7.1.2 to
  7.1.4 apply to its name (§2.1, §4.4a, §4.5b).
- 4.8 gains: an alias header may declare value parameters, and a use
  whose expansion nests an expression is flattened, or an error if it
  cannot be (§4.5f, §4.3f).
- 7.5.1.2 and 7.5.1.10 to 7.5.1.11: a trait header's parameters may be
  value parameters, and given may name them as inputs or leave them as
  outputs (§4.4a).
- 2.4.1.1 "[ ] never wrap an expression" gains an exception: a value
  argument, which is a literal, a value parameter or one expression
  (§2.3, §4.5c).
- 7.4.3 "Each [ ] holds exactly one type" becomes "Each [ ] holds exactly
  one type or one value argument" (§4.5c).
- 7.5.4 gains the built-in bounds Lt and Le, which no program implements
  (§2.4). 7.5.4.2 "Every bound must name at least one type parameter"
  becomes "...at least one type or value parameter".
- 7.5.5.2 gains an exception: Lt and Le supertraits may take literals
  as well as the trait's own value parameters (§4.4f).
- 7.5.1.7 and 4.1.7 gain Lt and Le as reserved top-level names (§2.4).
- 7.5.3.10, 7.5.3.11 and 7.5.4.9 apply to value parameters as to type
  parameters: a value parameter in an impl header's output position must
  be covered, an impl's input parameters include its value parameters,
  and a function's bound may settle a value parameter in an output
  position. Lt and Le have no given: both parameters are inputs.
- 7.2.5 and 7.3.8 gain the edges for value parameters inside expressions
  (§4.4e).
- 7.5.7.2 gains the size of a value literal and a value parameter, 1
  (§4.4d).
- 7.3.6 gains one exception: an overflow of `+` over value parameters is
  reported at the call that makes the numbers concrete (§4.1b).
- 7.5.4 gains the rules by which bounds on value parameters are derived
  and proved (§4.2a).
- 7.5.6.1 gains: a bare value parameter is never uncovered, and a value
  literal is never a type a module defines (§4.4b).
- 7.5.4 gains two errors: bounds that §4.2a proves unsatisfiable, and
  bounds that make two value parameters equal or pin one to a literal
  (§4.2b, §4.2c). The lints (4.7.3) gain one for an expression the bounds
  in scope could simplify (§4.2d), and one for the less preferred
  spelling of a literal bound (§4.2g).
- 7.5.6.3 and 7.5.8 gain: Lt and Le bounds that §4.2a proves
  contradictory keep two impls apart, and never warn as latent overlap
  (§4.4c).
- 7.5.3 and 7.5.4 gain a rule: a bound, and an impl header's input
  positions, hold no expression, only literals and value parameters. An
  impl header's output positions may hold expressions (§4.3a).
- 3.1.10 extends to value arguments: the width a usize kind is checked at
  (§4.1c).
- A new section 7.6, "value parameters", holds the rules about
  expressions and kinds (§4.10):
  - the operator set, no nesting, and arity (§2.3, §4.3b, §4.3c, §4.6a);
  - fixed operator names (§4.5h);
  - the normal form as the rule for type equality (§4.3d, §4.3g), and
    flattening after substitution (§4.3f);
  - the overflow error and its hint (§2.8), and the `-` rule in generic
    code (§4.1a);
  - Lt and Le apply to usize only (§4.6b);
  - a suffixed literal in a value argument is an error (§4.5c);
  - kind mismatch (§4.5g).
- 7.4.7 gains: settling never goes through an expression (§4.5d).
- 8.10.2 gains: canonical text writes a value argument in its normal
  form (§4.3g).
- 2.4.1.1's exception also covers the declaration `(N : usize)`, which
  puts `( )` around a kind inside `[ ]` (§2.1).
- Section 8 gains `value_of`, a built-in function (8.1.1) that takes one
  value argument and returns its value, typed by its kind. Its typing is
  special, like list's (8.1.4), and it becomes a built-in name (4.1.7)
  (§4.5a).

---

## 4. Questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 Where an overflow or underflow is caught

A generic body is checked once, before any call (7.3.6). An expression
over abstract parameters may fail only for some arguments.

- [x] **a. - in generic code.** In a generic signature or body,
  `(- N M)` is an error unless the bounds in scope prove `[Le M N]`. The
  hint of §2.8 appears there.

  ```
  {fn rest [forall T (N : usize)] |xs : [Array T N] -> [Array T (- N 1)]| ...}
      ; error: (- N 1) may underflow; add [Lt 0 N]
  (struct [Shorter T (N : usize)] |xs : [Array T (- N 1)]|)
      ; error: a type header has no bounds, so (- N 1) cannot be proved
  ```

  - Why: it keeps 7.3.6 and §5.2. A fault in the callee is reported in
    the callee, and the signature says what a caller must give.
  - Cost accepted: a type header has no bounds (7.2.6, 7.5.4.3), so a
    field may not use `-`. A struct that needs a shorter
    length takes it as its own parameter.
  - Rejected: checking at each call (it breaks 7.3.6, and Lt and Le would
    lose their purpose); implied bounds from a type header's fields (a
    requirement that no signature shows).
  - Later: type headers may get bounds one day. A header such as
    `[Shorter T (N : usize) with [Lt 0 N]]` would then let a field use
    `(- N 1)`. That would add to this rule without breaking code written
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
- [x] **c. The width.** A usize kind overflows at 32 bits on every
  target, as usize literals are checked (3.1.10). So a type means the same
  on every target (§5.3), and `(value_of [N])` always fits a usize.

### 4.2 What the compiler derives from bounds

- [x] **a. Reasoning.** The compiler derives facts from the bounds in
  scope by a fixed, listed set of rules, and rejects what they do not
  prove:
  - Bounds between atoms are difference constraints (`x + c ≤ y`). Lt
    gives Le, transitivity holds, and literal facts follow, by paths in a
    graph.
  - Each usize value parameter has an interval, from its kind's range and the
    literal bounds on it.
  - An obligation over an expression is broken down by a rule for each
    operator. `(+ N c)` and `(- N c)` are N with an offset. `(+ N M ...)`
    is at least each operand, and its interval is the sum of theirs
    (§4.2e gives every operator's interval).
    `(min N M ...)` is at most each operand, and at least c when all are.
    `max` is the reverse. `(- N M)` is at most N.

  ```
  with [Lt 1 N]             ; proves [Lt 0 N], [Le 2 N], [Lt 0 (- N 1)]
  with [Lt 0 N]             ; proves [Lt 0 (+ N M)], [Le N (+ N M)]
  with [Le M N]             ; proves (- N M) safe, [Le (- N M) N]
  with [Le N 32] [Le M 32]  ; proves [Le (+ N M) 64], by intervals
  ```

  - Why: decidable and cheap (§5.4), and the spec can list every rule, so
    a reader can predict what is proved. It covers what §4.1a and §4.3a
    need: proving `-` safe, obligations from calls, and disjoint
    ranges (§4.4c).
  - Cost accepted: incomplete by design. A true fact outside the rules is
    not proved, and the rule list is spec text to maintain.
  - Rejected: atoms only (`(first (append xs ys))` would fail
    generically); a full linear-arithmetic procedure (a theorem prover,
    which §5.4 rules out).
- [x] **b. Contradictions.** Bounds that §4.2a proves unsatisfiable,
  such as `[Lt N N]` or `[Lt 5 N] [Le N 3]`, are an error at the
  declaration. No impl elsewhere can make Lt or Le hold (§2.4), so such a
  function can never be called.
- [x] **c. Equality through Le.** Bounds from which §4.2a derives that
  two value parameters are equal, such as `[Le N M] [Le M N]` or a longer
  chain, are an error that says to use one parameter (§2.6). So are bounds
  that pin a parameter to a literal, such as `[Le N 3] [Le 3 N]`: the
  literal is written instead.
- [x] **d. Simplifiable expressions.** A written expression that the
  bounds in scope could simplify, such as `(max N M)` under `[Le M N]`,
  is a warning that suggests the simpler form (§4.3d).
- [x] **e. Intervals for every operator.** Each operator's interval
  follows the standard rules. A literal is a one-point interval, so
  `(- 5 N)` follows the same rule as `(- N M)`.
  - `(+ N M ...)`: the sums of the lower ends and of the upper ends.
  - `(min N M ...)`: the lowest lower end and the lowest upper end.
  - `(max N M ...)`: the highest lower end and the highest upper end.
  - `(- N M)`: from lo N − hi M (at least 0) to hi N − lo M.
  - A sum past the kind's top (2^32 − 1) is capped there, which proves no
    useful upper limit.

  ```
  with [Le N 8] [Le M 4]    ; (min N M) in [0, 4], (max N M) in [0, 8]
  with [Le N 5]             ; (- 5 N) safe, in [0, 5]
  ```
- [x] **f. Runtime checks and bounds.** Both branches of an `if` are
  checked, and a runtime test never adds a bound. Generic code with no
  bound cannot use `rest` or `first`, and with shrinking recursion
  rejected (§4.4e), it cannot take an `[Array T N]` apart one element at
  a time. Impls under `[Le N 7]` and `[Lt 7 N]` together cover every N,
  but generic code with no bound cannot use them either. This is
  accepted. A way out for arrays, such as a conversion to List or a
  built-in `first_or`, belongs to `docs/arrays.md`.

  ```
  {fn first_or [forall T (N : usize)] |xs : [Array T N] d : T -> T|
      (if (> (value_of [N]) 0) (first xs) d)}
      ; error: [Lt 0 N] is not proved
  ```

  - Why: nothing new enters the type system, a signature still states
    what it needs (§4.1a), and a construct can be added later without
    breaking code.
  - Rejected for now: a branch chosen at compile time with a bound added
    (a new special form, still one level at a time under §4.4e); flow
    typing, where a recognised `if` test adds the bound (fragile through
    `let`, and it mixes value code into type checking, against §4.5a).
  - Later: the likely way out is a branch chosen at compile time, with
    the first branch checked under the bound. N is known whenever a copy
    is compiled, so the other branch is never compiled for that N.

    ```
    (if_bound [Lt 0 N] (first xs) d)   ; hypothetical
    ```

    Todo, outside this plan: such a branch is probably wanted for bounds
    in general, not only on value parameters. For example, a generic
    function could take a faster path when T is a float rather than an
    int. It is a future question for 11.3 (§3).
- [x] **g. One spelling for literal bounds.** `[Lt 0 N]` and `[Le 1 N]`
  mean the same, as do `[Lt N 8]` and `[Le N 7]`. A lint (4.7.3) prefers
  Lt for a lower limit, with the literal first, and Le for an upper
  limit, with the literal second, and suggests that form for the other.
  Lt is still needed between two parameters, since `[Le (+ N 1) M]` holds
  an expression (§4.3a).

  ```
  with [Lt 0 N]    ; ok: not empty
  with [Le N 64]   ; ok: at most 64
  with [Le 1 N]    ; lint: write [Lt 0 N]
  with [Lt N 65]   ; lint: write [Le N 64]
  ```

  - Why: one meaning gets one spelling (§2.7, §4.3e), and each preferred
    form reads naturally: "more than 0", "at most 64".

### 4.3 Where expressions may appear, and how they compare

- [x] **a. Positions.** Expressions appear in types in signatures and
  fields, and in type arguments. They may not appear in bounds or in an
  impl header's input positions (7.5.3). Those hold only literals and
  value parameters. An impl header's output positions may hold them
  (below).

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
    linear arithmetic, not cycle detection); expressions in an impl
    header's inputs (lookup would have to solve `(+ N 1)` against 5).
  - [x] **Output positions (reopened and settled 2026-12-03).** An impl
    header's output positions (7.5.1.10) may hold expressions. Every
    parameter in one must be covered (7.5.3.10), and `-` there
    needs the impl's own Lt or Le bound (§4.1a). A bound's outputs still
    hold only atoms, so a function's bound settles a bare parameter.

    ```
    (trait [Concat A B Out] given A B concat : [A B -> Out])
    (impl [forall T (N : usize) (M : usize)]
        [Concat [Array T N] [Array T M] [Array T (+ N M)]] ...)   ; ok
    (concat a3 a4)   ; type: [Array u8 7]
    (impl [forall (N : usize) (M : usize)] [Shrink [u N] [u M] [u (- N M)]] ...)
        ; error: (- N M) may underflow; add [Le M N]
    ```

    - Why: with given, lookup matches only inputs, and overlap and size
      count only inputs (7.5.6.3, 7.5.7.4, 7.5.7.6). An output is read off
      the impl, never matched, so the reason for closing impl headers does
      not hold there.
    - Cost accepted: in generic code, a bound's output stays an abstract
      parameter, not the impl's expression. An overflow in an output
      appears at concrete lookup (§4.1b).
    - Rejected: keeping outputs closed (no trait could compute a number,
      such as a widening add over `[u N]`, §4.8b); expressions in bound
      outputs too (an equality between an output and an expression, close
      to the bound §2.6 rejects). Outputs in bounds matter mostly where
      the output is not trivial, as in scale over two dissimilar types.
      Where the inputs imply the output, as in an add or a concat, generic
      code does not need to name it in a bound.
- [x] **b. "One expression".** Each value argument is independently a
  literal, a value parameter or one expression, so a type may hold
  several: `[Matrix T (+ N 1) (max M 2)]` is ok. No argument nests.
- [x] **c. Arity.** `+`, `min` and `max` are variadic, taking two or more
  operands: `(+ N M L)` and `(max A B C)` are one expression. `-` stays
  binary. The normal form (§4.3d) sorts all operands.
- [x] **d. Comparing expressions in generic code.** Two value arguments
  are equal when their normal forms are identical. The normal form sorts
  the operands of `+`, `min` and `max`, folds an expression of literals
  to a literal, and turns `(+ N 0)`, `(- N 0)`, `(min N N)` and
  `(max N N)` into N. Bounds play no part.

  ```
  [Array T (+ N M)]  =  [Array T (+ M N)]   ; ok
  [Array T (+ 2 3)]  =  [Array T 5]         ; ok
  with [Le M N]: [Array T (max N M)] vs [Array T N]  ; error: different types
  ```

  - Why: cheap and decidable without nesting, and context-free: a type
    means the same in every scope. It gives the commutativity §2.3 chose
    `+`, `min` and `max` for.
  - Why bounds play no part: a written `(max N M)` with a known
    `[Le M N]` is poorly written code. It should be written N.
  - Rejected: simplifying by bounds (type equality would depend on scope);
    purely syntactic comparison (argument order would leak into APIs).
- [x] **e. dec.** There is no `dec`. `(- N 1)` is written instead.
  - Why: one meaning gets one spelling, as with Gt and Ge (§2.7).
- [x] **f. Nesting from substitution.** A call to a generic function
  replaces its parameters with the caller's arguments, and an alias use
  or an impl's output does the same (§4.5f, §4.3a). When the result
  nests, it is flattened if it fits in one expression, and is an error
  otherwise:
  - The same operator merges: `(+ (+ N M) L)` to `(+ N M L)`, and
    likewise for `min`, `max`, `and` and `or`.
  - Literal offsets combine: `(- (+ N M 1) 1)` to `(+ N M)`,
    `(+ (- N 1) 1)` to N, `(- (+ N 3) 1)` to `(+ N 2)`, `(- (- N 1) 1)`
    to `(- N 2)`.
  - Anything still nested is an error.

  Written expressions still never nest (§2.3). Flattening applies only to
  what substitution produces.

  ```
  (append (append a b) c)       ; [Array T (+ N M L)]
  (rest (append xs (one x)))    ; (- (+ N 1) 1) to N
  (rest (append xs ys))         ; error: (- (+ N M) 1) cannot be one expression
  ```

  - Why: chained calls and offsets that cancel work in generic code, and
    every result can still be written in a signature, so a generic
    function can always state its return type. It adds only
    associativity and literal folding, both cheap.
  - Cost accepted: a result such as N + M − 1 is an error. It should be
    rare, and the rule can be relaxed if it becomes an issue.
  - Rejected: an error for every nesting (generic array functions could
    not be combined); internal forms a signature cannot write, such as a
    sum minus a constant (they help only inside a body); an opaque fresh
    parameter (it loses the facts bounds need, such as `[Lt 0 (+ N M)]`).
- [x] **g. The rest of the normal form.** The normal form of §4.3d also:
  - merges repeated operands of `min`, `max`, `and` and `or`:
    `(min N N M)` = `(min N M)`. `(+ N N)` stays, since it is not N;
  - folds the literals of every variadic operator into one:
    `(+ N 2 3)` = `(+ N 5)` (§4.3f), `(min N 3 5)` = `(min N 3)`;
  - simplifies fixed values: `(max N 0)` to N, `(min N 0)` to 0,
    `(- N N)` to 0, `(and B false)` to false, `(or B true)` to true;
  - sorts operands literals first, then names alphabetically. Errors and
    canonical text (8.10) show this order.

  ```
  [Array T (min M N 3 5 N)]  =  [Array T (min 3 M N)]
  [Array T (max N 0)]        =  [Array T N]
  ```

  - Why: one type has one form, so no two spellings of the same number
    are different types.

### 4.4 Traits and coherence

- [x] **a. Trait parameters.** A trait header may declare a value
  parameter, as in `[HasLen T (N : usize)]`. `given` (7.5.1.10) treats it
  like a type parameter: it may be an input or an output, under the same
  coverage, overlap, orphan and lookup rules (7.5.3.10, 7.5.6, 7.5.7.6).
  So `[HasLen T (N : usize)] given T` settles N from T, and callers never
  write it.

  ```
  (trait [HasLen T (N : usize)] given T
      items : [T -> [Array u8 N]])
  (impl [HasLen Header 16] ...)
  {fn [forall T (N : usize) with [HasLen T N]] |t : T -> usize| (value_of [N])}
      ; N settled by lookup from T
  ```

  - Why: uniform with type parameters, and it gives associated constants
    of kind usize and bool with no new trait member, as 7.5.1.3 does for
    types ("a parameter of its own, an output"). Impls over
    `[Array T 8]` already select by number, so a number as an input adds
    no new coherence question, only new places for §4.4b and §4.4c.
  - Rejected: trait headers with type parameters only (a number must be
    wrapped in an output type to travel); value parameters as outputs only
    (an asymmetry that protects nothing §4.4b and §4.4c do not already
    answer).

- [x] **b. Orphan rule.** A bare value parameter is never uncovered in
  an impl header (7.5.6.1), and a value literal is never a type a module
  defines. `(impl [forall (N : usize)] [Conv N Meters])` is ok in the
  module of Meters.
  - Why: a value position holds only numbers, which no module defines,
    so a bare N can never meet another module's local type there and hide
    an overlap. For a trait with given, only an input licenses an impl
    (7.5.6.1), as for types.
- [x] **c. Overlap by range.** `[forall T (N : usize) with [Le N 7]]` and
  `[forall T (N : usize) with [Lt 7 N]]` on the same header are disjoint.
  Two impls overlap only when the bounds of both could hold at once
  (7.5.6.3), and the rules of §4.2a decide that for Lt and Le. Where they
  cannot prove the bounds contradict, the impls overlap. No impl can be
  added to make Lt or Le hold (§2.4), so 7.5.8 never warns for them. For
  a trait with given, only input positions unify (7.5.6.3), so the ranges
  must be on inputs.
- [x] **d. Size in lookup.** A literal or a parameter counts 1 (7.5.7.2).
  An expression needs no size: it never appears in a bound or an impl
  header's input positions (§4.3a), and outputs are not counted
  (7.5.7.4).
- [x] **e. Recursion graph.** A value parameter inside an expression adds
  an expanding edge (7.2.5, 7.3.8), for every operator. A shrinking call
  such as `f [(- N 1)]` is rejected too. It would fail anyway: the call
  in the branch for 0 still counts (7.3.8), and `(- 0 1)` underflows.
- [x] **f. Lt and Le as supertraits.** A trait may list Lt and Le as
  supertraits (7.5.5). Their arguments are literals or the trait's own
  value parameters, never expressions (§4.3a). This is an exception to
  7.5.5.2, for Lt and Le only. An impl must prove them (7.5.5.3), a bound
  on the trait implies them (7.5.5.4) so §4.2a uses them as facts, and
  the trait's declaration is checked for contradictions (§4.2b) and
  equalities (§4.2c) among them.

  ```
  (trait [NonEmpty T (N : usize)] given T with [Lt 0 N]
      items : [T -> [Array u8 N]])
  (impl [NonEmpty Header 16] ...)   ; ok: [Lt 0 16] holds
  (impl [NonEmpty Blank 0] ...)     ; error: [Lt 0 0] does not hold
  {fn head [forall T (N : usize) with [NonEmpty T N]] |t : T -> u8|
      (first (items t))}            ; ok: [Lt 0 N] implied
  ```

  - Why: 7.5.5.2 keeps lookup goals from growing (7.5.7.1), and Lt and Le
    are never looked up: §4.2a decides them. So the exception costs no
    termination. With given, a trait that settles a length from a type
    can also guarantee something about it, so callers do not restate and
    prove it.
  - Cost accepted: one more exception in 7.5.5.2, and facts in scope may
    come from a supertrait as well as from written bounds.
  - Rejected: forbidding them (every user repeats the bound); bare
    parameters only (the common case, a literal limit, is left out).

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
    parameter then appears only inside `[ ]`, never in `( )` as a value,
    so 2.4.1.1 needs no exception beyond the value argument (§3). An expression inside `value_of` is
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
  - [x] **Auto-binding macro.** A macro (11.8.4) that binds each value
    parameter for a body, so that a local such as `n` stands for
    `(value_of [N])`, is left to the macro work (11.8.4,
    `docs/macro_tokens.md`). This plan does not decide it. Until then,
    `value_of` is the only way.
- [x] **b. Naming.** Value parameters are PascalCase, like type
  parameters: N, M, Len, Cap. N is never used as a value (§4.5a), so 1.4.2
  does not apply to it, and 7.1.2 to 7.1.4 apply unchanged.
- [x] **c. Value arguments at a call.** They are written in `[ ]`: `[4]`,
  `[true]` and `[(+ N M)]`, as in `(f [4] xs)` and `[Array u8 16]`. A
  literal in a value argument takes no suffix: the parameter's kind fixes
  its type, so `[Array u8 16_usize]` is an error.
- [x] **d. Settling.** An argument of type `[Array i32 3]` settles N as 3
  (7.4.7). A functional dependency settles N as it settles a type
  parameter (7.4.7, 7.5.7.6): with `[Unwrap B T] given B`, the impl
  `[forall T (N : usize)] [Unwrap [Array T N] T]` settles T from
  `[Array u8 4]`, and an output holding N is read off the impl. An
  argument never settles N through an expression: 4 against `(+ N 1)` is
  solving, not matching. The call gives N instead: `(f [3] xs)`.
- [x] **e. Parameter order.** Value and type parameters may be mixed in
  any order in a type header, a trait header or a forall list:
  `[Ring T (N : usize)]` and `[Ring (N : usize) T]` are both ok.
  Declaration order is use order (7.4.4, 7.5.2.3), so the author puts
  first the parameters callers write.
- [x] **f. Type aliases.** A type alias may declare value parameters,
  since its header is a type header (4.8): `(type [Bytes (N : usize)] =
  [Array u8 N])`. A use whose expansion nests is flattened as a call's
  result is (§4.3f). One that cannot be flattened is an error, since an
  alias has exactly its expansion's errors (4.8.1).

  ```
  (type [Grow T (N : usize)] = [Array T (+ N 1)])
  [Grow u8 4]          ; [Array u8 5]
  [Grow u8 (+ M 1)]    ; [Array u8 (+ M 2)]
  [Grow u8 (max M 2)]  ; error: (+ (max M 2) 1) cannot be one expression
  ```
- [x] **g. Kind mismatch.** A type where a value parameter is expected, a
  value where a type parameter is expected, or a value of the wrong kind
  is an error that names what was expected and what was found. Where a
  fix is likely, such as swapped arguments, it suggests it.

  ```
  [Array 4 u8]          ; error: T expects a type, found 4;
                        ;   did you mean [Array u8 4]?
  [Array u8 T]          ; error: N expects a usize value, found the type T
  [Array u8 true]       ; error: N expects a usize value, found a bool
  ```
- [x] **h. Operator names in types.** Inside a value argument, `+`, `-`,
  `min`, `max`, `and`, `or` and `not` are fixed syntax, never looked up
  in scope. A local that hides a built-in name (4.1.8), such as a fn
  named `min`, does not change `[Array T (min N M)]`.
  - Why: a type means the same in every scope, as §4.3d chose.

### 4.6 bool parameters

- [x] **a. Operators.** bool has its own operators: `and`, `or` and
  `not`, the names of the value-level operators (8.4.1). `and` and `or`
  are variadic, like `+`, `min` and `max` (§4.3c), and `not` is unary.
  `min` and `max` apply only to usize, and `and`, `or` and `not` only to
  bool. The normal form (§4.3d) sorts the operands of `and` and `or`,
  folds literals, and turns `(and B true)`, `(or B false)`, `(and B B)`
  and `(or B B)` into B.

  ```
  (struct [Buffer T (Grows : bool)] ...)
  [Buffer u8 (not Grows)]
  [Buffer u8 (and A B C)]
  [Buffer u8 (min A B)]     ; error: min takes usize; write (and A B)
  ```
- [x] **b. Bounds.** Lt and Le apply only to usize. `[Lt A B]` with A of
  kind bool is an error. A flag that must be true is the literal true. So
  §4.2a never reasons about bools, and `not` needs no rule there.
- [x] **c. Use.** No built-in type uses a bool parameter yet. The kind is
  there for libraries, such as a buffer with a flag for whether it may
  grow.

### 4.7 More kinds

- [x] usize and bool are the only kinds. Other kinds (other integer types,
  char, kinds a program declares from its enums) become an open question
  in 11.3. Nothing in this plan anticipates them.
  - Why: every rule here (§4.1, §4.2a, §4.3d) is shaped around usize,
    and §2.1 makes a later kind non-breaking. Typestate already works with
    marker types, as in `[Door Open]` with `(struct Open)`. A signed kind
    needs its own design pass: with room in both directions, the
    asymmetry of §4.1b does not hold.

### 4.8 What uses value parameters

- [x] **a. Arrays.** Arrays are designed in a separate plan,
  `docs/arrays.md` (to write), built on these decisions. This plan fixes
  only that `[Array T N]` is an inline, fixed-size container. It is not
  indirection (3.7.4), so `[Array [Tree T] 2]` inside Tree is an error.
  Its constructors, indexing and canonical text, and whether `arr.3` is
  checked against N at compile time (3.4.2.2), belong to that plan.
  - Why: it keeps this plan to one feature, so the type-system rules can
    go into the spec without waiting for a container's design.
- [x] **b. Integers of any width.** `[u N]` and `[i N]` are designed in a
  separate plan, `docs/int_widths.md` (to write). Its open points: whether
  they are wanted, widening between them through `[Lt N M]` (8.6.2), sums
  as impl outputs such as `[u (max N M)]` (§4.3a), and whether `u8`
  becomes an alias of `[u 8]` (4.8).
- [x] **c. Indices.** Whether list indices move to usize (11.3.6) is
  decided in `docs/arrays.md`, beside array indexing, so the two share a
  type.

### 4.9 Terms

- [x] "Value parameter" and "kind" are the terms. A value parameter is
  named for what its argument is, and "kind" is the usual word for the
  type of a type-level thing.

### 4.10 Where decisions go in the spec

- [x] Decisions that had no item in §3 go to a new section 7.6, "value
  parameters", which holds the expression rules, and the rest go to the
  nearest existing sections. §3 lists each.
  - Why: the feature can be read in one place, and rules that belong to
    existing sections stay there.

---

## 5. Constraints on value parameters

Whatever is built on value parameters, such as arrays and `[u N]`, must
keep the system:

1. **Terminating in lookup**, or `tsc` can hang on an impl search.
   - No goal in a lookup may grow past the starting goal (7.5.7.4).
     Bounds and an impl header's inputs hold no expressions (§4.3a), so
     lookup matches only literals and parameters. Outputs, which may hold
     expressions, are read off, never matched.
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

Every question in §4 is settled. Arrays and `[u N]` continue in
`docs/arrays.md` and `docs/int_widths.md`.

---

## Notes

- 2026-12-01, value parameters: considered leaving 11.3.5 speculative,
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
- 2026-12-03, functional dependencies: the spec gained given (7.5.1.10).
  Lookup, overlap and size now count only inputs, so expressions in an
  impl header's output positions were reopened (§4.3a), and a dependency
  settles value parameters as it settles types (§4.5d).
- 2026-12-03, trait parameters: considered type-only trait headers, value
  parameters as inputs or outputs, and as outputs only. Chose inputs or
  outputs: uniform with type parameters, and impls already select by
  number inside types such as `[Array T 8]`.
- 2026-12-03, expressions in impl outputs: considered allowing them in
  impl header outputs, keeping them closed, and allowing them in bound
  outputs too. Chose impl header outputs only: outputs are never matched,
  and outputs in bounds matter mostly where the output is not trivial
  (scale over dissimilar types), not in an add or a concat.
- 2026-12-03, arrays: considered designing them here, in a separate plan,
  and leaving them as a spec open question. Chose a separate plan,
  `docs/arrays.md`: this plan stays one feature and can reach the spec
  first.
- 2026-12-03, more kinds: considered closing the set at usize and bool,
  planning integer kinds now, and kinds from a program's enums. Chose to
  close it for now: §2.1 makes later kinds non-breaking, and signed kinds
  need their own pass.
- 2026-12-03, dec: dropped (§4.3e). The notes above that name `dec` predate
  this. `(- N 1)` takes its place everywhere.
- 2026-12-02, trait parameters (§4.4a): still open, but
  the functional dependencies design (now 7.5.1.10) decided that if
  traits take value parameters, `given` treats them like type parameters,
  so a trait can tie a number to a type without associated constants.
  Settled 2026-12-03: they do (§4.4a).
- 2026-12-03, gap review: opened §4.2e–g, §4.3f–g, §4.4f, §4.5g–h and
  §4.10. The most consequential is §4.3f, nesting from substitution in
  generic calls.
- 2026-12-03, nesting from substitution: considered an error for every
  nesting, flattening when the result fits one expression, internal
  forms a signature cannot write, and an opaque fresh parameter. Chose
  flattening: chained calls work and every result stays writable. The
  remaining error should be rare, and can be relaxed if it is not.
- 2026-12-03, runtime checks and bounds: considered accepting the cost,
  a compile-time branch with a bound added, and flow typing. Accepted the
  cost for now, with the compile-time branch as the likely way out. It is
  probably wanted for any bound, such as a faster path for floats than
  for ints, so it is a future 11.3 question, not this plan's.
- 2026-12-03, Lt and Le as supertraits: considered forbidding them,
  allowing them between bare parameters, and allowing literals as an
  exception to 7.5.5.2. Chose literals: 7.5.5.2 protects lookup, which
  Lt and Le never enter, and a trait can then guarantee facts about the
  numbers it settles.
- 2026-12-03, into the spec: written into `typed_symbolic_code.tsc` as
  a new entry 7.6, with the edits §3 lists. The spec numbered the
  questions one lower than these notes did, so the notes now say 11.3.5
  for value parameters and 11.3.6 for indices. `(not (not B))` flattens
  to B (§4.3f), following "flattened when it fits one expression".
