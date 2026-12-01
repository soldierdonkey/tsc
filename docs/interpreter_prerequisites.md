# What the spec needs before an interpreter

What has to be decided, and what has to be designed around, before an
interpreter can run programs. The lexer and grammar are settled (11.2), so a
tokenizer and parser can be built now. The items in §1 blocked the
evaluator, and are now decided.

A plain number, such as 11.5.1, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open.

Contents:

- §1 Runtime decisions that block evaluation
- §2 What shapes the interpreter

---

## 1. Runtime decisions that block evaluation

Each item below changes what a running program does, so the interpreter
could not pick a behaviour without picking a design. All are now settled
in the spec. The reasoning is in `runtime_decisions.md`.

- [x] **The order in which a call evaluates its arguments**: the callee,
  then the arguments left to right; other forms as written (5.2.1).
- [x] **Overflow**: an integer result that does not fit panics with kind
  `overflow`, in every build, `ubig` below 0 included. A float result
  gives `inf` or `-inf` (8.2.8).
- [x] **Integer `/` and division by zero**: `/` rounds toward zero.
  Integer division by zero panics with kind `division_by_zero`, and float
  division follows IEEE 754 (8.2.4).
- [x] **The edge cases of `%`, `pow` and `clamp`**: `%` takes the sign of
  its first operand (8.2.4). `pow`'s exponent is a `u32`, and `powf`
  takes a float exponent (8.2.9). `clamp` panics with kind `bad_bounds`
  when b > c, and returns `nan` for a NaN (8.2.5).
- [x] **The text `to_string` produces**: a number's canonical text
  (8.6.6, 8.10.2.2). `debug` writes canonical text (8.9.4). Containers
  stay open (11.7.4), and section 10 does not need them.
- [x] **What `ParseError` is**: an enum of `Empty`, `Invalid` with `at`,
  and `OutOfRange` (8.6.9). `parse` reads the literal syntax (8.6.5).
- [x] **When top-level defines are evaluated**: once, before `main`, in
  dependency order. Side effects are allowed, and a cycle is a compile
  error (4.2.4 to 4.2.6).
- [x] **When a default value is evaluated**: at each call that leaves it
  out (5.4.2.4).
- [x] **Whether `==` is structural**: the built-in types have it, and a
  program's types only from a hand-written impl (8.3.2). Automatic impls
  stay open (11.7.9), and section 10 does not need them.
- [x] **Exit codes**: 0 when `main` returns, 101 on a panic, and 1 from a
  failed `tsc test` (9.1.2, 9.8.6).

---

## 2. What shapes the interpreter

These are not gaps in the spec. They follow from how the language is typed,
and they change how the interpreter has to be built.

### 2.1 A type pass comes before evaluation

The language is typed in ways that change what a program does at run time:

- An unsuffixed literal takes its type from where it is written (5.1.1). So
  `300` is an error where a `u8` is expected, and the literal's type
  decides when arithmetic on it overflows.
- `(zero [T])`, `(parse [u32] s)` and `(as [T] x)` choose their impl from a
  type argument, not from a value (7.4.8, 8.6.1). Nothing in the values at
  run time records that type.

A purely dynamic interpreter would get both wrong. At least literal types
and type arguments must be resolved before evaluation. Either type-check
first, or carry the types through evaluation at run time.

### 2.2 The built-in traits can be hard-coded for now

The prelude's traits are not designed yet (8.1.3, 11.7.8). Section 8 still
gives each built-in a working signature and lists the types that implement
it. So the interpreter can dispatch `+`, `==`, `as` and the other
built-ins on the primitive types directly, and add a program's own impls
(7.5.3) later.

### 2.3 Automatic impls are unsettled

Automatic impls are not designed yet (11.7.9). Until they are, `==` and
`to_string` on a program's own structs and enums have no defined
behaviour. The programs in section 10 never compare or print a value of
their own types, so they can run without automatic impls. Any program that
does needs them.
