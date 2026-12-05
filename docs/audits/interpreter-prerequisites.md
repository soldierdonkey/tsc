# What shapes an interpreter

What has to be designed around before an interpreter can run programs.
TSC is a compiled language. The interpreter is provisional: it runs
programs until the compiler can, and it decides nothing the compiler does
not also follow. So a gap below that is about what a program does is a
question for the spec, and applies to both. Only the hard-coded built-in
traits and carrying types at run time are interpreter shortcuts. The work
is planned in the todo
[programs-provisional-interpreter](../todo/programs-provisional-interpreter.md).

The
lexer and grammar are settled (`#open_lexical`, `#open_grammar`), so a
tokenizer and parser can be built now. Most runtime decisions are settled
in the spec, with their reasoning in its `why:` lines: argument order
(`#call_evaluation_order`), overflow (`#integer_overflow`), division
(`#integer_division`), `to_string` on the primitive types (`#to_string`),
`ParseError` (`#parse_error`), when defaults are evaluated
(`#default_evaluation`), `==` (`#equality`), `recur` (`#recur_arguments`,
`#loop_value`) and exit codes (`#exit_codes`).

An id, such as `#literal_types`, names a section, entry or rule of the
spec, in `spec/`.

Last run on 2026-12-04, against the whole spec and the five example
programs. The first run's three points still hold, and are extended below.
New in this run: start-up needs a dependency pass, four runtime gaps that
the spec did not record as open, and what the example programs need. On
2026-12-04 the gaps were added to the spec's open questions.

## A type pass comes before evaluation

The language is typed in ways that change what a program does at run time:

- An unsuffixed literal takes its type from where it is written
  (`#literal_types`). So `300` is an error where a `u8` is expected, and the
  literal's type decides when arithmetic on it overflows.
- `(zero [T])`, `(parse [u32] s)` and `(as [T] x)` choose their impl from a
  type argument, not from a value (`#unsettled_type_parameter`,
  `#casts_are_methods`). Nothing in the values at run time records that
  type.
- Every trait method resolves to an impl at compile time, with no runtime
  dictionaries (`#monomorphization`). A method whose type parameter is an
  output, such as `get` or `unbox`, has it settled by impl lookup
  (`#lookup_by_inputs`), not by any value.
- A value parameter is not a value (`#value_parameter_not_value`). A
  generic body that calls `(value_of [N])` or `(fill [N] x)` needs `N`
  from the call's types.
- Canonical text writes what no value holds: the type arguments of an empty
  list and of a variant with no fields, as in `(Option.None [u8])`
  (`#constructed_value_text`), and a function's path and type
  (`#function_text_form`). `debug`, `assert_eq` and every `returns:` check
  need it.

A purely dynamic interpreter would get all of these wrong. Either
type-check first, or carry the types through evaluation at run time. The
compiler needs the type pass anyway, so an interpreter that runs it first
builds part of the compiler.

The pass is smaller than in most typed languages. Types flow up from a
call's arguments and type arguments, and never from where the call is used
(`#settled_by_arguments`). A written type flows down only to literals
(`#literal_takes_written_type`). So each call is checked on its own, with
no unification across a body, and a define's type follows from its value
(`#annotation_optional`).

## Start-up needs a dependency pass

Every define is evaluated once before `main`, each after the defines its
value uses, and defines that nothing uses run too
(`#define_evaluation_order`). What a define uses is found by following the
names its value mentions through the bodies of the functions it can call,
and a cycle is a compile error (`#define_dependencies`). That is a static
pass over the whole program. Evaluating each define lazily on its first
read gives a different order, skips the unused ones, and finds no cycles.
The same pass picks the defines a doc example evaluates
(`#example_define_order`).

## The built-in traits can be hard-coded for now

The prelude's traits are not designed yet (`#operators_are_methods`,
`#open_prelude_traits`). The built-ins (`#builtins`) still gives each
built-in a working signature and lists the types that implement it. So the
interpreter can dispatch `+`, `==`, `as`, `to_string`, `get` and the other
built-ins on the built-in types directly, and add a program's own impls
(`#impls`) later. Hard-coding `get` and `unbox` also settles their item
type without impl lookup (`#get_trait`, `#unbox`).

