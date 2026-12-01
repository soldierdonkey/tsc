# Runtime decisions for the interpreter

The evaluator cannot run programs until the runtime decisions listed in §1
of `interpreter_prerequisites.md` are made. Each one changes what a
running program does: what it prints, when it panics, and how it exits.
These notes record how to settle them. Three of the items were settled in
the spec on 2026-11-30, when the stringification notes were merged into it
(8.10). They are recorded here as resolved (§4.9, §4.10).

A plain number, such as 11.5.1, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 The model, as decided
- §2 Decisions and their reasoning
- §3 What changes in the spec
- §4 Open questions, most consequential first
- §5 Constraints on runtime behaviour

## Decisions

Settled on 2026-12-01. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Floats in `to_string` (§4.9) | A number's `to_string` is its canonical text: the shortest text that reads back as the same value, plain from 0.0001 to below 1e16, else with an exponent; `inf`, `-inf`, `nan` (8.6.6, 8.10.2.2). |
| What `debug` writes (§4.9) | Canonical text, laid out as in 8.10.4, then a newline, to standard error (8.9.4). |
| `==` (§4.10) | Built-in types have it, containers bounded on their type arguments; a program's struct or enum has it only from a hand-written `PartialEq` impl (8.3.2). |
| Integer overflow (§2.1) | Overflow in `+`, `-` and `*` on a fixed-size integer panics in every build; a release build keeps the check. `wrap` wraps on purpose. Saturating and wrapping adds come later as separate functions. |
| Other integer overflow (§2.1) | The same panic for `ubig` below 0, `neg` and `abs` of the most negative value, `(/ MIN -1)`, and `pow`. |
| Float overflow (§4.1d) | Gives `inf` or `-inf`, as IEEE 754 does. |
| Size types in the interpreter (§4.1e) | `usize` and `isize` are 64 bits. |
| New panic kinds (§4.1f) | `overflow`, `division_by_zero`, and `bad_bounds` for `clamp` with b > c. |
| Constant overflow (§4.1g) | An expression of constants sure to overflow, such as `(+ 255_u8 1_u8)`, warns when compiled (working lint name `constant_overflow`); it still panics if run. |
| When defines run (§2.2) | Every top-level define's value runs once, before `main`, after the defines its value uses. |
| Order of independent defines (§4.2a) | An imported module's defines first, in the order of the `mod` forms; within a module, file order. |
| Side effects in defines (§2.3) | Allowed: a define's value may `print`, `debug` or panic, and its effects happen before `main`, in dependency order. |
| Defines in doc examples (§2.9) | An example runs only the defines it uses, found by the analysis of §2.4, before its first line. |
| Cycles among defines (§2.4) | A compile error that names every define in the cycle. The analysis follows every top-level name a define's value mentions, through the bodies of the functions it can call; no runtime check. |
| Order of evaluation (§4.3) | Guaranteed: the callee first, then the arguments left to right. Every other form, such as `list`, a constructor and `..source`, runs its parts in the order they are written. |
| Integer `/` and `%` (§2.5) | `/` rounds toward zero, and `%` takes the dividend's sign, for integers and floats. Floor and Euclidean division and modulo come later as named functions. |
| Integer division by zero (§4.4b) | `(/ 1 0)` and `(% 1 0)` panic with `division_by_zero`. |
| Float division by zero (§4.4c) | IEEE 754: `(/ 1.0 0.0)` is `inf`, `(/ 0.0 0.0)` is `nan`. |
| `pow` and `powf` (§2.6) | `pow : [T u32 -> T]` on every numerical type, so a negative exponent cannot be written. `powf : [T T -> T]` on the float types only, for fractional and negative exponents. Two traits, two names. |
| `pow` of zero to zero (§4.5b) | `(pow 0 0)` and `(pow 0.0 0)` return 1. |
| `clamp` with b > c (§4.5c) | Panics with `bad_bounds`. |
| `clamp` with a NaN (§4.5c) | Any NaN argument, bound or value, gives `nan`. |
| Defaults (§4.6) | Evaluated at each call that leaves the parameter out, after the given arguments, in parameter order. |
| `ParseError` (§2.7) | A prelude enum whose variants carry data: `Empty`, `Invalid` with `at : u32`, the position of the first bad character counted in characters from 0, and `OutOfRange`. No more data, to start. |
| `ParseError`'s impls (§4.7b) | `PartialEq`, `Eq` and `Canonical`. No `ToString`. |
| What `parse` accepts (§2.8) | The number literal syntax of 1.3.1 without type suffixes, plus `inf`, `-inf` and `nan` for floats. No whitespace and no leading `+`. Everything `to_string` writes reads back. |
| Types `parse` reads (§4.7d) | The numerical types, `bool` (`true`, `false`) and `char` (one character, raw, as `to_string` writes it). |
| Exit codes (§4.8) | `main` returns: 0. An uncaught panic: 101. `tsc test` with any failure: 1. |
| Uncaught panic output (§4.8b) | One line to standard error, as a placeholder: `<file>:<line>: panic (<kind>): <message>`. |
| A program's own exit code (§4.8d) | Later, with command-line arguments and I/O (11.8.1, 11.8.2). |

