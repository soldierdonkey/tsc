# compiler-older-bugs

Fix the bugs that the work on the prelude's gaps found in the compiler's
front end and in `tsym test`, but did not cause. The worst one accepts a
match that is not exhaustive (`#exhaustive_match`). All but the last are in
`compiler/check`, which the compiler keeps, so they would outlive the
evaluator.

- **Area:** `compiler`
- **Added:** 2026-12-21
- **Progress:** 10/11 (keep in sync with the row in [../TODO.md](../TODO.md))

## The bugs

Each was reproduced on 2026-12-21, at 79b4e90, but for the two on a generic fn
that calls itself, which were on 2026-12-22, at 17e7545. Each program is a
whole `src/main.tsc`. The first four matter most.

| Bug | What happens | Where |
| --- | --- | --- |
| [A list pattern that is no catch-all](#a-list-pattern-that-is-no-catch-all) | Fixed: a match that is not exhaustive compiled, then crashed the interpreter | `compiler/check/src/typeck/pat.rs`, `simplify` |
| [The text of a closure over a generic fn](#the-text-of-a-closure-over-a-generic-fn) | Fixed: the interpreter crashed | `compiler/check/src/mono.rs`, `compiler/eval/src/text.rs` |
| [Growth the depth limit misses](#growth-the-depth-limit-misses) | Fixed: compiling never ended | `compiler/check/src/growth.rs`, `compiler/check/src/mono.rs` |
| [Lookup stops at the first header](#lookup-stops-at-the-first-header) | Fixed: a valid impl was never found, and `debug` wrote magic without a word | `compiler/check/src/typeck/lookup.rs`, `find_in` |
| [Variants that can have no value](#variants-that-can-have-no-value) | Fixed: an exhaustive match was refused | `compiler/check/src/typeck/pat.rs` |
| [Lists of Never](#lists-of-never) | Fixed: `==` on a `[List Never]` was refused | `compiler/check/src/typeck/lookup.rs`, `compiler/check/src/ty.rs` |
| [Two unclear messages](#two-unclear-messages) | Fixed: one had no name in it, one gave advice that cannot work | `compiler/check/src/typeck/lookup.rs`, `compiler/check/src/typeck/call.rs`, `compiler/check/src/typeck/expr.rs` |
| [A generic fn that calls itself at other types](#a-generic-fn-that-calls-itself-at-other-types) | Fixed: the wrong copy ran, which crashed the interpreter or gave a wrong result | `compiler/check/src/typeck/expr.rs`, `fn_literal`; `compiler/check/src/mono.rs`; `compiler/eval/src/interp.rs` |
| [A generic fn that calls itself with its own output](#a-generic-fn-that-calls-itself-with-its-own-output) | Fixed: a valid call was refused | `compiler/check/src/typeck/call.rs`, `apart` |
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
(`#settled_by_arguments`).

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

### A generic fn that calls itself at other types

```
(define f = {fn go [forall A B] |a : A b : B n : u32 -> Unit|
    (if (== n 0_u32) (debug a) (go b a (- n 1_u32)))})
(define main = {fn |-> Unit| (f [u8] [string] 1 "x" 1_u32)})
```

Fixed. It stopped with "tsc interpreter bug: a value does not have the type its
text is made from". It prints "x" in quotes, as it did when the body called `f`
in place of `go`. Inside a generic fn, its own name is the generic fn, and each
call fills its type parameters (`#fn_name_per_call`,
`#type_parameters_per_call`). The compiler ran the copy it was in instead, so
`a` had the wrong type at the second call.

It did not always crash. This printed `3`, and prints `4` now:

```
(define f = {fn go [forall (N : usize) (M : usize)]
    |a : [Array u8 N] b : [Array u8 M] n : u32 -> Unit|
    (if (== n 0_u32) (debug (value_of [N])) (go b a (- n 1_u32)))})
(define main = {fn |-> Unit| (f (fill [3] 1_u8) (fill [4] 1_u8) 1_u32)})
```

A method that a bound picks was also the wrong one, without a word.

It also refused `(go [B] [A] b a (- n 1_u32))`, "go takes no type arguments",
though `#type_argument_order` allows it. A let-bound generic fn and a method had
both faults too.

The checker bound the name as a local that is not generic, so a call of it kept
no type arguments, and the interpreter gave it the running copy. Now the name is
generic, and each use of it is an instance of the define or the method, or a
copy of the let (`own_instance` and `fill_lets` in
`compiler/check/src/mono.rs`). The growth check reads the type arguments of such
a use, where it had to settle them again before.

### A generic fn that calls itself with its own output

```
(struct [W T] |inner : T|)
(trait [Open T Out] given T open : [T -> Out])
(impl [forall T] [Open [W T] T] open = {fn |w : [W T] -> T| w.inner})
(define g = {fn [forall T U with [Open T U]] |x : T n : i32 -> Unit|
    (if (== n 0) (debug x) (g (W inner = (open x)) (- n 1)))})
(define main = {fn |-> Unit| (g (W inner = 1_u8) 3)})
```

Fixed. It was refused, "nothing settles U; write g [W U] [U]". The argument
settles T as `[W U]`, with the caller's U, and the bound then settles the
callee's U (`#settled_by_arguments`, `#lookup_by_inputs`). It prints
`(main::W [u8] inner = 1)`, as it did with both type arguments written, or in a
call of another generic fn with the same signature.

The two U were one parameter to the compiler, since a call of a fn inside itself
did not rename the callee's parameters apart. So `settle_outputs` in
`compiler/check/src/typeck/lookup.rs` took the U in `[Open [W U] U]` for one
that was still open, and did not look the goal up. Now a callee whose parameters
are in scope at the call gets others of the same names first (`apart` in
`compiler/check/src/typeck/call.rs`), also when it is used as a value.

A trait's own body of a method had the same fault when it called that method,
since the method's parameters include the trait's, which are in scope there.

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
| An argument of type Never | It settles no type parameter, so T must be given in `(id (panic))` and `(list (panic))`, as the compiler does now. `#settled_by_arguments` says so. |
| Latent overlap when outputs keep two impls apart | Such impls never warn when the output is named in a bound of one of the two impls themselves: it names another output than the one its inputs give, or two of their bounds name different outputs for the same inputs. Further down a chain they do warn, and the chain may end at the output that differs (`#latent_overlap_warning`, `#latent_overlap_message`). |
| Latent overlap when only a repeat keeps two impls apart | Such impls do warn. The chain in the warning may end at a goal that repeats, and the warning says that this goal depends on itself (`#latent_overlap_message`). |
| The cost of a repeat that succeeds | `#open_structural_cycles` says that it only turns errors into valid programs, except that impls kept apart only by a repeat could overlap once such a repeat succeeds. `#goal_stack` no longer says that it would only accept more programs. |
| When a repeat that succeeds is settled | By the freeze: the row of `#open_structural_cycles` is under [milestone 10](../roadmap.md#10-spec-freeze-and-self-hosting) of the roadmap. |
| The type of a match with no arms | Never. `#arm_types` says so. |
| Bugs found during this todo | The two on a generic fn that calls itself are fixed here, in a step before the last. The others are in [compiler-front-end-bugs](compiler-front-end-bugs.md), crashes and wrong text first. |
| Slow lookups | They have a todo of their own, [compiler-slow-lookups](compiler-slow-lookups.md). |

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
- [x] A generic fn that calls itself, [at other
      types](#a-generic-fn-that-calls-itself-at-other-types) and [with its own
      output](#a-generic-fn-that-calls-itself-with-its-own-output).
- [ ] Once the [open question](#open-questions) is settled, delete this todo
      with its `docs/TODO.md` row and its row in the roadmap.

## Files

- `compiler/check/src/typeck/pat.rs`, `compiler/check/src/typeck/lookup.rs`,
  `compiler/check/src/typeck/call.rs`, `compiler/check/src/typeck/expr.rs`,
  `compiler/check/src/mono.rs`, `compiler/check/src/growth.rs`,
  `compiler/check/src/ty.rs`
- `compiler/eval/src/text.rs`, `compiler/eval/src/interp.rs`,
  `compiler/syntax/src/examples.rs`
- Tests in `compiler/check/tests/`, `compiler/eval/tests/` and
  `compiler/syntax/tests/`
- `compiler/README.md`
- `spec/doc-comments.tscd`, `spec/canonical-text.tscd`,
  `spec/generics.tscd`, `spec/value-parameters.tscd`, `spec/traits.tscd`,
  `spec/expressions.tscd`

## Open questions

It blocks only the last step, which deletes this file: settle it before then.

### Lt and Le further down a chain

`#latent_overlap_warning` says that Lt and Le never keep impls apart in a way
that warns, since no impl can make them hold, and `#bounds_separate_impls` says
the same. That is true of the bounds of the two impls themselves. Further down a
chain it is not, as it was not for outputs:

```
(impl [forall (N : usize) with [Lt 7 N]] [Fits [Dial N]] ...)
(impl [forall (N : usize) with [Fits [Dial N]]] [Label [Dial N]] ...)
(impl [Label [Dial 3]] ...)
```

Only `[Lt 7 3]` keeps the two Label impls apart, so they do not warn. But
`(impl [Fits [Dial 3]] ...)` may be added. It overlaps no other Fits impl, and
it makes the Label impls overlap.

- [ ] Do such impls warn? Options: (a) yes, as for outputs: only an Lt or Le in
  a bound of one of the two impls keeps them apart without a warning, and the
  chain in `#latent_overlap_message` may also end at an Lt or Le that does not
  hold; or (b) no, as the spec has it, and its reason is limited to direct
  bounds. Leaning: (a), since the same impl may be added as for outputs, and
  one rule then covers both. The lint is not built, so neither changes a
  program.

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
- 2026-12-22, an argument of type Never: considered T settled as Never, so
  `(id (panic))` is a Never, and nothing settled. The owner chose nothing: a
  call that always panics there is rarely meant, and the error is reported
  where the problem is.
- 2026-12-22, impls that only outputs keep apart: considered a warning, as for
  any other bound that fails, and none. The owner chose none: the warning is
  about an impl that may be added, and here none can be
  (`#one_impl_per_inputs`). That was limited to direct bounds later; see the
  note on outputs further down a chain. Where a missing impl keeps such a pair
  apart as well, Inferred: they do not warn either, since adding it would not
  make them overlap (mirrors the exception for Lt and Le in
  `#latent_overlap_warning`).
- 2026-12-22, impls that only a repeat keeps apart: considered no warning, and
  one whose chain ends at the repeat. The owner chose the second. The reason
  put forward was that one more impl for a goal on the cycle would make them
  overlap. That is so in some programs and not in others, and the spec states
  the rule without a reason. The two Label impls below are for `[Crate T]`,
  with the bound given, and for `[Crate u8]`; the others are for `[Crate T]`:
  - Label needs Ping, and Ping and Pong need each other. An added impl for
    `[Ping [Crate u8]]` makes Pong hold, and so the old Ping impl too. The two
    Ping impls overlap, so the added one is an error itself.
  - Label needs Loop, Loop needs Ping, and Ping and Pong need each other. An
    added impl for `[Loop [Crate u8]]` overlaps nothing, since the old Loop
    impl still fails by the repeat. It makes only the two Label impls overlap.
- 2026-12-22, where a missing impl could be written: Inferred: the warning says
  it only for a goal with no impl, not for one that repeats (mirrors
  `#latent_overlap_message`, "where that impl could be written").
- 2026-12-22, what a repeat that succeeds would change: considered leaving the
  spec as it is, and stating the cost. The owner chose to state it, so that
  whoever settles `#open_structural_cycles` knows it. For a trait with one
  input it cannot happen while `#bounds_must_not_grow` stands: such a cycle
  goes through an indirection, where the goal shrinks, and nothing may grow it
  back. It could if that rule is relaxed, which the entry considers.
- 2026-12-22, a match with no arms: the owner confirmed that its type is Never.
  It never produces a value, and Never fits every type.
- 2026-12-22, older bugs found on the way: considered steps of this todo, a
  todo of their own, and leaving them. The owner chose to fix here the two on
  a generic fn that calls itself, and to write the others into a new todo.
- 2026-12-22, slow lookups: considered a step of this todo, a todo of their
  own, and leaving them. The owner chose a todo of their own, since no program
  gives a wrong result. The times and programs are there.
- 2026-12-22, outputs further down a chain: considered never warning, and
  limiting that to the bounds of the two impls themselves. The owner chose the
  second: when an impl's bound needs another impl, and that one fails by an
  output, an impl may be added in between, and the two then overlap. Inferred:
  the message says which output the bound names and which one its inputs give,
  and not where an impl could be added (mirrors the note on where a missing
  impl could be written).
- 2026-12-22, when a repeat that succeeds is settled: considered milestone 10,
  and leaving it past 1.0, where a change that breaks a program needs a new
  edition. The owner chose milestone 10, by the roadmap's own rule. Two
  sentences that said it breaks nothing were corrected with it. Inferred: "so
  it can be done at any time" leaves `#open_structural_cycles` too, since it
  rested on one of them.
- 2026-12-22, a generic fn's own name: Inferred: it is the generic fn, so each
  use of it fills the type parameters, some or all of them or by names too
  (mirrors `#type_parameters_per_call`, `#omitted_type_arguments`,
  `#names_known_at_call`). `#fn_name_per_call` says so now, with an example.
- 2026-12-22, a fn with no forall list of its own, inside a generic fn or in a
  generic impl: Inferred: a call by its own name keeps the types around it, as
  before (mirrors `#forall_list`).
- 2026-12-22, a method's own name: Inferred: it is that impl's fn, or the
  trait's own body, and no impl is looked up (mirrors `#fn_name_binding`).
- 2026-12-22, the text of a generic fn's own name: Inferred: with type arguments
  it is written as the copy at them, and captured without them as the generic fn
  (mirrors `#function_text_form`, `#generic_fn_text`).
- 2026-12-22, a generic fn's own name used as a value with no type arguments,
  though its bounds would settle them: still refused, as for a let-bound generic
  fn, which is a bug in
  [compiler-front-end-bugs](compiler-front-end-bugs.md).
- 2026-12-22, calls of a let-bound generic fn with some type arguments, or with
  named arguments: Inferred: fixed in this step, in a commit of its own, since a
  fn's own name is called by the same code (mirrors `apply` for a define). They
  are ticked in [compiler-front-end-bugs](compiler-front-end-bugs.md).
- 2026-12-22, a method called in its trait's own body, at types that hold its
  output: Inferred: fixed with the bug of a generic fn that does so, as it has
  the same cause (mirrors `#auto_body_checked_once`).
