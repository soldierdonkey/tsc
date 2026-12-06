# builtins-prelude-traits

Design the prelude's traits and their impls for the built-in types. The
built-ins are methods of traits (`#operators_are_methods`), but the traits
are only working names, and `compiler/check/src/prelude.rs` hard-codes them
for the provisional interpreter (`#open_prelude_traits`). This todo settles
what the prelude is made of, which traits it holds and which types
implement each. It also settles what stays in the compiler. The prelude's
place in the standard library is `#open_standard_library`. Syntax is
hypothetical.

- **Area:** `builtins`
- **Added:** 2026-12-05
- **Progress:** 0/6 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

Settled on 2026-12-05. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Two kinds of standard name ([why](#the-prelude-is-small-and-unqualified)) | A small unqualified prelude, plus qualified modules under `std::`. Carried over from `#open_standard_library`. |
| Where the traits live ([why](#the-built-in-traits-live-in-the-prelude)) | The built-in traits live in the prelude. Carried over from `#operators_are_methods`. |
| Name clashes ([why](#the-prelude-is-small-and-unqualified)) | A top-level name the prelude already has is an error, and a local one warns (`#unique_top_level_names`, `#shadowing`). Carried over. |

## Steps

- [ ] Settle the [open questions](#open-questions), most consequential
      first (`/resolve`).
- [ ] Make the edits in [Spec changes](#spec-changes): declare each trait,
      its methods and its impls, and drop the working names.
- [ ] Bring `compiler/check/src/builtins.rs` and `prelude.rs` in line with
      the spec (`BTrait`, signatures, impl table), and run `cargo test` in
      `compiler/`.
- [ ] Update `tools/vscode-tsc/build-grammar.js` and rerun `node
      build-grammar.js`, if a built-in name or type changed. Run the
      extension tests.
- [ ] Run `node tools/vscode-tsc/check-refs.js`; it must report nothing.
- [ ] Move the reasoning into the spec as `why:` lines, update
      `docs/area-map.md`, and delete this todo with its `docs/TODO.md` row.

## Files

- `spec/builtins.tscd` (`#open_prelude_traits`, `#arithmetic_traits`,
  `#comparison_traits`, `#bits_trait`, `#cast_traits`, `#get_trait`,
  `#map_fold_zip_traits`, `#unbox`)
- `spec/programs.tscd` (`#open_standard_library`)
- `spec/traits.tscd`, `spec/canonical-text.tscd`, `spec/types.tscd`, where
  they name a prelude trait
- `compiler/check/src/builtins.rs`, `compiler/check/src/prelude.rs`
- `compiler/eval/src/builtins.rs`, if an impl moves
- `tools/vscode-tsc/build-grammar.js`
- `docs/area-map.md`, `docs/README.md`, if the todo adds an area or a file

## The model

The prelude is what every program sees without writing `mod`. It holds
three kinds of thing.

| Kind | Examples | Where it is defined |
|------|----------|---------------------|
| Built-in types | `i32`, `f64`, `bool`, `string`, `[List T]` | The compiler. See [question a](#shape). |
| Traits | `Add`, `PartialEq`, `Zero`, `Widen`, `Get` | The prelude. |
| Impls of the traits for the built-in types | `[Add i32]`, `[Zero f64]` | The prelude, or the compiler's table. See [question c](#shape). |

Operators and the other built-in functions are methods of these traits, so
`+` on a struct works when the struct implements `Add` (`#operators_by_impl`).
The special forms (`print`, `panic`, `assert`, `list`, `array`, `value_of`)
are not trait methods and stay in the compiler (`#builtin_special_forms`,
`#list_array_not_values`).

The traits so far, with their working names, are in
[the trait set](#the-trait-set).

### The trait set

| Group | Traits (working names) | Spec |
|-------|------------------------|------|
| Arithmetic | `Add`, `Subtract`, `Multiply`, `Divide`, `Remainder`, `Pow`, `Powf`, `Abs`, `Neg`, `Zero`, `One` | `#arithmetic_traits` |
| Comparison | `PartialEq`, `PartialOrd`, and the min, max and clamp methods | `#comparison_traits` |
| Bitwise | one trait, name open (`bineq`'s trait is unnamed) | `#bits_trait`, `#bineq` |
| Casts | `Widen`, `TryAs`, `Wrap` | `#cast_traits` |
| Containers | `Get`, `MapItems`, `Fold`, `Zip`, `Unwrap` | `#get_trait`, `#map_fold_zip_traits`, `#unbox` |
| Text | `Canonical`, `ToString` | `#canonical_and_magic`, `#to_string` |

## Reasoning

### The prelude is small and unqualified

- [x] Core names come in automatically. Specialized structures live under
  `std::` and need `mod`.
  - Why: common code stays short, specialized structures are visible at the
    top of each file that uses them, and new structures go under `std::`
    without taking names in every file (`#open_standard_library`).
  - Cost accepted: two kinds of standard name, and a line between them that
    has to be defended. Moving a name across the line later breaks
    programs.

### The built-in traits live in the prelude

- [x] A built-in function that works on several types is the method of a
  prelude trait, and each type it works on has an impl.
  - Why: a program gives its own type an operator by implementing the
    trait, and generic code can bound on it (`#operators_are_methods`,
    `#operators_by_impl`).

## Spec changes

- `#open_prelude_traits` closes, entry by entry, as each question below is
  settled. Each "working name" in `#arithmetic_traits`,
  `#comparison_traits`, `#bits_trait`, `#cast_traits`, `#get_trait`,
  `#map_fold_zip_traits` and `#unbox` becomes a settled name.
- `#operators_are_methods` "Until then, each entry of this section names its
  traits by their working names" is dropped once the traits are declared.
- `#open_standard_library` closes the question on whether the prelude is a
  real module, `std::prelude`, once [question b](#shape) is settled.
- `#prelude_trait_examples` is revisited once the traits are declared, since
  it marks examples that use a prelude trait.

## Open questions

Ranked by how much other design rests on the answer and how costly it
would be to change later. The shape comes first: every other answer lands
in whatever the shape is.

### Shape

What the prelude is, and what stays in the compiler.

- [ ] **a. Primitive types.** Are the primitive types and their literals
  built into the compiler and always in scope, so the prelude does not
  export them? Leaning: yes. The lexer already needs them (`NumType`), and
  a program should not be able to shadow `i32`.
  - [ ] Do associated items on primitives, such as a `MAX`, live in a
    library module?
- [ ] **b. Source or table.** Are the prelude's trait declarations written
  in tsc source that the compiler loads at start-up, or a table in the
  compiler? Is the prelude a real module, `std::prelude`, that can also be
  written qualified (`#open_standard_library`)? Leaning: source, so the
  spec's `hypothetical:` declarations become the real ones.
- [ ] **c. Impls for the built-in types.** Are they written out one by one,
  generated by a rule, or left to a macro (`#open_macros`)? Which impls the
  compiler must keep, because nothing in the language can express them
  (`+` on `i32`)? Leaning: the compiler keeps the intrinsics, and the
  prelude declares the traits and the impls over them. How many impls that
  is will show how much macros are needed.
- [ ] **d. Area.** Does this stay in `builtins`, or does the prelude get an
  area of its own, `prelude`, with `spec/prelude.tscd`? A new area means
  rule 1 of `AGENTS.md`: the area index, the area map and `#open_<area>`.
  Leaning: stay in `builtins` until the prelude is source.

### Arithmetic and comparison

Every numeric program rests on these, and a renamed trait breaks every
bound written against it.

- [ ] **a. A bundle trait.** Does a `Num` trait exist, with supertraits and
  no methods (`#trait_aliases`), to bundle the arithmetic traits for bounds?
  If so, do types opt in, or does one blanket impl cover every type with
  the operators?
- [ ] **b. min, max and clamp.** Do they move to `Ord`, as
  auto-implementations? `clamp` gives nan for a NaN (`#clamp`), but what
  min and max do with a NaN is open.
- [ ] **c. The comparison traits.** Confirm the four traits, their names and
  which methods sit where. Does `!=` exist, as an auto-implementation? Do
  string, char and bool get `Ord` (`#open_char_ordering`)? Do floats get a
  total-order comparison, as a function or a wrapper type, so they can be
  sorted? When is a signaling NaN detected?
- [ ] **d. `+` on strings (`#string_plus`).** `string` implements `Add`, so
  generic numeric code accepts strings and `+` is not commutative, or
  joining gets a name of its own.
- [ ] **e. Zero, One and abs.** Do types other than the numerical ones
  implement `Zero` and `One`? Is `abs` implemented for unsigned types, as
  the identity? Is `Powf` the right name?

### Which types implement what

- [ ] **a. The small types and containers.** Which traits do Unit, Never,
  bool, char, string, `[List T]`, `[Option T]`, `[Result T E]`, `[Pair A B]`
  and `[Map K V]` implement? Does a `Map`'s key need `Eq`, or a hash trait?
  Do the containers and pairs get `<`, as a lexicographic order, when their
  items have it (`#ordering_numerical_only`, `#pair_equality`)?
- [ ] **b. Automatic impls.** What does an automatic impl produce for a
  struct or enum (`#open_automatic_impls`, `#open_to_string_text`)? Several
  answers above wait on it.
- [ ] **c. Bitwise (`#bits_trait`).** One `Bits` trait, or one for the logic
  operations and one for the shifts? Which types implement it
  (`#open_bits_types`)? Does `bineq`'s trait get a name, and become closed
  so programs may not implement it, once closed traits are designed?
- [ ] **d. Casts (`#cast_traits`).** Are the `Widen` pairs written out or
  generated by a rule (`#open_widen_pairs`)? Which pairs do `TryAs` and
  `Wrap` have? May a program add `Widen` impls for its own types?

### Containers and mixed-type traits

Lower on the list: they extend the prelude without changing its shape.

- [ ] **a. List operations.** Do `len` and the other list operations
  (`#open_list_operations`) become methods of shared traits too? `contains`
  and the like would need a bound.
- [ ] **b. Mixed-type traits.** Which does the prelude hold, with `given`,
  and under what names? The seed is `[Scale V S Out]` given `V S`, with the
  method `scale`.
- [ ] **c. Text traits.** Declare `Canonical` and `ToString`
  (`#canonical_and_magic`, `#to_string`), which are named but not
  declared.

## Notes

- 2026-12-05, area: considered a new `prelude` area and the existing
  `builtins`. Kept `builtins` for the draft: the spec text is in
  `spec/builtins.tscd`, and no prelude source exists yet. Left open as
  [Shape, d](#shape).