---

## 1. The model, as decided

What the spec already fixes. Every answer in §4 has to fit it.

- Values are immutable and acyclic, and sharing cannot be observed
  (9.2.3). So the order of evaluation can only be seen through `print`,
  `debug`, `panic` and other failures, and through which of two failures
  happens first.
- `and`, `or` and `xor` are eager: both operands always run (8.4.2).
- A literal takes its type from where it is written (5.1.1). So the type
  an operation overflows at is known before the program runs.
- `wrap` is the way to wrap around on purpose (8.6.4). Its target may not
  be `ubig` or `ibig`, which have no size to wrap at.
- Overflow checks "only warn or panic" and never decide what a call
  returns, so `+` stays a function (8.1.1). This already rules out an
  overflow that silently gives another value.
- What overflow and integer `/` do is set for each impl, and each
  arithmetic trait's doc must say what every impl does (8.2.7, 11.7.8).
- `(clamp a b c)` returns `b` if `a < b`, `c` if `a > c`, and `a`
  otherwise (8.2.5). §4.5c changes it for b > c and for NaN.
- A signaling NaN panics in any operation that receives it. NaN is not
  equal to NaN, and every ordering with a quiet NaN is false (8.3.3).
- A fixed-size type gives the same results on every target (3.1.6). The
  size types use the target's width for arithmetic and overflow (3.1.10).
- A panic has a kind. The provisional kinds are `explicit`, `assertion`
  and `index` (11.1.2).
- A top-level define can be used before the line it is on (4.3.3). A
  function refers to a top-level name directly, since top-level values
  live for the whole program (9.2.4).
- A default may use the parameters before it (5.4.2.3).
- Running a program calls `main`, of type `[-> Unit]` (9.1.1). Each doc
  example is a program of its own, with every top-level name of its
  module in scope (4.6.9.3).
- `print` takes only a string (8.9.1). `to_string` works on the
  primitive types and `Unit` (8.6.6).

---

## 2. Decisions and their reasoning

The first three rows of the Decisions table are argued in the spec, at
8.3.2, 8.6.6, 8.9.4 and 8.10.2.2. Each other answer gets a heading here.

### 2.1 Integer overflow panics in every build

- [x] Overflow in `+`, `-` and `*` on a fixed-size integer type panics, in
      every build. A release build keeps the check.
  - Why: dev and release builds then return the same values, so a passing
    test covers a release build (§5.2). The check never decides what `+`
    returns, as 8.1.1 requires.
  - Why not wrap in a release build, as Rust does: a release build could
    return a value that no test saw, and `wrap` and `+` would behave the
    same there, so wrapping on purpose and a bug would look alike.
  - Cost accepted: a check on every `+`, `-` and `*` in a release build.
  - Rejected: panic in dev and wrap in release (above); always wrap
    (contradicts 8.1.1, makes `wrap` pointless, and hides overflow in
    tests too).
- [x] `wrap` stays the way to wrap on purpose (8.6.4). Saturating and
      wrapping arithmetic, such as a saturating add and a wrapping add,
      will be added as separate functions.
  - Why: code that wants another overflow behaviour says so by name, and
    `+` keeps one meaning.
- [x] The same panic covers every other integer overflow: `ubig` below 0,
      `neg` and `abs` of the most negative value, `(/ MIN -1)`, and `pow`.
  - Why: each is an overflow, and 3.1.7 already calls `ubig` below 0 one.
    Saturating `ubig` at 0 would be a silently wrong answer.

### 2.2 Defines run before `main`, in dependency order

