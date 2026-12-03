# Functional dependencies

To do. A trait parameter that appears only in a method's output is settled
only by a type argument (7.4.8). So `[Add L R Out]` would need `[Out]` on
every call (11.7.11), and a trait over `[Box T]` cannot name `T` without a
second, output-only parameter (8.8.3). Traits have no associated
types or constants (7.5.1.3). These notes record the plan to add
**functional dependencies** instead: a trait names the parameters that
decide the rest, and impl lookup settles the rest.

A plain number, such as 7.5.6.3, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 The model, as decided
- §2 Decisions and their reasoning
- §3 What changes in the spec
- §4 Open questions, most consequential first
- §5 Constraints on functional dependencies

## Decisions

Settled on 2026-12-02. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Syntax (§2.1) | `(trait [Mix L R Out] given L R <Trait Entry>...)`. The names after `given` are the inputs; the rest are outputs. |
| Overlap (§2.2) | Two impls overlap when their input positions unify and both impls' bounds could hold. Outputs are not compared. |
| Coverage (§2.3) | Every type parameter in an impl's output positions appears in its input positions, or in the outputs of a bound that decides it. |
| Deciding bound (§2.3) | A bound that decides an output has inputs strictly smaller in total size (7.5.7.2) than the impl's inputs. |
| Inference (§2.4) | Once a bound's inputs are settled, impl lookup, or a bound in scope, settles its outputs. |
| Chained outputs (§2.6) | In a function's forall list, bounds settle in written order. A bound's inputs use only parameters in the function's parameter types, earlier forall parameters, or earlier bounds' outputs. Checked at the declaration. |
| Outputs in impl bounds (§2.7) | In an impl's forall list, a bound's inputs use only the impl's input parameters. An output parameter appears in bounds only in their output positions. |
| Repeat check (§2.7) | 7.5.7.3 compares goals by their inputs only. |
| Size rule (§2.7) | For a trait with `given`, 7.5.7.1a and 7.5.7.1b compare a bound's input positions with the header's input positions. Outputs are not counted on either side. A bound on a trait without `given` counts all its positions. |
| Operators (§4.3a) | `+`, `*` and the other operator traits stay `[T T -> T]`. The prelude adds mixed-type traits with `given` under their own names, such as `[Scale V S Out] given V S` with `scale`. |
| Keyword (§4.2a) | `given`, a new reserved keyword. |
| Input list (§4.2d) | Names at least one parameter and leaves at least one out. |
| One dependency (§4.2c) | A trait has at most one `given`. |
| Box (§4.3b) | The built-in `unbox` is replaced by a prelude trait `[Unwrap B T] given B` whose method is `unbox`. |
| given beside with (§4.2b) | `given` comes before supertraits' `with`. |
| Same inputs twice (§4.1b) | Two bounds in one forall list with the same inputs and different outputs are an error, also when one is implied through a supertrait (7.5.5.4). Exact duplicates stay allowed (7.5.4.7). |
| Writing an output (§4.1c) | Allowed as a type argument. A disagreement with the impl is an error (7.4.9). |
| Parameter order (§4.1e) | A trait's outputs come after all its inputs in the header. |
| Latent overlap (§4.1f) | 7.5.8 compares input positions, not whole headers, for a trait with `given`. |
| Mixed-type prelude traits (§4.3a) | Chosen by the prelude design (11.7.7). `Scale` is the seed. |
| Value parameters (§4.3c) | If traits take value parameters (value parameters §4.4a), `given` treats them like type parameters: `[HasLen T (N : usize)] given T`. |
| No associated types (§2.5) | 7.5.1.3 stands. Dependencies cover the same cases. |
| Orphan rule (§2.8) | For a trait with `given`, 7.5.6.1b needs the local type in an input position. A type in an output position licenses nothing. |
| Same header (§2.8) | For a trait with `given`, 7.5.6.6 reads "same inputs": two impls with the same inputs always overlap. |

---

## 1. The model, as decided

