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
- §4 Open questions, most consequential first
- §5 Constraints on the canonical form

---

## 1. The model, as decided

Two traits turn a value into text, each for its own job:

| Trait      | Job                | Used by                                              |
|------------|--------------------|------------------------------------------------------|
| `ToString` | display text       | only an explicit `to_string` call (for example, to `print`) |
| `Literal`  | canonical text     | `returns:`, `assert_eq`, failure reports, and (pending §4.2) `debug` |

`Literal` is a working name (§4.11).

**Magic stringification** ("magic" in these notes) is compiler-built
canonical text. It is the fallback when a type has no `Literal` impl:

- In a normal build, each place that uses magic **warns** (lint
  `magic_string`).
- In a release build, each use is an **error**, whatever the lint level.
- Under `tsc test`, and in doc examples in every build, it neither warns
  nor errors.

For tests, **equality is text equality**: two values are equal when their
canonical texts (`Literal`, else magic) match. It is not an `Eq` impl.

`ToString` is never consulted by any of this. Implementing only `ToString`
does nothing for tests.

---

## 2. Decisions and their reasoning

### 2.1 Test equality compares canonical text, not `Eq`

- [x] `returns:` and `assert_eq` compare canonical text.
  - Why: `returns: X` gives the expected value as text (4.6.9.7), so a
    byte-level or trait-level comparison has nothing to compare against.
    The expected side is a string, so the actual side becomes one too.

### 2.2 Two traits: `ToString` for display, `Literal` for canonical text (was 1C)

