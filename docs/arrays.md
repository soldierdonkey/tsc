# Arrays

Value parameters are in the spec (7.6). The type that motivated them,
`[Array T N]`, a fixed-length array of N items of type T, is not designed
yet. Spec 11.3.5 lists it as open, and the examples of 7.6 that use it
are hypothetical. These notes settle what an array is, how it is built,
read and taken apart, and whether list indices move to usize (11.3.6).
Every question in §4 is settled; the Decisions table sums them up. The
design is in the spec as of 2026-12-04: 3.5, 6.5 and 8.7.

A plain number, such as 3.4.2, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 What is already fixed
- §2 The problem arrays must solve
- §3 What changes in the spec
- §4 Questions, most consequential first
- §5 Constraints on arrays

## Decisions

Settled on 2026-12-04. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Built in (§4.1a) | `[Array T N]` is a built-in type, as List is. The compiler knows its layout, N items of T in a row, and its core functions are built-ins. Conveniences may be prelude code over them. |
| Index type (§4.4a) | usize for lists and arrays. 3.4.1.2, `get` (8.7.2), `ParseError.at` (8.6.9) and every u32 index example change. 11.3.6 closes. |
| Zero length (§4.1b) | `[Array T 0]` is allowed and has exactly one value. Generic array functions need `[Lt 0 N]` only to read an item. |
| Shared operations (§4.1c) | Operations on both List and Array (`get`, `len`, `map`, ...) are methods of prelude traits with built-in impls for each, as `unbox` is of Unwrap (8.8.2). Trait names are working names (11.7.7). `get` becomes a method of one, so 8.7.2 changes. |
| Structural built-ins (§4.3a) | `head`, `rest`, `append`, `take` and `drop`, with the types in §4.3a. `take` and `drop` take both lengths as value arguments: `(take [2] [3] a)`. No `split`, since no pair type is built in. No `last` or `init` for now. |
| Through a List (§4.3b) | A fallback. `(to_list a)` gives a `[List T]` for list-only code. Whole-array work uses array-native operations that keep N (§4.3c). |
| Array-native operations (§4.3c) | `map`, `fold` and `zip`, as array impls of §4.1c traits (MapItems, Fold, Zip; working names). `zip` takes a function, `(zip xs ys f)`, since no pair type is built in. Their list impls come with 11.7.4. An indexed `map` can come later as prelude code. |
| First or default (§4.3d) | No `first_or`. A defaulting read is the open question of §4.5b, and a branch on a bound is 11.3.10. |
| Literal index (§4.5a) | `a.K` on an array needs `[Lt K N]`: computed for a concrete N, proved from the facts in scope (7.6.6) for a generic one, else a compile error. It returns T and never panics. |
| Patterns (§4.7a) | `(array p...)` with `..` as list patterns have (6.5): `..` binds nothing. The fixed items must fit N (`[Le k N]`), computed or proved (7.6.6), else a compile error, never a failed match. No pattern binds a sub-array; use `take` and `drop`. |
| From items (§4.2a) | `(array 1 2 3)`, a special built-in like `list` (8.7.1). N is the argument count. `(array [u8])` is the empty one. |
| Filled (§4.2b) | `(fill [N] x)` gives `[Array T N]`. |
| Computed (§4.2c) | `(build [N] f)` with `f : [usize -> T]` gives `[Array T N]`. `fill` may be prelude code over it. |
| From a list (§4.2d) | `(to_array [N] xs)` gives `[Option [Array T N]]`, Option.None when the length is not N. |
| Runtime read (§4.5b) | `(get a i)` returning `[Option T]` is the only runtime read. Whether lists and arrays get a panicking or defaulting read becomes an open question in 11.7. |
| Value-argument index (§4.5c) | `(at [I] a)` returns T, needing `[Lt I N]`, computed or proved (7.6.6). |
| Replace one item (§4.6a) | `(set a i x)` with a usize index returns `[Option [Array T N]]`, as `get`. `(set_at [I] a x)` returns `[Array T N]`, needing `[Lt I N]`, as `at`. |
| Impls (§4.8b) | Those List has: PartialEq, Eq and Canonical, each bounded on T and generic over every N, as `[forall T (N : usize) with [PartialEq T]] [PartialEq [Array T N]]`. |
| Spec placement (§3) | A new 3.5 Array, beside List. Map becomes 3.6, Option and Result 3.7, Box 3.8, and every reference to them is renumbered. Patterns join 6.5 ("list and array patterns") and the functions join 8.7 ("lists and arrays"), so sections 6 and 8 keep their numbers. |
| Size limit (§4.9a) | A warning (lint large_array, 4.7.3) where a concrete array type is over 64 KiB, suggesting a Box (3.7.1). No hard limit. |
| Uninhabited (§4.10a) | `[Array X N]` has a value if X does or N is 0. A generic N is assumed to allow one, as type parameters are. |
| Canonical text (§4.8a) | As code writes it (8.10.2.5): `(array 1 2 3)`, and `(array [u8])` for the empty one. |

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
rgb.1                    ; checked against 3 at compile time (§4.5a)
```

It also stores its items inline, with no heap buffer, so a small array
inside a struct costs no allocation.

---

## 3. What changes in the spec

Numbers below are today's. Expected:

- A new 3.5 Array, beside List (3.4). Map becomes 3.6, Option and Result
  3.7, and Box 3.8, and every reference to 3.5 to 3.7 is renumbered.
- 3.7.5 and 3.7.6 (3.8.5 and 3.8.6 after renumbering) gain arrays:
  inline like Option, and the uninhabited check (§4.10).
- Section 8 gains the array functions and the prelude traits shared
  with lists (§4.1c, §4.2, §4.3, §4.5, §4.6).
- Section 6 gains array patterns, beside list patterns (§4.7).
- 8.10.2 gains the canonical text of an array, and 8.3.2 and 8.10.1.4
  its impls (§4.8).
- 4.7.3 gains the lint large_array (§4.9).
- 8.7.2: `get` becomes a method of a prelude trait with impls for List
  and Array (§4.1c).
- 3.4.2 gains arrays: a literal index on an array is checked against N
  at compile time and never panics (§4.5a).
- 3.4.1.2, 8.7.2 and 8.6.9 change their index type from u32 to usize,
  and so does every example that indexes with a u32 (§4.4).
- 11.3.5 loses its array item, and 11.3.6 closes (§4.4).
- 11.7 gains an open question: should lists and arrays have a panicking
  or defaulting read beside `get` (§4.5b)?
- 11.9.9 goes: the 7.6 examples stop being hypothetical.

---

## 4. Questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 What an array is

- [x] **a. Built in.** `[Array T N]` is a built-in type, as List is. The
  compiler knows its layout, N items of T in a row. Its core functions are
  built-ins, so they can do what generic code cannot (§4.3).
  Conveniences may be prelude code over them.

  ```
  [Array u8 16]        ; known to the compiler
  ```
- [x] **b. Zero length is allowed.** `[Array T 0]` has exactly one value.
  Generic array functions need `[Lt 0 N]` only to read an item, so
  `append`, `map`, `take` and `drop` work for every N, an empty half
  included.

- [x] **c. Shared operations through traits.** An operation that both
  List and Array have, such as `get`, `len` or `map`, is a method of a
  prelude trait with a built-in impl for each, as `unbox` is a method of
  Unwrap (8.8.2). A program's own containers can implement them too.
  `get` stops being a plain generic function (8.7.2). The traits' names
  are working names (11.7.7).

  ```
  (trait [Get C T] given C  get : [C usize -> [Option T]])
  (impl [forall T] [Get [List T] T] ...)
  (impl [forall T (N : usize)] [Get [Array T N] T] ...)
  (trait [Map C F R] given C F  map : [C F -> R])
  (impl [forall T U (N : usize)] [Map [Array T N] [T -> U] [Array U N]] ...)
  ```

### 4.2 Building an array

- [x] **a. From items: `(array 1 2 3)`.** A special built-in like list
  (8.7.1): N is the count of arguments, so `[Array i32 3]`. `(array [u8])`
  is the empty one. It cannot be passed as a value (8.1.4).
- [x] **b. Filled: `(fill [N] x)`.** It gives `[Array T N]`, where N may
  be a parameter. With a literal, `(fill [4] 0)`.
- [x] **c. Computed: `(build [N] f)`.** With `f : [usize -> T]`, as
  `(build [N] {fn |i : usize -> T| ...})`. It is the general form, and
  `fill` may be prelude code over it.
- [x] **d. From a list: `(to_array [N] xs)`.** It returns
  `[Option [Array T N]]`, Option.None when the length is not N. It is the
  explicit way back from a list (constraint 3), the mirror of `to_list`.

### 4.3 Taking an array apart in generic code

Generic code cannot recurse on N (§1), so every way to take an array apart
is a built-in or goes through a List.

- [x] **a. Structural built-ins: head, rest, append, take, drop.** With
  these types:

  ```
  head   [forall T (N : usize) with [Lt 0 N]] [Array T N] -> T
  rest   [forall T (N : usize) with [Lt 0 N]] [Array T N] -> [Array T (- N 1)]
  append [forall T (N : usize) (M : usize)] [Array T N] [Array T M] -> [Array T (+ N M)]
  take   [forall (N : usize) (M : usize) T] [Array T (+ N M)] -> [Array T N]
  drop   [forall (N : usize) (M : usize) T] [Array T (+ N M)] -> [Array T M]
  ```

  `take` and `drop` take `(+ N M)` in an input. That is settling through
  an expression (7.4.7), so a call gives N and M, first in the forall
  list: `(take [2] [3] a)`. They cut anywhere, and avoid the chain that
  fails with `rest` (7.6.3.2). They replace the `split` first decided,
  which returned a pair, because no pair type is built in (`Pair` is a
  program struct in the 7.2 examples). `head` and `rest` keep the
  examples of 7.6 valid. `last` and `init` can come later as prelude
  code.
- [x] **b. Through a List is a fallback.** `(to_list a)` gives a
  `[List T]`, so any list code works on an array, at the cost of a heap
  buffer and the length in the type. Whole-array work goes through
  array-native operations that keep N (§4.3c), through the traits of
  §4.1c.
- [x] **c. Array-native operations: map, fold, zip.** They come with
  arrays, as array impls of the §4.1c traits (§4.3b), with the working
  names MapItems, Fold and Zip. The trait of `map` cannot be named Map,
  the type of 3.6. Their list impls come with the list operations
  (11.7.4).

  ```
  (map a f)               ; [Array U N]
  (fold a 0 + [i32])      ; U, no length
  (zip xs ys f)           ; f : [A B -> C], gives [Array C N]
  ```

  `zip` takes a function, since no pair type is built in; a program that
  wants pairs passes one that builds its own. An indexed `map` can come
  later as prelude code over these and `build` (§4.2c).
- [x] **d. No `first_or`.** It is the case 7.6.6.3 shows cannot be
  written generically. A defaulting read is the open question of §4.5b,
  and choosing a branch by a bound at compile time is 11.3.10.

### 4.4 Index type

- [x] **a. usize for every index (11.3.6).** Lists and arrays both index
  by usize. An array's length, its indices and `(value_of [N])` share a
  type, and a list can fill the memory. Lists indexed by u32 until now
  (3.4.1.2), so `get` (8.7.2), `ParseError.at` (8.6.9) and every `1_u32`
  index change.

  ```
  (get xs i)                        ; i : usize, for a list or an array
  (if (< i (value_of [N])) ...)     ; i : usize, no cast
  ```

### 4.5 Reading an item

- [x] **a. A literal index is checked at compile time.** `a.K` needs
  `[Lt K N]`: computed for a concrete N, and proved from the facts in
  scope (7.6.6.2) for a generic one. Otherwise it is a compile error, not
  the panic of 3.4.2.2. It returns T and never panics.

  ```
  (let rgb = (array [u8] 1 2 3))
  rgb.2                ; returns: 3
  rgb.3                ; error: 3 is not less than 3
  {fn [forall (N : usize)] |a : [Array u8 N] -> u8| a.0}
      ; error: [Lt 0 N] is not proved
  {fn [forall (N : usize) with [Lt 0 N]] |a : [Array u8 N] -> u8| a.0}   ; ok
  ```
- [x] **b. Runtime index: `get` only.** `(get a i)` through the Get
  trait (§4.1c), with a usize index, returns `[Option T]`, as for lists.
  It is the only runtime read. Whether lists and arrays should also have
  a panicking or defaulting read, such as `(get_or a i d)`, becomes an
  open question in 11.7.
- [x] **c. Index as a value argument: `(at [I] a)`.** With I a value
  parameter and `[Lt I N]` computed or proved (7.6.6), it returns T and
  never fails. It is the total read for a generic index, which a literal
  index cannot be.

  ```
  {fn [forall T (N : usize) (I : usize) with [Lt I N]] |a : [Array T N] -> T|
      (at [I] a)}
  ```

### 4.6 Changing an item

- [x] **a. Replace one item: `set` and `set_at`.** Values are immutable
  (4.1.1), so each returns a new array. They mirror the reads:
  `(set a i x)` with a runtime usize index returns `[Option [Array T N]]`,
  Option.None when i is out of range, as `get` does. `(set_at [I] a x)`
  returns `[Array T N]`, needing `[Lt I N]`, as `at` does. Neither panics.

### 4.7 Patterns

- [x] **a. Array patterns, as list patterns.** `(array p...)` matches
  an array item by item, and `..` matches zero or more items and binds
  nothing, with the rules of 6.5. The pattern's k fixed items must fit,
  `[Le k N]`: computed for a concrete N, proved (7.6.6) for a generic
  one, and otherwise a compile error. A length never makes an array
  pattern fail at run time. Without `..`, `(array a b c)` matches exactly
  an `[Array T 3]`. No pattern binds a sub-array; `take` and `drop` do
  that (§4.3a).

  ```
  (match rgb (array 255 _ _) => "red-ish"  (array _ ..) => "other")   ; exhaustive
  {fn [forall (N : usize) with [Lt 1 N]] |a : [Array u8 N] -> u8|
      (match a (array x y ..) => (+ x y))}                           ; ok: [Le 2 N] proved
  (match rgb (array a b c d) => a)    ; error: 4 items, rgb has 3
  ```

### 4.8 Text and traits

- [x] **a. Canonical text: `(array 1 2 3)`.** As code writes it
  (8.10.2.5), with `(array [u8])` for the empty one, so the text rebuilds
  the value.
- [x] **b. Built-in impls: those List has.** PartialEq, Eq and Canonical,
  each bounded on T and generic over every N (8.3.2, 8.10.1.4):
  `[forall T (N : usize) with [PartialEq T]] [PartialEq [Array T N]]`.

### 4.9 Large arrays

- [x] **a. A lint over 64 KiB.** An array is inline, so
  `[Array u8 1000000]` in a let is a megabyte inline. A concrete array
  type over 64 KiB is a warning (lint large_array, 4.7.3) that suggests a
  Box, which puts it on the heap (3.7.1). There is no hard limit.

### 4.10 Uninhabited types

- [x] **a. The check of 3.7.6.** `[Array X 0]` always has a value.
  `[Array X N]` has one if X does, or if N is 0. A generic N is assumed
  to allow one, as type parameters are, since it may be 0 (§4.1b).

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
- 2026-12-04, §4.1a: built in, not a library type over an "N items
  inline" primitive. The primitive would be the array under another name,
  and library code would need a way to take it apart that the language
  lacks (§1).
- 2026-12-04, §4.4a: usize for lists and arrays, not u32 for both or
  usize for arrays only. One index type that matches `(value_of [N])`
  with no cast, and a list is not capped at 2^32 items. The spec is the
  only code to change.
- 2026-12-04, §4.1b: zero length allowed, not forbidden. Forbidding it
  would put `[Lt 0 N]` on every generic array function and its callers,
  and a type header has no bounds, so a field could not enforce it.
- 2026-12-04, §4.1c (inferred): operations shared by List and Array are
  prelude trait methods, not separate names per container or special
  built-ins that cannot be passed. Traits are already how built-ins span
  types (Add, Unwrap), and `given` with value-parameter outputs covers
  `map`.
- 2026-12-04, §4.3a: head, rest, append and split, not split and append
  alone, the 7.6 set alone, or with last and init too. `split` is the
  general cut and avoids the 7.6.3.2 chain failure, and head, rest and
  append keep 7.6 as written. last and init can be added later.
- 2026-12-04, §4.3b: lists are a fallback, not the main way. Going
  through a list loses N at the first transform, and getting it back
  costs an Option, which undoes §2.
- 2026-12-04, §4.5a: a literal index is always checked at compile time,
  not a panic as for lists, nor checked only for a concrete N. It is the
  payoff of N in the type, and 7.6.6 already gives the proofs.
- 2026-12-04, §4.7a: array patterns as list patterns, with the length
  checked at compile time. Not exact length only, not a `..` that binds
  a sub-array, and not no patterns. It needs nothing new to learn, never
  makes a length expression, and `split` already binds sub-arrays. A
  binding `..` can be added later.
- 2026-12-04, §4.3c: map, fold and zip, not map and fold alone, nor with
  zip_with and an indexed map too. Generic code cannot write any of the
  three itself (zip cannot be built from `get`, which returns an Option),
  and zip is the motivating example of §2.
- 2026-12-04, into the spec: new entry 3.5 Array (old 3.5 to 3.7
  renumbered to 3.6 to 3.8), array patterns in 6.5, the functions in 8.7
  "lists and arrays" (8.7.3 to 8.7.9), with matching edits in 2.3.3,
  3.4, 3.8.4 to 3.8.6, 4.7.3, 7.6, 8.1.4, 8.3.2, 8.6.9, 8.10, 11.3, 11.7,
  11.8.5 and 11.9, and the index type moved to usize throughout. While
  writing it, `split` and the pair-returning `zip` met a gap: no pair
  type is built in. Considered a built-in Pair and deferring both; chose
  `take` and `drop`, and a `zip` that takes a function, which need no new
  type. 10.5's own `fold` is renamed `fold_list`, since `fold` is now a
  prelude name. 11.3.6 closed, so 11.3.7 to 11.3.10 became 11.3.6 to
  11.3.9; 11.7.15 is the new open question on panicking or defaulting
  reads.