A trait declared with `given` has a **functional dependency**. The
parameters named after `given` are its **inputs**. Its other parameters are
its **outputs**. The inputs decide the outputs: for any input types, a
whole program holds at most one impl, so at most one set of outputs.
Examples use `Mix`, a trait for these notes only; the operators stay as
they are (§4.3a).

```
(trait [Mix L R Out] given L R
    mix : [L R -> Out])
(impl [Mix Vec2 f64 Vec2] mix = {fn ...})
(impl [Mix Vec2 Vec2 Vec2] mix = {fn ...})
```

- A trait with no `given` is unchanged: every parameter is an input.
- Two impls may not agree on the inputs, even if their outputs differ.

  ```
  (impl [Mix Vec2 f64 Vec3] ...)   ; error: overlaps [Mix Vec2 f64 Vec2] on the inputs
  ```

- Every type parameter in an impl's outputs appears in its inputs, or is
  decided by a bound whose inputs are smaller than the impl's.

  ```
  (impl [forall T] [Mix [List T] [List T] [List T]] ...)  ; ok
  (impl [forall T] [Mix Vec2 Vec2 T] ...)                 ; error: T is not decided by the inputs
  (impl [forall T U with [Mix T T U]] [Mix [List T] [List T] [List U]] ...)
      ; ok: the bound decides U, and its inputs (2) are smaller than the impl's (4)
  ```

- When a call's arguments settle a bound's inputs, the one impl that
  matches them settles its outputs. Inside a generic body, a bound in scope
  does the same.

  ```
  (mix v 2.0)      ; Out is Vec2, from the impl [Mix Vec2 f64 Vec2]
  {fn [forall T U with [Mix T T U]] |a : T b : T -> U| (mix a b)}
      ; the goal [Mix T T _] takes U from the bound in scope
  ```

---

## 2. Decisions and their reasoning

### 2.1 A trait names its inputs with given

