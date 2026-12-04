# A built-in pair type

No product type is built in today. A function has one output (3.3.2),
so a function that returns two things defines a struct for them. `Pair`
appears throughout the spec, but only as a program's own struct, from the
examples of 7.2. The arrays work met the gap twice and designed around
it: `take` and `drop` replaced a `split` that returned a pair (8.7.7), and
`zip` takes a function instead of returning pairs (8.7.9.3). These notes
decide whether a pair type is built in, and if so, its shape, name, place
and impls.

A plain number, such as 3.3.2, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open.

## Decisions

Settled on 2026-12-04. Change them here if the plan changes.

| Topic | Decision |
| --- | --- |
| Built in, and where (§5.1a) | Yes, in the prelude, unqualified, as Option and Result are (3.7). Not in `std::`, and no general tuples. |
| Shape (§5.2a) | An ordinary generic struct, defined as if by `(struct [Pair A B] \|first : A second : B\|)`. Every struct rule applies; no special construction, patterns or text. |
| Length (§5.2b) | Pair only. Three or more parts use a named struct; larger built-ins wait on variadics (11.7.6). |
| Names (§5.3) | The type is `Pair`; its fields are `first` and `second`. |
| Spec place (§4) | A new section 3.9 Pair, after 3.8 Box. Nothing is renumbered. |
| Builder function (§5.4a) | Yes: a prelude generic function `[[forall A B] A B -> [Pair A B]]`, whose arguments settle A and B (7.4.4). |
| Constructor type arguments (§5.4b) | 11.7.13 stays open. Not decided by this plan. |
| Builder name (§5.4c) | `pair`, as in `(pair 1 "one")`. A local named `pair` warns (4.1.8). |
| split (§5.5a) | Added to 8.7 beside take and drop: `split [forall (N : usize) (M : usize) T] [Array T (+ N M)] -> [Pair [Array T N] [Array T M]]`, called as `(split [2] [3] a)`. |
| Map entries (§5.5b) | Left to the map design (3.6, 11.3.3), with `[Pair K V]` as a candidate. |
| zip (§5.5c) | Unchanged (8.7.9). Pairs come from passing the builder as f. |
| Impls (§5.6a) | As the other built-in generic types (8.3.2): PartialEq and Eq when A and B have them. Ordering and ToString wait with the other containers' (11.3.2, 11.7.3, 11.7.7). Canonical text is a struct's (8.10.2.5). |
| 7.2's example struct (§5.7a) | Renamed `Couple`, same shape. Every "Pair from 7.2" example uses Couple; 8.7.9.3 uses the built-in. |

Contents:

- §1 What is already fixed
- §2 What a built-in pair would give
- §3 What it would cost
- §4 What changes in the spec
- §5 Questions, most consequential first
- §6 Constraints

---

## 1. What is already fixed

From the spec and the arrays plan (commit 1e8e6a8):

- A function has exactly one output type (3.3.2). Two results need one
  type that holds both.
- Structs are nominal. Every field has a name (4.4.1.3), and a value is
  built by naming its fields (4.4.2.1): `(Point 1 2)` is an error.
- A generic constructor or accessor needs all of its type arguments
  (7.2.3, 7.2.4). A generic function may leave out the ones its arguments
  settle (7.4.4). Whether constructors follow that rule too is open
  (11.7.13).
- Top-level names are unique, the prelude's included (4.1.7, 11.8.5). A
  program that defines a name the prelude has gets an error, and a local
  with that name warns (4.1.8).
- The prelude is small and unqualified. Specialized structures live under
  `std::` and need `mod` (11.8.5). Moving a name between the two later
  breaks programs.
- The arrays work chose not to build in a pair: "Considered a built-in
  Pair and deferring both; chose `take` and `drop`, and a `zip` that takes
  a function, which need no new type." The `why:` lines of 8.7.7.2 and
  8.7.9.3 say so.
- A struct's canonical text is the code that builds it, with type
  arguments on a generic constructor (8.10.2.5). A built-in name has no
  path (8.10.2.6).
- Variadic functions are open (11.7.6). Automatic impls such as a
  structural `==` are open (11.7.1). The prelude's traits and their impls
  for the built-in types are open (11.7.7).
- Generic types are monomorphized (7.3.7). A pair holds its parts inline,
  like any struct, so it is not indirection (3.8.4).

