# compiler-slow-lookups

Make impl lookup fast on the programs where it proves the same goal again each
time it meets it (`#impl_lookup`, `#several_headers_match`, `#goal_stack`). The
programs are contrived, and all but two [found later](#slow-since-later-checks)
are valid. No existing project is slow, so this is about speed only: no program
gives a wrong result.

- **Area:** `compiler`
- **Added:** 2026-12-22
- **Progress:** 0/6 (keep in sync with the row in [../TODO.md](../TODO.md))

## The slow cases

The lookup is `find_in`, `by_impl` and `prove_bounds` in
`compiler/check/src/typeck/lookup.rs`. It keeps nothing between two goals. All
times are in seconds, for a whole `tsym run`, measured on 2026-12-22 at 17e7545
on an Apple M3. A debug build is the one that `cargo test` runs. Always run
these programs under a time limit.

Each program is a whole `src/main.tsc`, at a small size. In all but the one on
traits bounded by each other, the value in `main` is a W two levels deep. For n
levels, nest `(W inner = ...)` n times. The first line is the same in all:

```
(struct [W T] |inner : T|)
```

| Case | Size | Debug | Release |
| --- | --- | --- | --- |
| [Two bounds that lead to the same goals](#two-bounds-that-lead-to-the-same-goals) | 12, 14, 16 levels | 0.3, 1.0, 4.0 | 0.03, 0.11, 0.42 |
| [Two impls that both fail late](#two-impls-that-both-fail-late) | 12, 14, 16 levels | 0.5, 1.9, 7.3 | 0.05, 0.19, 0.72 |
| [An impl that always meets a repeat](#an-impl-that-always-meets-a-repeat) | 12, 14, 16 levels | 0.7, 2.5, 10 | 0.07, 0.27, 1.1 |
| [Traits bounded by each other](#traits-bounded-by-each-other) | 8, 9, 10 traits | 0.9, 7.4, over 60 | 0.10, 0.81, 7.8 |
| [A deep type behind one bound](#a-deep-type-behind-one-bound) | 50, 100, 200 levels | 0.1, 0.7, 6.9 | 0.02, 0.08, 0.68 |

### Two bounds that lead to the same goals

```
(struct [W T] |inner : T|)
(trait [A T] a : [T -> string])
(trait [B T] b : [T -> string])
(impl [A i32] a = {fn |x : i32 -> string| "a"})
(impl [B i32] b = {fn |x : i32 -> string| "b"})
(impl [forall T with [A T] [B T]] [A [W T]] a = {fn |x : [W T] -> string| "a"})
(impl [forall T with [A T] [B T]] [B [W T]] b = {fn |x : [W T] -> string| "b"})
(define main = {fn |-> Unit| (print (a (W inner = (W inner = 1))))})
```

The A and the B goal of each level both need the A and the B goal one level
down, so the time doubles with each level. It prints `a`.

### Two impls that both fail late

```
(struct [W T] |inner : T|)
(trait [A T])
(trait [B T])
(impl [forall T with [Canonical T] [A T]] [Canonical [W T]]
    canonical = {fn |w : [W T] -> string| "a"})
(impl [forall T with [Canonical T] [B T]] [Canonical [W T]]
    canonical = {fn |w : [W T] -> string| "b"})
(define main = {fn |-> Unit| (debug (W inner = (W inner = 1)))})
```

The headers of both impls match, and each proves `[Canonical T]` one level down
before its second bound fails. So the time doubles with each level. It prints
the value as magic writes it (`#magic`), since neither impl holds.

### An impl that always meets a repeat

```
(struct [W T] |inner : T|)
(trait [P T])
(trait [Q T])
(impl [forall T with [Q [W T]]] [P [W T]])
(impl [forall T with [P [W T]]] [Q [W T]])
(impl [forall T with [Canonical T] [P [W T]]] [Canonical [W T]]
    canonical = {fn |w : [W T] -> string| "a"})
(impl [forall T with [Canonical T]] [Canonical [W T]]
    canonical = {fn |w : [W T] -> string| "b"})
(define main = {fn |-> Unit| (debug (W inner = (W inner = 1)))})
```

The goal `[P [W T]]` always repeats, so the third impl never holds. It proves
`[Canonical T]` first, and the last impl proves it again, so the time doubles
with each level. It prints `b`. With the last two impls in the other order it
is quick.

### Traits bounded by each other

```
(struct [W T] |inner : T|)
(trait [Go T] go : [T -> string])
(trait [T0 T])
(trait [T1 T])
(trait [T2 T])
(impl [forall T with [T1 [W T]]] [T0 [W T]])
(impl [forall T with [T2 [W T]]] [T0 [W T]])
(impl [forall T with [T0 [W T]]] [T1 [W T]])
(impl [forall T with [T2 [W T]]] [T1 [W T]])
(impl [forall T with [T0 [W T]]] [T2 [W T]])
(impl [forall T with [T1 [W T]]] [T2 [W T]])
(impl [forall T with [T0 [W T]]] [Go [W T]]
    go = {fn |w : [W T] -> string| "all"})
(impl [Go [W i32]] go = {fn |w : [W i32] -> string| "own"})
(define main = {fn |-> Unit| (print (go (W inner = 1)))})
```

This has three traits. With n of them, each has an impl for `[W T]` bounded by
each of the others. Lookup walks every path that visits no goal twice, so each
trait more makes it about n times as slow. It prints `own`. With the last impl
before the one above it, it is quick. Without the last impl the program is an
error, and reporting it takes about half as long.

### A deep type behind one bound

```
(struct [W T] |inner : T|)
(trait [A T] a : [T -> string])
(impl [A i32] a = {fn |x : i32 -> string| "a"})
(impl [forall T with [A T]] [A [W T]]
    a = {fn |w : [W T] -> string| (a w.inner)})
(define main = {fn |-> Unit| (print (a (W inner = (W inner = 1))))})
```

Each goal is compared with every goal on the stack (`#goal_stack`), part by
part, and each copy of `a` starts a lookup of its own. So twice the depth takes
about ten times as long. It prints `a`.

### Slow since later checks

These came with checks that were added after the times above, and were measured
on 2026-12-25 at 97eda92, in seconds of CPU time on a machine with other load.

| Case | Size | Debug | Release |
| --- | --- | --- | --- |
| A goal that may need an impl with an error | 12, 14, 16 levels | 1.1, 4.6, 18 | 0.15, 0.57, 2.3 |
| A chain of traits, each the supertrait of the next | 500, 1000, 2000 traits | 0.6, 2.2, 8.1 | 0.08, 0.25, 0.93 |
| Structs with an impl of the last of 6 such traits | 500, 1000, 2000 structs | 1.1, 2.9, 9.0 | 0.11, 0.24, 0.65 |
| Structs whose impls hide a missing one from each other | 150, 300, 600 structs | 0.8, 2.8, 9.9 | 0.07, 0.20, 0.65 |

- **A goal that may need an impl with an error.** That impl's header holds an
  expression, which is an error. Lookup goes on past it to find an impl that
  holds, so the time doubles with each level, as if the impl were not there:

  ```
  (struct [W T] |inner : T|)
  (trait [Tr T])
  (trait [A T])
  (impl [forall (N : usize)] [Tr [Array u8 (+ N 1)]])
  (impl [forall T with [Tr T]] [A T])
  (impl [forall T with [A T]] [A [W T]])
  (impl [forall T with [A T] [Tr T]] [A [W T]])
  (define need = {fn [forall T with [A T]] |x : T -> Unit| ()})
  (define main = {fn |-> Unit| (need (W inner = (W inner = (array 1_u8))))})
  ```
- **A chain of traits.** `Checker::methods` in `typeck/items.rs` brings all the
  supertraits of a trait into scope to read its methods, also if it has none.
- **Structs under a chain of traits**, where one generic impl for each trait
  gives it from the next, `(impl [forall T with [A2 T]] [A1 T])`. Each
  supertrait of each struct's impl is proved (`#supertraits_required`), and each
  goal looks through all impls of the program.
- **Structs whose impls hide a missing one.** This is a wrong program: two
  generic impls count on each other, so that a supertrait has no impl. `loops`
  in `typeck/supertraits.rs` compares every two of the errors.

## What a cache may keep

A goal that holds can be kept, with its outputs. A goal that fails can be kept
too, unless a repeat of a goal still being proved made it fail: that goal may
yet hold through another impl (`#goal_stack`, `#several_headers_match`). In
both cases:

- What is kept belongs to the bounds in scope, since a bound in scope proves
  goals too (`#bounds_prove_in_body`).
- A failed goal keeps why it failed, so the messages stay as they are.
- A goal that only an impl or a bound with an error may prove is a third answer,
  `Proof::Meant`. It is neither proved nor failed, and gets no report.
- In a copy, what a goal gives depends on the outputs that it has, also where
  they are known only in part (`Solver::copy`). So they are part of the key
  there, and `Found::fits` is kept with the answer.

Such a cache ends the doubling in the first three cases. In the third, the goal
`[P [W T]]` fails by a repeat of itself, and it is no longer being proved when
that failure is kept. It does not help the traits bounded by each other. There
nearly every failure comes from a repeat of a goal still being proved, so it
may not be kept.

A different search would help both: collect every goal that can be reached,
then mark those that hold until nothing changes. A goal holds if one impl has
all its bounds marked. It is not worked out how a bound's output, which can
decide what goal comes next (`#bounds_settle_outputs`), fits in.

## Decisions

Settled on 2026-12-22. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| What a cache may keep | A failed goal can be kept unless a repeat of a goal still being proved made it fail. `#goal_stack` says so. |

## Steps

- [ ] A cache for goals, as [above](#what-a-cache-may-keep), with tests on the
      first three cases at a depth that would not end without it.
- [ ] Goals on the stack are found without comparing each one, as by a hash,
      and the lookups that the copies of a method repeat use the cache.
- [ ] Traits bounded by each other, as the [open question](#open-questions)
      settles it.
- [ ] The [other slow cases](#slow-since-later-checks), as the [open
      question](#the-later-cases) settles them.
- [ ] Compare the output of every test project and example before and after,
      messages included, and measure the times above again.
- [ ] Delete this todo with its `docs/TODO.md` row and its row in the roadmap.

## Files

- `compiler/check/src/typeck/lookup.rs`
- Tests in `compiler/check/tests/`
- `compiler/README.md`, if a limit stays

## Open questions

### Traits that all bound each other

- [ ] Is this case made fast too? Options: (a) no: it is listed as a limit in
  `compiler/README.md`; (b) yes, with the other search in place of a cache; or
  (c) yes, with that search only for goals that a repeat of a goal still being
  proved made fail. Leaning: (a), since it takes nine or more traits, each
  bounded by all the others on the same type, and no known program has that.

### The later cases

- [ ] Are the [cases since later checks](#slow-since-later-checks) made fast
  here? A cache should cover the first one, where the time doubles. The others
  only grow with the square of the program, and need some hundreds of traits or
  structs. Leaning: measure them again once the cache is there, and leave out
  what no real program meets.

## Notes

- 2026-12-22, starting point: found while fixing the older bugs of the front
  end. That work let lookup try several impls. The first case and the last are
  older than it. The second came with `#several_headers_match`, and the third
  and fourth with the rule that a repeat fails only the impl that needs it.
  Before, the first repeat ended the lookup, so those were quick, but were
  refused or, with `debug`, wrote magic. The owner chose a todo of its own.
- 2026-12-22, which failures may be kept: a model of the rule was compared with
  an exact one on 40,000 random sets of impls. A cache that leaves out failures
  from a repeat of a goal still being proved was never wrong, and one that
  keeps every failure was wrong in 336 lookups.
- 2026-12-25, more slow cases: found while fixing the later bugs of the front
  end, whose todo is closed and deleted. A chain of 3000 defines was slow for a
  while too, and is not any more: 0.6 s in a debug build.
