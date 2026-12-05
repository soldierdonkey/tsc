# Constructors as generic functions

A constructor differs from a generic function in three ways. It needs
all of its type arguments (7.2.3, 7.2.4), where a function may leave out
the ones its arguments settle (7.4.4). It binds its arguments by name
(4.4.2), where a function binds them by position (5.2.2). And it is not a
value: whether it can be passed as a function is open (11.4.2). These
notes remove all three differences, so that a constructor is a generic
function whose parameters are its fields. They settle 11.4.2, 11.5.2 and
11.7.13 together.

A plain number, such as 4.4.2, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical,
except the separator `@` (§5.2a).

## Decisions

Settled on 2026-12-04. Change them here if the plan changes.

| Topic | Decision |
| --- | --- |
| Type arguments (§5.1a) | Constructors and accessors follow 7.4.4: written type arguments fill the type header from the left, and the fields settle the rest. 11.7.13 is closed as yes. |
| Binding style (§5.2) | Name-only parameters. One separator in a bar list splits the parameters that may be bound by position from those bound by name only. A fn's parameters are positional unless the separator says otherwise; a struct's or variant's fields are name-only unless it says otherwise. Both styles may be used in one call. |
| Separator (§5.2a) | `@`, a separator between parameters, not a mark on one: `\|start : i32 stop : i32 @ step : i32 = 1\|`. Before it, by position or by name; after it, by name only. At most once per bar list. |
| Where names come from (§5.3) | From the definition, not the type. Function types keep no names, as they keep no defaults (3.3.8). Binding by name works only on a callee whose names are known where the call is written. |
| Constructors as values (§5.4a) | Every constructor with fields is a function value, its parameters in field order, whatever the separator says. 11.4.2 is closed as yes. Accepted cost: field order is part of every struct's type as a value. |
| Name-only parameters through a value (§5.4b) | Follows from §5.3 and §5.4a: a value has no names, so every parameter of a function value, name-only or not, is bound by position, in definition order. |
| Which callees take names (§5.3a) | A name bound by define or let directly to a fn literal, a named fn's own name in its body (5.4.3), or a constructor, or a module path to one (9.4). An alias, such as `(let p = pick)`, and an accessor take positions only. |
| Constructor patterns (§5.7a) | A pattern binds fields as construction does: positional fields by position or by name, name-only fields as `name = pattern`; `..` still comes last. `(Option.Some v) => v`. 11.6.1 narrows to the order of named fields. |
| Canonical text (§5.7b) | Unchanged form: every type argument on every generic constructor, every field by name, in declaration order, defaults included. 8.10.2.5's "where code requires them" becomes "on every generic constructor". |
| Type argument details (§5.1b) | Only written bindings settle a type parameter, not a left-out default (7.4.7). `..source` settles every type argument, and the result has the source's type. `Result.Ok` needs `[T] [E]`, `Result.Error` needs `[T]`, until holes (11.7.12). |
| Positional built-ins (§5.5a) | Pair and Option.Some, with `@` last. Result.Ok and Result.Error stay name-only. Box is unchanged (8.8). |
| Order in a call (§5.6b) | Positional arguments first, then named ones; patterns likewise, then `..`. A parameter is bound at most once. Arguments run as written, then defaults in parameter order (5.2.1). |
| Skipping defaults (§5.6c) | A call may skip a default that is not trailing by naming a later parameter. Each left-out parameter needs a default. Positions fill from the left, so 5.2.3 holds for positional calls. |
| `..source` and positions (§5.6a) | No positional argument before or after `..source`: `(Range ..r step = 2)` only. 4.4.4's grammar stays: `..source` first, then named bindings. |
| `pair` (§5.5b) | Removed: `(Pair 1 "one")` replaces it, and the name goes back to programs. |
| Redundant separator (§5.2b) | `@` in its default place (first in a struct's or variant's bars, last in a fn's) is a warning, lint redundant_separator (4.7.3), not an error. |
| Lint on swappable positional fields (§5.8a) | None. Marking fields positional is the author's promise that order is stable. |
| Layout of `@` (§5.2c) | In a bar list spread over lines, `@` stands on a line of its own, at the parameters' indent (1.5.5). |
| Text of a constructor value (§5.7c) | As an accessor's (8.10.3.7): written as code writes it, with every type argument, then its type: `<fn m::Employee [string u32 string f64 -> m::Employee]>`, `<fn Option.Some [i32] [i32 -> [Option i32]]>`. |
| recur (§5.9a) | recur binds like a call to its loop or fn: positional arguments first, then named ones, following that loop's or fn's separator. A loop's or for's bars default to positional, as a fn's do. A parameter recur leaves out keeps its current value (5.9.2), so a positional recur leaves out only trailing ones. `@` in a loop, a for or any fn literal therefore has a meaning; only `@` in its default place warns (§5.2b). |
| Trait methods (§5.3b) | Follows from §5.3: a required method's type has no names (7.5.2.8), so a method call binds by position only, and the trailing rule of 7.5.2.8 stays. |

Contents:

- §1 What is already fixed
- §2 What the change gives
- §3 What it costs
- §4 What changes in the spec
- §5 Questions, most consequential first
- §6 Constraints

---

## 1. What is already fixed

From the spec and the pair plan (commit 53439f6):

- A struct's fields are named <Parameter>s (4.4.1.3), bound by name in
  any order (4.4.2.2). `(Point 1 2)` is an error (4.4.2.1).
- A variant is built like a struct, with Enum.Variant as the callee
  (4.5.2.1). A variant with no fields is a value, not a function
  (4.5.1.4).
- `..source` copies every field of a value of the same struct type, and
  later bindings replace fields (4.4.4).
- A call binds arguments left to right (5.2.2). Only trailing parameters
  with defaults may be left out (5.2.3). Defaults run after the given
  arguments, in parameter order, and may use earlier parameters (5.2.1,
  5.4.2.3, 5.4.2.4).
- `recur` already binds by name, and a parameter it leaves out keeps its
  current value (5.9.2).
- A function type records neither names nor defaults (3.3.8). Whether it
  should keep its defaults is open (11.3.6).
- A required method's type marks its optional parameters with `= _`, and
  only trailing ones (7.5.2.8).
- A generic function used as a value needs every type argument that no
  dependency settles (7.4.8).
- A constructor pattern names every field, by name (6.4). Whether its
  fields may come in any order is open (11.6.1).
- Canonical text writes type arguments on every generic constructor
  (8.10.2.5), and every field, in declaration order.
- The symbol tokens are a fixed set (1.2.7):
  `->  =>  ==  <=  >=  ::  ..  .  :  =  @  ^  _  +  -  *  /  %  <  >`.
  Macros cannot add to it. The separator must be one of these, or a word.
- Pair is a prelude struct with a builder `pair` whose arguments settle A
  and B (3.9.3). The builder exists only because 11.7.13 was open.

---

## 2. What the change gives

```
(struct [Pair A B] |first : A second : B @|)   ; both fields positional (§5.2a)
(Pair 1 "one")                                  ; [Pair i32 string]; no builder needed
(Option.Some 5)                                 ; [Option i32] (§5.5a)
(Pair.first p)                                  ; p settles A and B

(struct Range |start : i32 stop : i32 @ step : i32 = 1|)
(Range 0 10 step = 2)                           ; position first, then names

(define sorted = {fn |xs : [List u32] @ descending : bool = false -> [List u32]| ...})
(sorted xs descending = true)                   ; a flag that reads at the call
(sorted xs true)                                ; error: descending is bound by name

(map xs Option.Some [i32])                      ; a constructor passed as a function
```

- **One concept.** Building a value is a call, and the rules of 5.2 and
  7.4 cover it. 4.4.2 shrinks to what is special about fields.
- **Short construction where the author allows it.** Pair and Option
  read like function calls. Structs whose fields mean something,
  such as Employee, stay name-only.
- **Readable calls.** A flag or a long parameter list can be bound by
  name, and an author can require it.
- **Defaults anywhere.** A call can skip a default that is not trailing by
  naming what follows: `(pick y = 6)` with pick from 5.2.
- **Three open questions closed** (11.4.2, 11.5.2, 11.7.13), and `pair`
  can go (§5.5b).

---

## 3. What it costs

- **Field order becomes API** (accepted with §5.4a). Every constructor is
  a value with its fields in definition order. Reordering two fields of
  one type silently swaps them wherever the constructor is passed. For a
  struct that marks fields positional, it also swaps them at every
  positional build.
- **Names work in some places only.** `(f x = 1)` works when f is a
  definition, not when f is an alias or a parameter of function type
  (§5.3a).
  Learners will meet "works here, not there".
- **Parameter names become API.** Renaming a fn's parameter breaks every
  caller that binds it by name. Fields already had this cost.
- **Two rules for left-out parameters.** A call fills in defaults; recur
  keeps current values (5.9.2), now for positional recur too (§5.9a).
- **Opposite defaults.** A bar list without a separator means "all
  positional" in a fn and "all name-only" in a struct. The reader has to
  know which form the bars belong to.
- **`@` gains a second meaning.** It binds a whole value in a pattern
  (6.7) and separates parameters in a bar list (§5.2a). The two never
  appear in the same place.
- **Type arguments leave the construction site.** `(Option.Some 5)` does
  not say `[i32]`. Generic functions already made that trade.
- **Result stays wordy.** Its variants stay name-only (§5.5a), and
  `Result.Ok` still needs `[T] [E]`: E comes after T, and no field
  settles it (§5.1b). Holes (11.7.12) would fix the type arguments.

---

## 4. What changes in the spec

- **2.3:** `@` gains its second meaning, the separator in a bar list
  (§5.2a). It is already a separator for spacing (1.2.8), so 1.5.1
  already spaces it inside bars; 1.5.5 gains its line of its own
  (§5.2c).
- **2.5.1, 2.5.2:** <Constructor T> becomes an <Application T>, and an
  <Application T> takes positional <Value>s, then <Binding>s.
  <Fields> and <Signature> gain the optional separator.
- **3.3.8:** a function type records no names, as it records no defaults
  (§5.3).
- **3.7:** Option.Some made positional (§5.5a); Result.Ok and
  Result.Error stay name-only. 3.7.3 and its examples rewritten for 7.4.4.
- **3.9:** Pair made positional (§5.5a). 3.9.3 and the builder go
  (§5.5b), with the cost line of 3.9.2 and the error example in
  4.1.7. 8.7.9.3's example passes `Pair [A] [B]`. 11.8.5's prelude list
  loses `pair`.
- **4.4.1, 4.4.2:** construction is a call (5.2). Fields are name-only
  unless the separator says otherwise. 4.4.2.1's `(Point 1 2)` error keeps its example, with
  the new reason. Rules 3 and 4 point to 5.2.
- **4.4.3:** an accessor's type arguments follow 7.4.4. Its one
  parameter has no name, so it is bound by position only (§5.3a).
- **4.4.4:** `..source` settles every type argument, and takes no
  positional argument before or after it: its grammar stays `..source`
  first, then named bindings (§5.1b, §5.6a).
- **4.5.1, 4.5.2:** variants follow the struct rules, separator included.
- **4.7.3:** a new lint, redundant_separator (§5.2b).
- **5.2:** binding by name and mixing (§5.6b), skipping non-trailing
  defaults (§5.6c), and which callees take names (§5.3a). 5.2.3 is
  rewritten.
- **5.4.1, 5.4.2:** the separator in a fn's signature.
- **5.8, 5.9, 5.10:** recur binds like a call to its loop or fn (§5.9a),
  and a loop's or for's bars take the separator, positional by default.
  Its rule for left-out parameters stays.
- **6.4:** positional constructor patterns (§5.7a); 6.4.3's
  `(Option.Some value)` error becomes a positional binding, as
  Option.Some is positional (§5.5a). 11.6.1
  narrows to the order of named fields.
- **7.2.3, 7.2.4, 7.4.4:** the exceptions for constructors and accessors
  go. 7.4.8 gains constructors as values.
- **8.10.2.5:** type arguments "on every generic constructor", not
  "where code requires them" (§5.7b). Fields stay by name.
- **8.10.3.7:** a constructor value's text, as an accessor's (§5.7c).
- **11.4.2, 11.5.2, 11.7.13:** removed as answered.
- **vscode-tsc:** the grammar highlights `@` in a bar list as
  punctuation, as it does in a pattern.

---

## 5. Questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 5.1 Type arguments

- [x] **a. Do constructors and accessors follow 7.4.4?** Yes, both.
- [x] **b. The details.**
  - A field left out for its default does not settle a type parameter.
    Only written bindings settle one (7.4.7).
  - `..source` settles every type argument, and the result has the
    source's type: `(Pair ..p first = "x")` is an error when p is a
    `[Pair i32 string]`. A copy that changes the type is a later feature.
  - `Result.Ok` needs both type arguments until holes (11.7.12).
    `Result.Error` needs only `[T]`.

### 5.2 Binding style

- [x] **The model.** Name-only parameters, one separator per bar list, with
  opposite defaults for fns and fields (see Decisions).
- [x] **a. The separator's syntax.** `@`, standing between parameters
  in a bar list. It is a separator, not a mark on a parameter: it marks a
  place in the list. Before it, a parameter may be bound by position or
  by name; after it, by name only. It may stand first, between
  parameters, or last, and at most once. Without it, a fn's bar list
  reads as if `@` were last, and a struct's or variant's as if it were
  first.
  ```
  |first : A second : B @|                    ; struct: all positional
  |start : i32 stop : i32 @ step : i32 = 1|   ; struct: two positional, then name-only
  |xs : [List u32] @ descending : bool -> T|  ; fn: one positional, then name-only
  |@ key : string value : u32 -> Unit|        ; fn: all name-only
  ```
  `@` is already a separator for spacing (1.2.8), and it means nothing
  in a bar list today. It is punctuation, not an identifier, so unlike
  `*` it takes no name from programs. In a pattern it still binds a
  whole value (6.7); patterns have no bar lists, so the two never meet.
- [x] **b. A separator in its default place.** `@` first in a struct's
  bars, or last in a fn's, changes nothing. A warning (lint
  redundant_separator, 4.7.3), not an error, so that a generated or edited
  list still compiles.
