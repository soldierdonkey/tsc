# Type aliases

Long types repeat. `[List [List u8]]`, `[Result T string]` and function
types such as `[u8 string -> bool]` are written out in full at every use,
because the spec has no way to name a type except by declaring a new one
with struct or enum (4.4, 4.5). Open question 11.3.4 asks for type aliases,
and has already settled that an alias cycle is an error. These notes record
the design of **fully transparent** aliases: a name that stands for an
existing type, and is that type everywhere.

A plain number, such as 7.5.6.2, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 The model, as decided
- §2 Decisions and their reasoning
- §3 What changes in the spec
- §4 Open questions, most consequential first
- §5 Constraints on type aliases

## Decisions

Settled on 2026-12-01. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Forms (§2.1) | `(type <Identifier> = <Type>) -> Unit` and `(type <Type Header> = <Type>) -> Unit`, top level only. |
| Keyword (§2.1) | `type` is a reserved keyword (2.2). |
| Transparency (§2.2) | An alias and its expansion are the same type in every position. No conversion, no check, no run-time trace. |
| Names (§2.3) | An alias is a top-level name (4.1.7), PascalCase (1.4.1), and an existing type for 7.1.3. Its parameters follow 7.1. |
| Application (§2.4) | A generic alias always gets all its type arguments. The expansion is a complete type, so `(type L = List)` is an error. |
| Cycles (§2.5) | An alias whose expansion reaches itself is an error at its declaration, naming every alias in the cycle (11.3.4). |
| Checks see expansions (§2.6) | 3.7.2, 7.2.5, coherence and overlap all run on the expanded type. |
| Coherence (§2.7) | An alias is never a type the module defines (7.5.6.2), whatever it expands to. |
| Canonical text (§2.8) | Canonical text never shows an alias. It writes the expansion. |
| Literal suffixes (§2.9) | A suffix names a built-in numerical type only, so `5_Byte` is an error. |
| Export (§2.10) | `export` takes an alias. An exported alias may not expand to a private type or mention a private alias. |
| Private aliases (§4.1) | 9.6.6 checks names: an exported item may not mention a private alias, even one whose expansion is public. |
| forall in an expansion (§4.5) | Any `<Type>` may be aliased, a generic function type with its own forall list and bounds included. Its limits (7.5.3.9, 7.5.4.8) apply to the expansion. |
| Error messages (§4.4) | A type is shown as the code wrote it, then `(= <expansion>)` when they differ: `Grid (= [List [List u8]])`. The part in `(= )` has every alias expanded. |
| Private alias error (§4.1) | The error suggests exporting the alias: `...; export Rows`. |
| Shadowing (§4.6) | A local named like an alias warns, under lint shadowing (4.1.8). |
| Rendered docs (§4.7) | An alias's entry shows its expansion. In other signatures it stays as written and links to that entry. |
| Unused parameters (§4.3) | A header parameter the expansion never mentions is an error. |
| Example annotations (§4.4) | `type:` in an example (0.3) accepts the alias or its expansion. |
| Inferred types (§4.4) | An unannotated define keeps the alias its value's type came through, for display only. |
| Terms (§4.6) | Mod aliases (9.4) become **prefixes**, and lint `explicit_default_alias` becomes `explicit_default_prefix`. A bare "alias" means a type alias. |
| Docs (§4.7) | Like a struct (4.6.5.1): a summary and a `type` entry for each header parameter. Examples allowed, other entries an error. |
| Thin aliases (§4.8) | No lint. |
| Repeated parameters (§4.3) | Allowed. `[Twin i32]` is `[Pair i32 i32]`. |
| Types only (§4.2) | An alias is valid only as a `<Type>`. `(Twin ...)`, `Twin.first`, `Alias.Variant` and an alias in a pattern are errors. |

---

## 1. The model, as decided

A **type alias** is a top-level declaration that gives a name to a type.
The name is shorthand. Replacing every use of it by its **expansion**, the
type on the right of `=`, never changes what a program means.