- [x] Every top-level define's value runs once, before `main`. A define
      runs after every define its value uses.
  - Why: start-up is predictable and happens in one place, a define that
    fails fails at start-up, and it fits 9.2.4, where top-level values
    live for the whole program.
  - Why not lazily, on first use: a define's side effects would happen
    wherever it is first used, deep inside another expression, and every
    read of a top-level value would need a check.
  - Cost accepted: unused defines still run, and a define that panics
    stops the program even if nothing uses it. The compiler needs a
    dependency analysis, which looks inside the functions a define's
    value calls.
  - Rejected: lazily, on first use (above); only values the compiler can
    compute (needs a rule for which calls are allowed, and rules out
    defines such as `(define table = (build_table 100))`).

### 2.3 A define's value may have side effects

- [x] A define's value may `print`, `debug` or panic. Its effects happen
      before `main`, in the order of §2.2.
  - Why: the spec has no effect system. Only the special forms are marked
    (8.1.2), and any function can call `print`, so forbidding effects
    would need the compiler to trace every call a define makes.
  - Why not forbid them: the tracing would have to be conservative, since
    function values can be passed in, and would reject correct programs.
    Since overflow panics (§2.1), nearly any arithmetic can panic, so
    forbidding panics too is impractical.
  - Cost accepted: a program can print before `main` starts, in an order
    the reader cannot see in the file.
  - Rejected: forbid every effect (above); allow panics but forbid output
    (still needs the tracing, and rules out `debug` in a define).

### 2.4 A cycle among defines is a compile error

- [x] To order the defines, the compiler follows every top-level name a
      define's value mentions, through the bodies of the functions it can
      call. A cycle that reaches a define whose value is not a function is
      a compile error, and the error names every define in the cycle.
      There is no runtime check.
  - Why: a cycle never fails at run time, and reading a define needs no
    check. It is the rule import cycles (9.5.4) and alias cycles (11.3.7)
    already follow.
  - Why not a panic for cycles through calls: it brings back a runtime
    check on reads, and an order inside the cycle that the compiler picks
    and a program could come to rely on.
  - Cost accepted: a correct program can be rejected when the reference
    sits in a branch that never runs at start-up, as in
    `(define D : u32 = (pick false))` where `pick` reads `D` only when
    given `true`. The fix is to move the reference out of the define's
    value.
  - Rejected: a compile error for direct cycles and a panic for cycles
    through calls (above); always a panic at run time (even `A = B`,
    `B = A` would compile).
- [x] A cycle that runs only through function bodies, as with `is_even`
      and `is_odd` (9.2.4), is not a cycle here: defining a function runs
      nothing.

### 2.5 Integer `/` rounds toward zero, and `%` is a remainder

- [x] Integer `/` rounds toward zero, and `%` takes the sign of the
      dividend, so `a` is always `(+ (* (/ a b) b) (% a b))`. Float `%`
      does the same. `(/ -7 2)` is -3 and `(% -7 2)` is -1.
  - Why: it is native on hardware, fits the trait name `Remainder`
    (8.2.7), keeps integer and float `%` alike, and is the rule most
    programmers expect.
  - Why not round down, as Python does: a correction step after every
    division, a `Remainder` trait that would really be a modulo, and
    integer and float `%` that disagree.
  - Cost accepted: `%` can be negative for signed operands, so wrapping
    an index around a ring needs a named function.
  - Rejected: round down, with `%` taking the divisor's sign (above);
    Euclidean, with `%` never negative (unfamiliar, and `/` rounds up for
    a negative divisor).
- [x] Floor and Euclidean division and modulo will come later as named
      functions, as saturating and wrapping arithmetic will (§2.1).
  - Why: `/` and `%` keep one meaning, and other rounding is asked for by
    name.

### 2.6 `pow` takes a `u32` exponent, and `powf` a float one

- [x] `pow : [T u32 -> T]` on every numerical type, integers and floats.
      It is the method of `Pow`. A negative exponent cannot be written.
  - Why: the spec already prefers a compile error to a runtime failure
    for this kind of case, as with negating an unsigned value (8.2.2). An
    exponent wider than `u32` does nothing useful on a fixed-size integer,
    which overflows long before. `(pow 2 10)` works, since the literal 10
    takes `u32` from its position.
