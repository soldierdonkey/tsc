# What shapes an interpreter

What has to be designed around before an interpreter can run programs. The
lexer and grammar are settled (`#open_grammar`), so a tokenizer and parser
can be built now. The runtime decisions that used to block evaluation
(argument order, overflow, division, `to_string` text, `ParseError`, when
defines and defaults are evaluated, `==`, exit codes) are all settled in the
spec, with their reasoning in its `why:` lines.

An id, such as `#literal_types`, names a section, entry or rule of the
spec, `typed_symbolic_code.tsc`.

The points below are not gaps in the spec. They follow from how the
language is typed, and they change how the interpreter has to be built.

## A type pass comes before evaluation

The language is typed in ways that change what a program does at run time:

- An unsuffixed literal takes its type from where it is written
  (`#literal_types`). So `300` is an error where a `u8` is expected, and the
  literal's type decides when arithmetic on it overflows.
- `(zero [T])`, `(parse [u32] s)` and `(as [T] x)` choose their impl from a
  type argument, not from a value (`#unsettled_type_parameter`,
  `#casts_are_methods`). Nothing in the values at run time records that
  type.

A purely dynamic interpreter would get both wrong. At least literal types
and type arguments must be resolved before evaluation. Either type-check
first, or carry the types through evaluation at run time.

## The built-in traits can be hard-coded for now

The prelude's traits are not designed yet (`#operators_are_methods`,
`#open_prelude_traits`). The built-ins (`#builtins`) still gives each
built-in a working signature and lists the types that implement it. So the
interpreter can dispatch `+`, `==`, `as` and the other built-ins on the
primitive types directly, and add a program's own impls (`#impls`) later.

## Automatic impls are unsettled

Automatic impls are not designed yet (`#open_automatic_impls`). Until they
are, `==` and `to_string` on a program's own structs and enums have no
defined behaviour. The example programs (`#example_programs`) never compare
or print a value of their own types, so they can run without automatic
impls. Any program that does needs them.
