# Roadmap

The planned order of work, from the prelude to a package manager. Each
milestone says what it needs first, what it settles in the spec, what it
builds, and when it is done. A milestone may start before the one above it
ends, once everything it needs is done.

Design work inside a milestone that takes several steps still becomes a
todo ([todo/README.md](todo/README.md)). This file only orders the work.
Change it when the plan changes, and say why in the
[notes](#notes).

## At a glance

| # | Milestone | Needs | Done when |
| --- | --- | --- | --- |
| 1 | [Prelude](#1-prelude) | | The prelude matches the spec's built-in traits |
| 2 | [Macros](#2-macros) | 1 | An example program defines and uses a macro |
| 3 | [Prelude, part 2](#3-prelude-part-2) | 2 | The prelude derives what it used to write by hand |
| 4 | [Basic I/O](#4-basic-io) | 1 | An example program reads a file and its arguments |
| 5 | [Compiler](#5-compiler) | 3, 4 | Compiled and interpreted runs agree on every example |
| 6 | [C interop](#6-c-interop) | 5 | `std::io` runs on libc through the C interop |
| 7 | [Standard library](#7-standard-library) | 3, 6 | The `std::` modules of `#open_standard_library` exist |
| 8 | [Macros, part 2: inputs](#8-macros-part-2-inputs) | 2, 4 | A macro generates code from a data file |
| 9 | [Packages](#9-packages) | 7 | A project depends on another by version |
| 10 | [Spec freeze and self-hosting](#10-spec-freeze-and-self-hosting) | 9 | The TSC compiler compiles itself (optional) |

Milestone 4 needs only the prelude, so it can run beside 2 and 3.

## Settled already

The compiler milestone might seem to need these decided first. They are:

- **Memory.** Reference counting, which programs never see
  (`#reference_counting`). Values are acyclic, so it never leaks
  (`#acyclic_values`). Freeing a deep value takes no recursion
  (`#resource_panics`).
- **Mutation.** There is none (`#bindings_immutable`,
  `#set_returns_new_array`). An update writes into the old allocation when
  nothing uses the old value again (`#box_reuse`). So the standard
  library's collections are persistent, and fast when used linearly.
- **Generics.** Monomorphized, in `compiler/check/src/mono.rs`.
- **Panics.** A panic ends the program with exit code 101 (`#exit_codes`).
  Nothing catches one, so the compiler needs no unwinding.

## The evaluator stays

The provisional interpreter, `compiler/eval`, was to be deleted once the
compiler runs the example programs. It stays, for two jobs:

- **It runs macros.** Macros run while the program compiles. The decisions
  in [macros-definition-expansion](todo/macros-definition-expansion.md)
  call for an interpreter: an exact step budget, expansion in small rounds
  as calls become ready, and pure macros. Compiled macros would make the
  budget depend on the optimizer, and need a build and a link for each
  round.
- **It is the reference for the compiler.** Every example program and doc
  example runs under both, and the outputs must match.

It already runs from the typed IR of `check`, the IR that the compiler's
code generation will read. Milestone 2 drops the word provisional from
`compiler/eval`, `compiler/README.md`, the [area map](area-map.md) and the
[README](../README.md).

## 1. Prelude

Now in progress.

- **Builds:** the built-in traits and their impls for the built-in types,
  in `std/prelude.tsc` (`#prelude`).
- **Done when:** the prelude declares every built-in trait and impl the
  spec describes, and `cargo test` passes in `compiler/`.

## 2. Macros

- **Needs:** 1.
- **Settles:**
  - [macros-macro-tokens](todo/macros-macro-tokens.md): what a macro reads
    and returns.
  - [macros-definition-expansion](todo/macros-definition-expansion.md):
    what a macro may run and when it runs. Its question on what pure
    excludes also covers `print`, `debug` and, once milestone 6 adds it,
    calling C.
  - How a macro is defined and called, the template (quote) syntax, and
    whether `!` marks a call. These are left out of both todos, so they
    need a todo of their own.
  - Whether a derive can be written as a macro (`#open_automatic_impls`).
- **Builds:**
  - `spec/macros.tscd`, with `macros` in the
    [area index](README.md#area-index).
  - Expansion in `check`: pending names, ready calls, and the error for
    calls that can never be ready.
  - In `eval`: a step count, conversion between the compiler's tokens and
    `TokenTree` values, and running a program that is only partly
    expanded.
  - The extension: macro syntax in `build-grammar.js` (AGENTS.md, rule 3).
- **Done when:** both macro todos are closed, and an example program
  defines a macro, calls it, and passes `tsym test`.

## 3. Prelude, part 2

The prelude rewritten with the macros of milestone 2, and the open
questions that shape every library API settled before the library grows.

- **Needs:** 2.
- **Settles:**
  - Automatic impls, as derive macros (`#open_automatic_impls`).
  - Passing a `Result.Error` along without a match at every step, which
    `#open_programs` lists. Leaning: a prelude macro, so it needs no new
    special form.
  - Which list operations exist (`#open_list_operations`), the text of
    `to_string` (`#open_to_string_text`), whether `Map` stays in the
    prelude (`#open_map`), and a panicking read (`#open_panicking_read`).
- **Builds:** derives in `std/prelude.tsc` in place of impls written by
  hand, where the derived impl is the same.
- **Done when:** the prelude derives every impl it can, and
  `examples/parsing_with_result` passes errors along with the new macro.

## 4. Basic I/O

- **Needs:** 1. Not the macros, so it can run beside 2 and 3.
- **Settles:**
  - What I/O there is (`#open_input_output`): reading standard input,
    writing standard output and standard error, and reading and writing a
    whole file. Errors come back as a `Result`, with an error enum of
    `std::io`.
  - Command-line arguments, and a program's own exit code
    (`#open_arguments_exit_codes`).
  - The module: `std::io`, imported with `mod` (`#open_standard_library`).
    This settles whether `std` is a reserved first segment, also open
    there.
  - How a doc example gives standard input or a file, since the outcome
    words have `prints:` but no input (`#outcome_words`).
- **Builds:** `std/io.tsc`, whose operations are `intrinsic`
  (`#intrinsic`), implemented in `eval`. `tsym run` passes its arguments on
  to the program.
- **Done when:** a new example program, such as a word count, reads a file
  named by its argument and exits with its own code, and its doc examples
  pass `tsym test`.

## 5. Compiler

Native code through LLVM.

- **Needs:** 3 and 4. The compiler does not depend on macro design, since
  it reads the IR after expansion, but it should not start while the
  prelude is still changing shape.
- **Settles first,** in a short spec pass:
  - When a signaling NaN is detected (`#open_signaling_nan`).
  - Which big and wide number types the first compiler supports
    (`#big_types`), and the size types on each target (`#size_types`).
  - How the stack check of `#resource_panics` is made.
  - The exit code for a program that does not compile
    (`#open_compile_exit_code`), and enough of `#open_error_categories`
    for panic reports.
- **Builds:**
  - A crate `compiler/codegen`: the typed IR, after monomorphization, to
    textual LLVM IR (`.ll`), compiled and linked by `clang`. Writing text
    keeps LLVM out of the cargo build, and its version churn with it.
  - A small runtime: counted allocation, freeing without recursion,
    panics, the stack check, and the I/O operations of milestone 4. It is
    written in C at first, so `clang` builds and links it with no cargo
    step.
  - `tsym build`. `tsym run` and `tsym test` keep using the evaluator until
    the compiled runs agree, then `tsym run` compiles. `tsym test --native`
    runs the doc examples compiled.
  - A test that runs every example program and doc example both ways and
    compares their output and exit code.
- **Done when:** that test passes on every release target (macOS and
  Linux, x86_64 and arm64), and a release ships `tsym build`.

## 6. C interop

- **Needs:** 5.
- **Settles:** a new spec entry, with a todo for its design:
  - How a module declares a C function, and how the TSC types map to C
    types.
  - A C pointer as an opaque handle type, with a C function that frees it,
    called when its count reaches zero (`#reference_counting`). TSC has no
    pointer type, so C memory stays behind the handle.
  - Strings across the boundary (`#utf8_strings`).
  - A C call can do anything, so a macro may not reach one (milestone 2).
  - How the evaluator calls C, through `libffi`, or whether code that
    reaches C runs only compiled.
- **Builds:** C declarations in `check`, calls in `codegen`, and the
  evaluator's side of the last question.
- **Done when:** `std::io` calls libc through the C interop, in place of
  runtime operations, and an example program uses a small C library.

## 7. Standard library

One pass, on top of the C interop, so no part is written twice.

- **Needs:** 3 and 6.
- **Settles:** the rest of `#open_standard_library`.
- **Builds:** the `std::` modules: `std::collections` (`hash_map`,
  `rb_tree`, `deque`, sets), strings and formatting, math, processes and
  the environment, and time. The collections are persistent (see
  [Settled already](#settled-already)).
- **Done when:** each module is documented, every doc example passes
  compiled and interpreted, and an example program uses `hash_map`.

## 8. Macros, part 2: inputs

Macros that read files, so code can be generated from data such as tables,
grammars or schemas. Reproducible builds and build caching set the shape:
a macro must still give the same output for the same input.

The compiler reads the file, not the macro. A macro stays pure, and the
decision in
[macros-definition-expansion](todo/macros-definition-expansion.md) that a
macro does no I/O stays as it is. No second kind of macro is needed.

### The form

A new special form, proposed:

```
(include_text "<path>") -> string
```

It names a file of the project. The compiler reads the file while it
compiles, and the form stands for its text as a string literal.

```tsc
; hypothetical: include_text as proposed here
(define banner : string = (include_text "assets/banner.txt"))
    ; banner holds the file's text, read when the program compiles
```

In a macro's arguments it is replaced before the macro runs. The macro sees
one `Literal` token holding a `Str` with the file's text, and the token's
span is the file, so an error the macro reports can point into the data
file.

```tsc
; hypothetical: opcode_table is a macro (#open_macros), and include_text as proposed here
(opcode_table (include_text "data/opcodes.csv"))
    ; opcode_table reads the CSV's text as a string token, and returns an enum and a decoder
```

### Rules

- **The path is a string literal.** It is never computed, so every file a
  program reads can be found in its source, and read by a tool without
  running anything.
- **The path is relative to the project root** (`#module_path`), and stays
  inside it: no absolute path, no `..` that leaves the root, and no link
  that points out of it. Where the root is depends on `#open_project_root`.
- **The file is UTF-8 text** (`#utf8_strings`). One that is not is an error
  at the form. Binary files wait for a byte type.
- **Nothing else can be read.** Not the environment, the clock, the
  network, a directory listing or another program. Nothing is written.
- **Expansions can be cached.** An expansion depends only on the macro and
  the tokens it is given, and the file's text is in the tokens. A build
  expands again only the calls whose files changed. `tsym` can list every
  file a build read.
- **Its name is not `input`.** A special form's name cannot be bound
  (`#builtin_special_forms`), and `input` is a common name for a binding.

### Open questions

- **a. Inputs written by macros.** May a macro put an `include_text` form in
  its output? Leaning: yes. It is read when the output is expanded, and is
  still recorded, but a tool can then find it only by expanding.
- **b. Directories.** Should a form read every file that matches a pattern,
  giving a list of path and text pairs, sorted by path? Leaning: later,
  when a program needs it.
- **c. Facts about the build.** May a macro see the target, such as its
  size types (`#size_types`), or whether this is a release build? Leaning:
  the target only, through a form of its own, since a compiler that cross
  compiles must not let the machine it runs on leak in.
- **d. Size limit.** Does a lint limit the size of a file, as one sets the
  step budget?
- **e. Root.** Relative to the project root, or to the module's own file?
  Leaning: the root, so a module can move without its paths changing.

### Plan

- **Needs:** 2 and 4.
- **Builds:** the rules in `spec/macros.tscd`, the form in `check` and in
  the extension's word lists (AGENTS.md, rule 3), and the expansion cache.
- **Done when:** an example program generates code from a data file, and a
  test shows that changing the file expands only the calls that read it.

## 9. Packages

- **Needs:** 7.
- **Settles:**
  - Where a project's root is (`#open_project_root`), and the module
    structure restrictions of
    [programs-module-structure](todo/programs-module-structure.md).
  - Whether a module can re-export what it imports (`#open_programs`).
  - The manifest: a project's name, version and dependencies, and a lock
    file. Leaning: written in canonical text (`#canonical_text`), so
    `tsym` reads it with the parser it already has.
  - Versions, how they are resolved, and where packages come from: a
    registry, or git repositories at first.
- **Builds:** `tsym add`, fetching and building dependencies, and the
  first canonical packages, moved out of `std::` or new.
- **Done when:** an example project depends on a canonical package by
  version, and builds from a clean checkout.

## 10. Spec freeze and self-hosting

- **Needs:** 9.
- **Freeze:** every open question in the spec (`#open_questions`) is
  settled or deferred by name, and the language is released as 1.0. After
  it, a change that breaks programs needs a new edition.
- **Self-hosting is optional.** It needs the language to be good at
  writing compilers. And until the freeze, every language change would be
  made in two compilers. Decide after the freeze whether it is worth it.
- **If done:** `syntax`, `check`, `eval` and `codegen` are rewritten in TSC
  and built with the Rust compiler, which is kept to bootstrap. **Done
  when** the TSC compiler, built by itself, gives the same output as when
  built by the Rust compiler.

## Beside the milestones

- **A language server** on top of `check`, after milestone 2, so the
  extension stops repeating the compiler's checks in `lints.js` and
  `whitespace.js`.
- **Open questions off the path** above, which can be settled whenever
  they come up (`#open_questions`).

## Notes

- 2026-12-11, starting point: built from the earlier order, prelude →
  macros → prelude part 2 → compiler → basic I/O → macros part 2 (with
  I/O) → stdlib → loading C → stdlib part 2 (lower level) → self-hosting →
  package manager. Changes:
  - Basic I/O comes before the compiler. It is cheap in the evaluator, and
    larger test programs need it.
  - C interop comes before the standard library, so the library is written
    once, not again at a lower level.
  - Macros, part 2 reads files through `include_text` and keeps macros
    pure, in place of macros that do I/O.
  - Packages come before self-hosting, which waits for a spec freeze and
    may be skipped.
  - The evaluator stays, to run macros and to check the compiler.
