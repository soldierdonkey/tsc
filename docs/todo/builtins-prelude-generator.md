# builtins-prelude-generator

Write a script that generates the long, regular lists of impls in
`std/prelude.tsc`. The output is committed, so the prelude stays written
out (`#prelude_impls_written_out`). Of its 1293 impls, about 1250 are one
line, `(impl [Trait T] m = intrinsic)` (`#intrinsic`), over a fixed list of
types or pairs of types. Adding a type or a trait means editing dozens to
hundreds of lines by hand, and the mistakes that slip through are a missing
or a repeated pair. The script lasts until macros can shrink the prelude
([roadmap](../roadmap.md), milestone 5).

- **Area:** `builtins`
- **Added:** 2026-12-11
- **Progress:** 0/5 (keep in sync with the row in [../TODO.md](../TODO.md))

## The lists

The largest families, as counted on 2026-12-11:

| Trait | Impls | Over |
| --- | --- | --- |
| `TryAs` | 401 | pairs of types (`#try_as`) |
| `Wrap` | 224 | pairs of types (`#wrap`) |
| `Widen` | 119 | pairs of types (`#widen_impls`) |
| arithmetic, from `Add` to `Num` | 4 to 21 each | the numerical types, or a part of them, such as the floats for `PowFloat`, and `string` for `Add` (`#arithmetic_traits`) |
| comparison, from `PartialEq` to `BinEq` | 21 to 26 each | the built-in types (`#comparison_traits`) |
| bitwise, from `BitNot` to `Bits` | 15 or 16 each | the integer types (`#bits_trait`) |
| `Parse`, `ToString`, `Canonical` | 22 to 25 each | the built-in types |

The 35 `forall` impls, the trait declarations and their docs are not
regular. They stay written by hand.

## Decisions

Settled on 2026-12-11. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Output | The generated impls are committed in `std/prelude.tsc`. The compiler (`include_str!` in `compiler/syntax/src/prelude.rs`) and the extension (`extension.js`) keep reading the file as it is. |
| Regions | The script rewrites only marked regions of `std/prelude.tsc`. Everything outside them is written by hand, and the script leaves it as it is. |
| Rules | The script holds the type lists, and the rules that choose the pairs, each citing its spec id in a comment, so `check-refs.js` reports a stale one. |
| Check | A test runs the script and fails if `std/prelude.tsc` differs from its output, so a hand edit inside a region, or a change not regenerated, is caught. |
| First output | The first version of the script gives the current prelude exactly, so adopting it changes nothing the compiler reads. |
| End | When macros can write the impls, each region becomes macro calls and the script is deleted ([roadmap](../roadmap.md), milestone 5). |

## Steps

- [ ] Settle the [open questions](#open-questions) (`/resolve`).
- [ ] Write the script and its test, with regions for the arithmetic
      traits only. The script's output equals the current prelude, and
      `cargo test` passes in `compiler/`.
- [ ] Move every other family in [the lists](#the-lists) into regions,
      each step still giving the current prelude exactly.
- [ ] Add the script and its test to `docs/area-map.md`. In `AGENTS.md`,
      add to rule 3 that a change to the prelude's generated impls goes
      through the script, and add to Conventions that regions are not
      edited by hand.
- [ ] Delete this todo with its `docs/TODO.md` row.

## Files

- `std/prelude.tsc`
- the script and its test, wherever [where it lives, a](#where-it-lives)
  puts them
- `AGENTS.md`, `docs/area-map.md`

## Open questions

### Where it lives

- [ ] **a. Place.** Where do the script and its test go? Leaning:
  `tools/build-prelude.js`, outside `tools/vscode-tsc/`, since it is not
  extension code. `std/` holds only TSC.
- [ ] **b. Language.** Node or Python? Leaning: Node. The repo's other
  scripts are Node (`build-grammar.js`, `check-refs.js`), so contributors
  need nothing new.

### Inputs

- [ ] **c. Type lists.** Does the script keep its own type lists, or read
  `PRIMITIVES` in `tools/vscode-tsc/build-grammar.js` or the names in
  `compiler/check/src/builtins.rs`? Leaning: its own lists, sorted into
  unsigned, signed and float types by width, as the rules for pairs need.
  The test also checks that every numerical type in `PRIMITIVES` appears
  in them, so a new type cannot be added in one place only.

### Format

- [ ] **d. Markers.** How is a region marked? Leaning: a plain comment on
  its own line before and after, such as `; generated: TryAs` and
  `; end generated`. A `;:` doc or a `;!` lint command there would attach
  to the item below it.
- [ ] **e. Comments inside regions.** Are the comments that group the
  impls today, such as `; from u8` in the casts, generated too? Leaning:
  yes, so the file reads as it does now.

### Check

- [ ] **f. Which test.** Is the check a Node test, or a `cargo test` that
  runs the script? Leaning: a `cargo test` that compares the prelude with
  the script's output, since rule 5 already runs `cargo test` after a
  prelude change. It needs Node wherever `cargo test` runs. Otherwise a
  Node test, listed in the checklist of `AGENTS.md`.

## Notes

- 2026-12-11, starting point: considered generating the impls,
  keeping them written by hand with a completeness test, and waiting for
  macros. Chose generating: the prelude is still being built, so it
  changes most now, and under the roadmap macros come only after the
  compiler. A completeness test alone catches missing pairs but saves no
  editing.
