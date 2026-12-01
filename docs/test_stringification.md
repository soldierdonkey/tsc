# Stringification for tests, asserts and debug

How to drop two promises in the spec: 8.3.2 promises `==` on every type
except functions, and 8.6.6 promises `to_string` on every type. Both exist
only so that tests, asserts and `debug` work on any value. These notes
record how tests, asserts and `debug` keep working without them.

A plain number, such as 4.6.9.7, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 The model, as decided
- §2 Decisions and their reasoning
- §3 What changes in the spec
- §4 Further decisions, most consequential first
- §5 Constraints on the canonical form

## Decisions

Settled on 2026-11-30. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| What a `Canonical` impl guarantees | It follows the type's equality: values equal by its `Eq` impl give the same text, and unequal values give different text. A type without `Eq` may give two values the same text only when they behave the same. It is a `law:` of `Canonical` (4.6.2.12). Magic text stays structurally injective (§5.1). |
| Private data in canonical text (§4.5, §4.1i) | Shown in full, with full paths: values of private types print like any other, captured values included, and one value has the same text in every module. An owner hides data only with a `Canonical` impl that keeps the rule above. |
| Checking `Canonical` text (§4.3) | Under `tsc test`, each `Canonical` string must lex (section 1) and close its own `( ) [ ] { } \| \|`, or the example fails. Nothing else is checked. |
| Trait used by `debug` (§4.2) | `Canonical`, then magic, never `ToString`. |
| Number text (§4.4) | No type suffix: `5_u8` prints as `5`. |
| Struct, enum and list text (§5.4) | Written as code would write it: type arguments exactly where code requires them (every generic constructor, an empty list), and every field in declaration order, defaults included. |
| Captures with no `Canonical` impl (§4.1l) | Magic like any other use: `magic_string` warning at the fn literal in a dev build, silent under `tsc test` and in doc examples, nothing in release. |
| Release builds (§2.5, §4.6) | Debugging is completely separate: `canonical`, `canonical_of`, `debug` and `assert_eq` are errors in a release build, and `Canonical` impls aren't compiled into it. Doc examples are still test context. There is no `magic_string` release error. |
| `Canonical` in release code (§4.6) | `[Canonical T]` bounds are allowed and impls are type-checked as in every build, with no code emitted. Any other use of `canonical` or `canonical_of` is an error, including passing `canonical` as a value. |
| `assert_eq` in a dev build (§2.6) | It compiles, like `debug`, and warns `magic_string` where it uses magic. |
| A panic in a `Canonical` impl (§4.12) | The example fails with that panic, at the failing line. |
| `canonical_of` (§4.10) | `(canonical_of x)` gives the magic text for use inside a hand-written `Canonical`. It ignores the impl of `x`'s own type, and the parts use theirs. A field is overridden by passing a modified copy (4.4.4). It warns `magic_string` like any other magic use. |
| Dev warning for release errors (§4.6) | Each use of `debug`, `canonical`, `canonical_of` or `assert_eq` outside tests, doc examples and `Canonical` impls warns in dev builds through the lint `release_only_error`, with `debug_use` as a subset of it. Silencing it doesn't lift the release error. |
| Assert lint (§4.9) | One lint only, `prefer_assert`: it recommends `(assert (== a b))` over `assert_eq` only when the type has `PartialEq`, in tests and doc examples too. No lint toward `assert_eq`. Add support for derivable types if and when deriving comes. |
| Float text (§4.8) | Shortest round-trip: `(+ 0.1 0.2)` prints `0.30000000000000004`. |
| Signed zero (§4.8) | Distinct: `0.0` and `-0.0`. |
| NaN in tests (§4.8) | In `returns:` and `assert_eq`, `nan` equals `nan`; under `PartialEq`'s `==` it doesn't. The assert lint says so when it suggests replacing `assert_eq` on a float. |
| Binary equality (§4.8) | A new built-in, `bineq`, compares the binary representations of floats, integers, `bool` and `char` only (not `string`): `(bineq 0.0 -0.0)` is false and `(bineq nan nan)` is true. |
| Trait names (§4.11) | `Canonical`, with method `canonical` and built-in `canonical_of` (formerly `Literal`). |
| `ToString` and `Canonical` (§4.11) | Unrelated: no blanket impl, no supertrait. |
| Box text (§5.4) | `(box 5)`: written as code would write it. |
| "Deemed derivable" (§4.9) | Dropped until deriving exists. |
| `Map` text order (§4.8) | Sorted by each key's canonical text. |
| String and char text (§4.8) | Escape only `\\`, the surrounding quote, `\n`, `\t`, `\r`, `\0` and other control chars (`\u{H}`). |
| Float notation (§4.8) | Plain from `0.0001` to below `1e16`, else exponent form (`1e-05`, `1e+16`); `inf`, `-inf`. |
| Assert lint's note (§4.8) | Covers NaN and signed zero, on any type containing floats. |
| Closure lint name (§4.1a) | `unnamed_test_fn`. |
| Release-error lint names (§4.9) | `release_only_error`, plus `debug_use`, its subset covering `debug` calls only. The closest command wins; at the same place, `debug_use` decides for `debug`. |
| `assert_eq` failure message (§4.9) | `assertion failed`, with `: <message>` if given, then left and right on their own lines, differing lines compared git diff-style. |
| Selecting a release build (§4.6) | `tsc build --release`. Without the flag, a dev build. |
| Release logging (§4.6) | Release code turns values into text with `ToString` only, through `print` and `to_string`. No logging form. |
| Diff layout (§4.9) | One merged listing: `--- left`, `+++ right`, unchanged lines once, each differing line as `-` then `+`. |
| Ignoring `magic_string` later (§4.13) | No such plan. |
| Paths inside examples and impls (§4.1m) | Example items take the documented module's path. A closure in an impl method uses the method's path and the trait's type arguments: `conv::convert::fn.0 [units::Meters u32]`. |
| Changing another module's text (§4.1k) | A wrapper type with its own `Canonical` impl, or an impl from the owner. Nothing else. |
| Built-in `Canonical` impls (§4.8) | Numbers, `bool`, `char`, `string`, `Unit`. `[List T]`, `[Option T]`, `[Result T E]`, `[Box T]` and later `[Map K V]` have impls bounded on their type arguments; otherwise magic. Function types: §4.1j. |
| `assert_eq` operand types (§4.4) | Both values must have the same type: `(assert_eq <Value T> <Value T> <Value string>?)`. |
| Shared fn names (§4.14c) | Named fns that share a name under one path are numbered from 0 in source order: `m::pick::a.0`, `m::pick::a.1`. A unique name stays bare. |
| Generic function values (§4.14a) | The compiler's built-in `Canonical` text covers them too, with no warning. Program-written impls and bounds stay barred (7.5.3.9, 7.5.4.8). Revise when 11.7.6 is designed. |
| `ToString` (§4.16a) | `to_string : [T -> string]`. The primitive types and `Unit` implement it for now: numbers as in canonical text, `true` and `false`, a `string` or `char` as its raw contents, and `()`. Containers stay open under 11.7.4. |
| `debug` output (§4.19b) | The canonical text, laid out as in §4.19a, and a newline, to standard error. `prints:` doesn't check it. Later: a setting, depending on the IDE, that adds the source location. |
| Kind of the new built-ins (§4.17) | A result that implicit runtime checks can change counts as a side effect (8.1.1); checks that only warn or panic don't. So `canonical_of` is a special form: call-only and reserved, `(canonical_of <Value T>) -> string`. `bineq` is a function: the method of a prelude trait implemented by the primitive types of §4.8, `(bineq <Value T> <Value T>) -> bool`. The trait's design is open (perhaps `AsBits` or `Bits`), and it should become closed later. |
| New names (§4.22b) | `canonical_of` joins `debug` in 2.2.2, 4.1.9 and 8.1.2. `canonical` and `bineq` are prelude trait methods and follow the rules for those. |
| Accessor text (§4.15a) | A field accessor prints as `<fn`, its path as code writes it (`m::Employee.dept`), type arguments, and signature. Constructor text waits on 11.4.4. |
| Project root (§4.21a) | The directory holding the entry module, the file that defines `main` (9.3.5). How the compiler finds it, and projects without a `main`, stay open under 11.8.7. |
| Lint subset names (§4.18a) | A general rule: a warning in a lint and its subset is named by the narrowest, so a `debug` call shows `warning[debug_use]`. The closest command still wins, and a command that changes no warning's level is unused (4.7.2.3). |
| Finding closures for `unnamed_test_fn` (§4.18b) | Every build scans written `returns:` text for `fn.N` paths, and warns on that line, naming the closure. |
| Prelude (§4.21b) | The spec names `Canonical`, `ToString`, `PartialEq` and `bineq`'s trait, with no trait declarations: `(todo)` under 11.7.8. |
| Fancy string text (§4.15b) | The backtick literal itself, escaped as in §4.8, not `<fn ...>`. Fancy strings don't count in `fn.N`. |
| Define's value (§4.15d) | A fn literal that is a define's value has the define's path, named or not: `m::factorial`. |
| Nested unnamed fns (§4.15c) | `fn.N` counts from 0 inside each enclosing fn or declaration: `m::f::fn.0::fn.0`. |
| Fns in default values (§4.15b) | The path adds the field's or parameter's name, after the variant's name for a variant field, then marks the value with `=` after the `::`: `m::S::run::=fn.0`, `m::E::V::run::=fn.0`. |
| Closures in a trait's auto-implemented method | The method's path, as in an impl: `conv::convert::fn.0`, then the trait's type arguments. |
| Comments in `Canonical` text (§4.20c) | Not allowed: a comment fails the check of §4.3 under `tsc test`. |
| Signaling NaN (§4.20a) | `canonical`, `canonical_of` and `bineq` panic on it, as other operations do (8.3.3). |
| `shared_test_fn` | A second lint, for numbered shared names such as `m::pick::a.0` in written `returns:` text. It reports like `unnamed_test_fn`. |
| Hex digits (§4.20b) | Lower case in `\u{H}`. |
| Unfinished types (§4.21d) | The text of `Map`, `ParseError` and a struct with no fields is `(todo)`, settled with each type. `Map`'s key order stays as decided. |
| Pins and `PartialEq` (§4.16c) | A variant with no fields, written in full in a pattern, pinned or not, only checks the variant and needs no `PartialEq`; unpinned, it still warns `unpinned_name`. Every other pin uses `==`, so pinning a function is a compile error (11.6.2). |
| Error names (§4.21c) | Provisional (11.1.2): the release errors are `release_only`, a failed `Canonical` check is `canonical_text`, and `assert_eq` panics with kind `assertion`. |
| Failing `returns:` report (§4.22c) | The file and line, then the merged diff of §4.9 with the expected text as left. Exact wording stays open. The new why under 4.6.9.7: the expected side is text, so the value is turned into text too (§2.1). |
| Spec examples (§4.22a) | Listed in §4.22a, to review before the spec edit. |
| §11 items (§4.22d) | 11.6.2 closes. 11.1.2, 11.7.4, 11.7.8 and 11.7.9 stay open, narrowed as in §4.22d. |
| `returns:` in spec examples (§4.22e) | Spec examples belong to no module, so their names have no paths; 0.3 says so. Real programs write full paths. A later move to omitting the documented module's path, as a requirement, is possible. |
| `Canonical`'s signature (§4.7) | `canonical : [T -> string]`. The compiler lays the text out again from its tokens (§4.19a). |
| Layout of canonical text (§4.19a) | No line width. A form holding no nested form stays on one line; a form holding another is spread: head and type arguments on the first line, one item per line, indented and closed as in 1.5. `<fn ...>` counts as a form. Later: adapt the diff to elide long unchanged stretches of lists with `...`. |
| Which types have `==` (§4.16b) | Built-in types keep `PartialEq` impls, containers bounded on their type arguments. A program's structs and enums get `==` only from a hand-written impl. Automatic impls are out of scope and 11.7.9 stays open. |
| Generic bodies (§2.4, §4.14b) | Revises the earlier "unbounded `T` uses magic": the compiler uses whatever the actual type of `T` has, its `Canonical` impl if there is one and magic otherwise, bounded or not, however deeply `T` is nested. The text is the same from every module. A body that turns an unbounded `T` into text still warns `magic_string` once, as `magic_string may be used here`; the `[Canonical T]` bound removes the warning. |

