# lints-memory-lints

Design the memory lints, and the in-place rule the first of them needs.
Three pieces, kept in one todo because they rest on one definition:

- **Inline reuse.** A rule in `#memory` that a `..` copy
  (`#copying_fields`), or a `set` or `set_at` (`#set_returns_new_array`),
  writes into its source's storage when the source is not used again, as
  `#box_reuse` already does for boxes.
- **`missed_reuse`.** A lint for a box rebuild that cannot reuse the old
  box's allocation, because of a later use of the old box that could move.
- **`large_copy`.** A lint for a copy of a large inline value that no
  reuse rule can avoid, because the source is still used.

Both lint names are working names (see [levels and
grouping](#levels-and-grouping)). Nothing here adds syntax.

- **Area:** `lints` (also `programs`, for `#memory`)
- **Added:** 2026-12-11
- **Progress:** 0/10 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

Settled on 2026-12-11. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| One todo ([why](#the-three-pieces-share-one-todo)) | The inline reuse rule and both lints are designed together, on one definition of "used again" in `#memory`. |
| Inline reuse ([why](#inline-copies-are-written-in-place-when-the-source-is-not-used-again)) | When the source of a `..` copy is not used again, the new value is written into the source's storage, and only the fields its bindings name are written. The same holds for `set` and `set_at` on an array. |
| Safety ([why](#the-lints-warn-only-where-no-correct-compiler-avoids-the-cost)) | A memory lint warns only where no correct compiler could avoid the cost, and never promises what happens at run time. |
| Split ([why](#missed_reuse-is-for-boxes-and-large_copy-for-inline-values)) | `missed_reuse` covers box rebuilds; `large_copy` covers copies of inline values over a threshold. A site gets at most one of them. |
| Where ([why](#the-memory-lints-belong-to-the-compiler)) | Both lints are checked by the compiler, in `compiler/check`, not by `tools/vscode-tsc/lints.js`. |

## Steps

- [ ] Settle the [open questions](#open-questions) (`/resolve`).
- [ ] Spec: define "used again" in `#memory`, and make `#box_reuse`,
      `#big_values_on_heap` and `#push_reuses_buffer` cite it.
- [ ] Spec: add the inline reuse rule to `#memory`, with examples, and a
      line pointing to it from `#copying_fields` and
      `#set_returns_new_array`.
- [ ] Spec: the default level of the memory lints in
      `#lint_command_form`, the `memory` parent lint if
      [levels and grouping](#levels-and-grouping) keeps it, and the
      entries in `#lints`.
- [ ] Spec: the `missed_reuse` rule and its examples, beside `#box_reuse`.
- [ ] Spec: the `large_copy` rule and its examples, beside the inline
      reuse rule, and a line relating it to `#large_array`.
- [ ] Compiler: one last-use analysis in `compiler/check`, over the typed
      IR, with tests. It answers "is this value used again after this
      expression?" for the lints now and for `compiler/codegen` later.
- [ ] Compiler: report both lints from that analysis, with tests. This
      waits on the compiler reading lint commands (`#lint_commands`) and
      reporting warnings, which it does not do yet.
- [ ] Codegen: write `..` copies, `set` and `set_at` in place by the inline
      reuse rule, with a test that a `..` update of a large struct inside a
      loop copies no more than the fields it names. This waits on
      `compiler/codegen` ([roadmap, milestone 3](../roadmap.md#3-compiler)).
- [ ] Move the reasoning into the spec as `why:` lines, update
      `docs/area-map.md`, and delete this todo with its `docs/TODO.md` row.

## Files

- `spec/programs.tscd` (`#memory`, `#box_reuse`)
- `spec/lints.tscd` (`#lint_command_form`, `#lints`, `#lint_subsets`,
  `#debug_use`)
- `spec/declarations.tscd` (`#copying_fields`)
- `spec/builtins.tscd` (`#set_returns_new_array`, `#push_reuses_buffer`)
- `spec/types.tscd` (`#big_values_on_heap`, `#large_array`)
- `compiler/check/src/` (the last-use analysis and the lints)
- `compiler/syntax/src/diag.rs` (warnings)
- `compiler/codegen/` (once it exists)

The extension needs no change: it checks neither lint, and keeps no list
of lint names.

## The model

**Used again.** A value is used again after an expression R when anything
evaluated after R, in the same call of the function that holds R, reads
it (`#call_evaluation_order`). That covers a mention of any name bound to
it, a function value that keeps it alive (`#lifetime_by_reference`), and
a value that contains it. A top-level value is always used again, since
it lives for the whole program (`#no_hidden_cycles`). The exact wording is
open ([used again, a to c](#the-definition-of-used-again)).

**A copy.** An inline value is copied when it goes into a new value: as a
field of a constructor, as the source of a `..` copy, as the array of a
`set` or `set_at`, into a box, or as an item of a list. Binding a value or
passing it is not a copy. Values are immutable (`#bindings_immutable`), so
a compiler may share storage there instead.

### Inline reuse

When the source of a `..` copy is not used again after it, the new value
is written into the source's storage, and only the fields the bindings
name are written. Counted fields that are kept move to the new value, so
their counts do not change. The same holds for `set` and `set_at`: only
the one item is written. Nothing can observe this, as with `#box_reuse`.

    (struct GameState |tick : u64 score : f64 tiles : [Array u8 4096]|)
    (define step = {fn |s : GameState -> GameState|
        (GameState ..s tick = (+ s.tick 1_u64))})
        ; when the caller does not use its argument again, only tick is written

### missed_reuse

It warns at a mention M of a name b when all of these hold:

- **The rebuild.** An expression R, `(box E)`, is one `#box_reuse` would
  apply to: E is built from b's contents, through `(unbox b)` or names
  bound by a box pattern on b, and the new box has b's type.
- **The same frame.** b is a parameter, a `let` or a pattern binding in
  the same function body as R and in the same loop iteration, not bound
  outside an enclosing `fn` or `loop`.
- **After R, on every path.** M is evaluated after R on every path from
  R: a later item of an enclosing `do`, or a later argument of an
  enclosing call or constructor. A mention in one arm of a later `if`
  does not count. A mention in another `match` arm is not after R.
- **A whole use.** M passes b, returns it, stores it or binds it. A read
  of a part, through `unbox` or a pattern, does not count, since a
  compiler may read it before R.
- **A direct mention.** M is not inside a `fn` literal, a `debug`
  (`#debug`) or an `assert`.

The message names R, and says that R cannot reuse b's allocation because
of M. It never says that R would reuse it otherwise: the box's count may
be more than 1 at run time.

    (define bump_and_keep = {fn |b : [Box [Tree u8]] -> [Pair [Box [Tree u8]] [Box [Tree u8]]]|
        (match b
            (box (Tree.Node left = l value = v right = r)) =>
                (Pair (box (Tree.Node [u8] left = l value = (+ v 1_u8) right = r))
                      b)   ; warning: missed_reuse; the box above cannot reuse b's allocation
            (box (Tree.Leaf)) => (Pair b b))})

### large_copy

It warns at a copy of an inline value whose size is over a threshold
([sizes, g](#sizes)) when the source is used again whole after the copy,
on any path. Then the source and the copy both exist, so the copy happens
whatever the compiler does. The message names the use that keeps the
source, and suggests a Box around the field that makes the value large,
or building the copy after the source's last use.

    (define step_and_keep = {fn |s : GameState -> [Pair GameState GameState]| (do
        (let next = (GameState ..s tick = (+ s.tick 1_u64)))
            ; warning: large_copy; copies about 4 KiB of s, which is used again below;
            ; put tiles in a Box, or build next after the last use of s
        (Pair s next))})

## Reasoning

### The three pieces share one todo

- [x] The inline reuse rule, `missed_reuse` and `large_copy` are designed
  together.
  - Why: each lint reports exactly where a reuse rule does not apply. If
    the lints and the rules used different definitions of "used again",
    a lint would warn about code the compiler writes in place, or stay
    silent about code it copies.
  - Rejected: three todos (each would restate the definition, and the
    lints cannot be specified before the rule).

### Inline copies are written in place when the source is not used again

- [x] A `..` copy whose source is not used again writes into the source's
  storage, and writes only the fields its bindings name.
  - Why: a step function over a large state, the common shape for a
    game or a simulation, then costs the fields it changes, not the
    state's size. It is the direction `#bindings_immutable` already
    describes: writing in place only into a value nothing else refers
    to.
  - Why not leave it to LLVM: nothing guarantees it. LLVM usually writes a
    small struct update in place, but a large inline array can keep a
    `memcpy` on every step.
  - Cost accepted: the compiler must arrange who owns a value's storage
    across calls, so that a callee can write into an argument the caller
    does not use again ([used again, b](#the-definition-of-used-again)).
  - Rejected: telling programmers to box large fields (`#large_array`
    only warns at 64 KiB, and boxing every field costs an allocation per
    value); an explicit consuming `..` (see [Notes](#notes)).
- [x] `set` and `set_at` follow the same rule.
  - Why: an array update has the same shape as a `..` copy: one part
    replaced, the rest kept.

### The lints warn only where no correct compiler avoids the cost

- [x] A memory lint warns only when every correct compiler pays the cost,
  and its message never promises what happens at run time.
  - Why: a warning that depends on how clever the compiler is would come
    and go between builds and compilers. A warning that is sometimes
    wrong teaches people to allow the lint.
  - Why not warn at any later mention: a later read of a part could be
    moved before the rebuild by the compiler, so it may block nothing.
  - Cost accepted: the lints miss cases, such as a capture by a closure,
    a use in a loop's next iteration, or a use in one arm. A missed
    warning is harmless.

### missed_reuse is for boxes and large_copy for inline values

- [x] `missed_reuse` covers box rebuilds, and `large_copy` covers copies
  of inline values over a threshold.
  - Why: a missed box reuse is an allocation, whatever the box holds. A
    missed inline write costs bytes in proportion to the value's size, so
    only large values are worth a warning. With one lint for each, a site
    gets at most one warning, with one fix.
  - Rejected: `missed_reuse` for inline copies too (a small struct's
    missed in-place write is not worth a warning, and a large one would
    get both lints).
- [x] `missed_reuse` warns at the later use, and only when it is on every
  path, whole and direct. `large_copy` warns at the copy, on any path.
  - Why: `missed_reuse` blames the use, so the use must be one the
    programmer can move. `large_copy` blames the copy, which certainly
    happens on any path where the source is used again whole.

### The memory lints belong to the compiler

- [x] `compiler/check` reports both lints.
  - Why: both need types, patterns and evaluation order, which
    `lints.js` does not have. The last-use analysis is also one that
    `compiler/codegen` needs.
  - Cost accepted: an editor shows them only through the compiler.

## Spec changes

- `#memory` gains a rule defining "used again" (working id `used_again`).
  `#box_reuse` "When a box is not used again", `#big_values_on_heap`
  "When an operand is not used again (#memory)" and `#push_reuses_buffer`
  "When the list given to push is not used again (#memory)" cite it
  ([why](#the-three-pieces-share-one-todo)).
- `#memory` gains the inline reuse rule (working id `inline_reuse`), after
  `#box_reuse`
  ([why](#inline-copies-are-written-in-place-when-the-source-is-not-used-again)).
- `#copying_fields` and `#set_returns_new_array` each gain a line pointing
  to the inline reuse rule.
- `#memory` gains the `missed_reuse` and `large_copy` rules, each beside
  the reuse rule it reports on
  ([why](#missed_reuse-is-for-boxes-and-large_copy-for-inline-values)).
- `#lint_command_form` "warn, which is the default for every lint" changes
  to give the memory lints their own default, if
  [levels and grouping, d](#levels-and-grouping) settles on one.
- `#lints` gains an entry for each lint, and for `memory` if it is kept.
- `#lint_subsets` and `#debug_use` ("It is the only subset so far")
  change if `memory` is a parent lint.
- `#large_array` gains a line saying how it relates to `large_copy`.

## Open questions

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### The definition of used again

Both reuse rules and both lints rest on it. A guarantee that is too
strong binds every compiler; one that is too weak makes the rule useless.

- [ ] **a. Paths.** When a later use is in one arm only, is the value
  used again on every path, or only on the paths through that arm?
  Leaning: on every path, for the guarantee, so a simple compiler meets
  it. A compiler may still write in place in more cases.
- [ ] **b. Parameters.** A parameter's value is used again if the caller
  uses its argument again. Does the guarantee hold across the call, so
  that `step` above writes in place when its caller is done with the
  argument? Leaning: yes, or a step function never gets it. The calling
  convention then passes ownership of an argument the caller does not use
  again.
- [ ] **c. Values inside values.** When the source of a `..` copy is
  bound by a pattern to a field of a struct or a box, is it written in
  place? Leaning: only when the value that contains it is not used again
  either, and for a box, when its count is 1 at run time.

### Levels and grouping

- [ ] **d. Default level.** Are both lints off by default, unlike every
  lint so far? Leaning: yes. `#reference_counting` says memory management
  is not a priority, and neither lint is about correctness.
- [ ] **e. A memory lint.** Are both subsets of a lint `memory`, so that
  `;!! warn memory` turns both on? Leaning: yes. `#lint_subsets` then
  needs a lint that has no warnings of its own.
- [ ] **f. Names.** Are `missed_reuse`, `large_copy` and `memory` the
  names?

### Sizes

- [ ] **g. Threshold.** Over what size does `large_copy` warn? Leaning:
  1 KiB, well below `#large_array`'s 64 KiB.
- [ ] **h. Measure.** How is a value's size counted, when `usize` and
  pointer widths vary by target (`#size_types`)? Leaning: the same measure
  as `#large_array`, defined once in `#types`.
- [ ] **i. Generic code.** Does `large_copy` warn when the size depends
  on a type parameter? Leaning: no, it warns only for concrete types, as
  `#large_array` does.

### Coverage

- [ ] **j. Captures.** Is a large inline value captured by a closure a
  copy, for `large_copy`? `#function_value_size` says a function value
  refers to the values it keeps alive, which suggests it is not.
- [ ] **k. Big types and List.** Does `missed_reuse` later cover a big
  number operand (`#big_values_on_heap`) or the list given to `push`
  (`#push_reuses_buffer`) whose buffer reuse is blocked by a later use?
  Leaning: yes, by the same definition.

## Constraints

Whatever the open questions settle, the design must keep these:

1. **One definition.** The reuse rules, the lints and `compiler/codegen`
   use the same "used again", or a lint and the generated code disagree.
2. **No dependence on optimization.** No warning comes or goes with the
   build's optimization level or the compiler's cleverness.
3. **At most one lint per site**, so each warning has one fix.
4. **No promise about run time.** A message says what the code prevents,
   never what would happen without it, since counts are known only at
   run time.

The parts still open are in [open questions](#open-questions).

## Notes

- 2026-12-11, origin: from a discussion of an explicit `(drop x)`, which
  ends a name in the scope that bound it, and a consuming `..` that works
  only where `drop` does. Considered both; chose neither for now.
  `drop` clashes with the built-in `drop` (`#take_drop_split`). Under
  reference counting it ends a name, not a value. And it shows memory to
  programs, against `#reference_counting`. A consuming `..` can only
  check that a name is dead, which last-use analysis already gives. A
  lint gives the same feedback with no new syntax. Worth revisiting when
  `std::io` brings handles that need closing, or when in-place assignment
  (`#bindings_immutable`) arrives.
- 2026-12-11, large copies: the question was whether two game states that
  differ by one `f64` take double the memory. While both are alive, the
  inline part is held twice. Fields behind a pointer are shared
  (`#box_copy_shares`). That led to the inline reuse rule and
  `large_copy`.