```
(type Grid = [List [List u8]])
(type Handler = [u8 string -> bool])
(type [Res T] = [Result T string])
(type [Twin T] = [Pair T T])
(type Byte = u8)
```

- `Grid` and `[List [List u8]]` are one type. A value of either is a value
  of both, with no `as` and no conversion.

  ```
  (define rows : Grid = (list [List u8] (list [u8] 1 2)))
  (define count = {fn |g : [List [List u8]] -> u32| ...})
  (count rows)                    ; ok: Grid is [List [List u8]]
  ```

- A generic alias is used like a generic type (7.2.2), with every argument.
  `[Res u32]` is exactly `[Result u32 string]`.

  ```
  (let r : [Res u32] = (Result.Ok [u32] [string] value = 1))  ; ok
  (let s : Res = r)               ; error: Res takes one type argument
  ```

- An alias goes wherever a `<Type>` goes: annotations, fields, signatures,
  type arguments (7.4), bounds (7.5.4), impl headers (7.5.3) and the
  expansion of another alias.
- Every check that looks at a type's structure looks at the expansion:
  sizes (3.7.2), recursive groups (7.2.5), the orphan rule and overlap
  (7.5.6).
- An alias is reached from another module as `m::Grid` once it is exported
  (9.6), like a struct's type.

---

## 2. Decisions and their reasoning

### 2.1 Aliases are declared with a `type` form

- [x] `(type <Identifier> = <Type>) -> Unit` declares an alias, and
  `(type <Type Header> = <Type>) -> Unit` declares a generic one. Like
  struct and enum, it may only appear at the top level (4.4.1.4), and its
  value as a form is `()`.
  - Why: the header is the one struct and enum already use (2.5.2.3), so a
    generic alias reads like a generic type. The `=` matches `define`,
    which also names something that already exists.
  - Why not reuse `define`: `define` binds values, and types live in
    `[ ]` (2.4.1). `(define Grid = [List u8])` would put a type in a
    value position.
  - Cost accepted: `type` becomes a reserved keyword (2.2.1). No program in
    the spec uses it as a name.
  - Rejected: `alias` as the keyword (the form declares a type, and
    `type` says so where it is read); a local, `let`-style alias in a
    `do` (struct and enum are top level only, and a type that means
    different things in different blocks is harder to read).

### 2.2 An alias is fully transparent

- [x] An alias and its expansion are the same type in every position. The
  type checker replaces the alias by its expansion, and nothing after that
  can tell them apart.
  - Why: a distinct type with the same representation already exists, as a
    one-field struct. 7.5.6.2 recommends exactly that wrapper. A second way
    to get a distinct type would add a feature with nothing new to say.
  - Why not opaque aliases: an opaque alias needs conversions in and out.
    Those would be either implicit, which 3.1.3 forbids, or explicit, which
    is what `(Meters n = x)` and `m.n` already are.
  - Cost accepted: `(type UserId = u32)` gives no protection against
    passing a `u32` that is not a user id, and no lint points that out
    (§4.8).
  - Rejected: opaque aliases (above); aliases that are opaque outside their
    module only (one name meaning two things, depending on where it is
    read).

### 2.3 An alias's name follows the rules for type names

- [x] An alias is a top-level name. It may not share a name with any other
  top-level or built-in name (4.1.7).
- [x] Its name is PascalCase. Breaking that warns (lint naming, 1.4.4).
- [x] It is an existing type for 7.1.3, so a type parameter may not take an
  alias's name.
- [x] The parameters in its header follow 7.1: each is declared once, and
  none has the name of a type or trait.
  - Why: an alias reads as a type wherever it appears, so its name has to
    obey every rule a type's name does, or a reader could not tell from a
    name alone what it is.

### 2.4 A generic alias is always fully applied