---

## 1. The model, as decided

Two traits turn a value into text, each for its own job:

| Trait       | Job            | Used by                                                     |
|-------------|----------------|-------------------------------------------------------------|
| `ToString`  | display text   | only an explicit `to_string` call (for example, to `print`) |
| `Canonical` | canonical text | `returns:`, `assert_eq`, failure reports, and `debug`       |

The two traits are unrelated: neither implements or requires the other
(§4.11).

**Magic stringification** ("magic" in these notes) is compiler-built
canonical text. It is the fallback when a type has no `Canonical` impl:

- In a dev build, each place that uses magic **warns** (lint
  `magic_string`).
- A release build has no magic: nothing there can produce canonical text.
- Under `tsc test`, and in doc examples in every build, magic does not
  warn.

For tests, **equality is text equality**: two values are equal when their
canonical texts (`Canonical`, else magic) match. It is not an `Eq` impl, so
`nan` equals `nan` here, unlike under `==` (§4.8).

**Debugging is completely separate from release builds.** In a release
build (`tsc build --release`) `canonical`, `canonical_of`, `debug` and
`assert_eq` are errors, and `Canonical` impls are not compiled into it.
In a dev build they warn `release_only_error` outside tests (§4.6). Doc
examples are test context in every build.

`ToString` is never consulted by any of this. Implementing only `ToString`
does nothing for tests.

---

## 2. Decisions and their reasoning

### 2.1 Test equality compares canonical text, not `Eq`

- [x] `returns:` and `assert_eq` compare canonical text.
  - Why: `returns: X` gives the expected value as text (4.6.9.7), so a
    byte-level or trait-level comparison has nothing to compare against.
    The expected side is a string, so the actual side becomes one too.

### 2.2 Two traits: `ToString` for display, `Canonical` for canonical text (was 1C)

