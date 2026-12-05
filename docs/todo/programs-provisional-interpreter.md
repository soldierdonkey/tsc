# programs-provisional-interpreter

Build an interpreter that runs TSC programs until the compiler can. TSC is
a compiled language, so the interpreter is provisional: what a program
does is set by the spec, and the interpreter decides nothing the compiler
will not also follow. What it has to design around is in the audit
[interpreter-prerequisites](../audits/interpreter-prerequisites.md): a
type pass (`#settled_by_arguments`, `#monomorphization`), a dependency
pass at start-up (`#define_dependencies`), hard-coded built-in traits
(`#builtins`) and canonical text (`#constructed_value_text`).

- **Area:** `programs`
- **Added:** 2026-12-04
- **Progress:** 1/9 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

Settled on 2026-12-04 and 2026-12-05. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Target | TSC is compiled. The interpreter is provisional and is retired once the compiler runs the example programs. |
| Behaviour | The interpreter follows the spec. A question about what a program does that the interpreter meets goes in the spec's open questions, since it applies to the compiler too, never into the interpreter alone. |
| Open spec questions | Where the spec is open (`#open_to_string_text`, `#open_automatic_impls`), the interpreter leaves the feature out or makes a temporary choice, recorded in [Notes](#notes) and marked in its code. |
| Shortcuts | Only the interpreter may hard-code the built-in traits on the built-in types (`#open_prelude_traits`) and carry types at run time. Neither is a rule of the language. |
| Language | Rust, chosen as the compiler's language too, so code can carry over to the compiler. |
| Shared front end | The lexer, parser, dependency pass and type pass are the compiler's own front end, built to be kept: library crates with source spans, real diagnostics and a typed IR codegen can use. The evaluator is its own crate, deleted when the interpreter is retired. |
| Types at run time | The evaluator runs on the type pass's typed IR, after the pass. It does not carry types at run time, so that shortcut goes unused. |
| Folder | `compiler/`, a cargo workspace at the repo root, in a new area `compiler` (area index and area map). |
| Testing | Unit tests in each crate, plus an integration test that runs the five `examples/` programs and their doc examples. AGENTS.md gains a rule: run `cargo test` in `compiler/` after touching it. |
| Invocation | One `tsc` binary: `tsc run <project>` runs `main`, `tsc test <project>` checks the doc examples. The compiler later adds `tsc build`. |
| Size types | `usize` and `isize` are 64 bits in the interpreter (`#size_types`), a temporary choice marked in its code. |
| Big and wide numbers | Left out of the first version: `u128` and wider, `ubig`, `ibig`, `f128`, `f256` (`#big_types`). The type pass accepts them; the evaluator reports them as not supported by the interpreter yet, marked in its code. Added when a program needs them. |

## Steps

- [x] Settle the open questions (`/resolve`).
- [ ] Set up the `compiler/` cargo workspace (crates for syntax, checks,
      the evaluator and the `tsc` CLI), add the `compiler` area to the
      area index and `docs/area-map.md`, and add the `cargo test` rule to
      `AGENTS.md`.
- [ ] Lexer and parser for `.tsc` files, with source spans and
      diagnostics (`#lexical`, `#grammar`).
- [ ] Dependency pass: find what each define uses, report cycles, and
      order the defines (`#define_dependencies`,
      `#define_evaluation_order`, `#define_order_walk`).
- [ ] Type pass: literal types, type arguments and impl choice
      (`#literal_types`, `#settled_by_arguments`, `#lookup_by_inputs`),
      producing the typed IR.
- [ ] Evaluator over the typed IR, in its own crate, with the built-ins
      hard-coded on the built-in types, and panics that write the line of
      `#exit_codes`, including a host stack overflow turned into a
      `stack_overflow` panic (`#resource_panics`).
- [ ] Canonical text, `debug`, `assert_eq` and the checks of doc examples
      (`#constructed_value_text`, `#doc_examples`).
- [ ] `tsc run` and `tsc test`, and an integration test that runs the
      five example programs (`examples/`) and their doc examples.
- [ ] Update `README.md` (it says nothing runs TSC programs yet),
      `docs/area-map.md` and the audit, and delete this todo with its
      `docs/TODO.md` row

## Files

- `compiler/` (new cargo workspace)
- `README.md`, `AGENTS.md`, `docs/area-map.md`, `docs/README.md`
- `docs/audits/interpreter-prerequisites.md`

## Open questions

None.

## Notes

- 2026-12-04, target: the author stated that TSC is to be compiled and the
  interpreter is only provisional. The audit's runtime gaps went into the
  spec's open questions, since they apply to both.
- 2026-12-05, language: Rust, Node (JavaScript or TypeScript), or a
  throwaway in whatever is fastest were considered. Rust was chosen as the
  compiler's language too, so the passes can be written once, and its
  fixed-width integers match `#integer_overflow` and `#shift_width`.
- 2026-12-05, shared front end: keeping the whole front end, keeping only
  the lexer and parser, or writing everything as throwaway were considered.
  The whole front end is kept, because the compiler needs the type pass
  and the dependency pass unchanged and `#settled_by_arguments` keeps the
  type pass small. A separate evaluator crate keeps the interpreter easy
  to retire.
