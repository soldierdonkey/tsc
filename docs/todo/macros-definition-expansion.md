# macros-definition-expansion

Macros are planned (`#open_macros`). These notes cover what a macro may run,
when it runs and where its output goes, which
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
| Depth of macros writing macros | Macros writing macros have a depth limit. |
| Staging | The staging rule: a macro, and everything its body reaches, must be runnable without expanding that macro. |
| Monotone expansion | An expansion only adds code. Nothing it adds may change what code already resolved means; at most it makes that code an error ([constraints, 1](#constraints)). |
| Order of expansion | The program grows as calls expand, and a call expands once everything its macro reaches is resolved ([the model](#the-model)). |
| Place of generated items | Generated items stand where the macro call stood, so `#define_order_walk` takes them at the call's place in file order. |
| How macros run | The compiler's own code generator compiles a macro's reach, and LLVM's JIT (ORC, linked into `tsym`) runs it, in macro mode: a step count, an arena for each call, and panics returned to the compiler. There is no interpreter ([docs/roadmap.md](../roadmap.md), milestone 4). |

## Steps

- [ ] Settle the [open questions](#open-questions) (`/resolve`).
- [ ] Make the edits in [Spec changes](#spec-changes).
- [ ] Move the reasoning into the spec as `why:` lines, update
      `docs/area-map.md`, and delete this todo with its `docs/TODO.md`
      row.

## Files

- `spec/programs.tscd` (`#open_macros`), and `spec/macros.tscd` once
  there are macro rules

## The model

**Expansion grows the program.** Its dependencies are not all known before
expansion, since a call's output is unknown until it runs. They grow as
calls expand:

1. Each top-level form that is not a macro call is resolved as far as it
   can be. A local name that nothing defines yet is **pending**, since an
   unexpanded call may define it. An item that holds an unexpanded call is
   pending too.
2. A macro call is **ready** when its macro is defined and everything the
   macro's body reaches is resolved, with no pending names and no
   unexpanded calls. This is the staging rule.
3. A ready call runs, and its output takes the call's place. The new items
   join the program, and may resolve pending names. Macro calls and macros
   in the output are added to the calls still to expand.
4. When no calls remain, the program is checked as a whole, and
   `#define_order_walk` orders its defines.
5. If calls remain and none is ready, it is an error that names the chain:
   a cycle, or a name that nothing defines.

- Ready calls may expand in any order with the same result, since
  expansion is monotone ([constraints, 1](#constraints)).
- A name is reported as defined nowhere only once every call has expanded.
- Qualified names never wait. An imported module is fully expanded before
  its importers, since imports have no cycles (`#import_cycles`). Only
  unqualified local names can be pending.

## Spec changes

Nothing yet.

## Open questions

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### Pure macros

- [ ] **a. Pure.** What does pure exclude, besides I/O?

### Generated imports

- [ ] **a. mod in output.** May a macro emit a `mod` form? If it may, the
  module graph also grows during expansion: the module it imports must be
  compiled first, and `#import_cycles` must hold for the finished graph.

### Limits

- [ ] **a. Steps.** What counts as a step? Leaning: each call and each
  `recur`, counted by the generated code, so the count does not depend on
  how it is optimized.
- [ ] **b. The lint.** How does a lint set the budget, and what is the
  default?
- [ ] **c. Depth.** What is the depth limit on macros writing macros, and
  how is it set?

## Constraints

1. **Monotone expansion**, or a macro's helpers mean one thing when the
   macro runs and another in the finished program.
   - No feature may make code mean something different depending on
     whether other code exists, such as specialization, a default used
     when an impl is missing, lookup that falls back when a local name is
     missing, or a macro that asks whether a name exists.
   - It holds today through `#unique_top_level_names`, `#no_overlap` and
     `#bound_overlap_judgment`.

## Notes

- 2026-12-06, starting point: noted from a discussion of procedural
  macros, and of what operations a macro should be allowed to run.
- 2026-12-06, expansion: added monotone expansion, the depth limit on
  macros writing macros, how the program grows during expansion, and the
  place of generated items. Generated `mod` forms left open.
- 2026-12-11, how macros run: compiled and run in LLVM's JIT, not in an
  interpreter, so the language has one implementation. An interpreter of
  LLVM IR was considered and turned down: it is far slower, and LLVM's own
  is no longer maintained.
