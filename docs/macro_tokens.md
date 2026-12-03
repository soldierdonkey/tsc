# Macro tokens

Macros are planned (11.8.4). A procedural macro is a program function that
takes the tokens of its call and returns new tokens. Two rules are already
fixed: macros add no symbol tokens (1.2.7), and a form a macro builds takes
its `( )` or `{ }` from its type after expansion (2.4.2.6). These notes
cover what a macro sees: what each token knows, how a token stream is
built, and the methods on each part. They do not cover how a macro is
defined or called, when it expands, or template (quote) syntax, apart from
the bracket question in §4.4c.

A plain number, such as 2.4.2.6, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 The model, as decided
- §2 Decisions and their reasoning
- §3 What changes in the spec
- §4 Open questions, most consequential first
- §5 Constraints on macro tokens

## Decisions

Settled on 2026-12-02. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Symbol tokens (§2.1) | A macro works within the fixed symbol tokens of 1.2.7. It cannot add any. Carried over from the spec. |
| Brackets of built forms (§2.2) | A form a macro builds takes `( )` or `{ }` from its type after expansion. Code passed in keeps its written brackets, and they are checked. Carried over from 2.4.2.6. |

---

## 1. The model, as decided

Only the two rules in the spec are decided. Everything else, including the
token tree itself, is open (§4). §4.1 sketches the shape the open
questions lean toward.

- **The lexer's token set is closed.** Every token a macro reads or
  returns is one the lexer could have produced from source text.
- **A built form has no bracket until its type is known.** The compiler
  supplies `( )` or `{ }` after expansion, and expanded code is shown with
  that bracket. Brackets on code passed in are the user's, and are checked
  as usual.

---

## 2. Decisions and their reasoning

### 2.1 Macros add no symbol tokens

- [x] A macro works within the symbol tokens of 1.2.7 and the delimiters
  of 2.4. It cannot add a symbol token.
  - Why: every token is known in advance, so whitespace can be left out
    almost everywhere and an error can name the token that was probably
    meant (1.2.7).
  - Cost accepted: no macro can bring its own operator syntax. A macro
    that wants one takes a name instead.

### 2.2 A built form takes its bracket from its type

- [x] A form a macro builds, or that the compiler generates, has no
  bracket of its own. It takes the bracket its type calls for (2.4.2.1),
  and is shown with that bracket wherever expanded code is shown. The
  brackets around a macro call follow the type of its expansion. Code
  passed to a macro keeps the brackets it was written with, and they are
  checked as usual (2.4.2.6).
  - Why: brackets are for the reader of the source. A macro's template
    cannot know the types of its forms, since they depend on the code
    passed in. A bracket never changes what code does, so the compiler
    can supply it.
  - Cost accepted: a token for a built form needs a third bracket state
    besides `( )` and `{ }` (§4.4a).

---

## 3. What changes in the spec

Nothing yet. Once §4 is settled:

- 11.8.4 gains a pointer to these notes, and its open question on brackets
  in templates moves here (§4.4c).
- 11.8.4's question on derives written as macros (11.7.8) notes that a
  derive needs the item's docs (§4.2e).

---

## 4. Open questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later. What a token carries comes first, because every
macro ever written reads it. The method list comes late, because methods
can be added without breaking macros.

### 4.1 What a token carries

The shape these questions lean toward, with working names (§4.6c):

```
(enum TokenTree
    Group    |delim : Delim  stream : TokenStream  open : Span  close : Span|
    Ident    |name : string  span : Span|
    Keyword  |kw : Kw  span : Span|
    Punct    |op : Op  span : Span|
    Literal  |lit : Lit  span : Span|
    Attached |kind : AttachedKind  text : string  span : Span|)

(enum Delim
    Form |bracket : Bracket|   ; ( ) or { }
    Type                       ; [ ]
    Bars)                      ; | |
(enum Bracket Round Curly Unset)
```

- [ ] **a. Types.** Do tokens carry types? Leaning: no. Macros expand
  before type checking, which is why §2.2 exists. See §4.6a.
- [ ] **b. Spans.** What does a span hold? Leaning: the file, the start
  and end, and the chain of macro calls that produced the token. Errors in
  expanded code then point at real source, through each expansion.
- [ ] **c. Hygiene.** Where does a name a macro introduces look up its
  binding? Leaning: at the macro's definition by default, with
  `Span.call_site` to bind at the call instead. The hygiene context is part
  of the span, as in Rust.
  - The auto-binding macro in `value_parameters.md` §4.5a binds names the
    caller uses, so it needs `call_site`.
