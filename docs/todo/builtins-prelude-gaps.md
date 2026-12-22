# builtins-prelude-gaps

The prelude declares every built-in trait the spec lists, with its impls
(`#prelude_contents`), and `cargo test` passes. This todo closes what is
left of milestone 1 of the [roadmap](../roadmap.md): the gaps that keep
the evaluator from running all of the prelude, doc examples for every
trait, and a provisional set of list operations. With them closed, the
evaluator can be the compiler's reference in milestone 3.

Two things are not here. `f128`, `f256`, `ubig` and `ibig` are left to
milestone 6. The parts of the prelude that the spec defers to its own open
questions (`#open_list_operations` for good, `#open_to_string_text`,
`#open_map`) are recorded in milestone 5.

- **Area:** `builtins`
- **Added:** 2026-12-11
- **Progress:** 7/8 (keep in sync with the row in [../TODO.md](../TODO.md))

## The gaps

| Gap | What is missing | Where |
| --- | --- | --- |
| [Containers of a program's types](#containers-of-a-programs-types) | Closed. Only a `Map` that holds a program's own struct or enum still cannot be compared, until `#open_map` | `std/prelude.tsc`; `compiler/eval/src/builtins.rs`, `built_in_only` |
| [A program's Canonical impls](#a-programs-canonical-impls) | Closed. Outside doc examples, text that `#canonical_text_checks` would refuse is written as the impl returned it ([Decisions](#decisions)) | `compiler/check/src/mono.rs`, `compiler/eval/src/text.rs`, `compiler/eval/src/layout.rs` |
| [Integers of 128 and 256 bits](#integers-of-128-and-256-bits) | Closed. The evaluator still stops on `ubig`, `ibig`, `f128` and `f256`, until milestone 6 | `compiler/eval/src/value.rs`, `compiler/eval/src/num.rs`, `compiler/eval/src/bigint.rs` |
| [Provisional list operations](#provisional-list-operations) | Closed. The set for good is milestone 5's (`#open_list_operations`) | the spec, `std/prelude.tsc`, `compiler/check/src/builtins.rs`, `compiler/check/src/prelude.rs`, `compiler/eval/src/builtins.rs` |
| [Doc examples](#doc-examples) | Closed. Every trait of the prelude has a doc example, and `cargo test` checks that one added later has too | `std/prelude.tsc`; `compiler/eval/tests/doc_examples.rs` |

### Containers of a program's types

The container impls were generic, with a bound, and intrinsic:

```
(impl [forall T with [PartialEq T]] [PartialEq [List T]] == = intrinsic)
```

When monomorphization binds `==` on a `[List Point]`, the solver proves
`[PartialEq Point]` on the way, but for an intrinsic entry it keeps only
the built-in and its type arguments. The evaluator then had no way to call
`Point`'s `==`, so `built_in_only` refused it.

Written in TSC, as it now is, the impl is an ordinary generic impl.
Monomorphization makes an instance of it for `[List Point]`, and binds the
`==` inside it to `Point`'s impl, as for any call
([why](#container-comparison-in-tsc)).

```
(impl [forall T with [PartialEq T]] [PartialEq [List T]]
    == = {fn |a : [List T] b : [List T] -> bool| ...})
    ; compares (get a i) with (get b i), from i = 0, until either is None
```

`Map`'s impls stay intrinsic: the prelude has no way yet to go through a
map's entries in TSC (`#open_map`). A `Map` that holds a program's own type
still cannot be compared. The roadmap records it with `#open_map`, in
milestone 5.

### A program's Canonical impls

A program may write its own `Canonical` impl (`#canonical_and_magic`).
The evaluator always wrote magic text (`#magic`) instead, so it disagreed
with the spec: `(debug (Ratio num = 2 den = 4))` writes
`(Ratio num = 1 den = 2)` by `Ratio`'s impl (`#canonical_of_magic`), and
the evaluator wrote the fields as they are.

Writing the container impls in TSC could not close this gap, as it did the
one above. Magic is not an impl: a magic value uses its own type's impl for
each of its parts, at any depth (`#magic_per_part`), and so does a
container whose type arguments have no impl (`#builtin_canonical_impls`),
and a value in a generic body (`#generic_canonical_text`). So the walk that
writes canonical text must be able to call a program's impl at any part
it reaches. The text an impl returns is then laid out again from its
tokens (`#canonical_layout`) and checked (`#canonical_text_checks`).

Monomorphization makes the instances. Wherever canonical text is taken of
a type, by `debug`, `assert_eq`, a `returns:` value or `canonical_of`, it
walks the type's parts (fields with their type arguments substituted, a
container's type arguments, a recursive type once, and for a function
what the closures of its type captured), makes the instance of
each program `Canonical` impl it finds, and records it in
`Program.canonical_impls: HashMap<Ty, InstId>`. `text.rs` looks each
part's type up there, and uses magic only where the type has none. So
every instance still comes from monomorphization, and the dependency pass
sees it (`#text_dependencies`).

This is for the evaluator only. In milestone 3, monomorphization writes
the walk as IR instead, one text function per type that calls a
program's impl or builds magic's form from its parts' functions, so the
evaluator and `codegen` share one walk.

### Integers of 128 and 256 bits

`Value::Int` is an `i128`, which holds every integer up to 64 bits
exactly, so a result is computed exactly and then checked against its
type's range (`#integer_overflow`). `u128`, `u256` and `i256` do not fit
it, and an exact product of two `i128`s does not either. The workspace
uses no outside crates, and `syntax` has its own `BigUint`, so the
evaluator needed a wider integer of its own.

It is an arbitrary-precision signed integer, in the module
`compiler/eval/src/bigint.rs`, held in `Value::Big`, and used for these
four types only, however small the value. A result is computed exactly,
then checked against its type's range, the rule `Value::Int` already
follows, so overflow, `Wrap` (the exact result mod 2^bits) and the casts
are range checks, not carry logic for each operation. It is slow, which
matters little: the evaluator is deleted after milestone 3, and `codegen`
uses LLVM's own `i128` and `i256`.

### Provisional list operations

Lists had only `get`, and example programs need more. The word count of
milestone 2 needs at least a list's length, and the spec's examples already
used a `len` that did not exist. A provisional set comes now, and the
operations for good are settled in milestone 5, in place of it. If macros
then make `list` and `array` prelude macros, they move then too
(`#list_special_builtin`).

The provisional set is `len`, `push`, `set` and `filter` on lists, and the
list impls of `fold`, `map` and `zip`, whose traits already existed
(`#map_fold_zip_traits`). `zip` on lists of different lengths stops at the
end of the shorter. An array gets `len` too, as a wrapper of
`(value_of [N])` (`#value_of`), so generic code can measure either.

All four are methods of new prelude traits, as `get`, `map`, `fold` and
`zip` are. `len` and `set` have impls for lists and arrays, so the
built-in function `set` of `#set` became the array impl of `set`'s
trait. An array cannot change its length, so `push` and `filter` have a
list impl only. The traits are `Len`, `Push`, `SetItem` and `Filter`,
which leaves `Set` free for a set type.

`len`, `push` and `set` on lists are `intrinsic`. `filter`, and the list
impls of `fold`, `map` and `zip`, are written in TSC on top of `get`,
`push` and `recur`, for the reasons the container comparison is
([why](#container-comparison-in-tsc)).

Strings are read by byte: `len`, `get` and `fold` work on them, with `u8`
items, counting UTF-8 bytes (`#utf8_strings`). No operation writes a
string, since writing bytes could make one that is not UTF-8. A program
can then walk a string's bytes, and split it on ASCII whitespace, which
is correct in UTF-8.

```
(len "日本")        ; returns: 6
(get "héllo" 1)     ; returns: (Option.Some [u8] value = 195): é's first byte
```

### Doc examples

The prelude's doc examples run in `cargo test`, and from milestone 3 they
also run compiled, so each one is a test of the compiler too. A trait's
examples show what its impls give, including the edge cases that
`#integer_overflow` and `#nan_comparison` describe, and the types this
todo adds. So they come last, after the other gaps.

The rules for docs other than examples, such as `#doc_summary`,
`#entry_order`, `#doc_needs` and `#code_spans`, are not checked by the
compiler for any module. Checking them is not part of this todo.

## Decisions

Settled on 2026-12-13 and 2026-12-21. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Scope | Milestone 1 closes the container comparison, a program's `Canonical` impls, `u128`, `i128`, `u256` and `i256`, the doc examples, and a provisional set of list operations. |
| The widest numbers | `f128`, `f256`, `ubig` and `ibig` are done in milestone 6 of the roadmap, not here. |
| Deferred parts | The list operations for good (`#open_list_operations`), container text (`#open_to_string_text`) and map keys (`#open_map`) are recorded in milestone 5 of the roadmap, not in this todo. |
| Container comparison ([why](#container-comparison-in-tsc)) | The `PartialEq` and `PartialOrd` impls of `List`, `Array`, `Option`, `Result`, `Pair` and `Box` are written in TSC, not as `intrinsic`. `Map`'s stay intrinsic until `#open_map`. |
| List operations | A provisional set in milestone 1. The set for good, and perhaps `list` and `array` as macros, in milestone 5. |
| Which list operations | `len`, `push`, `set` and `filter` on lists, and impls of `Fold`, `MapItems` and `Zip` for `[List T]` (`#map_fold_zip_traits`). Arrays get `len` too, as a wrapper of `(value_of [N])` (`#value_of`). `zip` on two lists stops at the end of the shorter. |
| Built-ins or trait methods | All four are methods of new prelude traits, as `get` and `fold` are (`#get_trait`). `set` on arrays (`#set`) becomes the array impl of that trait, no longer a built-in function. `push` and `filter` have only a list impl. |
| List trait names | `Len`, `Push`, `SetItem` and `Filter`, so `Set` stays free for a set type, as `MapItems` keeps `Map` free (`#map_fold_zip_traits`). |
| List operation bodies | `len`, `push` and `set` on lists are `intrinsic`. `filter`, and the list impls of `fold`, `map` and `zip`, are TSC on top of `get`, `push` and `recur`. `len` on arrays is TSC on top of `value_of`. |
| Strings | Strings are read by byte: `[Len string]`, `[Get string u8]` and `[Fold string u8]`, counting UTF-8 bytes (`#utf8_strings`). `push`, `set`, `filter`, `map` and `zip` stay lists only, so no operation can make a string that is not UTF-8. |
| Marking them provisional | Their spec entry has one line: "This set is provisional; the open questions settle it for good (`#open_list_operations`)." The id is in parentheses, as `#references` asks. |
| The cost of `push` | The spec promises it, in a rule beside `#push`: when the list is not used again, `push` writes the item into the list's own buffer, whose capacity doubles when it is full, as `#big_values_on_heap` says for the big types. |
| The string `canonical` returns | A call of `canonical` on a program's own type gives the string its impl returned, exactly. Text is laid out (`#canonical_layout`) only where the compiler writes it: `debug`, `assert_eq`, a `returns:` value, `canonical_of`, and an impl's text as a part of another value's. The check of `#canonical_text_checks` stays on every string an impl returns. |
| Brackets of a type argument | In canonical text, a type argument that is itself an applied type or a function type is written in single brackets, `(Option.Some [List i32] value = ...)`, as the spec's examples and code write it (`#one_argument_per_bracket`). The groups of a function's text that can hold several types stay as they are (`#function_text_form`). |
| Text of a prelude method | A prelude trait's method used as a value always has its path and its type arguments, `<fn std::prelude::max [i32] [i32 i32 -> i32]>`, however its body is written, `+` included. `#builtin_function_text` and the examples that write `<fn + ...>` change. |
| Text of a built-in function | A built-in function that is no trait's method, such as `at` or `box`, still has no path, but its type arguments are written, as one group: `<fn at [1 i32 5] [[Array i32 5] -> i32]>` (`#builtin_function_text`). |
| Text that fails its check | Outside doc examples, text that `#canonical_text_checks` would refuse is written as the impl returned it. No longer a temporary choice: the spec says so. |
| Order of a container's comparison | The spec promises nothing about the order in which `==` and `<` on a container call the items' impls, or where they stop. |
| Items of an impl's text | `#canonical_layout` says that the text an impl returns is split into items as code is, so `name = value` is one item. |
| `min` and `max` of zeros | On a float type, `min` and `max` take `-0.0` as less than `0.0`, whatever the order of the arguments (`#min_max_clamp`). `==`, `<`, `clamp` and the containers' own `min` and `max` do not change. |
| `clamp` of a NaN with reversed bounds | `#clamp`: when `b > c`, it panics with `bad_bounds`, even when `a` is a NaN, as the evaluator does. |
| Text that does not lex | The spec says nothing about how `assert_eq` compares two texts that do not lex outside doc examples. Only a broken impl gets there. |
| Where the wide integer lives | A new module, `compiler/eval/src/bigint.rs`, held in a new `Value::Big` variant. `syntax`'s `BigUint` is left as it is. |
| Canonical impls of the containers | Stay `intrinsic`: the walk is needed for magic anyway. |
| Reaching a part's impl | Monomorphization walks the parts of each type that canonical text is taken of, makes the instance of every program `Canonical` impl it finds, and records it in a new `Program.canonical_impls: HashMap<Ty, InstId>`. `text.rs` looks each part's type up there before falling back to magic. In milestone 3 this gives way to mono writing the walk as IR, one text function per type, shared by the evaluator and `codegen`. |
| Integers of 128 and 256 bits | An arbitrary-precision signed integer of the evaluator's own holds `u128`, `i128`, `u256` and `i256`. A result is computed exactly, then checked against its type's range (`#integer_overflow`), as `Value::Int` does for the types up to 64 bits, which stay as they are. `Wrap` takes the exact result mod 2^bits. |

## Reasoning

### Container comparison in TSC

- [x] The comparison impls of the containers are prelude code, not
  intrinsic.
  - Why: no new mechanism. Monomorphization reaches the element's impl as
    it does for any call, and `codegen` gets the same instances in
    milestone 3 with no work of its own.
  - Why: `#intrinsic` is for "a method body that only the compiler can
    give". A container's `==` can be written in TSC, and the prelude
    already has TSC bodies, such as the defaults of `!=`, `>` and `min`.
  - Why: it works with what exists. `get` returns an `Option`
    (`#get_trait`) and `recur` gives the loop, so no `len` is needed.
    `Option`, `Result`, `Pair` and `Box` are a `match` each.
  - Cost accepted: the code must keep to the orders of
    `#comparison_traits` exactly, NaN cases included. Comparing a
    `[List u8]` is slower in the evaluator, which matters little once
    programs are compiled.
  - Rejected: monomorphization attaching the instances of the impl's
    bounds to the intrinsic (a change to the IR, to monomorphization and
    to every intrinsic that reads elements); the evaluator looking the
    impl up while running (it holds no types while it runs, by Types at
    run time in `compiler/README.md`, and native code cannot do it at
    all).

## Steps

- [x] Settle the [open questions](#open-questions) (`/resolve`).
- [x] [Containers of a program's types](#containers-of-a-programs-types):
      write the impls in TSC, drop `built_in_only` where they no longer
      need it, add a test project that compares a `[List Point]`, and
      update the temporary choice in `compiler/README.md` to name `Map`
      only.
- [x] [Integers of 128 and 256 bits](#integers-of-128-and-256-bits): run
      `u128`, `i128`, `u256` and `i256` in the evaluator, and update Big
      and wide numbers in `compiler/README.md` to name only `f128`,
      `f256`, `ubig` and `ibig`.
- [x] [A program's Canonical impls](#a-programs-canonical-impls): record
      their instances in `Program.canonical_impls`, call them wherever
      canonical text reaches their type, lay their text out
      (`#canonical_layout`), check it (`#canonical_text_checks`), and
      remove the temporary choice from `compiler/README.md`.
- [x] [Provisional list operations](#provisional-list-operations): add
      their traits and impls to the spec and `std/prelude.tsc`, move
      `set` from `compiler/check/src/builtins.rs` and
      `compiler/check/src/prelude.rs` to its trait, and update the
      evaluator and the extension's word lists (AGENTS.md, rule 3).
- [x] Build the answers of 2026-12-21 in [Decisions](#decisions): the cost
      of `push`, the string `canonical` returns, the brackets of a type
      argument, the text of a prelude method and of a built-in function,
      text that fails its check, and the items of an impl's text, each in
      the spec and the evaluator together.
- [x] [Doc examples](#doc-examples): give each prelude trait at least one
      doc example, and `cargo test` passes.
- [ ] Mark milestone 1 done in `docs/roadmap.md`, and delete this todo
      with its `docs/TODO.md` row.

## Files

- `std/prelude.tsc`
- `spec/builtins.tscd`, `spec/types.tscd`, `spec/lexical.tscd`
- `compiler/check/src/builtins.rs`, `compiler/check/src/prelude.rs`,
  `compiler/check/src/mono.rs`
- `compiler/eval/src/builtins.rs`, `compiler/eval/src/text.rs`,
  `compiler/eval/src/value.rs`, `compiler/eval/src/num.rs`, and new
  `compiler/eval/src/bigint.rs` and `compiler/eval/src/layout.rs`
- `spec/canonical-text.tscd`, `spec/declarations.tscd`,
  `spec/programs.tscd`, `spec/conventions.tscd`, `spec/generics.tscd`,
  `spec/grammar.tscd`
- `compiler/README.md`, and test projects under `compiler/tsym/tests/`
- `tools/vscode-tsc/build-grammar.js`
- `docs/roadmap.md`

## Open questions

### List operations

- [ ] **d. Chars.** How does a program read a string by char? The author
  may add `as_chars`, giving a string's chars as a list, beside the
  reads by byte. (deferred 2026-12-21)

## Notes

- 2026-12-11, starting point: listed after checking the prelude against
  the spec. No trait is missing. The gaps are taken from the temporary
  choices of `compiler/README.md` and the provisional parts of
  `#prelude_contents`.
- 2026-12-13, scope: the author moved the container comparison, a
  program's `Canonical` impls, the integers of 128 and 256 bits, the doc
  examples and provisional list operations into milestone 1, so the
  evaluator checks the compiler on all of them. `f128` and the other
  widest numbers went to milestone 6. The deferred parts went to the
  roadmap's milestone 5, since the spec already holds them as open
  questions (AGENTS.md, rule 8).
- 2026-12-13, container comparison: considered attaching instances to the
  intrinsic in monomorphization, looking the impl up while running, and
  writing the impls in TSC. Chose TSC ([why](#container-comparison-in-tsc)).
- 2026-12-21, which list operations: considered the four
  `#open_list_operations` names on lists only, those four plus list impls
  of `Fold`, `MapItems` and `Zip`, and only `len` and `push`. Chose the
  four plus the three impls, and `len` on arrays as a wrapper of
  `(value_of [N])`: the traits are already designed, so lists get useful
  operations for example programs with no new names.
- 2026-12-21, built-ins or trait methods: considered trait methods for
  all four, traits only for `len` and `set` with `push` and `filter` as
  built-in generic functions, and separate list names. Chose trait
  methods for all four: one rule with `get`, `map`, `fold` and `zip`, and
  the only way `len` and `set` work on lists and arrays both.
- 2026-12-21, reaching a part's impl: considered a table of instances
  made by monomorphization, monomorphization writing the walk as IR (one
  text function per type), and the evaluator finding the impl while
  running. Chose the table now, the smallest change that keeps every
  instance in monomorphization, with the author's note to move to the IR
  walk in milestone 3, so `codegen` does not need a second walk. Finding
  the impl while running was rejected as for the container comparison.
- 2026-12-21, integers of 128 and 256 bits: considered a fixed 256-bit
  sign and magnitude with checked operations, an arbitrary-precision
  integer computed exactly then checked, and widening `Value::Int` for
  every integer. Chose the arbitrary-precision integer: it keeps the
  evaluator's one rule, exact then checked, which makes it a sound
  reference, and its speed does not matter in code deleted after
  milestone 3.
- 2026-12-21, strings: considered `len` only, reads by byte (`len`,
  `get`, `fold`), and reads by byte with writes that take a `char`.
  Chose reads by byte: one view for every read, enough for a word count,
  and no write can break UTF-8. A read by char, perhaps `as_chars`, is
  left open ([d](#list-operations)).
- 2026-12-21, containers of a program's types: done. `clamp` on a
  container with bad bounds crashed the interpreter, whose message had no
  text for a container; the default body fixes it. A match on a recursive
  enum crashed the exhaustiveness check, which the tests of a recursive
  type's `==` need, so that is fixed too.
  - Inferred: a container's `clamp` is `PartialOrd`'s own body, with its
    message and its line in the prelude (mirrors `clamp` on strings and
    integers in `std/prelude.tsc`).
  - Inferred: a container's `min` and `max` stay `PartialOrd`'s own bodies, so
    a NaN inside one gives no `nan` (mirrors `#min_max_clamp`: only the float
    types replace them).
  - Inferred: the first two items that differ by the items' `==` decide a
    container's `<`, by the items' `<`; if neither is less, the containers are
    unordered (mirrors `#ordered_types`, and the intrinsic it replaces).
  - Inferred: the bodies stop at the first two items that differ (mirrors the
    intrinsics they replace; the spec promises nothing, by
    [Decisions](#decisions)).
  - Inferred: the loops of `List` and `Array` are written out twice, with no
    private helper in the prelude (mirrors `#prelude_impls_written_out`).
  - Inferred: `built_in_only` stays for `Map`'s `==`, though no program can
    build a map yet (mirrors this todo's step).
- 2026-12-21, integers of 128 and 256 bits: done. The arithmetic was
  checked against Python's integers, over edge and random operands of all
  four types; the tests in the repo check it against Rust's own `i128` and
  `u128`, and against fixed values.
  - Inferred: a value of these four types is always a `Value::Big`, however
    small, and one of a narrower type always a `Value::Int` (mirrors
    `Value::Int` in `compiler/eval/src/value.rs`, which holds each type up to
    64 bits in one form).
  - Inferred: `Num::Big` is a variant of its own, so a missing case does not
    compile (mirrors `Num::F32` and `Num::F64` in `compiler/eval/src/num.rs`).
  - Inferred: the big integer is a sign and a magnitude in 32-bit limbs
    (mirrors `BigUint` in `compiler/syntax/src/token.rs`).
  - Inferred: a literal reaches it through its decimal text (mirrors a float
    type's literal, in `lit` in `compiler/eval/src/interp.rs`).
  - Inferred: a panic has the narrower types' message, as "the result of +
    does not fit in a u128" (mirrors `overflow` in
    `compiler/eval/src/builtins.rs`).
  - Inferred: `(try_as [u128] -0.0)` holds 0, and `parse` reads "-0" as 0 for
    an unsigned type (mirrors `try_as` and `parse_int` on the narrower types).
  - Inferred: no doc examples for these types yet (mirrors
    [doc examples](#doc-examples), which come last).
- 2026-12-21, a program's Canonical impls: done. Two older faults were in
  the way and are fixed: the dependency pass lost the edges to all but one
  instance of a generic function, and a function type met no
  `[Canonical T]` bound (`#function_canonical_impl`). The spec gained
  `#part_is_one_item`, `#infinity_spacing`, `#text_dependencies` and a
  sentence in `#no_line_width`, each with a `why?:` to confirm.
  - Inferred: what a closure captured is found through every closure of the
    same function type, and the code that takes the text uses those impls,
    not the code that writes the closure (mirrors `#define_dependencies`,
    where a branch that never runs counts too).
  - Inferred: a `returns:` makes its example use the impls its text runs, and
    an example without one does not (mirrors `#example_define_order`).
  - Inferred: a generic impl whose bounds fail for a type leaves it to magic,
    with its parts' own impls (mirrors `#builtin_canonical_impls`, on
    containers).
  - Inferred: a map's text runs no impl (mirrors `#pending_type_text`).
  - Inferred: a type that holds itself at ever bigger types is an error where
    its text is taken, reported once for each type (mirrors
    `#recursive_groups`).
  - Inferred: a part's text is one item, `()` is no form, and `-inf` is one
    word (mirrors what `compiler/eval/src/text.rs` wrote before, and
    `#float_text`).
  - Inferred: in the text an impl returns, items are told apart as code's
    are: `name = value` is one item, and so is a word with the `[ ]` and
    `| |` after it (mirrors `#one_item_per_line`).
  - Inferred: a `<fn` that no `>` closes is two plain words, and passes the
    check (mirrors `#function_text_form`: `<` and `>` are words, not
    brackets).
  - Inferred: a closer that closes nothing fails the check too (mirrors
    `match_brackets` in `compiler/syntax/src/parser.rs`).
  - Inferred: `assert_eq` ignores the spaces between tokens (mirrors
    `#canonical_layout`, and how `returns:` compares).
  - Inferred: a failed check is no panic, so no `panics:` states it, and it is
    reported at the impl's line, under the example's (mirrors
    `Failure::Unsupported` in `compiler/eval/src/fail.rs`).
- 2026-12-21, provisional list operations: done. The entry's line on the set
  being provisional has its id in parentheses, not as a word of the sentence
  as in [Decisions](#decisions), because `#references` asks for that in the
  spec. The spec gained a `why?:` in `#zip` and one in `#string_bytes` to
  confirm. `set` with its type arguments written now takes the container
  first: `set [Array u8 3]`, where it was `set [u8] [3]`.
  - Inferred: `T` is an output of `Push`, `SetItem` and `Filter`, settled by
    `C` (mirrors `#get_trait`, and `Fold` in `#map_fold_zip_traits`).
  - Inferred: `Filter` writes its function's type in the method, not as a
    parameter of the trait (mirrors `Fold`; `MapItems` has `F` only because
    `Out` depends on it).
  - Inferred: on strings, `len` and `get` are intrinsic and `fold` is TSC over
    `get` (mirrors `#intrinsic`, and the list bodies in
    [Decisions](#decisions)).
  - Inferred: a list and an array cannot be zipped (mirrors the impls
    [Decisions](#decisions) lists).
  - Inferred: `filter`, `map`, `fold` and `zip` on lists call their function
    once for each item, in order, and `zip` never past the shorter list
    (mirrors `#map_items` and `#fold`).
  - Inferred: `len`, `push` and `filter` share one entry after `#get`, and
    `set` stays beside `set_at` (mirrors `#map_fold_zip`, `#at_set_set_at`).
  - Inferred: `#set_returns_new_array` keeps its id, though `set` can return a
    list (mirrors [lints-memory-lints](lints-memory-lints.md), which cites
    it).
  - Inferred: in the evaluator, a list shares a growing buffer with the lists
    pushed from it (mirrors `#big_values_on_heap`). A list pushed into itself,
    as an item's part, is never freed; no program can see it.
  - Inferred: `set` on a list copies it in the evaluator (mirrors `set` on
    arrays, a temporary choice in `compiler/README.md`).
  - Inferred: no doc examples for the new traits yet (mirrors
    [doc examples](#doc-examples), which come last).
- 2026-12-21, the cost of `push`: considered promising that `push` reuses
  the list's buffer when the list is not used again, and saying nothing
  until milestone 3 defines "used again". Chose the promise: building a list
  in a loop is the normal way to make one, so a program must be able to rely
  on it taking linear time, and `#big_values_on_heap` already makes the same
  promise with the same term.
- 2026-12-21, the string `canonical` returns: considered the string laid out
  again, so a value has one text however it is taken, and the string exactly
  as the impl returned it. Chose the string as returned: the author, "a
  string is always treated as a string".
- 2026-12-21, quick questions: the text of a prelude method always has a
  path, over never having one and depending on the body. Single brackets,
  text that fails its check, and the order of a container's comparison are
  as recommended.
  The spec also says how an impl's text is split into items, and the
  provisional line keeps its id in parentheses. The author confirmed the
  reasons of `#no_line_width`, `#part_is_one_item`, `#infinity_spacing`,
  `#text_dependencies`, `#zip` and `#string_bytes`, now `why:` lines.
- 2026-12-21, a new step: the answers above change what is built, so they
  get a step of their own, before the doc examples that depend on them.
- 2026-12-21, the text of a built-in function: considered leaving out the
  type arguments of a built-in function that is no trait's method, as
  before, and writing them as one group. The author chose to write them:
  without them, `at [1]` and `at [2]` have the same text, though they return
  different items.
- 2026-12-21, the answers of 2026-12-21: done. The text of a method had also
  lost the method's own type arguments (`#method_forall`), for a program's
  traits too, so `pick [u8] [3]` and `pick [u8] [4]` had one text. The depth
  limit of `#no_growing_recursion` did not see them either, so a method that
  grew through one never stopped compiling. The spec gained a `why?:` in
  `#failing_text_as_returned`, `#method_text`, `#builtin_function_text` and
  `#push_reuses_buffer` to confirm.
  - Inferred: a method's own type arguments are a second group, after the
    trait's, for a program's traits as for the prelude's (mirrors
    `#function_text_form`, and closures inside such a method, which had it).
  - Inferred: the type arguments of a built-in function are in the order of
    its forall list (mirrors a program's generic function, and
    `value_of [4]`).
  - Inferred: the spec's own examples write `std::prelude::+` in full, though
    they belong to no module (mirrors `#prelude_module`).
  - Inferred: a constructor or an accessor as a function has single brackets
    too, as `<fn Option.Some [List i32] ...>` (mirrors
    `#builtin_function_text`, "as code writes it").
  - Inferred: `unbox [Box u8]`, `<Type Argument>` and the advice in the type
    pass's messages follow the single form (mirrors
    `#one_argument_per_bracket`).
  - Inferred: the string of a built-in impl, as from `(canonical (list t))`,
    is laid out, with an impl's text inside it (mirrors
    `#builtin_canonical_impls`, whose text the compiler writes).
  - Inferred: text that fails its check, inside a form, is one item and does
    not spread the form (mirrors `node` in `compiler/eval/src/text.rs`).
- 2026-12-21, `min` and `max` of zeros: the spec said nothing of 0.0 and
  -0.0, and the evaluator gave the first argument. Considered keeping that,
  and taking -0.0 as less than 0.0, as the minimum and maximum of IEEE
  754-2019 do. The author chose the order. The spec's reason for it, in
  `#min_max_clamp`, is a `why?:` to confirm.
- 2026-12-21, doc examples: done, 159 new ones, 166 in all. Each outcome was
  derived from the spec before it was run, and each fails when it is made
  wrong.
  - Inferred: typical use goes on a method's doc, in at most three examples,
    and the other edges on its trait's (mirrors `#doc_style`, and the
    extension's hovers, which show a method's whole doc and only the summary
    of its trait).
  - Inferred: the examples of a container or of `string` go on its impl, with
    the summary the impl's doc then needs (mirrors `#impl_docs`).
  - Inferred: an example of a constant overflow states its
    `warning: constant_overflow` too, which the interpreter leaves unchecked
    (mirrors the spec's examples of `#integer_overflow` and `#shift_width`).
  - Inferred: no example states an `error:`, since the category of a missing
    impl, `impl`, is the interpreter's own (mirrors `#open_error_categories`,
    which does not list it).
  - Inferred: no examples for `ubig`, `ibig`, `f128`, `f256` and `Map`
    (mirrors [Decisions](#decisions), The widest numbers and Deferred parts).
  - Inferred: the test asserts the exact number of examples (mirrors
    `the_example_programs_pass` in `compiler/eval/tests/doc_examples.rs`).
- 2026-12-21, last questions: `#clamp` said both that reversed bounds panic
  and that any NaN gives nan. The panic wins: reversed bounds are a bug in
  the caller, whatever the value is. The spec stays silent on comparing
  texts that do not lex. The author confirmed the reasons of
  `#failing_text_as_returned`, `#method_text`, `#builtin_function_text`,
  `#push_reuses_buffer` and `#min_max_clamp`, now `why:` lines.