- [x] `powf : [T T -> T]` on the float types only, for fractional and
      negative exponents: `(powf 2.0 0.5)`, `(powf 2.0 -1.0)`. It is the
      method of a second trait, separate from `Pow`.
  - Why: the two names make the cost visible. A whole-number power is a
    few multiplications, while a float exponent goes through `exp` and
    `log`, so `(pow 2.0 3)` is the fast path and `powf` says it is not.
  - Why not one `pow` whose exponent type differs between integers and
    floats: one trait method has one signature for every impl, and there
    are no overloads (11.4.5). A two-parameter trait, `[Pow T E]`, would
    break `(pow 2 10)`, since a literal never takes a type parameter's
    type (5.1.1.5).
  - Cost accepted: two names for powers, and `pow` breaks 8.2.1's "all
    operands have the same type".
  - Rejected: the base's type everywhere, with a panic for a negative
    integer exponent (a runtime failure the type could rule out); the
    base's type everywhere, truncating toward zero (silently gives 0 for
    almost every negative exponent); a two-parameter trait (above);
    deferring the declaration to the prelude (11.7.8).
  - This replaces an earlier answer of the same day, under which a
    float's `pow` took its own type.

### 2.7 `ParseError` is an enum whose variants carry data

- [x] `ParseError` is a prelude enum. Its variants are `Empty`, `Invalid`
      with a field `at`, the position of the first character `parse`
      could not read, and `OutOfRange`. No variant carries more, to start
      (§4.7a).
  - Why: a program can match on why a parse failed, and can also report
    where, as in "bad digit at 1". Its canonical text follows from the
    enum (8.10.2.8), with no message wording in it.
  - Why not a fieldless enum: a program could not say where the input
    went wrong, and adding a field later breaks programs that build or
    match the variant.
  - Cost accepted: a larger type, and `at` needs a unit and a type,
    settled in §4.7a.
  - Rejected: a fieldless enum (above); a struct with a message
    (matching a reason means comparing strings, and rewording a message
    breaks tests); an opaque type (a program cannot tell reasons apart).

### 2.8 `parse` reads the literal syntax

- [x] `parse` accepts the number literal syntax of 1.3.1 without a type
      suffix: a leading `-`, `_` between digits, `0x`, `0o` and `0b`,
      and floats with a `.` and an exponent. For floats it also accepts
      `inf`, `-inf` and `nan`. It accepts no whitespace and no leading
      `+`.
  - Why: one number syntax for code and input. `(parse [f64] (to_string
    x))` gives `x` back, since `to_string` writes `inf`, `-inf` and `nan`
    (8.10.2.2). Every character a number accepts is ASCII, so
    `ParseError`'s `at` is the same in bytes and chars and does not wait
    on 11.7.5.
  - Why not plain decimal, as Rust's `FromStr`: the language would have
    two number syntaxes that differ in small ways, such as `+5` and
    `1_000`.
  - Cost accepted: user input such as `+5`, `5.`, `.5` or ` 5` fails,
    and a program trims whitespace itself.
  - Rejected: plain decimal (above); lenient, with trimming and `5.`
    (Unicode whitespace makes `at` depend on 11.7.5 again, and adds
    rules).
- [x] Text that is valid syntax but does not fit the type, such as
      `"300"` for a `u8` or `"-1"` for a `u32`, gives `OutOfRange`, as
      the same literal in code would be out of range (1.3.1.9). A type
      suffix gives `Invalid` at the `_`.

### 2.9 A doc example runs only the defines it uses

- [x] Before its first line, a doc example runs the defines it uses, and
      the defines those use, in the order of §2.2. The analysis is the one
      that finds cycles (§2.4). Other defines of the module do not run.
  - Why: an example's `prints:` shows only its own output and that of
    the defines it depends on, and a broken define fails only the
    examples that use it.
  - Why not every define, as a real run does: one define that prints
    would add its output to every example's `prints:`, and one that
    panics would fail every example in the module.
  - Cost accepted: an example runs fewer defines than the real program
    (§2.2). The difference only shows for defines the example does not
    use, which cannot change its values.
  - Rejected: every define (above); every define, with their output left
    unchecked (splits output into checked and unchecked parts, which
    `prints:` cannot show, and one panicking define still fails every
    example).

---

## 3. What changes in the spec

Each edit ends with the section that settles it. All were applied on
2026-12-01. The rule numbers they gained are 4.2.4 to 4.2.6, 4.6.9.11,
5.4.2.4, 8.2.8, 8.2.9, 8.6.9 and 9.1.2.

- 5.2.1 "The order of evaluation is open (11.5.1)" becomes "The callee
  runs first, then the arguments, left to right". The other forms with
  several parts run them in the order written. 11.5.1 closes (§4.3).
- 3.1.7, 8.2.7 and the arithmetic traits' docs gain the overflow rule:
  overflow panics in every build. 11.5.3 closes (§2.1, §4.1).
