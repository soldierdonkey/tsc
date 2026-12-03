# Integers of any width

The fixed-size integer types are u8 to u256 and i8 to i256, in powers of
two (3.1.4). With value parameters (7.6), a type could take its width as
a number: `[u N]` and `[i N]`, such as `[u 24]` for a 24-bit color or
`[u 12]` for a 12-bit sensor reading. Spec 11.3.5 lists this as open.
These notes decide whether such types exist, and if so, how they relate
to the existing types, how they widen, and what arithmetic does to their
width.

A plain number, such as 3.1.4, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical,
including the names `u` and `i` (§4.2).

Contents:

- §1 What is already fixed
- §2 What the types would give
- §3 What changes in the spec
- §4 Questions, most consequential first
- §5 Constraints

---

## 1. What is already fixed

From `docs/value_parameters.md` and the spec:

- A width is a value parameter of kind usize (7.6.1), with Lt and Le as
  its only bounds (7.6.5).
- A type header takes no bounds (7.5.4.3). So a generic `[u N]` cannot
  require `[Le N 256]` in its header. The limit on N must come from
  elsewhere (§4.3).
- An impl's output may hold an expression (7.5.3.12), so a widening add
  can be a trait with given whose output is `[u (+ N 1)]`. That was the
  use case that reopened impl outputs. A written expression never nests
  (7.6.2.3), so `[u (+ (max N M) 1)]` cannot be written (§4.7a).
- `+` overflow in a type is caught at the concrete call (7.6.4.4), and
  `-` needs a bound (7.6.4.2).
- An unsigned kind is the only numeric kind (7.6.1.2). A signed width
  would still be a usize N: `[i N]` is signed in its values, not in N.

---

## 2. What the types would give

```
(struct Pixel |r : [u 5] g : [u 6] b : [u 5]|)   ; a 16-bit color
{fn add_wide [forall (N : usize)] |a : [u N] b : [u N] -> [u (+ N 1)]| ...}
    ; a sum that can never overflow, by its type
(as [[u 32]] x)           ; with x : [u 24]; widens, since 24 < 32
```

- Exact widths for hardware registers, file formats and protocols.
- Arithmetic that grows its width instead of overflowing, checked by the
  type.
- One generic definition over every width, instead of one impl per
  existing type.

---

## 3. What changes in the spec

Depends on §4. Expected, if the types are wanted:

- 3.1 gains the types, their ranges and their storage (§4.5).
- 1.3.1 gains their literal suffixes, if any (§4.4).
- 8.6 gains their casts: Widen impls under Lt (§4.6).
- 8.2 gains widening arithmetic, if any (§4.7).
- 4.1.7 gains their names as built-in names (§4.2).
- 11.3.5 loses its integer item.

---

## 4. Questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 Whether they are wanted

- [ ] **a. Wanted at all?** Options:
  - Yes, as built-in generic types `[u N]` and `[i N]`.
  - Not now: 11.3.5 keeps them open, and nothing changes. Exact widths
    stay a struct around a wider type, with masking done by hand.
  - Only the widening arithmetic (§4.7) over the existing types, with no
    new types.

### 4.2 Names

- [ ] **a. What are they called?** `[u N]` and `[i N]` mirror u8 and i8,
  but every built-in name is a top-level name (4.1.7), and a local that
  hides one warns (4.1.8). `(let i ...)` is the most common loop index, so
  a built-in `i` would warn in almost every program. Options:
  - `[u N]` and `[i N]`, accepting the warning, or exempting them;
  - `[uint N]` and `[int N]`;
  - `[UInt N]` and `[Int N]`, PascalCase like a program's types, though
    the primitive types are lowercase (3.1.1).

### 4.3 Which widths, and where N is checked

- [ ] **a. The allowed widths.** 1 to 256, matching u256 and i256? Any
  width, with ubig and ibig only for unbounded values? Is width 0 allowed
  for `[u 0]`, which holds only 0? `[i 1]` holds -1 and 0.
