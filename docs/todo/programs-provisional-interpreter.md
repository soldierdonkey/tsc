# programs-provisional-interpreter

Build an interpreter that runs TSC programs until the compiler can. TSC is
a compiled language, so the interpreter is provisional: what a program
does is set by the spec, and the interpreter decides nothing the compiler
will not also follow. What it has to design around is in the audit
[interpreter-prerequisites](../audits/interpreter-prerequisites.md): a
type pass (`#settled_by_arguments`, `#monomorphization`), a dependency
pass at start-up (`#define_dependencies`), hard-coded built-in traits
(`#builtins`) and canonical text (`#constructed_value_text`).

- **Area:** `programs`
- **Added:** 2026-12-04
- **Progress:** 8/9 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

Settled on 2026-12-04 and 2026-12-05. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Target | TSC is compiled. The interpreter is provisional and is retired once the compiler runs the example programs. |
| Behaviour | The interpreter follows the spec. A question about what a program does that the interpreter meets goes in the spec's open questions, since it applies to the compiler too, never into the interpreter alone. |
| Open spec questions | Where the spec is open (`#open_to_string_text`, `#open_automatic_impls`), the interpreter leaves the feature out or makes a temporary choice, recorded in [Notes](#notes) and marked in its code. |
| Shortcuts | Only the interpreter may hard-code the built-in traits on the built-in types (`#open_prelude_traits`) and carry types at run time. Neither is a rule of the language. |
| Language | Rust, chosen as the compiler's language too, so code can carry over to the compiler. |
| Shared front end | The lexer, parser, dependency pass and type pass are the compiler's own front end, built to be kept: library crates with source spans, real diagnostics and a typed IR codegen can use. The evaluator is its own crate, deleted when the interpreter is retired. |
| Types at run time | The evaluator runs on the type pass's typed IR, after the pass. It does not carry types at run time, so that shortcut goes unused. |
| Folder | `compiler/`, a cargo workspace at the repo root, in a new area `compiler` (area index and area map). |
| Testing | Unit tests in each crate, plus an integration test that runs the five `examples/` programs and their doc examples. AGENTS.md gains a rule: run `cargo test` in `compiler/` after touching it. |
| Invocation | One `tsc` binary: `tsc run <project>` runs `main`, `tsc test <project>` checks the doc examples. The compiler later adds `tsc build`. |
| Size types | `usize` and `isize` are 64 bits in the interpreter (`#size_types`), a temporary choice marked in its code. |
| Big and wide numbers | Left out of the first version: `u128` and wider, `ubig`, `ibig`, `f128`, `f256` (`#big_types`). The type pass accepts them; the evaluator reports them as not supported by the interpreter yet, marked in its code. Added when a program needs them. |

## Steps

Each step lands as one commit or a few, prefixed `compiler`. The commit
that finishes a step ticks it here and updates Progress in
[../TODO.md](../TODO.md). In each step, do first what the five example
programs need (listed at the end of the audit), so they run as early as
possible, then the rest of the spec.

- [x] Settle the open questions (`/resolve`).
- [x] Set up the `compiler/` cargo workspace (crates for syntax, checks,
      the evaluator and the `tsc` CLI), add the `compiler` area to the
      area index and `docs/area-map.md`, and add the `cargo test` rule to
      `AGENTS.md`.
      - `compiler/Cargo.toml` is a workspace of four crates, each in its
        own folder: `syntax` (lexer, parser, project loading), `check`
        (name resolution, the dependency pass, the type pass and the
        typed IR), `eval` (the evaluator, which uses only the IR from
        `check`) and `tsc` (the binary). Edition 2024, stable Rust.
      - No dependencies outside `std` unless a step needs one. A commit
        that adds one says why.
      - Each crate starts as a stub with one passing test, so `cargo
        test` passes from the first commit.
      - `compiler/README.md` says what each crate holds, that `eval` is
        provisional and goes when the interpreter is retired, and how to
        build and test.
      - Add `compiler/target/` to `.gitignore`.
      - Add the `compiler` row to the area index (`docs/README.md`), rows
        for the `compiler/` paths to the tooling table of
        `docs/area-map.md`, and `compiler/` to the layout table of
        `README.md`. The area and its files land in one commit
        (`AGENTS.md`).
      - Add a rule to `AGENTS.md`: after touching `compiler/`, run `cargo
        test` there, and say so in the commit body. Add the matching line
        to its checklist.
      - Done when `cargo test` passes in `compiler/` and `check-refs.js`
        reports nothing.
- [x] Lexer and parser for `.tsc` files, with source spans and
      diagnostics (`#lexical`, `#grammar`).
      - Spans: a file id and a byte range on every token and tree node,
        and a way to turn one into a line and column. The panic line
        (`#exit_codes`) and example reports (`#failed_example_report`)
        need the line, so spans are kept through the typed IR into the
        evaluator.
      - Diagnostics: one type for errors and warnings, holding a
        category, a span and a message. Use the provisional categories
        of `#open_error_categories` where one fits, and a new name,
        marked in code as provisional, where none does. The wording of a
        report is open (`#open_error_categories`), so use a layout like
        the panic line of `#exit_codes`, marked in code.
      - Lexer: the rules of `#tokens`: `#maximal_munch` over the fixed
        set of symbols, `#arrow_token`, `#negative_literal_token`,
        `#minus_token`, `#pin_token`, and the errors of
        `#joiner_spacing`. Number literals and their suffixes
        (`#number_literals`), chars, strings and escapes
        (`#char_literals`, `#string_literals`, `#escapes`), and fancy
        strings (`#fancy_strings`).
      - Comments are dropped, except doc comments and lint commands
        (`#doc_comment_syntax`, `#lint_command_syntax`). Those are kept,
        with their spans, on the item below them (`#doc_attachment`).
        Doc comments are read in the step on doc examples; lint commands
        are not read at all.
      - Layout (`#layout`) and the lints (`#lints`), the `spacing`
        warning of `#joiner_spacing` included, are left to the VS Code
        extension, which already checks them.
      - Parser: a tree node for every form of `#syntactic_categories`:
        the top-level forms (define, struct, enum, type, trait, impl, mod,
        export), the value forms of `#expressions`, patterns
        (`#patterns`), types, bar lists, and type arguments
        (`#type_arguments_in_calls`). A call records whether it was
        written in `( )` or `{ }`; whether that was right is the type
        pass's check (`#parens_vs_braces`). Sugar stays as written, and
        the type pass expands it (`#for_expansion`).
      - Project loading: read the entry module, then each module its mod
        forms name, parsing each file once (`#file_is_module`,
        `#module_path`, `#mod`). How the root is found is open
        (`#open_project_root`): take `<project>/src/main.tsc` as the
        entry module and `<project>/src/` as the root, as `examples/`
        does. This is a temporary choice, recorded in Notes and marked
        in code.
      - Tests: the spec's examples under `#tokens` and `#literals`, each
        test naming the id it checks, and the five example programs,
        which parse with no diagnostics.
      - Done when the tests pass.
- [x] Dependency pass: find what each define uses, report cycles, and
      order the defines (`#define_dependencies`,
      `#define_evaluation_order`, `#define_order_walk`).
      - Name resolution comes first, in `check`. Every name becomes a
        local, a top-level item of its module, a built-in, or an item
        reached through a prefix (`#bindings_and_scope`,
        `#global_scope`, `#prefix_qualified_access`). Report unknown
        names, `#unique_top_level_names`, `#reserved_names`,
        `#private_by_default`, and the module rules (`#import_cycles`,
        `#no_sibling_imports`, `#internal_modules`).
      - Uses: for each define, the top-level defines its value mentions,
        followed through the bodies of the functions it can call
        (`#define_dependencies`). Defining a function runs nothing, so a
        cycle that runs only through function bodies is not an error
        (`#no_hidden_cycles`). A cycle that reaches a define whose value
        is not a function is an error that names every define in it, as
        in `cycle R -> S -> get_r -> R`.
      - A call of a trait method is followed only into the impl that
        lookup finds for it, per instance of a generic function
        (`#method_dependencies`). That impl is known only after the type
        pass, so this step leaves method mentions out of the uses, with a
        way to add the impl each call finds; the type pass adds them. The
        example programs call no method of their own.
      - Order: as `#define_order_walk` says. Modules come in the order of
        their mod forms, each after the modules it imports. Within a
        module, defines come in file order, each after the defines it
        uses that are not yet evaluated, those in file order too.
      - The pass also gives the order for a chosen set of defines and
        what they use, for doc examples (`#example_define_order`).
      - Tests: the cycles under `#define_dependencies`, and the two whole
        programs under `#define_order_walk`, whose orders are b, a, c and
        b, c, a.
      - Done when the tests pass and the five examples resolve with no
        diagnostics.
- [x] Type pass: literal types, type arguments and impl choice
      (`#literal_types`, `#settled_by_arguments`, `#lookup_by_inputs`),
      producing the typed IR.
      - Types: the primitive types (`#primitive_types`), Unit and Never
        (`#unit_and_never`), function types, generic ones included
        (`#function_types`, `#forall_in_type`), List and Array with its
        length (`#list`, `#array`), Option, Result, Box and Pair
        (`#option_and_result`, `#box`, `#pair`), and a program's structs
        and enums (`#generic_types`). Aliases are expanded
        (`#alias_is_expansion`).
      - A define has the type of its annotation, or else of its value
        (`#annotation_optional`). Defines that need each other's types
        are an error (`#annotation_cycles`).
      - Literals: `#literal_takes_written_type`,
        `#default_literal_types`, `#literal_argument_types` and
        `#literal_fits_type`.
      - Calls: written type arguments fill the forall list from the left
        (`#omitted_type_arguments`), and the arguments settle the rest,
        with nothing else (`#settled_by_arguments`). Report
        `#unsettled_type_parameter` and `#type_argument_conflicts`. An
        output is settled by impl lookup (`#lookup_by_inputs`).
      - Brackets: check that each call is in `{ }` or `( )` as the type
        it produces requires (`#parens_vs_braces`,
        `#bracket_by_known_type`, `#generic_value_parens`).
      - Match: arm types and exhaustiveness (`#exhaustive_match`,
        `#guards_not_exhaustive`).
      - Built-ins: a hard-coded table of each built-in's signature and
        of the built-in types that implement it (`#builtins`), standing
        in for the prelude's traits (`#open_prelude_traits`, and
        Shortcuts in [Decisions](#decisions)). The table is in `check`,
        marked in code; how each built-in runs is in `eval`.
      - A program's own traits and impls (`#traits`, `#impls`,
        `#impl_lookup`), each generic body checked once against its
        bounds (`#checked_once`). The examples need none of this, so it
        comes after they type-check.
      - Big and wide types type-check like any other (Big and wide
        numbers, in [Decisions](#decisions)).
      - The typed IR: every expression with its type, every name
        resolved, every call bound to a function instance or to a
        built-in with its type arguments, sugar expanded
        (`#for_expansion`, `#fancy_strings`), and spans kept.
      - Generic functions are instantiated once for each set of type
        and value arguments reached from `main`, the defines and the doc
        examples (`#monomorphization`), so the evaluator never meets a
        type parameter. `#no_growing_recursion` keeps the set finite.
      - The IR keeps what canonical text needs (`#constructed_value_text`,
        `#function_text_form`): each fn literal's path
        (`#function_path`), the type arguments of each constructor, and
        the names and types of each closure's captures.
      - Method uses: for each call of a trait method, give the dependency
        pass the impl entry lookup found, for each instance
        (`#method_dependencies`), then run its cycle check and order. A
        cycle through a method is reported there.
      - Tests: the spec's `type:` and `error:` examples under
        `#literal_types` and `#type_arguments`, each test naming its id,
        and the five examples, which check with no diagnostics.
      - Done when the tests pass.
- [x] Evaluator over the typed IR, in its own crate, with the built-ins
      hard-coded on the built-in types, and panics that write the line of
      `#exit_codes`, including a host stack overflow turned into a
      `stack_overflow` panic (`#resource_panics`).
      - `eval` reads only the typed IR, and looks up no type while
        running (Types at run time, in [Decisions](#decisions)).
      - Values: the integers up to 64 bits, with `usize` and `isize` as
        64 bits (Size types, in [Decisions](#decisions)), `f32`, `f64`,
        `bool`, `char`, `string`, Unit, structs and variants, lists,
        arrays, boxes, and function values: closures with their
        captures, built-ins used as values
        (`#builtin_functions_are_values`) and fancy strings
        (`#fancy_string_value`). Share them with `Rc`: values are
        acyclic, and sharing cannot be observed (`#acyclic_values`).
      - Freeing a deep value must not recurse (`#resource_panics`). The
        value type's `Drop` moves the parts that only it holds onto a
        work list, so a long chain of boxes is freed in a loop.
      - Running a program: every define once, in the order the
        dependency pass gives, before `main` (`#define_evaluation_order`,
        `#define_side_effects`), then `main`.
      - Expressions: the callee, then the arguments, in order
        (`#call_evaluation_order`); defaults as `#default_evaluation`
        says; captures as `#closures` says; a named fn's own name given
        at each call (`#fn_name_per_call`); arms tried in order
        (`#first_arm_wins`); `loop` and `recur` as `#loop_value` and
        `#recur_arguments` say. A recur in tail position jumps, in a Rust
        loop, and uses no host stack (`#tail_recur_is_jump`).
      - Built-ins, hard-coded on the built-in types: arithmetic with
        overflow checked at the type's width (`#integer_overflow`),
        division (`#integer_division`), shifts (`#shl_drops_bits`,
        `#shr_sign`, `#shift_width`), comparison and `==`
        (`#comparison`, `#equality`, `#nan_comparison`), casts
        (`#casting`), `to_string` and `parse` (`#to_string`,
        `#parse_error`), lists and arrays (`#list_array_builtins`),
        boxes (`#box_builtins`), and `print`, `panic` and `assert`
        (`#output_and_failure`).
      - Left out, or chosen for now, where the spec is open (Open spec
        questions, in [Decisions](#decisions)), each recorded in Notes
        and marked in code: `to_string` on containers
        (`#open_to_string_text`), `min` and `max` with a NaN
        (`#open_prelude_traits`), and `==` and `to_string` on a
        program's own types (`#open_automatic_impls`). A big or wide
        type reports that the interpreter does not support it yet.
      - Panics: a Rust error value holding the kind
        (`#open_error_categories`), the message and the span of the form
        that panicked, returned up through every call. Rust's own panics
        are never used for it. A panic that ends the program writes
        `<file>:<line>: panic (<kind>): <message>` to standard error, and
        the program exits with 101 (`#exit_codes`). `<file>` is the path
        from the project folder, as in the report of `#tsc_test`, marked
        in code, since the layout is a placeholder.
      - Stack overflow: Rust cannot recover from its own stack
        overflow, so the evaluator checks before it happens. It runs on
        a thread with a stack size of its own, and at each call compares
        the address of a local with one taken when the thread started.
        Past a margin below the size, it panics with kind
        `stack_overflow` at that call (`#resource_panics`,
        `#resource_limits_vary`).
      - Out of memory: Rust's allocator stops the process instead of
        reporting a failure. Grow lists and strings with `try_reserve`,
        and panic with kind `out_of_memory` when it fails. Record in
        Notes that every other allocation still stops the process.
      - Tests: each built-in against the spec's examples under its id,
        the panics of `#integer_overflow` and `#shift_width`, the
        `forever` program of `#resource_panics`, a chain of a million
        boxes freed without overflow, and the five examples, whose
        `main` prints what its doc example states.
      - Done when the tests pass.
- [x] Canonical text, `debug`, `assert_eq` and the checks of doc examples
      (`#constructed_value_text`, `#doc_examples`).
      - Canonical text is built from a value and its type. The IR gives
        the type at each place that makes text: `debug`, `assert_eq`,
        `canonical`, `canonical_of`, and the last item of an example.
        The value alone cannot give an empty list's item type or a
        variant's type arguments (`#constructed_value_text`).
      - Values: `#number_text`, `#float_text`, `#string_and_char_text`,
        `#constructed_value_text`, `#full_paths`, `#fancy_string_text`
        and `#value_argument_text`. Rust's float formatting differs from
        `#float_text` (`1e-05`, `1e+16`, `100000.0`, `-0.0`, `inf`,
        `nan`), so test each of the spec's cases.
      - Functions: `#function_text_form`, with the paths of
        `#function_path`, `#define_fn_path`, `#same_name_positions`,
        `#default_fn_path`, `#example_fn_path`, `#builtin_function_text`
        and `#capture_text`.
      - Layout: `#canonical_layout`, `#no_line_width`,
        `#spread_fn_layout` and `#fn_text_spacing`.
      - The built-in types use their built-in impls
        (`#builtin_canonical_impls`). A program's own types use magic
        (`#magic`), since no program can write a Canonical impl until
        the trait is declared (`#open_prelude_traits`). So
        `#canonical_text_checks` has nothing to check yet.
      - `debug` writes the text to standard error (`#debug`). `assert_eq`
        compares the two texts, and when they differ panics with kind
        `assertion` and the merged listing (`#assert_eq`).
      - Reading doc examples: the doc entries (`#doc_entries`), each
        example's kind and code (`#example_kinds`, `#example_code`), and
        the outcomes on its lines (`#outcome_words`, `#prints_check`).
        Report an outcome where it may not go (`#outcome_placement`).
        The code is parsed with spans into the module's own file, so a
        report gives the real line.
      - Checking: each example is a program of its own
        (`#example_scope`). An `example main:` becomes a `main` whose
        body is a `do` of its lines. An `example:` is top-level items,
        with the module's `main` hidden. Each is checked with its module,
        including its `type:`, `name : T` (`#type_outcomes`) and `error:`
        outcomes (`#errors_stated`), by category (`#outcome_category`).
        The interpreter runs no lints, so a `warning:` outcome is left
        unchecked, and the report says so: a temporary choice, recorded
        in Notes.
      - Running (`example main:` and `example:` only): evaluate the
        defines the example uses (`#example_define_order`), then run it
        with `print`'s output captured. Check `prints:` line by line
        (`#prints_check`), `returns:` by lexing the written text and the
        value's canonical text and comparing their tokens, so spaces
        between tokens do not count (`#returns_as_text`), and `panics:`
        by kind. A panic that no `panics:` states fails the example
        (`#example_checking`).
      - Report each failure at its line with what happened, then the
        numbers passed and failed (`#failed_example_report`).
      - Tests: the examples under `#value_text` and `#function_text` as
        unit tests, and the doc examples under `#doc_examples`, which
        pass or fail as stated there.
      - Done when the tests pass and every doc example of the five
        example programs passes.
- [x] `tsc run` and `tsc test`, and an integration test that runs the
      five example programs (`examples/`) and their doc examples.
      - `tsc run <project>`: load and check the project. On an error,
        print the diagnostics and exit with 1. The spec gives no exit
        code for a program that does not compile, so add that question
        to `#open_programs`, and mark the 1 in code. Otherwise run the
        program (`#main_type`), and exit with 0, or 101 after a panic
        (`#exit_codes`).
      - `tsc test <project> [<path>...]`: run every doc example, or only
        those the paths name (`#tsc_test`). A panic stops only its own
        example. Exit with 1 when any example fails, and 0 otherwise.
      - With no command, or one it does not know, `tsc` prints its usage
        and exits with an error.
      - The integration test is in `compiler/tsc/tests/`. For each
        program in `examples/`, `tsc run` exits with 0 and prints what
        its `main`'s doc example states, and `tsc test` passes every doc
        example.
      - Small projects under `compiler/tsc/tests/projects/` cover the
        rest: a panic (the line of `#exit_codes`, and code 101), the
        `forever` program (`stack_overflow`), the two orders of
        `#define_order_walk`, and a failing doc example (code 1).
      - Done when `cargo test` passes in `compiler/`, the integration
        test included.
- [ ] Update `README.md` (it says nothing runs TSC programs yet),
      `docs/area-map.md` and the audit, and delete this todo with its
      `docs/TODO.md` row.
      - `README.md`: replace "Nothing runs TSC programs yet" with how to
        run and test a project with the interpreter, and say it is
        provisional.
      - `docs/area-map.md`: the final crates and test folders.
      - The audit: say which of its points the interpreter now covers,
        and which stay open in the spec.
      - Move what outlasts this todo into `compiler/README.md`: the
        Decisions that hold for the compiler too (Rust, the shared front
        end), and the temporary choices recorded in Notes. A spec entry
        the work changed gets its `why:` lines (Finishing a todo, in
        [README.md](README.md)).
      - Delete this todo and its row in `docs/TODO.md` in the same
        commit.

## Files

- `compiler/` (new cargo workspace), with `compiler/README.md`
- `README.md`, `AGENTS.md`, `.gitignore`, `docs/area-map.md`,
  `docs/README.md`
- `docs/audits/interpreter-prerequisites.md`
- `spec/declarations.tscd`, `spec/programs.tscd` (open questions the
  work raises)

## Open questions

None.

## Notes

- 2026-12-04, target: the author stated that TSC is to be compiled and the
  interpreter is only provisional. The audit's runtime gaps went into the
  spec's open questions, since they apply to both.
- 2026-12-05, language: Rust, Node (JavaScript or TypeScript), or a
  throwaway in whatever is fastest were considered. Rust was chosen as the
  compiler's language too, so the passes can be written once, and its
  fixed-width integers match `#integer_overflow` and `#shift_width`.
- 2026-12-05, shared front end: keeping the whole front end, keeping only
  the lexer and parser, or writing everything as throwaway were considered.
  The whole front end is kept, because the compiler needs the type pass
  and the dependency pass unchanged and `#settled_by_arguments` keeps the
  type pass small. A separate evaluator crate keeps the interpreter easy
  to retire.
- 2026-12-05, project root: the root is open (`#open_project_root`). The
  interpreter takes `<project>/src/main.tsc` as the entry module and
  `<project>/src/` as the root, as `examples/` does, until it is settled.
- 2026-12-05, error categories: no category of `#open_error_categories`
  fits an error of the lexer, the parser or project loading. They use the
  provisional names `token`, `literal`, `syntax`, `doc` and `module`, listed
  in `compiler/syntax/src/diag.rs`, until errors are designed.
- 2026-12-05, keyword fields: several spec examples name a field `next`,
  which `#reserved_names` forbids, since a field is a parameter. The parser
  follows the rule as written, and the question went into the spec
  (`#open_keyword_fields`). Renaming the keyword `next` to `ditto` later
  removed the conflict for these examples; the general question stays open.
- 2026-12-05, method uses: the spec did not say which impls a mention of a
  trait's method follows when finding a define's uses. Following every
  impl, which keeps the whole pass before the type pass, or only the impl
  each call finds were considered. The author chose the impl each call
  finds (`#method_dependencies`): following every impl would report cycles
  no run can reach, such as a define that adds two f64s tied to an impl of
  + for another type that reads it.
- 2026-12-05, name and cycle errors: no category of `#open_error_categories`
  fits an error of name resolution or a cycle of defines. They use the
  provisional names `name` and `cycle`, added to
  `compiler/syntax/src/diag.rs`; a rule between modules uses `module`.
- 2026-12-05, cycle reports: the spec writes a cycle from different
  defines in its examples (P -> Q -> P on Q's line, R -> S -> get_r -> R on
  R's). The pass reports each group of defines that need each other once,
  at the last evaluated define in file order, and names the shortest cycle
  from it, so P's example reads Q -> P -> Q. Where a cycle's message starts
  is part of a report's wording (`#open_error_categories`); the tests
  compare cycles whatever define they start from.
- 2026-12-05, example define order: `#example_define_order` evaluates the
  defines an example uses "in the order that defines are evaluated". The
  pass takes the program's own order and keeps only those defines, so an
  example sees them in the same order a run does.
- 2026-12-05, type pass: the pass is `compiler/check/src/typeck/`, over the
  types of `ty.rs`, with the built-ins' signatures and impls hard-coded in
  `prelude.rs`; monomorphization is `mono.rs`, and `check::check` runs every
  pass. Each instance of generic code is a node of its own in the
  dependency graph, so it follows only the impls its own calls reach
  (`#method_dependencies`). Its errors use the categories `type_mismatch`,
  `arity` and `uncalled_variant` of `#open_error_categories`, and the
  provisional names `type`, `bracket`, `match` and `impl`, listed in
  `compiler/syntax/src/diag.rs`; an annotation or alias cycle uses `cycle`.
- 2026-12-05, temporary choices of the type pass, each marked in code:
  - An unsuffixed integer literal does not take a float type from where it
    stands (`#open_float_from_integer`).
  - The cast pairs (`#open_widen_pairs`): Widen follows `#as_widens`, takes
    an unsigned type to a signed type wider than it on every target (u32 to
    i64, not usize to isize), and char to u32 and every wider unsigned type
    and ibig. The spec's own examples need u32 to i64 (`(as [i64] x)` with x
    a u32, under `#omitted_type_arguments` and `#casts_are_methods`), though
    `#open_widen_pairs` still asks whether it widens. TryAs goes between any
    two integers, between any two floats, and from an integer to char. Wrap
    goes from any integer to any integer but the big types.
  - min, max and clamp are the methods of a trait named MinMax here, since
    their trait is open (`#open_prelude_traits`).
  - A generic function named bare, as in `first_or`, has its generic type,
    as the spec's `type:` outcomes on such names show (`#forall_in_type`).
    Binding it, passing it or giving it as a define's value without its
    type arguments is the error of `#unsettled_type_parameter`.
  - A generic function value is instantiated only when it is a define's or
    a let's own fn literal. Monomorphization does not follow one that
    reaches its use another way, such as a function's result.
  - Impl lookup searches every impl of the program, not only the module's
    search scope (`#impl_search_scope`). By the orphan rule the two agree
    for a program that compiles.
- 2026-12-05, checks left for later: the type pass leaves out checks that
  only reject programs and that no example needs, so a program that
  breaks one may still run. Left out: the orphan rule and overlap
  (`#coherence`, `#latent_overlap`), `#bounds_must_not_grow`,
  `#covered_outputs`, `#impl_input_parameters`, `#supertraits_required`,
  `#supertrait_cycles`, `#supertrait_bare_parameters`, `#duplicate_bounds`,
  the order check of `#bounds_settle_outputs`, `#recursive_groups`,
  `#no_inline_recursion`, `#uninhabited`, `#contradictory_bounds`,
  `#redundant_value_parameters`, `#subtraction_needs_bound` in a
  signature, `#sum_overflow`, `#private_in_public`, and every lint and
  warning. `#no_growing_recursion` is found only by a limit on how deeply
  monomorphization nests types. The facts of `#facts_in_scope` are chained
  as difference constraints, without the intervals, so a fact only an
  interval proves is not proved.
- 2026-12-05, evaluator: the evaluator is `compiler/eval/`. `eval::run`
  evaluates the defines in order, then main, inside `eval::with_stack`,
  which starts a thread with a 256 MiB stack and turns its last 4 MiB into
  a `stack_overflow` panic. A value holds no type (`src/value.rs`); an
  integer of any type up to 64 bits is an i128, checked against its type's
  range after each operation. A feature not run yet, such as a big or wide
  type, ends the run with `not supported by the interpreter yet: <what>`,
  in the layout of the panic line, and is not a panic.
- 2026-12-05, temporary choices of the evaluator, each marked in code:
  - min and max with a NaN give nan, as clamp does (`#open_prelude_traits`).
  - try_as from f64 to f32 rounds to the nearest f32, and gives
    Option.None only outside f32's range (`#open_widen_pairs`).
  - parse to a float type reads a decimal integer such as 5 too
    (`#open_float_from_integer`). A string that ends too early, such as
    "5." or "-", is Invalid at its length.
  - Only lists, arrays and strings panic with kind `out_of_memory` when
    they cannot grow. Every other allocation still stops the process when
    it fails.
  - No signaling NaN can arise, since no operation makes one, so nothing
    checks for one (`#nan_comparison`).
- 2026-12-05, canonical text: it is `compiler/eval/src/text.rs`, built from
  a value and the type the IR gives where text is made. No program can write
  a Canonical impl until the trait is declared (`#open_prelude_traits`), so
  canonical and canonical_of give the same text, and `#canonical_text_checks`
  has nothing to check. A value too deep to write as text panics with kind
  `stack_overflow`. assert_eq's listing pairs lines by their longest common
  subsequence, and past 4 million line pairs counts every line between the
  common start and end as changed. The type pass now records, for each fn
  literal, the type arguments of the generics around it, which
  monomorphization fills in, so a closure inside a generic fn is written with
  them (`#function_text_form`).
- 2026-12-05, doc examples: reading them is `compiler/syntax/src/examples.rs`,
  checking each as a program of its own `compiler/check/src/examples.rs`, and
  running them `compiler/eval/src/examples.rs` (`eval::test_project`). Only
  the example entries are read: the other rules of docs (`#doc_summary`,
  `#entry_order`, `#doc_needs`, `#code_spans`) are not checked yet. An
  example's program is the whole project with its code added to its module,
  and `Project::example` lets that module define main, or none.
  - An `example main:` adds a hidden define named main, which no name
    reaches, so the module's own main stays in scope. Its value is a do of
    the example's lines, with no bracket to check, not a fn: the last
    item's type, which main's output would need, is known only after the
    check. Running it evaluates the do one item at a time, so each item's
    output is known for its `prints:`.
  - Each type a `type:` or `name : T` outcome states is added as a hidden
    alias, so it is resolved and expanded in the module's scope. In an
    `example:`, these outcomes go on a define's line.
  - Temporary choices, each marked in code: `warning:` is left unchecked,
    since the interpreter runs no lints, and the report says so on a line of
    its own, without failing the example. The wording of each failure
    (`#failed_example_report`) is chosen here, since it is open
    (`#open_error_categories`). An error from outside the example, such as
    one in its module, fails every example of the module.
- 2026-12-05, front-end bugs found by the evaluator, fixed in `check`: a
  constructor's value arguments did not reach the type it builds, so
  `(Dial [10] reading = 3)` was a `[Dial Max]`; and a ditto arm's guard
  read the arm's own locals while its pattern bound the shared ones. Then
  name resolution read every `Enum.X` as a variant, so a shared field's
  accessor such as `Shape.name` (`#shared_fields`) was "Shape has no
  variant name". A name that every variant has as a field is now left to
  the type pass, which checks that its types agree.
- 2026-12-05, tsc: the command is `compiler/tsc/`. `tsc run` checks and runs
  the program on the evaluator's thread, since the typed IR holds `Rc`s and
  stays on one thread. `tsc test` writes its report to standard output and
  debug's output to standard error. Its paths are read in
  `compiler/tsc/src/select.rs`: an item's doc is every example whose entry
  lies between the start of its doc and the end of the item, so the in-place
  docs inside it come with it. The spec's own tsc_test examples are the
  project `compiler/tsc/tests/projects/geometry`.
- 2026-12-05, temporary choices of tsc, each marked in code:
  - A program that does not compile exits with 1, an open question in the
    spec (`#open_compile_exit_code`). So does a run that meets a feature the
    interpreter does not run yet, which is no panic of the program.
  - A command line tsc does not understand prints the usage and exits
    with 2.
  - The project is the modules loaded from the entry module through mod
    forms. A file no mod form names is not tested, and a tsc test path to it
    is an error that says so. The spec does not say whether such a file is
    part of the project (`#file_is_module`).
  - The wording of a path error is chosen here (`#open_error_categories`).