- 8.6.4 notes that saturating and wrapping arithmetic will come as
  separate functions (§2.1).
- 8.2.4 "How it rounds negative results, and what division by zero does,
  is open (11.5.4)" becomes the rule chosen: integer division by zero
  panics, and float division by zero follows IEEE 754. 11.5.4 closes.
  11.9.4 and the `hypothetical:` line in 8.3 drop the assumption that
  `(/ 0.0 0.0)` is NaN (§2.5, §4.4).
- 3.1, with the float types, gains that float overflow gives `inf` or
  `-inf` (§4.1d).
- 8.2.4 gains that `/` rounds toward zero, and 8.2 that `%` takes the
  dividend's sign. 8.2's comment "modulo, a mod b" becomes "remainder,
  with the sign of a". 11.5.5 closes (§2.5).
- 8.2.1 "All operands have the same type" gains an exception: `pow`'s
  exponent is a `u32`. 8.2 gains `(powf a b)`, for the float types only,
  and 8.2.7's list of traits gains `powf`'s trait. 11.5.6 closes, and
  11.7.8's question on `pow`'s exponent closes with it (§2.6).
- 8.2.5 gains that `(clamp a b c)` panics with `bad_bounds` when b > c,
  and gives `nan` when any argument is NaN; 11.5.7 closes, and so does
  the NaN part of 11.7.8's question on `clamp` (§4.5c).
- 8.2 gains that `(pow 0 0)` is 1 (§4.5b).
- 11.1.2's provisional panic kinds gain `overflow`, `division_by_zero`
  and `bad_bounds` (§4.1f).
- 4.7.3's list of lints gains `constant_overflow` (§4.1g).
- 4.2 gains when a define's value runs and in what order, that it may
  have side effects, and that a cycle is a compile error; 11.4.1 and
  11.4.2 close (§2.2, §2.3, §2.4, §4.2).
- 4.6.9.3 gains that an example runs only the defines it uses (§2.9).
- 5.4.2 gains that a default is evaluated at each call that leaves it
  out, after the given arguments; 11.5.9 closes (§4.6).
- 8.6.5 gains `ParseError`'s declaration, an enum of `Empty`,
  `Invalid` with `at : u32`, and `OutOfRange`, with its impls; what
  `parse` accepts; and the types it reads: the numerical types, `bool`
  and `char`. 8.10.2.8 drops `ParseError` from its (todo) list, since its
  text follows from the enum. 11.3.5 closes (§2.7, §2.8, §4.7).
- 9.1 gains the exit codes of a program, 0 and 101, and what an uncaught
  panic writes; 9.8.6 gains that `tsc test` exits with 1 on a failure.
  The exit-code parts of 11.8.2 and 11.1.2 close (§4.8).
- `interpreter_prerequisites.md` §1 marks each item done as it is
  settled, and drops its two references to
  `notes/test_stringification.md`, which was merged into 8.10 and deleted.

---

## 4. Open questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 Overflow in `+`, `-` and `*`

Every integer operation depends on this. 8.1.1 already says overflow only
warns or panics, so the choice is mostly when it panics.

- [x] **a. Fixed-size integers.** `(+ 255_u8 1_u8)` panics, in every
  build, and a release build keeps the check. Saturating and wrapping adds
  come later as separate functions (§2.1).
  - Why: dev and release builds return the same values (§5.2).
  - Rejected: panic in dev and wrap in release; always wrap (§2.1).
  - Cost accepted: a check on every operation in a release build.
- [x] **b. `ubig` below 0.** `(- 2_ubig 3_ubig)` panics with the overflow
  panic of a (§2.1).
- [x] **c. `neg`, `abs` and `/` at the edge.** `(neg -128_i8)`,
  `(abs -128_i8)` and `(/ -128_i8 -1_i8)` panic with the overflow panic
  of a (§2.1).
- [x] **d. Floats.** Float overflow gives `inf` or `-inf`, as IEEE 754
  does. 8.10.2.2 already writes `inf`.
- [x] **e. The size types in the interpreter.** 64 bits, which matches
  nearly every machine today. A setting may come later.
- [x] **f. The panic kind.** `overflow`. Integer division by zero panics
  with `division_by_zero` (§4.4b), and `clamp` with b > c with
  `bad_bounds` (§4.5c). Each is added to 11.1.2's provisional list.