- [ ] **b. Where a bad width is caught.** A type header has no bounds
  (§1), so `[forall (N : usize)] [u N]` is legal in a signature. Options:
  - At the concrete use, like `+` overflow: `[u 300]` is an error where
    the numbers become concrete, a second exception to 7.3.6.
  - Every generic use states the bound: `[forall (N : usize) with
    [Lt 0 N] [Le N 256]]`, enforced as the bound a built-in type needs.
    This is a bound on a type's parameters, which 7.5.4.3 has none of.
  - Any N up to the usize range, so nothing needs checking, and storage
    grows with N.

### 4.4 Relation to the existing types

- [ ] **a. Is u8 the same type as `[u 8]`?** Options:
  - The same type: u8 is another spelling of `[u 8]`, built in. Every
    impl on `[u N]` covers u8. It is not an alias (4.8), since a suffix
    never names one (4.8.9) and 5_u8 must keep working.
  - Distinct types, with Widen between them: `[u 8]` and u8 never meet
    without a cast. No existing rule changes.
- [ ] **b. Literal suffixes.** Is there a suffix for every width, as in
  5_u24? The lexer would accept `u` or `i` followed by digits, and 1.3.1.6
  would change from a fixed list. Without one, a literal gets its type
  from where it is used (5.1.1), or through a cast.

### 4.5 Storage

- [ ] **a. Size in memory.** Is `[u N]` stored in N rounded up to whole
  bytes, or to the next power of two, as hardware handles best? Are
  fields ever packed to the bit, so that Pixel is 16 bits? Packing would
  change how every struct is laid out.
- [ ] **b. Arithmetic.** Each operation on `[u N]` runs at the storage
  width and checks against 2^N - 1, panicking on overflow (8.2.8). Wrap
  (8.6.4) wraps at 2^N. Is that the rule?

### 4.6 Widening

- [ ] **a. Widen impls.** `[u M]` is wider than `[u N]` when `[Lt N M]`,
  and `[i M]` than `[u N]` under the same bound. The identity impl
  `[Widen [u N] [u N]]` does not overlap, since `[Lt N N]` cannot hold
  (7.6.6.7). Is that the set? How do they meet the existing family order
  of 8.6.2 (§4.4a)?

  ```
  (impl [forall (N : usize) (M : usize) with [Lt N M]] [Widen [u M] [u N]] ...)
  ```

### 4.7 Arithmetic that grows its width

- [ ] **a. Which widening operations exist?** Candidates, as prelude
  traits with given (7.5.1.10) whose outputs hold expressions
  (7.5.3.12):

  ```
  add_wide  [u N] [u M] -> [u (+ (max N M) 1)]
  mul_wide  [u N] [u M] -> [u (+ N M)]
  ```

  `(+ (max N M) 1)` nests, so add_wide's output must be written with one
  operator. Options: a new parameter for it, a bound that settles it, or
  only same-width adds, `[u N] [u N] -> [u (+ N 1)]`.
- [ ] **b. Signed results.** `sub_wide` on unsigned values goes negative.
  Does it return `[i (+ N 1)]`, or is it left out?

### 4.8 The rest

- [ ] **a. Bitwise.** Do `[u N]` and `[i N]` implement Bits (8.5.3), with
  shifts at width N?
- [ ] **b. Text.** A value's canonical text is its number with no suffix
  (8.10.2.1), whatever its type. Is the type written `[u 24]` in errors
  and in function text, or u24?

---

## 5. Constraints

Whatever is decided must keep:

1. **The rules of value parameters** (7.6): no new operators, and no
   expressions in bounds or impl inputs.
2. **Every existing program** (3.1.4, 1.3.1): u8 to u256, i8 to i256 and
   their suffixes keep their meaning.
3. **The same results on every target** (3.1.6): a fixed width behaves
   the same everywhere, emulated where the hardware lacks it.
4. **No implicit conversion** (3.1.3): widths change only through a cast
   or a widening operation whose type says so.

---

## Notes

- 2026-12-03, plan created from `docs/value_parameters.md` §4.8b and spec
  11.3.5.
