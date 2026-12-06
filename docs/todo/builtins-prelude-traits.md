# builtins-prelude-traits

Design the prelude's traits and their impls for the built-in types. The
built-ins are methods of traits (`#operators_are_methods`), but the traits
are only working names, and `compiler/check/src/prelude.rs` hard-codes them
for the provisional interpreter (`open_prelude_traits`). This todo settles
what the prelude is made of, which traits it holds and which types
implement each. It also settles what stays in the compiler. The prelude's
place in the standard library is `#open_standard_library`. Syntax is
hypothetical.

- **Area:** `builtins`
- **Added:** 2026-12-05
- **Progress:** 4/7 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

Settled on 2026-12-05. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Two kinds of standard name ([why](#the-prelude-is-small-and-unqualified)) | A small unqualified prelude, plus qualified modules under `std::`. Carried over from `#open_standard_library`. |
| Where the traits live ([why](#the-built-in-traits-live-in-the-prelude)) | The built-in traits live in the prelude. Carried over from `#operators_are_methods`. |
| Name clashes ([why](#the-prelude-is-small-and-unqualified)) | A top-level name the prelude already has is an error, and a local one warns (`#unique_top_level_names`, `#shadowing`). Carried over. |
| Source or table ([why](#the-prelude-is-tsc-source)) | The prelude's traits and impls are tsc source, loaded before the program. The interpreter loads it as if prepended to the program; the compiler's table shrinks to what source cannot express. |
| Scope ([why](#the-todo-settles-the-prelude-traits-only)) | This todo settles the prelude's traits, their names and methods, and the impls for built-in types. Automatic impls (`#open_automatic_impls`), the list operations (`#open_list_operations`), `to_string` text for containers (`#open_to_string_text`) and when a signaling NaN is detected stay open in the spec. Impls that wait on them are hand-written for now, or left out. |
| Impls for the built-in types ([why](#impls-on-built-in-types-are-written-out)) | Written out in the prelude source, one impl per type and trait, each body an intrinsic. No family traits or blanket impls over the primitives. Restructured once macros exist (`#open_macros`). |
| Intrinsic bodies | A method body only the compiler can give is the keyword `intrinsic`, valid only in the prelude: `(impl [Add i32] + = intrinsic)`. The impl header names the type and method. |
| Primitive types | Built into the compiler and always in scope, not exported by the prelude; no program can shadow `i32`. Items such as a type's `MAX` are left to a later design. |
| A real module | The prelude is the module `std::prelude`. Its names are in scope unqualified everywhere, and can also be written qualified, as `std::prelude::Add`. |
| File | `std/prelude.tsc` at the repo root, embedded by the compiler. Later `std::` modules go under `std/` too. |
| Area | Stays `builtins`. The trait entries stay in `spec/builtins.tscd`, and the prelude source maps to `builtins` in the area map. |
| Settled names | `Add`, `Subtract`, `Multiply`, `Divide`, `Remainder`, `Pow`, `Abs`, `Neg`, `Zero`, `One`, `Widen`, `TryAs`, `Wrap`, `Get`, `MapItems`, `Fold` and `Zip` keep their working names. `Unwrap` becomes `Unbox`, after its method `unbox`. |
| A bundle trait ([why](#num-bundles-the-arithmetic-traits)) | The prelude has `Num`, a trait with supertraits and no methods (`#trait_aliases`). Each numerical type opts in with a written-out `(impl [Num T])`, and a program's type opts in the same way. No blanket impl. |
| Num's supertraits | `(trait [Num T] with [Add T] [Subtract T] [Multiply T] [Divide T] [Remainder T] [Zero T] [One T])`. Not `Neg`, `Abs` or `Pow`. |
| `+` on strings ([why](#strings-keep-plus)) | `string` implements `Add`, so `+` joins strings (`#string_plus`). It does not implement `Num`. |
| Zero and One | Implemented by the numerical types only. |
| abs on unsigned types | Every unsigned type implements `Abs`, as the identity: `(abs 5_u32)` returns 5. |
| powf's trait | `PowFloat`, replacing the working name `Powf`. The method stays `powf`. |
| Mixed-type traits ([why](#scale-is-the-one-mixed-type-trait)) | The prelude holds one: `(trait [Scale V S Out] given V S scale : [V S -> Out])`. It has no impls for the built-in types. More domain-specific ones belong under `std::`. |
| Comparison traits ([why](#four-comparison-traits-and-not-equal)) | `PartialEq` holds `==` and auto-implements `!=` as `(not (== a b))`. `PartialOrd`, over `PartialEq`, holds `<` and auto-implements `>`, `<=` and `>=`. `Eq`, over `PartialEq`, and `Ord`, over `Eq` and `PartialOrd`, have no methods. Floats implement only `PartialEq` and `PartialOrd`. `!=` is a new built-in name. |
| min, max and clamp ([why](#min-max-and-clamp-are-partialord-methods)) | Auto-implemented methods of `PartialOrd`, built from `<`. The float impls override them so that a NaN in any argument gives nan, in either order (IEEE 754-2019 `minimum` and `maximum`), as `clamp` already does (`#clamp`). The interpreter's `MinMax` goes. |
| Comparison impls for the small types and containers ([why](#containers-compare-where-the-order-is-intuitive)) | `PartialEq` and `Eq` for Unit, Never, `[List T]`, `[Array T N]`, `[Option T]`, `[Result T E]`, `[Pair A B]`, `[Box T]` and `[Map K V]`, each bounded on its items. `PartialOrd` and `Ord` for Unit, Never, `List`, `Array` and `Pair` (lexicographic, pairs in field order), `Box` (by contents) and `Option` (`None` < `Some`, then by value), each bounded on its items. `Result` and `Map` have no `<`. A Map's key bound goes to `#open_map`. |
| Ordering beyond numbers | string, char and bool implement `PartialOrd` and `Ord`: char by code point, string lexicographic by code point, bool with `false` < `true`. |
| A total order for floats | Not in this todo. A function such as `total_cmp` or a wrapper type comes with a sorting design; adding either later breaks nothing. |
| bineq's trait | `BinEq`, to become closed once closed traits are designed (`#bineq`). |
| Bitwise traits ([why](#one-bitwise-trait-per-operation)) | One trait per operation: `BitNot`, `BitAnd`, `BitOr`, `BitXor`, `Shl` and `Shr`. The fixed-size integers, the size types and `ibig` implement all six (`ibig` as infinite two's complement); `ubig` all but `BitNot`. Floats, bool and char implement none. |
| A bits bundle | `(trait [Bits T] with [BitNot T] [BitAnd T] [BitOr T] [BitXor T] [Shl T] [Shr T])`, opted into like `Num` by the fixed-size integers, the size types and `ibig`. |
| Widen impls | Written out, one impl per pair (follows from "Impls for the built-in types"). |
| Integer to float ([why](#as-never-crosses-into-floats)) | No integer type widens to a float type: `(as [f64] 7)` is an error. Crossing goes through `try_as`, or a named function added later. |
| Unsigned to signed | An unsigned type widens to every wider signed type, such as `u8` to `i16` and `u32` to `i64`, in written-out `Widen` impls. |
| TryAs and Wrap pairs | `TryAs`: every ordered pair of numerical types, integer and float both ways, plus `u32` to char. `Wrap`: every pair of integer types whose target is fixed-size. |
| What try_as accepts | `try_as` succeeds only when the value is represented exactly: `(try_as [i32] 2.5)` and an `i64` above 2^53 into `f64` are `Option.None`. Rounding comes later as named functions. |
| Widen in programs | A program may implement `Widen` for its own types, within the orphan rule (`#orphan_rule`). |
| Parse | A prelude trait, `(trait [Parse T] parse : [string -> [Result T ParseError]])`, implemented by the numerical types, bool and char (`#parse`). |
| Text traits | `(trait [Canonical T] canonical : [T -> string])` and `(trait [ToString T] to_string : [T -> string])`, with the impls `#builtin_canonical_impls` and `#to_string` already list. |
| `!=` as a token | `!=` joins the fixed set of symbol tokens (`#maximal_munch`) and is a word for spacing (`#spacing_categories`), like `==`. |
| Wider is transitive | `#as_widens` closes its pairs under transitivity: `u64` and every type wider than `u32` is wider than char. 119 Widen impls, identities included. |
| TryAs identities | "Every ordered pair" includes a type with itself, as Widen's identity impls do: `[TryAs u8 u8]`. |
| Shifts on big types | ubig and ibig have no width: `shl` drops no bits on them, and no shift is too wide. |
| clamp's panic kind | Prelude source cannot panic with a kind (`#open_prelude_panic_kinds`), so `PartialOrd`'s `clamp` body calls `(panic "bad_bounds")` for now. Every built-in `PartialOrd` impl gives `clamp = intrinsic`, so only a program's own ordered type meets the default. |

## Steps

- [x] Settle the [open questions](#open-questions), most consequential
      first (`/resolve`).
- [x] Make the edits in [Spec changes](#spec-changes): declare each trait,
      its methods and its impls, and drop the working names.
- [x] Write the prelude source, `std/prelude.tsc`: each trait, its methods
      and its impls, matching the spec. Map `std/` to `builtins` in
      `docs/area-map.md`.
- [x] Load the prelude in the interpreter as the module `std::prelude`,
      its names in scope unqualified in every module, as if prepended to
      the program. Add the keyword `intrinsic` (`Keyword` in
      `compiler/syntax/src/token.rs`). Cut `compiler/check/src/builtins.rs`
      and `prelude.rs` down to what the source cannot express (`BTrait`,
      signatures, impl table). Lex `!=` (`#maximal_munch`). Replace the
      Rust comments' citations of deleted or renamed ids
      (`open_prelude_traits`, `open_widen_pairs`, `bitwise_stack_types`,
      now `#bitwise_types`) and the interim list in `compiler/README.md`
      ("Until the prelude is loaded"). Run `cargo test` in `compiler/`.
- [ ] Update `tools/vscode-tsc/build-grammar.js` (the keyword `intrinsic`,
      `!=`, and every renamed or new built-in name and trait) and rerun
      `node build-grammar.js`. Run the extension tests.
- [ ] Run `node tools/vscode-tsc/check-refs.js`; it must report nothing.
- [ ] Move the reasoning into the spec as `why:` lines, update
      `docs/area-map.md`, and delete this todo with its `docs/TODO.md` row.

## Files

- `spec/builtins.tscd` (`open_prelude_traits`, `#arithmetic_traits`,
  `#comparison_traits`, `#equality`, `#ordered_types`,
  `#bineq`, `#bits_trait`, `#cast_traits`, `#parse`, `#to_string`,
  `#get_trait`, `#map_fold_zip_traits`, `#unbox`)
- `spec/programs.tscd` (`#open_standard_library`)
- `spec/types.tscd` (`open_char_ordering`, `#open_map`)
- `spec/traits.tscd`, `spec/canonical-text.tscd`, where they name a
  prelude trait
- `std/prelude.tsc`, new
- `compiler/check/src/builtins.rs`, `compiler/check/src/prelude.rs`
- `compiler/syntax/src/token.rs`, for the keyword `intrinsic`
- `compiler/eval/src/builtins.rs`, if an impl moves
- `tools/vscode-tsc/build-grammar.js`
- `docs/area-map.md`, for `std/`

## The model

The prelude is what every program sees without writing `mod`. It is the
module `std::prelude`, written in `std/prelude.tsc`, and its names can
also be written qualified. It holds three kinds of thing.

| Kind | Examples | Where it is defined |
|------|----------|---------------------|
| Built-in types | `i32`, `f64`, `bool`, `string`, `[List T]` | The compiler. |
| Traits | `Add`, `PartialEq`, `Zero`, `Widen`, `Get` | The prelude's tsc source. |
| Impls of the traits for the built-in types | `[Add i32]`, `[Zero f64]` | The prelude's tsc source, one impl per type and trait, with intrinsic bodies. |

Operators and the other built-in functions are methods of these traits, so
`+` on a struct works when the struct implements `Add` (`#operators_by_impl`).
The special forms (`print`, `panic`, `assert`, `list`, `array`, `value_of`)
are not trait methods and stay in the compiler (`#builtin_special_forms`,
`#list_array_not_values`).

The traits, with their settled names, are in
[the trait set](#the-trait-set).

### The trait set

| Group | Traits | Spec |
|-------|--------|------|
| Arithmetic | `Add`, `Subtract`, `Multiply`, `Divide`, `Remainder`, `Pow`, `PowFloat`, `Abs`, `Neg`, `Zero`, `One`, and the bundle `Num` | `#arithmetic_traits` |
| Mixed-type | `Scale` | `#arithmetic_traits` |
| Comparison | `PartialEq` (with `!=`), `Eq`, `PartialOrd` (with `>`, `<=`, `>=`, `min`, `max`, `clamp`), `Ord`, and `BinEq` | `#comparison_traits`, `#bineq` |
| Bitwise | `BitNot`, `BitAnd`, `BitOr`, `BitXor`, `Shl`, `Shr`, and the bundle `Bits` | `#bits_trait` |
| Casts | `Widen`, `TryAs`, `Wrap`, `Parse` | `#cast_traits`, `#parse` |
| Containers | `Get`, `MapItems`, `Fold`, `Zip`, `Unbox` | `#get_trait`, `#map_fold_zip_traits`, `#unbox` |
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

### The prelude is tsc source

- [x] The prelude's trait declarations and impls are written in tsc source,
  which the compiler loads before the program. Until a compiler exists,
  the interpreter loads it as if it were prepended to the program.
  - Why: the prelude can then be tested and iterated on before any
    compiler exists, with the examples and the interpreter. The spec's
    `hypothetical:` declarations become the real ones, so the spec and the
    code have one source.
  - Why not a table in the compiler: the declarations would live in the
    spec and in Rust and drift apart, and the README's Shortcuts row
    allows hard-coding only in the interpreter.
  - Cost accepted: the interpreter needs a way to load the prelude ahead
    of the program, and the language a way to mark what source cannot
    express (Decisions, "Intrinsic bodies").
  - Rejected: a table in the compiler; the source as the design but a
    table until the compiler exists, which would delay testing the
    prelude.

### The todo settles the prelude traits only

- [x] This todo settles the traits, their names and methods, and the impls
  for the built-in types. Neighbouring designs stay open where the spec
  already has them: automatic impls, the list operations, `to_string` text
  for containers, and when a signaling NaN is detected.
  - Why: the prelude is source, so a later design that adds a trait or an
    impl is an edit to a file. A short todo reaches a prelude to play with
    soonest, and each other design gets its own todo.
  - Cost accepted: some impls stay provisional. Containers get `ToString`
    later, lists get `len` and the like later, and a struct's `==` stays
    hand-written until automatic impls exist.
  - Rejected: settling all four here, which roughly doubles the todo and
    takes in traits-area and API design; settling here whatever fixes a
    trait's shape, which needs a judgement on each question.

### Impls on built-in types are written out

- [x] Each impl for a built-in type is written out in the prelude source,
  one per type and trait, and its body is an intrinsic. Once macros exist
  (`#open_macros`), the impls are restructured to use them.
  - Why: completely explicit, with no new trait machinery, and every impl
    can be found by searching. Macros can shrink it later without
    changing what it means.
  - Cost accepted: about 18 numerical types times about 15 traits, some
    300 short impls, so changing one trait touches every type until
    macros exist.
  - Rejected: family traits such as `Integer` with blanket impls, which
    make the family traits public API and need closed traits to keep
    programs from overlapping them; a script that generates the impls,
    which moves edits out of tsc source.

### Num bundles the arithmetic traits

- [x] The prelude declares `Num`, with the arithmetic traits as
  supertraits and no methods. Each numerical type implements it in a
  written-out impl, and a program's type implements it the same way.
  - Why: generic numeric code writes one bound. Taking the name now
    avoids a breaking change later, since a name the prelude adds is an
    error in every program that already defines it
    (`#unique_top_level_names`). Opting in matches the written-out impls.
  - Cost accepted: a type with every operator is still not `Num` until it
    says so, and one more impl per numerical type.
  - Rejected: no `Num`, which leaves numeric bounds long and makes the name
    costly to add later; one blanket impl over the supertraits, which
    would be the prelude's only blanket impl and stops a program from
    writing its own `Num` impl.

### Strings keep plus

- [x] `string` implements `Add`, and `+` joins strings. It does not
  implement `Num`.
  - Why: `Num` is opt-in, so code bounded on `Num` already rejects
    strings, and only code bounded on a bare `[Add T]` sees them. `+` is
    short and familiar, and the spec's examples stay.
  - Cost accepted: `+` is not commutative on strings, so code bounded on
    `[Add T]` cannot assume it is.
  - Rejected: a name of its own for joining, such as `++`, which adds a
    name, breaks today's examples, and belongs with the list operations
    (`#open_list_operations`), which can still add it later.

### Scale is the one mixed-type trait

- [x] The prelude holds one mixed-type trait, `[Scale V S Out] given V
  S`, with the method `scale`. Mixed operations that are more domain
  specific belong in `std::` modules.
  - Why: a vector or matrix times a scalar is the most common mixed
    operation, and a shared name lets libraries agree. A name the prelude
    adds later breaks the programs that took it
    (`#unique_top_level_names`), so the common one is taken now.
  - Cost accepted: the declaration is fixed before any library has used
    it, and every program loses the top-level name `scale`.
  - Rejected: none for now, which leaves each library its own name (the
    matrix example's `times`) and makes `scale` costly to add later;
    `Scale` with an inverse and `Dot`, which guesses more names, and
    `Dot` belongs under `std::`.

### Four comparison traits, and not-equal

- [x] The working design of `#comparison_traits` stands, with its names:
  `PartialEq`, `Eq`, `PartialOrd` and `Ord`. `PartialEq` also
  auto-implements `!=`.
  - Why: NaN breaks reflexive equality and total order, so the promises
    keep floats out of map keys and sorting without a wrapper. The names
    are the ones most readers know. `!=` is common, and `(not (== a b))`
    is noisy in prefix code; an impl can still override it.
  - Cost accepted: four names, a choice between `PartialOrd` and `Ord` in
    every bound, and one more operator name.
  - Rejected: the same traits without `!=`; two traits, `Eq` and `Ord`,
    implemented by floats, which lets NaN silently break map keys and
    sorting.

### min, max and clamp are PartialOrd methods

- [x] `min`, `max` and `clamp` are auto-implemented methods of
  `PartialOrd`, built from `<`. The float impls override all three: a NaN
  in any argument gives nan, whatever its position.
  - Why: one name for every ordered type, floats included, and generic
    code bounded on `PartialOrd` gets them with no extra bound. One NaN
    rule then covers all three, the one `clamp` already has.
  - Why not `Ord`: floats do not implement it, and a method name belongs
    to one trait, so floats would need names of their own.
  - Cost accepted: on a partial order the default built from `<` is
    lopsided, so `(min nan 1.0)` and `(min 1.0 nan)` would differ. Floats
    override it, and a program's own partial order must too.
  - Rejected: methods of `Ord`, with `fmin`, `fmax` and `fclamp` for
    floats; a trait of their own, `MinMax`, which every ordered type must
    opt into.

### Containers compare where the order is intuitive

- [x] Every container has `PartialEq` and `Eq` when its items do, and so
  do Unit and Never. A container has `PartialOrd` and `Ord` only where the
  order is intuitive: lexicographic on `List`, `Array` and `Pair`, by
  contents on `Box`, and `None` < `Some` on `Option`. Unit has one value
  and Never none, so both are ordered too. `Result` and `Map` have no `<`.
  - Why: lexicographic order on sequences and pairs is the order anyone
    expects, and sorting lists of pairs or lists is common. Some > None is
    intuitive. The author on Option: "while this sounds like a one-off
    exception, the rule will apply for future enums": an enum is ordered
    when its meaning gives an intuitive order, not by declaration order.
  - Why not `Result`: an `Ok` and an `Error` have no order that makes
    sense.
  - Cost accepted: whether an enum is ordered is a judgement on each enum,
    and needs a `why:` line where it is given.
  - Rejected: order on every container, with enums ordered by variant
    order, which locks in an arbitrary order; equality only, which leaves
    lists of pairs unsortable.
  - The key bound of `[Map K V]` belongs to the design of maps
    (`#open_map`), which this todo leaves open
    ([scope](#the-todo-settles-the-prelude-traits-only)).

### One bitwise trait per operation

- [x] Each bitwise operation has its own trait: `BitNot`, `BitAnd`,
  `BitOr`, `BitXor`, `Shl` and `Shr`. The working name `Bits` becomes
  their bundle, opted into like `Num`.
  The fixed-size integers, the size types and `ibig` implement all six;
  `ubig` implements all but `BitNot`. Floats, bool and char implement
  none.
  - Why: the arithmetic traits already have one trait for each operation
    (`#arithmetic_traits`). Each type then takes exactly what it supports:
    `(bit_not 0_ubig)` would have infinitely many 1 bits, while `ibig`
    acts as infinite two's complement, so `(bit_not 0_ibig)` is -1. A
    program's bit set can take the logic without the shifts.
  - Cost accepted: six names, and a seventh for the bundle.
  - Rejected: one `Bits` trait, which shuts out the big types because of
    `bit_not`; two traits, logic and shifts, where `ubig` fits neither.

### as never crosses into floats

- [x] No integer type has a `Widen` impl to a float type. A conversion
  from an integer to a float goes through `try_as`, or a named function
  added later.
  - Why: the fewest impls and one plain rule for `as`.
  - Cost accepted: converting an integer to a float is common, and
    `(try_as [f64] n)` gives an Option even for an `i32`, which always
    fits.
  - Rejected: widening where the float holds every value exactly (`i32`
    to `f64`, `i64` to `f128`); every pair, rounding to nearest, which
    makes `as` lose precision and fail its rule that it never fails
    (`#as_widens`).

## Spec changes

Made on 2026-12-05. The ids these edits deleted are written without `#`.

- `open_prelude_traits` closes: each of its entries is settled in
  [Decisions](#decisions) or handed off (below). Each "working name" in
  `#arithmetic_traits`, `#comparison_traits`, `#bits_trait`,
  `#cast_traits`, `#get_trait`, `#map_fold_zip_traits` and `#unbox`
  becomes a settled name.
- `#operators_are_methods` "Until then, each entry of this section names its
  traits by their working names" is dropped once the traits are declared.
- `#open_standard_library` closes the question on whether the prelude is a
  real module: it is `std::prelude`, and can also be written qualified.
- `open_char_ordering` closes: chars are ordered by code point.
- `open_prelude_traits` hands off what this todo leaves open
  ([why](#the-todo-settles-the-prelude-traits-only)): the question on
  when a signaling NaN is detected becomes an open item of its own in
  `#open_builtins`, cited from `#nan_comparison`, so does the question of a
  total order for floats, and the question on list
  operations as trait methods moves into `#open_list_operations`.
- `#ordered_types` widens to string, char, bool, Unit, Never
  and the ordered containers, and `#equality` adds `Eq` beside `PartialEq`
  ([why](#containers-compare-where-the-order-is-intuitive)). `#open_map`
  gains the question of a Map's key bound: `Eq`, `Ord` or a hash trait.
- `#arithmetic_traits` names powf's trait `PowFloat` in place of `Powf`,
  says `abs` is the identity on the unsigned types, declares `Num`
  ([why](#num-bundles-the-arithmetic-traits)) and `Scale`
  ([why](#scale-is-the-one-mixed-type-trait)), and puts `min`, `max` and
  `clamp` on `PartialOrd`, with a NaN propagating
  ([why](#min-max-and-clamp-are-partialord-methods)).
- `#string_plus` closes: `+` stays on strings
  ([why](#strings-keep-plus)).
- `#comparison_traits` confirms the four traits and adds `!=`
  ([why](#four-comparison-traits-and-not-equal)).
- `#bits_trait` names the six traits and the bundle `Bits`, and
  `#bitwise_types` and `open_bits_types` give way to the list of
  impls ([why](#one-bitwise-trait-per-operation)).
- `open_widen_pairs` closes: no integer widens to a float
  ([why](#as-never-crosses-into-floats)), an unsigned type widens to every
  wider signed type, and `try_as` succeeds only when the value is exact.
  `#as_widens`, `#try_as` and `#wrap` list the pairs, and
  `#casts_are_methods` says a program may implement `Widen` for its own
  types.
- `#unbox` names the trait `Unbox` in place of `Unwrap`, `#bineq` names
  its trait `BinEq`, and `#parse` names its trait `Parse`.
- `#canonical_and_magic` and `#to_string` declare `Canonical` and
  `ToString`.
- `prelude_trait_examples` is revisited once the traits are declared, since
  it marks examples that use a prelude trait.

## Open questions

None.

## Notes

- 2026-12-05, area: considered a new `prelude` area and the existing
  `builtins`. Kept `builtins` for the draft: the spec text is in
  `spec/builtins.tscd`, and no prelude source exists yet. Confirmed the
  same day, once the prelude was to be source.
- 2026-12-05, source or table: considered tsc source loaded before the
  program, a table in the compiler, and source by design with a table
  until the compiler exists. Chose source now: the prelude can be tested
  and iterated on in the interpreter, which loads it as if prepended to
  the program, long before a compiler exists.
- 2026-12-05, scope: considered the prelude traits only, everything the
  questions touched (automatic impls, list operations, container text,
  signaling NaN timing), and the traits plus whatever fixes a trait's
  shape. Chose the traits only: with the prelude in source, later designs
  add to it cheaply, and a short todo reaches a working prelude soonest.
- 2026-12-05, impls for the built-in types: considered writing each impl
  out, family traits (`Integer`, `Signed`, `Float`) with blanket impls, and
  a script that generates the written-out impls. Chose writing them out,
  restructured once macros exist: explicit, and no family traits become
  public API before closed traits are designed.
- 2026-12-05, bundle trait: considered no `Num`, `Num` opted into by each
  type, and `Num` with one blanket impl. Chose opt-in: the name is taken
  now, before programs can claim it, and it fits the written-out impls.
- 2026-12-05, comparison traits: considered the four-trait working design
  with `!=`, the same without `!=`, and two traits that floats implement.
  Chose four traits with `!=`: NaN stays out of map keys and sorting, and
  `!=` costs one auto-implemented line.
- 2026-12-05, min, max and clamp: considered auto-implemented methods of
  `PartialOrd`, methods of `Ord` with separate float names, and a trait of
  their own. Chose `PartialOrd`, with a NaN propagating in the float
  impls: floats keep the names, and all three share `clamp`'s NaN rule.
- 2026-12-05, `+` on strings: considered keeping `string`'s `Add` impl and
  giving joining a name of its own. Kept `+`: with `Num` opt-in, numeric
  code does not accept strings, and a joining operator can still come with
  the list operations.
- 2026-12-05, comparison impls for containers: considered equality and
  order on every container (enums by variant order), equality on all with
  order only on `List`, `Array`, `Pair` and `Box`, and equality only.
  Chose the second, with `Option` ordered too, `None` < `Some`: the author
  finds Some > None intuitive, and the same rule, order only where it is
  intuitive, will apply to later enums. `Result` gets no order.
- 2026-12-05, bitwise traits: considered one `Bits` trait, two traits
  (logic and shifts), and one trait per operation. Chose one per
  operation, as the arithmetic traits have: `ubig` lacks only `BitNot`.
- 2026-12-05, integer to float: considered widening where the float holds
  every value exactly, no widening into floats, and every pair with
  rounding. Chose none: one plain rule for `as`, with `try_as` for the
  crossing.
- 2026-12-05, mixed-type traits: considered none for now, `Scale` only,
  and `Scale` with an inverse and `Dot`. Chose `Scale` only: the common
  case gets one shared name, and the rest can live under `std::`.
- 2026-12-05, spec edits: `!=` was not a symbol token, so the parser
  rejected the prelude. Added it to `#maximal_munch` and
  `#spacing_categories`, and to `whitespace.js`, rather than spell the
  method another way. The `PartialOrd` defaults for `<=` and `>=` use
  `(or (< a b) (== a b))`, not `(not (< b a))`, which would make
  `(<= nan 1.0)` true.
- 2026-12-05, the prelude: written once by a throwaway script, then kept
  as source, as "Impls for the built-in types" asks. 1849 lines. The
  current parser reads it with no diagnostic other than the missing
  `!=` token, now in the spec. Each trait and method has a doc, since
  `#missing_doc` applies to the prelude like any module.
- 2026-12-05, loading the prelude: the syntax crate embeds
  `std/prelude.tsc` and adds it as the last module of every project; name
  resolution declares it first, so a module's clashing name is an error,
  and the define order takes it first, as if prepended. An `intrinsic`
  entry becomes, at monomorphization, a call of the evaluator's operation
  for that method, with the impl header's types as type arguments: they
  line up with the old built-in signatures, so the evaluator's operations
  stayed. `>`, `<=`, `>=`, `!=`, and `min` and `max` on every type but the
  floats now run the prelude's own bodies.
- 2026-12-05, interpreter gaps left by loading the prelude, listed in
  compiler/README.md: an intrinsic `==`, `<` or `clamp` on a container of a
  program's own type stops as not supported, since it cannot call the
  item's impl; canonical text still never calls a program's Canonical impl.
  Considered writing the container impls in source, which would dispatch
  to the item's impl, but that departs from "each body an intrinsic".
