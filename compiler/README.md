# compiler

The TSC toolchain, written in Rust as a cargo workspace. For now it holds a
provisional interpreter, which runs TSC programs until the compiler can.
How to run and test a project with it is in the
[README](../README.md#running-tsc-programs).

## Crates

| Crate | What it holds |
| --- | --- |
| `syntax/` | The lexer, the parser and project loading (`#lexical`, `#grammar`, `#file_is_module`), and reading doc examples (`#doc_examples`). |
| `check/` | Name resolution, the dependency pass (`#define_dependencies`), the type pass (`#settled_by_arguments`), monomorphization (`#monomorphization`) and the typed IR. `check::check` runs them all on a loaded project. `check::examples` checks each doc example as a program of its own (`#example_checking`). |
| `eval/` | The evaluator, canonical text (`#canonical_text`), and running doc examples (`eval::test_project`). It reads only the typed IR from `check`. |
| `tsym/` | The `tsym` binary: `tsym run <project>` and `tsym test <project> [<path>...]` (`#tsym_test`), and later `tsym build`. `tests/cli.rs` runs it on the example programs and on the small projects of `tests/projects/`. |

`syntax` and `check` are the compiler's own front end and are kept. `eval`
is provisional: it is deleted when the interpreter is retired, once the
compiler runs the example programs.

The crates use only `std`. A commit that adds a dependency says why.

## Building and testing

Needs stable Rust (edition 2024). From this folder:

```sh
cargo build
cargo test
cargo run -p tsym -- run ../examples/fizzbuzz
cargo run -p tsym -- test ../examples/fizzbuzz
```

Run `cargo test` after every change here, and say so in the commit body
([AGENTS.md](../AGENTS.md)).

## Decisions

Settled on 2026-12-04 and 2026-12-05, when the interpreter was built. Code
comments cite them by name, as in "Shortcuts, in compiler/README.md".

| Decision | What holds |
| --- | --- |
| Target | TSC is compiled. The interpreter is provisional, and is retired once the compiler runs the example programs. |
| Behaviour | The interpreter follows the spec. A question it meets about what a program does goes in the spec's open questions, since it applies to the compiler too, never into the interpreter alone. Where the spec is open, the interpreter leaves the feature out or makes a temporary choice, listed below and marked in code. |
| Language | Rust, the compiler's language too, so the passes are written once. Its fixed-width integers match `#integer_overflow` and `#shift_width`. |
| Shared front end | The lexer, parser, dependency pass and type pass are the compiler's own front end, built to be kept: source spans, real diagnostics, and a typed IR codegen can use. The compiler needs the type pass and the dependency pass unchanged, and `#settled_by_arguments` keeps the type pass small. The evaluator is its own crate, so the interpreter is easy to retire. |
| Shortcuts | Only the interpreter may hard-code the built-in traits on the built-in types (`#prelude`): `check/src/prelude.rs` and `eval/src/builtins.rs`. Neither is a rule of the language. |
| Types at run time | The evaluator runs on the typed IR, after the type pass, and holds no type in a value. The IR gives the type wherever one is needed. |
| Size types | `usize` and `isize` are 64 bits (`#size_types`). |
| Big and wide numbers | Left out: `u128` and wider, `ubig`, `ibig`, `f128`, `f256` (`#big_types`). The type pass accepts them; the evaluator stops with "not supported by the interpreter yet". Added when a program needs them. |

## Temporary choices

Each is marked in code. Each lasts until the spec settles the question it
names.

### Project loading and reports

- The entry module is `<project>/src/main.tsc` and the root is
  `<project>/src/` (`#open_project_root`).
- The project is the modules loaded from the entry module through mod
  forms. A file no mod form names is neither checked nor tested, and a
  `tsym test` path to it is an error that says so. The spec does not say
  whether such a file is part of the project (`#file_is_module`).
- A report is laid out like the panic line of `#exit_codes`:
  `<file>:<line>: error (<category>): <message>`, with `<file>` the path
  from the project folder (`#open_error_categories`). Where no category of
  `#open_error_categories` fits, a provisional one is used: `token`,
  `literal`, `syntax`, `doc`, `module`, `name`, `cycle`, `type`, `bracket`,
  `match` and `impl`, listed in `syntax/src/diag.rs`.
- A cycle of defines is reported once for each group of defines that need
  each other, at the last one evaluated in file order, naming the shortest
  cycle from it. Where its message starts is part of a report's wording.
- The wording of a failed example's report (`#failed_example_report`) and
  of a `tsym test` path error is chosen here.

### tsym

- A program that does not compile exits with 1 (`#open_compile_exit_code`).
  So does a run that meets a feature the interpreter does not run yet,
  which is no panic of the program.
- A command line tsym does not understand prints the usage and exits with 2.
- `tsym test` writes its report to standard output, and `debug`'s output to
  standard error.

### The type pass

- An unsuffixed integer literal does not take a float type from where it
  stands (`#open_float_from_integer`).
- A generic function named bare, as in `first_or`, has its generic type
  (`#forall_in_type`). Binding it, passing it or giving it as a define's
  value without its type arguments is the error of
  `#unsettled_type_parameter`.
- A generic function value is instantiated only when it is a define's or a
  let's own fn literal. Monomorphization does not follow one that reaches
  its use another way, such as a function's result.
- Impl lookup searches every impl of the program, not only the module's
  search scope (`#impl_search_scope`). By the orphan rule the two agree for
  a program that compiles.
- `==` on a program's own types and `to_string` on containers are type
  errors (no impl), since automatic impls and container text are open
  (`#open_automatic_impls`, `#open_to_string_text`).

### Checks left for later

The type pass leaves out checks that only reject programs and that no
example needs, so a program that breaks one may still run: the orphan rule
and overlap (`#coherence`, `#latent_overlap`), `#bounds_must_not_grow`,
`#covered_outputs`, `#impl_input_parameters`, `#supertraits_required`,
`#supertrait_cycles`, `#supertrait_bare_parameters`, `#duplicate_bounds`,
the order check of `#bounds_settle_outputs`, `#recursive_groups`,
`#no_inline_recursion`, `#uninhabited`, `#contradictory_bounds`,
`#redundant_value_parameters`, `#subtraction_needs_bound` in a signature,
`#sum_overflow`, `#private_in_public`, and every lint and warning.
`#no_growing_recursion` is found only by a limit on how deeply
monomorphization nests types. The facts of `#facts_in_scope` are chained as
difference constraints, without the intervals, so a fact only an interval
proves is not proved. Of the rules of docs, only example entries are read:
`#doc_summary`, `#entry_order`, `#doc_needs` and `#code_spans` are not
checked.

### The evaluator

- `eval::with_stack` runs a program on a thread with a 256 MiB stack, and
  turns its last 4 MiB into a `stack_overflow` panic (`#resource_panics`).
  The type pass runs on that thread too, since the typed IR holds `Rc`s.
- parse to a float type reads a decimal integer such as 5 too
  (`#open_float_from_integer`). A string that ends too early, such as "5."
  or "-", is Invalid at its length.
- Only lists, arrays and strings panic with kind `out_of_memory` when they
  cannot grow. Every other allocation still stops the process when it
  fails.
- No signaling NaN can arise, since no operation makes one, so nothing
  checks for one (`#nan_comparison`).
- No program can write a Canonical impl until the prelude is loaded (see
  below), so canonical and canonical_of give the same text, and
  `#canonical_text_checks` has nothing to check. A value too deep to write
  as text panics with kind `stack_overflow`.

### Until the prelude is loaded

The spec declares the prelude's traits (`#prelude`), but the interpreter
does not load `std/prelude.tsc` yet: the todo
[builtins-prelude-traits](../docs/todo/builtins-prelude-traits.md) does
that. Until then the traits are hard-coded, and differ from the spec:

- The traits keep their old working names, Powf, Unwrap and Bineq, and
  bitwise is one trait, Bits. min, max and clamp are the methods of a
  trait named MinMax, not of PartialOrd (`#min_max_clamp`). Eq, Ord, Num,
  Scale and the six bitwise traits do not exist, and neither does `!=`.
- `<` and the rest work on the numerical types only, not on string, char,
  bool or the containers (`#ordered_types`).
- The cast pairs follow the earlier rules: TryAs goes between any two
  integers, between any two floats, and from an integer to char, but never
  between integers and floats (`#try_as`). try_as from f64 to f32 rounds to
  the nearest f32, and gives Option.None only outside f32's range. char
  widens to u32, every wider unsigned type and ibig, but not to the signed
  types `#as_widens` makes wider by transitivity.

### Doc examples

- A `warning:` outcome is left unchecked, since the interpreter runs no
  lints, and the report says so on a line of its own, without failing the
  example.
- An error from outside the example, such as one in its module, fails every
  example of the module.