---

## 2. What a built-in pair would give

```
(define div_rem = {fn |a : u32 b : u32 -> [Pair u32 u32]|
    (pair (/ a b) (% a b))})
(match (div_rem 7 2)
    (Pair first = q second = r) => ...)
(split [2] [3] five)     ; [Pair [Array i32 2] [Array i32 3]] (§5.5a)
```

- **Two results without a new struct.** A one-off result type no longer
  needs a definition, a doc (4.6.5) and a name.
- **One type everywhere.** Two libraries that each define `Pair` have two
  types that never meet without a conversion. A built-in one is shared.
- **Prelude signatures that return two things.** `split` (§5.5a), a map's
  entries (§5.5b), and later functions such as `partition` or `unzip`.
- **Impls decided once.** Equality is settled for one type in the
  prelude, as for the other built-in types (§5.6a). Each program's own
  pair would otherwise wait on automatic impls (11.7.1).

---

## 3. What it would cost

- **The name.** Every program loses `Pair`, and `pair` as a local
  without a warning (4.1.8). Programs written before it arrives
  break (4.1.7). That cost grows the longer it is deferred.
- **Meaningless field names.** The language names every field on purpose
  (4.4.1.3). In `[Pair u32 u32]` from `div_rem`, nothing says which part
  is the quotient. A struct `|quotient remainder|` documents itself.
- **Little gain without a short builder.** Under 7.2.3, building one is
  `(Pair [u32] [u32] first = q second = r)`. The short form people expect
  needs a builder function (§5.4a) or 11.7.13.
- **More prelude decisions.** Its ordering and its `to_string` (§5.6a)
  join the open lists of 11.7.3 and 11.7.7.
- **Spec rewrites.** `Pair` is the spec's running example of a generic
  struct (§4). Those examples move to another name, Couple (§5.7a).
- **Tuples, if wanted, cost much more.** Any length needs variadic
  generics (11.7.6) or a family of types. `[i32 string]` already reads as
  a type applied to an argument, so a tuple type needs new syntax.
  Positional access, `p.0`, would be a third meaning of `name.N`, after
  the list index (3.4.2) and the array index (3.5.2).

---

## 4. What changes in the spec

Pair is a prelude struct (§5.1a, §5.2a). The changes:

- A new section 3.9, after Box, gains Pair, defined as if by a struct,
  as Option and Result are in 3.7. Nothing is renumbered.