- [ ] **d. Spacing.** Does a token record whether whitespace followed it?
  Leaning: no. Rust needs `Spacing::Joint` because it builds `->` from
  single characters. Here `->` is one token (1.2.2), the token set is
  fixed, and 1.2.9 lists every place a space is needed, so the printer
  can always place spaces itself (§4.5f). `.`, `^` and `::` always print
  attached (1.2.10).
  - `..` is a joiner before a name and a separator in a pattern (1.2.8).
    A printer that chooses wrongly gives a layout warning, not a different
    meaning.
- [ ] **e. Ordinary comments.** Does a macro see them? Leaning: no; they
  are dropped. Docs and lint commands are a separate question (§4.2e).

### 4.2 The token tree

- [ ] **a. Tree or flat list.** Leaning: a tree. The lexer pairs
  delimiters, so a macro never sees an unmatched bracket. That includes
  `| |`: bars pair within one bracket level (2.4.1.2), and `|` is never
  an operator, so the lexer can pair them.
- [ ] **b. Keywords.** Are keywords their own variant, or identifiers with
  a flag? Leaning: their own variant, `Keyword`, built only from a closed
  enum `Kw`. 2.1 already makes them a separate class. A keyword cannot be
  bound or passed (2.2.1), so `Ident.new "if"` should fail when it is
  called, not later at expansion. Rust merges them.
  - Special forms such as `print` stay identifiers (2.2.2), as in the
    lexer.
- [ ] **c. Punctuation and operators.** Leaning: `Punct` holds an `Op`
  from a closed enum of the ten punctuation tokens of 2.3: `.` `:` `::`
  `->` `=>` `_` `@` `^` `..` `=`. Because the enum is closed, §2.1 holds
  by construction. The operators `+` `-` `*` `/` `%` `==` `<` `>` `<=`
  `>=` are identifiers bound to functions (2.5.1.2), so they are `Ident`.
  - [ ] Should `Ident.new` accept only those ten operator names among
    symbol names? Leaning: yes. Any other run of symbols does not lex as
    one token (1.2.7).
- [ ] **d. Unit.** Is `()` an empty group or a literal? Leaning: an empty
  `Form` group, since it is two delimiter tokens to the lexer. The parser
  reads it as the Unit literal (1.3.2.2). `Group.is_unit` tests for it.
- [ ] **e. Docs and lint commands.** Does a macro see `;:` docs and `;!`
  lint commands? Leaning: yes, as `Attached` tokens, in the order written,
  before the item they attach to (4.6.1, 4.7). A derive written as a
  macro (11.8.4) needs the item's docs. A macro that emits a `define`
  needs to attach one, since docs are checked (4.6).
  - [ ] Tokens, or a field on the item's group? A field would keep a
    macro from separating a doc from its item, so 4.6.1.7's "a doc that
    documents nothing" could not happen in expanded code. Tokens are
    simpler to read and build.

### 4.3 Literals

- [ ] **a. Parsed or raw text.** Leaning: parsed. Rust stores a literal as
  its text. A macro that reads a number here gets the number, and one that
  builds a string gets escaping done for it.

  ```
  (enum Lit
      Int   |value : ibig  radix : Radix  suffix : [Option NumType]|
      Float |decimal : string  suffix : [Option NumType]|
      Bool  |value : bool|
      Char  |value : char|
      Str   |value : string|
      Fancy |parts : [List FancyPart]|)
  (enum FancyPart
      Text  |text : string|
      Param |name : string  span : Span|)
  ```

- [ ] **b. Integers.** Leaning: the value as an `ibig`, so that `u256`
  literals fit, plus the radix and the suffix. Keeping the radix means
  re-emitted code still shows `0xFF`, and lints such as `leading_zero`
  (1.3.1.10) still have what they read.
- [ ] **c. Floats.** Leaning: the exact decimal digits, never a float
  value. A literal is rounded once, from its exact decimal value, to its
  own type (1.3.1.9). Storing an `f64` would make `0.1_f128` wrong.
- [ ] **d. Fancy strings.** Leaning: a list of text parts and parameters,
  each parameter with its span. A macro can then read, rename or add the
  `${name}` parameters (1.3.4.3, 5.1.2).
- [ ] **e. Negative literals.** Leaning: `-5` is one `Int` token (1.2.3).
  The identifier `-` followed by `Int 5` prints as `- 5`, a call, not a
  literal. The printer must keep that space, a case 1.2.9 leaves out
  because it changes meaning rather than tokens.

### 4.4 Brackets in macro code

- [ ] **a. Bracket states.** Leaning: `Round`, `Curly` and `Unset`.
  Code passed in arrives as `Round` or `Curly`, as written. A group a
  macro builds starts `Unset` and takes its bracket from its type (§2.2).
  `[ ]` and `| |` are their own delimiters, since their meaning never
  depends on a type.
