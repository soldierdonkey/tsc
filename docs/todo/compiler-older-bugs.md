# compiler-older-bugs

Fix the bugs that the work on the prelude's gaps found in the compiler's
front end and in `tsym test`, but did not cause. The worst one accepts a
match that is not exhaustive (`#exhaustive_match`). All but the last are in
`compiler/check`, which the compiler keeps, so they would outlive the
evaluator.

- **Area:** `compiler`
- **Added:** 2026-12-21
- **Progress:** 9/10 (keep in sync with the row in [../TODO.md](../TODO.md))

## The bugs

Each was reproduced on 2026-12-21, at 79b4e90. Each program is a whole
`src/main.tsc`. The first four matter most.

| Bug | What happens | Where |
| --- | --- | --- |
| [A list pattern that is no catch-all](#a-list-pattern-that-is-no-catch-all) | Fixed: a match that is not exhaustive compiled, then crashed the interpreter | `compiler/check/src/typeck/pat.rs`, `simplify` |
| [The text of a closure over a generic fn](#the-text-of-a-closure-over-a-generic-fn) | Fixed: the interpreter crashed | `compiler/check/src/mono.rs`, `compiler/eval/src/text.rs` |
| [Growth the depth limit misses](#growth-the-depth-limit-misses) | Fixed: compiling never ended | `compiler/check/src/growth.rs`, `compiler/check/src/mono.rs` |
| [Lookup stops at the first header](#lookup-stops-at-the-first-header) | Fixed: a valid impl was never found, and `debug` wrote magic without a word | `compiler/check/src/typeck/lookup.rs`, `find_in` |
| [Variants that can have no value](#variants-that-can-have-no-value) | Fixed: an exhaustive match was refused | `compiler/check/src/typeck/pat.rs` |
| [Lists of Never](#lists-of-never) | Fixed: `==` on a `[List Never]` was refused | `compiler/check/src/typeck/lookup.rs`, `compiler/check/src/ty.rs` |
| [Two unclear messages](#two-unclear-messages) | Fixed: one had no name in it, one gave advice that cannot work | `compiler/check/src/typeck/lookup.rs`, `compiler/check/src/typeck/call.rs`, `compiler/check/src/typeck/expr.rs` |
| [Outcomes on a line of their own](#outcomes-on-a-line-of-their-own) | Fixed: `tsym test` ignored them and said nothing | `compiler/syntax/src/examples.rs` |

### A list pattern that is no catch-all

```
(define f = {fn |l : [List i32] -> i32| (match l (list .. _ ..) => 1)})
(define main = {fn |-> Unit| (print (to_string (f (list [i32]))))})
```

Fixed. It compiled, then stopped with "tsc interpreter bug: no arm of a
match applies". The pattern needs one item, so the empty list has no arm,
and `#exhaustive_match` makes the match an error. `simplify` dropped the
wildcards between two `..`, and their number with them. Now it keeps them
in the prefix, so the least length counts. `(list)` together with
`(list .. _ ..)` is still exhaustive.

The same check also tried too few lengths of list. Arms that look at both
ends, such as `(list _ true ..)` and `(list .. false _)`, can meet at one
item in a short list and miss each other in a longer one, so it now tries
lists long enough for both ends.

### The text of a closure over a generic fn

```
(define main = {fn |-> Unit| (do
    (let id = {fn [forall T] |x : T -> T| x})
    (debug {fn |n : u8 -> u8| (id [u8] n)}))})
```

Fixed. It stopped with "tsc interpreter bug: a type parameter is left after
monomorphization". The closure captured `id`, whose type is generic, and
the text of a function writes its captures (`#capture_text`). The spec did
not say how a generic fn is written, and `#generic_fn_text` does now. The
program writes:

```
<fn main::main::fn.1 [u8 -> u8] |
    id = <fn main::main::fn.0 [[forall T] T -> T]>|>
```

### Growth the depth limit misses

```
(define g = {fn [forall (I : usize)] |-> Unit| (g [(+ I 1)])})
(define main = {fn |-> Unit| (g [1])})
```

Fixed. `#no_growing_recursion` makes it an error, but compiling never
ended: the limit on how deep types nest counted a value argument as 1,
however large. The same happened to a method, and to a type that doubles at
each call, as here, where it takes 2^40 parts to reach the limit of 40:

```
(trait [Grow A] grow : [[forall U] A U -> Unit])
(impl [Grow u8]
    grow = {fn [forall U] |a : u8 u : U -> Unit|
        (if false (grow a {fn |x : U -> U| x}) ())})
(define main = {fn |-> Unit| (grow 1_u8 2)})
```

Now it is the check the spec describes, the graph of `#recursive_groups`
built from calls, before any copy is made. So a generic fn that grows is an
error where it is written, also if nothing calls it. The limit of 40 is
gone, with the valid programs it refused. Growth that shows only in a copy,
as through a method that only a bound proves, is found by a limit on steps,
which `compiler/README.md` lists.

### Lookup stops at the first header

```
(struct Size |n : i32|)
(struct [W T] |inner : T|)
(impl [forall T with [Canonical T]] [Canonical [W T]]
    canonical = {fn |w : [W T] -> string| "generic"})
(impl [Canonical [W Size]]
    canonical = {fn |w : [W Size] -> string| "its own"})
(define main = {fn |-> Unit| (debug (W inner = (Size n = 1)))})
```

Fixed. `debug` should write the text of the second impl. It wrote magic, and
`canonical` in its place was an error, "Size has no Canonical impl". The two
impls do not overlap, since `Size` has no `Canonical` impl, so the bound of
the first cannot hold (`#no_overlap`). `find_in` took the first impl whose
header matches, and gave up when its bounds failed. Now it goes on to the
others (`#several_headers_match`). A goal that repeats fails only the impl
that needs it, too (`#goal_stack`).

### Variants that can have no value

```
(define f = {fn |r : [Result i32 Never] -> i32| (match r (Result.Ok value = x) => x)})
(define main = {fn |-> Unit| (print (to_string (f (Result.Ok [i32] [Never] value = 1))))})
```

Fixed. It was refused: "some [Result i32 Never] values have no arm". `Never`
has no value (`#never_has_no_value`), so no `Result.Error` can exist, and an
arm applies to every possible value (`#exhaustive_match`). What can have a
value is what `#uninhabited` says, and `#exhaustive_match` now refers to it.
The check leaves out each constructor with a field that can have no value, so
a `[List Never]` needs an arm for the empty list only, and a match on a `Never`
needs no arm.

Finding out whether a type has a value took a time that doubles with each type
that has two fields of the next one, and stopped 40 types deep. Now each type
is looked at once.

### Lists of Never

```
(define main = {fn |-> Unit| (print (to_string (== (list [Never]) (list [Never]))))})
```

Fixed. It was refused, "[List Never] has no PartialEq impl", though `Never`
implements PartialEq, and so a list of it does (`#equality`). `<` was refused
in the same way, and so was every other type that holds Never, such as
`[Option Never]`. The compiler matched a header with the function that matches a
parameter's type against an argument's. That one skipped Never at any depth,
since an argument of type Never fits everywhere (`#never_fits_anywhere`), so T
stayed open. The same skip had more effects:

- `debug` ignored the Canonical impl of a type that holds Never, and wrote
  magic without a word.
- An output that is Never was not settled ("nothing settles Out").
- An argument whose type holds Never settled nothing: `(count (list [Never]))`,
  where count takes a `[List T]`, was refused with "nothing settles T".

Now only an argument that is itself a Never settles nothing
([open](#a-type-parameter-that-only-a-never-could-settle)).

### Two unclear messages

Fixed: a method that grows was reported without its name, "error (type):
calls itself at ever bigger types", since an impl has none. The step on
growth the depth limit misses gave it one.

```
(define a = (map "ab" to_string [u8]))
(define b = (zip (list 1) (array 1) + [i32]))
```

Fixed. They said "nothing settles Out; write map ... [Out]", but no type
argument can help: the impl is missing. Every output that lookup did not find
had this message, whatever the reason. A bound that failed was passed over
when it should settle an output, and the open output then kept all the bounds
from being proved, which is where the reason is reported. Now a type parameter
that is open because a bound fails is told apart from one that a type argument
must give, and every bound whose inputs are known is proved
(`#bounds_proved_at_call`). So they say "no MapItems impl takes string and
[u8 -> string]" and "no Zip impl takes [List i32] and [Array i32 1] and
[i32 i32 -> i32]".

A let-bound generic fn given only some type arguments had the message too,
since its bounds never settled the rest:

```
(let id = {fn [forall T U with [Open T U]] |x : T -> U| (open x)})
(let a = id [u8])
```

It said "nothing settles U; write id [U]", which would fill T. With an `Open`
impl for u8 this is valid (`#unsettled_type_parameter`), and it compiles now.
Without one, the message names the missing impl.

### Outcomes on a line of their own

```
;: example main:
;:   (twice 2)
;:   ; returns: 5
```

Fixed. The example passed, whatever `twice` gives. By `#outcome_words`
only a trailing comment states an outcome, so `tsym test` followed the
spec. But the mistake is easy to make and hides a test that checks nothing:
three of the repo's own tests had it. So it is an error now
([Decisions](#decisions)), reported at the comment's line.

## Decisions

Settled on 2026-12-21 and 2026-12-22. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Outcomes on a line of their own | In a doc example, a comment on a line of its own that starts with an outcome word is an error, which says to put it at the end of the item's line. `#outcome_words` says so. The lines that continue a `prints:` stay as they are. |
| A repeated goal when another impl could hold | A goal that repeats fails only the impl that needs it, and the other impls whose headers match are still tried. It is an error only when none of them proves the goal. `#goal_stack` and `#several_headers_match` say so. A failed goal can be cached unless a repeat of a goal still being proved made it fail. |

## Steps

One commit or a few for each bug, with a test that fails before the fix.

- [x] Settle the open question on outcomes.
- [x] [A list pattern that is no catch-all](#a-list-pattern-that-is-no-catch-all).
- [x] [The text of a closure over a generic fn](#the-text-of-a-closure-over-a-generic-fn).
- [x] [Growth the depth limit misses](#growth-the-depth-limit-misses), and
      update the limit under Checks left for later in `compiler/README.md`.
- [x] [Lookup stops at the first header](#lookup-stops-at-the-first-header).
- [x] [Variants that can have no value](#variants-that-can-have-no-value)
      and [lists of Never](#lists-of-never).
- [x] [Two unclear messages](#two-unclear-messages).
- [x] [Outcomes on a line of their own](#outcomes-on-a-line-of-their-own),
      as [Decisions](#decisions) has it, with the spec.
- [x] A repeated goal fails only the impl that needs it, as
      [Decisions](#decisions) has it, with the spec.
- [ ] Delete this todo with its `docs/TODO.md` row and its row in the
      roadmap.

## Files

- `compiler/check/src/typeck/pat.rs`, `compiler/check/src/typeck/lookup.rs`,
  `compiler/check/src/typeck/call.rs`, `compiler/check/src/typeck/expr.rs`,
  `compiler/check/src/mono.rs`, `compiler/check/src/growth.rs`,
  `compiler/check/src/ty.rs`
- `compiler/eval/src/text.rs`, `compiler/syntax/src/examples.rs`
- Tests in `compiler/check/tests/`, `compiler/eval/tests/` and
  `compiler/syntax/tests/`
- `compiler/README.md`
- `spec/doc-comments.tscd`, `spec/canonical-text.tscd`,
  `spec/generics.tscd`, `spec/value-parameters.tscd`, `spec/traits.tscd`,
  `spec/expressions.tscd`

## Open questions

None of them blocks a step above.

### A generic fn that calls itself at other types

Inside a generic fn, its own name is the generic fn, and each call fills
its type parameters (`#fn_name_per_call`, `#type_parameters_per_call`). The
compiler runs the copy it is in instead, so here `a` has the wrong type at
the second call, and the interpreter stops:

```
(define f = {fn go [forall A B] |a : A b : B n : u32 -> Unit|
    (if (== n 0_u32) (debug a) (go b a (- n 1_u32)))})
(define main = {fn |-> Unit| (f [u8] [string] 1 "x" 1_u32)})
```

It also refuses `(go [B] [A] b a (- n 1_u32))`, "go takes no type
arguments", though `#type_argument_order` allows it. The spec is clear, so
only the place of the fix is open.

- [ ] Where is it fixed: (a) as a bug of this todo, with a step of its own
  before the last one; (b) in a todo of its own; or (c) not now? Leaning:
  (a), since the compiler keeps `compiler/check`, and compiled code would
  read a value of one type as another.

### Latent overlap when a bound fails by its output

Two impls that only a missing impl keeps apart warn, since adding it would
make them overlap (`#latent_overlap_warning`). A bound can also fail by its
output (`#several_headers_match`), and then no impl is missing:

```
(struct [W T] |inner : T|)
(trait [Open T Out] given T open : [T -> Out])
(trait [Both T Out] given T both : [T -> Out])
(impl [Open u8 string] ...)
(impl [forall T with [Open T i32]] [Both [W T] bool] ...)
(impl [Both [W u8] string] ...)
```

`[Open u8 i32]` keeps the last two apart. It has no type parameter, so by the
rule they warn with `latent_overlap`. But no impl can make it hold, since `u8`
has its one `Open` impl (`#one_impl_per_inputs`). In the same way, an impl
bounded by `[Open T i32]` and one bounded by `[Open T string]` never overlap,
whatever T is, yet they would warn with `latent_overlap_generic`. Nor does the
chain in the message end "at a goal with no impl at all"
(`#latent_overlap_message`). The lint is not built yet, so no program is
affected.

- [ ] Do two impls that outputs keep apart warn? Options: (a) never, as with
  Lt and Le (`#bounds_separate_impls`): when a bound names another output than
  the one its inputs give, or two bounds name different outputs for the same
  inputs; or (b) as for any other bound that fails, as the rule reads now. (a)
  adds these cases to the exception for Lt and Le in `#latent_overlap_warning`.
  (b) needs another end for the chain in `#latent_overlap_message`, and another
  reason than a missing impl: they overlap only if someone changes the output
  of an impl that exists. Leaning: (a), since the warning is about an impl that
  may be added, and here none can.

A repeated goal can keep two impls apart as well (`#goal_stack`). Then every
goal on the chain has an impl, so this chain does not end at a goal with no
impl either.

- [ ] What does the warning say of two impls that only a repeated goal keeps
  apart? Options: (a) the chain ends at the goal that repeats, and the message
  says so; or (b) such impls do not warn. Leaning: (a), since one more impl for
  a goal on the cycle would make them overlap.

### What a repeat that succeeds would change

`#open_structural_cycles` asks whether a repeated goal may succeed when the
cycle follows the structure of a type. It says that this "only turns errors
into valid programs", and `#goal_stack` that it "would only accept more
programs". But now an impl that needs a repeated goal is passed over, and
another one is used. If the repeat succeeded, both would hold and overlap
(`#no_overlap`), so a valid program would become an error. For a trait with one
input this cannot happen while `#bounds_must_not_grow` stands: such a cycle
goes through an indirection, where the goal shrinks, and nothing may grow it
back. It could if that rule is relaxed, which `#open_structural_cycles`
considers.

- [ ] Does the spec say so? Options: (a) no, both entries stay as they are; or
  (b) `#open_structural_cycles` adds that such a change could make impls overlap
  that only a repeat keeps apart. Leaning: (b), so that whoever settles that
  question knows the cost.

### Lookups that take too long

A lookup proves the same goal again each time it meets it. With two bounds
that lead to the same goals, or two impls of one trait that both fail on
their second bound, the time doubles with each level of the type: 16 levels
take 4 s and 7 s. The first is older than this todo, and the second is new
with `#several_headers_match`. A type 200 deep behind a bound takes 6 s, since
each goal is compared with every goal on the stack.

Since a repeated goal fails only the impl that needs it (`#goal_stack`), two
more kinds of valid program are slow. Before, the first repeat ended the lookup,
so these were quick, but were refused or, with `debug`, wrote magic. With the
impl that holds written first, both are still quick.

- The time doubles with each level of the type when one of two impls for it
  always meets a repeat, and both need the goal one level down:

  | Levels | 8 | 10 | 12 | 14 | 16 |
  | --- | --- | --- | --- | --- | --- |
  | Seconds | 0.1 | 0.2 | 0.7 | 2.8 | 10 |

- With n traits, each with an impl for `[C T]` bounded by each of the others,
  the time grows by a factor of about n with each trait, since lookup walks
  every path that visits no goal twice. When no other impl holds, the program
  is an error, and reporting it takes about half as long:

  | Traits | 6 | 7 | 8 | 9 | 10 |
  | --- | --- | --- | --- | --- | --- |
  | Seconds | 0.1 | 0.2 | 0.9 | 7 | over 60 |

All times here are of a debug build. A release build is about nine times as
fast: 1.1 s for 16 levels, 0.8 s for 9 traits and 8 s for 10. A cache as in the
[decision](#decisions) helps the first kind, not the second, where every
failure comes from a repeat of a goal still being proved. Collecting the goals
that can be reached, then marking those that hold until nothing changes, would
help both.

- [ ] Where is it made faster, as with a cache: (a) in a step of this todo,
  before the last one; (b) in a todo of its own; or (c) not now? Leaning: (b),
  since no program gives a wrong result, and it is about speed, not one of
  the bugs here. What a cache may keep is in the
  [decision](#decisions) on repeated goals.

### A type parameter that only a Never could settle

In `(id (panic))` and `(list (panic))`, the only argument that could settle T
is a Never. It fits every type (`#never_fits_anywhere`), and
`#settled_by_arguments` does not say whether it settles one. The compiler says
"nothing settles T; write id [T]".

- [ ] Does an argument of type Never settle a type parameter that nothing else
  settles? Options: (a) no, so T must be given, as now, and the spec says that
  such an argument settles nothing; or (b) yes, T is Never then, so
  `(id (panic))` is a Never. Leaning: (a), since a call that always panics
  there is rarely meant, and going to (b) later refuses no program that
  compiles.

## Notes

- 2026-12-21, starting point: found by the reviews of the todo that closed
  milestone 1, each older than that work. The first one was also offered as
  a session of its own, so check whether it is fixed already.
- 2026-12-21, outcomes on a line of their own: considered an error, a
  warning, an outcome of the item above, and nothing, as before. Chose the
  error: such a comment is almost always a mistake, and it makes a test
  pass that checks nothing.
- 2026-12-21, `name : T` on a line of its own: Inferred: it stays an
  ordinary comment, since one such as `; note : see below` looks like it.
  Only the six words that end in `:` are reported.
- 2026-12-22, outcomes after several semicolons: `;; returns: 5` was still
  ignored, on a line of its own and at the end of one; now it is read as
  `; returns: 5` is (`#comment_levels`).
- 2026-12-22, a list pattern that is no catch-all: the check also tried too
  few lengths, so it accepted a match whose arms look at both ends of a
  list. Inferred: fixed in the same step, since it is the same crash from
  the same check (mirrors `#exhaustive_match`).
- 2026-12-22, patterns other than `_` between two `..`: Inferred: such an
  arm still covers nothing, so a match such as `(list)`,
  `(list .. true ..)`, `(list .. false ..)` is refused though exhaustive.
  It is a limit in `compiler/README.md` (mirrors the interval limit there).
- 2026-12-22, the time to check a match: with the longer lists, a match on
  nested lists could take seconds, even with a last `_` arm. The check now
  stops as soon as an arm left matches everything. It gives the same answer
  as before.
- 2026-12-22, copies of generic lets: a program with a generic let inside
  another, a long chain of them, or one in the default of a field or
  parameter stopped with "a generic fn has no instance for this use".
  Inferred: fixed in the step on the text of a closure over a generic fn,
  as a commit of its own, since the text of a closure in such a let needs
  it (mirrors `#monomorphization`). A generic fn that grows through nested
  generic lets, which is an error (`#no_growing_recursion`), could run
  before. Now it is reported if one type nests deeper at each call. If a
  value argument grows, or it calls itself at two bigger types, compiling
  does not end, as without the lets. The step on growth the depth limit
  misses fixes that, and tests both through nested generic lets.
- 2026-12-22, the group of a captured generic fn: Inferred: none for its own
  forall list, since a group is for a generic it was made in, and its type
  arguments belong to its calls (mirrors `#function_text_form`,
  `#type_parameters_per_call`).
- 2026-12-22, the type of a captured generic fn: Inferred: it keeps the
  names its author gave its type parameters, and a value parameter its kind
  (mirrors `#generic_function_type`, `#value_parameter_syntax`). Error
  messages write such a type the same way.
- 2026-12-22, a generic let with a type annotation: Inferred: the
  annotation is checked, but the let keeps the type of its fn literal, so
  the names are the literal's there too, in text and in messages (mirrors
  `#generic_fn_text`, `#text_describes_value`).
- 2026-12-22, a trait in such a type's bounds: Inferred: a program's trait
  has its full path, and a prelude trait none (mirrors `#full_paths`).
- 2026-12-22, a generic fn's own name, captured by a fn inside it: Inferred:
  it is written as the generic fn, not as the copy that runs (mirrors
  `#fn_name_per_call`).
- 2026-12-22, operands in a value argument: they were written in the order
  their parameters are declared in. Inferred: now in alphabetical order, as
  `#normal_form` says, in text and in messages.
- 2026-12-22, what a method call calls, for growth: considered the method,
  with the trait's parameters, and the impl's entry that lookup finds, with
  the impl's. Inferred: the entry (mirrors `#method_dependencies`), since
  the other way refuses the impls of Twig and Grove, which
  `#repeat_error_site` gives as valid.
- 2026-12-22, growth that shows only in a copy: considered an edge to every
  impl of the trait, and an error when the copies are made. Inferred: the
  error (mirrors `#sum_overflow`, `#method_dependencies`), since the edges
  would refuse functions that never grow. No check can decide in general
  whether such a program needs finitely many copies, so it is a limit: 64
  steps, or 4096 parts. The numbers are the compiler's, not the language's
  (mirrors the interval limit in `compiler/README.md`).
- 2026-12-22, field defaults and canonical text: Inferred: they count as
  calls for growth (mirrors `#generic_constructors`,
  `#text_dependencies`).
- 2026-12-22, a generic let that grows and is never used: Inferred: an
  error, as a generic define is (mirrors `#no_growing_recursion`, "A call in
  a branch that never runs still counts").
- 2026-12-22, growth through a fn's own name: Inferred: an error already,
  though the compiler does not make those copies yet (mirrors
  `#fn_name_per_call`).
- 2026-12-22, the report of growth: Inferred: once for each group of generic
  fns, at the first call that grows, saying what the parameter becomes
  (mirrors `Dependencies::check` in `compiler/check/src/deps.rs`, and the
  examples of `#recursive_groups`). Growth that shows only in a copy is
  reported without the last part, at the call that made the types bigger.
- 2026-12-22, several impls whose headers match: Inferred: an impl whose
  bounds fail is passed over (mirrors `#no_overlap`,
  `#bounds_separate_impls`). In a generic body, a bound that is not proved for
  its abstract type parameters counts as failed (mirrors
  `#bounds_permit_calls`). A repeated goal ended the whole lookup until its
  question was settled; see the note on a repeated goal.
- 2026-12-22, a bound that names an output: lookup took an impl though its
  bound named another output than the one found, as `[Open T i32]` does where
  T opens to a string, and the program crashed. Inferred: such a bound does
  not hold, so the impl is passed over, and it is an error when none is left
  (mirrors `#lookup_by_inputs`, `#no_overlap`). The same goes for two bounds
  that give one parameter different outputs. Never is a type like any other
  here (mirrors `#lookup_by_inputs`, "must be the same type").
- 2026-12-22, a goal that no impl proves: Inferred: the message is about the
  first impl whose header matches, as before (mirrors
  `#latent_overlap_message`, which follows a failing bound down).
- 2026-12-22, impls that overlap: Inferred: lookup takes the first whose
  bounds hold, with no report, since the overlap check is what refuses them
  (mirrors Checks left for later in `compiler/README.md`).
- 2026-12-22, a cache for lookups: Inferred: none in this step (mirrors
  `#goal_stack`, which says that a failed goal can be cached, not that it
  is).
- 2026-12-22, a variant that can have no value: Inferred: it needs no arm, by
  the rules of `#uninhabited`, with type parameters taken to have values
  (mirrors `#exhaustive_match`, "every possible value").
- 2026-12-22, an arm for such a variant: Inferred: still allowed, with no
  report (mirrors `#open_unreachable_arm`).
- 2026-12-22, a match with no arms: Inferred: accepted on a type with no value,
  and its own type is Never (mirrors `#never_has_no_value`, and "X... means
  zero or more" in `#grammar_notation`). The spec has it as an example, which
  does not say its type.
- 2026-12-22, an array whose length is an expression, such as
  `[Array Never (+ N 1)]`: Inferred: taken to have a value, as one of length N
  is (mirrors `#uninhabited`, "An N that is a value parameter").
- 2026-12-22, how far the check looks for a value: Inferred: through 4096 parts
  of types, and past them the type is taken to have one (mirrors `MAX_PARTS`
  in `compiler/check/src/mono.rs`). Only a type that breaks
  `#recursive_groups`, or a very large one, gets there.
- 2026-12-22, Never in a type: Inferred: it is a type like any other in a
  header, in an output and inside an argument's type. Only an argument that is
  itself a Never settles nothing (mirrors `#lookup_by_inputs`,
  `#never_fits_anywhere`). So two arguments that settle T as Never and as i32
  are a conflict (`#type_argument_conflicts`).
- 2026-12-22, a program that now fails: an impl for `[List Never]` now overlaps
  one for `[List T]`, and lookup takes the first (`#no_overlap`). A program with
  an impl of its own for `[Crate Never]`, beside generic ones whose goal
  repeats, failed too, until the step on repeated goals. It compiles again
  (`#goal_stack`).
- 2026-12-22, arguments whose type holds Never: Inferred: fixed in the step on
  lists of Never, as a commit of its own, since `(count (list [Never]))` is a
  list of Never refused for the same reason (mirrors `#settled_by_arguments`).
- 2026-12-22, an output left open by a bound that fails: Inferred: the report
  is why the bound fails, and a type argument is asked for only where one can
  help (mirrors the examples of `#string_bytes` and `#zip`, and
  `#bounds_proved_at_call`).
- 2026-12-22, a call with such an output and a type parameter that is
  missing: Inferred: one report for each, since every bound whose inputs are
  known is proved (mirrors `apply` in `compiler/check/src/typeck/call.rs`,
  which reports each bound that fails). A generic function used as a value is
  reported for the bound only, since it can be no value then (mirrors
  `settled` in `compiler/check/src/typeck/expr.rs`).
- 2026-12-22, an output that nothing gives, in a message: Inferred: written
  `_`, and one that is given or known as it is (mirrors `#lookup_by_inputs`,
  "[Mix Circle Square _]").
- 2026-12-22, the type arguments that a message says to write: Inferred: they
  end at the last one that is missing, since bounds settle the ones after it
  (mirrors the example of `#fill`, and `#omitted_type_arguments`).
- 2026-12-22, a value argument that a bound settles and that cannot be one
  expression: the bounds of such a call were not proved, so one that failed
  showed only where a copy was made, or not at all. Inferred: they are proved
  (mirrors `#bounds_proved_at_call`). That the value itself is an error
  (`#nested_expressions_flatten`) is still not checked there.
- 2026-12-22, an output that a failing bound leaves open: it becomes an error
  type, which keeps later uses quiet, so it always has a report. The bounds of
  a call were skipped when an argument's type held a value argument that
  cannot be one expression, and with a field, a pattern's binding or a function
  used as a value nothing else was reported, so the program ran. Inferred: they
  are proved when such an output is open, and an output that no bound reports
  is asked for (mirrors `#unsettled_type_parameter`). A call whose result cannot
  be one expression has an error type, so its uses are not reported again
  (mirrors a call whose arguments do not bind, in
  `compiler/check/src/typeck/call.rs`).
- 2026-12-22, a let-bound generic fn given some type arguments: Inferred: its
  bounds settle the outputs they can, as for a define's fn (mirrors
  `func_value` in `compiler/check/src/typeck/expr.rs`,
  `#unsettled_type_parameter`). It is in the same step, since the message for a
  missing impl was the same wrong one, and no output can be looked up without
  settling it.
- 2026-12-22, a repeated goal: the owner chose that it fails only the impl
  that needs it. `#goal_stack` says that an impl that vouches for itself
  never holds, and an impl that does not hold is passed over
  (`#several_headers_match`), so the order of the impls no longer decides. It
  only accepts more programs: before, `(ping (Crate item = (Size n = 1)))`
  was refused or printed "its own", depending on that order, and `debug`
  wrote magic without a word.
- 2026-12-22, a repeated goal that no other impl proves: Inferred: the report
  stays that of the first impl whose header matches, be it a repeat or not
  (mirrors the note on a goal that no impl proves). `debug` on a type whose
  Canonical goal repeats still writes magic (mirrors `#magic`, "A type with no
  Canonical impl").
- 2026-12-22, a repeated goal and overlap: Inferred: the overlap check, when it
  is built, proves the bounds of each impl as goals of their own, with an empty
  stack (mirrors `#bound_overlap_judgment`, "it is the same lookup a call in
  that module would run"). So an impl whose bound holds only through the other
  impl overlaps it. Before, that depended on the order of the impls.
- 2026-12-22: the owner confirmed the rules and reasons added to
  `#generic_fn_text`, `#no_growing_recursion`, `#several_headers_match` and
  `#exhaustive_match`.
