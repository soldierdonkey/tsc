# programs-module-structure

Look again at the restrictions on how modules are laid out, and lift the
ones that cost more than they give. They are `#no_sibling_imports`,
`#modules_in_directories` and `#directory_namespace`, with their effect
on `#internal_modules`. Nothing is decided yet. This todo records the
direction, not a plan.

- **Area:** `programs`
- **Added:** 2026-12-06
- **Progress:** 0/4 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

None yet.

## Steps

- [ ] Settle the [open questions](#open-questions) (`/resolve`), and
      flesh out this todo.
- [ ] Change the spec (`#modules`, `#module_visibility`) and its examples.
- [ ] Change the compiler's module rules and their tests.
- [ ] Move the reasoning into the spec as `why:` lines, update
      `docs/area-map.md`, and delete this todo with its `docs/TODO.md`
      row.

## Files

- `spec/programs.tscd` (`#modules`, `#module_visibility`,
  `#open_programs`)
- `compiler/syntax/src/project.rs`, `compiler/check/src/resolve.rs`,
  `compiler/syntax/src/diag.rs`
- `examples/` (any layout these rules forced)

## Open questions

### Which restrictions to lift

- [ ] **a. Sibling imports.** Should a module be able to import a module
  in its own directory (`#no_sibling_imports`)? Today shared code has to
  go in an `internal` directory below them.
- [ ] **b. Files at the root.** Should the entry module be able to import
  other files at the project root (`#modules_in_directories`)?
- [ ] **c. File beside a directory.** Should `geometry.tsc` and a
  `geometry/` directory be allowed together (`#directory_namespace`)? If
  so, is `geometry.tsc` the directory's module, as in Rust, and what does
  that mean for `#module_path` and `tsym test` paths?
- [ ] **d. Others.** Are there other layout rules worth relaxing?

### What the rules were for

- [ ] Without `#no_sibling_imports`, what keeps dependencies pointing
  down or across, and is that still wanted? Does `#import_cycles` alone
  cover it?
- [ ] Do `#internal_modules` and `#nested_internal` still work, and still
  matter, once siblings can import each other?
- [ ] Does any change touch the open questions on `std` in
  `#open_standard_library`, or on the project root in
  `#open_project_root`?

## Notes

- 2026-12-06, origin: added as a vague todo, to come back to.