- [x] **c. Layout.** Spread over lines, `@` takes a line of its own, at
  the parameters' indent:
  ```
  (struct Range |
      start : i32
      stop  : i32
      @
      step  : i32 = 1|)
  ```

### 5.3 Where names come from

- [x] **The model.** From the definition, not the type (see Decisions).
- [x] **a. Which callees take names.** Only names bound directly to a
  fn literal or a constructor; an alias takes positions only (see
  Decisions). An accessor's one parameter has no name, so an accessor
  takes positions only: `(Employee.dept jane)`.
- [x] **b. Trait methods.** By position only (see Decisions).

### 5.4 Constructors as values

- [x] **a. Which constructors are values?** Every constructor with fields
  (see Decisions). A variant with no fields stays a value of the enum
  type (4.5.1.4). A generic constructor as a value needs its type
  arguments (7.4.8): `Option.Some [i32]` is an `[i32 -> [Option i32]]`.
  Defaults are not in the type (3.3.8): `Employee` is an
  `[string u32 string f64 -> Employee]`.
- [x] **b. Name-only parameters through a value.** By position (see
  Decisions).

### 5.5 The built-in types

- [x] **a. Which built-ins make their fields positional?** Pair and
  Option.Some, with `@` last. Result.Ok and Result.Error stay name-only.
  Box is built by `box` (8.8) and is unchanged.
