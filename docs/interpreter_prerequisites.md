# What the spec needs before an interpreter

What has to be decided, and what has to be designed around, before an
interpreter can run programs. The lexer and grammar are settled (11.2), so a
tokenizer and parser can be built now. The evaluator cannot run programs
until the items in §1 are decided.

A plain number, such as 11.5.1, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open.

Contents:

- §1 Runtime decisions that block evaluation
- §2 What shapes the interpreter

---

## 1. Runtime decisions that block evaluation

Each item below changes what a running program does, so the interpreter
cannot pick a behaviour without picking a design.

- [ ] **The order in which a call evaluates its arguments** (11.5.1).
  - It can be seen whenever an argument prints or panics.
  - Leaning: left to right.
- [ ] **Overflow in `+`, `-` and `*`** (11.5.3): panic or wrap? Also what
  `ubig` does below 0, where `wrap` cannot help (8.6.4).
  - Every integer operation depends on this.
- [ ] **Integer `/` and division by zero** (11.5.4): does integer `/` round
  toward zero or down? What does division by zero do, for integers and
  for floats?
  - The hypothetical example in 8.3 assumes `(/ 0.0 0.0)` is NaN.
- [ ] **The edge cases of `%`, `pow` and `clamp`**:
  - the sign `%` gives for negative operands (11.5.5)
  - what integer `pow` does with a negative exponent (11.5.6)
  - what `(clamp a b c)` returns when b > c (11.5.7)
- [ ] **The text `to_string` produces** (11.7.4), for floats above all.
  - `print` takes only a string (8.9.1), so nearly every program goes
    through `to_string`. In 10.3, `(to_string (area shape))` turns an area
    into text.
  - What `debug` writes is open with it.
  - This is tied to the canonical text in `notes/test_stringification.md`.
- [ ] **What `ParseError` is** (11.3.5).
  - 10.4 calls `(parse [u32] text)`, so the Error side of its Result needs
    a type and a value.
- [ ] **When top-level defines are evaluated** (11.4.1, 11.4.2):
  - May a define's value have side effects, such as a print, and when do
    they run?
  - What does a cycle among defines do?
  - Together these set the order in which a program starts up.
- [ ] **When a default value is evaluated** (11.5.9): once, or at each
  call?
  - It can be seen when a default prints.
- [ ] **Whether `==` is structural** on structs, enums and lists (11.7.2).
  - `notes/test_stringification.md` proposes dropping the promise that
    `==` works on every type except functions (8.3.2), so this is still
    moving.
- [ ] **Exit codes** (11.8.2) when a program panics, and when `main`
  returns.
  - A placeholder, such as 0 for success and 101 for a panic, is enough to
    start.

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
