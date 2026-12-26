# Roadmap

The planned order of work, from the prelude to a package manager. Each
milestone says what it needs first, what it settles in the spec, what it
builds, and when it is done. A milestone may start before the one above it
ends, once everything it needs is done.

Design work inside a milestone that takes several steps still becomes a
todo ([todo/README.md](todo/README.md)). This file only orders the work.
Change it when the plan changes, and say why in the
[notes](#notes). Every open question of the spec and of the todos is
assigned to a milestone in [open questions](#open-questions) (AGENTS.md,
rule 10).

## At a glance

| # | Milestone | Needs | Done when |
| --- | --- | --- | --- |
| 1 | [Prelude](#1-prelude), done | | The prelude matches the spec, and the evaluator runs all of it but the widest numbers |
| 2 | [Basic I/O](#2-basic-io) | 1 | An example program reads a file and its arguments |
| 3 | [Compiler](#3-compiler) | 2 | The JIT runs every example as the evaluator did, and the evaluator is deleted |
| 4 | [Macros](#4-macros) | 3 | An example program defines and uses a macro |
| 5 | [Prelude, part 2](#5-prelude-part-2) | 4 | The prelude derives what it used to write by hand |
| 6 | [C interop](#6-c-interop) | 3 | `std::io` runs on libc through the C interop |
| 7 | [Standard library](#7-standard-library) | 5, 6 | The `std::` modules of `#open_standard_library` exist |
| 8 | [Macros, part 2: inputs](#8-macros-part-2-inputs) | 4 | A macro generates code from a data file |
| 9 | [Packages](#9-packages) | 7 | A project depends on another by version |
| 10 | [Spec freeze and self-hosting](#10-spec-freeze-and-self-hosting) | 9 | The TSC compiler compiles itself (optional) |

Milestone 6 needs only the compiler, so it can run beside 4 and 5.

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

## One implementation, through LLVM

TSC has one implementation of what a program does: the compiler's code
generator. LLVM is linked into `tsym` as a library, and runs that code in
three ways:

| Command | How it runs |
| --- | --- |
| `tsym test`, `tsym run` | Program mode, in LLVM's JIT (ORC), inside `tsym`. No linker. |
| Macro expansion | Macro mode, in the same JIT, while the program compiles ([milestone 4](#4-macros)). |
| `tsym build` | Program mode, for the target: optimized, written as an object file, then linked. |

- **Why a JIT, and not an interpreter.** Macros need code run while the
  program compiles. With an interpreter beside the compiler, the language
  would have two implementations that must agree. An interpreter of LLVM IR
  would avoid that, but it runs far slower than JIT code, and LLVM's own is
  no longer maintained. The JIT, at `-O0` and compiling each function when
  it is first called, starts in milliseconds.
- **The evaluator is temporary.** `compiler/eval` stays while the compiler
  is built, as the reference that compiled runs are compared against. It is
  deleted at the end of [milestone 3](#3-compiler), as its docs already
  say.
- **The cost is the build.** LLVM is a pinned major version, linked
  statically into every release of `tsym`. Contributors install that
  version. Upgrading it is a change of its own.

## 1. Prelude

Done on 2026-12-21.

- **Builds:**
  - The built-in traits and their impls for the built-in types, in
    `std/prelude.tsc` (`#prelude`). Done as of 2026-12-11.
  - What kept the evaluator from being the compiler's reference in
    milestone 3: comparing containers of a program's own types
    (`#equality`, `#ordered_types`), a program's own `Canonical` impls
    (`#canonical_and_magic`), the integer types of 128 and 256 bits
    (`#fixed_size_integers`), doc examples for every trait, and a
    provisional set of list operations (`#provisional_list_operations`).
    Done as of 2026-12-21.
- **Optional, still open:** the script of
  [builtins-prelude-generator](todo/builtins-prelude-generator.md), which
  generates the prelude's long lists of impls. It only makes the prelude
  easier to change, so the milestone is done without it, and it may come
  whenever adding a type or a trait gets costly.
- **Leaves for later:** `f128`, `f256`, `ubig` and `ibig`
  ([milestone 6](#6-c-interop)), and the parts of the prelude the spec
  defers ([milestone 5](#5-prelude-part-2)).
- **Done when:** the evaluator runs all of the prelude but those four
  number types, every trait has a doc example, and `cargo test` passes in
  `compiler/`.

## 2. Basic I/O

Before the compiler, since it is cheap in the evaluator and lets the
compiler be tested on larger programs.

- **Needs:** 1.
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

## 3. Compiler

Native code through LLVM, linked into `tsym`.

- **Needs:** 2.
- **Settles first,** in a short spec pass:
  - When a signaling NaN is detected (`#open_signaling_nan`).
  - The size types on each target (`#size_types`,
    `#open_size_type_widths`). The compiler supports
    the integer types up to 256 bits, as the evaluator does from
    milestone 1. `f128`, `f256`, `ubig` and `ibig` wait for
    [milestone 6](#6-c-interop) (`#big_types`).
  - How the stack check of `#resource_panics` is made.
  - The exit code for a program that does not compile
    (`#open_compile_exit_code`), and the categories of errors and panics
    with the wording of their reports (`#open_error_categories`). Built
    programs write the panic line, so it is fixed before a release ships
    `tsym build`.
  - The literal rules (`#open_float_from_integer`,
    `#open_number_literals`). They decide which programs type-check, so a
    change after 1.0 breaks programs, and they meet the compiler where
    literal types meet the target's widths.
  - When a value is used again, and so when a copy or a `set` writes in
    place and whether a call passes ownership of its argument
    ([lints-memory-lints](todo/lints-memory-lints.md)). `codegen` and its
    calling convention are built on it.
- **Builds:**
  - A crate `compiler/codegen`, on `inkwell`: the typed IR, after
    monomorphization, to LLVM IR, in program mode.
  - The runtime, emitted by `codegen` as LLVM IR: counted allocation,
    freeing without recursion, panics, the stack check, the I/O operations
    of milestone 2. It calls the system's C library for memory and output.
    Parts of it can move into the prelude later.
  - Canonical text for every type (`#canonical_of_magic`), which `debug`
    writes and doc examples compare, as IR that monomorphization writes:
    one text function per type, which calls a program's `Canonical` impl
    or builds magic's form from its parts' functions. The evaluator and
    `codegen` both run it, so there is one walk. It takes the place of
    the evaluator's own walk of milestone 1, which looks a program's impls
    up in a table that monomorphization makes (`Program.canonical_impls`,
    in `compiler/check/src/mono.rs`).
  - The JIT, for `tsym test` and `tsym run`.
  - `tsym build`: optimized for the target, an object file written by
    LLVM, linked by the system's `cc` with the C library. On macOS that is
    `clang` from the command-line tools, which every macOS program links
    through; on Linux, any `cc`.
  - A test that runs every example program and doc example under the JIT,
    the built binary and the evaluator, and compares their output and exit
    code.
  - LLVM in the release workflow, on every target.
- **Then:** once that test passes on every release target (macOS and
  Linux, x86_64 and arm64), `tsym test` and `tsym run` use the JIT, and
  `compiler/eval` is deleted, with its rows in the
  [area map](area-map.md).
- **Done when:** the evaluator is deleted and a release ships
  `tsym build`.

## 4. Macros

- **Needs:** 3.
- **Settles:**
  - [macros-macro-tokens](todo/macros-macro-tokens.md): what a macro reads
    and returns.
  - [macros-definition-expansion](todo/macros-definition-expansion.md):
    what a macro may run and when it runs. Its question on what pure
    excludes also covers `print`, `debug` and calling C
    ([milestone 6](#6-c-interop)).
  - How a macro is defined and called, the template (quote) syntax, and
    whether `!` marks a call. These are left out of both todos, so they
    need a todo of their own.
  - Whether a derive can be written as a macro (`#open_automatic_impls`).
  - Small questions of syntax that macros touch: structs with no fields
    (`#open_empty_struct`), which macros that make marker types need, and
    fields with a keyword's name (`#open_keyword_fields`), which the
    token design already touches, since `Ident.new` fails on a keyword.
    Also where `..source` goes in a copy (`#open_copy_source_form`), and
    whether a pattern's named fields may come in any order
    (`#open_pattern_field_order`), since macros generate copies and
    patterns. Each is cheap now and breaks programs after 1.0.
- **Builds:**
  - `spec/macros.tscd`, with `macros` in the
    [area index](README.md#area-index).
  - Expansion in `check`. Today `check` runs each pass once over the whole
    project. Expansion runs them again as the program grows: resolve what
    can be resolved, with pending names; find the ready calls; type-check,
    monomorphize and check the purity of each call's reach; run it; splice
    in its output; repeat. An error names the calls that can never be
    ready.
  - Macro mode in `codegen`, described below.
  - The extension: macro syntax in `build-grammar.js` (AGENTS.md, rule 3).
- **Done when:** both macro todos are closed, and an example program
  defines a macro, calls it, and passes `tsym test`.

### Macro mode

A macro's reach is the macro and everything its body uses. It is compiled
in groups: the items that use each other, which must be compiled together
(`#global_scope`), and are most often one define. Expansion is monotone
(`#unique_top_level_names`, `#no_overlap`), so a compiled group never needs
compiling again as the program grows. Each group is its own LLVM module in
the JIT, so the prelude's groups are compiled once and shared by every
macro.

Macro mode differs from program mode only in this:

- **A step count.** Each call and each `recur` adds one, and running out of
  the budget is a panic. The count is in the generated code, so it is the
  same whatever the optimizer does.
- **An arena for each call.** A macro's memory is freed when its call
  returns, after its output is copied out. A panic leaks nothing, and a
  memory limit can be added later, like the step budget.
- **Panics return to the compiler.** A trampoline, emitted as IR, calls
  `setjmp` and then the macro, and a panic jumps back to it. Only JIT frames
  are skipped, never Rust frames. Nothing needs unwinding, since nothing
  catches a panic. The compiler reports it at the call.
- **Its own thread,** with a stack of fixed size, so the stack check of
  `#resource_panics` makes running out of stack a panic, not a crash of
  `tsym`.
- **Fixed semantics.** What depends on the target, such as the size types
  (`#size_types`), has one meaning in a macro, so a compiler that cross
  compiles cannot let the machine it runs on change a macro's output.

The compiler builds the call's tokens as `TokenTree` values in the arena,
laid out as `codegen` lays out that enum, calls the macro, and reads back
the `TokenStream` it returns. An expansion is cached by the hash of its
groups and of its tokens, so an unchanged call does not run again on the
next build.

## 5. Prelude, part 2

The prelude rewritten with the macros of milestone 4, and the open
questions that shape every library API settled before the library grows.

- **Needs:** 4.
- **Settles:**
  - Automatic impls, as derive macros (`#open_automatic_impls`), with a
    structural `==` for a program's types (`#open_structural_equality`),
    and a general rule for the indirection types
    (`#open_indirection_rule`), so derives work on a program's own
    containers.
  - Variadic functions (`#open_variadic_functions`), and with them impls
    over every function type (`#open_function_impls`). Settled beside
    `list` and `array` as macros: if macros cover the variadic cases,
    the answer may be no variadic functions.
  - The numeric API the standard library builds on: a total order on
    floats (`#open_float_total_order`), and a type's limits
    (`#open_type_constants`).
  - Passing a `Result.Error` along without a match at every step
    (`#open_error_passing`). Leaning: a prelude macro, so it needs no new
    special form.
  - The parts of the prelude that the spec defers, left out of
    milestone 1:
    - The list operations for good (`#open_list_operations`), in place of
      the provisional set of milestone 1 (`#provisional_list_operations`).
    - Reading a string by char, perhaps with `as_chars`, beside the reads
      by byte of milestone 1 (`#open_list_operations`, `#string_bytes`).
    - The text of `to_string` for the containers (`#open_to_string_text`).
    - The bound on a map's keys, and whether `Map` stays in the prelude
      (`#open_map`). Until then, a `Map` whose keys or values are a
      program's own types cannot be compared, since the prelude cannot
      yet go through a map's entries in TSC.
  - A panicking read (`#open_panicking_read`).
- **Builds:**
  - Derives in `std/prelude.tsc` in place of impls written by hand, where
    the derived impl is the same.
  - Possibly `list` and `array` as prelude macros. They are special
    built-ins only because they take any number of arguments
    (`#list_special_builtin`, `#open_variadic_functions`), which a macro
    can.
- **Done when:** the prelude derives every impl it can, and
  `examples/parsing_with_result` passes errors along with the new macro.

## 6. C interop

- **Needs:** 3.
- **Settles:** a new spec entry, with a todo for its design:
  - How a module declares a C function, and how the TSC types map to C
    types.
  - A C pointer as an opaque handle type, with a C function that frees it,
    called when its count reaches zero (`#reference_counting`). TSC has no
    pointer type, so C memory stays behind the handle.
  - Strings across the boundary (`#utf8_strings`).
  - A C call can do anything, so a macro may not reach one.
  - How `f128`, `f256`, `ubig` and `ibig` are built (`#big_types`): on a
    C library, in TSC on top of the integer types, or, for `f128`, on
    LLVM's own `fp128` where the target has it.
- **Builds:** C declarations in `check`, and calls in `codegen`. The JIT
  finds C functions in the libraries loaded into `tsym`, so `tsym test` can
  run code that calls C. The four number types above, with their prelude
  impls running.
- **Done when:** `std::io` calls libc through the C interop, in place of
  runtime operations, an example program uses a small C library, and
  every numerical type of the spec runs.

## 7. Standard library

One pass, on top of the C interop, so no part is written twice.

- **Needs:** 5 and 6.
- **Settles:** the rest of `#open_standard_library`.
- **Builds:** the `std::` modules: `std::collections` (`hash_map`,
  `rb_tree`, `deque`, sets), strings and formatting, math, processes and
  the environment, and time. The collections are persistent (see
  [Settled already](#settled-already)).
- **Done when:** each module is documented, every doc example passes
  under the JIT and built, and an example program uses `hash_map`.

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
- **Expansions can be cached.** The file's text is in the tokens a macro
  is given, so the cache of [macro mode](#macro-mode) needs nothing new. A
  build expands again only the calls whose files changed. `tsym` can list
  every file a build read.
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
  the target only, through a form of its own. Macro mode fixes the
  semantics a macro runs with, but a macro may still need to generate
  different code for different targets.
- **d. Size limit.** Does a lint limit the size of a file, as one sets the
  step budget?
- **e. Root.** Relative to the project root, or to the module's own file?
  Leaning: the root, so a module can move without its paths changing.

### Plan

- **Needs:** 4.
- **Builds:** the rules in `spec/macros.tscd`, and the form in `check` and
  in the extension's word lists (AGENTS.md, rule 3).
- **Done when:** an example program generates code from a data file, and a
  test shows that changing the file expands only the calls that read it.

## 9. Packages

- **Needs:** 7.
- **Settles:**
  - Where a project's root is (`#open_project_root`), and the module
    structure restrictions of
    [programs-module-structure](todo/programs-module-structure.md).
  - Whether a module can re-export what it imports (`#open_reexports`).
  - The manifest: a project's name, version and dependencies, and a lock
    file. Leaning: written in canonical text (`#canonical_text`), so
    `tsym` reads it with the parser it already has.
  - Versions, how they are resolved, and where packages come from: a
    registry, or git repositories at first.
  - Whether a lint can be set for a whole project, which is a question of
    the manifest (`#open_linting`).
- **Builds:** `tsym add`, fetching and building dependencies, and the
  first canonical packages, moved out of `std::` or new.
- **Done when:** an example project depends on a canonical package by
  version, and builds from a clean checkout.

## 10. Spec freeze and self-hosting

- **Needs:** 9.
- **Freeze:** every open question in the spec (`#open_questions`) is
  settled or deferred by name, and the language is released as 1.0. After
  it, a change that breaks programs needs a new edition. Settled at the
  freeze: the lint `long_identifier`, whose name and limit are provisional
  (`#open_long_identifier`), and whether a function value keeps its
  defaults (`#open_function_defaults`), which changes which function types
  are equal, so it cannot wait past 1.0, and whether an arm that can never
  apply warns (`#open_unreachable_arm`), since lint names are public once
  released, and whether a repeated goal may succeed for recursive types
  (`#open_structural_cycles`), since impls that only a repeat keeps apart
  could then overlap. Deferred past 1.0 by name: the questions whose
  answers only let more programs compile, and `#open_generic_type_text`
  ([open questions](#open-questions)).
- **Self-hosting is optional.** It needs the language to be good at
  writing compilers. And until the freeze, every language change would be
  made in two compilers. Decide after the freeze whether it is worth it.
- **If done:** `syntax`, `check` and `codegen` are rewritten in TSC,
  calling LLVM's C API through the C interop, and built with the Rust
  compiler, which is kept to bootstrap. **Done when** the TSC compiler,
  built by itself, gives the same output as when built by the Rust
  compiler.

## Beside the milestones

- **A language server** on top of `check`, after milestone 4, so the
  extension stops repeating the compiler's checks in `lints.js` and
  `whitespace.js`. It links LLVM too, to expand macros. The wording of
  diagnostics is settled with it (`#open_diagnostic_wording`), and so is
  each lint's message and which warnings belong to the compiler rather
  than a separate linter (`#open_linting`).

## Open questions

Each open question of the spec, and each todo, with the milestone that
settles it (AGENTS.md, rule 10). A todo has one row, which covers its own
open questions. A question that only lets more programs compile, and
breaks none, is deferred past 1.0, since it can come after the freeze
without an edition. `#open_generic_type_text` is deferred too: its answer
changes the text of a few types, and refuses no program. A question that
could break programs is settled by the freeze at the latest.

| Milestone | Open question | What it settles |
| --- | --- | --- |
| [1](#1-prelude), optional | [builtins-prelude-generator](todo/builtins-prelude-generator.md) | A script for the prelude's long lists of impls |
| [2](#2-basic-io) | `#open_input_output` | Input and output beyond `print` |
| [2](#2-basic-io) | `#open_arguments_exit_codes` | Command-line arguments, and a program's own exit code |
| [2](#2-basic-io) | `#open_standard_library`, in part | Whether `std` is a reserved first segment |
| [3](#3-compiler) | `#open_signaling_nan` | When a signaling NaN is detected |
| [3](#3-compiler) | `#open_compile_exit_code` | The exit code for a program that does not compile |
| [3](#3-compiler) | `#open_error_categories` | Error names, panic kinds, and the wording of reports |
| [3](#3-compiler) | `#open_float_from_integer` | Whether an integer literal can take a float type |
| [3](#3-compiler) | `#open_number_literals` | How far a written type reaches, and literals too large for an i64 |
| [3](#3-compiler) | `#open_size_type_widths` | Size type literals and the target's width, 16-bit targets, the width in code |
| [3](#3-compiler) | [compiler-module-names-in-messages](todo/compiler-module-names-in-messages.md) | How a message names a type of another module that the file has imported |
| [3](#3-compiler) | [compiler-slow-lookups](todo/compiler-slow-lookups.md) | How far slow impl lookups are made fast |
| [3](#3-compiler) | [lints-memory-lints](todo/lints-memory-lints.md) | When a value is used again, writing in place, and the memory lints |
| [4](#4-macros) | `#open_macros`, [macros-macro-tokens](todo/macros-macro-tokens.md), [macros-definition-expansion](todo/macros-definition-expansion.md) | Macros: their tokens, what they run, and when |
| [4](#4-macros) | `#open_empty_struct` | Structs with no fields |
| [4](#4-macros) | `#open_keyword_fields` | Fields with a keyword's name |
| [4](#4-macros) | `#open_copy_source_form` | Where `..source` goes in a copy, and what the source may be |
| [4](#4-macros) | `#open_pattern_field_order` | Named fields of a constructor pattern in any order |
| [5](#5-prelude-part-2) | `#open_automatic_impls` | Derives |
| [5](#5-prelude-part-2) | `#open_error_passing` | Passing a `Result.Error` along without a match at every step |
| [5](#5-prelude-part-2) | `#open_structural_equality` | A structural `==` for a program's types |
| [5](#5-prelude-part-2) | `#open_indirection_rule` | A general rule for the indirection types |
| [5](#5-prelude-part-2) | `#open_variadic_functions` | Variadic functions |
| [5](#5-prelude-part-2) | `#open_function_impls` | Impls over every function type |
| [5](#5-prelude-part-2) | `#open_list_operations` | The list operations for good, and reading a string by char |
| [5](#5-prelude-part-2) | `#open_to_string_text` | The text of `to_string` for containers |
| [5](#5-prelude-part-2) | `#open_map` | How a map is built, read and matched, and its keys' bound |
| [5](#5-prelude-part-2) | `#open_panicking_read` | A read that panics, beside `get` |
| [5](#5-prelude-part-2) | `#open_float_total_order` | A total order on floats |
| [5](#5-prelude-part-2) | `#open_type_constants` | How a program names a type's limits |
| [7](#7-standard-library) | `#open_standard_library` | The rest of the standard library |
| [9](#9-packages) | `#open_project_root` | Where a project's root is |
| [9](#9-packages) | `#open_reexports` | Re-exporting what a module imports |
| [9](#9-packages) | [programs-module-structure](todo/programs-module-structure.md) | The module structure restrictions |
| [9](#9-packages) | `#open_linting`, in part | Lints set for a whole project |
| [10](#10-spec-freeze-and-self-hosting) | `#open_long_identifier` | The name and limit of `long_identifier` |
| [10](#10-spec-freeze-and-self-hosting) | `#open_function_defaults` | Whether a function value keeps its defaults |
| [10](#10-spec-freeze-and-self-hosting) | `#open_unreachable_arm` | Whether an arm that can never apply warns |
| [10](#10-spec-freeze-and-self-hosting) | `#open_structural_cycles` | Whether a repeated goal that follows a type's structure succeeds |
| [Beside](#beside-the-milestones) | `#open_diagnostic_wording` | The wording of errors and warnings |
| [Beside](#beside-the-milestones) | `#open_linting`, in part | Each lint's message, and compiler or linter |
| Past 1.0 | `#open_inference_sugar` | Sugar that lets the arguments settle less |
| Past 1.0 | `#open_value_kinds` | More kinds of value parameter |
| Past 1.0 | `#open_bound_branches` | Branches chosen by whether a bound holds |
| Past 1.0 | `#open_proved_bounds` | Whether function types stay apart that differ only in a Lt or Le bound that the others prove |
| Past 1.0 | `#open_generic_function_values`, [generics-loosen-generic-functions](todo/generics-loosen-generic-functions.md) | Using or passing a generic function without its type arguments |
| Past 1.0 | `#open_bound_expressions` | An impl's entry whose bound needs an expression that the header gives |
| Past 1.0 | `#open_generic_type_text` | The names and bounds of a generic function's type inside another type, in canonical text |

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
- 2026-12-11, one implementation: LLVM is linked into `tsym`, and its JIT
  runs macros, `tsym test` and `tsym run`. So the compiler comes before
  macros, and the evaluator is deleted once the JIT runs every example as
  it did. Considered first: keeping the evaluator to run macros, which
  leaves two implementations to keep in agreement; and an interpreter of
  LLVM IR, which is far slower than the JIT.
- 2026-12-13, the prelude's gaps: milestone 1 takes the container
  comparison, a program's `Canonical` impls, the integers of 128 and 256
  bits, the doc examples, and provisional list operations, so the
  evaluator can check the compiler on all of them. `f128`, `f256`, `ubig`
  and `ibig` move to milestone 6, where a C library or the C interop can
  carry them. The parts the spec defers are recorded in milestone 5, not
  in the todo.
- 2026-12-13, open questions: every open question of the spec with an id,
  and every todo, assigned to a milestone in
  [open questions](#open-questions). Questions that could break programs
  are settled by the freeze at the latest; those that only let more
  programs compile are deferred past 1.0.
- 2026-12-13, ids: the seven spec questions that had none got ids and
  rows. The old todo "Literal handling and arithmetic in general" was
  deleted, as `#open_number_literals` covers it.
- 2026-12-21, the prelude's gaps resolved: milestone 3 writes canonical
  text as IR, one text function per type, shared by the evaluator and
  `codegen`, in place of the evaluator's table of milestone 1, so there
  are not two walks to keep in agreement. Reading a string by char, left
  open in the todo, goes to milestone 5 with the list operations for
  good, since the todo ends with milestone 1.
- 2026-12-21, milestone 1 done: the evaluator runs all of the prelude but
  `f128`, `f256`, `ubig` and `ibig`, and every trait has a doc example that
  `cargo test` runs. The todo of the prelude's gaps is closed and deleted.
  Its one open question, reading a string by char, is in
  `#open_list_operations`. The script that generates the prelude's impls
  stays open and optional, since nothing in the milestone needed it.
- 2026-12-21, older bugs: the bugs that milestone 1's reviews found, but
  that its work did not cause, are a todo of their own. It is in
  milestone 3, since most of them are in the front end, which the compiler
  keeps.
- 2026-12-22, repeated goals: `#open_structural_cycles` moves from past 1.0
  to milestone 10. Since a repeat fails only the impl that needs it, letting
  one succeed could make two impls overlap, so it could break a program.
- 2026-12-22, older bugs done: they are fixed, and their todo is closed and
  deleted. Fixing them brought up more bugs in the front end, and slow impl
  lookups. Each became a todo of its own in milestone 3, since both are mostly
  in code that the compiler keeps. The slow lookups are still open
  ([compiler-slow-lookups](todo/compiler-slow-lookups.md)).
- 2026-12-25, the front end's bugs done: they are fixed, and their todo is
  closed and deleted. Three questions that came up are open questions of the
  spec, deferred past 1.0: `#open_proved_bounds`, `#open_bound_expressions` and
  `#open_generic_type_text`. Two pieces of work are todos of their own:
  [compiler-module-names-in-messages](todo/compiler-module-names-in-messages.md),
  in milestone 3, and
  [generics-loosen-generic-functions](todo/generics-loosen-generic-functions.md),
  past 1.0.