- [x] A generic alias takes exactly as many type arguments as its header
  has parameters, wherever it is used. A bare generic alias is an error.
- [x] The expansion is a complete `<Type>`. `(type L = List)` is an error,
  since `List` alone is not a type (7.2.2).
  - Why: the language has no types that take types (no higher kinds), so
    an alias cannot stand for a generic type that still needs its
    arguments. Full application keeps every alias a plain substitution.
  - Rejected: partial application, as in `[Res]` standing for the generic
    `[Result _ string]` (needs higher kinds, 11.3.5 is the nearest open
    item).

### 2.5 Alias cycles are errors at the declaration

- [x] An alias whose expansion reaches itself, directly or through other
  aliases, is an error at its declaration. The error names every alias in
  the cycle, as an import cycle's does (9.5.4). A recursive structure must
  be a struct or an enum.
  - Why: settled ahead of this design in 11.3.4. An alias is a
    substitution, and a cycle would make the substitution infinite.
  - Rejected: recursive aliases expanded lazily (they would give types
    that are not finite, which 7.2.5 exists to rule out).

### 2.6 Structural checks see the expansion

- [x] The size rule (3.7.2), the recursive-group check (7.2.5), the orphan
  rule and the overlap check (7.5.6) all run after aliases are expanded.
  An alias adds no node, edge or indirection of its own.

  ```
  (type [Wrap T] = [List T])
  (enum [Nest T]
      Flat |value : T|
      Deep |inner : [Box [Nest [Wrap T]]]|)
      ; error: [Wrap T] is [List T], so the edge T -> T expands  [7.2.5]
  (type [Same T] = T)
  (enum [Tree T]
      Leaf
      Node |kid : [Box [Tree [Same T]]]|)
      ; ok: [Same T] is T, an edge that does not expand
  ```

  - Why: this is what transparency means. If a check could see the alias,
    replacing the alias by its expansion would change the result.

### 2.7 An alias is never local for coherence

- [x] An alias is never a type the module defines (7.5.6.2), even when it
  is declared in that module. The orphan rule looks at the expansion. The
  error names the expansion.

  ```
  (type Grid = [List [List u8]])
  (impl [conv::Show Grid] ...)
      ; error: Grid is [List [List u8]], which is not a local type  [7.5.6.2]
  (impl [conv::Show [List [List u8]]] ...)
      ; the same impl, and the same error
  ```

- [x] Two impls whose headers differ only in alias and expansion have the
  same header, so they always overlap (7.5.6.6).

  ```
  ; in the module that defines Show:
  (impl [Show Grid] ...)
  (impl [Show [List [List u8]]] ...)  ; error: the same header as the impl above
  ```

  - Why: otherwise any module could make a type "local" by declaring an
    alias for it, and two modules could write the same impl unnoticed,
    which 7.5.6.1 exists to prevent.
  - Cost accepted: an author who wants their own impls on `Grid` writes a
    struct, as 7.5.6.2 already says.

### 2.8 Canonical text writes the expansion

- [x] Canonical text never contains an alias. Where it writes a type, such
  as the type of a function (8.10.3.1) or a type argument on a generic
  constructor (8.10.2.5), it writes the expansion, with full paths
  (8.10.2.6).

  ```
  (type Handler = [u8 string -> bool])
  (define accept : Handler = {fn |code : u8 why : string -> bool| true})
  (canonical_of accept)  ; returns: "<fn m::accept [u8 string -> bool]>"
  ```

  - Why: 8.10.2.6 already keeps text that differs from file to file out of
    canonical text. An alias is a name chosen by one author, and the same
    value may meet code that uses a different alias, or none. The law of
    8.10.1.7 needs one text per value.
  - Rejected: the alias as written (two equal functions would get
    different text depending on how their types were annotated).

### 2.9 An alias is not a literal suffix

