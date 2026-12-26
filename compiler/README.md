# compiler

The TSC toolchain, written in Rust as a cargo workspace. For now it holds a
provisional interpreter, which runs TSC programs until the compiler can.
How to run and test a project with it is in the
[README](../README.md#running-tsc-programs).

## Crates

| Crate | What it holds |
| --- | --- |
| `syntax/` | The lexer, the parser and project loading (`#lexical`, `#grammar`, `#file_is_module`), the embedded prelude (`#prelude_module`), and reading doc examples (`#doc_examples`). |
| `check/` | Name resolution, the dependency pass (`#define_dependencies`), the type pass (`#settled_by_arguments`), monomorphization (`#monomorphization`) and the typed IR. `check::check` runs them all on a loaded project. `check::examples` checks each doc example as a program of its own (`#example_checking`). |
| `eval/` | The evaluator, canonical text (`#canonical_text`), and running doc examples (`eval::test_project`). It reads only the typed IR from `check`. |
| `tsym/` | The `tsym` binary: `tsym run <project>`, `tsym test <project> [<path>...]` (`#tsym_test`) and `tsym --version`, and later `tsym build`. `tests/cli.rs` runs it on the example programs and on the small projects of `tests/projects/`. |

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

## Releases

Users install a release of `tsym` with [install.sh](../install.sh)
([README](../README.md#running-tsc-programs)). A release is a GitHub
Release with one prebuilt `tsym` for each platform below. Each is
`tsym-<target>.tar.gz`, holding only the binary (the prelude is compiled
into it), with its checksum in `tsym-<target>.tar.gz.sha256`.

| Target | Built on |
| --- | --- |
| `aarch64-apple-darwin` | macOS, arm64 |
| `x86_64-apple-darwin` | macOS, arm64, cross-compiled |
| `x86_64-unknown-linux-musl` | Linux, x86_64 (static, so any distribution runs it) |
| `aarch64-unknown-linux-musl` | Linux, arm64 (static) |

The version is the workspace's, `version` in `Cargo.toml`, which
`tsym --version` prints. It stays at 0.0.0 until the first release. Change
it only by releasing, from the repo root, on an up-to-date `main` with a
clean working tree:

```sh
./release.sh 0.1.0
```

[release.sh](../release.sh) sets the version in `Cargo.toml` and
`Cargo.lock`, runs `cargo test`, commits `compiler: release v0.1.0` and
tags it `v0.1.0`. Then it asks before pushing `main` and the tag. Pushing
the tag starts [.github/workflows/release.yml](../.github/workflows/release.yml),
which checks the tag against `tsym --version`, runs `cargo test`, builds
each target and publishes the release with generated notes. Its progress
is on the repo's Actions page. If you answer no, the script prints the
commands to push later or to undo the commit and tag.

## Decisions

Settled on 2026-12-04 and 2026-12-05, when the interpreter was built, and
Canonical impls on 2026-12-21. Code comments cite them by name, as in
"Shortcuts, in compiler/README.md".

| Decision | What holds |
| --- | --- |
| Target | TSC is compiled. The interpreter is provisional, and is retired once the compiler runs the example programs. |
| Behaviour | The interpreter follows the spec. A question it meets about what a program does goes in the spec's open questions, since it applies to the compiler too, never into the interpreter alone. Where the spec is open, the interpreter leaves the feature out or makes a temporary choice, listed below and marked in code. |
| Language | Rust, the compiler's language too, so the passes are written once. Its fixed-width integers match `#integer_overflow` and `#shift_width`. |
| Shared front end | The lexer, parser, dependency pass and type pass are the compiler's own front end, built to be kept: source spans, real diagnostics, and a typed IR codegen can use. The compiler needs the type pass and the dependency pass unchanged, and `#settled_by_arguments` keeps the type pass small. The evaluator is its own crate, so the interpreter is easy to retire. |
| Prelude | The built-in traits and their impls for the built-in types are the prelude's source, `std/prelude.tsc` (`#prelude`), which `syntax/src/prelude.rs` embeds and adds to every project. The type pass checks it like any module. Only the operations of its intrinsic entries (`#intrinsic`) are hard-coded: `check/src/builtins.rs` names them and `eval/src/builtins.rs` runs them. |
| Types at run time | The evaluator runs on the typed IR, after the type pass, and holds no type in a value. The IR gives the type wherever one is needed. |
| Canonical impls | Canonical text can reach a program's own `Canonical` impl at any part of a value (`#magic_per_part`). Monomorphization makes the instance of each one and records it in `Program::canonical_impls`, so every instance still comes from monomorphization, and the evaluator, which holds no types (Types at run time), never has to find one. The containers' own `Canonical` impls stay intrinsic, unlike their comparisons, since the evaluator needs the walk through a value's parts for magic anyway. Milestone 3 of the [roadmap](../docs/roadmap.md#3-compiler) replaces the table. |
| Size types | `usize` and `isize` are 64 bits (`#size_types`). |
| Big and wide numbers | Left out: `ubig`, `ibig`, `f128` and `f256` (`#big_types`, `#fixed_size_floats`). The type pass accepts them; the evaluator stops with "not supported by the interpreter yet". Added in milestone 6 of the [roadmap](../docs/roadmap.md). |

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
- A cycle of supertraits is reported once for each group too, at the first trait
  of the group in file order, naming the shortest cycle from it
  (`#supertrait_cycles`).
- What a call or another form makes of a mistake that has a report gets none of
  its own, where the compiler can tell that it only follows. Two values that
  differ, with no type written for either, keep all their reports, since either
  may be the wrong one.
- One mistake can hide another until it is corrected. The arguments of a type,
  for example, are read up to the first one that has no value. So in
  `[Grid (- N M) [4]]`, with a Grid of two value parameters and no bound that
  proves the subtraction, the brackets around 4 have no report yet.
- The wording of a failed example's report (`#failed_example_report`) and
  of a `tsym test` path error is chosen here.

### tsym

- A program that does not compile exits with 1 (`#open_compile_exit_code`),
  in `tsym test` too. So does a run that meets a feature the interpreter does
  not run yet, which is no panic of the program.
- A command line tsym does not understand prints the usage and exits with 2.
- `tsym test` writes its report to standard output, and `debug`'s output to
  standard error.

### The type pass

- An unsuffixed integer literal does not take a float type from where it
  stands (`#open_float_from_integer`).
- Impl lookup searches every impl of the program, not only the module's
  search scope (`#impl_search_scope`). By the orphan rule the two agree for
  a program that compiles.
- A message shows a type or trait of another module by its name alone, `Thing`
  and not `shapes::Thing` (`#open_error_categories`). So where one says which
  type arguments to write, such a type still needs its prefix, except in the
  call suggested for an uncalled variant (`#uncalled_variant`), which has it
  (`#prefix_qualified_access`,
  [compiler-module-names-in-messages](../docs/todo/compiler-module-names-in-messages.md)).
- Two types that canonical text writes in one way look the same in a message
  too, so a mismatch can show one text both as expected and as found
  (`#open_generic_type_text`).

### Checks left for later

The type pass leaves out checks that only reject programs and that no example
needs, so a program that breaks one may still run: the orphan rule and overlap
(`#coherence`, `#latent_overlap`), `#bounds_must_not_grow`, `#covered_outputs`,
`#impl_input_parameters`, `#duplicate_bounds`, the order check of
`#bounds_settle_outputs`, `#recursive_groups`, `#no_inline_recursion`,
`#uninhabited`, `#contradictory_bounds`, `#redundant_value_parameters`,
`#no_generic_function_headers`, `#no_generic_function_bounds`, `#sum_overflow`,
`#private_in_public`, and every lint and warning. Of `#sum_overflow`, only what
a copy shows is left out. A sum that the types at a call show is checked
(`#value_argument_fits_kind`). One inside the callee is not, nor one that
flattening takes out of its signature, and such a program may crash the
interpreter. Where two impls overlap, lookup takes the first whose bounds hold.
In a copy it is the first that also gives the outputs that the type pass found,
so a generic body and its copy may use different ones, but only of the same
type. If an impl's output is an expression, such as `(+ N 1)`, the copy may find
none, and the program is refused with "no impl runs who here". The overlap
check, once built, has to prove the bounds of each impl as goals of their own,
with no goal on the stack yet (`#goal_stack`): an impl whose bound holds only
through the other impl overlaps it, whichever comes first. It has to skip an
impl with a mistake of its own (`ImplInfo::refused`) and a trait whose inputs
are not known (`TraitInfo::inputs_unknown`), or that mistake gets a second
report. The order check of `#bounds_settle_outputs` has to look at the forall
list of a function type too, as in an annotation. An impl that breaks
`#bounds_must_not_grow` can also make compiling never end, as lookup then goes
from each bound to a bigger one. A bound brings at most 4096 goals into scope,
itself and its supertraits, each once. Only a chain of thousands of traits has
more, or traits that hand on six or more parameters in many orders. A valid
program that needs a supertrait beyond those is refused. Growth that shows only
in a copy (`#no_growing_recursion`), as through a method that only a bound
proves, is found by a limit while the copies are made: more than 64 steps on a
chain of copies of one method, each at bigger types than the one before, or type
arguments of more than 4096 parts on such a chain. A valid program that needs
more is refused. Not every program that grows gets there: if its types grow only
once in very many copies, as those of a binary counter written in types do,
compiling takes time and memory without end. A type that breaks
`#recursive_groups` is found only where canonical text needs its parts. The
check of `#exhaustive_match` counts no arm with a pattern other than `_` between
two `..`, nor, for an array of a generic length, one with an item other than
`_`, so a match that only such arms make exhaustive is refused. A match with no
arm that matches everything can take a time exponential in the size of its
patterns: one on a list of lists, with seven arms for each end and 18 in all,
takes 15 s in a release build. For a match, a type is taken to have a value
(`#uninhabited`) if finding out takes more than 4096 parts of types, so an
exhaustive match on such a type may be refused. Of the rules of docs, only
example entries are read: `#doc_summary`, `#entry_order`, `#doc_needs` and
`#code_spans` are not checked.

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
- `set` and `set_at` copy every item each time, whether or not the old list
  or array is used again. When an update writes in place is open
  ([lints-memory-lints](../docs/todo/lints-memory-lints.md)).
- A list pushed into itself, as a part of the item, is never freed: after
  `(push kids (Node kids = kids))` the item sits in the buffer it refers to.
  `#acyclic_values` says that reference counting never leaks. No value
  differs, but the program keeps the memory until it ends.
- No signaling NaN can arise, since no operation makes one, so nothing
  checks for one (`#nan_comparison`).
- A value too deep to write as text panics with kind `stack_overflow`.
- In canonical text, a type argument can hold the type of a generic function,
  whose type parameters have names. For data, they are the names that its place
  gives: an empty `(list [[[forall A] A -> A] -> u8])` that is passed as a list
  of `[[[forall B] B -> B] -> u8]` is written with B. The groups on a function's
  path keep the names in the type arguments that the function was made with,
  wherever it is passed. The order of the bounds in such a type, and those that
  are repeated or implied, which make no difference either (`#forall_bounds`),
  go with the names. A function's own type keeps the names of an alias's forall
  list, also inside a list with the same names, so two types can have one text
  (`#open_generic_type_text`).

### The prelude

- The prelude is the last module of every project, and its module is taken
  first when defines are ordered, as if prepended (`#prelude_module`,
  `#define_order_walk`). Its own doc examples are not the project's:
  `tsym test` leaves them out, and `cargo test` runs them, and checks that
  every trait has one.
- An intrinsic `==` on a `[Map K V]` that holds a program's own struct or
  enum is not supported yet: the intrinsic cannot call the item's own impl,
  and the prelude cannot go through a map's entries in TSC (`#open_map`). It
  stops with "not supported by the interpreter yet". No program can build a
  map yet, so none reaches it.

### Doc examples

- A `warning:` outcome is left unchecked, since the interpreter runs no
  lints, and the report says so on a line of its own, without failing the
  example.
- An error of the project, in any module, fails every chosen example whose
  program has it too, and is repeated for each. `tsym test` checks the
  project once more by itself, and reports first the errors that no example
  shows (`#project_errors_tested`).
- A mod form in an example does not load its module, though an example is a
  program of its own (`#example_scope`). If the project imports the module
  nowhere, the mod form has no report, even if there is no such module, and a
  use of its prefix is an error, "shape is not a prefix; no mod form binds it".
- `tsym test` does not report that `main.tsc` has no main, with examples or
  without (`#open_project_root`). So a project that is only a library can be
  tested, though `tsym run` refuses it.