- [x] Comparison and canonical text use `Canonical`, then magic. Display uses
      `ToString`.
  - Why: display and canonical text are different jobs (Rust's `Display`
    and `Debug`, Python's `__str__` and `__repr__`). A display impl can say
    anything: a `ToString` that prints `"Circle"` for every circle would
    make every circle compare equal, `returns:` text would have to be
    written in each type's display format, which may not lex as tsc, and
    changing a display format would break every doc example.
  - Why not magic alone for comparison: a type must be able to override its
    canonical form, for example a set that prints its items sorted (§4.3).
  - Cost accepted: one more prelude trait, and a hand-written `Canonical` can
    be wrong (§4.3).

### 2.3 `assert_eq` is a reserved special form (was 2A)

- [x] `(assert_eq a b)` and `(assert_eq a b "message")` compare by
      `Canonical`, then magic. `assert` is unchanged and takes any `bool`.
      `assert_eq` is reserved in the spec (2.2.2, 4.1.9, 8.1.2, 8.9.6),
      which makes calling it an error until it is designed; these notes
      design it (§2.6, §4.4, §4.9).
  - Why: `(== a b)` keeps one meaning everywhere, the failure message can
    show both sides as text, and `assert` is already a special form (8.9).
  - Rejected: making `assert` treat a literal `(== a b)` specially breaks
    substitution (`(let ok = (== a b)) (assert ok)` would differ) and only
    catches the literal form. A general text-equality operator such as
    `(same a b)` would leak a slow structural equality into production
    code, and two equalities invite confusion. Text equality only in
    `returns:` would leave asserts on types without `PartialEq` unwritable.

### 2.4 Generic bodies: `T` uses what its type has (revises 3B)

- [x] Inside a generic body, a value of `T`, or one holding a `T`, uses the
      `Canonical` impl of the actual type when there is one, and magic
      otherwise. The body's bounds do not change the text.
- [x] A body that turns an unbounded `T` into text warns `magic_string`
      once, at the body, whatever its callers pass: `magic_string may be
      used here`. The `[Canonical T]` bound removes the warning.
  - Why: bodies stay checked once (7.5.4), warnings never depend on
    callers, and the fix the warning suggests teaches the right habit.
  - An unbounded generic `debug` erroring in a release build is correct,
    as every `debug` there does (§2.5).
  - Replaces: an unbounded `T` always using magic, which had rejected
    choosing per instantiation.

### 2.5 Diagnostics: a lint for magic, release errors for debugging (was 4C)

- [x] The **warning** is the lint `magic_string`, `warn` by default:
      "magic_string is used here". It makes programmers careful about where
      magic appears, not forbid it, and a dev build can silence it with the
      usual levels (4.7).
- [x] The **release errors** are fixed, not lints: in a release build,
      calling `canonical`, `canonical_of`, `debug` or `assert_eq` is an
      error, and `Canonical` impls are not compiled. So magic needs no
      release diagnostic of its own. This replaces the earlier per-use
      error "magic_string is not allowed here".
  - Why: quiet dev builds when wanted, and a release that cannot contain
    debugging, whatever the lint levels. Release code needs no `Canonical`
    impl for what it captures (§4.1l).
  - Rejected: stripping the calls from release (silent differences between
    builds, and `canonical` would need an invented value), and no separation
    (release keeps a very strict capture requirement).
- [x] A doc example is a test, so it is test context in every build that
      compiles it (4.6.9.10a). Magic in an example never warns, and the
      calls above are not errors there.
- [x] A `debug` left in a release build is an error. The spec only calls it
      an anti-pattern today (8.9.5).
- [x] "Warn each time" means each call site, matching 4.7.

### 2.6 `assert_eq` never ships in release (was 5B)

- [x] `assert_eq` compiles in examples, test runs and dev builds, and is
      an error in a release build. In a dev build it warns
      `magic_string` where it uses magic, like `debug`. Production code
      uses `(assert (== a b))` with a real `PartialEq`.
  - Why: it fits "magic is a testing aid" most cleanly. String equality is
    a testing tool, and runtime equality is a trait. No magic code ships in
    release binaries.
  - This stands even for types that all have `Canonical`, where no magic
    would be needed: allowing it then would make `assert_eq`'s legality
    depend on its operands' types.
  - Rejected: exempting comparison-magic ships magic code and magic panic
    text; compiling `assert_eq` to nothing hides production-only failures
    and drops argument side effects.
  - The lint `prefer_assert` recommends `(assert (== a b))` over
    `assert_eq` when the type has `PartialEq` (§4.9).

### 2.7 A value's parts use `Canonical`, then magic, never `ToString` (was 6B)

- [x] Each part of a magic string uses its type's `Canonical` impl when there
      is one, and magic otherwise. For example, a magic `Employee` with a
      `Date` field uses `Date`'s `Canonical` text for that field.
  - Why: `Canonical` is canonical by contract (§5.1), so mixing compiler text
    with `Canonical` text keeps the result canonical. The objection to mixing
    applied to `ToString`, not to `Canonical`.

### 2.8 Magic is a fallback outside trait resolution (was 4.1b)

- [x] Magic is not an impl. Only hand-written or built-in impls satisfy
      `[Canonical T]`. Where none exists, magic is used and warns (§2.5).
  - Why: no overlap problem, and the bound means "this type chose its
    form", which is what §2.5's "no impl exists, so magic is used" already
    assumes. Generics need no automatic impl, since magic covers any `T`
    without one (§2.4).
  - Rejected: an automatic impl of `Canonical` for every type, replaced by a
    hand-written one. Replacing an automatic impl breaks the overlap rule
    (7.5.6.3), the same problem as 11.7.9. The bound would mean nothing,
    since every type meets it, and "magic is used"
    would stop meaning "no impl exists", so §2.5 would need restating.
    Its only gain, that `[T with [Canonical T]]` is always satisfiable, is
    not needed.

### 2.9 A function's text is its path, signature and captures (was 4.1, form D)

- [x] A function value's canonical text is `<fn`, its path, the type
      arguments of the generics it was made in, its type, and, when it
      captured anything, its captured values as bindings in `| |`, then
      `>`:

  ```
  (define make_adder = {fn [forall T] |n : T -> [T -> T]|
      {fn add |x : T -> T| (+ x n)}})

  (make_adder 5_u8)            ; text: <fn m::make_adder::add [u8] [u8 -> u8] |n = 5|>
  geometry::area               ; text: <fn geometry::area [geometry::Shape -> i32]>
  + [u32]                      ; text: <fn + [u32 u32 -> u32]>
  {fn |-> u32| (g 1)}          ; inside m::outer, capturing a closure g:
                               ; text: <fn m::outer::fn.0 [-> u32] |g = <fn m::make_g::fn.0 [u32 -> u32] |k = 3|>|>
  {fn [forall T] |x : T -> T| x}
                               ; inside m::ids, captures nothing:
                               ; text: <fn m::ids::fn.0 [[forall T] T -> T]>
  ```

  - A fancy string is the exception: it prints as its literal (§4.15b).
  - The path names the code, and the captured values name the
    environment. Two functions have the same text only when they run the
    same code over the same values, so the form is injective (§5.1).
  - Top-level names are never captured (5.4.1.4), so they never appear.
    Nor do comments, sugar or parameter names: renaming a parameter or
    editing a body leaves the text unchanged.
  - The signature is redundant for injectivity (the path and type
    arguments fix the type) but tells a reader what the function is,
    which a positional path such as `fn.0` does not.
  - The type arguments cannot be dropped in favour of the signature: a
    `[-> string]` closure made in a generic over `T` that captures
    nothing, and only names `T` in its body, as in
    `(to_string (zero [T]))`, would print the same for every `T`.
  - `<` and `>` are words, not brackets (1.2), so the text lexes (§5.3)
    and cannot be mistaken for code that compiles. The captures are in
    `| |`, which are real brackets, so nesting is checked.
  - Rejected: source text (needs a capture syntax, qualified top-level
    references and normalized comments and sugar, and is long); a bare
    path (closures with different captures compare equal); opaque `<fn>`
    (all functions compare equal); a constructor-like
    `(path n = 5) : [T]` (looks compilable); braces `{fn path ...}`
    (nearly a named fn literal, 5.4.3, with a different meaning); a
    `|x : u8 -> u8|` signature (parameter names would leak into the
    text).
  - Function values still cannot be compared by `==` (3.3.6). Comparing
    them by text is allowed only because `returns:` and `assert_eq` never
    run in a release build (§2.6); 3.3.6 should say so.

---

## 3. What changes in the spec

- 0.3 gains the rule that spec examples belong to no module, so names in
  their `returns:` text have no paths (§4.22e).
- 8.3.2 "`==` works on every type except function types" becomes "`==` is
  `PartialEq`'s method and works on the types that implement it": the
  built-in types, and a program's types with a hand-written impl (§4.16b).
  Automatic `Eq` impls (11.7.9) are no longer needed just so tests work,
  and stay open.
- 8.6.6 "`to_string` turns a value of any type into text" becomes "a value
  whose type implements `ToString`".
- 8.9.4 "debug writes a value of any type" stays true, through `Canonical`
  then magic (§4.2).
- 4.6.9.7 "implicit stringification (todo)" is defined: `Canonical`, then
  magic. `nan` equals `nan` as text (§4.8).
- Section 8 gains the binary equality built-in `bineq` (§4.8), the method
  of a prelude trait (§4.17b).
- 8.1.1 widens what a side effect is: a built-in whose result implicit
  runtime checks can change has one. Checks that only warn or panic, such
  as overflow, do not count (§4.17a).
- 9.8 gains the check on `Canonical` text: an example fails when a string
  does not lex, leaves a delimiter unmatched or holds a comment (§4.3,
  §4.20c).
- 8.9.6 `assert_eq` is no longer only reserved: it is designed (§2.3,
  §2.6, §4.9). Its two values must have the same type:
  `(assert_eq <Value T> <Value T> <Value string>?)` (§4.4).
- 11.7.13 closes: canonical text writes a box as `(box ...)` (§5.4), and
  `to_string` on a box merges into 11.7.4 (§4.22d).
- 11.7.8 "Should debug require a trait?" closes: no, it falls back to
  magic.
- 3.3.6 "function values cannot be compared" gains: except by canonical
  text in `returns:` and `assert_eq`, which never run in a release build
  (§2.9).
- 1.5.9 gains exception 9e for `<fn ...>` text (§4.1h), including `::=` in
  a path (§4.15b).
- The prelude gains built-in `Canonical` impls for the built-in types,
  containers bounded on their type arguments (§4.8), and one for function
  types (§4.1j).
- 4.7 gains the `magic_string` lint. The spec has no release build yet;
  it gains one, `tsc build --release`, in which `canonical`,
  `canonical_of`, `debug` and `assert_eq` are errors, and `Canonical`
  impls are not compiled (§2.5).
- Section 8 gains the built-in `canonical_of`, which warns `magic_string`
  (§4.10).
- 4.7 gains `release_only_error` and its subset `debug_use` (§4.9), so
  its rules need lint subsets: today each warning belongs to exactly one
  lint (4.7.3). It also gains `unnamed_test_fn` and `shared_test_fn`
  (§4.1a), and `prefer_assert` (§4.9).
- 2.2.2, 4.1.9 and 8.1.2 list `canonical_of` as a special form (§4.17a).
- 9.3.2 says the project root is the entry module's directory, and 11.8.7
  keeps what is still open (§4.21a).
- 6.8.1 says a pinned variant with no fields, written in full, only checks
  the variant, and 6.4.5 says the same of an unpinned one, which still
  warns. Every other pin uses `==`, and 11.6.2 closes: pinning a function
  is a compile error (§4.16c).
- 4.6.9.7 gets a new why, and 9.8.5 reports a failing `returns:` as a
  merged diff (§4.22c).
- 11.1.2 gains the provisional names `release_only` and `canonical_text`
  (§4.21c). §4.22d says what becomes of the other §11 items.
- 8.6 gives `to_string : [T -> string]`, implemented by the primitive types
  and `Unit` (§4.16a).
- 8.9.4 and 4.6.9.8: `debug` writes to standard error, which `prints:` does
  not check (§4.19b).
- 8.9.5 "debug is an anti-pattern outside of debugging" gains: `debug` is
  an error in a release build, and its example changes to match.

---

## 4. Further decisions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later. All were settled on 2026-11-30. §4.14 to §4.22,
found by reading these notes against the spec, are ranked among
themselves.

### 4.1 Functions, and types a program cannot give an impl

Functions are the hardest part of the canonical form, and every value that
holds one depends on the answer.

The form is decided (§2.9), and so are its details below.

- [x] **a. Paths of anonymous closures.** An unnamed fn's path ends in
      its position among the unnamed fns of the enclosing fn or declaration
      (§4.15c), counted from 0 in source order: `m::make_adder::fn.0`. A
      named fn (5.4.3) uses its name, numbered when it is shared (§4.14c).
      The lint `unnamed_test_fn` suggests naming a closure whose text appears
      in a test, and `shared_test_fn` does the same for a numbered shared
      name; both check written `returns:` text (§4.18b).
  - Why: deterministic and needs nothing from the closure's author.
    Renumbering is local: only examples showing closures from the edited
    fn change, and the lint's fix makes the text stable.
  - Rejected: position alone (renumbering breaks `returns:` silently);
    a required name (the cost falls on whoever writes the closure, not on
    the test); a source hash (changes on every edit to the body, and can't
    be written by hand).
- [x] **b. Type arguments of nested generics.** One `[...]` group for each
      generic on the path, outermost first, all after the path and before
      the signature:
      `<fn m::outer::mk::get [u8] [string] [-> u8]>`.
  - Why: no new syntax, and each group lines up with one generic. The
    signature is always the last group, the one containing `->`.
  - Rejected: one flat group `[u8 string]` (a reader must count each
    generic's parameters); inline `m::outer[u8]::mk[string]::get` (new
    path syntax, and it fights style rule 1).
- [x] **c. Order of captures.** Alphabetical by name:
      `<fn m::price::fn.0 [u32 -> u32] |base = 10 rate = 3|>`. Names
      cannot collide: every free name in a fn resolves to one binding
      where the fn is written.
  - Why: editing or reordering the body, or the lets above the fn,
    leaves the text unchanged, and a reader can predict the order.
  - Rejected: order of first use in the body, and the order the bindings
    were made; both change the text on edits that change no behaviour.
- [x] **d. Self-capture and local recursion.** Nothing to decide: the
      text is always finite. A named fn's name is supplied to the body on
      each call, not stored in the value (5.4.3.6), values are acyclic
      (9.2.3), and a let is not bound inside its own value (5.4.3.2), so
      no function captures itself and local fns cannot capture each
      other. An inner fn that captures the name captures the outer
      function as an ordinary value:

  ```
  (let make = {fn self |n : u64 -> [-> u64]|
      {fn |-> u64| ({self n})}})
  (make 3)  ; inside m::f: <fn m::f::self::fn.0 [-> u64] |n = 3 self = <fn m::f::self [u64 -> [-> u64]]>|>
  ```
- [x] **e. Aliases.** Text describes the value, not the name it was
      reached through. `(define sum_u32 = + [u32])` gives
      `<fn + [u32 u32 -> u32]>`, the same as `+ [u32]`. A define's path
      appears only when its value is a fn literal.
  - Why: one function, one text. A name-based text would make
    `sum_u32` and `+ [u32]` compare unequal although they are the same
    value.
- [x] **f. Trait methods as values.** The method's path, then the
      trait's type arguments as one group, like any generic:
      `<fn conv::convert [units::Meters u32] [units::Meters -> u32]>`.
  - Why: method names are unique top-level names (4.1.7), and the
    overlap rule (7.5.6.3) makes trait plus arguments pick exactly one
    impl, so this is injective with no new syntax.
  - Rejected: `conv::Convert::convert` (longer, and adds nothing);
    `[conv::Convert Meters u32]::convert` (bracketed paths are new
    syntax).
- [x] **g. Path qualification.** Always the module's full path from the
      project root (9.3.2), whatever the example's file imports or calls
      it. Built-ins stay unqualified (`<fn + [u32 u32 -> u32]>`).
  - Why: the same value gives the same text in every file, and it
    matches 9.4.2 (no relative paths).
  - Rejected: the importer's alias (differs per file, and modules the
    file does not import have none); relative to the example's module
    (moving an example changes its text).
  - Follows: every path in canonical text depends on the project root,
    the entry module's directory (§4.21a).
  - [x] Type names are fully qualified too, everywhere in canonical text
        (signatures, type arguments, struct and enum text), with built-in
        types unqualified:

    ```
    <fn geometry::shapes::circle::area [geometry::shapes::circle::Circle -> f64]>
    (geometry::shapes::circle::Circle r = 2.0)
    ```

    - Why: the same argument as for paths, and two modules' `Circle`
      types can no longer give the same text. This is a rule for every
      type's text (§5), not just functions.
    - Rejected: bare names (shorter, but different types with one name
      collide).
