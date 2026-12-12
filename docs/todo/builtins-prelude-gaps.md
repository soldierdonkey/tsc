# builtins-prelude-gaps

The prelude declares every built-in trait the spec lists, with its impls
(`#prelude_contents`), and `cargo test` passes. What is left is listed
here: gaps in what the evaluator runs, too few doc examples, and the parts
the spec defers to their own open questions. Each says where it is done and
in which milestone of the [roadmap](../roadmap.md).

- **Area:** `builtins`
- **Added:** 2026-12-11
- **Progress:** 0/9 (keep in sync with the row in [../TODO.md](../TODO.md))

## The gaps

| Gap | What is missing | Where | Milestone (leaning) |
| --- | --- | --- | --- |
| [Containers of a program's types](#containers-of-a-programs-types) | An intrinsic `==`, `<` or `clamp` on a container that holds a program's own struct or enum stops with "not supported by the interpreter yet" | `compiler/eval/src/builtins.rs`, `built_in_only` | 1, in the evaluator |
| [A program's Canonical impls](#a-programs-canonical-impls) | Canonical text never calls a program's own `Canonical` impl, so `#canonical_text_checks` checks nothing | `compiler/eval/src/text.rs` | 3, in `codegen` |
| [Big and wide numbers](#big-and-wide-numbers) | Their impls are declared, but the evaluator stops on `u128` and wider, `ubig`, `ibig`, `f128` and `f256` (`#big_types`) | `compiler/eval/src/num.rs` | 3, in `codegen` |
| [Doc examples](#doc-examples) | The prelude has 7 doc examples, so most traits have none | `std/prelude.tsc` | 1 |
| [Container text](#container-text) | `ToString` for the containers (`#open_to_string_text`) | the spec, then `std/prelude.tsc` | 5 |
| [List operations](#list-operations) | Which list operations exist, and whether they are trait methods (`#open_list_operations`) | the spec, then `std/prelude.tsc` | 5 |
| [Map keys](#map-keys) | The bound on a map's keys (`#open_map`) | the spec, then `std/prelude.tsc` | 5 |

### Containers of a program's types

`built_in_only` refuses to compare a container whose type holds a
program's own type, such as a `[List Point]`, since the intrinsic cannot
call the item's own impl. `examples/` has no program that needs it, which
is why it passed. It is the one gap that matters for the evaluator to be
the compiler's reference ([roadmap](../roadmap.md), milestone 3): a
program that compares lists of its own structs cannot be run both ways
until it is done.

### A program's Canonical impls

A program may write its own `Canonical` impl (`#canonical_and_magic`),
but the evaluator always writes magic text (`#magic`), so the checks of
`#canonical_text_checks` have nothing to run. The evaluator is deleted at
the end of milestone 3, so this is done once, in `codegen`, unless an
example program needs it sooner.

### Big and wide numbers

`compiler/README.md` lists them as left out until a program needs them.
Done in the evaluator, the work would be thrown away with it, so it is done
in `codegen`. The spec pass at the start of milestone 3 decides which of
these types the first compiler supports.

### Doc examples

The prelude's doc examples run in `cargo test`. Under the roadmap they
will also run compiled, so each one is a test of the compiler too. A
trait's examples show what its impls give, including the edge cases, such
as overflow and NaN, that `#integer_overflow` and `#nan_comparison`
describe.

The rules for docs other than examples, such as `#doc_summary`,
`#entry_order`, `#doc_needs` and `#code_spans`, are not checked by the
compiler at all, for any module. Checking them is not part of this todo.

### Container text

`#prelude_contents` lists it as provisional: the containers get
`ToString` later. Settled with `#open_to_string_text`, then written in the
prelude.

### List operations

`#open_list_operations` asks which exist, such as `len`, `push`, `filter`
and `set`, and whether they become methods of shared traits, as `get`,
`map`, `fold` and `zip` are (`#get_trait`, `#map_fold_zip_traits`). That
may add traits to the prelude.

### Map keys

The prelude marks the place: "the bound on a map's keys is settled with
maps" (`#open_map`). It decides which trait a key needs, and so which
types can be keys.

## Decisions

None yet. The milestones in [the gaps](#the-gaps) are leanings until
[when, a](#when) is settled.

## Steps

- [ ] Settle the [open questions](#open-questions) (`/resolve`).
- [ ] [Containers of a program's types](#containers-of-a-programs-types):
      compare them in the evaluator, with a test project that compares a
      `[List Point]`, and remove the temporary choice from
      `compiler/README.md`.
- [ ] [Doc examples](#doc-examples): give each prelude trait at least one
      doc example, and `cargo test` passes.
- [ ] [A program's Canonical impls](#a-programs-canonical-impls): call
      them in `codegen`, and check them as `#canonical_text_checks`
      says.
- [ ] [Big and wide numbers](#big-and-wide-numbers): support the types
      that the spec pass of milestone 3 chooses, in `codegen`.
- [ ] [Container text](#container-text): settle `#open_to_string_text`,
      and write the impls.
- [ ] [List operations](#list-operations): settle
      `#open_list_operations`, and write what it decides.
- [ ] [Map keys](#map-keys): settle `#open_map`, and write the bound.
- [ ] Delete this todo with its `docs/TODO.md` row.

## Files

- `std/prelude.tsc`
- `compiler/eval/src/builtins.rs`, `compiler/eval/src/text.rs`,
  `compiler/README.md`, and test projects under `compiler/tsym/tests/`
- `compiler/codegen/`, once milestone 3 creates it
- `spec/builtins.tscd`, `spec/types.tscd`

## Open questions

### When

- [ ] **a. Milestones.** Is each gap done in the milestone that
  [the gaps](#the-gaps) leans to? Leaning: yes. Only the containers and
  the doc examples are needed before the compiler, so milestone 1 ends
  with them.
- [ ] **b. Deferred items here.** The last three gaps are open questions
  of the spec already. Should they stay in this todo, or only in the spec
  (AGENTS.md, rule 8)? Leaning: stay, as pointers, so this todo lists
  everything the prelude still lacks. Each is designed in the spec, or in
  a todo of its own if it takes several steps.

### Containers

- [ ] **c. How the intrinsic reaches the impl.** For `==` on a
  `[List Point]`, the evaluator needs `Point`'s `PartialEq` instance.
  Does monomorphization add it whenever a container's intrinsic is used at
  such a type (`#method_dependencies`), or does the evaluator look it up
  while running? Leaning: monomorphization adds it, since `codegen` will
  need the same instance, and the evaluator looks up no type while running
  (Types at run time, in `compiler/README.md`).

## Notes

- 2026-12-11, starting point: listed after checking the prelude against
  the spec. No trait is missing. The gaps are taken from the temporary
  choices of `compiler/README.md` and the provisional parts of
  `#prelude_contents`.