## Automatic impls are unsettled

Automatic impls are not designed yet (`#open_automatic_impls`). Until they
are, `==` and `to_string` on a program's own structs and enums have no
defined behaviour. The example programs (`examples/`) never compare or
print a value of their own types, so they can run without automatic impls.
Any program that does needs them. Canonical text does not: a type with no
`Canonical` impl uses magic (`#magic`), so `debug`, `assert_eq` and
`returns:` work on every type.

## Runtime gaps

An interpreter has to choose something for each of these, and so does the
compiler. Each was missing from the spec's open questions, and is now
listed there: `#open_resource_limits`. The define order and the shift
edges were listed too, and are now settled (`#define_order_walk`,
`#shl_drops_bits`, `#shift_width`, `#shr_sign`).

- **The order of independent defines can contradict itself.** Take a
  module whose defines are, in file order, A, C and B, where A uses B and C
  uses neither. B must come before A, since A uses it. A and C do not
  depend on each other, so file order puts A before C. C and B do not
  either, so it puts C before B. No order satisfies all three
  (`#define_evaluation_order`). Taking each define in file order after the
  defines it uses (B, A, C) and taking the earliest define that is ready
  (C, B, A) are both reasonable, and they print differently when the
  defines have side effects (`#define_side_effects`).
- **Shifts past the edge.** `shl` and `shr` say only "shift by n bits"
  (`#bitwise`, `#shift_amount`). Unstated: whether bits shifted out of
  `shl` are dropped or overflow, what a shift by the type's width or more
  does, and whether `shr` on a signed type copies the sign bit.
- **Stack overflow.** A `recur` in tail position is a jump
  (`#tail_recur_is_jump`), but one that is not, and ordinary recursion, use
  stack, and `#recur_not_tail` mentions stack overflows. Nothing says what
  happens when the stack runs out. If it is a panic, it needs a kind for
  `panics:` and for the line a panic writes (`#exit_codes`).
- **Running out of memory** panics (`#big_values_on_heap`,
  `#box_allocation`), but has no kind among the provisional ones
  (`#open_error_categories`).

These are already open, and an interpreter can leave them unimplemented or
make a temporary choice:

- `to_string` on lists, arrays, options, results, pairs and boxes
  (`#open_to_string_text`).
- `min` and `max` with a NaN (`#open_prelude_traits`).
- The width of `usize` and `isize` is the target's (`#size_types`), so an
  interpreter picks one. 64 bits matches most hosts.

## Implementation scope

The rest is work, not design. `u128`, `u256`, `i128`, `i256`, `ubig` and
`ibig` need big integers, with overflow checked at each fixed width
(`#fixed_size_integers`, `#big_types`). `f128` and `f256` need software
floats, including literal rounding (`#literal_fits_type`) and shortest
round-trip text (`#float_text`). Memory needs no design of its own: values
are acyclic and sharing cannot be observed (`#acyclic_values`), so the
host's own memory management will do, and buffer and box reuse
(`#big_values_on_heap`, `#box_reuse`) are optimizations.

## What the example programs need

All five example programs (`examples/`) avoid every gap above. They use
no shifts and no deep recursion, every define is a function, so start-up
runs nothing, and they never compare or print a value of their own types.
They do need:

- the type pass: literals typed by annotations and signatures, `+ [i32]`,
  `* [i32]`, `max [i32]` and `+ [string]` passed as values, `parse [u32]`,
  and the type arguments of `compose` and `fold_list`;
- hard-coded impls of `+`, `*`, `%`, `==`, `<=`, `>`, `max`, `to_string`,
  `get` and `parse` on `i32`, `u32`, `usize` and `string`;
- canonical text with type arguments, for their doc examples: the
  `returns:` of `parse_age` is `(Result.Ok [u32] [string] value = 42)`.
