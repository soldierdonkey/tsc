# macros-definition-expansion

Macros are planned (`#open_macros`). These notes cover what a macro may run
and when it can run, which
[macros-macro-tokens](macros-macro-tokens.md) leaves out. Syntax is
hypothetical.

- **Area:** `macros`
- **Added:** 2026-12-06
- **Progress:** 0/3 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

Settled on 2026-12-06. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Kinds of macro | One kind for now: pure macros. |
| I/O | A macro does no I/O. |
| Step budget | A macro run has a step budget, set through a lint. |
| Macros writing macros | A macro may write macros. |
| Budget of a written macro | A macro written by a macro gets a new step budget of its own. |
| Staging | The staging rule: a macro, and everything its body reaches, must be runnable without expanding that macro. |

## Steps

- [ ] Settle the [open questions](#open-questions) (`/resolve`).
- [ ] Make the edits in [Spec changes](#spec-changes).
- [ ] Move the reasoning into the spec as `why:` lines, update
      `docs/area-map.md`, and delete this todo with its `docs/TODO.md`
      row.

## Files

- `spec/programs.tscd` (`#open_macros`), and `spec/macros.tscd` once
  there are macro rules

## Spec changes

Nothing yet.

## Open questions

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### Pure macros

- [ ] **a. Pure.** What does pure exclude, besides I/O?

### Step budget

- [ ] **a. Steps.** What counts as a step?
- [ ] **b. The lint.** How does a lint set the budget, and what is the
  default?

## Notes

- 2026-12-06, starting point: noted from a discussion of procedural
  macros, and of what operations a macro should be allowed to run.