- [x] A number literal's suffix names a built-in numerical type (1.3.1.6).
  `(type Byte = u8)` does not make `5_Byte` valid. `(as [Byte] x)` works,
  since there `Byte` is a `<Type>`.
  - Why: a suffix is part of the token, so the lexer would otherwise need
    to know the program's declarations, and lexing would depend on name
    resolution.
  - Cost accepted: a literal of an alias type is written with the
    expansion's suffix, `5_u8`, or takes its type from where it is used
    (5.1.1).

### 2.10 Aliases are exported like types, and never leak a private type

- [x] `export` takes an alias's name (9.6.2). Once exported, it is reached
  as `m::Grid`.
- [x] An exported alias's expansion is part of its public surface (9.6.6).
  It may not mention a private type, trait or alias.

  ```
  (struct Secret |n : u8|)              ; not exported
  (type Wrapped = [List Secret])
  (export Wrapped)  ; error: private type Secret in the expansion of Wrapped  [9.6.6]
  ```

  - Why: the alias is transparent, so exporting it hands out its expansion.
    "Anything private never escapes its module" (9.6.6) would otherwise
    fail through an alias.

---

## 3. What changes in the spec

- 2.2 gains the keyword `type`: "a type alias (4.8)" (§2.1).
- 4.1.7 "This covers define, struct, enum, trait, ..." becomes "This
  covers define, struct, enum, type, trait, ..." (§2.3).
- 4.8 is new: type aliases, with the forms of §2.1 and the rules of §2.2
  to §2.6, the rule that an alias is only a `<Type>` (§4.2), and
  examples. It follows 4.7 so nothing is renumbered.
- 1.4.1 "PascalCase names types, ..." covers aliases with no change of
  wording, since an alias names a type. An example is added (§2.3).
- 7.1.3 "the name of an existing type, built-in or defined" adds "or an
  alias" (§2.3).
- 7.5.6.2 gains: "An alias is never a type the module defines. The rule
  looks at its expansion" (§2.7).
- 8.10.2.6 gains: "A type is written with every alias expanded" (§2.8).
- 1.3.1.6 gains: "An alias is not a suffix, even for a numerical type"
  (§2.9).
- 9.6.2 "must name a define, struct, enum or trait" becomes "must name a
  define, struct, enum, type alias or trait", and 9.6.6 adds "an exported
  alias's expansion" to the public surface (§2.10). 9.6.6's "a private
  type or trait" becomes "a private type, type alias or trait" (§4.1).
- 4.8 also holds: an unused header parameter is an error (§4.3), any
  `<Type>` may be an expansion, forall lists and bounds included (§4.5),
  and the display rules for errors and inferred types (§4.4).
- 0.3 gains: "A `type:` annotation may give a type alias or its
  expansion" (§4.4).
- 4.6 gains 4.6.13, type aliases: a summary and a `type` entry for each
  header parameter, as 4.6.5.1 (§4.7). It is appended so nothing is
  renumbered.
- 9.4 calls the name a mod form binds a **prefix** instead of an alias,
  and so do 2.3.5, 4.1.7, 4.7.3 (lint shadowing), 7.5.2.7 and every other
  mention of a mod alias. Lint
  `explicit_default_alias` becomes `explicit_default_prefix` (§4.6). 4.2.6
  "alias cycles (11.3.4)" then needs no change.
- 11.3.4 closes: type aliases are designed in these notes and in 4.8.

---

## 4. Open questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 Private aliases in public signatures

9.6.6 is written in terms of names: an exported item may not mention a
private type. An alias whose expansion is public is private only as a name.