- [x] Comparison and canonical text use `Literal`, then magic. Display uses
      `ToString`.
  - Why: display and canonical text are different jobs (Rust's `Display`
    and `Debug`, Python's `__str__` and `__repr__`). A display impl can say
    anything: a `ToString` that prints `"Circle"` for every circle would
    make every circle compare equal, `returns:` text would have to be
    written in each type's display format, which may not lex as tsc, and
    changing a display format would break every doc example.
  - Why not magic alone for comparison: a type must be able to override its
    canonical form, for example a set that prints its items sorted (§4.3).
  - Cost accepted: one more prelude trait, and a hand-written `Literal` can
    be wrong (§4.3).

### 2.3 `assert_eq` is a reserved special form (was 2A)

- [x] `(assert_eq a b)` and `(assert_eq a b "message")` compare by
      `Literal`, then magic. `assert` is unchanged and takes any `bool`.
      `assert_eq` is reserved in the spec (2.2.2, 4.1.9, 8.1.2, 8.9.6);
      calling it is an error until it is designed.
  - Why: `(== a b)` keeps one meaning everywhere, the failure message can
    show both sides as text, and `assert` is already a special form (8.9).
  - Rejected: making `assert` treat a literal `(== a b)` specially breaks
    substitution (`(let ok = (== a b)) (assert ok)` would differ) and only
    catches the literal form. A general text-equality operator such as
    `(same a b)` would leak a slow structural equality into production
    code, and two equalities invite confusion. Text equality only in
    `returns:` would leave asserts on types without `PartialEq` unwritable.

### 2.4 Generic bodies: an unbounded `T` uses magic (was 3B)

- [x] Inside a generic body, `T` uses a trait impl only when the body's
      bounds include that trait. `[T with [Literal T]]` uses `Literal`. An
      unbounded `T` uses magic, warned once, at the body.
  - Why: a monomorphized `T` is still a type that has only its bounds;
    nothing else is known about it in the body. Magic for an unbounded `T`
    whose instantiation has an impl is not an inconsistency, because the
    body never knew about that impl. Generic bodies stay checked once
    (7.5.4), and the fix the warning suggests (add the bound) teaches the
    right habit.
  - An unbounded generic `debug` erroring in a release build is correct.
  - Rejected: choosing per instantiation makes a library's warnings depend
    on its callers and is specialization on whether an impl exists, which
    the overlap rules (7.5.6.3) avoid. Requiring a bound with no fallback
    makes debugging generic code mean editing its bounds.

### 2.5 Diagnostics: a lint for the warning, a fixed release error (was 4C)

- [x] The **warning** is the lint `magic_string`, `warn` by default:
      "magic_string is used here". It makes programmers careful about where
      magic appears, not forbid it, and a dev build can silence it with the
      usual levels (4.7).
- [x] The **error** is fixed, not a lint, and applies in a release build
      whatever the lint level: "magic_string is not allowed here".
  - Why: quiet dev builds when wanted, and a guaranteed release. A pure
    lint loses the release guarantee to `;! allow`; a pure fixed rule
    breaks "every warning has a lint" (4.7.4.1).
- [x] A doc example is a test, so it is test context in every build that
      compiles it (4.6.9.10a). Magic in an example never warns or errors.
- [x] A `debug` left in a release build is already an error (8.9.5). In a
      release build the magic rule matters only for `assert_eq`, which
      §2.6 makes test-only anyway.
- [x] "Warn each time" means each call site, matching 4.7.

### 2.6 `assert_eq` is test-only (was 5B)

- [x] `assert_eq` compiles in examples and test runs, and is an error in a
      release build. Production code uses `(assert (== a b))` with a real
      `PartialEq`.
  - Why: it fits "magic is a testing aid" most cleanly. String equality is
    a testing tool, and runtime equality is a trait. No magic code ships in
    release binaries.
  - This stands even for types that all have `Literal`, where no magic
    would be needed: allowing it then would make `assert_eq`'s legality
    depend on its operands' types.
  - Rejected: exempting comparison-magic ships magic code and magic panic
    text; compiling `assert_eq` to nothing hides production-only failures
    and drops argument side effects.
  - A lint recommends `(assert (== a b))` over `assert_eq` when the type
    has `PartialEq` (§4.9).

### 2.7 A value's parts use `Literal`, then magic, never `ToString` (was 6B)

- [x] Each part of a magic string uses its type's `Literal` impl when there
      is one, and magic otherwise. For example, a magic `Employee` with a
      `Date` field uses `Date`'s `Literal` text for that field.
  - Why: `Literal` is canonical by contract (§4.3), so mixing compiler text
    with `Literal` text keeps the result canonical. The objection to mixing
    applied to `ToString`, not to `Literal`.

### 2.8 Magic is a fallback outside trait resolution (was 4.1b)

- [x] Magic is not an impl. Only hand-written or built-in impls satisfy
      `[Literal T]`. Where none exists, magic is used and warns (§2.5).
  - Why: no overlap problem, and the bound means "this type chose its
    form", which is what §2.4's "add the bound" fix and §2.5's "no impl
    exists, so magic is used" already assume. Generics cost nothing,
    since §2.4 settles that an unbounded `T` uses magic.
  - Rejected: an automatic impl of `Literal` for every type, replaced by a
    hand-written one. Replacing an automatic impl breaks the overlap rule
    (7.5.6.3), the same problem as 11.7.9. The bound would mean nothing,
    since every type meets it, contradicting §2.4, and "magic is used"
    would stop meaning "no impl exists", so §2.5 would need restating.
    Its only gain, that `[T with [Literal T]]` is always satisfiable, is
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
    `[-> u32]` closure made in `make_adder [T]` capturing an empty
    `(list)` would print the same for every `T`.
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
    them by text is allowed only because `returns:` and `assert_eq` are
    test-only (§2.6); 3.3.6 should say so.

---

## 3. What changes in the spec

- 8.3.2 "`==` works on every type except function types" becomes "`==` is
  `PartialEq`'s method and works on the types that implement it".
  Automatic `Eq` impls (11.7.9) are no longer needed just so tests work.
- 8.6.6 "`to_string` turns a value of any type into text" becomes "a value
  whose type implements `ToString`".
- 8.9.4 "debug writes a value of any type" stays true, through `Literal`
  then magic (pending §4.2).
- 4.6.9.7 "implicit stringification (todo)" is defined: `Literal`, then
  magic.
- 8.9.6 `assert_eq`: reserved already; still to be designed (§4.9).
- 11.7.8 "Should debug require a trait?" closes: no, it falls back to
  magic.
- 3.3.6 "function values cannot be compared" gains: except by canonical
  text in `returns:` and `assert_eq`, which are test-only (§2.9).
- 1.5.9 gains exception 9e for `<fn ...>` text (§4.1h).
- The prelude gains a built-in `Literal` impl for function types
  (§4.1j), and 4.7 a lint suggesting a name for a closure whose text
  appears in a test (§4.1a).
- 4.7 gains the `magic_string` lint, and the build modes gain the fixed
  release error. The spec has no release build yet (11.8 needs one).

---

## 4. Open questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 Functions, and types a program cannot give an impl

Functions are the hardest part of the canonical form, and every value that
holds one depends on the answer.

The form is decided (§2.9), and so are its details below, except
private captured values (i), which are decided with §4.5.

- [x] **a. Paths of anonymous closures.** An unnamed fn's path ends in
      its position among the unnamed fns of the enclosing define, counted
      from 0 in source order: `m::make_adder::fn.0`. A named fn (5.4.3)
      uses its name. A lint suggests naming a closure whose text appears
      in a test.
  - Why: deterministic and needs nothing from the closure's author.
    Renumbering is local: only examples showing closures from the edited
    define change, and the lint's fix makes the text stable.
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
  - Follows: the project root's location is open (11.8.7), and every
    path in canonical text depends on it.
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
      before it. Spread over lines like any form (rules 3, 5, 6): `<fn`,
      path, type arguments and signature on the first line, one capture
      per line, closers stacked at the end of the last line:

  ```
  <fn m::price::fn.0 [u32 -> u32] |
      base = 10
      rate = 3|>
  ```

  - Why: `< fn ... >`, as rule 1 gives for two words, reads as
    comparisons. Equality ignores spaces between tokens (4.6.9.7), so
    layout affects only how reports look.
  - Rejected: no exception (`< fn ... >`); one line always (wide failure
    reports).
- [ ] **i. Private captured values.** A closure from another module
      capturing a value with private fields. Decided with §4.5: a
      captured value is printed like any other value of its type.
- [x] **j. Impl or magic.** The compiler provides a `Literal` impl for
      every function type, as it does for the built-ins of §4.8. Function
      values never warn, a value holding one warns only if its own type
      lacks an impl, and `[T with [Literal T]]` is met by function types.
  - Why: the form is deterministic and canonical, so it is a real impl,
    not a testing aid. Under magic, every struct holding a callback would
    warn even with a hand-written `Literal`.
  - Cost accepted: release code that calls `literal` on a function puts
    paths and captured values in the binary.
  - Rejected: always magic (every function-holding value warns, and no
    function type meets the bound); a built-in impl that is a release
    error to call (a third kind of impl to specify).
- [x] **k. The orphan problem.** No new rule. A type from another module
      with no impl uses magic, which is silent under `tsc test`. To change
      its form, wrap it in a local type with its own `Literal` impl, or
      ask the owner for one.
  - Why: the problem only arises when overriding the form or in a
    normal-build `debug`, both rare enough for a wrapper.
  - Rejected: test-only orphan impls (two modules could give one type
    two impls, and the owner's later impl would conflict); a per-call
    text fn on `assert_eq` (grows a special form, and does nothing for
    `returns:`).
  - [ ] Is a wrapper type the only way out?

### 4.2 Which trait does `debug` use?

Decides what `debug` prints in every program, and whether §3's 8.9.4 line
and §2.4's bound are right as written.

- **`Literal`, then magic.** Output matches failure reports and
  `returns:`, so it can be pasted into an example. Leaning, and assumed by
  §2.4.
- **`ToString`, then `Literal`, then magic.** Friendlier output, but three
  sources of text, and `debug` would need both bounds in generic code.

### 4.3 What `Literal` promises, and whether it is checked

§5's guarantees were the compiler's job; a hand-written impl can now break
them, and a wrong impl gives wrong test results silently.

- [ ] Only documented.
- [ ] Checked under `tsc test`: every `Literal` string produced while tests
      run must lex, or the example fails.
- [ ] Round-trip: the text must compile back to an equal value. Strongest,
      but needs §5.3's form to be real code, and is impossible for private
      fields (§4.5) and functions (§4.1).
- [ ] Must values equal by `Eq` have the same `Literal` text? Not checkable
      in general. This is the semantic-equality case: a set stored as an
      unsorted list, or an unreduced fraction, is equal by a hand-written
      `Eq` but differs in text unless its `Literal` normalizes. It is the
      main cost of not using `Eq`, and the reason `Literal` is overridable.

### 4.4 Number literals: with or without a type suffix?

Affects how every numeric `returns:` is written.

- [ ] Does `5_u8` print as `5` or `5_u8`? `returns:` is not compiled, so X
      has no type of its own. Suffixes make `returns: 5` fail for a `u8`.
      No suffixes make values of different types give the same text, which
      is fine as long as both sides always have the same type. Under §2.2
      this is part of each number type's built-in impl.

### 4.5 Private fields

- [ ] Does magic text for a type from another module show its private
      fields? A test needs them to distinguish values, but showing them
      leaks a module's internals (9.5, 9.6) into another module's examples.
      Under §2.2, "no" is more acceptable: the owner can write a `Literal`
      impl that shows what it chooses. But "no" breaks injectivity (§5.1)
      for magic text of such types.

### 4.6 Logging in a release build

- [ ] With `debug` banned in a release build (8.9.5), production logging
      needs another way to turn values into text. Does it use `ToString`
      (display) or `Literal` (canonical)? Is there a release-allowed
      logging form, and which trait does it require?

### 4.7 `Literal`'s signature

Every hand-written impl is written against it, so it is costly to change
once impls exist.

- [ ] `literal : [T -> string]`: simple, but rebuilds strings for every
      nested part.
- [ ] A writer or builder argument: efficient, and lets the compiler
      indent long output. Needs a writer type the prelude does not have.

### 4.8 Built-in impls, and floats

- [ ] Which built-in types get compiler-provided `Literal` impls, so they
      never warn: numbers, `bool`, `char`, `string`, `Unit`, `[List T]`,
      `[Option T]`, `[Result T E]`, `[Box T]` (8.8, 11.7.13), `[Map K V]`?
- [ ] `Map` key order: sort by the keys' `Literal` text, or require `Ord`
      on keys?
- [ ] Float formatting: shortest round-trip (so `(+ 0.1 0.2)` gives
      `0.30000000000000004` and `returns: 0.3` correctly fails) or another
      algorithm. It must be specified, or results differ across targets.
- [ ] Signed zero: `(== 0.0 -0.0)` is true, but the texts differ unless the
      form prints them the same. Decide, or document.
- [ ] NaN: `(== nan nan)` is false (8.3.3), but `"nan"` equals `"nan"`, so
      `returns: nan` works and `assert_eq` passes where `(assert (== x x))`
      fails. Probably desirable for tests; document it.

### 4.9 The two assert lints, and `assert_eq`'s message

- [ ] §2.3 suggested a lint toward `assert_eq` for `(assert (== a b))`.
      §2.6 decided a lint the other way: toward `(assert (== a b))` when
      the type has `PartialEq` or a `PartialEq` impl is "deemed derivable".
      These conflict. Likely resolution: keep only §2.6's lint, since
      `assert_eq` is test-only. NaN (§4.8) is a case where the two forms
      differ.
- [ ] Define "deemed derivable".
- [ ] The exact text of `assert_eq`'s failure message ("left: ...,
      right: ...").

### 4.10 Reusing magic inside a hand-written `Literal`

- [ ] A built-in such as `(literal_of x)` would let an impl override one
      field and keep the magic form for the rest. Does calling it count as
      a magic use that warns?

### 4.11 Name and relationship to `ToString`

- [ ] Name: `Literal`, `Debug`, `Repr` or `Canonical`? `Literal` already
      names a grammar category in the spec (`<Literal>`, 1.3). `Debug`
      differs from the `debug` special form (4.1.9) only in case.
- [ ] Is `ToString` blanket-implemented from `Literal`? That conflicts
      with hand-written `ToString` impls under the overlap rule.
- [ ] Is either a supertrait of the other? Probably not; the jobs are
      independent.

### 4.12 A panic inside a `Literal` impl

- [ ] During a test, a `Literal` impl panics while a failure report is
      being built. Does the example fail with that panic, or does the
      report fall back to magic and note the panic?

### 4.13 Dropping magic diagnostics later

- [ ] Should the language plan for a transition in which compilers ignore
      every magic diagnostic, both the `magic_string` warning and the
      release error? Magic would become an ordinary, always-allowed
      fallback, and needs a story for what a release build may then
      contain. Speculative; nothing depends on it now.

---

## 5. Constraints on the canonical form

The full canonical form for every type is a todo. Whatever it becomes,
magic text and every `Literal` impl must be:

1. **Injective for each type.** Two values that differ structurally give
   different text, or text equality is wrong.
2. **Deterministic.** Independent of allocation, hash-table order,
   addresses and the build. A `Box` prints its contents (8.8.6 and 11.7.13
   lean this way already).
3. **Tokenizable as tsc.** 4.6.9.7 compares "apart from the spaces between
   tokens", so the text must lex under section 1. The natural form is the
   "stringified literal": text that would rebuild the value if compiled,
   for example `(Employee name = "Jane" age = 30)` and `Option.None [u8]`.

Functions (§2.9) are the one exception to rule 3's "stringified
literal": `<fn ...>` lexes but does not rebuild the value.

Type names in canonical text are fully qualified, built-ins excepted
(§4.1g).

The parts of the form still open are §4.4 (number suffixes), §4.5
(private fields) and §4.8 (built-ins and floats).
