# Arrays

Value parameters are in the spec (7.6). The type that motivated them,
`[Array T N]`, a fixed-length array of N items of type T, is not designed
yet. Spec 11.3.5 lists it as open, and the examples of 7.6 that use it
are hypothetical. These notes settle what an array is, how it is built,
read and taken apart, and whether list indices move to usize (11.3.6).

A plain number, such as 3.4.2, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 What is already fixed
- §2 The problem arrays must solve
- §3 What changes in the spec
- §4 Questions, most consequential first
- §5 Constraints on arrays

---

## 1. What is already fixed

These come from `docs/value_parameters.md` and the spec, and are not
reopened here.

- `[Array T N]` takes a type T and a value parameter N of kind usize
  (7.6.1).
- An array is inline, with a fixed size. It is not indirection (3.7.4), so
  `[Array [Tree T] 2]` inside Tree is an error, as `[Option [Tree T]]` is
  (3.7.5).
- Its length is read with `(value_of [N])` (8.1.7). A `len` for arrays is
  library code over it.
- Generic code may use `(- N 1)` only under a bound such as `[Lt 0 N]`
  (7.6.4.2). A runtime test never adds a bound (7.6.6.3), and recursion
  that shrinks N is rejected (7.2.5, 7.3.8). So generic code cannot take
  an array apart one item at a time by itself. This plan must give it a
  way (§4.3).
- `(- (+ N M) 1)` is not one expression (7.6.3.2), so some chains of
  calls fail in generic code. Built-ins whose output stays one expression
  avoid that.

---

## 2. The problem arrays must solve

A `[List T]` has a length known only at run time. Reading an item returns
an Option (8.7.2), or panics on a literal index out of range (3.4.2.2).
Two lists of equal length cannot say so in their types.

An array puts the length in the type:

```
{fn zip [forall A B (N : usize)]
    |xs : [Array A N] ys : [Array B N] -> [Array [Pair A B] N]| ...}
    ; the lengths are equal, by the type
(let rgb : [Array u8 3] = ...)
rgb.1                    ; checked against 3 at compile time?
```

It also stores its items inline, with no heap buffer, so a small array
inside a struct costs no allocation.

---

## 3. What changes in the spec

Depends on §4. Expected:

- A new entry in section 3 for the type, beside List (3.4).
- 3.7.5 and 3.7.6 gain arrays: inline like Option, and the uninhabited
  check (§4.10).
- Section 8 gains the array functions (§4.2, §4.3, §4.6).
- Section 6 gains array patterns, if any (§4.7).
- 8.10.2 gains the canonical text of an array (§4.8).
- 11.3.5 loses its array item, and 11.3.6 closes (§4.4).
- 11.9.9 goes: the 7.6 examples stop being hypothetical.

---

## 4. Questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 What an array is

- [ ] **a. Built in or library.** Is `[Array T N]` a built-in type, as
  List is, or a library type built on something smaller?
  - Built in: the compiler knows its layout, N items of T in a row. Its
    functions are built-ins, so they can do what generic code cannot
    (§4.3).
  - Library: it would need a primitive for "N items inline", which is the
    same thing under another name, plus a way for library code to take it
    apart that this language lacks (§1).

  ```
  [Array u8 16]        ; either way, the type is written the same
  ```
- [ ] **b. Zero length.** Is `[Array T 0]` allowed? It has exactly one
  value, and generic code over N meets it anyway. Forbidding it would need
  `[Lt 0 N]` on every generic array function.

### 4.2 Building an array

- [ ] **a. From items.** How is an array written out? Options:
  - `(array 1 2 3)`, a special built-in like list (8.7.1): N is the count
    of arguments, so `[Array i32 3]`. `(array [u8])` is the empty one.
  - list syntax with an annotation: `(let a : [Array i32 3] = (list 1 2 3))`.
    That breaks 7.4.7: an annotation never settles a type.
- [ ] **b. Filled.** How is an array of N copies written, where N may be a
  parameter? `(fill [N] x)` gives `[Array T N]`. With a literal,
  `(fill [4] 0)`.
- [ ] **c. Computed.** Is there an array built from its index,
  `(build [N] {fn |i : usize -> T| ...})`? It is the general form, and
  `fill` is a case of it.
- [ ] **d. From a list.** `(to_array [N] xs)` returns
  `[Option [Array T N]]`, Option.None when the length is not N. Is it
  wanted, and under what name?

### 4.3 Taking an array apart in generic code

Generic code cannot recurse on N (§1), so every way to take an array apart
is a built-in or goes through a List.