- 11.8.5's prelude list gains Pair and its builder (§5.4a, §5.4c).
- 7.2's example struct is renamed Couple (§5.7a). The examples that use
  it say "with Couple from 7.2" and write Couple, including `pair_up`'s
  output: 4.6.13, 4.8, 7.3, 7.4, 7.5.2, 7.5.3 (rule 10's cost line),
  7.5.7, 8.10.3 and 9.8. 8.7.9.3 uses the built-in instead (§5.5c).
- 8.7.7.2 and 8.7.9.3 lose their "no pair type is built in" reasons.
  8.7.9.3's example passes the builder as f (§5.5c). 8.7.7 gains `split`
  (§5.5a), and 3.5.1.5's list of array functions names it.
- 8.3.2's list of built-in types with == gains `[Pair A B]` (§5.6a).
  11.3.2, 11.7.3 and 11.7.7 name Pair beside the other containers.
- 11.3.3, on how a map is built and read, names `[Pair K V]` as a
  candidate for its entries (§5.5b).

---

## 5. Questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 5.1 Whether it is wanted, and where

- [x] **a. Built in at all, and where?** In the prelude, as Option and
  Result are (3.7), so prelude functions can return it. Not left out, not
  in `std::`, and no general tuples.

### 5.2 Shape

- [x] **a. An ordinary struct, or a special built-in?** An ordinary
  struct, as if by `(struct [Pair A B] |first : A second : B|)`. Every
  struct rule applies: construction by name (4.4.2), copying with `..`
  (4.4.4), accessors (4.4.3), constructor patterns (6.4) and canonical
  text (8.10.2.5). The field names are §5.3b.
- [x] **b. Only two, or more?** Pair alone. Three or more parts use a
  named struct. Larger built-ins wait on variadics (11.7.6).

### 5.3 Names

- [x] **a. The type's name.** `Pair`. A program that defines a top-level
  `Pair` gets an error (4.1.7).
- [x] **b. Field names.** `first` and `second`, as the 7.2 examples have
  them. They say only the order, which is all a pair knows.

### 5.4 Building one

- [x] **a. A builder function.** Yes: a prelude generic function of type
  `[[forall A B] A B -> [Pair A B]]`, as `pair_up` is in 7.3. Its type
  arguments are settled by its arguments (7.4.4), so `(pair 1 "one")`
  works without 11.7.13. It is how a pair is built in short (§5.4b).
- [x] **b. Resolve 11.7.13 with it?** No. 11.7.13 stays open, to be
  settled on its own. A constructor still takes all of its type
  arguments (7.2.3), and the builder (§5.4a) gives the short form.
- [x] **c. The builder's name.** `pair`, matching the type as `list` and
  `array` match List and Array. A local named `pair` warns (4.1.8).

### 5.5 Prelude functions that use it

- [x] **a. `split`.** Added beside `take` and `drop` (8.7.7):
  `split [forall (N : usize) (M : usize) T] [Array T (+ N M)] -> [Pair [Array T N] [Array T M]]`.
  As for take and drop, the input's length is an expression, so a call
  gives N and M: `(split [2] [3] a)`. It was dropped only for want of a
  pair type.
- [x] **b. Map entries.** Left to the map design (3.6, 11.3.3).
  `[Pair K V]` is a candidate there, beside an entry struct of its own,
  `|key value|`.
- [x] **c. `zip` returning pairs.** zip is unchanged (8.7.9). Passing
  the builder (§5.4a) as f, with its type arguments, as any generic
  function used as a value takes them (7.4.8), builds an array of pairs:
  `(zip xs ys pair [A] [B])`.

### 5.6 Impls

- [x] **a. Which traits, under what bounds?** The same as the other
  built-in generic types (8.3.2): PartialEq and Eq, each when A and B
  have it, as in
  `[forall A B with [PartialEq A] [PartialEq B]] [PartialEq [Pair A B]]`.
  No ordering yet: containers have none (8.3.4), and Pair gets it on the
  same terms when 11.7.7 decides it. ToString waits with the containers'
  (11.7.3). Canonical text is a struct's (8.10.2.5).

### 5.7 The spec's examples

- [x] **a. The example struct in 7.2.** Renamed `Couple`, keeping its
  shape: `(struct [Couple A B] |first : A second : B|)`. Every example
  that uses "Pair from 7.2" uses Couple instead (§4), so the examples
  stay about a program's own generic struct. 8.7.9.3's example is the
  exception: it passes the builder (§5.5c).

---

## 6. Constraints

Whatever is decided must keep:

1. **Every field named** (4.4.1.3). Pair is a struct (§5.2a), so its
   fields are named too.
2. **No implicit conversion** (3.1.3): a program's own pair struct and
   the built-in one never become each other without a call.
3. **A small prelude** (11.8.5): a name enters it only if common code
   needs it unqualified.
4. **The arrays decisions** (3.5, 8.7): `take`, `drop` and `zip` keep
   their meaning. A pair adds to them; it replaces none.

---

## Notes

- 2026-12-04, plan created after the arrays work (commit 1e8e6a8), which
  left the pair type out and designed `take`, `drop` and `zip` around it.
- 2026-12-04, §5.1a: a prelude struct, not leaving it out, not `std::`,
  and not general tuples. Interop and prelude signatures need one shared,
  unqualified type; as a struct it adds no rules; and adding a prelude
  name later breaks more programs than adding it now. Tuples would need
  variadics (11.7.6), new syntax, and unnamed fields.
- 2026-12-04, §5.4b: leave 11.7.13 open, not settle it as yes or no. It
  is a rule for every generic type, with effects on canonical text
  (8.10.2.5) and exceptions for Option.None and Result, so it gets its own
  decision; a builder function gives Pair its short form under 7.4.4
  today, and a later yes undoes nothing here.
- 2026-12-04, §5.6a: follow the other built-in generic types, not order
  pairs ahead of them, nor leave Pair without ==. 8.3.2 already states
  the rule; ordering containers is one question in 11.7.7, and Pair alone
  ordered would be an inconsistency to undo.