- [x] **g. Overflow in constants.** An expression of constants that is
  sure to overflow, such as `(+ 255_u8 1_u8)`, warns when compiled, with
  a lint (4.7) that a lint command can raise to an error. Working name:
  `constant_overflow`. If it runs, it still panics (§2.1).
  - Why: a certain failure is found before the run, and the lint system
    already gives the choice between a warning and an error.
  - Rejected: always a compile error (needs an exact rule for which
    expressions are constant); nothing (the failure is found late).

### 4.2 When top-level defines are evaluated

Together these set the order in which a program starts up. A define can be
used before its line (4.3.3), so file order alone cannot be the order.

- [x] **a. When a define's value runs.** Once, before `main`, after the
  defines its value uses (§2.2).
  - Rejected: lazily, on first use; only values the compiler can compute
    (§2.2).
  - [x] When two defines do not depend on each other, an imported
    module's defines run first, in the order of the `mod` forms, and
    within a module, defines run in file order.
- [x] **b. Side effects.** A define's value may `print`, `debug` or panic,
  and its effects happen before `main`, in the order of a (§2.3).
  - Rejected: forbid every effect; allow panics but forbid output (§2.3).
  - [x] A doc example runs only the defines it uses, and the defines
    those use (§2.9).
    - Rejected: every define; every define with unchecked output (§2.9).
- [x] **c. Cycles.** `(define A : u32 = B)` with `(define B : u32 = A)` is
  a compile error that names every define in the cycle. The check follows
  calls, so `(define A = (f))`, where `f`'s body uses `A`, is one too
  (§2.4).
  - Rejected: a panic for cycles through calls; always a panic (§2.4).
  - Cost accepted: a reference in a branch that never runs at start-up
    still counts (§2.4).

### 4.3 The order in which a call evaluates its arguments

It can be seen whenever an argument prints or panics.

- [x] **a. Arguments.** Left to right.
- [x] **b. The callee.** Before the arguments, as 5.2.1's "evaluates its
  callee and its arguments" reads.
- [x] **c. Other forms with several parts.** The elements of `list`, the
  fields of a constructor, and `..source` (11.4.3) run in the order they
  are written, not in declaration order, so one rule covers every form.
- [x] **d. Defaults.** Left-out parameters' defaults run after every given
  argument, in parameter order (§4.6).
- [x] **e. A promise.** The order is guaranteed. A compiler may reorder
  only what cannot be observed, which costs nothing: with no effects in
  the arguments, reordering is invisible anyway (§1).

### 4.4 Integer `/` and division by zero

The `hypothetical:` example in 8.3 assumes `(/ 0.0 0.0)` is NaN.

- [x] **a. Rounding.** Toward zero: `(/ -7 2)` is -3. Floor and Euclidean
  division come later as named functions (§2.5).
  - Rejected: round down; Euclidean (§2.5).
  - Cost accepted: `%` can be negative for signed operands (§4.5a).
- [x] **b. Integer division by zero.** `(/ 1 0)` and `(% 1 0)` panic.
  - [x] Its panic kind is `division_by_zero`.
- [x] **c. Float division by zero.** IEEE 754: `(/ 1.0 0.0)` is `inf`,
  `(/ -1.0 0.0)` is `-inf`, and `(/ 0.0 0.0)` is `nan`. 8.3.3 and
  8.10.2.2 already handle them.

### 4.5 The edge cases of `%`, `pow` and `clamp`

- [x] **a. The sign of `%`.** The dividend's sign, for integers and
  floats: `(% -7 2)` is -1. It follows from §4.4a (§2.5).
- [x] **b. Integer `pow` with a negative exponent.** It cannot be written:
  `pow`'s exponent is a `u32`, so `(pow 2 -1)` is a compile error. A
  float's negative or fractional exponent goes through `powf`, so
  `(powf 2.0 -1.0)` is 0.5 (§2.6).
  - Rejected: a panic; truncating toward zero; a two-parameter trait
    (§2.6).
  - [x] The prelude declares two traits: `Pow`, with
    `pow : [T u32 -> T]`, implemented by every numerical type, and a
    float-only trait with `powf : [T T -> T]` (§2.6).
  - [x] `(pow 0 0)` and `(pow 0.0 0)` return 1, as Rust, Python and IEEE
    754 do, so `(pow x 0)` is 1 for every `x`.
  - [x] Overflow in `pow` panics (§2.1).