- [x] **a. Private alias, public expansion.** An error. 9.6.6 checks
  names: a private alias is private like a private struct, whatever it
  expands to.

  ```
  (type Rows = [List [List u8]])   ; not exported
  (define load = {fn |path : string -> Rows| ...})
  (export load)
      ; error: private type alias Rows in the public signature of load  [9.6.6]
  ```

  - Why: every name in a public signature is then one the importer can
    reach, so docs and error messages never show a name that cannot be
    looked up. 9.6.6 stays one check, on names, for types, traits and
    aliases alike.
  - Cost accepted: an alias used in an exported signature must be
    exported too, or the signature writes the expansion.
  - Rejected: checking only the expansion (needs a rule to expand private
    aliases at module boundaries, and 9.6.6 would check names for some
    things and types for others); allowing it with a lint (adds a lint and
    still needs that rule). Relaxing to either later breaks no program.
  - [x] The message suggests exporting the alias:
    `error: private type alias Rows in the public signature of load;
    export Rows`.
    - Why: it matches 9.6.6's other errors, which name the private item.
    - Rejected: suggesting both fixes (longer); suggesting the expansion
      (nudges away from naming the type).

### 4.2 Constructors, accessors and patterns through an alias

Fixes what `(Twin ...)`, `Twin.first` and a pattern written with `Twin`
mean. Changing it later breaks or reinterprets code.

- [x] **a. Constructors.** An alias is not a constructor. With
  `(type [Twin T] = [Pair T T])`, `(Twin [i32] first = 1 second = 2)` is
  an error whose message suggests `Pair`.

  ```
  (let t : [Twin i32] = (Pair [i32] [i32] first = 1 second = 2))  ; ok
  (Twin [i32] first = 1 second = 2)
      ; error: Twin is a type alias, not a constructor; write Pair
  ```

  - Why: an alias is one thing, a `<Type>`, as a prefix is only ever the
    left of `::` (9.4.7). A construction always names the struct or
    variant it builds, and keeps the type arguments 7.2.3 requires.
  - Cost accepted: an alias does not shorten building a value.
  - Rejected: constructors through an alias (code builds a `Pair` without
    naming it, every constructor and pattern rule needs an alias case, and
    it means nothing for an alias of `[List u8]` or a function type).
    Allowing it later breaks no program, since it only turns errors into
    valid code.
- [x] **b. Accessors and variants.** `Twin.first` and, for an alias of an
  enum, `Alias.Variant` are errors for the same reason. `t.first` on a
  `[Twin i32]` works, since it goes through the value's type.
- [x] **c. Patterns.** A constructor pattern (6.4) may not use an alias's
  name. It follows from a and b.

### 4.3 Type parameters the expansion does not use

`(type [Tag T] = u32)` makes `[Tag string]` and `[Tag bool]` the same
type, which reads as if they differ.

- [x] **a. Unused parameters.** A header parameter that the expansion
  never mentions is an error.

  ```
  (type [Tag T] = u32)  ; error: T is not used in the expansion of Tag
  ```

  - Why: type arguments are written, never inferred from an alias, so an
    unused one has no purpose and makes `[Tag string]` and `[Tag bool]`
    look different when they are one type.
  - Rejected: a warning (a new lint for something with no use); allowed
    (the misleading case passes silently).
- [x] **b. Parameters used more than once.** Allowed, with no rule.
  `(type [Twin T] = [Pair T T])` makes `[Twin i32]` exactly
  `[Pair i32 i32]`.

### 4.4 What examples, errors and tools show

The spec's examples write `type:` annotations (0.3), and error messages
name types. Transparency says nothing about which form a person sees.

- [x] **a. Example annotations.** `type:` in an example (0.3) accepts
  either the alias or its expansion, since they are one type.
  - Why: a check that cared which was written would depend on spelling,
    which §5.1 rules out.
  - Rejected: as written only (breaks §5.1); expansion only (loses the
    readable name).