- [x] **h. Layout.** Style rule 9 (1.5.9) gains an exception, 9e: in
      canonical text, `<fn` is written together and `>` has no space
      before it. When spread over lines (§4.19a, and rules 3, 5 and 6 of 1.5): `<fn`,
      path, type arguments and signature on the first line, one capture
      per line, closers stacked at the end of the last line:

  ```
  <fn m::price::fn.0 [u32 -> u32] |
      base = 10
      rate = (m::Rate percent = 3)|>
  ```

  - Why: `< fn ... >`, as rule 1 gives for two words, reads as
    comparisons. Equality ignores spaces between tokens (4.6.9.7), so
    layout affects only how reports look.
  - Rejected: no exception (`< fn ... >`); one line always (wide failure
    reports).
- [x] **i. Private captured values.** A captured value is printed like
      any other value of its type, in full, even when its type is private
      to another module (§4.5).
- [x] **j. Impl or magic.** The compiler provides a `Canonical` impl for
      every function type, as it does for the built-ins of §4.8. Turning a
      function value into text never warns (a closure's captures are
      checked where it is made, l), a value holding one warns only if its
      own type lacks an impl, and `[T with [Canonical T]]` is met by
      function types.
  - Why: the form is deterministic and canonical, so it is a real impl,
    not a testing aid. Under magic, every struct holding a callback would
    warn even with a hand-written `Canonical`.
  - Rejected: always magic (every function-holding value warns, and no
    function type meets the bound).