- [ ] **a. Which structural built-ins exist?** Candidates, with their
  types:

  ```
  head   [forall T (N : usize) with [Lt 0 N]] [Array T N] -> T
  rest   [forall T (N : usize) with [Lt 0 N]] [Array T N] -> [Array T (- N 1)]
  append [forall T (N : usize) (M : usize)] [Array T N] [Array T M] -> [Array T (+ N M)]
  split  [forall T (N : usize) (M : usize)] [Array T (+ N M)] -> [Pair [Array T N] [Array T M]]
  ```

  `split` takes `(+ N M)` in an input. That is settling through an
  expression (7.4.7), so its call would give N and M: `(split [2] [3] a)`.
- [ ] **b. Through a List.** `(to_list a)` gives a `[List T]`, so any list
  code works on an array, at the cost of a heap buffer and the length in
  the type. Is this the main way, or a fallback?
- [ ] **c. Map and fold.** `(map a f)` keeps N: `[Array U N]`. A fold
  needs no length in its output. Do these come with arrays, or with the
  list operations (11.7.4)?
- [ ] **d. "First or default".** A built-in `first_or`, or nothing beyond
  `(get a 0)` (§4.5)? It is the case 7.6.6.3 shows cannot be written
  generically.

### 4.4 Index type

- [ ] **a. usize or u32 for indices (11.3.6).** Lists index by u32 today
  (3.4.1.2), and `get`'s index is a u32 (8.7.2). An array's length is a
  usize (7.6.1.2).
  - usize for both: an array's length and its indices share a type, and a
    list can fill the memory. `get`, `ParseError.at` (8.6.9) and every
    `1_u32` index change.
  - u32 for both: no change to lists, but `(value_of [N])` is a usize, so
    comparing an index with an array's length needs a cast.
  - usize for arrays, u32 for lists: no change to lists, and two index
    types in the language.

### 4.5 Reading an item

- [ ] **a. Literal index.** Is `a.3` checked against N at compile time,
  an error instead of the panic of 3.4.2.2? With a generic N, `a.0` would
  need `[Lt 0 N]` in scope.

  ```
  (let rgb : [Array u8 3] = (array 1 2 3))
  rgb.3                ; error: 3 is not less than 3?
  {fn [forall (N : usize)] |a : [Array u8 N] -> u8| a.0}
      ; error: [Lt 0 N] is not proved?
  ```
- [ ] **b. Runtime index.** `(get a i)` returning `[Option T]`, as for
  lists. Is that the only runtime read?
- [ ] **c. Index as a value argument.** `(at [I] a)` with I a value
  parameter and `[Lt I N]` proved, so it never fails. Wanted, or does the
  literal index of a. cover it?

### 4.6 Changing an item

- [ ] **a. Replace one item.** Values are immutable (4.1.1). Is there
  `(set a i x)`, returning a new array, and with what index (§4.4, §4.5)?
  A literal or value-argument index can be checked at compile time, and
  a runtime one returns an Option or panics.

### 4.7 Patterns

- [ ] **a. Array patterns.** Is there an array pattern, as list has (6.5)?
  `(array a b c)` would match exactly an `[Array T 3]`, so a match on a
  concrete length is exhaustive. Does a `..` form exist, and what length
  does its rest get?

### 4.8 Text and traits

- [ ] **a. Canonical text.** `(array 1 2 3)`, with `(array [u8])` for the
  empty one, so the text rebuilds the value (8.10.2.5)? It depends on
  §4.2a.
- [ ] **b. Built-in impls.** Which prelude traits does `[Array T N]`
  implement, and under what bounds? Likely PartialEq, Eq and Canonical
  when T does, as generic impls over every N.

### 4.9 Large arrays

- [ ] **a. Size limits.** An array is inline, so `[Array u8 1000000]` in
  a let is a megabyte inline. Is there a limit, a lint, or nothing? A Box
  around it puts it on the heap (3.7.1).

### 4.10 Uninhabited types

- [ ] **a. The check of 3.7.6.** `[Array X 0]` always has a value.
  `[Array X N]` has one if X does, or if N is 0. For a generic N, is it
  assumed to have a value, as type parameters are?

---

## 5. Constraints on arrays

Whatever is decided must keep:

1. **The rules of value parameters** (7.6): no new operators, no
   expressions in bounds or impl inputs, and no new exception to 7.3.6.
2. **Inline storage**: an array is never indirection (§1).
3. **No implicit conversion** (3.1.3): a list never becomes an array, or
   an array a list, without a call.
4. **Annotations never settle types** (7.4.7): a constructor's N comes
   from its arguments or a value argument.
5. **Finite under monomorphization** (7.3.8): no built-in lets generic
   code recurse on N.

---

## Notes

- 2026-12-03, plan created from `docs/value_parameters.md` §4.8a and
  §4.8c, with spec 11.3.5 and 11.3.6.
