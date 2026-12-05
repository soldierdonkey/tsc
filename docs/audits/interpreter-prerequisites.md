# What shapes an interpreter

What has to be designed around before an interpreter can run programs. The
lexer and grammar are settled (11.2), so a tokenizer and parser can be built
now. The runtime decisions that used to block evaluation (argument order,
overflow, division, `to_string` text, `ParseError`, when defines and
defaults are evaluated, `==`, exit codes) are all settled in the spec, with
their reasoning in its `why:` lines.

A plain number, such as 5.1.1, is a section of the spec,
`typed_symbolic_code.tsc`.

The points below are not gaps in the spec. They follow from how the
language is typed, and they change how the interpreter has to be built.

## A type pass comes before evaluation

The language is typed in ways that change what a program does at run time:

- An unsuffixed literal takes its type from where it is written (5.1.1). So
  `300` is an error where a `u8` is expected, and the literal's type
  decides when arithmetic on it overflows.
- `(zero [T])`, `(parse [u32] s)` and `(as [T] x)` choose their impl from a
  type argument, not from a value (7.4.8, 8.6.1). Nothing in the values at
  run time records that type.

A purely dynamic interpreter would get both wrong. At least literal types
and type arguments must be resolved before evaluation. Either type-check
first, or carry the types through evaluation at run time.

## The built-in traits can be hard-coded for now

The prelude's traits are not designed yet (8.1.3, 11.7.7). Section 8 still
gives each built-in a working signature and lists the types that implement
it. So the interpreter can dispatch `+`, `==`, `as` and the other
built-ins on the primitive types directly, and add a program's own impls
(7.5.3) later.

## Automatic impls are unsettled

Automatic impls are not designed yet (11.7.8). Until they are, `==` and
`to_string` on a program's own structs and enums have no defined
behaviour. The programs in section 10 never compare or print a value of
their own types, so they can run without automatic impls. Any program that
does needs them.