- [x] **k. The orphan problem.** No new rule. A type from another module
      with no impl uses magic, which is silent under `tsc test`. To change
      its form, wrap it in a local type with its own `Canonical` impl, or
      ask the owner for one.
  - Why: the problem only arises when overriding the form or in a
    normal-build `debug`, both rare enough for a wrapper.
  - Rejected: test-only orphan impls (two modules could give one type
    two impls, and the owner's later impl would conflict); a per-call
    text fn on `assert_eq` (grows a special form, and does nothing for
    `returns:`).
  - [x] A wrapper, or asking the owner, is the only way. Impls local to one
        example were rejected: a value's text would differ between
        examples, against §4.5.
- [x] **l. Captures with no impl.** A captured value uses `Canonical`, then
      magic, and that magic is treated like every other use (§1): a fn
      literal that captures a value with no impl warns `magic_string` in a
      dev build, whether or not the function is ever turned into text.
      Under `tsc test` and in doc examples it does not warn. A release
      build has nothing to diagnose, since it cannot turn a function into
      text (§2.5). A capture of an unbounded `T` counts, and the
      `[Canonical T]` bound (§2.4) removes the warning.
  - Why: one rule for every magic use, and the compiler knows the capture
    types where the closure is made, not where its text is produced.
  - Rejected: a silent exception, a warning where the function becomes
    text (needs a whole-program check), and eliding the capture in
    release.
- [x] **m. Paths inside examples and impls.** An example's declarations
      and its `main` take the documented module's path, as if written
      there: `<fn geometry::shapes::main::fn.0 [-> geometry::shapes::Probe]>`.
      A closure inside an impl method extends f's form:
      `<fn conv::convert::fn.0 [units::Meters u32] [-> u32]>`. So does one
      inside a method that the trait auto-implements.
  - Why: no new path syntax, g holds without exception, and reordering or
    adding examples changes no text. Two examples may give one path to
    different code, which is harmless, since each is its own program
    (4.6.9.3).
  - Rejected: a segment for each example (renumbering breaks `returns:`)
    and unqualified example items (an exception to g).

### 4.2 The trait `debug` uses

- [x] `Canonical`, then magic, never `ToString`. A magic use in `debug`
      warns like any other (§2.5).
  - Why: `debug` is for finding out what a value is, and `Canonical` keeps
    unequal values apart (§5.1), which `ToString` need not. Output matches
    failure reports and `returns:`, so it can be pasted into an example,
    and generic code needs one bound (§2.4).
  - Rejected: `ToString` first (three sources of text, two bounds), and
    always magic (ignores impls, against §2.8).

### 4.3 How `Canonical`'s promise is checked

- [x] Under `tsc test`, every `Canonical` string produced while tests run
      must lex under section 1, and every `( ) [ ] { } | |` in one impl's
      text must be closed within that same text, or the example fails.
      Nothing else is checked: the equality law (§5.1) is the
      programmer's to keep.
  - Why: unmatched delimiters would be confusing, and the general scheme
    should fit tsc's syntax style. Tests are meant to be tunable by
    people. The compiler only knows what is, not what is relevant, and
    too many checks would imply that it knows what is relevant and what
    the program is for, which only the programmer can decide.
  - Rejected: documentation alone, a lex check alone, and a round-trip
    back to an equal value.

### 4.4 Number literals

- [x] Numbers print without a type suffix: `5_u8` prints as `5`. This is
      part of each number type's built-in impl (§2.2).
  - Why: `returns: 5` works for every integer type, and the actual value's
    type is known from the code. Text is injective for each type, which is
    all §5.1 asks.
  - Rejected: always suffixed, and suffixed except `i32` and `f64`.
- [x] Both values of `assert_eq` must have the same type, so values of
      different types never meet as the same text.

### 4.5 Private data

- [x] Canonical text shows everything. The spec has no private fields
      (9.6.3 exports a struct with all of them), only private types, whose
      values can reach another module through a closure's captures or a
      generic call. They print in full, with full paths (§4.1g), the same
      in every module. An owner who wants something hidden writes a
      `Canonical` impl that keeps §5.1.

### 4.6 Release builds and logging

- [x] Debugging is completely separate from release builds (§2.5).
- [x] A release build is selected with `tsc build --release`; `tsc build`
      without it is a dev build.
- [x] Release code turns values into text with `ToString` (display), the
      only trait it can use.
- [x] There is no logging form beyond `print` and `to_string`. Logging can
      be designed with other input and output (11.8.1).
- [x] Release code may name `[Canonical T]` in a bound, and `Canonical` impls
      are type-checked there, with no code emitted.
  - Why: generic `Canonical` impls can be used to generate new `Canonical`
    impls for dev builds, and code that works without warnings should work
    in both release and dev builds.
- [x] Every other use of `canonical` or `canonical_of` in release code is an
      error, including passing `canonical` as a value. Calls inside a
      `Canonical` impl are only type-checked.
- [x] Each `debug`, `canonical`, `canonical_of` or `assert_eq` use outside
      tests, doc examples and `Canonical` impls warns in a dev build, with
      the lint `release_only_error` and its subset `debug_use` (§4.9). So
      code with no warnings builds in release, unless it silences the
      lint, which does not lift the release error.
  - Why: it makes the reason above true by default, through the existing
    lint system, and an `allow` is a visible choice to give that up.
  - Rejected: a warning that cannot be silenced (every warning has a lint,
    4.7), and narrowing the reason to bounds and impls.

### 4.7 `Canonical`'s signature

- [x] The trait's method is `canonical : [T -> string]`. Each impl returns
      its finished text, and the compiler lays it out again from its tokens
      (§4.19a), which §4.3's matched delimiters make possible. Built-in
      impls and magic may build text any way that gives the same result.
  - Why: no new types, the easiest to write by hand, and §4.3's check is
    defined on each impl's string. The copying it costs matters little
    where the main users are tests.
  - Rejected: a writer argument (needs a `Writer` type, threaded through
    every call) and a structured `Text` value (a whole new type, which
    limits what an impl can write).

### 4.8 Built-in impls, and floats

- [x] Numbers, `bool`, `char`, `string` and `Unit` have compiler-provided
      `Canonical` impls. So do `[List T]`, `[Option T]`, `[Result T E]`,
      `[Box T]` (8.8, 11.7.13) and, once designed, `[Map K V]`, each bounded
      on its type arguments, as in
      `[forall T with [Canonical T]] [Canonical [List T]]`. Otherwise the
      container uses magic, and its parts still use their own impls (§2.7).
      Function types are covered by §4.1j.
  - Why: the bound keeps meaning that the type chose its form (§2.8), the
    `magic_string` warning reaches magic however deeply it is nested, and
    the existing impl rules are enough. Cost accepted: generic code needs
    `[Canonical T]` to print a `[List T]` without a warning.
  - Rejected: unconditional container impls (magic runs unreported) and
    no container impls (every list warns).
- [x] `Map` entries are listed in the order of their keys' canonical text,
      so keys need no `Ord`. `10` sorts before `2`.
- [x] `string` and `char` text escapes only where needed: `\\`, the
      surrounding quote, `\n`, `\t`, `\r`, `\0`, and other control chars as
      `\u{H}`. Everything else is written as it is.
- [x] Float formatting is shortest round-trip, so `(+ 0.1 0.2)` gives
      `0.30000000000000004` and `returns: 0.3` correctly fails.
- [x] Float text follows Python's thresholds: plain from `0.0001` up to
      below `1e16` (`100000.0`), exponent form outside (`1e-05`, `1e+16`).
      Infinities are `inf` and `-inf`.
- [x] Signed zero: `0.0` and `-0.0` print differently, although `==` calls
      them equal. They behave differently, and floats have no `Eq` (§5.1).
- [x] NaN: in `returns:` and `assert_eq`, which compare text, `nan` equals
      `nan`. Under `PartialEq`'s built-in `==` it does not (8.3.3). The
      lint of §4.9 notes this when it suggests moving a float comparison
      from `assert_eq` to `(assert (== a b))`.
  - [x] The note also covers signed zero (`0.0` and `-0.0` are equal only
        under `==`), and appears for any type that contains floats.
- [x] A new built-in, `bineq`, compares two values' binary
      representations: `(bineq 0.0 -0.0)` is false and `(bineq nan nan)` is
      true.
  - [x] It works on primitive types only: floats, integers, `bool` and
        `char`, which implement its trait (§4.17b). Every other type is an
        error. `ubig` and `ibig` compare by value, never by their buffers.
    - Why: "binary representation" is then exact, with no layout to
      define, and widening it later breaks no program.
    - Rejected: every type but functions by contents (a second structural
      equality, which §2.3 avoids), and dropping the operator.
  - [x] It does not work on `string`, which the spec also counts as
        primitive (3.1): `==` already compares strings exactly.
  - [x] The name is `bineq`, not `===`: no new symbol token, and no
        confusion with JavaScript's strict equality.

### 4.9 Lints, and `assert_eq`'s message

- [x] Only one lint, `prefer_assert`: toward `(assert (== a b))` over
      `assert_eq` (§2.6). The lint toward `assert_eq` suggested earlier is
      dropped, since `assert_eq` never ships.
- [x] `prefer_assert` fires only when the type has `PartialEq`. A type that
      could only derive it gets no warning.
- [x] `prefer_assert` fires everywhere, tests and doc examples included:
      where `PartialEq` exists, `(assert (== a b))` is the stronger check,
      since it compares by the type's equality, not by text. A test that
      wants text comparison silences it with a lint command (4.7).
  - To do if and when deriving comes: fire for derivable types too. The
    rule considered: every field and variant field has `PartialEq` or is
    itself derivable, and functions never are.
- [x] The closure-naming lint (§4.1a) is `unnamed_test_fn`.
- [x] Both `release_only_error` and `debug_use` are added for the uses a
      release build rejects (§4.6), with `debug_use` as a subset of
      `release_only_error`.
  - [x] `debug_use` covers `debug` calls only.
  - [x] The closest command still wins first (4.7.2.1). When commands for
        both lints sit at the same place, the narrower `debug_use` decides
        for `debug`.
- [x] `assert_eq`'s failure message is `assertion failed`, then `: ` and
      the message if one was given, then the left and right texts on their
      own lines, with a git diff-style comparison on the lines that differ.
  - [x] The layout is one merged listing: `--- left` and `+++ right`,
        unchanged lines once, and each differing line as a `-` line (left)
        then a `+` line (right):

    ```
    assertion failed: teams differ
    --- left
    +++ right
          (m::Team
              name = "core"
    -         lead = (m::Employee name = "Jane" age = 30))
    +         lead = (m::Employee name = "Jane" age = 31))
    ```

### 4.10 Reusing magic inside a hand-written `Canonical`

- [x] A built-in `(canonical_of x)` gives the magic text of `x`, ignoring
      the impl of `x`'s own type; its parts still use their impls. Calling
      it is a magic use and warns `magic_string`; `;! allow magic_string`
      on the impl silences it.
- [x] An impl overrides one field by passing a modified copy (4.4.4) and
      keeps the magic form for the rest. The new value has the field's
      type:

  ```
  (impl [Canonical User]
      canonical = {fn |u : User -> string|
          (canonical_of (User ..u password = ""))})
  ```

### 4.11 Name and relationship to `ToString`

- [x] The trait is `Canonical`, its method `canonical`, and the built-in
      for magic text `canonical_of`. The working name `Literal` already
      names a grammar category in the spec (`<Literal>`, 1.3).
- [x] `ToString` and `Canonical` are unrelated: no blanket impl, and
      neither is a supertrait of the other.
  - Why: the jobs are independent, and a blanket impl would forbid
    hand-written `ToString` impls under the overlap rule (7.5.6.3).

### 4.12 A panic inside a `Canonical` impl

- [x] A `Canonical` impl that panics during a test fails the example with
      that panic, reported at the failing line. There is no fallback to
      magic.

### 4.13 Dropping magic diagnostics later

- [x] No plan to have compilers ignore the `magic_string` warning. It can
      already be silenced with `;!! allow magic_string`.

### 4.14 Conflicts with the spec or within these notes

These must be settled before the notes can be written into the spec.

- [x] **a. Generic function values.** The built-in text of §4.1j covers
      generic function types such as `[[forall T] T -> T]`, with no
      warning. A program still cannot name one in an impl's header or a
      bound (7.5.3.9, 7.5.4.8). Revise this when passing generic functions
      (11.7.6) is designed.
- [x] **b. Magic inside generic bodies.** `T` itself, its parts and every
      type holding it use their impls where they have one (§2.4, §2.7):
      when `T` is `Employee`, `Employee`'s impl is used, or else magic with
      `Date`'s impl for its `Date` field.
  - [x] The search scope (7.5.6.4) cannot change the text. `Canonical` is a
        prelude trait, so by the orphan rule (7.5.6.1) a type's impl sits in
        the type's module or the prelude, and one value prints the same in
        every module (§4.5).
- [x] **c. Two named fns with one path.** When a name appears more than
      once under one path, as in `(if c {fn a ...} {fn a ...})`, each of
      those fns adds its position among them, counted from 0 in source
      order: `m::pick::a.0` and `m::pick::a.1`. A unique name stays bare
      (§4.1a).
- [x] **d. What `canonical_of` is for.** It ignores the impl of its
      argument's own type, and an override passes a modified copy (§4.10).

### 4.15 Function text not yet covered

§2.9 gives the form for fn literals, and §4.1 for built-ins, aliases and
methods.

- [x] **a. Accessors and constructors.** A field accessor such as `S.F`
      (4.4.3) used as a value prints in the form of §2.9, with the path code
      writes, fully qualified, then its type arguments and signature.
      Constructor text waits until 11.4.4 settles whether a constructor can
      be a value.

  ```
  <fn m::Employee.dept [m::Employee -> string]>
  <fn m::Pair.first [u8] [string] [[m::Pair u8 string] -> u8]>
  ```
- [x] **b. Fancy strings and default values.**
  - [x] A fancy string, a function (5.1.2), prints as its backtick literal,
        escaped as in §4.8, and does not count in the `fn.N` numbering.
  - [x] A fn written in a default value adds the field's or parameter's name
        to the path, then `=` right before the value, after the `::`:
        `m::S::run::=fn.0`, and `m::E::V::run::=fn.0` in a variant. The `=`
        marks what stands on its right-hand side in the source, and keeps the
        path apart from a closure in a named fn `run`. `::=` is written
        without spaces.
- [x] **c. Numbering of nested closures.** The count starts again inside
      each fn: an unnamed fn inside `m::f::fn.0` is `m::f::fn.0::fn.0`
      (§4.1a).
- [x] **d. A named fn as a define's value.** It has the define's path:
      `(define factorial = {fn fact ...})` gives `m::factorial` (§4.1e).

### 4.16 `ToString` and `==`

Dropping the two promises (8.3.2, 8.6.6) leaves their replacements to be
specified.

- [x] **a. `ToString`.** Its method is `to_string : [T -> string]`, and the
      primitive types and `Unit` implement it for now. Numbers give their
      canonical text (§4.4, §4.8), `bool` gives `true` or `false`, a
      `string` or `char` gives its raw contents, and `Unit` gives `()`.
      Containers stay open until 11.7.4 is designed.
- [x] **b. `==`.** Built-in types implement `PartialEq`, with `[List T]`,
      `[Option T]`, `[Result T E]` and `[Box T]` bounded on their type
      arguments. A program's structs and enums get `==` only from a
      hand-written impl. Automatic impls are not designed here: 11.7.9
      stays open.
- [x] **c. Pins.** A pin compares by `==` (6.8.1). A pinned variant with no
      fields, written in full, such as `^Option.None`, only checks which
      variant the value is, and needs no `PartialEq`. Every other pin needs
      it, so pinning a function is a compile error.
  - [x] The same holds unpinned (6.4.5): `Option.None` in a pattern is a
        variant check too, and needs no `PartialEq`. It still warns
        `unpinned_name`, as any unpinned name that compares does.

### 4.17 The kind of the new built-ins

- [x] **a. Side effects, and `canonical_of`.** 8.1.1's notion of a side
      effect widens: a built-in whose result implicit runtime checks can
      change has a side effect, because the pure functional layout of the
      code does not fully determine its result. `canonical_of` has one:
      magic stringification produces its text (§4.10), and no code the
      program wrote spells that text out. So it is a
      special form (8.1.2): it can only be called, and its name is
      reserved. `(canonical_of <Value T>)` is a `string`.
  - Why not overflow: overflow and the other arithmetic checks are runtime
    checks too, but they only warn or panic. They never decide what an
    evaluation returns, so they are not side effects, and `+` stays a
    function.
- [x] **b. `bineq`.** It is a function: the method of a prelude trait,
      implemented by the primitive types of §4.8. `(bineq <Value T> <Value
      T>)` is a `bool`. Like `+`, it is generic, so passing it as a value
      needs a type argument: `bineq [f64]` (8.1.3).
  - The trait's design is open. One idea is a trait named `AsBits` or
    `Bits`, with `bineq` as its method.
  - Future: make the trait closed, so that programs may not implement it,
    once closed traits are designed. Until then a program can implement it
    for its own types, and §4.8's "every other type is an error" holds only
    for types with no impl.

### 4.18 Lint rules

- [x] **a. Subsets.** Commands combine by §4.9: the closest wins, and at one
      place the narrower lint decides for its warnings. A command that
      changes no warning's level is unused (4.7.2.3). As a general rule, a
      warning shows the narrowest lint it belongs to (4.7.2.5), such as
      `warning[debug_use]`.
- [x] **b. `unnamed_test_fn`.** Every build scans each written `returns:`
      line for a path containing `fn.N`, and warns on that line, naming the
      closure. Only written text can go stale when closures are renumbered,
      so `assert_eq`, which builds both sides at run time, needs no check.
- [x] **c. "Deemed derivable".** Not needed: §4.9 no longer uses it. It
      returns with deriving.

### 4.19 Output that must be exact

- [x] **a. Layout.** There is no line width. A form holding no nested form
      stays on one line, however long: `(list 1 2 3)`. A form holding
      another is spread over lines: head and type arguments on the first
      line, then one item per line, indented and closed as in 1.5. `<fn ...>`
      counts as a form. The compiler lays text out this way, so
      `assert_eq`'s line diff is the same on every compiler.
  - To do later: adapt the diff algorithm for long lists, using `...` to
    elide long unchanged stretches.
- [x] **b. `debug`.** It writes the canonical text of its value, laid out as
      in §4.19a, and a newline, to standard error. `prints:` does not check
      it.
  - To do later: a setting, depending on the IDE being used, that adds the
    source location.

### 4.20 Edge cases of the text

- [x] **a. Signaling NaN.** It panics in `canonical`, `canonical_of` and
      `bineq`, as in other operations (8.3.3).
- [x] **b. Hex digits.** The digits of `\u{H}` are lower case.
- [x] **c. Comments.** A `;` comment is not allowed in `Canonical` text: it
      fails the check of §4.3.

### 4.21 Open spec items this design depends on

Items b to d can be written into the spec as `(todo)`.

- [x] **a. Project root.** It is the directory holding the entry module,
      the file that defines `main` (9.3.5). How the compiler finds that
      file, and where the root of a project without a `main` is, stay open
      (11.8.7).
- [x] **b. Prelude.** `Canonical`, `ToString`, `PartialEq` and `bineq`'s
      trait (§4.17b) belong to it.
      The spec's rules name them, and their declarations are `(todo)` under
      11.7.8.
- [x] **c. Error names and panic kinds.** Provisional, like the rest of
      11.1.2: the release errors are `release_only`, a failed `Canonical`
      check is `canonical_text`, and an `assert_eq` failure is a panic of
      kind `assertion`.
- [x] **d. Unfinished types.** The canonical text of a `Map` (11.3.6), a
      `ParseError` (11.3.5) and a struct with no fields (11.3.9) is written
      as `(todo)` and settled with each type. `Map`'s key order stays as in
      §4.8.

### 4.22 Edits §3 does not list

- [x] **a. Examples.** For 3.3.6:

  ```
  (== {make_adder 1} {make_adder 1})         ; error: functions cannot be compared
  (assert_eq {make_adder 1} {make_adder 1})  ; returns: (); the same text
  (assert_eq {make_adder 1} {make_adder 2})  ; panics: assertion failed
  ```

  For 8.3.2, where `Point` has the impl and `Size` has none:

  ```
  (struct Point |x : i32 y : i32|)
  (struct Size |wide : i32|)
  (impl [PartialEq Point]
      == = {fn |a : Point b : Point -> bool| (and (== a.x b.x) (== a.y b.y))})
  (== (Point x = 1 y = 2) (Point x = 1 y = 2))  ; returns: true
  (== (list 1 2) (list 1 2))                    ; returns: true
  (== (Size wide = 1) (Size wide = 1))          ; error: Size has no PartialEq impl
  (== Weapon.Fist Weapon.Fist)                  ; error: Weapon has no PartialEq impl
  (match weapon
      ^Weapon.Fist => "fist"
      _            => "armed")                  ; a variant check, with no impl
  ```

  For 8.6.6:

  ```
  (to_string 42)         ; returns: "42"
  (to_string 5_u8)       ; returns: "5"
  (to_string true)       ; returns: "true"
  (to_string 'c')        ; returns: "c"
  (to_string "hi")       ; returns: "hi"
  (to_string ())         ; returns: "()"
  (to_string excalibur)  ; error: Sword has no ToString impl
  ```

  For 8.9, in a dev build, where `nan` is a NaN and `Size` has no
  `Canonical` impl:

  ```
  (assert_eq 2 (+ 1 1))         ; returns: (); warning: release_only_error; warning: prefer_assert
  (assert_eq 1 2 "math broke")  ; panics: assertion failed: math broke
  (assert_eq 5_u8 5)            ; error: a u8 and an i32
  (debug (list 1 2))            ; writes (list 1 2) to standard error; warning: debug_use
  (debug (Size wide = 1))       ; warning: debug_use; warning: magic_string
  (canonical_of 5_u8)           ; returns: "5"; warning: magic_string; warning: release_only_error
  (bineq 0.0 -0.0)              ; returns: false
  (bineq nan nan)               ; returns: true
  (let same = bineq)            ; error: nothing settles T; write bineq [T]
  (let same = bineq [f64])      ; same : [f64 f64 -> bool]
  ; as a whole program, with tsc build --release:
  (define main = {fn |-> Unit| (debug "left in by mistake")})
      ; error: release_only, debug is not allowed in a release build
  ```
- [x] **b. Names.** `canonical_of` joins `debug` as a special form in
      2.2.2, 4.1.9 and 8.1.2. `canonical` and `bineq` are prelude trait
      methods, and the rules for those apply (§4.17).
- [x] **c. Tests.** The why under 4.6.9.7 becomes: the expected side is
      text, so the value is turned into text too (§2.1). A failing `returns:`
      is reported (9.8.5) with the file and line, then the merged diff of
      §4.9, the expected text as left. The exact wording stays open.
- [x] **d. Open items.**
  - 11.1.2 stays open: implicit stringification is settled and leaves it,
    the names of §4.21c join the provisional list, and exit codes and report
    wording remain.
  - 11.6.2 closes (§4.16c).
  - 11.7.2 narrows to a program's structs and enums: the built-in types,
    lists included, have `PartialEq`, bounded on their type arguments, and
    a program's types get it only from a hand-written impl until 11.7.9 is
    designed (§4.16b).
  - 11.7.4 stays open for the `to_string` text of containers, a box
    included, structs and enums. The primitives and `Unit` (§4.16a) and
    `debug` (§4.19b) are settled.
  - 11.7.8 stays open. Its questions on `debug` and `assert_eq` close.
  - 11.7.9 stays open, reworded: `==` and `to_string` no longer work on
    every type.
  - 11.7.13 closes and merges into 11.7.4: `debug` writes a box as
    `(box ...)` (§5.4), and `to_string` on a box joins 11.7.4's container
    text.
- [x] **e. `returns:` in spec examples.** They write text such as
      `(Circle r = 2.0)`: 0.3 says that spec examples belong to no module,
      so their names have no paths. Real programs follow §4.1g and write
      full paths.
  - Possible later migration: `returns:` must omit the documented module's
    path.
- [x] **f. Examples §4.16 breaks.** Two spec examples use `==` or
      `to_string` on a program's type, which has neither (§4.16a, §4.16b).
  - 5.7.1.4 compares a `Weapon` with `==`, the call the 8.3.2 example above
    makes an error. The guard reads a bound field instead, which also
    shows that a guard need not be a comparison:

    ```
    (match legend
        (Weapon.Sword sword = s) if s.legendary => "legendary"
        _                                       => "ordinary")  ; returns: "legendary"; a guard is any <Value bool>  [5.7.1.4]
    ```

  - 4.5.2.1 calls `to_string` on a `Person`. The `print` only used the
    bindings, so the `do` goes and the `let`s move to the top level, like
    `john` and `jane` in 4.4.2:

    ```
    (let person_1 : Person = (Person.Employee person = john))
    (let person_2 : Person = (Person.Hacker person = (Hacker
        skill = "backdoors"
        salary = 1.0)))  ; a variant holding a struct built in place  [4.5.2.1]
    ```

---

## 5. Constraints on the canonical form

The full canonical form for every type is not written out yet. Magic text
and every `Canonical` impl must be:

1. **Faithful to equality**, or text equality is wrong.
   - Magic text is injective for each type: two values that differ
     structurally give different text. NaNs are the exception: `nan`
     equals `nan` (§4.8).
   - A `Canonical` impl follows the type's equality: values equal by its `Eq`
     impl give the same text, and unequal values give different text. So a
     set stored as an unsorted list, or an unreduced fraction, normalizes
     in its `Canonical`.
   - A type without `Eq` may give two values the same text only when they
     behave the same.
   - This is a `law:` of `Canonical` (4.6.2.12): the compiler does not check
     it in general, and an impl that breaks it is a bug in the impl.
2. **Deterministic.** Independent of allocation, hash-table order,
   addresses and the build.
3. **Tokenizable as tsc, with matched delimiters.** 4.6.9.7 compares
   "apart from the spaces between tokens", so the text must lex under
   section 1, and each impl's text closes every delimiter it opens.
   `tsc test` checks both (§4.3). The natural form is the "stringified
   literal": text that would rebuild the value if compiled.
4. **Written as code would write it**, for structs, enums, lists and
   boxes:
   - type arguments exactly where code requires them: on every generic
     constructor (7.2.3), and on an empty list;
   - every field, in declaration order, including one left at its default;
   - a box as `(box ...)` around its contents.

   ```
   (m::Employee name = "Jane" dept = "unknown")
   (m::Pair [u8] [string] first = 1 second = "one")
   Option.None [u8]
   (list 1 2)
   (list [u8])
   (box 5)
   ```

Functions (§2.9) are the one exception to rule 3's "stringified
literal": `<fn ...>` lexes but does not rebuild the value. A fancy string,
though a function, prints as its literal, which does rebuild it (§4.15b).

Type names in canonical text are fully qualified, built-ins excepted
(§4.1g).

Values of private types are printed in full (§4.5).

Numbers have no type suffix (§4.4).

Floats, signed zero, `Map` order and string escapes are settled in §4.8.
A `Map`'s literal form waits on the design of `Map` (3.5).

---

## Notes

- 2026-11-30, what `Canonical` guarantees: considered following the type's
  equality, strictly structural text, and the author's free choice. Chose
  equality: it keeps the reason `Canonical` is overridable (§2.2), while an
  impl that loses information is still a bug.
- 2026-11-30, private data: considered showing everything, eliding private
  values outside their module, and failing the test. Chose showing
  everything: tests, asserts and `debug` must tell values apart, and
  eliding would break injectivity (§5.1).
- 2026-11-30, checking `Canonical` text: considered documentation alone, a
  lex check, a lex check with matched delimiters, and a round-trip. Chose
  matched delimiters: unmatched ones would confuse and the text should fit
  tsc's style, while further checks would have the compiler judge what is
  relevant, which is the programmer's call.
- 2026-11-30, `Canonical`'s signature: considered returning a `string`,
  taking and returning a writer, and returning a structured `Text` value.
  Chose `string`: the smallest design, with the text in the programmer's
  hands, and its speed cost falls mostly on tests.
- 2026-11-30, the trait `debug` uses: considered `Canonical` then magic,
  `ToString` first, and always magic. Chose `Canonical`: debug output must
  tell values apart and should match test output.
- 2026-11-30, number suffixes: considered never suffixing, always
  suffixing, and suffixing all but `i32` and `f64`. Chose never: the type
  is known from the code, and requiring `assert_eq`'s values to match
  closes the one gap.
- 2026-11-30, struct, enum and list text: considered writing it as code
  would, dropping all type arguments, and omitting fields left at their
  defaults. Chose code form: it rebuilds data values and matches the
  spec's examples.
- 2026-11-30, container impls: considered bounding them on their contents,
  making them unconditional, and having none. Chose bounded: it keeps both
  the release guarantee (§2.5) and the meaning of the bound (§2.8).
- 2026-11-30, captures with no impl: considered accepting them as an
  exception, diagnosing where the closure is made, and eliding them in
  release. Chose the exception, with the note that it "should warn in the
  same way as everything else should".
- 2026-11-30, where the capture diagnostic appears: considered warning at
  the closure with release allowing it, the same with a release error, and
  warning where the function becomes text. Chose the release error, the
  same treatment as every other magic use; its strictness should go away if
  debugging is separated from release builds.
- 2026-11-30, separating debugging from release builds: considered making
  canonical text exist only outside release, stripping debugging calls from
  release, and no separation. Chose the first: `Canonical` impls aren't
  compiled and using `canonical` improperly is an error, which lifts the
  capture requirement.
- 2026-11-30, possible later addition: a hash impl may be created and fully
  auto-derived for every value, hashing the binary, which solves one
  possible hole.
- 2026-11-30, paths inside examples: considered the documented module's
  path, a segment for each example, and unqualified names. Chose the
  module's path: no new rules, and stable as examples are edited.
- 2026-11-30, other ways to change a foreign type's text: considered
  wrappers only and impls local to one example. Chose wrappers only: the
  need is rare, one value keeps one text, and more can be added later.
- 2026-11-30, warningless code in both builds: considered a lint on every
  use a release rejects, a warning that cannot be silenced, and narrowing
  the principle. Chose the lint: the principle holds by default and uses
  the existing lint system.
- 2026-11-30, NaN in tests: first chose to make any NaN comparison fail,
  then replaced that with plain text equality (`nan` equals `nan`), unlike
  `==`; the assert lint points out the difference.
- 2026-11-30, binary equality's types: considered primitives only, every
  type but functions by contents, and dropping the operator. Chose
  primitives: it covers floats with no pointer or layout questions, and can
  be widened later.
- 2026-11-30, lint subsets: an addition to the lint system. `debug_use` is
  a subset of `release_only_error`, covering `debug` calls only, so the
  spec's rule that each warning belongs to exactly one lint (4.7.3) has to
  change. The closest command still wins; at the same place, the narrower
  lint does, chosen over the strictest level winning and over an error
  (§4.9).
- 2026-11-30, `==` on a program's types: considered hand-written impls
  only, settling opt-in deriving now with its syntax later, designing
  deriving now, and impls that are always automatic. Chose hand-written
  only: deriving is outside this change, will likely be done through macros
  (with a syntax other than a plain `(derive [...])`), and adding it later
  should not break many examples.
- 2026-11-30, magic inside generic bodies: first chose to drop the impl of
  an unbounded `T` alone, over magic all the way down and using every impl.
  Then revised §2.4 instead, over exempting only a value typed exactly `T`
  and exempting every position typed `T`: the compiler uses whatever it can
  get on `T`, magic or not.
- 2026-11-30, the warning for an unbounded `T`: considered always warning
  at the body, warning only at a caller that causes magic, and never
  warning. Chose the body: the §2.4 revision changes only the text, and
  bodies stay checked once.
- 2026-11-30, `canonical_of`: considered ignoring the top impl with
  overrides by modified copy, field text overrides, whole-value magic only,
  and removing it. Chose the modified copy: it needs no new syntax, and the
  top impl must be ignored or the call would recurse.
- 2026-11-30, shared fn names: considered numbering every shared name,
  leaving the first bare, and a compile error. Chose numbering all: it
  extends `fn.N`, rejects no program, and a name that stops being unique
  shows up as a failing test.
- 2026-11-30, generic function values: considered covering them with the
  built-in text, magic, and an error. Chose the built-in text: a warning
  under magic could not be fixed. To be revised with 11.7.6.
- 2026-11-30, paths in `returns:`: considered a spec-only convention,
  letting `returns:` omit the documented module's path, and qualifying
  every spec example. Chose the convention, with a possible later migration
  to a strict form where that path must be omitted.
- 2026-11-30, layout of canonical text: considered one item per line
  always, a fixed width, keeping flat forms on one line, and leaving it to
  the compiler. Chose flat forms on one line: compact for small values with
  no width to choose. Long flat lists need the diff to elide unchanged
  stretches, to be designed later.
- 2026-11-30, `ToString`: considered defining it for primitives, for
  primitives and containers, and the method alone. Chose the method with
  primitives for now; containers wait for 11.7.4.
- 2026-11-30, `debug` output: considered bare text on standard error, bare
  text on standard output checked by `prints:`, and text with a source
  location. Chose bare text on standard error, with the location as a later
  IDE-dependent setting.
- 2026-11-30, `canonical_of` and `bineq`: considered two special forms,
  `bineq` as a closed trait method, and two functions. Chose special forms
  for now; closed traits may be deemed necessary later.
- 2026-11-30, the kinds revisited: 8.1.1 makes every built-in without side
  effects a function, which contradicted two special forms. Considered
  making a function type the test, making both functions, splitting them,
  and an exception by name. Chose to split them: `bineq` becomes a
  prelude trait method on the primitives, to be closed later, and
  `canonical_of` stays a special form. It has a side effect under a wider
  definition: a result that implicit runtime checks can change is not
  determined by the code alone. Checks that only warn or panic, such as
  overflow, never decide a result and stay outside it.
- 2026-11-30, accessor text: considered the `.` form with constructors left
  open, a `::` form, and fixing constructor text now. Chose the `.` form: it
  prints accessors as code writes them, and a constructor's type does not
  exist yet.
- 2026-11-30, project root: considered leaving it to 11.8.7, the entry
  module's directory, and a marker file. Chose the entry module's directory,
  which follows from 9.3.5.
- 2026-11-30, lint subset names: considered the narrowest name, the broad
  name, and both. Chose the narrowest, as a general rule for subsets.
- 2026-11-30, `unnamed_test_fn`: considered scanning `returns:` text,
  detecting closures while tests run, predicting them statically, and
  dropping the lint. Chose scanning: it runs in every build and targets the
  only text that can go stale.
- 2026-11-30, `prefer_assert` without deriving: considered firing only for
  types with `PartialEq`, and keeping "derivable". Chose `PartialEq` only:
  the suggested code always compiles. Support for derivable types can be
  added if and when deriving comes.
- 2026-11-30, the prelude: considered declaring the three traits, naming
  them all as `(todo)`, and also declaring the comparison traits. Chose
  names only: the smallest edit, with nothing fixed ahead of 11.7.8.
- 2026-11-30, fancy string text: considered the literal, an ordinary
  unnamed fn, and a `<fn>` form holding the literal. Chose the literal: it
  rebuilds the value and never goes stale from renumbering.
- 2026-11-30, default-value paths: first added the field or parameter name,
  over the holder's path alone. That could collide with a named fn, so the
  segment is marked: considered numbering it as a shared name, a compile
  error, and a marker. Chose `::=`, to show what is on the right-hand side.
- 2026-11-30, pins without `PartialEq`: considered a variant check for
  pinned variants with no fields, requiring `PartialEq` for every pin, and
  a built-in structural comparison. Chose the variant check: it is a shape
  test, so ordinary matches need no impl, and equality keeps one meaning.
- 2026-11-30, unpinned variants with no fields: extended the variant check
  to them, so that adding or dropping `^` never changes whether a pattern
  needs `PartialEq`. The `unpinned_name` warning stays.
- 2026-11-30, 11.7.13: considered merging it into 11.7.4, narrowing it to
  `to_string` on a box, and also closing 11.7.2 into 11.7.9. Chose the
  merge: what is left of it is container text, which 11.7.4 already holds.
  11.7.2 narrows to a program's types.
- 2026-11-30, where `prefer_assert` fires: considered outside tests only,
  everywhere, and folding it into `release_only_error`. Chose everywhere:
  `PartialEq` is the stronger check in a test too, and a test that wants
  text comparison can silence it.
- 2026-11-30, the build name: considered "normal build", "dev build" and
  "debug build". Chose "dev build": it pairs with "release build", and
  "debug" is already a special form.
- 2026-11-30, several warnings in one outcome: considered repeating
  `warning:` and adding `warnings:` to 0.3. Chose repeating it, as the spec
  already does.
- 2026-11-30, error names: considered reusing `assertion` only, provisional
  names now, and all `(todo)`. Chose provisional names.
- 2026-11-30, new spec examples: considered writing them during the spec
  edit and listing them in these notes. Chose listing them, so they can be
  reviewed first.
- 2026-11-30, the 5.7.1.4 guard: considered a guard on a bound field, `==`
  on a type with `PartialEq`, a pin, and a `PartialEq` impl for `Weapon`.
  Chose the field: it keeps `Weapon`, needs no impl, and shows a guard that
  is not a comparison.
- 2026-11-30, the 4.5.2.1 `print`: considered top-level `let`s, a bare
  expression, `debug`, and reading a field through a `match`. Chose
  top-level `let`s: they keep both bindings and their types, with no
  warning and no forward reference.