- [x] `(trait <Trait Header> given <Identifier> <Identifier>... <Trait Entry>...)`.
  Each name after `given` is a parameter of the header, named once. The
  inputs come first in the header, and the outputs after them (§4.1e).
  The list is not empty and does not name every parameter. A trait has
  at most one `given`.
  - Why: the header already names every parameter (7.5.1.2), so listing
    the inputs is enough to mark the outputs. It reads as "Out given L R".
    Naming every parameter means the same as no `given`, and naming none
    would allow one impl in the whole program; both are mistakes.
  - Why given: the spec never uses `given` as a name, so reserving it
    breaks nothing. `from` would take the field `from` in 4.6.6.
  - Why not an arrow in the header: `[Mix L R -> Out]` reads as a function
    type (3.3).
  - Cost accepted: `given` becomes a keyword (§4.2a).
  - Rejected: a mark on each output parameter (no existing mark fits, and
    a list after the header reads the same for one output or several);
    `from` (reserves a common word, and renames the 4.6.6 field); `with`
    reused (a third meaning, and `with L R with [Eq L]` with supertraits);
    `by` (the spec's `grow` examples use it as a parameter name); several
    dependencies per trait (outputs-last gives one split, and more can be
    added later without breaking programs).

### 2.2 Overlap is judged on the inputs only

- [x] 7.5.6.3 applies to the input positions of a trait with `given`. Two
  impls whose inputs unify, and whose bounds could hold at once, overlap,
  whatever their outputs.
  - Why: this is what makes the dependency true. Without it, two impls
    could give two outputs for the same inputs, and lookup could not
    settle anything.
  - Why not allow it when the outputs also agree, as Haskell does: there
    is no specialization (7.5.6.3), and 7.5.6.6 already allows one impl
    per header, so impls that agree everywhere are duplicates anyway.
  - Cost accepted: impls that are legal today, such as
    `[Convert u8 u32]` and `[Convert u16 u32]` (`To` first, 7.5.2.3),
    would be illegal under `given From`. A trait author only adds `given`
    where one answer is meant.

### 2.3 An impl's inputs decide its outputs (coverage)

- [x] A type parameter in an impl's output positions is **covered** when
  it appears in the impl's input positions, or in the output positions of
  a bound in the impl's forall list. A bound's inputs use only the
  impl's input parameters (§2.7). Every type parameter in the outputs must
  be covered. The check is at the impl, in its own module, like 7.5.7.1.
  - Why: an impl that leaves an output free claims an answer for every
    type, and §2.2 would hold only on paper. Allowing bounds lets
    element-wise impls, such as
    `[forall T U with [Mix T T U]] [Mix [List T] [List T] [List U]]`,
    exist.
- [x] **A bound that decides an output has inputs strictly smaller in
  total size (7.5.7.2) than the impl's inputs.**
  - Why: each step that decides an output shrinks the inputs, so every
    chain of such steps ends. 7.5.7.4 needs no new argument.
  - Cost accepted: an output can still grow in size, as `[Pair U U]` does,
    so it stays finite but a message naming it can be long.
  - Rejected: strict coverage alone (no element-wise impls, and §4.3a
    would likely reopen it); liberal coverage with only 7.5.7.1 (7.5.7.4
    would need a new proof while outputs are unknown, and it is the
    setting in which Haskell's inference loops).

### 2.4 Lookup settles outputs

- [x] A type parameter that the arguments do not settle may be settled by
  a bound whose trait has `given`, once that bound's inputs are settled.
  Lookup (7.5.7) finds the one impl whose inputs match, and its header
  gives the outputs. Inside a generic body, a bound in scope with the same
  inputs gives them instead (7.5.4.6).
  - Why: it closes 11.7.11 and the `unbox` case without a new kind of
    trait member.
  - Why it keeps 7.4.7: every type still follows from what is written in
    the call. The outputs follow from the arguments' types through an
    impl, and 7.5.6.4 puts that impl's module in the caller's search
    scope, so the answer never depends on where the call appears.
  - Cost accepted: a reader finds an output type by finding the impl, not
    by reading the call alone.

### 2.5 Dependencies instead of associated types

- [x] 7.5.1.3 stands: traits hold only methods.
  - Why: every type the checker handles stays a plain type. There is no
    projection, such as `Out` of `[Mix L R]`, to reduce before two types
    can be compared, and no new bound form for one.
  - Cost accepted: each output needs a name in every forall list that
    uses it, as `U` in `[forall T U with [Mix T T U]]`.
  - Rejected: associated types (normalization in type equality, new bound
    forms, and 11.7.12 relies on there being none); associated constants
    (the same, for values, with constant evaluation on top).

### 2.6 Bounds settle outputs in written order

- [x] A function's forall list's bounds are looked up in the order they
  are written. A bound's inputs may use only parameters that appear in
  the function's parameter types, parameters given earlier in the forall
  list, and the outputs of earlier bounds. The check is at the
  declaration. An impl's forall list has no chains (§2.7).

  ```
  {fn [forall T U V with [Mix T T U] [Mix U U V]] |a : T -> V| ...}   ; ok
  {fn [forall T U V with [Mix U U V] [Mix T T U]] |a : T -> V| ...}
      ; error: [Mix U U V] needs U, which [Mix T T U] settles later; swap them
  ```

  - Why: the forall list reads top to bottom, as 7.5.2.3 has
    declaration order be use order, and a bad chain is an error where it
    is written. The order is cosmetic: dropping it later only accepts
    more programs.
  - Cost accepted: the author orders the bounds.
  - Rejected: a fixed point in any order (which bound settles what is not
    visible, and an unsettled bound shows up only at a call); no chains
    at calls (composed operators would need `U` written by hand).

### 2.7 Lookup stays finite with outputs

- [x] **In an impl's forall list, a bound's inputs use only the impl's
  input parameters.** An output parameter, one that a bound decides,
  appears in other bounds only in their output positions. Functions keep
  chains (§2.6): at a call, each of their bounds is its own lookup on
  concrete types, and each finishes.

  ```
  (impl [forall T U with [Mix T T U]] [Mix [List T] [List T] [List U]] ...)  ; ok
  (impl [forall T U with [Mix T T U] [Show U]] [Mix [List T] [List T] [List U]] ...)
      ; error: [Show U] takes the output U as an input
  ```

  - Why: every goal's inputs are then built from pieces of the starting
    goal's inputs and concrete types written in bounds, so the argument of
    7.5.7.4 carries over, measured on inputs. The impl has full control
    over the output, and the output flows deterministically from the
    input, so controlling the output is the method's job, not a bound's.
  - Cost accepted: an impl cannot bound its own output, as with
    `[Show U]`, and cannot chain bounds. Relaxing this later only accepts
    more programs.
  - Rejected: a depth limit on lookup (termination by cutoff, not proof;
    whether a program compiles depends on the limit); outputs that may
    not grow (harder to state, forbids `[Pair U U]`, and its proof is not
    written).
- [x] **7.5.7.3 compares goals by their inputs only.**
  - Why: a goal's outputs are unknown while it is on the stack. Counted as
    fresh names, no goal would ever repeat and cycles would go unseen.
    Equal inputs decide equal outputs, so they are the same goal.
- [x] **7.5.7.1 measures input positions only.** For a trait with
  `given`, rules a and b compare a bound's input positions with the
  impl header's input positions. Neither side's outputs are counted. A
  bound on a trait without `given` counts all its positions, as now.
  §2.3's deciding-bound rule is the strict form of the same measure.

  ```
  (impl [forall T with [Mix T T [Pair u8 u8]]] [Shape [Crate T]] ...)
      ; ok: the bound's inputs (2) are no bigger than the header (2)
  (impl [forall T with [Show [Pair T u8]]] [Unwrap [Crate T] T] ...)
      ; error: the bound (3) is bigger than the header's inputs (2); the
      ; output T gives no room
  ```

  - Why: it is the measure 7.5.7.3 and the argument above use, so
    7.5.7.4 carries over with no new proof. An output gives a bound no
    room to grow its inputs, and a bound's output is never looked up, so
    it is not counted.
  - Cost accepted: a bound cannot use the size of the impl's output.
    Relaxing this later only accepts more programs.
  - Rejected: whole headers, as now (7.5.7.4 would need a new proof while
    outputs are unknown); both whole headers and inputs (a second check
    that termination does not need, and it rejects bounds with big
    concrete outputs).

### 2.8 The orphan rule looks at inputs

- [x] **For a trait with `given`, 7.5.6.1b reads "some Ai in an input
  position is a type the module defines".** A type that appears only in
  an output position does not license an impl. 7.5.6.6 reads "same
  inputs" in place of "same header" (§2.2), and 7.5.8.2's "a type in the
  goal" means a type in its input positions.

  ```
  ; in module units, which defines Meters
  (impl [Mix Meters f64 Meters] ...)   ; ok: Meters is an input
  (impl [Mix f64 f64 Meters] ...)
      ; error: Meters is only an output; an impl of a trait with given is
      ; licensed by its inputs
  ```

  - Why: otherwise two modules that never see each other could each write
    an impl for the same inputs, such as `[Mix f64 f64 Meters]` and
    `[Mix f64 f64 Feet]`, and a call's output would depend on its imports
    (§5.1). With the rule, 7.5.6.1's why holds on inputs, and 7.5.6.4's
    why holds because a call's arguments involve every input type, so
    §2.4 is true as written.
  - Cost accepted: a module cannot say what two foreign types give, such as
    f64 and f64 giving its own type. That is a claim about f64, for the
    trait's module to make.
  - Rejected: 7.5.6.1 unchanged, with overlap left to each search scope
    (a call's output depends on its imports, and the error lands in a
    module that wrote neither impl); impls only in the trait's module
    (libraries could not implement `Scale` or `Unwrap` for their own types,
    against §4.3a and §4.3b).

---

## 3. What changes in the spec

- 2.2 gains `given ; the inputs of a trait with a functional dependency
  (7.5.1)` (§2.1).
- 7.5.1 gains the form
  `(trait <Trait Header> given <Identifier> <Identifier>... <Trait Entry>...)`
  and items for inputs and outputs (§1, §2.1). With supertraits, `given`
  comes before `with` (§4.2b).
- 7.5.3 gains the coverage rule (§2.3).
- 7.5.6.1b reads "some Ai in an input position" for a trait with
  `given` (§2.8).
- 7.5.6.6 reads "the same inputs" for a trait with `given`, and 7.5.8.2's
  "a type in the goal" means a type in its input positions (§2.8).
- 7.5.6.3 "They overlap when their headers unify" becomes "They overlap
  when their headers unify, in the input positions only for a trait with
  given" (§2.2). 7.5.8.1 "Two impls whose headers unify" reads the same
  way (§4.1f).
- 7.4.8 "A type parameter that the arguments cannot settle must be given"
  becomes "A type parameter that neither the arguments nor a functional
  dependency (7.5.1) can settle must be given" (§2.4).
- 7.5.4.6 gains: a bound in scope settles the outputs of a goal with the
  same inputs (§2.4).
- 7.5.4.7 gains: two bounds with the same inputs and different outputs
  are an error, counting bounds implied through supertraits (§4.1b).
- 7.5.4 gains the written-order rule for bounds that settle outputs, and
  7.4.8's settling runs in that order (§2.6).
- 7.5.3 gains: an impl's bounds take only its input parameters as inputs
  (§2.7).
- 7.5.7.1 compares input positions only for a trait with `given`, on
  both the bound and the header (§2.7).
- 7.5.7.3 compares goals by their inputs only, and 7.5.7.4's argument is
  restated over inputs (§2.7).
- 11.7.11 closes: operators stay `[T T -> T]`, and mixed types use
  prelude traits with `given` under their own names (§4.3a).
- 11.7.7 gains: "Which mixed-type traits with given, beyond
  [Scale V S Out] given V S, does the prelude hold?" (§4.3a).
- 8.8 replaces the built-in `unbox` with the prelude trait
  `[Unwrap B T] given B`, method `unbox`, and its impl for `[Box T]`.
  8.8.2 and 8.8.3 change, and 8.8.3's `why` is dropped. Calls of `unbox`
  read the same (§4.3b).
- `value_parameters.md` §4.4a notes the path `[HasLen T (N : usize)] given T`
  (§4.3c). Done.

---

## 4. Open questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 Rules

- [x] **a. Liberal coverage.** A bound may decide an impl's output when
  its inputs are strictly smaller in total size than the impl's (§2.3).
  - Why: element-wise impls need it, and the size condition makes
    termination plain.
  - Rejected: strict coverage only; liberal coverage with only 7.5.7.1.
  - Cost accepted: outputs can grow in size.
- [x] **b. Two bounds with the same inputs.** `[Mix T T U]` and
  `[Mix T T V]` in one forall list are an error: U and V are one type, so
  they are one parameter (as in value parameters §2.6). A bound implied
  through a supertrait (7.5.5.4) counts: with
  `(trait [Wrap A B] given A with [Mix A A B])`, `with [Wrap T U] [Mix T T V]`
  is an error. An exact duplicate, `[Mix T T U]` twice, is still allowed
  (7.5.4.7).
- [x] **c. Writing an output.** A call may give an output as a type
  argument, as in `(mix [Vec2] [f64] [Vec2] v 2.0)`. One that disagrees with
  the impl is an error under 7.4.9. So 7.4.4 stays uniform: any forall
  parameter can be given.
- [x] **d. Repeat check.** 7.5.7.3 matches goals on their inputs, and an
  impl's bounds take only its input parameters as inputs, so 7.5.7.4
  holds over inputs (§2.7).
  - Why: outputs are unknown while a goal is on the stack, and computed
    outputs can be bigger than the starting goal.
  - Rejected: a depth limit; outputs that may not grow.
  - Cost accepted: no bounds on an impl's outputs, and no chains in impls.
- [x] **e. Parameter order.** A trait's outputs come after all its inputs
  in the header. `(trait [Mix Out L R] given L R ...)` is an error.
  Callers write inputs first (7.5.2.3) and never need an output, so an
  output never stands before a parameter a call gives (7.4.4).
- [x] **f. Latent overlap.** 7.5.8 reads "input positions" in place of
  "headers" for a trait with `given`, since it is defined by 7.5.6.3
  (§2.2).

### 4.2 Syntax

- [x] **a. The keyword.** The inputs follow `given`, a new reserved
  keyword. `from` would have broken the field `from` in 4.6.6 (4.1.9).
  - Why: the spec never uses `given` as a name, and it reads "Out given
    L R".
  - Rejected: `from` with the field renamed; `with` reused; `by`
    (see §2.1).
- [x] **b. given beside with.** `given` comes first, then supertraits'
  `with` (7.5.5): `(trait [Mix L R Out] given L R with [Eq L] ...)`.
  `given` describes the header's own parameters, so it sits next to it.
- [x] **c. More than one dependency.** A trait has at most one `given`.
  Adding more later breaks no program.
- [x] **d. The input list.** `given` names at least one parameter and
  leaves at least one out (§2.1).

### 4.3 Which traits adopt it

- [x] **a. Operators.** `+` and the other operator traits stay
  `[T T -> T]`. The prelude adds mixed-type traits that use `given`, each
  under its own name, such as `[Scale V S Out] given V S` with method
  `scale`.

  ```
  (+ [u32] x 1)    ; 8, as now
  (scale v 2.0)    ; Vec2, from [Scale Vec2 f64 Vec2]
  ```

  - Why: `(+ [u32] x 1)`, `+ [u32]` as a value, the literal rule (7.4.10)
    and today's mismatch errors stay as they are, and libraries still get
    one standard name for each common mixed operation.
  - Rejected: no mixed traits in the prelude (each library would invent
    its own `scale`); operators as `[Add L R Out] given L R` (every
    `(+ [u32] x 1)` would need `[u32] [u32]`, and `+` as a value too).
  - Cost accepted: the prelude grows, and `(* v 2.0)` is never possible.
  - [x] The prelude design (11.7.7) chooses the mixed-type traits and
    their names, with `[Scale V S Out] given V S` as the seed.
    - Why: names are chosen once, with the other prelude traits.
    - Rejected: `Scale` only, fixed now (its name and signature would
      come before the rest of the prelude); `Scale`, `Offset` and `Diff`
      now (`Offset` and `Diff` overlap with whatever 11.7.7 decides for
      `-`).
    - Cost accepted: `given` has no committed prelude user until 11.7.7.
- [x] **b. Box.** `unbox` is replaced by a prelude trait
  `[Unwrap B T] given B`, implemented for `[Box T]`. Its method is still
  called `unbox`, so `(unbox b)` reads as today. `Unwrap` is a working
  name.
  - Why: any container a program defines can then share the box's
    method, and the prelude gets a first real user of `given`.
  - Rejected: keeping `unbox` as a plain function (only Box would ever
    have it).
- [x] **c. Value parameters.** If `value_parameters.md` §4.4a lets traits
  take value parameters, `given` treats them like type parameters: inputs
  or outputs, under §2.2, §2.3 and §2.4. Nothing new is needed: an impl
  header holds only literals and parameters (value parameters §4.3a), and
  each counts 1 in size (value parameters §4.4d).

  ```
  (trait [HasLen T (N : usize)] given T
      items : [T -> [Array u8 N]])
  (impl [HasLen Header 16] ...)
  {fn [forall T (N : usize) with [HasLen T N]] |t : T -> usize| (value_of [N])}
      ; N settled by lookup from T
  ```

  - Why: one rule for both kinds, and it gives §4.4a its use case
    without deciding it.
  - Rejected: value parameters as inputs only (`HasLen` would need N at
    every call); deferring to value parameters (that file would repeat
    §2.2 to §2.4, and the two could drift).
  - Cost accepted: if §4.4a says yes, `HasLen`-style traits become the
    way to get a type's numbers.
- [x] **d. Casts.** Casts do not use `given`. One source type has many
  targets, so `To` really must be written (7.4.8).

---

## 5. Constraints on functional dependencies

The rules are decided in §2 and §4.1. Whatever wording they get in the
spec, they must be:

1. **Deterministic**, or an output depends on which impls a module happens
   to see.
   - At most one impl in the whole program for any inputs (§2.2), found in
     the caller's search scope (7.5.6.4), since only an input type
     licenses an impl (§2.8).
2. **Local to the call**, or 7.4.7 breaks.
   - Outputs follow from the call's arguments and type arguments, never
     from the type expected where the call appears.
3. **Terminating**, or 7.5.7.4 no longer holds.
   - Any form of coverage or repeat check must keep every lookup finite.
4. **Checked one module at a time**, like the rest of 7.5.6.
   - Coverage is checked at the impl, and overlap in each module's search
     scope.

No questions are open.

---

## Notes

- 2026-12-02, output-only trait parameters: considered associated types,
  associated constants, and functional dependencies. Chose functional
  dependencies: they keep every type plain and change only coherence,
  coverage and inference.
- 2026-12-02, syntax: considered an arrow in the header and a mark on each
  output. Chose `trait ___ from L R`: the arrow reads as a function type.
- 2026-12-02, coverage: considered strict and liberal coverage. Chose
  strict for now: liberal coverage can make lookup loop, and adding it
  later only accepts more programs.
- 2026-12-02, coverage (§4.1a): considered strict only, liberal with the
  7.5.7.1 rules, and liberal with a deciding bound's inputs strictly
  smaller than the impl's. Chose the last, replacing strict coverage:
  element-wise impls work, and each deciding step shrinks the inputs, so
  termination needs no new proof.
- 2026-12-02, chained outputs (§2.6): considered a fixed point in any
  order, written order, and no chains at calls. Chose written order: "this
  is purely cosmetic, reversing will only accept more programs, and forces
  bounds to be more readable".
- 2026-12-02, termination with outputs (§2.7): considered impl bounds
  taking only input parameters, a depth limit, and outputs that may not
  grow. Chose input parameters only, which takes chains out of impls (§2.3,
  §2.6): "the impl has full control over the output and the output flows
  deterministically from the input. thus, controlling the output is now
  the method's job".
- 2026-12-02, operators (§4.3a): considered operators staying `[T T -> T]`,
  operators as `[Add L R Out] from L R`, and homogeneous operators plus
  mixed-type prelude traits under their own names. Chose the last: common
  arithmetic is unchanged, and libraries share one name for each mixed
  operation.
- 2026-12-02, value parameters (§4.3c): considered the same rules as type
  parameters, inputs only, and deferring to `value_parameters.md`. Chose
  the same rules: nothing new is needed, and it gives that file's §4.4a its
  use case. A note was added there.
- 2026-12-02, mixed-type prelude traits (§4.3a): considered leaving the
  set to 11.7.7 with `Scale` as the seed, `Scale` alone now, and `Scale`,
  `Offset` and `Diff` now. Chose 11.7.7: the names belong with the rest of
  the prelude, which is not designed yet.
- 2026-12-02, keyword (§4.2a): `from` clashed with the field `from` in
  4.6.6. Considered `given`, `with` reused, `from` with the field renamed,
  and `by`. Chose `given`: it is never used as a name, so nothing breaks.
  It replaces `from` throughout.
- 2026-12-03, orphan rule (§2.8): a type in an output position licensed an
  impl under 7.5.6.1b, so unrelated modules could claim the same inputs.
  Considered inputs only, 7.5.6.1 unchanged, and impls only in the trait's
  module. Chose inputs only: it keeps §5.1 and makes 7.5.6.4's reasoning
  hold for outputs.
- 2026-12-03, size rule (§2.7): 7.5.7.1 still measured whole headers, so
  an impl's output gave its bounds room to grow their inputs. Considered
  inputs only, whole headers with a new proof, and both. Chose inputs
  only: it is the measure the termination argument already uses.