- [ ] **b. Explicit brackets on output.** May a macro set `Round` or
  `Curly` on a form it builds? Leaning: yes, and it is checked like
  written code (2.4.2.3). A form copied from the input keeps its bracket,
  so it is checked in either case.
- [ ] **c. Template brackets (from 11.8.4).** In a macro's template, do
  `( )` and `{ }` mean the same and go unchecked? Leaning: yes, and both
  read as `Unset`, except that `{fn ...}` reads as `Curly`, since fn always
  makes a function (2.4.2.5).

### 4.5 Methods

Methods can be added later without breaking macros, so only the shape
needs to be settled now.

- [ ] **a. TokenStream.** Leaning: `new`, `from` (a list of trees),
  iteration, `len`, `get`, `append`, `concat`, `span` (covering the
  whole stream), `parse : [string -> [Result TokenStream Diagnostic]]`
  through the real lexer, and `to_text` (§4.5f).
- [ ] **b. Group.** Leaning: `delim`, `stream`, `span`, `open_span`,
  `close_span`, `with_stream` (new contents, same delimiter and spans),
  `with_bracket` and `is_unit` (§4.2d).
- [ ] **c. Ident, Keyword and Punct.** Leaning: `Ident.new name span`,
  which fails on a keyword, on a name with `-` (1.2.6) and on a symbol
  name other than the operators (§4.2c); `name`, `span` and `with_span`.
  `Keyword` and `Punct` are built only from `Kw` and `Op`, and have `kw`
  or `op`, and `span`.
- [ ] **d. Literal.** Leaning: `int value suffix`, `float decimal suffix`,
  `string`, `char`, `bool`, `fancy parts`; a reader for each field;
  `suffix` and `with_suffix`. Strings are escaped when printed (1.3.5).
  Whether a value fits its type is left to the compiler (1.3.1.9), since
  the type may come from where the literal is used.
- [ ] **e. Span and diagnostics.** Leaning: `call_site`, `def_site`,
  `join`, `resolved_at` and `located_at` (as in Rust), plus `error msg` and
  `warning lint msg`. A warning names a lint of 4.7, so a `;! allow`
  above the call can silence it.
- [ ] **f. Printing.** Leaning: `to_text` lays a stream out by 1.5, the
  way canonical text is laid out from its tokens (8.10.4). `to_text`
  followed by `parse` gives the same stream, apart from spans (§5.2).

### 4.6 Beyond tokens

- [ ] **a. Types for macros.** Should a macro ever be able to ask for a
  type? Leaning: no. It would mean expanding after type checking, and
  2.4.2.6 rests on macros not knowing types.
- [ ] **b. Derives as macros (11.8.4).** Can a program write a derive
  (11.7.8) as a macro? Tokens alone do not settle it, but §4.2e is what
  would let a derive read the item's docs.
- [ ] **c. Working names.** `TokenTree`, `TokenStream`, `Group`, `Ident`,
  `Keyword`, `Punct`, `Op`, `Kw`, `Attached`, `Lit`, `Span` and
  `Bracket.Unset` are working names, settled with the rest of 11.8.4.

---

## 5. Constraints on macro tokens

The token model is still open (§4). Whatever it becomes, it must be:

1. **Lexically closed**, or §2.1 fails.
   - No value of the token types can stand for a token the lexer would
     not produce.
2. **Round-trippable**, or expanded code shown to a user does not mean
   what ran.
   - Printing a stream and lexing the text gives the same tokens. The
     printer needs the spacing rules of 1.2.9, and the space between `-`
     and a number (§4.3e).
3. **Faithful to written brackets**, or 2.4.2.6's check on code passed in
   is lost.
   - A group from the input keeps `Round` or `Curly` through the macro.
4. **Exact in its literals**, or a literal can mean another number.
   - No literal is rounded or narrowed before its type is known (1.3.1.9).
5. **Located**, or errors in expanded code point nowhere.
   - Every token has a span that leads back to source text, through each
     expansion.

The parts still open are in §4.

---

## Notes

- 2026-12-02, starting point: considered Rust's `proc_macro` as it is,
  and a version adapted to tsc. Leaning to adapt it: the fixed token set
  removes the need for `Spacing`, keywords stay a separate class as in 2.1,
  and literals are parsed values because of 1.3.1.9.
- 2026-12-02, operators: the first draft put the operators in `Op`. 2.1
  and 2.5.1.2 make them identifiers, so `Op` holds only the ten
  punctuation tokens of 2.3 (§4.2c).