- [x] **b. Error messages.** A type error shows the type as the code
  wrote it, then `(= <expansion>)` when the two differ.

  ```
  error: expected Grid (= [List [List u8]]), found [List u8]
  ```

  - Why: the first form matches the reader's code, and the expansion
    explains errors that only exist through it, such as an alias that is
    not local (§2.7) or a hidden forall (§4.5). By §4.1, any alias shown
    is one the reader can reach.
  - Cost accepted: longer messages for large aliases. The checker keeps
    how each type was written, for display only, which no check may read
    (§5.1).
  - Rejected: expansion only (walls of brackets, and the reader must find
    which alias is meant); alias only (cannot explain §2.7 or §4.5
    errors).
  - [x] The part in `(= )` has every alias expanded. With
    `(type Row = [List u8])` and `(type Grid = [List Row])`, a message
    shows `Grid (= [List [List u8]])`.
    - Why: one step always reaches the real type, which is what explains
      the error.
    - Rejected: one level, `Grid (= [List Row])` (the reader may need
      several steps).
- [x] **c. Inferred types.** A define that leaves out its annotation
  (4.2.2) keeps the alias its value's type came through, for display
  only. With `make_grid` returning `Grid`, `(define g = (make_grid 3))`
  is shown as `g : Grid (= [List [List u8]])` in docs and hover, as in b.
  - Why: the name the API's author chose travels with the type.
  - Rejected: expansion only (simpler, but drops that name).

### 4.5 Generic function types in an expansion

A generic function's type starts with its forall list (3.3.5).

- [x] **a. forall in an expansion.** Allowed. Any `<Type>` may be an
  alias's expansion, a generic function type included. Every limit on
  where such a type may appear, such as 7.5.3.9 (not in an impl header or
  a bound), applies to the expansion wherever the alias is used.

  ```
  (type Endo = [[forall T] T -> T])
  (define id : Endo = {fn [forall T] |x : T -> T| x})   ; ok
  (impl [Show Endo] ...)
      ; error: Endo is [[forall T] T -> T], which cannot be in an impl header  [7.5.3.9]
  ```

  - Why: an alias is a substitution, so it should name any type that can
    be written. A special case would break erasability (§5.1). Generic
    function types are the longest types to write.
  - Cost accepted: `Endo` does not look generic. The error has to show the
    expansion (§4.4).
  - Rejected: no forall in an expansion until 11.7.5 is settled (a special
    case that leaves out the types most worth naming); forall without
    bounds (7.2.6 is about headers, so the line would be new).
- [x] **b. Bounds.** Allowed inside the expansion, as in
  `[[forall T with [Shape T]] T -> f64]`. 7.2.6 forbids bounds in the
  header only, and the header of an alias still holds none.
- [x] **c. Mixing.** 7.1.2 covers it as written: the header's parameters
  are in scope in the expansion, so its forall may not reuse their names.
  `(type [Lift A] = [[forall B with [Convert B A]] A -> B])` is fine, and
  `[[forall A] ...]` inside it is an error.

### 4.6 The word "alias"

The spec already uses "alias" for mod aliases (9.4): lint shadowing says
"an alias", there is lint `explicit_default_alias`, and 4.2.6 says "alias
cycles (11.3.4)" for these aliases.

- [x] **a. Terms.** Mod aliases are renamed, and a bare "alias" in the
  spec means a type alias. 9.4, 4.1.7, 4.7.3 (lint shadowing and lint
  `explicit_default_alias`) and every other mention of a mod alias change
  to the new term.
  - Why: "type alias" is the common term for this feature, and one word
    meaning one thing is easier to read than qualifying it everywhere.
  - Cost accepted: edits to 9.4 and a lint rename.
  - Rejected: always writing "type alias" and "mod alias" in full (two
    meanings stay on one word); renaming type aliases (fights the common
    term).
  - [x] The new term is **prefix**: "(mod a::b::c) binds the prefix c",
    and "a prefix is not a value; it can only appear on the left of ::"
    (9.4.7). Lint `explicit_default_alias` becomes
    `explicit_default_prefix`.
    - Why: it says exactly where the name can stand.
    - Rejected: module handle (suggests a run-time object); qualifier
      (longer and more technical); mod name (confused with the module's
      real name, 9.4.8).