- [x] **c. `clamp` when b > c.** `(clamp 5 10 0)` panics, as Rust's does:
  b > c is a bug in the caller.
  - Rejected: keep 8.2.5's case rule (with b > c it never returns `a`,
    so its answer means nothing); swap the bounds (hides the mistake).
  - [x] Any NaN argument to `clamp`, a bound or the value, gives `nan`:
    `(clamp 5.0 nan 10.0)` is `nan`. The b > c check does not see a NaN
    bound, since every ordering with NaN is false (8.3.3).
    - Rejected: panic, as for b > c; follow 8.2.5's case rule, which
      would return `a` and ignore the bound.
    - Cost accepted: the result does not say which argument was NaN.

### 4.6 When a default value is evaluated

It can be seen when a default prints or panics. A default that uses an
earlier parameter (5.4.2.3) must run at each call, so the question is only
about defaults that use none.

- [x] Every default is evaluated at each call that leaves it out, after
  the given arguments, in parameter order (§4.3d).
  - Why: one rule, whatever the default uses. Values are immutable, so
    Python's shared-default trap cannot happen, and evaluating once would
    only save time.
  - Rejected: once, for a default that uses no parameter (two rules, and
    a default that prints would print only once).

### 4.7 What `ParseError` is

10.4 calls `(parse [u32] text)` and only matches `(Result.Error error = _)`,
so any declaration lets it run. What `parse` accepts was settled with it.

- [x] **a. Its shape.** An enum whose variants carry data: `Empty`,
  `Invalid` with `at`, the position of the first bad character, and
  `OutOfRange` (§2.7).
  - Rejected: a fieldless enum; a struct with a message; an opaque type
    (§2.7).
  - [x] `at` counts characters from 0. Everything `parse` accepts is
    ASCII (§2.8), so bytes and chars give the same number, and it does
    not wait on 11.7.5.
  - [x] `at` is a `u32`, as list indices are today. It changes with them
    if 11.3.11 moves indices to `usize`.
  - [x] No more data, to start: `Invalid` does not carry the bad
    character, since the caller has the input, and `OutOfRange` carries
    nothing, since the type gives the bounds.
- [x] **b. Its impls.** `PartialEq`, `Eq` and `Canonical`, so
  `(== e ParseError.Empty)` works. No `ToString`: display text is the
  program's choice, as for any enum, and the prelude owns no message
  wording.
- [x] **c. What `parse` accepts.** The literal syntax of 1.3.1 without
  suffixes, plus `inf`, `-inf` and `nan` for floats; no whitespace and no
  leading `+` (§2.8).
  - Rejected: plain decimal; lenient (§2.8).
- [x] **d. Which types it covers.** The numerical types, `bool` and
  `char`, so every primitive's `to_string` reads back except `string`'s,
  where `parse` would be the identity. `bool` reads `true` and `false`.
  `char` reads exactly one character, raw, as `to_string` writes it:
  `(parse [char] "c")` is `'c'`. A longer text gives `Invalid` at 1.
  - `char` input need not be ASCII, but `at` counts characters (a), so
    it still does not wait on 11.7.5.
  - Rejected: numbers only; also `string` (a parse that never fails).

### 4.8 Exit codes

A placeholder is enough to start. Command-line arguments, the rest of
11.8.2, stay open.

- [x] **a. When `main` returns.** 0.
- [x] **b. On a panic.** 101, as Rust uses, so a panic is told apart from
  a program's own failure codes later.
  - [x] An uncaught panic writes its kind, its message, and the file and
    line where it happened, to standard error.
  - [x] It is one line, file first, as a placeholder until 11.1.2 settles
    the wording of reports: `src/main.tsc:12: panic (overflow): <message>`.
    Compiler errors use the same layout, and editors make `file:line`
    clickable.
- [x] **c. A failed `tsc test`** (9.8.6, 11.1.2). 1 when any example
  fails, 0 otherwise.
- [x] **d. A program's own code.** Later, with command-line arguments
  and I/O (11.8.1, 11.8.2). Section 10 does not need it.

### 4.9 The text `to_string` produces

- [x] **a. Floats and the other primitive types.** A number's `to_string`
  is its canonical text (8.6.6, 8.10.2.2). So
  `(to_string (area shape))` in 10.3 is settled.
- [x] **b. What `debug` writes.** Canonical text, laid out, to standard
  error (8.9.4).
- [ ] **c. Containers, structs and enums.** Still open (11.7.4, 11.7.9).
  It does not block the interpreter: section 10 never turns a container
  or a program's own value into display text.

### 4.10 Whether `==` is structural