- [x] **b. Does `pair` stay?** No, it is removed. `(Pair 1 "one")` does
  the same, the name goes back to programs (3.9.2's cost), and the
  builder was added today, so no code uses it.

### 5.6 Mixing the two styles

- [x] **a. Positional arguments with `..source`.** An error, before or
  after it. After a copy, a position names no field a reader can see,
  and 4.4.4's grammar stays: `..source` first, then named bindings.
  11.4.1's other questions stay open.
- [x] **b. Order in a call.** Positional arguments first, then named
  ones, as in Python; a constructor pattern likewise, then `..` (§5.7a).
  A parameter is bound at most once. Arguments run in the order written,
  then defaults in parameter order (5.2.1 unchanged).
- [x] **c. Skipping a default that is not trailing.** Allowed, by naming
  a later parameter. Each left-out parameter must have a
  default. Positional arguments still fill from the left, so a
  positional call can only skip trailing ones (5.2.3 kept for position).

### 5.7 Patterns and text

- [x] **a. Positional constructor patterns.** A pattern binds fields as
  construction does (see Decisions): `(Pair a b) => ...`,
  `(Option.Some v) => v`, `(Range a b step = s)`. A positional field may
  also be bound by name, as in a call. Name-only fields are still written
  `name = pattern`, and `..` still comes last. 11.6.1 narrows to the
  order of named fields.
- [x] **b. Canonical text.** The full fixed form of 8.10.2.5 (see
  Decisions), never the shortest form the rules allow. It never depends
  on the separator, which an author may move, and a literal's type stays
  fixed by its type argument: `(Option.Some [u8] value = 5)`.
- [x] **c. The text of a constructor value.** As an accessor's
  (8.10.3.7), which waited on 11.4.2 (see Decisions).

### 5.8 Lints

- [x] **a. A lint on positional builds that could swap.** For example, a
  warning when a struct marks two neighbouring fields of one type
  positional. No lint. Marking fields positional is the
  author's promise that order is stable, and §5.4a already accepts the
  same risk for every constructor value.

### 5.9 recur

- [x] **a. Does recur bind like a call?** Yes (see Decisions).
  ```
  (loop |i : u32 = 0 total : u32 = 0 -> u32|
      (if (< i 4_u32) (recur (+ i 1_u32) (+ total i)) total))
  (loop |i : u32 = 0 @ limit : u32 = 3 -> u32|
      (if (< i limit) (recur (+ i 1_u32)) i))   ; limit kept, name-only
  ```

---

## 6. Constraints

Whatever is decided must keep:

1. **Existing programs' meaning** (11.7.12's bar): every valid program
   today stays valid and means the same. Fields stay name-only and fn
   parameters positional unless the separator says otherwise.
