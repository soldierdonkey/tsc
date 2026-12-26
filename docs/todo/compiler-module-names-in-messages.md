# compiler-module-names-in-messages

Show a type or trait of another module with its module in every message. Today a
message has its name alone, so advice such as `write shapes::pick [Thing] [X]`
can't be copied: the type has to be written `shapes::Thing`
(`#prefix_qualified_access`). Two types with one name also look the same in a
type mismatch.

- **Area:** `compiler`
- **Added:** 2026-12-23
- **Progress:** 0/4 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

Settled on 2026-12-23. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Where the module is shown | In every message that names a type or trait of another module, not only in advice on what to write. |

## Steps

- [ ] Settle the [open question](#open-questions), and find every place where a
      message shows a type or a trait.
- [ ] Show the module there, with tests that have the type in another module.
      One of them follows the advice as it is written, and compiles.
- [ ] Take the temporary choice on it out of `compiler/README.md`, The type
      pass.
- [ ] Delete this todo with its `docs/TODO.md` row and its row in the roadmap.

## Files

- `compiler/check/src/ty.rs`, and what writes messages in
  `compiler/check/src/typeck/`
- Tests in `compiler/check/tests/`
- `compiler/README.md`

## Open questions

- [ ] **a. A name that the file has imported.** Where the file of the error can
  write a type of another module in a shorter way, does the message show that
  way or the full one? Leaning: what the file can write, so that advice can be
  copied.

## Notes

- 2026-12-23, starting point: found while fixing advice that dropped type
  arguments (`#omitted_type_arguments`). Considered (a) to leave it, with a line
  in `compiler/README.md`, (b) the module in every message, and (c) only in
  advice. The owner chose (b).
- 2026-12-25, where it is done already: the call that is suggested for an
  uncalled variant (`#uncalled_variant`) names each type as the file can write
  it, `(shapes::Sh.Dot [shapes::Pl])` (`Here` and `Checker::path` in
  `typeck/mod.rs`). A type that the file has no name for is left to the reader
  there, as `[T]`.