- [x] **b. Shadowing.** A local named like an alias, such as `Grid`,
  warns under lint shadowing. 4.1.8 covers it unchanged, since an alias is
  a top-level name (§2.3).

### 4.7 Docs for aliases

4.6 requires docs on every declaration (lint missing_doc).

- [x] **a. Entries.** As for a struct (4.6.5.1): a summary and a `type`
  entry for each header parameter. Examples are allowed, and any other
  entry is an error.

  ```
  ;: Two values of one type.
  ;: type T: the type of both values
  (type [Twin T] = [Pair T T])
  ```

  - Why: an exported alias appears in public signatures (§4.1), so it
    needs docs like any type, and its header reads like a struct's.
  - Rejected: a summary only (a generic alias's parameters go
    undocumented); no doc required (exempts names that public signatures
    use).
- [x] **b. Rendering.** An alias's own entry shows its expansion, as
  `Grid = [List [List u8]]`. In other signatures the alias stays as
  written and links to that entry.
  - Why: as in §4.4, the name comes first and the expansion is one step
    away.
  - Rejected: expanding inline in every signature (long signatures get
    longer); the name with no link.

### 4.8 A lint for thin aliases

- [x] `(type UserId = u32)` does not warn. There is no lint for thin
  aliases.
  - Why: whether the author wanted a distinct type cannot be read from the
    code, and every warning needs a lint (4.7.3.1) that people then have
    to allow.
  - Rejected: a lint for aliases of a single primitive (false alarms on
    aliases such as `(type Byte = u8)`).

---

## 5. Constraints on type aliases

Any later change to aliases, such as allowing constructors through them
(§4.2), must keep them:

1. **Erasable**: replacing every alias by its expansion leaves a program
   that means the same, gives the same canonical text, and gets the same
   errors apart from their wording, or transparency (§2.2) is broken.
   - No check may treat an alias differently from its expansion (§2.6,
     §2.7).
2. **Finite**: expanding every alias in a program finishes, or the type
   checker might not (§2.5).
3. **No new types**: an alias never creates a type that a struct or enum
   could not already name, or it competes with the one-field struct as the
   way to make a distinct type.
4. **Location-independent in text**: no text whose job is to identify a
   value may depend on which alias a module used (§2.8, 8.10.2.6).
5. **No leaks**: an alias never makes a private type reachable from
   another module (§2.10).

Display (§4.4) and docs (§4.7) may show aliases freely, since they are not
canonical text.

Nothing in §4 is open.

---

## Notes

- 2026-12-01, type aliases: considered transparent aliases, opaque aliases
  (newtype style), and aliases opaque outside their module. Chose fully
  transparent: a one-field struct already gives a distinct type, so an
  alias only needs to be shorthand.
- 2026-12-01, syntax: chose `(type <Identifier> = <Type>)` and
  `(type <Type Header> = <Type>)`, reusing the struct header (2.5.2.3) and
  `define`'s `=`.
- 2026-12-01, constructors through an alias: considered types only, types
  and constructors, and types only with a planned revisit. Chose types
  only: an alias stays a `<Type>`, a construction always names what it
  builds, and loosening it later breaks nothing.
- 2026-12-01, private aliases in public signatures: considered an error
  (9.6.6 checks names), allowed (checks expansions), and allowed with a
  lint. Chose an error: importers only ever see names they can reach, and
  9.6.6 stays one rule.
- 2026-12-01, forall in an expansion: considered any `<Type>`, no forall
  until 11.7.5, and forall without bounds. Chose any `<Type>`: an alias
  stays a plain substitution, and the existing limits on generic function
  types apply to the expansion.
- 2026-12-01, error messages: considered as written plus the expansion,
  expansion only, and alias only. Chose as written plus the expansion:
  it matches the code and explains errors that exist only through the
  expansion.
- 2026-12-01, terms: chose to rename mod aliases to prefixes, so a bare
  "alias" means a type alias, over writing both terms in full or renaming
  type aliases.
