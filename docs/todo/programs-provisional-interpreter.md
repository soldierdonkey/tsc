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
- **Progress:** 0/8 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

Settled on 2026-12-04. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Target | TSC is compiled. The interpreter is provisional and is retired once the compiler runs the example programs. |
| Behaviour | The interpreter follows the spec. A question about what a program does that the interpreter meets goes in the spec's open questions, since it applies to the compiler too, never into the interpreter alone. |
| Open spec questions | Where the spec is open (`#open_to_string_text`, `#open_automatic_impls`), the interpreter leaves the feature out or makes a temporary choice, recorded in [Notes](#notes) and marked in its code. |
| Shortcuts | Only the interpreter may hard-code the built-in traits on the built-in types (`#open_prelude_traits`) and carry types at run time. Neither is a rule of the language. |

## Steps

- [ ] Settle the [open questions](#open-questions) (`/resolve`).
- [ ] Lexer and parser for `.tsc` files (`#lexical`, `#grammar`).
- [ ] Dependency pass: find what each define uses, report cycles, and
      order the defines (`#define_dependencies`,
      `#define_evaluation_order`, `#define_order_walk`).
- [ ] Type pass: literal types, type arguments and impl choice
      (`#literal_types`, `#settled_by_arguments`, `#lookup_by_inputs`).
- [ ] Evaluator, with the built-ins hard-coded on the built-in types, and
      panics that write the line of `#exit_codes`, including a host stack
      overflow turned into a `stack_overflow` panic (`#resource_panics`).
- [ ] Canonical text, `debug`, `assert_eq` and the checks of doc examples
      (`#constructed_value_text`, `#doc_examples`).
- [ ] Run the five example programs (`examples/`) and their doc examples.
- [ ] Update `README.md` (it says nothing runs TSC programs yet),
      `docs/area-map.md` and the audit, and delete this todo with its
      `docs/TODO.md` row

## Files

- the interpreter's folder, still to be chosen
  ([where it lives](#where-it-lives))
- `README.md`, `docs/area-map.md`, `docs/README.md`
- `docs/audits/interpreter-prerequisites.md`

## Open questions

### Where it lives

- [ ] **a. Language.** What language is the interpreter written in?
  Leaning: the one the compiler will be written in, so the parts below
  carry over.
- [ ] **b. Folder.** Where does it live, such as `tools/interpreter/`, and
  which area does that folder belong to?

### What carries over to the compiler

- [ ] **c. Shared front end.** Are the lexer, parser, dependency pass and
  type pass written as the compiler's own front end, to be kept, or as
  throwaway code? Both passes are needed by the compiler too.
- [ ] **d. Types at run time.** Does the evaluator run after the type pass,
  or carry types through evaluation? Leaning: after the type pass, since
  the compiler needs it anyway.

### Temporary choices

- [ ] **e. Size types.** The width of `usize` and `isize` is the target's
  (`#size_types`). Leaning: 64 bits, as on most hosts.
- [ ] **f. Big and wide numbers.** Are `u128` and wider, `ubig`, `ibig`,
  `f128` and `f256` (`#big_types`) in the first version, or left out until
  a program needs them? The example programs use none.

## Notes

- 2026-12-04, target: the author stated that TSC is to be compiled and the
  interpreter is only provisional. The audit's runtime gaps went into the
  spec's open questions, since they apply to both.
