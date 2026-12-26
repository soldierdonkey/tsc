# compiler-front-end-bugs

Fix the bugs that the work on the older bugs of the compiler's front end
found, but did not cause. The worst ones crash valid programs, or give two
different functions one text (`#function_text_form`). Nearly all are in
`compiler/check`, which the compiler keeps, so they would outlive the evaluator.

- **Area:** `compiler`
- **Added:** 2026-12-22
- **Progress:** 38/39 (keep in sync with the row in [../TODO.md](../TODO.md))

## The bugs in order

Each was reproduced on 2026-12-22, at 17e7545 or, for those found on the way, at
2e61127. Each program is a whole
`src/main.tsc`. First come crashes and wrong text, then invalid programs that
are accepted, then valid programs that are refused, then messages, then what
only the spec has to say.

| Bug | What happens | Where in `compiler/check/src` |
| --- | --- | --- |
| [A generic fn literal called where it is written](#a-generic-fn-literal-called-where-it-is-written) | Fixed: the interpreter crashed | `typeck/call.rs`, `value_target`; `mono.rs` |
| [A field default that builds its own type](#a-field-default-that-builds-its-own-type) | Fixed: the compiler's stack overflowed | `mono.rs`, the constructor's defaults in `expr`; `compiler/eval/src/interp.rs`, `construct` |
| [The text of a fn in a generic type's default](#the-text-of-a-fn-in-a-generic-types-default) | Fixed: two different functions had one text | `typeck/items.rs`, the field defaults |
| [The text of a fn whose type holds a generic one](#the-text-of-a-fn-whose-type-holds-a-generic-one) | Fixed: one function had two texts | `compiler/eval/src/text.rs`, `func`; `mono.rs` |
| [A generic fn literal used as a value](#a-generic-fn-literal-used-as-a-value) | Fixed: it was accepted, and could crash the interpreter | `typeck/expr.rs`, `expr` and `settled` |
| [A generic fn whose value is dropped](#a-generic-fn-whose-value-is-dropped) | Fixed: it was accepted, or the message was wrong | `typeck/expr.rs`, `expr` and `settled` |
| [Annotations that differ in kind](#annotations-that-differ-in-kind) | Fixed: it was accepted | `ty.rs`, `same` |
| [Nested value arguments from an impl's output](#nested-value-arguments-from-an-impls-output) | Fixed: it was accepted | `typeck/lookup.rs`, `by_impl`; `typeck/call.rs`, `apply` |
| [Nested value arguments with no call](#nested-value-arguments-with-no-call) | Fixed: it was accepted, and bounds were not proved | `typeck/call.rs`, `flat`, and what calls it |
| [Expressions in a bound](#expressions-in-a-bound) | Fixed: it was accepted | `typeck/mod.rs`, `no_expression`, and what calls it |
| [An expression in an impl's input](#an-expression-in-an-impls-input) | Fixed: it was accepted | `typeck/items.rs`, `impl_info`; `typeck/lookup.rs`, `by_impl` |
| [An alias nested in itself](#an-alias-nested-in-itself) | Fixed: it was accepted | `ty.rs`, `same_in` and `fill_errors` |
| [A value that does not fit its kind](#a-value-that-does-not-fit-its-kind) | Fixed: it was accepted | `ty.rs`, `Val::fault`; `typeck/call.rs`, `flat`; `typeck/items.rs`, `expand_alias` |
| [A subtraction that no bound proves safe](#a-subtraction-that-no-bound-proves-safe) | Fixed: it was accepted, and could crash the interpreter | `typeck/mod.rs`, `written`; `typeck/lookup.rs`, `Facts` |
| [A name after given that is no parameter](#a-name-after-given-that-is-no-parameter) | Fixed: the compiler crashed on an invalid program | `typeck/items.rs`, `trait_inputs`; `typeck/lookup.rs`, `find_in` |
| [The supertraits of an impl](#the-supertraits-of-an-impl) | Fixed: it was accepted, and could crash the interpreter | `typeck/supertraits.rs`, `check_supertraits`; `typeck/lookup.rs`, `prove_supertrait` |
| [Some type arguments for a let-bound generic fn](#some-type-arguments-for-a-let-bound-generic-fn) | Fixed: a valid call was refused | `typeck/call.rs`, `callee_target` |
| [Named arguments for a let-bound generic fn](#named-arguments-for-a-let-bound-generic-fn) | Fixed: a valid call was refused | `typeck/call.rs`, `callee_target` |
| [A let-bound generic fn that its bounds settle](#a-let-bound-generic-fn-that-its-bounds-settle) | Fixed: a valid use was refused | `typeck/expr.rs`, `settled` |
| [Literal offsets on the left of a subtraction](#literal-offsets-on-the-left-of-a-subtraction) | Fixed: a valid program was refused | `ty.rs`, `norm_op` |
| [When two lists of bounds are the same](#when-two-lists-of-bounds-are-the-same) | Fixed: a valid program was refused | `ty.rs`, `same` and `fill_errors` |
| [An expression is at most itself](#an-expression-is-at-most-itself) | Fixed: a valid program was refused, as the spec had it | `typeck/lookup.rs`, `Facts` |
| [An alias that does not reach itself](#an-alias-that-does-not-reach-itself) | Fixed: a valid program was refused | `typeck/items.rs`, `trait_heads` |
| [Advice that drops type arguments](#advice-that-drops-type-arguments) | Fixed: the message gave advice that could not work | `typeck/call.rs`, `unsettled_message`; `typeck/expr.rs`, `settled` |
| [Bounds that another bound implies](#bounds-that-another-bound-implies) | Fixed: a valid program was refused | `ty.rs`, the comparison of bounds; `typeck/lookup.rs`, `settle_outputs` |
| [Every supertrait of an impl](#every-supertrait-of-an-impl) | Fixed: it was accepted, and could crash the interpreter | `typeck/supertraits.rs`, `check_supertraits` |
| [Supertraits that are not bare, or go in a cycle](#supertraits-that-are-not-bare-or-go-in-a-cycle) | Fixed: it was accepted, and might never finish compiling | `typeck/items.rs`, `bare_supertrait`; `typeck/supertraits.rs`, `cut_cycles` |
| [A main that is no fn literal](#a-main-that-is-no-fn-literal) | Fixed: a valid program crashed the interpreter, and an invalid one was accepted, or crashed it too | `typeck/mod.rs`, `check_define`; `compiler/eval/src/interp.rs`, `run_main` |
| [Lt or Le outside a bound](#lt-or-le-outside-a-bound) | Fixed: it was accepted, and could crash the interpreter. So was a special form, list or array that is copied or matched | `typeck/expr.rs`, `name_expr` |
| [Brackets around a type that takes no arguments](#brackets-around-a-type-that-takes-no-arguments) | Fixed: it was accepted, and the spec allowed it | `compiler/syntax/src/parser.rs`, `bracket_type`; `typeck/mod.rs`, `lower_ty_opt` |
| [As given, when nobody gave it](#as-given-when-nobody-gave-it) | Fixed: the message was wrong | `typeck/lookup.rs`, `output_source`; `typeck/call.rs`, `apply` and `list_call` |
| [A second report for an open value parameter](#a-second-report-for-an-open-value-parameter) | Fixed: one mistake had two reports, also in other calls | `ty.rs`, `GArg::subst`; `typeck/call.rs`, `apply`; `typeck/lookup.rs`, `prove_open` |
| [A second report for a branch, a bracket or a signature](#a-second-report-for-a-branch-a-bracket-or-a-signature) | Fixed: one mistake had two or three reports | `typeck/expr.rs`, `fitting`; `typeck/mod.rs`, `take_back_bracket`, `check_bracket`, `fn_sig` and `declare_param` |
| [A bare variant whose type argument is missing](#a-bare-variant-whose-type-argument-is-missing) | Fixed: the category and the message were wrong | `typeck/mod.rs`, `name_calls`, `without_ctors` and `report_calls`; `typeck/call.rs`, `apply` and `list_call`; `typeck/pat.rs`, `compare_pat` |
| [A supertrait that names no parameter](#a-supertrait-that-names-no-parameter) | Fixed: it was accepted, and no rule allowed it | `typeck/mod.rs`, `names_one`; `typeck/items.rs`, `bare_supertrait` |
| [A local or a type parameter named Lt or Le](#a-local-or-a-type-parameter-named-lt-or-le) | Fixed: it was accepted, and hid the bound | `resolve.rs`, `bind` and `bound` |
| [Other brackets that add nothing in a type](#other-brackets-that-add-nothing-in-a-type) | Fixed: they were accepted, and no rule allowed them | `compiler/syntax/src/parser.rs`, `bracket_type`; `typeck/mod.rs`, `no_brackets`, `lower_ty_opt` and `lower_val` |
| [Errors in a project with no examples](#errors-in-a-project-with-no-examples) | Fixed: `tsym test` did not report them, nor those that passing examples hide | `examples.rs`, `check_project`; `compiler/eval/src/examples.rs`, `TestReport` |
| [Parameters that a call gives nothing](#parameters-that-a-call-gives-nothing) | Right, and the spec says so now | none |
| [Type arguments for a parameter of a generic type](#type-arguments-for-a-parameter-of-a-generic-type) | Right, and the spec says so now | none |
| [The names in a type argument](#the-names-in-a-type-argument) | A temporary choice, and an open question of the spec now | none |
| [An entry that needs an expression in a bound](#an-entry-that-needs-an-expression-in-a-bound) | Refused by the rule, and an open question of the spec now | none |
| [Advice that only an uncalled variant suggests](#advice-that-only-an-uncalled-variant-suggests) | Fixed: it named a type that most likely nobody meant | `typeck/mod.rs`, `without_ctors` and `name_call`; `typeck/call.rs`, `apply` and `list_call` |
| [A prefix with a prelude name](#a-prefix-with-a-prelude-name) | Fixed: it was accepted | `resolve.rs`, `bind_prefixes` and `taken_everywhere` |
| [The order of an impl's reports](#the-order-of-an-impls-reports) | Fixed: it was random, and so was the define that some reports name | `typeck/items.rs`, `check_impl_entries` |

### A generic fn literal called where it is written

```
(define main = {fn |-> Unit|
    ({fn [forall T] |x : T -> Unit| (debug x)} 1_u8)})
```

Fixed. It stopped with "tsc interpreter bug: a value does not have the type its
text is made from". With `(debug (list [T]))` as the body, it was "a type
parameter is left after monomorphization". It prints `1`. The call is valid: its
argument settles T (`#type_parameters_per_call`, `#settled_by_arguments`). The
callee's names are not known, so it binds by position and leaves out no default
(`#names_known_at_call`).

The checker gave such a callee no type arguments, so the one body ran with T not
filled in. It only worked when nothing in the body depended on T. Now
`value_target` makes the literal what a let's is, and the call holds its type
arguments. Monomorphization makes the copies of both in one way, for the call
and for the fn's own name (`#fn_name_per_call`). The growth graph has the call
too, without which the copies of some programs would have no end.

### A field default that builds its own type

```
(struct Node |n : u8 = 1 make : [-> Node] = {fn |-> Node| (Node n = 2)}|)
(define main = {fn |-> Unit| (do
    (let m = (Node))
    (print (to_string m.n)))})
```

Fixed. It ended with "fatal runtime error: stack overflow, aborting", before the
program ran. It prints `1`. `(Node)` leaves `make` out, so it takes its default
(`#field_defaults`), which is a function that nothing calls. Two structs whose
defaults build each other did the same.

A default can also build its own type each time:

```
(struct S |x : [Option [Box S]] = (Option.Some (box (S)))|)
(define main = {fn |-> Unit| (if false (do (S) ()) ())})
```

This failed in the same way, and prints nothing.

There were two faults. The first was in `mono.rs`, which wrote each default out
again at every constructor call that left it out, and the calls inside the
default too, without end. Now a default is a fn that takes the fields before it.
It is made once for each set of its type's arguments, as the instances of a
generic fn are, and the call refers to it. Each copy has a node of its own in
the dependency graph, so a cycle through a method that a default calls now names
the struct: "cycle D -> S -> grow -> D".

The second was in the evaluator. It ran a default as a part of the code around
it, and only a call checks the stack. So if `(S)` ran above, the interpreter
would have aborted too, once the first fault was fixed. It should panic with
kind `stack_overflow`, at the constructor call that ran out
(`#resource_panics`). Now `construct` runs each default as a call.

### The text of a fn in a generic type's default

```
(struct [S T] |v : T @ f : [-> i32] = {fn |-> i32| (do (debug (list [T])) 1)}|)
(define main = {fn |-> Unit| (do
    (let a = (S 1_u8))
    (let b = (S true))
    (debug a.f)
    (debug b.f)
    (print (to_string (+ (a.f) (b.f)))))})
```

Fixed. It printed `<fn main::S::f::=fn.0 [-> i32]>` twice, then `(list [u8])`,
`(list [bool])` and `2`. The two functions do different things, so they need
different texts, but `(assert_eq a.f b.f)` passed. `#function_text_form` asks
for a group of type arguments for each generic on the path that the function
was made in, so that two functions have the same text only when they run the
same code. Now the texts are `<fn main::S::f::=fn.0 [u8] [-> i32]>` and
`<fn main::S::f::=fn.0 [bool] [-> i32]>`. A closure inside such a default
lacked the group too, and so did a generic fn that one captures.

`typeck/items.rs` checked the defaults with the struct's name on the path
(`#default_fn_path`), but did not add its parameters to `cx.generics`, from
which `fn_literal` takes the groups. Now it adds them. They are then in scope
for messages too, so a missing bound in a default is reported as in a fn: an
output that was written is shown, not `_`.

### The text of a fn whose type holds a generic one

```
(define show_it = {fn |f : [[[forall A] A -> A] -> u8] -> Unit| (debug f)})
(define main = {fn |-> Unit| (do
    (let f = {fn |g : [[forall U] U -> U] -> u8| 1_u8})
    (debug f)
    (show_it f))})
```

Fixed. It printed two texts for one function:

```
<fn main::main::fn.0 [[[forall U] U -> U] -> u8]>
<fn main::main::fn.0 [[[forall A] A -> A] -> u8]>
```

The text describes the value, not the name it was reached through: "one
function, one text" (`#text_describes_value`). So both now have the U of the
literal, as a generic fn's text has the names its author gave
(`#generic_fn_text`).

The text was made from the type that the place gives the value, and two function
types that differ only in the names of their type parameters count as the same.
So it was wrong wherever a function met a type that was written again, not only
at a parameter:

- the annotation of a let or a define, also on a copy of a generic fn;
- the output of a fn, a field, and the item type of a list;
- a trait's method, which had the names of the trait outside the impl, and those
  of the impl by the fn's own name inside it;
- a constructor, an accessor, a built-in and an intrinsic method that was passed
  on, which have no literal: their text had the names of the parameter, in place
  of those of their declaration.

Now the text has the function's own type: that of its fn literal, or that of its
declaration, with the type arguments filled in. A value still holds no type.
`Program::type_of` in `mono.rs` works it out from what the value refers to.

What a type argument holds is not settled by this: see [the names in a type
argument](#the-names-in-a-type-argument).

### A generic fn literal used as a value

```
(define h = {fn |g : [[forall T] T -> T] -> u8| (g 1_u8)})
(define main = {fn |-> Unit|
    (print (to_string (h {fn [forall U] |x : U -> U| (do (debug x) x)})))})
```

Fixed. It was accepted, then stopped with "tsc interpreter bug: a value does not
have the type its text is made from". It is an error: a generic function used as
a value needs every type argument (`#unsettled_type_parameter`). A literal can
be given none, since type arguments follow only a name (`#dot_left_side`), so it
must be bound first, and the message says so. Whether a function may be passed
without them is `#open_generic_function_values`.

A literal whose bounds settle every type parameter needs no type argument, so it
is a value as it stands. It gets its copy as a literal called where it is
written does. One whose bound has no impl has the error that a define's fn has.

A literal as an item of a list, as a field's value or as a fn's result was
accepted too. So was one that a do, an if or a match in the callee's place
gives, which crashed:
`({do {fn [forall T] |x : T -> Unit| (debug x)}} 1_u8)`.

A field's default was not checked at all, not even for a name. With
`(define id = {fn [forall U] |x : U -> U| x})`,
`(struct S |f : [[forall T] T -> T] = id|)` was accepted, and so was `(S)`.

Only some places that take a value called `settled`, and it left out every fn
literal. Now `expr` in `typeck/expr.rs` calls it for every expression. The two
places that take a generic function as it is, a callee and a let's own fn
literal, call `open_expr` instead.

### A generic fn whose value is dropped

```
(define id = {fn [forall T] |x : T -> T| x})
(define main = {fn |-> Unit| (do
    id
    (print "hi"))})
```

Fixed. It printed `hi`. The item `id` is a generic function used as a value, so
it needs its type argument (`#unsettled_type_parameter`), and it is an error,
"nothing settles T; write id [T]". With `+` in its place there was an error, but
the wrong one: "no impl runs + here".

It had the same cause: `do_expr` called `settled` for no item.

### Annotations that differ in kind

```
(define main = {fn |-> Unit| (do
    (let f : [[forall (N : usize)] u8 -> u8] = {fn [forall T] |x : u8 -> u8| x})
    (print (to_string (f [bool] 1))))})
```

Fixed. It printed `1`. It is an error at the let: the annotation has a value
parameter where the fn has a type parameter, and a parameter's kind is part of
the type (`#generic_function_type`, `#value_parameter_syntax`). An annotation
`[[forall (B : bool)] u8 -> u8]` for a `{fn [forall (N : usize)] ...}` was
accepted too. A use written as the annotation has it, `(f [3] 1)`, was an error,
"T expects a type, found a usize value".

The same happened wherever a type holds a generic one: an argument, a field's
value, a fn's output, the branches of an if, the items of a list, a doc example.
An impl's entry could differ so from the trait's method, and ran.

It only went wrong for a parameter that the rest of the type does not use, as T
here. `same` in `ty.rs` compared the lengths of the two forall lists, then
renamed one to the other. It had no way to see the kinds, which were in the
checker's `params`, not in the type. Now a parameter's id has its kind.

### Nested value arguments from an impl's output

```
(struct [W T] |inner : T|)
(struct [V T] |inner : T|)
(trait [Leng T (N : usize)] given T)
(impl [Leng u8 5])
(impl [forall T (N : usize) with [Leng T N]] [Leng [W T] (+ N 1)])
(impl [forall T (N : usize) with [Leng T N]] [Leng [V T] (max N 3)])
(define size = {fn [forall T (N : usize) with [Leng T N]] |x : T -> usize|
    (value_of [N])})
(define b = {fn [forall T (M : usize) with [Leng T M]] |x : T -> usize|
    (size (V inner = (W inner = x)))})
(define main = {fn |-> Unit| (print (to_string (b 1_u8)))})
```

Fixed. It printed `6`. In `b`, the N of `size` is `(max (+ M 1) 3)`, read off
two impls' outputs. That is not one expression, so it is an error where the
parameters are filled in, at the call (`#nested_expressions_flatten`).

`apply` in `typeck/call.rs` checked the call's result type only. So a value
argument that no part of the result holds was never checked. Now lookup fails
where an output that it reads is nested, and the message names the impl that
gives it. This covers a call, a function used as a value, and a bound of another
impl. An output that fails is a value parameter that nothing settles, for which
no error type can stand. `apply` now compares no type that holds one, so there
is no second report.

### Nested value arguments with no call

```
(struct [Bx (N : usize)] |xs : [Array u8 (+ N 1)]|)
(trait [Show T] show : [T -> string])
(define shown = {fn [forall T with [Show T]] |x : T -> Unit| ()})
(define f = {fn [forall (M : usize)] |b : [Bx (max M 3)] -> Unit| (shown b.xs)})
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. It printed `hi`. The type of `b.xs` is `[Array u8 (+ (max M 3) 1)]`,
which is an error (`#nested_expressions_flatten`). Nor was it reported that
`[Show T]` has no impl for it (`#bounds_proved_at_call`), since `apply` proved
no bounds when an argument's type is nested. If `shown` called `show` and `f`
was called, the error came from inside `shown`, "no impl runs show here", which
is not where the mistake is.

A pattern's binding did the same, with this `f`:

```
(define f = {fn [forall (M : usize)] |b : [Bx (max M 3)] -> Unit|
    (match b (Bx xs = q) => (shown q))})
```

So did a generic function used as a value, with these two:

```
(define join = {fn [forall (N : usize) (M : usize)]
    |a : [Array u8 N] b : [Array u8 M] -> [Array u8 (+ N M)]| (append a b)})
(define f = {fn [forall (N : usize) (M : usize)]
    |a : [Array u8 N] b : [Array u8 M] -> Unit| (shown join [(max N 3)] [M])})
```

An alias's expansion was not checked either, where a type is written. This
printed `hi`, but `[Up (max M 3)]` is an error (`#alias_value_flattening`):

```
(type [Up (N : usize)] = [Array u8 (+ N 1)])
(define f = {fn [forall (M : usize)] |b : [Up (max M 3)] -> Unit| ()})
(define main = {fn |-> Unit| (print "hi")})
```

Only the result of a call was checked. Now `flat` in `typeck/call.rs` reports a
nested value and gives an error type in its place, and each place that fills in
parameters calls it. So an argument's type is never nested, and `apply` proves
the bounds. A pattern reports it where it reads the field
([Decisions](#decisions)).

With more places checked, values that are one expression would have been refused
too, such as `(+ (max N 3) 0)`, which is `(max N 3)`. A call's result already
was. `norm_op` in `ty.rs` gave up at an operand that is an expression, before it
dropped the operands that change nothing.

### Expressions in a bound

```
(struct [W T] |inner : T|)
(struct [V (N : usize)] |n : usize|)
(trait [Leng T (N : usize)] given T)
(trait [Both T Out] given T both : [T -> Out])
(impl [forall T (N : usize) with [Leng T (+ N 1)]] [Both [W T] [V N]]
    both = {fn |w : [W T] -> [V N]| (V [N] n = 0)})
(define f = {fn [forall T (N : usize) with [Leng T (+ N 1)]]
    |x : T y : [V N] -> Unit| ()})
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. It printed `hi`. Both bounds are errors, "a bound holds no expression",
as in a bound with Lt or Le: a bound's value arguments are literals and value
parameters (`#bound_value_arguments`). The rule holds inside a type too, and for
what an alias expands to: `[Show [Array u8 (+ N 1)]]` and `[Show [Up N]]` are
errors, and the message shows the expression, "and [Array u8 (+ 1 N)] holds
(+ 1 N)". It holds for every list of bounds: that of a fn, an impl, a trait's
method or a function type, and a trait's supertraits.

An alias can put an expression in a bound where it is used:

```
(type [Q (N : usize)] = [[forall U with [Leng U N]] U -> u8])
(define g = {fn [forall (M : usize)] |a : [V M] q : [Q (+ M 1)] -> u8| 1})
```

`[Q (+ M 1)]` is an error, as it is written out (`#alias_is_expansion`).

`lower_bound` checked a bound with Lt or Le only. It also reads an impl's
header, where the rule is another one, so the check is in `no_expression` now,
which each list of bounds calls. What follows from such a bound gets no report
of its own: the body of its fn may use it as written, and a call sees an error
type in place of the expression.

### An expression in an impl's input

An impl's input holds no expression (`#impl_value_arguments`), but none was
refused. This impl was accepted, and never matched:

```
(type [Up (N : usize)] = [Array u8 (+ N 1)])
(impl [forall (M : usize)] [Show [Up M]]
    show = {fn |b : [Up M] -> string| "up"})
```

Fixed. It is an error, "an impl's input holds no expression, and [Array u8
(+ 1 M)] holds (+ 1 M)". It was found while fixing [nested value
arguments](#nested-value-arguments-with-no-call), and is not one of them:
`(+ M 1)` is one expression.

It is fixed with [expressions in a bound](#expressions-in-a-bound), since one
rule says both (`#where_expressions_appear`). An output may still hold one. Such
an impl, or one with an expression in a bound, proves nothing now, and nor does
an impl whose bounds hold only through one. Where no other impl proves a goal
that it may have been meant for, the goal gets no report of its own.

### An alias nested in itself

```
(type [P X] = [[forall T] T X -> u8])
(define k = {fn |g : [P [P u8]] -> u8| 1_u8})
(define z : [[[forall A] A [[forall B] A u8 -> u8] -> u8] -> u8] = k)
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. It printed `hi`. It is a type mismatch at `z`, as it is with the alias
written out: the inner function of `k` takes its own T, while that of `z` takes
the outer A.

Both forall lists of `[P [P u8]]` have the same parameter, since the expansion
of an alias is used again as it is. `same` in `ty.rs` renamed A to it, and the
inner list then captured it.

It was wider than an alias. A type gets a second copy of a list wherever a
parameter is filled in, so these were accepted too, with no alias:

- The output of a generic fn. This printed `hi`, and is a type mismatch at
  `bad`:

  ```
  (define mk = {fn [forall X] |x : X -> [[[forall T] T X -> u8] -> u8]|
      {fn |g : [[forall U] U X -> u8] -> u8| 1}})
  (define bad : [[[forall A] A [[[forall B] A u8 -> u8] -> u8] -> u8] -> u8] =
      {mk {mk 1_u8}})
  (define main = {fn |-> Unit| (print "hi")})
  ```
- A field of a generic struct whose type argument holds the type of the same
  field.
- The output of an impl that a bound of the impl itself fills in.

It held for a value parameter and for a bound in such a list too. It also
depended on which type was the found one: of the same two types, one was
accepted as the argument for the other, but they were refused in one list.

So `same` gives both lists parameters of its own now, numbered by depth, while
it compares them. `merge`, which fills in an error in one type from the other,
had the same fault, and gave a wrong second report. It renames the list of one
type to that of the other, whichever way captures nothing. If both ways would,
the errors under that list stay.

### A value that does not fit its kind

```
(type [Mi (A : usize) (B : usize)] = [Array u8 (- A B)])
(define f = {fn |a : [Mi 2 5] -> Unit| ()})
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. It printed `hi`. The length is -3, which does not fit a usize, so it is
an error at `[Mi 2 5]`, "(- 2 5) underflows" (`#value_argument_fits_kind`).

Only a value that is written out was checked. Where parameters are filled in, a
value that does not fit was kept as it was, and passed for one expression. Now
each place that reports a nested value reports this too: an alias, a field that
is read, a pattern, a call, a function used as a value, an impl's output that
lookup reads, and an impl's entry. A call whose bound fails reports only that. A
value with parameters left in it, such as `(- 1 (+ N 3))`, is the same error if
it fits for none of their values.

An alias also hid such a value. With `[Up (K : usize) (J : usize)]` for
`[Array u8 (+ K J)]` and `(type [Q (A : usize)] = [Up (- A 1) 1])`, the
expansion of `[Q 0]` holds `(- 0 1)`, so it is an error (`#alias_is_expansion`).
It was accepted, since the expansion of Q is flattened to `[Array u8 A]` before
A is filled in. A name that cancels hid one in the same way: `[P 8 9]` with
`(type [P (A : usize) (B : usize)] = [Pair [Array u8 B] [Up (- A B) B]])`. Now
an alias keeps each expression that its expansion writes, and a use fills in and
checks each one. `#alias_value_flattening` says so.

What only a copy shows is not checked, such as `(value_of [(+ N 1)])` in a fn
that is called with 4294967295 for N. That is `#sum_overflow`, which stays in
Checks left for later in `compiler/README.md`.

Found on the way: a bound or a header with a wrong value in it was dropped as a
whole, so `(impl [Leng u8 (- 2 5)])` also gave "u8 has no Leng impl" at a use.
Now only that argument is unknown.

Once an impl fails when its output does not fit, the type pass and a copy could
choose different impls, which crashed the interpreter: the copy left the sum
alone, so it took an impl that the type pass had passed over. Now a copy takes
one that gives the outputs that the type pass found.

### A subtraction that no bound proves safe

```
(define f = {fn [forall (N : usize)] |xs : [Array u8 8] -> [Array u8 N]|
    (take [N] [(- 8 N)] xs)})
(define main = {fn |-> Unit| (do
    (let a = (f [9] (fill [8] 1_u8)))
    (print (to_string (len a)))
    (print (to_string (len (to_list a)))))})
```

Fixed. It printed `9`, then `8`: the array held fewer items than its type says.
`(at [8] a)` then crashed the interpreter, "at past the end of an array". It is
an error in `f` now, "(- 8 N) may underflow; add [Le N 8]": in generic code, a
subtraction needs a bound that proves it (`#subtraction_needs_bound`). A type
header has no bounds, so in a field it is an error too, unless it needs no bound
or a function type's own bounds prove it (`#no_subtraction_in_headers`).

Neither rule was checked anywhere: not in a signature, a body, a field's type or
its default, nor in an impl's output. `(fill [(- 8 N)] 0_u8)` as a default
crashed the interpreter too. The gap was older than this todo. But since
[literal offsets](#literal-offsets-on-the-left-of-a-subtraction) combine and
names cancel, some of these programs were accepted that were refused before,
because their length stayed nested.

Now `written` checks each value argument where it is written, and each one that
an alias writes where the alias is used. A call checks none again: it proves the
callee's bounds. A bound is checked once its whole list has been read, since a
later bound may prove it. The methods of a trait see its supertraits.

The solver did not have all the rules of `#facts_in_scope`, so some valid
programs would have been refused. It has them now (`Facts`): the interval of
each parameter and expression, and what each operator says of its operands. So
`[Le (+ N M) 64]` follows from `[Le N 32]` and `[Le M 32]`.

### A name after given that is no parameter

```
(trait [Pad T (M : usize)] given T U M
    pad : [T -> [Array u8 M]])
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. The compiler panicked, "range end index 3 out of range for slice of
length 2". It is an error at U now, "U is not a parameter of Pad": each name
after given is a parameter of the header (`#given_list`). The check that the
inputs come first ran after the one on the names, and took as many parameters as
there were names. Only names that are parameters count now.

With as many names as parameters, or fewer, there was no crash, but false
reports: `given T U` named "every parameter". More followed at impls and calls,
such as "nothing settles M", since which parameters are inputs was a guess. It
counts as not known now, unless the only mistake is a name written twice. A goal
of such a trait has no report until its given is right.

A trait whose header has no brackets, such as `(trait Pad given T ...)`, crashed
the compiler too. It had two reports without a given, and more at each use. It
has one now.

### The supertraits of an impl

```
(trait [Items T (N : usize)] given T with [Lt 0 N]
    items : [T -> [Array u8 N]]
    fewer = {fn |t : T -> [Array u8 1]| (take [1] [(- N 1)] (items t))})
(impl [Items bool 0] items = {fn |b : bool -> [Array u8 0]| (array [u8])})
(define main = {fn |-> Unit| (print (to_string (at [0] (fewer true))))})
```

Fixed. It crashed the interpreter, "at past the end of an array". The body of
`fewer` is right: `[Lt 0 N]` proves `(- N 1)`. The impl is wrong, since 0 is not
less than 0. It is an error there now, "[Lt 0 0] does not hold", as in the
example of `#lt_le_supertraits`.

An impl of a trait is an error unless each supertrait of the trait can be proved
from the impl's bounds and the program's impls (`#supertraits_required`). No
code checked that. So a missing impl was only found where the program ran, "no
impl runs area here", and so was an output that the supertrait's impl does not
give. `check_supertraits` proves each direct supertrait once every impl has been
read, and before any body. The order of the impls makes no difference, and the
impl of a supertrait may count on the impl that needs it.

Each mistake has one report. An impl whose header has an unbound name, or the
wrong number of types, may be the one that was meant to prove a goal, so the
goal has no report. Before, each use had a second one. Where `[Lt 0 N]` fails, a
`(- N 1)` in the trait's methods has none either, at the impl or at a use.

A supertrait further up was not checked, as the spec had it, and that left a
hole. The step on [every supertrait of an impl](#every-supertrait-of-an-impl)
closed it.

### Some type arguments for a let-bound generic fn

```
(define main = {fn |-> Unit| (do
    (let two = {fn [forall A B] |x : A y : B -> B| y})
    (print (two [i32] 1 "x")))})
```

Fixed. It was refused, "nothing settles B; write two [i32] [B]". It prints `x`:
the type arguments that a call writes fill the forall list from the left, and
the arguments settle the rest (`#omitted_type_arguments`). It already did when
`two` was a define, or with both type arguments written.

A callee that was a local with type arguments was checked as a value first, by
`instantiate`, which needs all of them settled before the call's arguments are
seen. Now `callee_target` gives `apply` the type arguments, as for a define.

### Named arguments for a let-bound generic fn

```
(define main = {fn |-> Unit| (do
    (let id = {fn [forall U] |x : U n : u8 = 3 -> U| x})
    (print (to_string (id [u8] x = 1))))})
```

Fixed. It was refused, "id's names are not known here, so it binds by
position". It prints `1`: the names are known for a name bound by let directly
to a fn literal (`#names_known_at_call`). `(id 1_u8 n = 2)`, with no type
arguments, was fine, and so was the call above when `id` was a define.

The cause was the same as in the bug above. `value_target` knows the names of a
local only, and by then the callee was an instance of one.

### A let-bound generic fn that its bounds settle

```
(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| "u"})
(define main = {fn |-> Unit| (do
    (let c = {fn [forall U with [Open u8 U]] |x : u8 -> U| (open x)})
    (let texts = (map (list 1_u8) c))
    (print (to_string (len texts))))})
```

Fixed. It was refused, "nothing settles U; write c [U]". It prints `1`: a
generic function used as a value needs only the type arguments that no
dependency settles (`#unsettled_type_parameter`), and `[Open u8 U]` settles U.
It already did when `c` was a define. A generic fn's own name used as a value,
as in `(let h = go)`, was refused in the same way, in a define too.

A define's fn goes through `func_value`, which settles by bounds. A local with
no type arguments went to `settled` as it was, which only reported it. Now
`settled` gives a let-bound generic fn and a generic fn's own name to
`instantiate`, as it did for a literal already. So a bound that fails has the
report that a define's use has, and only what the bounds leave open is asked
for.

A parameter, a field or a call's result with a generic type is still no value,
also where its bounds settle all of it (`#open_generic_function_values`). A
pinned name, `^c`, calls `name_expr`, not `settled`, so it keeps its message.

### Literal offsets on the left of a subtraction

```
(define f = {fn [forall (N : usize) with [Le N 8]]
    |pad : [Array u8 (- 8 N)] one : [Array u8 1] -> [Array u8 (- 9 N)]|
    (append pad one)})
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. It was refused, "(+ 1 (- 8 N)) cannot be one expression". It prints `hi`:
a result is flattened when it fits in one expression, and `(- 9 N)` is one
(`#nested_expressions_flatten`). In the same way, `(- 9 (+ N 1))` is `(- 8 N)`.
The list of that rule showed offsets on the right only, so it has these too.

`norm_op` combined a literal only with one on the right of a `-`. Now it takes a
sum or a difference apart, into what is added, what is taken away and one
literal offset (`Sum` in `ty.rs`), and makes one expression of them if there is
one. A result that is below 0 whatever its parameters are, such as
`(- 1 (+ N 3))`, is still an error.

A name that is added and then subtracted cancels too, as [decided](#decisions).
It was an error, so padding to a fixed length was refused. With a pad of
`(- 8 N)` items and N items in `xs`, `(append pad xs)` has 8 now.

### When two lists of bounds are the same

The bounds of a generic function are part of its type (`#forall_bounds`), but no
rule said when two lists of them are the same. The compiler compared them one by
one, in order, so both of these were type mismatches:

```
(trait [Aa T] aa : [T -> u8])
(trait [Bb T] bb : [T -> u8])
(define a : [[forall T with [Aa T] [Bb T]] T -> u8] =
    {fn [forall T with [Bb T] [Aa T]] |x : T -> u8| (aa x)})
(define b : [[forall T with [Aa T] [Aa T]] T -> u8] =
    {fn [forall T with [Aa T]] |x : T -> u8| (aa x)})
```

Fixed. Both are fine, as [decided](#decisions): the lists are compared as sets,
and `#forall_bounds` says so. The order still says which bound settles an output
(`#bounds_settle_outputs`), so what a fn's own bounds settle did not change.

The lists stay as they are written, for messages and for text, and are sets only
where two types are compared (`same_bounds` in `ty.rs`). So two types that are
the same can still differ in `==` and in their hashes, as they did when only the
names of their parameters differ. That can cost a second copy of a function, and
it shows in the text of a type argument. It changes no answer of the compiler,
since goals are compared as types are. Two places did not do so at first
(`add_bound` and `prove_supertrait` in `typeck/lookup.rs`). An impl got a second
report for one missing impl that two of its supertraits need, and a long chain
of supertraits, asked for at both types, ran into the limit of 64 goals.

An error in a bound was paired by position with a bound of the other type. Now
it takes what all the bounds that it may be agree on (`fill_errors`). That fixes
a second report too, for a wrong bound beside an error:

```
(trait [Cv T U] cv : [T U -> u8])
(define f = {fn |a : [[[forall T U with [Cv T [Array u8]]] T U -> u8] -> u8]
    b : [[[forall T U with [Nope T U]] T U -> u8] -> u8]
    c : [[[forall T U with [Cv T u8]] T U -> u8] -> u8] -> Unit| (do
  (let l = (list a b c))
  ())})
```

`[Nope T U]` was taken for the `[Cv T U]` that a's bound was meant to be, so c
"differed" from the items before it.

### An expression is at most itself

```
(define cut = {fn [forall (K : usize) (L : usize) with [Le K L]]
    |xs : [Array u8 L] -> [Array u8 K]| (take [K] [(- L K)] xs)})
(define f = {fn [forall (N : usize) (M : usize)]
    |a : [Array u8 N] b : [Array u8 M] -> [Array u8 (+ N M)]|
    (cut [(+ N M)] (append a b))})
(define main = {fn |-> Unit|
    (print (to_string (len (f (array 1_u8) (array 2_u8 3_u8)))))})
```

Fixed. It was refused, "[Le (+ M N) (+ M N)] is not proved". It prints `3`. The
compiler followed the spec: `#facts_in_scope` lists all the rules by which a
bound may be proved, and none said that an expression is at most itself. `max`
and `min` were proved, by other rules. As [decided](#decisions), the list has
the rule now, and so has the compiler (`Facts::hold`).

The normal form counts, so `[Le (+ N M) (+ M N)]` holds. So does
`[Lt (+ N M) (+ N M 1)]`, since a literal in a sum is an offset, which the list
now says of a sum of several names too. A literal on the left of a `-` is none,
so `[Le (- 8 N) (- 9 N)]` is true but not proved. Nor is
`[Le (+ N M) (+ N M L)]`. A `-` in the expression still needs its own bound, and
has the one report without it.

### An alias that does not reach itself

```
(type [Ty T (N : usize)] = [[forall V with [Aa V N]] V T -> [Array u8 N]])
(trait [Aa T (N : usize)] given T
    aa : [T [Ty T N] -> u8])
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. It was refused, "the alias reaches itself: Ty -> Ty". It prints `hi`, as
it did with the trait written before the alias. The expansion of Ty names the
trait Aa in a bound, and a method of Aa uses Ty. An alias may not reach itself
through its expansion or other aliases (`#recursive_alias`), and a trait's
method is neither. To read the bound, the compiler read the whole trait, its
methods included, while the alias was still being read. A trait that was still
being read proved no `-` either, so an alias in its own supertraits could be
refused with "may underflow".

An alias reads no trait now. All it needs of one is the Lt and Le that its bound
implies, which may prove a `-` in the expansion. So the supertraits of every
trait are read before any other signature, and its methods later. A supertrait
may name an alias too, so they are read twice: first with no `-` checked and no
report, then in full. An alias in an argument of a bound is still part of the
expansion, so
`(type [Ty T] = [[forall V with [Aa V [Ty T]]] V T -> u8])` is an error.

### Advice that drops type arguments

```
(define pick = {fn [forall T X] |x : T -> T| x})
(define a = pick [u8])
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. The error is right (`#unsettled_type_parameter`), but it said "nothing
settles X; write pick [X]", which would fill T. It now says "write pick [u8]
[X]", as it did for the call `(pick [u8] 1)`. `settled` wrote the name alone,
then the parameters that are left. Now one function writes the advice for every
use, from the type arguments that are written or settled. So a define and a let
of the same fn say the same.

Whoever follows the advice, with a type in each place that is named, gets past
the error. These did not:

- **An output that a bound settles** was asked for: "write get [C] [T]". Now it
  is "write get [C]", as the example of `#get_trait` has it, since a wrong type
  for T is a new error.
- **A place to fill in with the name of a parameter around it.** In a fn with a
  T of its own, "write pick [T] [T]" had two different Ts. The place is `_` now,
  "write pick [T] [_]", which is no type and cannot be left there.
- **A parameter, a field or a define with a generic type** was told to "write g
  [T]", but takes no type arguments ([decided](#decisions)). It can only be
  called, and the message says so. A call that leaves one open says that only
  its arguments can settle it, by themselves or through a bound, or that no
  argument can.
- **A call of a variant with no fields and several type parameters** said "needs
  its type argument", and not which.
- **A called accessor** lost the type arguments that were written:
  `(Trip.b [u8] (panic))` said "write Trip.b [B] [C]".

Two more bugs came up here, and are fixed. Both are invalid programs that were
accepted, as a function has no fields (`#dot_field_read`):

```
(define main = {fn |-> Unit| (do
    (let c = {fn [forall T] |x : T -> T| x})
    (let d = c.foo [u8])
    (print (to_string (d 1)))
    (print (to_string.foo 1)))})
```

This printed `1` twice. `c.foo [u8]` compiled as `c [u8]`: the type arguments
made a copy of the fn before anything read the field. After the name of a method
or of a built-in function, a field was never read at all.

### Bounds that another bound implies

```
(trait [Aa T] aa : [T -> u8])
(trait [Sub T] with [Aa T])
(define f : [[forall T with [Sub T]] T -> u8] =
    {fn [forall T with [Sub T] [Aa T]] |x : T -> u8| (aa x)})
(impl [Aa u8] aa = {fn |x : u8 -> u8| x})
(impl [Sub u8])
(define main = {fn |-> Unit| (print (to_string (f 3_u8)))})
```

Fixed. It was a type mismatch, and prints `3`. Sub implies Aa
(`#supertraits_implied`), so the two lists are the same bounds, as
[decided](#decisions). The comparison made for [two lists of
bounds](#when-two-lists-of-bounds-are-the-same) counted an implied bound, and
`#forall_bounds` said so. Now each bound of either list has to be one of the
other's, or be implied by one of them.

Two lists of the same bounds also have to settle the same outputs. They did not,
which was a bug of its own: an implied bound settled nothing.

```
(trait [Open T U] given T open : [T -> U])
(trait [Sub T U] with [Open T U] sub : [T -> u8])
(impl [Open u8 string] open = {fn |x : u8 -> string| "o"})
(impl [Sub u8 string] sub = {fn |x : u8 -> u8| x})
(define f = {fn [forall T U with [Sub T U]] |x : T -> U| (open x)})
(define main = {fn |-> Unit| (print (f 3_u8))})
```

It said "nothing settles U", though `with [Open T U] [Sub T U]` was fine. Now it
prints `o`, and `#bounds_settle_outputs` says that a bound settles what the
bounds that it implies settle.

### Every supertrait of an impl

```
(struct [Crate T] |item : T|)
(trait [Top T] top : [T -> string])
(trait [Sup T] with [Top T])
(trait [Sub T] with [Sup T])
(impl [forall T with [Sub [Crate T]]] [Sup [Crate T]])
(impl [forall T] [Sub [Crate T]])
(define f = {fn [forall T with [Sub T]] |x : T -> string| (top x)})
(define main = {fn |-> Unit| (print (f (Crate item = 1_u8)))})
```

Fixed. It ended in "no impl runs top here". With `[Lt 0 N]` in the place of Top,
it could crash the interpreter. The second impl is an error now, "Sub needs [Top
[Crate T]], and there is no [Top [Crate T]] bound". With an impl of `[Top [Crate
T]]`, the program is valid, and still runs.

`#supertraits_required` said: "Only direct supertraits are checked: each of
their impls was checked for its own supertraits in turn, so every supertrait
further up holds too." That is not so where two impls count on each other. The
first impl proves `[Top [Crate T]]` from its bound, since Sub implies Sup and
Sup implies Top. The second proves `[Sup [Crate T]]` by the first. There is no
impl of Top, and both were accepted. As [decided](#decisions), an impl proves
every supertrait, those further up too. The spec says so, with this program as
an example.

`check_supertraits` goes up from the direct supertraits. It goes on from one
only if an impl with bounds proves it. A bound in scope brings all that is above
it, and an impl without bounds has proved the same goals at its own check. So a
plain program does no more lookups than before.

One mistake has one report. A supertrait further up that fails only because of
what another impl lacks has none of its own. Where the impls of a loop hide a
missing impl from each other, each of them has a report, in any order.

### Supertraits that are not bare, or go in a cycle

```
(struct [Pair A B] |a : A b : B|)
(trait [Aa T] with [Aa [Pair T T]])
(define f = {fn [forall T with [Aa T]] |x : T -> T| x})
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. The compiler had not finished after 15 seconds. The limit of 64 goals for
a bound did not limit how big each goal is. The spec refuses this trait twice,
by `#supertrait_bare_parameters` and `#supertrait_cycles`, and no code checked
either rule. Two traits that name each other as supertraits were accepted too.

Now each argument of a supertrait that is no parameter of the trait has an
error, "a supertrait bound names the trait's parameters bare, and [Pair T T] is
not one". Traits that reach each other have one report for each group, such as
"supertrait cycle Above -> Below -> Above". What counts on such a supertrait is
quiet, and nothing follows it.

So the supertraits of a bound always come to an end, and a bound brings all of
them into scope. Before, a program with a chain of 70 traits was refused, since
the last ones were left out. There is still a limit, of 4096 goals. Traits can
hand on their parameters in another order, and eight parameters have 40320.

### A main that is no fn literal

```
(define d = {fn |-> Unit| (print "hi")})
(define main = d)
```

Fixed. The interpreter crashed, "main is a fn with no type parameters". It
prints `hi`: by `#main_type`, main is a function of type `[-> Unit]`, and d is
one. There were three faults.

The first was that nothing checked main's type. With `(define d = 1)` the
interpreter crashed in the same way. A fn literal was no better:

```
(define main = {fn |x : u8 -> Unit| (print "hi")})
```

This printed `hi`. With `x : u8 = 1` in it, and x in the body, the interpreter
crashed, "a local is read before it is bound". `{fn |-> u8| 1}` ran and ended
with code 0. Now `check_define` checks the type, so each of these is an error,
such as "expected a [-> Unit] for main, found a [u8 -> Unit]".

The second was that the evaluator called main only as an instance, which only a
fn literal is. Now `run_main` evaluates main's define, as any other, and calls
the value.

The third was in `tsym test`. An `example:` whose main was no fn literal was not
run, and passed. This one did:

```
;: Says hi.
;: returns: ()
;: example:
;:   (define main = hi)  ; prints: wrong
(define hi = {fn |-> Unit| (print "hi")})
(define main = {fn |-> Unit| ()})
```

Now every example that defines a main runs it, in the same way as the program.

### Lt or Le outside a bound

```
(define a : u8 = Lt)
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. The interpreter crashed, "a form with an error reached the evaluator". It
is an error now, "Lt is a built-in bound, not a value", since Lt and Le stand
only in a bound and in a supertrait list (`#lt_le_built_in`). It had no report
wherever Lt was a value or was called, also with type arguments or a field after
it, as in `(Lt [u8] 1)` and `Lt.foo`. A program that never evaluated it ran.

There was more of the same kind. In a copy or a pattern, a special form, list or
array had no report either. `(P ..print)` crashed too, and a pattern with an
error matches everything, so this printed 2:

```
(define main = {fn |-> Unit| (debug (match 1 ^list => 2 _ => 1))})
```

`name_expr` took each of these names for one that name resolution had reported,
which it had not. All of them have their report there now. An impl of Lt or Le
had one report or two, by its arguments. It has one now, that Lt is built in.

`tsym test` had a silent error too. It left out the errors in the text of the
project, such as `(+ x ^two)`, and crashed when an example ran that code. Each
example fails with them now.

So that no other error is silent, the compiler now stops if a type or a value is
an error and the program has no report: "tsc compiler bug: src/main.tsc:1: an
error here has no report" (`check_with` in `lib.rs`).

A name in a pattern could be one that the same pattern binds, and before its
type was known that reached the stop:

```
(define main = {fn |-> Unit| (do (let z = 5)
    (debug (match 1 z @ ^z => 1 _ => 2)))})
```

It is a name from outside the pattern now (`#pin_needs_binding`,
`#arm_bindings`), so this prints 2, and without the let z is not bound.
`(match (list 1 2) (list z ^z) => 1 _ => 2)` was accepted, and compared the
second item with the first; z is not bound there either. No program is known to
reach the stop now.

### Brackets around a type that takes no arguments

```
(define x : [u8] = 1)
(define main = {fn |-> Unit| (print (to_string x))})
```

Fixed. It printed `1`: the parser dropped the brackets, so `[u8]` was read as
u8. As [decided](#decisions), it is an error, "u8 takes no type arguments; write
u8" (`#no_bracketed_names`). So are `[[u8]]`, with one report, `[S]` for a
struct with no parameters, an alias of u8 in brackets, a type parameter as in
`|x : [T] -> T|`, and the kind in `(N : [usize])`. Nothing else is reported for
it, since the type is still u8. `[[List] u8]` was read as `[List u8]`, and is an
error of the parser. Brackets that give a type argument in a call, as in
`(list [u8] 1 2)`, stay as they are. `(list [[u8]] 1 2)` is an error.

[Other brackets that add nothing in a
type](#other-brackets-that-add-nothing-in-a-type) are errors too since.

### As given, when nobody gave it

```
(trait [Tri T Out] given T tri : [T -> Out])
(impl [Tri u8 [Pair i32 string]] tri = {fn |x : u8 -> [Pair i32 string]| (Pair 1 "a")})
(define p = {fn [forall T U with [Tri T [Pair U U]]] |x : T -> Unit| ()})
(define s = {fn [forall T with [Tri T bool]] |x : T -> Unit| ()})
(define a = {fn |-> Unit| (p 1_u8)})
(define b = {fn |-> Unit| (s 1_u8)})
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. The errors are right, since neither bound holds
(`#several_headers_match`, `#bounds_proved_at_call`). But they said "Out is
[Pair i32 i32] as given" and "Out is bool as given". The call gives neither: the
bound names the output, and lookup found the i32. Now they say "Out is [Pair i32
i32] in the bound [Tri u8 [Pair i32 i32]]" and "Out is bool in the bound [Tri u8
bool]".

An output that lookup refuses is now said to be:

- "as given", if it is just a type parameter that has a type argument, as in
  `(mix [Circle] [Square] [Square] ...)` (`#type_argument_conflicts`);
- "from" the argument, if it is just a parameter that an argument settled: "T is
  i32 from 5" for `(push (list [u8] 1) 5)`;
- "in the bound", if an earlier bound settled that parameter;
- "in the bound" too, if the bound names the output, or a type around its
  parameters, or a parameter of the code around the function.

It said "as given" for all of these, unless the output was still open.
`output_source` in `typeck/lookup.rs` looks at the bound as it is declared, and
`apply` passes on which argument settled what.

Two other messages named a source that was none:

- `(same (Pair 1 "a"))`, where `same` takes a `[Pair T T]`, said "T is i32 from
  an earlier argument but string from (Pair 1 "a")". It says "T is both i32 and
  string from (Pair 1 "a")".
- `(list [W] W.Fist)`, with a bare variant, said "T is W from (list [W]
  W.Fist)". It says "W.Fist is a constructor, a [-> W], where a W is expected",
  as a call with a type argument does.

### A second report for an open value parameter

```
(struct [N (Size : usize)] |xs : [Array u8 (+ Size 1)]|)
(define f = {fn [forall (M : usize)] |a : [Array u8 M] -> Unit|
    (do (let n = (N xs = a)) ())})
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. The first report is right, "nothing settles Size; write N [Size]". A
second one followed from it, "expected an [Array u8 (+ 1 Size)] for xs, found an
[Array u8 M]".

An open type parameter became an error type in `apply`, which fits anything. An
open value parameter had nothing like that, so a type that holds it was
compared. Now a value that holds it becomes an error type too (`GArg::subst` in
`ty.rs`). A message shows it as `?`, and the rest of the type is still compared.

Other calls that reported one mistake twice are fixed with it:

- `(rest (append big one))` against a written type, where `(append big one)` has
  more items than an array can have.
- `(q (Pair 1 "a"))`, where q takes a `[Pair T T]`: "T is both i32 and string",
  and then "nothing settles T".
- `(Bx ..nope b = 1)` with a `(struct [Bx T] ...)`: "nope is not bound", and
  then "nothing settles T".
- `(same)`, where same takes an x of type T: "x has no default", and then
  "nothing settles T".
- A call whose bounds need one missing impl twice said so twice.
- `(f)`, where the output type of f is not bound: "f is a type, not a
  constructor".
- `(as u8 1)`: "as takes one argument", beside "u8 is a type, not a value".
- `(get u8 (list 1_u8) 0)`: "expected a usize for argument 2 of get, found a
  [List u8]", beside the same report on u8.

### A second report for a branch, a bracket or a signature

```
(define f = {fn |n : i32 -> string| (match n 0 => 5 1 => "a" _ => "b")})
(define g : [-> Unit] = {do {print "x"}})
(define h = (fn |-> Unit| ()))
(define i = {fn |x : u8| x})
(define j = {fn [forall (N : nope)] |x : u8 -> u8| x})
(define main = {fn |-> Unit| (print "hi")})
```

Fixed. Each define has one mistake, and had more than one report:

- f: "the arms are an i32 and a string" twice, and "expected a string for the
  fn's output, found an i32". None was on the line of the wrong arm. A branch or
  an arm is now compared with the type that is written, not with the first one:
  "expected a string for the arm, found an i32".
- g: the bracket of `{print "x"}`, and "expected a [-> Unit] ..., found a Unit".
  The second stays (see the note on a value in the wrong bracket).
- h: "fn makes a function; write {fn ...}", and "the fn gives a function, a [->
  Unit]; write it in { }". The first stays.
- i: the parser's report on the missing output type, and "the output type is
  required". The first stays. The output type of a for had two as well.
- j: "nope is not bound", and "the kinds are usize and bool". The first stays.

Words found with it are corrected too. For `(define x = u8)` the advice was
"write [u8]", which is an error there: it is "as a type argument, write [u8]"
now, and none for List, Array, Map and Box, which need arguments of their own.
`[Array u8 Lt]` said "found the type Lt", and `[Array u8 [Le 1 2]]` "found a
type": a bound, a trait, a special form, a function, a method and a define are
called what they are, with arguments or without.

### A bare variant whose type argument is missing

Fixed. A bare `Option.None` where an `[Option i32]` is expected had the error
`type`, "nothing settles T; write Option.None [T]". What is missing there is the
call, and `#uncalled_variant` says that its error replaces the one for a missing
type argument. It is `uncalled_variant` now: "Option.None is a constructor, a
[-> [Option i32]], where an [Option i32] is expected; write (Option.None
[i32])". That holds wherever a type is written, or another argument, item,
branch or arm says it. The category matters, since a doc example states it
(`#outcome_category`).

A bare variant with nothing open, such as `W.Fist` of `(enum W Fist Sword)`, had
another report in some places too. With `(define w : W = (W.Sword))`:

```
(define a : W = (if true W.Fist W.Sword))
(define b = (list W.Fist w))
(define c : [Option W] = (Option.Some W.Fist))
(define d = (match (Option.Some 1) Option.None => 1 _ => 2))
(define f = W.Fist)
(define g : W = f)
```

Each was a `type_mismatch`, and is `uncalled_variant` now. In a and b each bare
variant has its own report. In d the pattern takes no type arguments: "write
(Option.None)". For g the report points at the binding: "f is W.Fist, a [-> W]
bound without a call, where a W is expected; write (f), or (W.Fist) where f is
bound".

### A supertrait that names no parameter

Fixed. `(trait [Aa T] with [Lt 0 3])` was accepted. `#bound_names` says that
every bound names a parameter, but it is written for forall lists, and only
those were checked. An Lt or Le with two literals was the only such supertrait
that `#supertrait_bare_parameters` did not refuse. With `[Lt 3 0]` each impl of
the trait had a report, "[Lt 3 0] does not hold", and the trait had none. It is
an error at the trait now, with the words of a forall list, "the bound [Lt 0 3]
names no type parameter", and the spec says so.

### A local or a type parameter named Lt or Le

Fixed. `{fn |Lt : u8 -> u8| Lt}` was accepted, and in
`[forall Lt (N : usize) with [Lt 0 N]]` the message was "Lt is not a trait". Lt
and Le stand where a trait does, so such a name is an error now, as a trait's
name is: "Lt is a built-in bound, and its name cannot be hidden". `#shadowing`
and `#type_parameter_not_a_trait` say so. A field may not have the name either,
and a variant may, which is also as for a trait.

A bound means the trait, or Lt or Le, also where a parameter has its name. So
`[forall Num with [Num Num]]`, which had "Num is not a trait" as well, has the
one report on the parameter.

### Other brackets that add nothing in a type

Fixed. `x : [[List u8]]`, `[[u8 -> u8]]` and `[Array u8 [4]]` were read as if
the extra brackets were not there. Now they are errors under
`#no_bracketed_names`: "the brackets around [List u8] add nothing; write [List
u8]", and "write 4". So are `[Array u8 [N]]`, for which it is "N takes no type
arguments; write N", an operand, as in `(+ N [1])`, and the call
`(fill [[3]] 7)`, "the inner brackets around 3 add nothing; write [3]".

What is in the brackets still counts, so nothing follows from the error. If
something else is wrong in it, both are reported, and the one on the brackets
does not say what to write. If only other such brackets are in it, it does, and
leaves them out: "write [Array u8 4]" for `[[Array u8 [4]]]`.
`(list [[List u8]])` stays right, since a type argument is a type in [ ] or a
bracketed type as it is. So does every pair that makes a type:
`[-> [u8 -> u8]]`.

Some advice copied what the program has, and so said to write such a form:
"write (Option.None [[u8]])". Now it leaves out the brackets that add nothing.

### Errors in a project with no examples

Fixed. For a project that has an error and no doc example, `tsym test` said "0
passed, 0 failed", as for one with nothing wrong, and exited with 0. It checked
only the program of each example, never the project itself.

So an error could be hidden with examples too, if the program of none has it.
The examples then passed, and the exit code was 0. An `example:` does without
the module's main (`#example_scope`), so it hid the error here:

```
;: One.
;: example:
;:   (define main = {fn |-> Unit| (print "hi")})  ; prints: hi
(define uno = {fn |-> i32| 1})
(define main = {fn |-> Unit| nope})
```

An example that states an error hid a fn that calls itself at ever bigger types,
since that is looked for only in a program with no other error. An example in a
module that may not define main hid that it does.

Now `tsym test` checks the project too, once, and reports first the errors that
no example shows: "src/main.tsc:5: error (name): nope is not bound", then "1
passed, 0 failed". It exits with 1. A right project has the output and the exit
code that it had, also if its examples state errors.

### Parameters that a call gives nothing

A call gives a parameter nothing if it leaves it out (`#omitted_arguments`), or
if the parameter is a field that `..source` copies (`#copy_source`). In both
calls here, such a parameter has the type `[Array u8 (+ (max M 3) 1)]`, or holds
it, which cannot be one expression:

```
(define g = {fn [forall (N : usize)]
    |a : [Array u8 N]
     b : [Option [Array u8 (+ N 1)]] = (Option.None [[Array u8 (+ N 1)]])
        -> usize|
    (value_of [N])})
(define f = {fn [forall (M : usize)] |x : [Array u8 (max M 3)] -> usize| (g x)})

(struct [Bn (N : usize)] |n : u8 xs : [Array u8 (+ N 1)]|)
(define h = {fn [forall (M : usize)] |b : [Bn (max M 3)] -> [Bn (max M 3)]|
    (Bn ..b n = 2)})
```

Both are accepted and run. `#nested_expressions_flatten` said only "at a call",
which could be read as the function's whole type, or as what the call gives and
gets.

Fixed in the spec: both stay as they are, as [decided](#decisions).
`#nested_expressions_flatten` says so, with an example of the copy, and tests
keep both.

### Type arguments for a parameter of a generic type

A parameter can have the type of a generic function
(`#generic_function_type`), and so can a field. In

```
(define h = {fn |g : [[forall T] T -> T] -> u8| (g [u8] 1)})
```

`(g [u8] 1)` is an error, "g takes no type arguments", though they may follow
any name of a generic function (`#type_argument_order`). `(g 1_u8)` is fine. To
pass `g` on is an error, "g takes no type arguments, so it can only be called".
No call of such a fn ever runs, since no generic function can be passed to it
(`#unsettled_type_parameter`).

It stays an error, as [decided](#decisions). `#open_generic_function_values`
has a note on it now, since its answer decides it.

### The names in a type argument

Canonical text also writes types that are no function's own: the item type of an
empty list or array, the type arguments of a struct or variant, and the groups
on a function's path. One of them can hold the type of a generic function, whose
type parameters have names. Two types that differ only in those names are one
type.

For data, the names are those of the place, since a value holds no type. So one
empty list has two texts, though a value has the same text in every module
(`#full_paths`). The groups of a function keep the names in the type arguments
that it was made with, wherever it is passed. So each function has one text, but
these two calls give different texts, and `assert_eq` fails on them:

```
(define keep = {fn [forall T] |x : T -> [-> T]| {fn |-> T| x}})
{keep [[[[forall A] A -> A] -> u8]] f}
{keep [[[[forall B] B -> B] -> u8]] f}
```

It hardly matters today. A generic function can't be passed without its type
arguments (`#unsettled_type_parameter`), so no call can run a function that
takes one.

A function's own type is concerned too. An alias keeps the names of its forall
list, so one used under a list with the same name gives a text that reads as
another type. R1 and R2 are two types, and this prints the text of R2 for a fn
that takes an R1:

```
(type [P X] = [[forall T] T X -> u8])
(type R1 = [[forall T] T [P T] -> u8])  ; the inner fn takes its T, then R1's
(type V = [[forall T] T T -> u8])
(type R2 = [[forall T] T V -> u8])      ; the inner fn takes its T twice
(define main = {fn |-> Unit| (debug {fn |g : R1 -> u8| 1})})
```

It prints:

```
<fn main::main::fn.0 [[[forall T] T [[forall T] T T -> u8] -> u8] -> u8]>
```

So two copies of one generic fn, made at `[R1 -> u8]` and at
`[R2 -> u8]`, have one text, and `assert_eq` passes on them
(`#function_text_form`). A message can show both types so, as "expected" and
"found".

It stays open, as [decided](#decisions). It is an open question of the spec now,
`#open_generic_type_text`, deferred past 1.0, with its row in the roadmap. It
names all three: data, a function's groups, and a function's own type. It covers
the bounds in such a type too: their order, and those that are repeated or
implied, make no difference either (`#forall_bounds`), and go with the names.
The temporary choice in `compiler/README.md` cites it.

### An entry that needs an expression in a bound

An impl's output may be an expression (`#impl_value_arguments`), and an entry's
type is the trait's, with the header's arguments filled in
(`#impl_method_types`). If the method has a bound on that output, the entry has
to write a bound with an expression, which is an error
(`#bound_value_arguments`). So this impl can't be written:

```
(struct [V (N : usize)] |n : usize|)
(trait [Leng T (N : usize)] given T)
(impl [Leng u8 5])
(define size = {fn [forall T (N : usize) with [Leng T N]] |x : T -> usize|
    (value_of [N])})
(trait [Me T (N : usize)] given T
    me : [[forall U with [Leng U N]] T U -> usize])
(impl [forall (M : usize)] [Me [V M] (+ M 1)]
    me = {fn [forall U with [Leng U (+ M 1)]] |t : [V M] u : U -> usize|
        (size u)})
(define main = {fn |-> Unit| (debug (me (V [4] n = 1) 1_u8))})
```

It printed `5` before [expressions in a bound](#expressions-in-a-bound) were
refused. With `[Lt K N]` in place of `[Leng U N]` it was refused before that
too. The same holds for an expression inside a type, and for one that an alias
puts in the type of a parameter. If the trait gives the method a body, and the
impl leaves the entry out, it works.

It stays an error, as [decided](#decisions). It is an open question of the spec
now, `#open_bound_expressions`, deferred past 1.0, with its row in the roadmap.

### Advice that only an uncalled variant suggests

Fixed. Where two variants are both written without their calls, and nothing else
says the type, the advice for one was read off the other: `Option.None` beside a
bare `W.Fist` got `(Option.None [-> W])`. Most likely a `W` is meant, and in one
rare kind of call that advice does not compile, and no report says so:

```
(define e2 = {fn [forall T U with [PartialEq T]]
    |x : [Option T] y : T z : [Option U] -> bool| (== y y)})
(define a = (e2 Option.None W.Fist Option.None))
```

As [decided](#decisions), the advice names the parameter there, `(Option.None
[T])`, and so does the one for the type arguments of a call, "write Two.One [A]
[B]". The type alone decides (`Checker::without_ctors`): a `[-> W]` is left out
where only a value says it, also a function that is meant, if W is an enum that
has a variant with no fields, or a struct with none. A type that is written
still counts. What worked out the doubt from the other reports in the item is
gone (`Doubt`, `doubts` and `settle_doubts`, and the second message in `apply`
and `name_call`).

### A prefix with a prelude name

Fixed. `(mod geo::Num)` and `(mod geo::scale)` were accepted, though Num is a
trait of the prelude and scale a method in it. `#prefix_name_clashes` forbids
them. `bind_prefixes` in `resolve.rs` checked only `builtins::lookup`, and ran
before the prelude's names were known.

Now a prefix and a top-level name go through the same check,
`taken_everywhere`. A module with such a name can still be imported under a
longer prefix: `(mod geo::Num = geo::Num)` binds `geo::Num`.

### The order of an impl's reports

Fixed. The errors in the entries of one impl came in another order from run to
run. `check_impl_entries` in `typeck/items.rs` looped over a HashMap,
`ImplInfo::entries`. An entry's body also checks each define that it uses and
that has no annotation. So where such defines need each other's types, the
define that the report names was random too.

Now the entries are checked in the order of the source.

## Decisions

Settled on 2026-12-22. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Order | Crashes and wrong text first, then invalid programs that are accepted, then valid programs that are refused, then messages. |
| Nested value arguments in a pattern | The error is at the pattern that reads the field: any pattern other than `_` on a field whose type is left nested. `_` and `..` read nothing, so they are fine, and so is the type `[Bx (max M 3)]` where it is written. `#nested_expressions_flatten` gets patterns in its list of places, with an example. |
| Parameters that a call gives nothing | They do not count: a call counts the parameters that it gives, and its result. A parameter that is left out, or a field that `..source` copies, may have a type that stays nested. `#nested_expressions_flatten` says so. |
| Literal offsets | They combine with a literal on the left of `-` too: `(+ (- 8 N) 1)` is `(- 9 N)`, and `(- 9 (+ N 1))` is `(- 8 N)`. `#nested_expressions_flatten` lists them. |
| Names that cancel | A name that is added and then subtracted cancels: `(+ (- 8 N) N)` is 8, and `(- (+ N M) M)` is N. `#nested_expressions_flatten` says so. |
| Two lists of bounds | They are compared as sets: neither the order nor a repeated bound makes two generic function types differ. Nor does a bound that another one implies, since the two lists then have the same bounds. `#forall_bounds` says so. |
| What implies a bound, for two lists | Only supertraits (2026-12-23). What the Lt and Le facts prove does not count, so `[Lt N M]` and `[Lt N M] [Le N M]` make two types. Whether to count it later is an open question of the spec, deferred past 1.0 (`#open_proved_bounds`). |
| What an implied bound settles | The outputs that it settles where it is written (2026-12-23). The reason is the owner's: lists with the same bounds make one type, so they have to settle the same. `#bounds_settle_outputs` says so. |
| The supertraits that an impl proves | Every one, those further up too, not only the direct ones. `#supertraits_required` changes. |
| Brackets around a type that takes no arguments | `[u8]` is an error, and the spec says so, as it is for a header with brackets and no parameters. |
| A type of another module in a message | It is shown with its module, `shapes::Thing`, in every message: a todo of its own, [compiler-module-names-in-messages](compiler-module-names-in-messages.md). |
| The names in a type argument | Left open, as an open question of the spec that is deferred past 1.0. The compiler keeps its temporary choice. |
| Type arguments for a parameter of a generic type | `(g [u8] 1)` stays an error, with a note at `#open_generic_function_values`. |
| An entry that needs an expression in a bound | It stays an error: a bound holds no expression, with no exception. It becomes an open question of the spec that is deferred past 1.0. |
| An expression is at most itself | `#facts_in_scope` gets the rule. |
| A header with brackets and no parameters | `[S]` is an error in a struct, enum, alias or trait, as `[forall]` is (`#type_header`, `#trait_header`). |
| A repeated parameter in a supertrait | It is bare, so `(trait [Arith T] with [Mix T T T])` is allowed (2026-12-24). The reason at `#supertrait_bare_parameters` changes to one that holds: the arguments of a supertrait goal are among those of the goal that implied it, so no type in it is new or bigger. The owner confirmed its words on 2026-12-25. |
| A supertrait that names no parameter | An error, as for a bound of a forall list (2026-12-24). |
| A cycle through a function that is no fn literal | An error, as the compiler has it (2026-12-24). `#define_dependencies` says "not a fn literal". To let through the name of a function can come later and breaks nothing. |
| A local or a type parameter named Lt or Le | An error, as for a trait (2026-12-24). |
| Other brackets that add nothing in a type | Errors under the rule of `[u8]`, `#no_bracketed_names` (2026-12-24). The owner confirmed the reason there. |
| A name before @ that a top-level or built-in name has | It binds and hides the other one (2026-12-24). `#shadowing` makes an exception for it, with the warning of that rule. |
| `tsym test` on a project with errors and no examples | It is fixed here, in a step of its own (2026-12-24). The step also covers the errors that passing examples hide, which have the same cause. |
| Advice where only an uncalled variant says the type | It names the parameter, `(Option.None [T])`, which is never false (2026-12-25). |
| Advice where a real function says a type like `[-> W]` | It names the parameter too, if W is an enum that has a variant with no fields (2026-12-25). So the type alone decides, not the value that has it, and `#uncalled_variant` says so. A type that is written still counts. Telling such a function from an uncalled variant took about 70 lines, and two reviews found mistakes in them. |
| The same for a struct with no fields | It is treated as such a variant (2026-12-25): for `(struct Un ||)`, a `[-> Un]` that only a value says is named by the parameter too. |
| Which bare variants are `uncalled_variant` | The spec draws the line, and the compiler stays as it is (2026-12-25): those whose own type is expected, also inside a value whose type is, and those whose type another argument settles. Anywhere else the error is the one of the place, since the compiler would have to guess that the variant is wrong and not the annotation. |
| A prefix with a prelude name, and the order of an impl's reports | Both are fixed here, each in a step of its own (2026-12-25). |
| Bugs found on the way | Those in [the bugs](#the-bugs-in-order) are fixed here, each in a step of its own, but an expression in an impl's input is refused with the bounds. |

## Steps

One commit or a few for each, with a test that fails before the fix.

- [x] [A generic fn literal called where it is
      written](#a-generic-fn-literal-called-where-it-is-written).
- [x] [A field default that builds its own
      type](#a-field-default-that-builds-its-own-type).
- [x] [The text of a fn in a generic type's
      default](#the-text-of-a-fn-in-a-generic-types-default).
- [x] [The text of a fn whose type holds a generic
      one](#the-text-of-a-fn-whose-type-holds-a-generic-one).
- [x] [A generic fn literal used as a
      value](#a-generic-fn-literal-used-as-a-value), and [one whose value is
      dropped](#a-generic-fn-whose-value-is-dropped). Update the temporary
      choice in `compiler/README.md`.
- [x] [Annotations that differ in kind](#annotations-that-differ-in-kind).
- [x] Nested value arguments, [from an impl's
      output](#nested-value-arguments-from-an-impls-output) and [with no
      call](#nested-value-arguments-with-no-call). Add patterns to
      `#nested_expressions_flatten`, as [decided](#decisions). Once the rule is
      checked everywhere, take `#nested_expressions_flatten` out of Checks left
      for later in `compiler/README.md`.
- [x] Value arguments, as [decided](#decisions): [literal offsets on the left of
      a subtraction](#literal-offsets-on-the-left-of-a-subtraction), names that
      cancel, and what the spec says of [parameters that a call gives
      nothing](#parameters-that-a-call-gives-nothing).
- [x] [Expressions in a bound](#expressions-in-a-bound), and [in an
      impl's input](#an-expression-in-an-impls-input). Take
      `#bound_value_arguments` and `#impl_value_arguments` out of the same
      sentence there. The step that takes out its last rule deletes it.
- [x] [An alias nested in itself](#an-alias-nested-in-itself).
- [x] [A value that does not fit its kind](#a-value-that-does-not-fit-its-kind).
      Take `#value_argument_fits_kind` out of that sentence too.
- [x] [A subtraction that no bound proves
      safe](#a-subtraction-that-no-bound-proves-safe). Take
      `#subtraction_needs_bound` and `#no_subtraction_in_headers` out of Checks
      left for later in `compiler/README.md`.
- [x] [A name after given that is no
      parameter](#a-name-after-given-that-is-no-parameter).
- [x] [The supertraits of an impl](#the-supertraits-of-an-impl). Take
      `#supertraits_required` and the sentence on it out of Checks left for
      later in `compiler/README.md`.
- [x] A call of a let-bound generic fn, with [some type
      arguments](#some-type-arguments-for-a-let-bound-generic-fn) and with
      [named arguments](#named-arguments-for-a-let-bound-generic-fn).
- [x] [A let-bound generic fn that its bounds
      settle](#a-let-bound-generic-fn-that-its-bounds-settle).
- [x] [When two lists of bounds are the
      same](#when-two-lists-of-bounds-are-the-same).
- [x] [An expression is at most itself](#an-expression-is-at-most-itself).
- [x] [An alias that does not reach
      itself](#an-alias-that-does-not-reach-itself).
- [x] [Advice that drops type arguments](#advice-that-drops-type-arguments).
- [x] [Bounds that another bound implies](#bounds-that-another-bound-implies).
      Make the reason at `#forall_bounds` a `why:`, since the owner confirmed
      it.
- [x] [Every supertrait of an impl](#every-supertrait-of-an-impl). Take the
      sentence on it out of Checks left for later in `compiler/README.md`.
- [x] [Supertraits that are not bare, or go in a
      cycle](#supertraits-that-are-not-bare-or-go-in-a-cycle). Take
      `#supertrait_bare_parameters` and `#supertrait_cycles` out of the same
      list there.
- [x] [A main that is no fn literal](#a-main-that-is-no-fn-literal).
- [x] [Lt or Le outside a bound](#lt-or-le-outside-a-bound).
- [x] [Brackets around a type that takes no
      arguments](#brackets-around-a-type-that-takes-no-arguments).
- [x] [As given, when nobody gave it](#as-given-when-nobody-gave-it).
- [x] [A second report for an open value
      parameter](#a-second-report-for-an-open-value-parameter), and other second
      reports of a call.
- [x] [A second report for a branch, a bracket or a
      signature](#a-second-report-for-a-branch-a-bracket-or-a-signature).
- [x] [A bare variant whose type argument is
      missing](#a-bare-variant-whose-type-argument-is-missing).
- [x] [A supertrait that names no
      parameter](#a-supertrait-that-names-no-parameter).
      Take the sentence on it out of `compiler/README.md`.
- [x] [A local or a type parameter named Lt or
      Le](#a-local-or-a-type-parameter-named-lt-or-le).
- [x] [Other brackets that add nothing in a
      type](#other-brackets-that-add-nothing-in-a-type).
- [x] [Errors in a project with no
      examples](#errors-in-a-project-with-no-examples), and those that passing
      examples hide.
- [x] What only the spec has to say: [type arguments for a parameter of a
      generic type](#type-arguments-for-a-parameter-of-a-generic-type), and as
      open questions with their rows in the roadmap, [the names in a type
      argument](#the-names-in-a-type-argument) and [an entry that needs an
      expression in a bound](#an-entry-that-needs-an-expression-in-a-bound).
      And three decisions of 2026-12-24: the reason at
      `#supertrait_bare_parameters`, "not a fn literal" at
      `#define_dependencies`, and the exception at `#shadowing`.
- [x] [Advice that only an uncalled variant
      suggests](#advice-that-only-an-uncalled-variant-suggests), and the
      sentence at `#uncalled_variant` on which bare variants it covers, as
      [decided](#decisions).
- [x] [A prefix with a prelude name](#a-prefix-with-a-prelude-name).
- [x] [The order of an impl's reports](#the-order-of-an-impls-reports).
- [ ] Delete this todo with its `docs/TODO.md` row and its row in the roadmap.

## Files

- `compiler/check/src/typeck/call.rs`, `compiler/check/src/typeck/expr.rs`,
  `compiler/check/src/typeck/items.rs`, `compiler/check/src/typeck/lookup.rs`,
  `compiler/check/src/typeck/mod.rs`, `compiler/check/src/typeck/pat.rs`,
  `compiler/check/src/mono.rs`,
  `compiler/check/src/growth.rs`, `compiler/check/src/ir.rs`,
  `compiler/check/src/deps.rs`, `compiler/check/src/ty.rs`,
  `compiler/check/src/resolve.rs`, `compiler/check/src/lib.rs`,
  `compiler/check/src/examples.rs`
- `compiler/syntax/src/parser.rs`, `compiler/syntax/src/ast.rs`, and tests in
  `compiler/syntax/tests/`
- `compiler/eval/src/text.rs`, `compiler/eval/src/interp.rs`,
  `compiler/eval/src/lib.rs`, `compiler/eval/src/examples.rs`
- `compiler/tsym/src/main.rs`, `compiler/tsym/tests/cli.rs` and
  `compiler/syntax/src/project.rs`, for the errors that `tsym test` reports
- Tests in `compiler/check/tests/` and `compiler/eval/tests/`
- `README.md` and `compiler/README.md`
- `spec/generics.tscd`, for what uses a generic function as a value, for a
  header with no parameters, for brackets that add nothing in a type and for a
  type parameter named Lt or Le, `spec/lexical.tscd`, for one example that had
  such brackets, and `spec/conventions.tscd`, for examples that are only one
- `spec/types.tscd`, for the kinds in a forall list
- `spec/declarations.tscd`, for a default that builds its own type, for an
  alias in an impl's input, for an alias's forall list, for a value that an
  alias hides, for an alias that its own bounds do not reach, for what may not
  be named Lt or Le, and for which bare variants are `uncalled_variant`
- `spec/canonical-text.tscd`, for a fn in a generic type's default, and for a fn
  whose type holds a generic one
- `spec/value-parameters.tscd`, for nested value arguments in a pattern, literal
  offsets, names that cancel, the parameters that a call counts, where an
  expression may appear, where a value that does not fit is an error, where a
  subtraction is proved, that an expression is at most itself, where Lt and Le
  stand, and where a value argument has [ ]
- `spec/traits.tscd`, for an expression in a bound, for a name after given, and
  for a supertrait that names no parameter
- `spec/programs.tscd` and `spec/doc-comments.tscd`, for what main may be, and
  the first also for the errors that `tsym test` reports, and for a prefix with
  a prelude name
- `spec/patterns.tscd`, for the name before @, and `spec/builtins.tscd`, for one
  example's message
- `docs/roadmap.md`, for the rows of the open questions

## Open questions

None.

## Notes

- 2026-12-22, starting point: found while fixing the older bugs of the front
  end, whose todo is closed and deleted. Each is older than that work. The owner
  chose a todo of its own for them, with their programs written here.
- 2026-12-22, a `recur` whose value is dropped: `(do (recur 5) 7)` in a fn with
  two parameters was taken for a bug of the same kind as [a generic fn whose
  value is dropped](#a-generic-fn-whose-value-is-dropped). It is none: a recur
  may leave out trailing parameters, which keep their values
  (`#recur_arguments`), and outside tail position it only warns
  (`#recur_not_tail`), as does the i32 that is dropped (`#do_discards`). No lint
  is built yet.
- 2026-12-22, the text of a fn whose type holds a generic one: Inferred: it has
  the names of the fn's own literal (mirrors `#text_describes_value`,
  `#generic_fn_text`).
- 2026-12-22, calls of a let-bound generic fn: Inferred: fixed with the older
  bugs, since a generic fn's own name is called by the same code (mirrors
  `apply` for a define). A wrong argument is now reported with the
  parameter's name, as for a define: "expected a u8 for x", not "for argument 1
  of f".
- 2026-12-22, where a pattern reports a nested value argument: considered (a) at
  the pattern that reads the field, and (b) at the type, where it is written,
  for any field that it leaves nested. Chose (a): a pattern and a field read
  then agree (`#accessor_functions`), and (b) refuses programs that never use
  the field. It is any pattern other than `_`, not only a binding, since one
  such as `(array x ..)` works with the nested length too.
- 2026-12-22, a generic fn literal called where it is written: Inferred: it is
  instantiated as a let's is (mirrors `fill_copies` in `mono.rs`,
  `#monomorphization`). Considered a hidden let around the call, and a second
  way to make copies for a literal with no name. Chose one way for both, with
  the literal as the key: a hidden let has no name for messages.
- 2026-12-22, names in such a call: Inferred: it takes no named arguments and
  leaves out no default, generic or not (mirrors `#names_known_at_call`).
- 2026-12-22, type parameters that such a call leaves open: Inferred: the
  message says to bind the fn first (mirrors the example of `#dot_left_side` in
  `spec/generics.tscd`).
- 2026-12-22, growth through such a call: Inferred: a literal with a name of its
  own is reported by it, and one without as the generic fn around it (mirrors
  how the growth graph names a let; the wording is `#open_diagnostic_wording`).
- 2026-12-22, the spec on such a call: Inferred: `#generic_functions` gets an
  example and no new rule (mirrors the examples of `apply` there).
- 2026-12-22, the guard of a ditto arm: a let-bound generic fn in it whose
  default reads what the pattern binds crashed the interpreter. Found and fixed
  with the step above.
- 2026-12-22, a field default that builds its own type: considered (a) a hidden
  fn for each default, (b) a table of default expressions with ids of their own,
  and (c) one fn for each constructor, whose parameters have the defaults.
  Inferred: (a), one instance for each set of the type's arguments (mirrors
  `define_instance` in `mono.rs`, `#monomorphization`). (b) needs a second kind
  of copy everywhere, and its own stack check. (c) makes copies of defaults that
  no call fills in, which may have no end.
- 2026-12-22, what tells the copies of defaults apart: Inferred: the type, the
  variant, the field and the type arguments (mirrors `Code::Default` in
  `growth.rs`).
- 2026-12-22, defaults in the dependency graph: Inferred: each copy has a node
  of its own, even for a struct with no parameters, and a cycle through it names
  the struct (mirrors "cycle DEFAULT -> Config -> DEFAULT" in
  `compiler/check/tests/deps.rs`, `#method_dependencies`). With one node for all
  defaults of a struct, a call that fills in one would use the methods of all.
- 2026-12-22, a default that runs out of stack: found with the step above, and
  fixed in it. Inferred: the panic is at the constructor call (mirrors
  `call_fn` in `interp.rs`, `#resource_panics`).
- 2026-12-22, the spec on such a default: Inferred: `#struct_construction` gets
  two examples and no new rule (mirrors the example of a generic fn called
  directly in `spec/generics.tscd`).
- 2026-12-22, the text of a fn in a generic type's default: Inferred: the
  parameters of the struct or enum are one group, in the order of its header,
  value parameters included, before the groups of the generic fns inside the
  default (mirrors `#function_text_form`, and the trait's types in
  `check_trait_bodies`). A type with no parameters adds no group (mirrors
  `fn_literal` in `typeck/expr.rs`).
- 2026-12-22, the spec on such a text: Inferred: `#function_text` gets an
  example and no new rule (mirrors the examples of `#struct_construction`).
- 2026-12-22, a missing bound in a default: Inferred: an output that was written
  is shown (mirrors the same call in a generic fn, `#lookup_by_inputs`).
- 2026-12-22, a second report for one mistake: found with the step above, and
  left. With `xs` an `[Array u8 (+ N 1)]`, a call that leaves N open says
  "nothing settles N", then also "expected an [Array u8 (+ 1 N)] for xs, found
  an [Array u8 (+ 1 N)]". `apply` puts an error type in place of a type
  parameter that is left open, which stops the second report, but it has none
  to put for a value parameter. Every generic callee did this but one: a
  constructor in a default of its own type. It now does so too.
- 2026-12-22, how the text gets a fn's own type: considered (a) working it out
  from what the value refers to, (b) a type in each function value, (c) putting
  the literal's type in the places that the fn passes through, and (d) fixed
  names in every type. Inferred: (a) (mirrors Types at run time in
  `compiler/README.md`). (b) puts a type in a value, which that decision rules
  out. (c) can't work, since one parameter gets many functions. (d) drops the
  names that the author gave (`#generic_fn_text`).
- 2026-12-22, the names of a trait's method: considered those of the trait's
  declaration, since the path is the trait's, and those of the fn literal that
  runs, the impl's or the trait's own body. Inferred: the literal's (mirrors a
  captured generic method in `a_captured_generic_fn_is_written` in
  `compiler/eval/tests/text.rs`). One rule then covers all fns. Cost accepted:
  one method at two types may differ in these names, but those are two
  functions.
- 2026-12-22, the names of a function with no fn literal: Inferred: a
  constructor, an accessor, a built-in and an intrinsic method have those of
  their declaration (mirrors `#builtin_function_text`).
- 2026-12-22, the names of a shared field's accessor: each variant declares the
  field, and may name the type parameters inside its type otherwise. It had the
  last variant's names, which no rule said. Inferred: it has the first
  variant's, and `#text_describes_value` says so (mirrors `func` in
  `compiler/eval/src/text.rs`, which reads the field's name from the first
  variant).
- 2026-12-22, the spec on these names: Inferred: `#text_describes_value` says
  whose they are, with an example, since no rule did and two compilers must
  agree (mirrors `#alias_canonical_text`, which says it for aliases).
- 2026-12-22, where a generic function is checked: considered (a) a call of
  `settled` at each place that takes a value, and (b) one in `expr`, which every
  such place calls. Chose (b): (a) needs seven more calls, and the next form
  would forget its own.
- 2026-12-22, a generic fn whose value is dropped: Inferred: it is an error, not
  only a warning (mirrors `#open_generic_function_values`, "every use needs
  them").
- 2026-12-22, a generic fn literal that its bounds settle: the first fix for
  literals refused it, though it ran before in some places. Inferred: it is a
  value, with the errors that a define's fn has for its bounds (mirrors
  `func_value` in `typeck/expr.rs`, `#unsettled_type_parameter`, "every type
  argument that no dependency settles").
- 2026-12-22, a do, an if or a match in the callee's place: Inferred: what it
  gives is used as a value, so it is not the generic fn that is called (mirrors
  `#names_known_at_call`, "a fn literal called directly").
- 2026-12-22, a call that gives a generic fn, called right away: Inferred: the
  arguments settle it, as in `({make} 1_u8)` (mirrors
  `#type_parameters_per_call`, and a parameter that is called). It never runs,
  since `make` can't return one.
- 2026-12-22, how many reports: Inferred: one for each name or literal, and none
  for the do, if or match around it (mirrors the arms in `match_expr`).
- 2026-12-22, the advice for such a value: Inferred: a literal is to be bound
  first (mirrors `unsettled_message`, and the example of `#dot_left_side` in
  `spec/generics.tscd`). For a call's result that is no help, so it says to give
  type arguments where the function is named. The wording is
  `#open_diagnostic_wording`.
- 2026-12-22, a generic function as an argument of a call that is wrong itself:
  Inferred: both are reported (mirrors `args_only` in `typeck/call.rs`, which
  checks the arguments).
- 2026-12-22, a pinned generic name: Inferred: it keeps its message, since a
  pattern takes no type arguments (mirrors `#no_pattern_type_arguments`).
- 2026-12-22, the spec's own examples: many are only a generic function, a name
  such as `first_or` or a fn literal, with a type, "ok" or an error of their
  own. As an item of main's do, each would also have the error of
  `#unsettled_type_parameter`. Inferred: that error is not shown for them
  (mirrors the warnings that `#examples_are_fragments` does not show, which now
  says so). At first only `type:` in `#example_outcomes` was made looser, which
  left out most of them.
- 2026-12-22, when two generic function types are the same: Inferred: the kind
  and the order of the parameters are part of the type, and their names are not
  (mirrors `#type_argument_order`, `#parameter_kind_errors` and the example of
  `measure` at `#text_describes_value`). `#generic_function_type` says so now,
  since no rule did. It says nothing of the bounds: see [when two lists of
  bounds are the same](#when-two-lists-of-bounds-are-the-same).
- 2026-12-22, where a parameter's kind is kept: considered (a) beside each
  parameter in a forall list, (b) in the table of parameters, which `same` would
  then take, and (c) in the parameter's id. Inferred: (c) (mirrors
  `ValOp::kind`). (a) changes every list of parameters, and (b) some 25 calls
  that have no use for the table.
- 2026-12-22, an impl's entry whose kinds differ from the method's: Inferred: it
  is the error of any other type that differs (mirrors `#impl_method_types`).
- 2026-12-22, how nested values are checked: considered (a) one check in `expr`,
  as for a generic function, and (b) a check at each place that fills in
  parameters. Chose (b): (a) sees only the types of expressions, not those of a
  call's parameters or of an impl's outputs, and in `b.xs.0` the error is in the
  middle of a name.
- 2026-12-22, an operand that is an expression: Inferred: it follows the other
  rules of the normal form, so `(+ (max N 3) 0)` is `(max N 3)` (mirrors
  `#normal_form`). `#nested_expressions_flatten` says so now.
- 2026-12-22, the steps of a field read: Inferred: each one counts, so
  `o.p.second` is an error at `o.p` if the type of `p` is nested (mirrors
  `#accessor_functions`, and the rule for patterns).
- 2026-12-22, patterns on a nested field: Inferred: a constructor or box pattern
  is an error whatever is inside it, and so is `x @ _` (mirrors "any pattern
  other than `_`", as [decided](#decisions)).
- 2026-12-22, a generic function used as a value: Inferred: the types of its
  parameters count, not only its output (mirrors `#nested_expressions_flatten`,
  "where the parameters are filled in").
- 2026-12-22, a call's parameter whose type is nested: Inferred: one error for
  the call, "cannot be one expression", and the argument is not compared with it
  (mirrors a nested result in `apply`).
- 2026-12-22, an impl's output that only a bound of another impl reads:
  Inferred: it counts, though the outer impl may give one expression again
  (mirrors `#nested_expressions_flatten`, "in an impl's output read off at
  lookup", and its example `(head (rest (append xs ys)))`, where an inner result
  counts). This refuses programs that ran. With the impls of [the
  bug](#nested-value-arguments-from-an-impls-output), this one printed `5`:

  ```
  (struct [Z T] |inner : T|)
  (impl [forall T (N : usize) with [Leng T N] [Lt 0 N]] [Leng [Z T] (- N 1)])
  (define b = {fn [forall T (M : usize) with [Leng T M]] |x : T -> usize|
      (size (Z inner = (W inner = (V inner = x))))})
  (define main = {fn |-> Unit| (print (to_string (b 1_u8)))})
  ```

  The W gives `(+ (max M 3) 1)`, which is the error. The Z would take the 1 off
  again.
- 2026-12-22, an impl whose bound reads a nested output: Inferred: it is passed
  over, since another impl may hold, and is named only if none does (mirrors
  `#several_headers_match`).
- 2026-12-22, an impl's entry whose type the header leaves nested: Inferred: the
  error is at the entry. A method of the trait that the impl leaves out has it
  only where it is called (mirrors the rule for patterns: where it is used).
- 2026-12-22, the category of these errors: Inferred: `type` everywhere, for
  lookup too (mirrors the error for a call's result).
- 2026-12-22, a type with an error in an alias, a bound or a header: Inferred: a
  parameter that it does not show is not reported as missing (mirrors
  "an error is reported where it is" in `typeck/lookup.rs`).
- 2026-12-22, a max of zeros: the commit that ended the step on nested values,
  66ad300, says that no valid program is newly refused. That was wrong. The
  compiler dropped each 0 of a `max`, also when nothing else was left, so
  `(max 0 0)` was a `max` with no operands and not 0 (`#normal_form`). That is
  older: such a type did not equal one with a 0, and `value_of` crashed the
  interpreter there. But since the step, a sum over it was refused as nested,
  such as the field `xs` of what a function gives for two empty arrays, with
  the output `[Bx (max N M)]`. The 1117 programs compared had no such `max`.
  The other operators were right: a sum of zeros, an `and` of trues and an `or`
  of falses.
- 2026-12-22, a second report for an error inside a type: found with the step on
  nested values, and older. Only a type that is an error as a whole fitted any
  other, so `(let w : [List [Array u8]] = (list (array 1_u8)))` also said
  "expected a [List ?]". Considered (a) comparing no type with an error in it,
  as a call does for a parameter, and (b) letting only the part with the error
  fit anything. Inferred: (b) (mirrors `match_in` in `ty.rs`, where an error
  settles nothing, wherever it is). (a) loses a second mistake, such as a u8
  where that list is expected. A type parameter that a call leaves open is an
  error in its result too, so that has one report now as well. What a call says
  of an open value parameter is another matter, noted above. It has a step of
  its own.
- 2026-12-22, what stands for two types that fit, one with an error inside: of
  two branches, arms, items or arguments, the second type took the place of the
  first. That lost what only the first said, so `(list a nope 5_u8)` with a
  `[List [Array u8]]` for `a` no longer said that a u8 is no such list, and a
  Never as the second made a `[List Never]`. Considered (a) taking the second
  only if it has no error, and (b) taking from each the part that is no error.
  Inferred: (b), in `merge` in `ty.rs` (mirrors `match_in` there): (a) loses the
  u8 of a `[Pair u8 [Array u8]]` beside a `[Pair [Array u8] u8]`. A Never
  changes nothing (`#never_fits_anywhere`), and a type that is an error as a
  whole gives way to any other. So a third that differs from what the two say
  together is reported, also after a first that is an error, as in
  `(list nope 1_u8 "s")`, which was not reported before.
- 2026-12-22, parameters that a call gives nothing: considered (a) that they do
  not count, (b) that they do, and (c) that a copied field does and a left-out
  parameter does not. Chose (a): `..` in a pattern does not read a field either,
  and with (b) or (c) nothing could change `n` in a `[Bn (max M 3)]`.
- 2026-12-22, literal offsets on the left: considered (a) refusing them, with a
  line in the spec, and (b) combining them. Chose (b): the rule already says
  that a result is flattened when it fits in one expression.
- 2026-12-22, two lists of bounds: considered (a) an open question of the spec,
  (b) that order and repeats count, as in the compiler now, and (c) comparing
  them as sets. Chose (c).
- 2026-12-22, the names in a type argument: considered (a) leaving it open past
  1.0, (b) fixed names by position, and (c) the names of the place. Chose (a):
  it matters only once a generic function can be passed.
- 2026-12-22, seven steps added: the bugs that the reviews of the steps found,
  and what the answers to the open questions ask for.
- 2026-12-22, the reason at `#generic_function_type` for what is part of the
  type: confirmed by the owner, so it is a `why:` line now.
- 2026-12-22, how far literal offsets combine: Inferred: also where they cancel
  on both sides of a `-`, as in `(- (+ N 1) (+ M 1))`, which is `(- N M)`, and
  where a name is added again, as in `(- 9 (- 3 N))`, which is `(+ N 6)`
  (mirrors the decision, and "flattened when it fits in one expression" at
  `#nested_expressions_flatten`).
- 2026-12-22, a literal too large to write: Inferred: `(+ (- 8 N) 4294967295)`
  stays an error (mirrors the reason at `#nested_expressions_flatten`, "every
  result can still be written in a signature").
- 2026-12-22, a result below 0 whatever its parameters are: Inferred: it does
  not fit its kind, and is no missing bound, since none would help (mirrors
  `(- 2 5)` at `#value_argument_fits_kind`). Until [that
  step](#a-value-that-does-not-fit-its-kind) its message was that it cannot be
  one expression.
- 2026-12-22, whether flattening hides an underflow: `(+ (- 8 N) 1)` at N = 9 is
  0, though `(- 8 N)` is below 0. Inferred: the spec needs no rule for it
  (mirrors `(+ (- N 1) 1)`, which was N already). The inner subtraction needs
  its own bound where it is written (`#subtraction_needs_bound`), which the call
  fails, and the outer one is the same number as before.
- 2026-12-22, names that cancel: considered (a) that a name that is added and
  then subtracted cancels, (b) that it stays an error, with a line in the spec,
  and (c) leaving it open past 1.0. Chose (a).
- 2026-12-22, what cancels: Inferred: an expression does too, as in
  `(- (+ (max N 3) 1) (max N 3))`, which is 1 (mirrors `(- N N)` at
  `#normal_form`, which held for an expression already). Each cancels once for
  each time that it is subtracted: `(- (+ N N) N)` is N.
- 2026-12-22, whether cancelling hides an underflow: no more than an offset
  does. At N = 9, `(+ (- 8 N) N)` is still 8, but the bound that `(- 8 N)` needs
  where it is written fails at the call, and a test keeps that. Of two valid
  operands, the result is below 0 exactly where it was before.
- 2026-12-22, two steps added: the check of a subtraction, and the panic on a
  name after given. The review of the step on literal offsets found both. For
  the first, considered (a) a step here, (b) a todo of its own, and (c) only a
  line in `compiler/README.md`. The owner chose (a): that step let more wrong
  programs through the gap.
- 2026-12-22, an impl whose header fails: each error in it was reported twice,
  as in `(impl [Lt 5 3])`, since the failure was not kept and the impl was read
  again. Found with the step on bounds, and fixed in a commit of its own.
  Inferred: an impl is read once (mirrors `alias` in `typeck/items.rs`, which
  keeps a failure).
- 2026-12-22, what counts as an expression in a bound: considered (a) what is
  left in normal form, and (b) what is written. Inferred: (a), so
  `[Le N (+ 2 3)]` is fine (mirrors `#normal_form`, and the check of Lt and Le
  before). The reason of `#bound_value_arguments`, that lookup sees only
  literals and parameters, holds for it too. (b) would mirror `#flat_operands`.
  `#where_expressions_appear` says so, and the owner confirmed that reason, so
  it is a `why:` line now.
- 2026-12-22, a bound's outputs: Inferred: they hold no expression either
  (mirrors `#bound_value_arguments`, which names no position, while
  `#impl_value_arguments` names the inputs).
- 2026-12-22, an alias that puts an expression in a bound: Inferred: the error
  is at the use, unless the alias's own bound has it (mirrors
  `#alias_value_flattening`).
- 2026-12-22, a bound that a call, a field or a pattern fills in: Inferred: it
  is no error, since nothing is written there (mirrors `#goals_at_call`). With
  `(struct [H (N : usize)] |g : [[forall U with [Leng U N]] U -> u8]|)`, an
  `[H (+ M 1)]` is fine.
- 2026-12-22, how many reports: Inferred: one for each argument of a bound or a
  header, with the first expression in it (mirrors the check of Lt and Le
  before). What follows from it has none (mirrors `flat` in `typeck/call.rs`,
  which leaves an error type).
- 2026-12-22, an impl that has such an error: Inferred: it gives way to any
  other impl that proves the goal (mirrors `#several_headers_match`). At first
  an impl whose bound only such an impl could prove was still taken before a
  later one that held, which gave a second, wrong report. It gives way too now,
  however many impls are between them.
- 2026-12-22, an error in a bound's output: it may hide what the bound settles.
  Inferred: a parameter that no other output shows is not reported as missing
  (mirrors `alias` in `typeck/items.rs`, which passes over what an error may
  hide). This also ends an older second report, of U in `[Open T Missing]`.
- 2026-12-22, where an expression may appear: Inferred:
  `#where_expressions_appear` names an annotation and an alias's expansion too,
  which it had left out (mirrors `Over` at `#type_aliases`).
- 2026-12-22, an entry that needs an expression in a bound: considered (a)
  keeping the rule, with an open question of the spec past 1.0, and (b) letting
  an entry's bound hold what the header's output gives. Chose (a): allowing it
  later breaks no program.
- 2026-12-22, an alias nested in itself: considered (a) new parameters at each
  use of an alias, (b) new ones in each comparison, and (c) an index by depth
  in place of a parameter's id. Chose (b): (a) misses the copies that no alias
  makes, and (c) changes everything that opens a list. Inferred: the comparison
  makes the parameters (mirrors `apart` in `typeck/call.rs`, which gives a call
  its own).
- 2026-12-22, whether the nested alias is an error itself: Inferred: no. Written
  out with its names, `[P [P u8]]` would reuse T (`#no_reused_type_parameters`),
  but the names in a list are no part of the type (mirrors
  `#generic_function_type`). `[P T]` in a fn with a T of its own stays fine for
  the same reason. `#alias_expansion` says so, with examples (mirrors
  `#alias_value_flattening`, which says what a use of an alias does).
- 2026-12-22, an error that can't be filled in without a capture: Inferred: it
  stays, with the others under the same forall list (mirrors `fits` in `ty.rs`:
  an error fits everywhere). At first they stayed whenever the list of the
  second type could not take the parameters of the first, which lost the report
  of a third type that differs. The first takes those of the second then, so
  they stay only if neither can take the other's.
- 2026-12-22, two types with one text: considered (a) leaving it open with the
  question on [the names in a type argument](#the-names-in-a-type-argument), (b)
  renaming the inner parameter in text and messages, and (c) making such a use
  of an alias an error. Inferred: (a), so nothing changes in the text (mirrors
  the decision on the names in a type argument). (c) would refuse `[P [P u8]]`
  too.
- 2026-12-23, where a value that does not fit is an error: Inferred: where one
  that stays nested is, so a field that nothing reads, a parameter that a call
  leaves out and a field that `..source` copies are none (mirrors the decision
  on patterns, `#nested_expressions_flatten`). `#value_argument_fits_kind` says
  so now.
- 2026-12-23, a value with parameters left in it: Inferred: it is this error if
  it fits for none of their values, since no bound can help (mirrors `(- 2 5)`
  at `#value_argument_fits_kind`). One that fits for some is
  `#subtraction_needs_bound` or `#sum_overflow`.
- 2026-12-23, a value that an alias hides: considered (a) an alias that keeps
  its expansion as written until its parameters are filled in, and (b) a list of
  the expressions that it writes, beside the flat expansion. Inferred: (b), and
  the error is at the use (mirrors `#alias_is_expansion`). With (a), values
  would not be in normal form, which all of `ty.rs` counts on.
- 2026-12-23, an alias that writes a subtraction: Inferred: its definition is no
  error, and each use is checked (mirrors `#alias_is_expansion`;
  `#no_subtraction_in_headers` speaks of fields).
- 2026-12-23, an error of an alias's own: Inferred: a use does not repeat it, so
  the values that the wrong part writes are not kept (mirrors
  `#alias_value_flattening`, and "an error is reported where it is" in
  `typeck/lookup.rs`).
- 2026-12-23, a call whose bound fails, and whose types then do not fit:
  Inferred: only the bound is reported, since it is why (mirrors
  `a_name_that_cancels_still_needs_its_bound` in
  `compiler/check/tests/types.rs`).
- 2026-12-23, the words of these errors: Inferred: "underflows" and "overflows",
  also for a value that is written out, which had others (mirrors the examples
  of `#value_argument_fits_kind` and `#sum_overflow`; the wording is
  `#open_diagnostic_wording`). A sum that may fit but whose literal is too large
  to write stays "cannot be one expression" (mirrors the note of 2026-12-22 on
  such a literal).
- 2026-12-23, an impl's output in a copy: Inferred: lookup leaves a sum that
  overflows there as it was, and only the type pass refuses one (mirrors
  `#sum_overflow` in Checks left for later). Otherwise the message would be that
  no impl runs the method.
- 2026-12-23, a wrong value in a bound or a header: Inferred: it is an error
  type there, and the rest still counts (mirrors `without_expressions` in
  `ty.rs`). A type can't hold one, since an array's length is always a value.
- 2026-12-23, which impl a copy takes: the goal alone does not settle it. For
  one goal, a concrete call passes over an impl whose sum overflows, while a
  generic body takes that impl, since the sum fits for some N, and overflows
  only in the copy. Considered (a) the first impl whose sums all fit, and if
  there is none, the first that holds, (b) the same, but only an impl that gives
  the outputs that the type pass found, which the goal has, and (c) keeping the
  type pass's choice beside each call. Inferred: (b), so that a copy has the
  types that its body was checked with (mirrors `#lookup_by_inputs`: a bound
  that names another output does not hold). (a) crashes on a generic body that
  took the impl whose sum overflows. (c) would need the choice for each bound
  too, handed on from call to call.
  Two cases stay, both only in a wrong program: a sum overflows in the copy
  (`#sum_overflow`), or two impls overlap (`#no_overlap`). If two impls give the
  same outputs, the copy may take the other one. If an impl's output is an
  expression, such as `(+ N 1)`, it does not settle the N of a bound, so the
  message may be "no impl runs who here".
- 2026-12-23, a sum that overflows twice in a copy: it counted as nested, so
  lookup refused it, with "no impl runs show2 here". Inferred: it is left alone
  like any other (mirrors the note above on an impl's output in a copy).
- 2026-12-23, a value that does not fit beside a bound that only an impl with an
  error of its own may prove: it has no report at that use until the impl is
  fixed, since the bound does not count as proved. Left as it is: the bound's
  output stays open too, so a report here needs a change in three places, for a
  program that has a report already.
- 2026-12-23, an output in a copy that nothing has settled in full, such as
  `[Array u8 N]` with N open: at first it agreed with any output. So a bound
  that wants an array held for a string, and a later bound settled N: the copy
  ran the wrong impl. Inferred: only what the open parameters stand for is left
  open, and the rest must be the same (mirrors `#lookup_by_inputs`, "names
  another output"). A bound compares once its output is matched, as in the type
  pass.
- 2026-12-23, what the solver proves: Inferred: all the rules of
  `#facts_in_scope`, not only those that a written `-` needs (mirrors that
  entry, "this list is complete"). A `-` that an alias hides, or a goal at a
  call, can have any of the operators in it. A true goal that no rule reaches
  stays unproved, such as `[Le (+ N M) (+ N L)]` with `[Le M L]`.
- 2026-12-23, where a `-` is proved: Inferred: where it is written, and where an
  alias that writes it is used, but not again at a call that fills it in
  (mirrors `#checked_once`, `#goals_at_call`). The callee's bound is a goal
  there, and what proves it also proves the filled-in `-`.
- 2026-12-23, what counts as a `-`: Inferred: the normal form, so `(- N N)` and
  `(- N 0)` need no bound (mirrors `#where_expressions_appear`). The range of
  its kind proves `(- 4294967295 N)`, also in a type header, where no bound can.
- 2026-12-23, a `-` in a field's function type: Inferred: that type's own list
  proves it, and in a field's default the list of a fn inside it (mirrors the
  reason in `#no_subtraction_in_headers`, which is that a header has no bounds).
  The default itself is like a field, with the same words.
- 2026-12-23, the facts for a trait's method: Inferred: the supertraits of the
  trait, in its signature too (mirrors `#method_is_generic`,
  `#supertraits_implied`). They are known before the methods are read, so two
  traits whose methods name each other both have them.
- 2026-12-23, the facts for a bound: Inferred: its whole list, also the bounds
  after it (mirrors `#facts_in_scope`, "every forall list in scope").
- 2026-12-23, a `-` in an alias that no use can prove: it stands under a forall
  list of the alias's own, and no parameter of the alias is in it or in that
  list's bounds, as in `T1` in `compiler/check/tests/types.rs`. Inferred: it is
  an error of the alias, and a use has none (mirrors the note above on an error
  of an alias's own). What the alias's own list proves is proved for all uses
  (mirrors `[Wf 3]` in the same file). If a parameter of the alias is only in
  the bounds, each use has the error, though none may be able to prove it.
- 2026-12-23, what follows from a `-` that is not proved: Inferred: it leaves an
  error type, so its type has no more reports (mirrors `lower_val` for a value
  that underflows).
- 2026-12-23, the bound that the message suggests: Inferred: none is suggested
  where it would hold an expression, or a parameter that has no name at the use
  of an alias. Then the message says which goal is not proved (mirrors
  `#bound_value_arguments`). The category is `type` (mirrors `value_error` in
  `typeck/call.rs`).
- 2026-12-23, three steps added: the review of the check of a subtraction found
  an expression that is at most itself and an alias that does not reach itself,
  and the plan of it the supertraits of an impl. For the supertraits, considered
  a step here, only the line in `compiler/README.md`, and a todo with the
  coherence checks. The owner chose steps here for all three, and to add the
  rule on an expression to the spec.
- 2026-12-23, a header with brackets and no parameters: `(trait [Pad])`,
  `(struct [S] |a : u8|)`, `(enum [E] A)` and `(type [S] = u8)` were accepted,
  though a header declares one or more parameters (`#type_header`,
  `#trait_header`). The plan of the step on a name after given found it.
  Considered refusing it here, a step of its own, and only a line in
  `compiler/README.md`. The owner chose to refuse it here, since the spec is
  clear.
- 2026-12-23, what follows from such a header: Inferred: nothing is reported. A
  mention of the item stays unresolved, and so does an unbound type in its body,
  which may be a parameter that is missing (mirrors a variant that its enum does
  not have, in `resolve_name` in `compiler/check/src/resolve.rs`). One report is
  left, which any operand with an error gives, whatever the error, and which is
  older: in `(+ s.a 1)` the literal alone settles the type, so "found an i32"
  stands beside it where a u8 is expected. That is no second report: the 1 is an
  i32 whatever `s.a` is (`#literal_argument_types`), so it is a mistake of its
  own.
- 2026-12-23, a bound with an error, such as one on a trait that is not bound: a
  call then said "nothing settles M" of a parameter that the bound might settle.
  Found where the trait's header has no parameters, and older than this todo.
  Inferred: the bound stays in the list, and a goal for it is neither proved nor
  reported (mirrors `Proof::Meant` in `typeck/lookup.rs`, for an impl with an
  error of its own). An unbound name for a value parameter has one report too
  (mirrors `lower_ty` for an unbound type).
- 2026-12-23, a name after given that is no parameter: Inferred: it is reported
  at each place, and never as named twice (mirrors `resolve_name` in
  `compiler/check/src/resolve.rs`). Each repeat of a parameter is reported too
  (mirrors `declare_param` in `typeck/mod.rs`).
- 2026-12-23, the order of the inputs: Inferred: it is not checked where a name
  is no parameter, or the header has a name twice, since either may be why it
  looks wrong (mirrors `check_impl_entries` in `typeck/items.rs`, where an error
  in the header leaves what follows unknown). That given names every parameter
  is still said beside such a name, as it is wrong whatever that name means.
- 2026-12-23, a trait whose given is wrong: considered a guess at its inputs, as
  before, and none. Inferred: none, so a goal of it is neither proved nor
  reported (mirrors `ImplInfo::refused` and `Proof::Meant`). Any guess gives
  false reports for some program. Where a name is only written twice, the inputs
  are known, and a goal has its reports.
- 2026-12-23, a trait whose header has no brackets: Inferred: it has only the
  report of the parser, and a use of it none (mirrors a header with brackets and
  no parameters).
- 2026-12-23, a second given: Inferred: its message is "a trait has at most one
  given" (mirrors the words of `#given_list`). It was "given comes before with",
  also where there is no with.
- 2026-12-23, a goal that a wrong bound in scope may have been meant to prove,
  as the `[PartialEq T]` of a bound `[Key T]` where Key's header has no
  parameters: it had a second report, "no [PartialEq T] bound". The review of
  the step on a name after given found it, and the same for any wrong bound,
  which is older. Inferred: where nothing else proves such a goal, it is neither
  proved nor reported, if it or what it needs names a parameter that the bound
  may be about (mirrors `Proof::Meant` in `typeck/lookup.rs`). A supertrait with
  an error counts as such a bound. The goal that a `-` needs counts as such a
  goal. What is quiet has its report once the bound is right.
- 2026-12-23, which parameters a wrong bound may be about: it was any of its
  forall list. So one mistyped trait, `[Shww T]`, hid that `[Lt 5 N]` is not
  proved for the N beside T. The review of the fixes above found it. Inferred:
  where only the trait is wrong, they are those that the bound names, as it
  proves nothing of the others, whatever trait was meant. Where an argument or
  their number is wrong, or the bound names no parameter, they are any of the
  list too (mirrors `#bound_names`). With `[Le M N]` in scope, a wrong bound on
  M may also be why `[Lt 5 N]` is not proved (mirrors `#facts_in_scope`). A call
  still says nothing of a parameter that nothing settles, whatever a wrong bound
  in the list names. A goal that names two parameters is quiet if a wrong bound
  names one of them.
- 2026-12-23, a bound that is refused though its parts are known: one that holds
  an expression, as `[Lt (+ M 1) N]`, or names no parameter, as `[Shw u8]`. A
  body that counts on it had a second report, and for the last so had its users.
  The same review found it, and it is older. Inferred: it counts as a wrong
  bound too. The first is about the parameters in it, and the last about any of
  its list (mirrors `#bound_value_arguments` and `#bound_names`, whose reports
  say what is wrong).
- 2026-12-23, a function type with a wrong bound: an impl's entry had a second
  report, "tw must be a [[forall U with [? U]] i32 U -> U]", where the bound was
  in the trait's method or in the entry, and a goal on such a type "has no Q
  impl". The review of the step on a name after given found both. Considered a
  comparison that passes over such a bound, only for entries. Inferred: the type
  counts as one that holds an error type, so what depends on it is quiet
  (mirrors `Ty::has_error` for a bound with an error type). Another difference
  in the same entry, or a match on such a type that lacks an arm, has its report
  once the bound is right. A message shows the bound as `?`.
- 2026-12-23, where the supertraits of an impl are checked: Inferred: over all
  impls, once they have been read and before any body (mirrors `run` in
  `typeck/mod.rs`, signatures first). The error is at the header, once for each
  supertrait that fails (mirrors `#supertraits_required`), but two that need the
  same missing goal have one. The impl's own header proves nothing, and is no
  goal on the way (mirrors `#goal_stack`, `#open_structural_cycles`).
- 2026-12-23, the words of these errors: Inferred: "Solid needs [Shape Rod], and
  Rod has no Shape impl", and for an Lt or Le only that it does not hold or is
  not proved (mirrors the examples of `#supertraits_required` and
  `#lt_le_supertraits`). The chain of supertraits is not shown, which
  `#open_diagnostic_wording` leaves open. Another output than the one that
  lookup finds is a `type_mismatch` (mirrors `prove_open` in
  `typeck/lookup.rs`).
- 2026-12-23, an impl whose header has an error: Inferred: it may be the one
  that was meant to prove a goal, so the goal has no report (mirrors
  `ImplInfo::refused` and `Proof::Meant`). If its trait is not bound, or is no
  trait, it may be of any trait with as many parameters. While `[Shape Rodd]` is
  wrong, no type "has no Shape impl", as Rodd may be any of them.
- 2026-12-23, an impl that fails an Lt or Le: Inferred: its uses are quiet, and
  so are those of an impl that counts on it for the same Lt (mirrors the note
  above). Its entries see the Lt as if it held, as the header has the report. A
  missing impl hides nothing else: what is wrong with the entries or the uses is
  still reported.
- 2026-12-23, a supertrait that is wrong in the trait: Inferred: it has no
  report at an impl (mirrors the notes above on wrong bounds). Nor is any
  supertrait checked where a report leaves open what the header was meant to be:
  an input holds an expression, a parameter of the impl does not appear in it,
  or the trait's own header has a name twice.
- 2026-12-23, a parameter whose generic type has a wrong bound: used as a value,
  it had a second report, "nothing settles U; write g [U]". Found with the step
  on a let-bound generic fn that its bounds settle. Inferred: the use has no
  report, since the bound may have been meant to settle U (mirrors a define's
  fn, and `settle_outputs` in `typeck/lookup.rs`). That goes for a wrong type in
  a bound too, for a field, and for what a call gives. A wrong bound that says
  nothing of what is open, as `[Lt (+ N 1) M]`, hides nothing, but only if no
  other bound fails.
- 2026-12-23, a let-bound generic fn used as a value: Inferred: it is settled by
  its bounds, and so is a generic fn's own name (mirrors `func_value` in
  `typeck/expr.rs`, `#unsettled_type_parameter`, `#fn_name_per_call`). A bound
  that fails is reported at each use, not at the let (mirrors
  `#bounds_proved_at_call`).
- 2026-12-23, a parameter, a field or a call's result with a generic type whose
  bounds settle it: Inferred: it is still refused as a value (mirrors the
  decision on type arguments for such a parameter, and
  `#open_generic_function_values`). No generic function can be passed there, so
  no program that runs is refused.
- 2026-12-23, a pinned let-bound generic fn: Inferred: `^c` keeps its message,
  "expected a [u8 -> string] for the pattern" (mirrors `compare_pat`, which
  calls `name_expr`). With a define it is "functions cannot be compared", so it
  is an error in both.
- 2026-12-23, the spec on such a value: Inferred: no example and no rule is
  added, since `#unsettled_type_parameter` names a let already (mirrors the step
  on calls of a let-bound generic fn).
- 2026-12-23, a bound that another one implies: Inferred: it counts, so
  `[Sub T]` and `[Sub T] [Aa T]` make two types, where Sub implies Aa. The
  decision names only the order and the repeats. If it did not count, a new
  supertrait of a trait would change which types are the same. Letting it go
  later only accepts more programs. Overturned the same day: the owner decided
  that it does not count, because the two lists have the same bounds.
- 2026-12-23, when two bounds are the same: Inferred: with the same trait and
  the same arguments, compared as types are (mirrors `#normal_form` and
  `#generic_function_type`). `[Lt 0 N]` and `[Le 1 N]` are two bounds.
- 2026-12-23, the list of bounds in text and in messages: Inferred: it stays as
  it is written, and a function's text has the one of its own literal, of its
  declaration or of the first variant (mirrors `#text_describes_value` for the
  names, and `#generic_fn_text`). In the text of a type argument, the order and
  the repeats go with the names (mirrors the temporary choice in
  `compiler/README.md`).
- 2026-12-23, an error in a bound: Inferred: two lists fit when each bound of
  either may be one of the other's. An error is filled in only where every bound
  that it may be says the same, and not at all from a list with a wrong bound,
  which may be any (mirrors `fits` and `merge` in `ty.rs`).
- 2026-12-23, a supertrait that an impl lacks: Inferred: it is reported once
  where the trait asks for it at two types that are the same (mirrors the same
  goal written twice). So is an impl that two of its supertraits need (mirrors
  `required` in `typeck/items.rs`).
- 2026-12-23, the limit of 64 goals for a bound and its supertraits: Inferred:
  it stays, and `compiler/README.md` names it (mirrors its other limits in
  Checks left for later).
- 2026-12-23, which expressions are at most themselves: Inferred: those with one
  normal form (mirrors `#normal_form`). `[Le (+ N M) (+ N M 1)]` and the Lt of
  it follow, as the list of `#facts_in_scope` now says that a sum of several
  names can have an offset. The compiler took it off already, for
  `[Le (+ L 2) (+ N M 2)]` (mirrors `offset` in `typeck/lookup.rs`).
- 2026-12-23, two expressions that differ in more than an offset, as in
  `[Le (- 8 N) (- 9 N)]` and `[Le (+ N M) (+ N M L)]`: Inferred: they stay
  unproved, and the list says that `(- c N)` has no offset (mirrors the Cost
  line of `#facts_in_scope`). Allowing them later only accepts more programs.
- 2026-12-23, a `-` on both sides of a goal that no bound proves safe: Inferred:
  it has its one report, and the goal none (mirrors `#subtraction_needs_bound`,
  where a `-` is proved where it is written).
- 2026-12-23, what leads an alias back to itself: Inferred: only its written
  expansion, with the arguments of a bound in it. The supertraits and the
  methods of the bound's trait do not (mirrors `#alias_expansion`, "bounds
  included", and the `why:` of `#recursive_alias`).
- 2026-12-23, when a trait is read: Inferred: its supertraits before any alias,
  and its methods after (mirrors `run` in `typeck/mod.rs`, which reads the
  signatures before the bodies). So a report about a trait's header, its given
  or its supertraits comes before those about structs and aliases.
- 2026-12-23, an alias in an argument of a supertrait, as in
  `(trait [Aa T] with [Bb [Ty T]])`: Inferred: it is no cycle (mirrors
  `compiler/README.md`, which leaves `#supertrait_bare_parameters` for later).
- 2026-12-23, what an alias in a supertrait knows of another trait: considered
  (a) to read only the values of the supertraits first, and (b) to read all of
  them twice. Chose (b): with (a), a wrong type in a supertrait does not make
  the `-` of such an alias quiet, so one mistake has two reports.
- 2026-12-23, a trait whose supertraits grow, as in
  `(trait [Aa T] with [Aa [Pair T T]])`: the compiler does not end on it in 20
  seconds, since the limit of 64 goals does not limit their size. It is older.
  The checks of `#supertrait_cycles` and `#supertrait_bare_parameters` will
  refuse it, and are left for later. The false cycle hid it where an alias was
  on the way.
- 2026-12-23, the spec on an alias in a bound: Inferred: two examples and no new
  rule, since `#recursive_alias` says it already (mirrors the note on calls of a
  let-bound generic fn).
- 2026-12-23, what the advice writes: Inferred: every type argument up to the
  last open one, with those that are written or settled (mirrors
  `unsettled_message` for a call, `#omitted_type_arguments`).
- 2026-12-23, an output that a bound settles once its inputs are given:
  Inferred: it is not asked for (mirrors the example `get [C]` of `#get_trait`,
  `#unsettled_type_parameter`). It is still named where a later parameter has to
  be given, since a type argument before another cannot be left out.
- 2026-12-23, which outputs a bound settles once the advice is followed: the
  first version took one that a later bound settles as known from the start, so
  `f [u8]` with `[forall B D C A with [Conv C D A] [Open B C]]` asked for D
  alone, and then for A. The bounds are now read again in their order
  (`#bounds_settle_outputs`), with what the advice writes and no more.
- 2026-12-23, a place to fill in: Inferred: it is the parameter's name, or `_`
  where the text shows that name for something else (mirrors `show_lookup` in
  `typeck/lookup.rs`). That can be a parameter of the code around the use, one
  inside a type, or a type of another module.
- 2026-12-23, a name with a generic type: Inferred: used as a value, it is told
  that it can only be called (mirrors the decision on type arguments for such a
  parameter, and `#open_generic_function_values`). Where its bounds settle all
  of it, or fail, nothing is named as open. The same goes for what a call gives.
- 2026-12-23, a call of such a name that leaves a parameter open: Inferred: the
  message says that only its arguments can settle it (mirrors
  `#settled_by_arguments`), or that no argument can, neither by itself nor
  through a bound. Then no call of it works, whatever the caller writes. The
  first version asked only whether a parameter's type names it. That was wrong
  both ways: with `[forall U T with [Open T U]]`, an argument for T settles U
  too, and one for `[Array u8 (+ N 1)]` never settles N. What a bound settles
  is not named, in any order of the list, as there are no type arguments to
  write from the left.
- 2026-12-23, type arguments on such a name: Inferred: they have one report,
  with the whole name, and the arguments of the call are not compared (mirrors
  `args_only` after `given_targs`). A field that is not there is reported
  instead.
- 2026-12-23, a variant with no fields and several type parameters: Inferred: it
  has the common text (mirrors `Result.Ok` in `#option_type_arguments`). With
  one parameter it keeps "needs its type argument", as in the example there.
- 2026-12-23, `c.foo [u8]` on a let-bound generic fn compiled as `c [u8]`: found
  with the step on advice, and fixed in it. Inferred: it has the error of
  `c.foo`, and so has a define, whose type arguments were read first (mirrors
  `with_fields` in `typeck/expr.rs`).
- 2026-12-23, a field after a method or a built-in function, as in
  `(to_string.foo 1)`: it was ignored too, called or not. Found with the note
  above. Inferred: it is an error, "to_string is a function, with no fields"
  (mirrors the words for a constructor and an accessor in `adt_name`).
- 2026-12-23, a type of another module in advice: `write shapes::pick [Thing]
  [X]` cannot be copied, since the type is `shapes::Thing`
  (`#prefix_qualified_access`). Every message shows a type so. Considered (a) to
  leave it, with a line in `compiler/README.md`, (b) the prefix in every
  message, and (c) only in advice. The owner chose (b), as a todo of its own
  ([compiler-module-names-in-messages](compiler-module-names-in-messages.md)).
  Until then `compiler/README.md` names it.
- 2026-12-23, the supertraits that an impl proves: considered (a) every one, (b)
  only the direct ones, with the hole in the README and an open question in the
  spec, and (c) an error for a bound that implies the impl's own header, which
  also refuses valid programs. The owner chose (a).
- 2026-12-23, older bugs found on the way: supertraits that grow, a main that is
  no fn literal, and Lt or Le outside a bound. Considered a step of its own here
  or a separate task for each. The owner chose a step here for all three.
- 2026-12-23, `[u8]` as a type: considered (a) to leave it, and (b) an error.
  The owner chose (b).
- 2026-12-23, the order of what one bound implies: Inferred: it does not count
  for what settles an output, so `with [Open U V] [Open T U]` settles both U and
  V (mirrors `#supertraits_implied`, which gives them no order). A bound still
  settles nothing for the bounds before it.
- 2026-12-23, a bound in scope around a function type: Inferred: it implies
  nothing in the type's own list (mirrors `#forall_bounds`: the bounds are part
  of the type, which is the same wherever it stands).
- 2026-12-23, a supertrait that is not bare: Inferred: it does not count where
  two lists are compared or an output is settled (mirrors
  `#supertrait_bare_parameters`, which refuses it).
- 2026-12-23, a trait whose supertrait has an error: Inferred: a bound on it may
  imply any bound about its own arguments, and settle any output that it names,
  so there is no second report (mirrors `TraitRef::Error` in a list). A bound
  about another parameter still makes two types differ.
- 2026-12-23, an implied bound that no impl proves: Inferred: it is reported
  only where no written bound that can be looked up fails (mirrors
  `#bounds_proved_at_call`: one missing impl has one report).
- 2026-12-23, the words for a supertrait further up: considered (a) the same
  words as for a direct one, "Sub needs [Top [Crate T]], and ...", (b) "through
  Sup" after the goal, and (c) the whole chain. The owner chose (a), short for
  now. A message with the whole chain, perhaps only in a verbose mode, may come
  later: `#open_diagnostic_wording` says so.
- 2026-12-23, a supertrait further up that fails because of another impl:
  Inferred: it has no report of its own if each way to it counts on an impl that
  lacks the same trait (mirrors `a_mistake_at_a_supertrait_is_reported_once` in
  `check/tests/traits.rs`). One that lacks another trait hides nothing. A direct
  supertrait is still reported at each impl that lacks it.
- 2026-12-23, impls in a loop that lack a supertrait: Inferred: the report is at
  the impl that lacks it whatever the others give, and at each impl of the loop
  if there is none (mirrors the note that the order of the impls makes no
  difference). An impl that only counts on the loop has none.
- 2026-12-23, an impl whose Lt or Le fails behind a wrong header: Inferred: its
  uses are quiet, whatever else is wrong in the program (mirrors
  `ImplInfo::refused`). Before, that took another impl with a failing Lt.
- 2026-12-23, an impl whose bound implies its own supertrait, as the program's
  first one: Inferred: it stays accepted, since the impl of the bound has to
  prove that supertrait (mirrors `#supertraits_implied`).
- 2026-12-23, a supertrait further up that is not bare: Inferred: it is not
  checked at an impl until the step on `#supertrait_bare_parameters` refuses the
  trait. The walk goes only to what `ty::implied_by` gives, so it ends where
  supertraits grow.
- 2026-12-24, what is bare in a supertrait: Inferred: the expanded argument in
  its normal form counts, so `[Id T]` with `(type [Id T] = T)` and `(+ N 0)` are
  bare (mirrors `#structure_checks_expand`, and the normal form in the step on
  expressions in a bound).
- 2026-12-24, reports on a supertrait that is not bare: Inferred: there is one
  for each such argument (mirrors `no_expression` in `typeck/mod.rs`), and none
  where the argument has a report already (mirrors `Checker::forall`).
- 2026-12-24, what follows from a refused supertrait: Inferred: it is quiet, at
  an impl, in a body and at a call (mirrors a bound with an error in a forall
  list). The supertrait may be about the parameters that it names. If one of
  its arguments names none, as in `[Shape u8]`, it may be about any of the
  trait's.
- 2026-12-24, what a cycle of supertraits is: Inferred: one of traits, whatever
  their arguments are, so `(trait [Sw A B] with [Sw B A])` is one (mirrors
  `#supertrait_cycles`, "a trait that reaches itself"). A supertrait with a
  report of its own leads nowhere.
- 2026-12-24, reports on a cycle of supertraits: Inferred: there is one for each
  group of traits that reach each other, with the shortest cycle (mirrors
  `Dependencies::check` in `deps.rs`), at its first trait in file order (mirrors
  `alias`). If a group holds two mistakes, the second shows once the first is
  fixed.
- 2026-12-24, what follows from a cycle of supertraits: Inferred: every
  supertrait inside the group is unknown, not only the one that closes it, as
  any of them may be the mistake (mirrors the note that the order of the impls
  makes no difference). Those that lead out of the group still count.
- 2026-12-24, a cycle of supertraits through modules that import each other:
  Inferred: it has its report beside the one on the imports (mirrors a cycle of
  aliases or defines there).
- 2026-12-24, the limit on the goals of a bound: considered (a) none, since they
  come to an end now, and (b) a higher one. Chose (b), as traits that trade many
  parameters round have too many. Inferred: it is 4096 (mirrors the other limits
  in `compiler/README.md`). A supertrait beyond it is not proved, so no wrong
  program is accepted.
- 2026-12-24, how the goals of a bound are found: by where each argument comes
  from, and no longer by comparing each goal with all others. That took more
  than a minute for seven parameters over 25 traits, even with the limit, and
  takes about 1.5 s now, in a debug build on a busy machine.
- 2026-12-24, which functions can be main: Inferred: those whose type is
  `[-> Unit]` itself, as at an annotation (mirrors `coerce` in `typeck/mod.rs`).
  These are errors: a function that returns Never, though the literal ran
  before; one whose parameters all have defaults (mirrors
  `#function_types_no_defaults`); and a generic fn literal, also if its bounds
  settle it (mirrors `#generic_function_type`). The name of such a generic fn is
  fine, since it is settled where it is used.
- 2026-12-24, a main whose value is a Never, `(define main = (panic "no"))`:
  Inferred: it is accepted, and panics when it is evaluated (mirrors
  `#never_fits_anywhere`).
- 2026-12-24, a wrong annotation of main: Inferred: it is the one report, at the
  annotation, and the value is not compared with it (mirrors an annotation with
  an error of its own).
- 2026-12-24, a main in another module: Inferred: its type has no report, in the
  program or in a doc example (mirrors `check_main` in `resolve.rs`, which
  reports it).
- 2026-12-24, what the value of an example's main prints, or a panic in it:
  Inferred: it counts for `prints:` and `panics:` (mirrors `#outcome_words`,
  "the item writes X", where the item is main's define). `#outcome_placement`
  says so.
- 2026-12-24, a value in the wrong bracket whose type is wrong too, as in
  `(define main = {print "hi"})`: it had two reports, and the advice of one, to
  write it in ( ), was no help. Inferred: if a function is wanted and the value
  is none, or the other way round, the type is the one report (mirrors one
  report for one mistake, as elsewhere here). It is so wherever it is known what
  is wanted, since a value corrected to that has the right bracket. If the
  bracket is wrong for what is wanted too, both reports stay. They also stay if
  two values just differ, such as two branches with no type written for them,
  two items of a list, or two arguments for one T: the other value may be the
  wrong one, and correcting that leaves the bracket wrong.
- 2026-12-24, the report on Lt or Le used as a value: Inferred: "Lt is a
  built-in bound, not a value", with the category type (mirrors "Shape is a
  trait, not a value" in `name_expr`, and "Lt is a built-in bound, not a type"
  in `builtin_type`). `(Lt Lt)` has two, one for each, as with a trait.
- 2026-12-24, a special form, list or array in a copy or a pattern: Inferred: it
  has the words that it has as a value (mirrors `#builtin_special_forms` and
  `#list_array_not_values`). "wrap it in a fn" is no help in a pattern; the
  words of reports are open (`#open_error_categories`).
- 2026-12-24, a pattern `list` where a local has that name: Inferred: it is an
  error, since a name that is built in compares, and list has no value (mirrors
  `#unpinned_name`). It matched everything before.
- 2026-12-24, an impl of Lt or Le: Inferred: "Lt is built in; a program writes
  no impl of it" is the one report, whatever its arguments are (mirrors
  `#lt_le_built_in`). A name in the header that is not bound still has its own.
- 2026-12-24, an error that has no report: Inferred: the compiler stops with a
  panic that names the place, and gives no error of the program (mirrors `bug`
  in `compiler/eval/src/interp.rs`). A doc example that states an error can't
  pass because of it.
- 2026-12-24, which names a pattern reads: Inferred: a name with a field, as in
  `z @ (list z.0)`, and a constructor's name are from outside the pattern, as a
  pin's is (mirrors `#arm_bindings`, "visible in that arm's guard and value
  only"). So `Option @ (Option.Some v)` is fine; it was refused.
- 2026-12-24, a doc example in a project whose text has an error: Inferred: it
  fails with that error, wherever in the project it is (mirrors an error in the
  types or names of any module, and `#example_checking`, "compiles each example
  with its module"). So `tsym test` repeats the error for each example, as it
  does for those.
- 2026-12-24, what stands for a type in brackets that has an error: Inferred:
  the type that the name says, so nothing follows from the error (mirrors
  `no_args` in `typeck/mod.rs`, for `[u8 i32]`).
- 2026-12-24, which names may not be in brackets: Inferred: a type parameter too
  (mirrors "T takes no type arguments" for `[T u8]`, in `named_type`), and the
  kind of a value parameter (mirrors `#value_parameter_syntax`). A name that is
  wrong for another reason keeps the report that says why: `[NoSuch]`, `[List]`
  and `[Show]` have the ones they had.
- 2026-12-24, `[[u8]]`: Inferred: it is one mistake, reported at the outer
  brackets, or in a call's type argument at those inside the call's own (mirrors
  `#one_argument_per_bracket`).
- 2026-12-24, `[[List] u8]`: Inferred: "a type with arguments starts with its
  name" (mirrors the parser's report for `[[List u8] i32]`).
- 2026-12-24, brackets where a function type is wanted, as in
  `(trait [Q T] q : [u8])` and `(define main : [Unit] = ...)`: Inferred: that
  the type is no function type is the one report, since a function type is
  written in brackets (mirrors the Note on a value in the wrong bracket). An
  alias of another function type, as in `(define main : [M] = ...)` with
  `(type M = [u8 -> u8])`, has both reports: with the alias corrected, its
  brackets are still wrong. If an annotation and its value differ, as in
  `(define x : [u8] = "s")`, both reports stay: correcting one leaves the other.
- 2026-12-24, the category of the report: Inferred: `type` (mirrors "takes no
  type arguments"; `bracket` is for ( ) and { }, `#wrong_bracket`).
- 2026-12-24, an output that lookup refuses: Inferred: where an argument settled
  it, the message says "from" and the argument (mirrors "T is u32 from x", the
  example at `#type_argument_conflicts`). A type argument counts before an
  argument for the same parameter (mirrors `apply` in `typeck/call.rs`, which
  checks the argument against it).
- 2026-12-24, an output that the bound names, or that an earlier bound settled:
  Inferred: "in the bound", with the bound's parameters filled in (mirrors
  `an_output_that_nobody_gave_is_not_as_given` in `check/tests/traits.rs`). This
  todo asked for `[Pair U U]`, but showing U would hide what it is where an
  earlier bound settled it. A type built around type arguments is not "as given"
  either, such as `[Pair U U]` with U given: the bound names the Pair.
- 2026-12-24, one argument that gives a parameter two types: Inferred: "T is
  both X and Y from" the argument (mirrors the message for two arguments, in
  `apply`).
- 2026-12-24, a bare variant in a list whose item type is written: Inferred: it
  has the words that it has in a call with a type argument (mirrors `coerce` in
  `typeck/mod.rs`).
- 2026-12-24, what a second report is: Inferred: one that goes away with each
  sensible correction of the mistake that another report names (mirrors the note
  on a value in the wrong bracket). Where two values differ and no type is
  written, either may be the wrong one, so all reports stay: a list, or two
  arguments for one T, with a bound that then fails too. A report goes only
  where another one is certain.
- 2026-12-24, one missing impl at several places: Inferred: it is reported at
  each impl and at each call that needs it, but once in a call (mirrors
  `#bounds_proved_at_call`, and the note on a supertrait further up).
- 2026-12-24, the step on second reports is split: the plan found more cases
  than the open value parameter, in calls and in branches, brackets and
  signatures. The second group is a step of its own.
- 2026-12-24, second reports that are left alone, as each is rare and has a
  right report beside it:
  - Two impls that facts keep apart, `[Lt 5 N]` and `[Le N 5]`, beside a wrong
    bound: "[Lt 5 N] is not proved" too. To follow the facts both ways would
    hide goals that the wrong bound has nothing to do with.
  - A bound that leaves out its output, `[Un [Bx u8]]`: "Un takes two type
    arguments", and at a use "[Bx u8] has no Un impl". The bound names no
    parameter, and one with an error does not keep its trait.
  - A list or a call whose first value is the wrong one, where a type is
    written: that type does not reach a call, and may not reach its literals
    (`#literal_argument_types`).
- 2026-12-24, a report that is hidden or weak until another mistake is fixed is
  no second report. Two are left: a bound with an open input that also implies a
  bound sure to fail says only "nothing settles", and `print` as a value has no
  report in some entries of an impl with another error.
- 2026-12-24, an argument that does not fit an `[Array u8 N]` at all, as in
  `(g (list "a"))`: found with the step on second reports. Inferred: "nothing
  settles N" goes, since the argument settles N once it is corrected (mirrors an
  argument that disagrees with itself). Where a type parameter is open, as in
  `[Pair T T]` for `(q 5)`, "nothing settles T" is still the one report.
- 2026-12-24, one missing impl that two bounds of a call need: Inferred: it is
  one mistake if the goals have the same trait and inputs, and the reports the
  same words (mirrors `a_mistake_at_a_supertrait_is_reported_once` in
  `check/tests/traits.rs`). With two outputs written, as in "no [Op T u8]
  bound" and "no [Op T string] bound", each needs a bound of its own.
- 2026-12-24, a built-in type with no brackets among the arguments, as in
  `(as u8 1)`: Inferred: it does not count as one too many (mirrors the one
  error that `spec/builtins.tscd` gives for `(as u64 n)`, `#casts_are_methods`).
- 2026-12-24, arguments that are left out, as in `(same)`: Inferred: what any of
  them would settle is not asked for, though only the first one is reported
  (mirrors an argument that disagrees with itself). What no argument settles
  still is: "nothing settles U; write dd [T] [U]".
- 2026-12-24, a type with a `?` length or an open parameter: some separate
  mistakes, such as a missing arm of a match on it or an item type with no impl,
  show only once the first one is corrected.
- 2026-12-24, a built-in type with no brackets that makes the arguments too many,
  as in `(get u8 (list 1_u8) 0)`: Inferred: it takes no parameter, so the others
  bind as they do without it (mirrors the Note on `(as u8 1)`). It may stand for
  the next type argument or be one word too many, as here, where `[u8]` is wrong
  too. So the arguments alone say what the type arguments are, and a report on
  them is a mistake either way. Only a number with no suffix is not taken for an
  i32 or an f64 there, since a type argument may make it another number type:
  `(need u8 1)` does not say that i32 has no such impl. What it can't be is
  still reported, as in `(== 1 true u8)` and `(two u8 300 2_u8)`. What only the
  impls of the number types would show is not, as in `(len 5 u8)`, where no
  number type has a Len impl. A bare type still shifts the arguments after it
  where a default or optional parameter is left out, as in `(assert_eq u8 1_u8
  1_u8)`: they are not too many then.
- 2026-12-24, an alias or an enum of the program among too many arguments, as in
  `(as Al n)`: Inferred: it keeps the report on their number, and takes a
  parameter (mirrors `#positional_arguments`). It may be meant for a value: "name
  the struct or enum it stands for", "build one of its variants". So corrected,
  there is one too many still.
- 2026-12-24, a number that is too large for an i64, as in `(two u64
  10000000000000000000 3_u64)`: it has a second report, "the literal is too
  large for an i64; write a suffix", which goes away with `[u64]`. So has a
  float too large for an f64, as in `(two f256 1e5000 1_f256)`. Both are older
  than the step on second reports, and rare, so they are left alone.
- 2026-12-25, a branch where a type is written: Inferred: it is compared with
  that type, as an item of a list with a written type is (mirrors `list_call` in
  `typeck/call.rs`). Several wrong branches of different types have a report
  each. If all are of one type, the form has the one report, as before. A
  condition's bool, and the type of main with no annotation, count as written.
  Beside a type that holds an error, such as `[Pair nope i32]`, the branches
  that fit the rest are still compared with each other.
- 2026-12-25, brackets inside a form whose type is wrong: Inferred: the reports
  on the forms that give its value go with the form's own (mirrors the note on a
  value in the wrong bracket). A do's last item, an if's branches and a match's
  arms give it. The body of a when does not: it is a Unit whatever it holds.
- 2026-12-25, a fn literal in ( ) where no function is wanted, as in `(define a
  : u8 = (fn |-> Unit| ()))`: Inferred: the type is the one report (mirrors a
  call in ( ) that gives a function, in the same note).
- 2026-12-25, an argument in the wrong bracket beside "nothing settles T", as in
  `(q (mk 1))` where q takes a `[Pair T T]` and mk gives a function: Inferred:
  the report on the bracket goes (mirrors the note on a value in the wrong
  bracket), but only if nothing is open once that argument is corrected. If
  something is, both reports stay, since the one on the call may be about that
  alone: with `|x : [List T] y : T -> [List U]|`, `(q (mk 1))` leaves U open
  whatever x is. So `|x : [List T] -> [List U]|` keeps both, though "nothing
  settles T or U" names T too: a report too many is better than a mistake with
  none. For a parameter that is just T the report on the bracket always stays,
  since a T may be a function. Two wrong arguments that could each settle T have
  one report between them: `(q (mk 1) (mk 2))` with
  `|x : [List T] y : [Pair T T]|` says only "nothing settles T", as with two
  strings there. Correcting either one gives the other its own report.
- 2026-12-25, a kind that is none: the uses of its parameter are still checked,
  so it has to stand for some kind. It was always usize, and `(N : Bool)` then
  had a second report at `(f [true])`. Inferred, with no pattern to follow:
  `Bool` and `Boolean` stand for bool, `Type` for a type, and any other name for
  usize. `(N : nope)` keeps the report on a use as a bool or as a type, since it
  may have been meant for usize.
- 2026-12-25, second reports of branches and brackets that are left alone, as
  each is rare:
  - A match that is called, with an arm that is no function, `({match n 0 =>
    {print "x"} _ => d})`: "the arms are a Unit and a [-> Unit]", and "... is a
    Unit, not a function". An if there keeps the report on the bracket. That a
    function is wanted is known, but not which, so there is no type to compare
    the branches with.
  - A match with no type written whose first arm is the wrong one: each arm of
    another type has a report, since any of them may be the wrong one.
- 2026-12-25, a bare variant where no type is expected, `(define e =
  Option.None)`: Inferred: it keeps the error `type`, "write Option.None [T]"
  (mirrors `(define e = Weapon.Fist)`, which is right by
  `#fieldless_variant_call`, so only the type argument is missing). So does one
  where a function is wanted, as in `(map xs Option.None)`, and one whose call
  would not fit, as for an `x : i32`. `#uncalled_variant` says the first now.
- 2026-12-25, a bare variant where the type is known in part, as for `x :
  [Option T]` with nothing to settle T: Inferred: the call is missing whatever T
  is, so it is `uncalled_variant`, and what is not known has the name of the
  enum's parameter, "write (Option.None [T])", or `[_]` where that name stands
  for something beside it (mirrors `advice` in `typeck/call.rs`). The spec says
  so. No such message shows a `?`.
- 2026-12-25, a form whose values are all bare variants, where a type is
  written: Inferred: each has a report, since each needs its own call. This
  differs from branches that are all of one wrong type, which have one report
  (the note on a branch where a type is written): there one change may correct
  them all. If one of the values is a function that is no bare variant, the
  calls are not all that is missing, so the form has the one report.
- 2026-12-25, the bracket of such a form: Inferred: it is checked as it is once
  the calls are written (mirrors `(if c W.Fist w)`, whose if gives a W). So `{if
  c W.Fist W.Sword}` for a W has a report on its bracket as well, and `(do
  W.Fist)` for an argument has none. Left alone: `{do Option.None}` for an
  `[Option i32]` has the report on its bracket only after the call is written,
  since the type of the do is not known before. That is older.
- 2026-12-25, a bare variant before the value that says the type, `(list W.Fist
  w)` or `(push ws W.Fist)`: Inferred: it does not say what T is if its call
  fits what a later value or a bound says. It is the same mistake as in `(list w
  W.Fist)`, which `#uncalled_variant` names.
- 2026-12-25, a bare variant inside a value, `(Option.Some W.Fist)` or `(list
  W.Fist)` where an `[Option W]` or a `[List W]` is expected: Inferred: it is
  `uncalled_variant`, since the call fixes the error, though no type is expected
  of the field by itself (`#settled_by_arguments`). That holds for the fields of
  a struct or a variant and for the items of a list, an array or a box, in which
  each value's type is known from the whole. For another call, such as `(same
  W.Fist)` with `|x : T -> T|`, the result stays a `type_mismatch`.
- 2026-12-25, a variant that lacks its type argument beside a bare one, as in
  `(St o = Option.None n = W.Fist)` with `(struct [St T] |o : [Option T] n :
  T|)`: Inferred: where an `[St W]` is expected, the call is `(Option.None
  [W])`, though n is a `[-> W]` until it is called. The type from further out
  goes before what a value beside the variant says (mirrors the note above, in
  which it says what W.Fist has to be). It reaches the fields of a struct or a
  variant and the items of a list, an array or a box, also where that call has a
  mistake of its own: an argument that is left out, one too many or bound twice,
  another length, or a wrong source. It does not go past a type argument that is
  written in the call, or through another call, such as `(pick Option.None
  W.Fist)` with `|x : [Option T] v : T r : T -> T|`.
- 2026-12-25, such a variant where no type from further out reaches it: as
  [decided](#decisions), a `[-> W]` that only a value beside it says, or the
  source of a copy, is left to the reader, `(Option.None [T])`, whether or not
  anything else is wrong. The same goes for the type arguments of a call that
  leaves one open, "write Two.One [A] [B]", and for a `[-> W]` that a bound
  works out. Each type argument counts by itself, so `(Tw.Y a = W.Fist b = 1)`
  still says that B is i32. A struct with no fields counts as such an enum, as
  [decided](#decisions), so a `[-> Un]` for `(struct Un ||)` is left to the
  reader too. That is about advice only: a bare `Un` where an Un is expected
  stays a `type_mismatch`. Inferred: a function that gives a struct with fields
  says its type (mirrors an enum whose variants all have fields). The spec does
  not say yet whether a struct may have no fields, so `#uncalled_variant` says
  "if there may be one" and has no example of it. Where a function is wanted,
  for `|f : [-> T]|`, W.Fist says that T is W: it is right there without its
  call. A value that is reported since it disagrees with one before it says
  nothing.
- 2026-12-25, a name that is bound to a bare variant: Inferred: the report says
  that the call may be written at the binding only if every use of the name in
  the program needs it, since any other may want the function. It never does
  where the binding has an annotation. For a name bound to such a name it points
  at the nearer binding. A pattern compares a name by ==, so there it needs a
  PartialEq impl too. `#uncalled_variant` says "if every use of the name needs
  it". A parameter or a field that is given a bare variant is no binding of this
  kind, so what reads it has a `type_mismatch`.
- 2026-12-25, the names in the call that is suggested: Inferred: they are what
  the file can write, `(shapes::Sh.Dot [shapes::Pl])`, since advice has to
  compile. A type argument that the file can't write, as its module is not
  imported or does not export the type, is left to the reader like one that is
  not known, "write (Option.None [T])". The name alone would be unbound, or
  another type. For either kind it is `[_]` where the parameter's name stands
  for something in the file (mirrors the note on a type known in part). The
  types in the rest of the message have their name alone still, which is
  [compiler-module-names-in-messages](compiler-module-names-in-messages.md).
- 2026-12-25, a bare variant for a field of a copy, `(G ..v a = W.Fist)` where v
  is a `[G W]`: Inferred: it is `uncalled_variant`, since the source says every
  type argument (`#copy_source`) and the call is what is missing. For a variant
  that also lacks its type argument, the source says that one, whatever the
  other fields are, unless a type from further out says another or it is a `[->
  W]` (the note on where no such type reaches it). Where the call would not fit,
  the report on the source stays.
- 2026-12-25, places of a bare variant that are left alone. No type is expected
  in the first three:
  - The subject of a match, `(match W.Fist (W.Fist) => 1 _ => 2)`: "the value is
    a [-> W], not a W".
  - A bound that functions have no impl for, `(== W.Fist W.Fist)`: "functions
    cannot be compared".
  - An item of a list that is an argument, where a bound compares it with
    another, `(push (list W.Fist) w)`: "T is W from w, but the impl [Push [List
    T] T] gives [-> W]".
  - A variant with its type argument beside one that lacks its call, `(St o =
    Option.None [W] n = W.Fist)` for an `[St W]`: each has its report, with the
    right call, but o has a second one, "expected an [Option [-> W]] for o". It
    goes once either call is written.
- 2026-12-25, the report on a supertrait that names no parameter: Inferred: it
  has the words and the category of one on a bound of a forall list (mirrors
  `Checker::forall`). An argument counts in its normal form, so `[Lt 0 (- N N)]`
  names none (mirrors the note on what is bare in a supertrait). There is none
  where an argument has a report already, but each such supertrait of a trait
  has its own, also beside a cycle or a header with no parameters.
- 2026-12-25, what follows from such a supertrait: Inferred: it may be about any
  parameter of its trait, so what may count on it is quiet: a false `[Lt 3 0]`
  at an impl, a method of another trait on the T of `[Aa T]`, and a `-` on the N
  of `[Aa T N]` (mirrors the note on a bound that is refused though its parts
  are known). What it can't be about still has its report: a missing impl of the
  trait, another supertrait that an impl lacks, and a parameter that the trait
  does not take.
- 2026-12-25, a local or a type parameter named Lt or Le: Inferred: "Lt is a
  built-in bound, and its name cannot be hidden" (mirrors the report for a trait
  in `Resolver::bind`, and "a built-in bound" in `name_expr`). It is for the
  name before @ too, as with `Shape @ _` ("at all" in `#shadowing`).
- 2026-12-25, a field named Lt or Le: Inferred: it is refused, and a variant is
  not (mirrors what a trait's name gives). A field is a parameter of the
  constructor (`#struct_constructor`), and the defaults after it see it. A
  field was accepted before, and a test said so.
- 2026-12-25, the name at the head of a bound, a supertrait or an impl:
  Inferred: it means the trait, or Lt or Le, whatever parameter has its name, so
  the parameter has the one report and what needs the bound has none (mirrors
  `Resolver::pattern_name`, which sets a scope aside). A bound that is wrong
  with any parameter keeps its report: `[Lt Lt]`, `(impl [forall Lt] [Lt [List
  Lt]])`. So does the second Lt in `Lt @ ^Lt`, which reads the bound.
- 2026-12-25, which other brackets add nothing: Inferred: those around an
  operand, `(+ [N] 1)`, too (mirrors `#flat_operands`, by which an operand is a
  literal or a value parameter). `(fill [[3]] 7)` is an error and
  `(list [[List u8]])` is not (mirrors the grammar at `#type_arguments` and
  `#value_arguments`: a value argument has no [ ] of its own). Several pairs are
  one mistake, as for `[[u8]]`.
- 2026-12-25, such brackets beside another mistake: Inferred: both have a report
  if correcting the other one leaves the brackets wrong: `[[List NoSuch]]`,
  `[Array u8 [16_usize]]`, `x : [[List u8]] = "s"`. If something else is wrong
  inside the brackets, their report has no "write ...", since that would not
  compile either. Other brackets that add nothing are not something else: what
  to write leaves them out, so for `[[Array u8 [4]]]` it is "write 4" and "write
  [Array u8 4]", and to follow the second corrects both. Where a type stands for
  a value, or a value for a type, what is in the brackets is replaced, so only
  that is reported: `[Array u8 [[List u8]]]`, `[List [4]]`. So it is for an
  expression that is an operand (mirrors the row of `[Array u8 [B]]` in the
  tests of `[u8]`).
- 2026-12-25, a limit, older than these brackets: the arguments of a type, the
  type arguments of a call, and the operands of an expression are read up to the
  first one that has no value.
  A separate mistake after it shows only once that one is corrected, as the
  brackets around 4 in `[T2 (- N M) [4]]`, where no bound proves the
  subtraction, or those around 1 in `(+ 4_usize [1])`.
- 2026-12-25, `[[List u8]]` where a function type is wanted, for main or a
  trait's method: Inferred: it is one mistake, and `[[u8 -> u8]]` for main is
  two (mirrors `take_back_type_brackets` in `typeck/mod.rs`, for `[u8]`).
- 2026-12-25, a bound or a supertrait that may not have what is in the brackets,
  `[Lt 0 [(+ N 1)]]` or `with [Show [[List T]]]`: Inferred: two reports (mirrors
  `with [Show [u8]]`).
- 2026-12-25, what the report says in a call: Inferred: it shows the [ ] of the
  call, "write [3]", since "write 3" could be read as `(fill 3 7)`. So it is for
  `(list [[u8]] 1)`, which said "write u8" (mirrors "as a type argument, write
  [u8]" in `typeck/expr.rs`).
- 2026-12-25, a type in ( ) or { }, as in `x : (u8)`: Inferred: "( ) cannot wrap
  a type; write it without them" where it needs no [ ] (mirrors "[ ] cannot wrap
  an expression" in `parser.rs`). It said "a type must be in [ ]", and `[u8]` is
  an error. `(List u8)` still says so. Of several pairs, what the innermost one
  holds counts, so `[List {(u8)}]` wraps a type.
- 2026-12-25, the id `#no_bracketed_names`: Inferred: it stays, though the entry
  covers more than names now (mirrors the [decision](#decisions), which names
  it).
- 2026-12-25, where `tsym test` writes the errors of a project: Inferred: to
  standard output, before the failures of the examples (mirrors an example that
  fails with such an error). The last line stays, "0 passed, 0 failed" too
  (mirrors `#failed_example_report`).
- 2026-12-25, its exit code for them: Inferred: 1 (mirrors `tsym run`). The
  spec leaves it open (`#open_compile_exit_code`).
- 2026-12-25, an error that an example shows: Inferred: it is not added again,
  and is still repeated for each example that has it (mirrors the note on a
  project whose text has an error). Errors are compared by their place, not by
  their line in the report: two on one line can have the same words, and an
  example may show only one of them.
- 2026-12-25, `tsym test` with a path: Inferred: the errors of the whole project
  are reported, whatever the path names (mirrors an example that a path chooses,
  which fails with an error in any module).
- 2026-12-25, a main.tsc with no main: Inferred: `tsym test` does not report it,
  with examples or without (mirrors `check_main` in `resolve.rs`, by which the
  program of an example needs none). A project that is only a library can be
  tested only so. It is a temporary choice in `compiler/README.md`, since
  `#open_project_root` is open. The other way is to report it always, as
  `tsym run` does.
- 2026-12-25, a main in another module: the test
  `the_main_of_an_example_main_has_any_type` had one, and its example passed
  with no error. The report has the error now, by `#entry_module`.
- 2026-12-25, where the two open questions are: Inferred: the one on names is in
  `spec/generics.tscd`, beside `#open_generic_function_values` as decided. The
  one on an entry's bound is in `spec/traits.tscd`, which has the rule
  (`#bound_value_arguments`; mirrors `#open_questions`, by area).
- 2026-12-25, new reasons in the spec: the owner chose the rules, but has not
  confirmed the words of their reasons, so each is a `why?:`. They are at
  `#supertrait_bare_parameters`, `#define_dependencies` (why a fn literal) and
  `#shadowing` (the name before @). The first one leaves out the literals of Lt
  and Le: they are no arguments of the trait's goal, but the rule allows them.
  That relaxing that rule later breaks nothing was there before, and stays a
  `why:`.
- 2026-12-25, a name before @ in the entries on patterns: Inferred:
  `#unpinned_name` and `#no_pin_before_at` say the same as `#shadowing` now
  (mirrors the [decision](#decisions)).
- 2026-12-25, a variant's call at an annotated binding: Inferred: the spec says
  that it is not suggested, as the compiler has it (mirrors the note on a name
  that is bound to a bare variant).
- 2026-12-25, the last open question: the owner answered it, and confirmed the
  reasons at `#supertrait_bare_parameters`, `#define_dependencies` and
  `#shadowing` (the name before @), which are `why:` lines now. Two bugs found
  on the way and one finding of a review became steps, so there are 39.
- 2026-12-25, a prefix with a built-in name: Inferred: its report has the words
  of the one for a define with that name (mirrors `add_item` in `resolve.rs`),
  so debug "is a special form" there too. The prefix is bound all the same, so
  its uses have no second report (mirrors `bind`, for a local). Before, each use
  of a prefix named list also said that "list is not a prefix". The other rules
  for a mod form hold for it too: a sibling named list has two reports, since
  another prefix leaves it a sibling.
- 2026-12-25, a longer prefix: Inferred: `geo::Num` is another name than Num, so
  it is allowed (mirrors `#suffix_prefix`).
- 2026-12-25, a prefix named wrap: the test
  `impls_in_two_modules_may_match_one_value` imported `boxes::wrap`, and wrap is
  a method of the prelude. The module is `boxes::cover` now. No other program in
  the repo had such a prefix.
- 2026-12-25, defines that need each other's types: Inferred: where the entries
  of an impl use them, the report names the one that the first entry in the
  source reaches (mirrors `Checker::run`, which checks bodies in file order).
- 2026-12-25, other loops over a HashMap or a HashSet in the compiler's crates:
  none of them can change a report, an output or a text. They are sorted, or
  give the same in every order.