- [x] The built-in types have `==`, with `[List T]`, `[Option T]`,
  `[Result T E]` and `[Box T]` bounded on their type arguments. A
  program's struct or enum has it only from a hand-written impl, and no
  function type has it (8.3.2).
  - The interpreter can compare built-in values structurally, and call
    the program's impl otherwise.
  - Still open, and not blocking: automatic impls (11.7.9). Section 10
    never compares a value of its own types.

---

## 5. Constraints on runtime behaviour

The answers in §4 keep these properties, and later runtime design must
too. Runtime behaviour must be:

1. **Observable only through effects and failures.** Sharing and
   allocation cannot be seen (9.2.3). An answer must not make them
   visible, for example by running a define once or lazily in a way a
   program can tell apart other than through `print`, `debug` or a panic.
2. **The same in every build.** `tsc test` runs a dev build and checks
   its results. If a release build could return another value, a passing
   test would say nothing about it.
   - This requires that any check a dev build makes either stays in a
     release build or can never change a result.
3. **The same on every target**, except where the size types' width
   differs (3.1.6, 3.1.10).
4. **Never deciding what a call returns through a check.** A check may
   only panic, or warn, so that `+` stays a function (8.1.1).
5. **A panic with a kind for every runtime failure**, so that `panics:`
   (4.6.9.6) can name it. Each new failure adds a kind to the provisional
   list of 11.1.2.

The only parts still open, §4.9c and the automatic impls of §4.10, do not
block the interpreter, and are tracked in the spec (11.7.4, 11.7.9).

---

## Notes

- 2026-12-01, notes: started from §1 of `interpreter_prerequisites.md`.
  The float text of `to_string`, what `debug` writes, and `==` were
  already settled in the spec on 2026-11-30 (8.3.2, 8.6.6, 8.9.4,
  8.10.2.2), so they are recorded as resolved, not open.
- 2026-12-01, overflow: considered panic in every build, panic in dev and
  wrap in release, and always wrap. Chose panic in every build: dev and
  release builds return the same values, and `wrap` stays the explicit
  way to wrap. Saturating and wrapping adds will be added separately.
- 2026-12-01, defines: considered running them before `main` in
  dependency order, lazily on first use, and only at compile time. Chose
  before `main`: start-up is predictable and in one place, and it fits
  9.2.4.
- 2026-12-01, side effects in defines: considered allowing them,
  forbidding them, and allowing only panics. Chose allowing them: with no
  effect system, forbidding needs conservative call tracing that rejects
  correct programs. A lint that warns about a `print` or `debug` written
  directly in a define's value may come later.
- 2026-12-01, define cycles: considered a cautious compile error that
  follows calls, a compile error for direct cycles with a panic for the
  rest, and always a panic. Chose the compile error: it matches import
  and alias cycles, and needs no runtime check, at the cost of rejecting
  a reference in a branch that never runs at start-up.
- 2026-12-01, integer division: considered rounding toward zero, down,
  and Euclidean. Chose toward zero, with `%` a remainder: it is native,
  fits the `Remainder` trait, and matches float `%`. Floor and Euclidean
  forms will come as named functions.
- 2026-12-01, `pow`'s exponent: considered a `u32` exponent, the base's
  type with a panic, and the base's type truncating toward zero. Chose a
  mix: a `u32` exponent on integers, so a negative one cannot be written,
  and the base's type on floats, so fractional exponents work.
- 2026-12-01, declaring `pow`: considered a two-parameter trait
  `[Pow T E]`, two traits with two names, and deferring to the prelude.
  Chose two names: `pow : [T u32 -> T]` on every numerical type and
  `powf : [T T -> T]` on floats only. This replaces the float half of the
  entry above. Author: "make the performance gain visible!"
- 2026-12-01, `ParseError`: considered a fieldless enum of reasons, a
  struct with a message, and an enum whose variants carry data. Chose the
  enum with data: programs can match the reason and report where the
  input went wrong, and adding fields later would break them.
- 2026-12-01, what `parse` accepts: considered the literal syntax,
  plain decimal, and a lenient syntax. Chose the literal syntax, plus
  `inf`, `-inf` and `nan`: one number syntax for code and input, a round
  trip with `to_string`, and ASCII only, so `at` needs no string unit.
- 2026-12-01, defines in doc examples: considered running only the
  defines an example uses, every define, and every define with unchecked
  output. Chose only the defines it uses: examples stay self-contained,
  and the cycle analysis already finds them.