2. **A call's types follow from the call** (7.4.7): fields settle type
   parameters only through written bindings, never through the expected
   type.
3. **No overloads** (5.2.4): a constructor is one function, and binding
   by name never picks between definitions.
4. **The fixed token set** (1.2.7): the separator is an existing symbol.
5. **Evaluation order** (5.2.1): the written order, then defaults in
   parameter order.

---

## Notes

- 2026-12-04, plan created. It merges 11.4.2, 11.5.2 and 11.7.13, which
  each remove one difference between a constructor and a generic
  function.
- 2026-12-04, §5.1a: constructors and accessors both follow 7.4.4, not
  the current rule, and not accessors alone. Accessors were already
  generic functions, constructors then stop being an exception, and the
  change only turns errors into valid programs.
- 2026-12-04, §5.2: name-only parameters with a separator, not free
  mixing, not name-only constructors with no separator. The author decides where
  order is API. Existing code keeps its meaning, and Pair can be built by
  position, which removes the need for `pair`.
- 2026-12-04, §5.3: names from the definition, not names in function
  types. Function types stay as they are, matching defaults (3.3.8).
  Names in types would need rules for equality and for joining two
  functions with different names. Swift dropped names from function
  types for these reasons.
- 2026-12-04, §5.4a: every constructor is a value, not only one-field
  constructors, only positional ones, or none. It is the full unification;
  the cost, field order as API through values, is accepted.
- 2026-12-04, §5.2a: `@`, not `*`, `..` or a mark on each parameter. It
  is a separator, a place in the list, not a property of one parameter.
  `@` is punctuation, so no name is lost, and its pattern meaning never
  meets a bar list. `*` would have cost a parameter name, and `..`
  already has two meanings.
- 2026-12-04, §5.3a: only names bound directly to a fn literal or
  constructor take names (an accessor's one parameter has no name), not aliases (b) or fn literals
  called directly (c). A reader checks it at the definition, and it can
  be loosened to (b) later without breaking programs.
- 2026-12-04, §5.7a: patterns follow the separator, not name-only
  patterns. Building and matching then read the same (6.4.2), and the
  order risk is the one §5.4a already accepts.
- 2026-12-04, §5.7b: canonical text keeps the full form, not the
  shortest form or positional fields with every type argument. Named
  binding works for every field, so the text compiles whatever happens
  to the separator later.
- 2026-12-04, §5.9a: recur binds like a call to its loop or fn, not
  name-only, and not name-only by default in loops. It removes the last
  form that binds differently, and gives `@` a meaning in loops; the
  swap risk is the one §5.4a accepts, and `@` first requires names.
