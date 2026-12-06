# What shapes an interpreter

What has to be designed around before an interpreter can run programs.
TSC is a compiled language. The interpreter is provisional: it runs
programs until the compiler can, and it decides nothing the compiler does
not also follow. So a gap below that is about what a program does is a
question for the spec, and applies to both. Only the hard-coded built-in
traits and carrying types at run time are interpreter shortcuts. The
interpreter was built on this audit, in `compiler/`
([compiler/README.md](../../compiler/README.md)): see
[Where the interpreter stands](#where-the-interpreter-stands).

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
the spec did not record as open (since settled), and what the example
programs need.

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

This run found four runtime gaps that the spec neither settled nor listed
as open. Each applies to the compiler as much as to the interpreter, so
each went into the spec's open questions, and all four were settled there
on 2026-12-04:

- **The order of independent defines.** File order could contradict the
  order dependencies force. Defines are now taken in file order, each
  after the not yet evaluated defines it uses, those in file order too
  (`#define_order_walk`).
- **Shifts past the edge.** `shl` drops the bits it shifts out
  (`#shl_drops_bits`). A shift by the type's width or more panics with
  kind overflow (`#shift_width`). `shr` on a signed type copies the sign
  bit (`#shr_sign`).
- **Stack overflow** panics with kind `stack_overflow`, and **running out
  of memory** with kind `out_of_memory`, where the host reports it
  (`#resource_panics`). When they happen varies with the target and the
  machine (`#resource_limits_vary`). An interpreter turns the host's own
  stack overflow into the panic.

These are still open, and an interpreter can leave them unimplemented or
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

## Where the interpreter stands

Since 2026-12-05 the provisional interpreter (`compiler/`, the `tsym`
command) runs the five example programs and passes all their doc examples.
Of the points above:

- **Covered.** The type pass runs before evaluation and produces a typed
  IR, so the evaluator carries no types at run time, and that shortcut went
  unused. Monomorphization instantiates each generic function for the types
  it is used at (`#monomorphization`). The dependency pass orders the
  defines at start-up and reports cycles (`#define_dependencies`,
  `#define_order_walk`), following a method call only into the impl lookup
  finds (`#method_dependencies`, settled while building it). The built-in
  traits are hard-coded on the built-in types. Canonical text is built from
  each value and the type the IR gives, so `debug`, `assert_eq` and
  `returns:` work on every type. Every runtime gap settled on 2026-12-04 is
  implemented: shifts, `stack_overflow`, and `out_of_memory` for lists,
  arrays and strings.
- **Still open in the spec**, each with a temporary choice listed in
  [compiler/README.md](../../compiler/README.md#temporary-choices):
  `to_string` on containers (`#open_to_string_text`) and `==` on a
  program's own types (`#open_automatic_impls`) are type errors; `min` and
  `max` with a NaN give nan (`#open_prelude_traits`); `usize` and `isize`
  are 64 bits (`#size_types`). The work raised new questions too: the exit
  code of a program that does not compile (`#open_compile_exit_code`),
  whether a field may take a keyword's name (`#open_keyword_fields`), and
  how a project's root is found (`#open_project_root`), for which the
  interpreter takes `<project>/src/main.tsc`.
- **Not done yet.** The big and wide number types (`#big_types`) type-check
  but do not run. A program's own traits and impls run, but checks that
  only reject programs, such as coherence (`#coherence`), are left for
  later.
