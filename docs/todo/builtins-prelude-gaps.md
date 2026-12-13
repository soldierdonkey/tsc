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
- **Progress:** 0/7 (keep in sync with the row in [../TODO.md](../TODO.md))

## The gaps

| Gap | What is missing | Where |
| --- | --- | --- |
| [Containers of a program's types](#containers-of-a-programs-types) | An intrinsic `==`, `<` or `clamp` on a container that holds a program's own struct or enum stops with "not supported by the interpreter yet" | `std/prelude.tsc`; `compiler/eval/src/builtins.rs`, `built_in_only` |
| [A program's Canonical impls](#a-programs-canonical-impls) | Canonical text never calls a program's own `Canonical` impl, so `#canonical_text_checks` checks nothing | `compiler/check/src/mono.rs`, `compiler/eval/src/text.rs` |
| [Integers of 128 and 256 bits](#integers-of-128-and-256-bits) | The evaluator stops on `u128`, `i128`, `u256` and `i256`, though their impls are declared (`#big_types`) | `compiler/eval/src/value.rs`, `compiler/eval/src/num.rs` |
| [Provisional list operations](#provisional-list-operations) | Lists have only `get`, and `map`, `fold` and `zip` as array methods (`#get_trait`, `#map_fold_zip_traits`) | the spec, `compiler/check/src/builtins.rs`, `compiler/check/src/prelude.rs`, `compiler/eval/src/builtins.rs` |
| [Doc examples](#doc-examples) | The prelude has 7 doc examples, so most traits have none | `std/prelude.tsc` |

### Containers of a program's types

The container impls are generic, with a bound, and intrinsic:

```
(impl [forall T with [PartialEq T]] [PartialEq [List T]] == = intrinsic)
```

When monomorphization binds `==` on a `[List Point]`, the solver proves
`[PartialEq Point]` on the way, but for an intrinsic entry it keeps only
the built-in and its type arguments. The evaluator then has no way to call
`Point`'s `==`, so `built_in_only` refuses it.

Written in TSC instead, the impl is an ordinary generic impl.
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
The evaluator always writes magic text (`#magic`) instead, so it already
disagrees with the spec: `(debug (Ratio num = 2 den = 4))` writes
`(Ratio num = 1 den = 2)` by `Ratio`'s impl (`#canonical_of_magic`), and
the evaluator writes the fields as they are.

Writing the container impls in TSC does not close this gap, as it does the
one above. Magic is not an impl: a magic value uses its own type's impl for
each of its parts, at any depth (`#magic_per_part`), and so does a
container whose type arguments have no impl (`#builtin_canonical_impls`),
and a value in a generic body (`#generic_canonical_text`). So the walk that
writes canonical text must be able to call a program's impl at any part
it reaches. The text an impl returns is then laid out again from its
tokens (`#canonical_layout`) and checked (`#canonical_text_checks`).

### Integers of 128 and 256 bits

`Value::Int` is an `i128`, which holds every integer up to 64 bits
exactly, so a result is computed exactly and then checked against its
type's range (`#integer_overflow`). `u128`, `u256` and `i256` do not fit
it, and an exact product of two `i128`s does not either. The workspace
uses no outside crates, and `syntax` has its own `BigUint`, so the
evaluator needs a wider integer of its own.

### Provisional list operations

Example programs need more than `get`. The word count of milestone 2
needs at least a list's length. `#get` already uses a `len` that does not
exist (`#open_list_operations`). A provisional set comes now, and the
operations for good are settled in milestone 5, in place of it. If macros
then make `list` and `array` prelude macros, they move then too
(`#list_special_builtin`).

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

Settled on 2026-12-13. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Scope | Milestone 1 closes the container comparison, a program's `Canonical` impls, `u128`, `i128`, `u256` and `i256`, the doc examples, and a provisional set of list operations. |
| The widest numbers | `f128`, `f256`, `ubig` and `ibig` are done in milestone 6 of the roadmap, not here. |
| Deferred parts | The list operations for good (`#open_list_operations`), container text (`#open_to_string_text`) and map keys (`#open_map`) are recorded in milestone 5 of the roadmap, not in this todo. |
| Container comparison ([why](#container-comparison-in-tsc)) | The `PartialEq` and `PartialOrd` impls of `List`, `Array`, `Option`, `Result`, `Pair` and `Box` are written in TSC, not as `intrinsic`. `Map`'s stay intrinsic until `#open_map`. |
| List operations | A provisional set in milestone 1. The set for good, and perhaps `list` and `array` as macros, in milestone 5. |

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

- [ ] Settle the [open questions](#open-questions) (`/resolve`).
- [ ] [Containers of a program's types](#containers-of-a-programs-types):
      write the impls in TSC, drop `built_in_only` where they no longer
      need it, add a test project that compares a `[List Point]`, and
      update the temporary choice in `compiler/README.md` to name `Map`
      only.
- [ ] [Integers of 128 and 256 bits](#integers-of-128-and-256-bits): run
      `u128`, `i128`, `u256` and `i256` in the evaluator, and update Big
      and wide numbers in `compiler/README.md` to name only `f128`,
      `f256`, `ubig` and `ibig`.
- [ ] [A program's Canonical impls](#a-programs-canonical-impls): call
      them wherever canonical text reaches their type, lay their text out
      (`#canonical_layout`), check it (`#canonical_text_checks`), and
      remove the temporary choice from `compiler/README.md`.
- [ ] [Provisional list operations](#provisional-list-operations): add
      them to the spec, `compiler/check/src/builtins.rs`,
      `compiler/check/src/prelude.rs`, the evaluator and the extension's
      word lists (AGENTS.md, rule 3).
- [ ] [Doc examples](#doc-examples): give each prelude trait at least one
      doc example, and `cargo test` passes.
- [ ] Mark milestone 1 done in `docs/roadmap.md`, and delete this todo
      with its `docs/TODO.md` row.

## Files

- `std/prelude.tsc`
- `spec/builtins.tscd`
- `compiler/check/src/builtins.rs`, `compiler/check/src/prelude.rs`,
  `compiler/check/src/mono.rs`
- `compiler/eval/src/builtins.rs`, `compiler/eval/src/text.rs`,
  `compiler/eval/src/value.rs`, `compiler/eval/src/num.rs`
- `compiler/README.md`, and test projects under `compiler/tsym/tests/`
- `tools/vscode-tsc/build-grammar.js`
- `docs/roadmap.md`

## Open questions

### List operations

- [ ] **a. Which.** Which operations are in the provisional set?
  Leaning: the four `#open_list_operations` names, `len`, `push`, `set`
  and `filter`, on lists only.
- [ ] **b. Built-ins or trait methods.** Leaning: built-in generic
  functions, with their signatures in `compiler/check/src/prelude.rs`, as
  `box` is (`#box_plain_generic`). If milestone 5 makes them trait
  methods, a call such as `(len xs)` is written the same, so no program
  breaks.
- [ ] **c. Marking them provisional.** How does the spec say the set may
  change? Leaning: a line in their entry citing `#open_list_operations`,
  saying that it settles the set for good.
- [ ] **d. Strings.** Do `len` and the others work on strings too, which
  needs `#open_list_operations`'s question of bytes or chars
  (`#utf8_strings`)? Leaning: no, lists only, until milestone 5.

### Canonical text

- [ ] **e. Reaching a part's impl.** How does the walk that writes
  canonical text call a program's impl? Leaning: monomorphization records,
  for each type that canonical text is taken of, the `Canonical` instance
  of each part's type that has a program impl, and `text.rs` calls it.
  `codegen` needs the same table in milestone 3.
  - [ ] Should the built-in container impls of `Canonical` be written in
    TSC too, as the comparison impls are? Leaning: no. The walk is still
    needed for magic, so it would change nothing the evaluator needs.

### Integers

- [ ] **f. Representation.** Leaning: a fixed 256-bit integer of the
  evaluator's own, in a new `Value` variant for the four types, with
  checked operations, so no outside crate is added. `Value::Int` stays as
  it is for the types up to 64 bits.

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
