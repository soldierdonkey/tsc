# macros-macro-tokens

Macros are planned (`#open_macros`). A procedural macro is a program
function that takes the tokens of its call and returns new tokens. Two rules
are already fixed: macros add no symbol tokens (`#maximal_munch`), and a
form a macro builds takes its `( )` or `{ }` from its type after expansion
(`#generated_forms_bracket`). These notes cover what a macro sees: what each
token knows, how a token stream is built, and the methods on each part. They
do not cover how a macro is defined or called, when it expands, or template
(quote) syntax, apart from the bracket question in
[brackets in macro code, c](#brackets-in-macro-code) and the two tokens in
[symbol tokens for macros](#symbol-tokens-for-macros). Syntax is
hypothetical.

- **Area:** `macros`
- **Added:** 2026-12-03
- **Progress:** 0/3 (keep in sync with the row in [../TODO.md](../TODO.md))

## Decisions

Settled on 2026-12-02. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Symbol tokens ([why](#macros-add-no-symbol-tokens)) | A macro works within the fixed symbol tokens of `#maximal_munch`. It cannot add any. Carried over from the spec. |
| Brackets of built forms ([why](#a-built-form-takes-its-bracket-from-its-type)) | A form a macro builds takes `( )` or `{ }` from its type after expansion. Code passed in keeps its written brackets, and they are checked. Carried over from `#generated_forms_bracket`. |

## Steps

- [ ] Settle the [open questions](#open-questions), most consequential
      first (`/resolve`).
- [ ] Make the edits in [Spec changes](#spec-changes).
- [ ] Move the reasoning into the spec as `why:` lines, and delete this
      todo with its `docs/TODO.md` row.

## Files

- `spec/programs.tscd` (`#open_macros`), and `spec/macros.tscd` once
  there are macro rules

## The model

Only the two rules in the spec are decided. Everything else, including the
token tree itself, is open ([open questions](#open-questions)).
[What a token carries](#what-a-token-carries) sketches the shape the open
questions lean toward.

- **The lexer's token set is closed.** Every token a macro reads or
  returns is one the lexer could have produced from source text.
- **A built form has no bracket until its type is known.** The compiler
  supplies `( )` or `{ }` after expansion, and expanded code is shown with
  that bracket. Brackets on code passed in are the user's, and are checked
  as usual.

## Reasoning

### Macros add no symbol tokens

- [x] A macro works within the symbol tokens of `#maximal_munch` and the
  delimiters of `#delimiters`. It cannot add a symbol token.
  - Why: every token is known in advance, so whitespace can be left out
    almost everywhere and an error can name the token that was probably
    meant (`#maximal_munch`).
  - Cost accepted: no macro can bring its own operator syntax. A macro
    that wants one takes a name instead.

### A built form takes its bracket from its type

- [x] A form a macro builds, or that the compiler generates, has no
  bracket of its own. It takes the bracket its type calls for
  (`#braces_for_functions`), and is shown with that bracket wherever
  expanded code is shown. The brackets around a macro call follow the type
  of its expansion. Code passed to a macro keeps the brackets it was written
  with, and they are checked as usual (`#generated_forms_bracket`).
  - Why: brackets are for the reader of the source. A macro's template
    cannot know the types of its forms, since they depend on the code
    passed in. A bracket never changes what code does, so the compiler
    can supply it.
  - Cost accepted: a token for a built form needs a third bracket state
    besides `( )` and `{ }`
    ([brackets in macro code, a](#brackets-in-macro-code)).

## Spec changes

Nothing yet. Once the [open questions](#open-questions) are settled:

- `#open_automatic_impls`'s question on deriving a program's own traits
  notes that a derive needs the item's docs
  ([the token tree, e](#the-token-tree)).

## Open questions

Ranked by how much other design rests on the answer and how costly it
would be to change later. What a token carries comes first, because every
macro ever written reads it. The method list comes late, because methods
can be added without breaking macros.

### What a token carries

The shape these questions lean toward, with working names
([beyond tokens, c](#beyond-tokens)):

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
  before type checking, which is why
  [a built form takes its bracket from its type](#a-built-form-takes-its-bracket-from-its-type).
  See [beyond tokens, a](#beyond-tokens).
- [ ] **b. Spans.** What does a span hold? Leaning: the file, the start
  and end, and the chain of macro calls that produced the token. Errors in
  expanded code then point at real source, through each expansion.
- [ ] **c. Hygiene.** Where does a name a macro introduces look up its
  binding? Leaning: at the macro's definition by default, with
  `Span.call_site` to bind at the call instead. The hygiene context is part
  of the span, as in Rust.
  - A macro that binds each value parameter for a body, so that a local
    `n` stands for `(value_of [N])` (`#value_parameters`, `#value_of`),
    binds names the caller uses, so it needs `call_site`. Value parameters
    left that macro to this work.
- [ ] **d. Spacing.** Does a token record whether whitespace followed it?
  Leaning: no. Rust needs `Spacing::Joint` because it builds `->` from
  single characters. Here `->` is one token (`#arrow_token`), the token set
  is fixed, and `#required_whitespace` lists every place a space is needed,
  so the printer can always place spaces itself ([methods, f](#methods)).
  `.`, `^` and `::` always print attached (`#joiner_spacing`).
  - `..` is a joiner before a name and a separator in a pattern
    (`#spacing_categories`). A printer that chooses wrongly gives a layout
    warning, not a different meaning.
- [ ] **e. Ordinary comments.** Does a macro see them? Leaning: no; they
  are dropped. Docs and lint commands are a separate question
  ([the token tree, e](#the-token-tree)).

### The token tree

- [ ] **a. Tree or flat list.** Leaning: a tree. The lexer pairs
  delimiters, so a macro never sees an unmatched bracket. That includes
  `| |`: bars pair within one bracket level (`#bar_pairing`), and `|` is
  never an operator, so the lexer can pair them.
- [ ] **b. Keywords.** Are keywords their own variant, or identifiers with
  a flag? Leaning: their own variant, `Keyword`, built only from a closed
  enum `Kw`. `#token_classes` already makes them a separate class. A keyword
  cannot be bound or passed (`#keywords_reserved`), so `Ident.new "if"`
  should fail when it is called, not later at expansion. Rust merges them.
  - Special forms such as `print` stay identifiers (`#special_forms`), as in
    the lexer.
- [ ] **c. Punctuation and operators.** Leaning: `Punct` holds an `Op`
  from a closed enum of the ten punctuation tokens of `#punctuation`: `.`
  `:` `::` `->` `=>` `_` `@` `^` `..` `=`. Because the enum is closed,
  macros add [no symbol tokens](#macros-add-no-symbol-tokens) by
  construction. The operators `+` `-` `*` `/` `%` `==` `<` `>` `<=` `>=` are
  identifiers bound to functions (`#function_values_are_values`), so they
  are `Ident`.
  - [ ] Should `Ident.new` accept only those ten operator names among
    symbol names? Leaning: yes. Any other run of symbols does not lex as
    one token (`#maximal_munch`).
- [ ] **d. Unit.** Is `()` an empty group or a literal? Leaning: an empty
  `Form` group, since it is two delimiter tokens to the lexer. The parser
  reads it as the Unit literal (`#unit_literal`). `Group.is_unit` tests for
  it.
- [ ] **e. Docs and lint commands.** Does a macro see `;:` docs and `;!`
  lint commands? Leaning: yes, as `Attached` tokens, in the order written,
  before the item they attach to (`#doc_attachment`, `#lint_commands`). A
  derive written as a macro (`#open_macros`) needs the item's docs. A macro
  that emits a `define` needs to attach one, since docs are checked
  (`#doc_comments`).
  - [ ] Tokens, or a field on the item's group? A field would keep a
    macro from separating a doc from its item, so `#doc_documents_nothing`'s
    "a doc that documents nothing" could not happen in expanded code. Tokens
    are simpler to read and build.

### Literals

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
  (`#leading_zero`) still have what they read.
- [ ] **c. Floats.** Leaning: the exact decimal digits, never a float
  value. A literal is rounded once, from its exact decimal value, to its
  own type (`#literal_fits_type`). Storing an `f64` would make `0.1_f128`
  wrong.
- [ ] **d. Fancy strings.** Leaning: a list of text parts and parameters,
  each parameter with its span. A macro can then read, rename or add the
  `${name}` parameters (`#fancy_string_parameters`, `#fancy_strings`).
- [ ] **e. Negative literals.** Leaning: `-5` is one `Int` token
  (`#negative_literal_token`). The identifier `-` followed by `Int 5` prints
  as `- 5`, a call, not a literal. The printer must keep that space, a case
  `#required_whitespace` leaves out because it changes meaning rather than
  tokens.

### Brackets in macro code

- [ ] **a. Bracket states.** Leaning: `Round`, `Curly` and `Unset`.
  Code passed in arrives as `Round` or `Curly`, as written. A group a
  macro builds starts `Unset` and takes its bracket from its type
  ([why](#a-built-form-takes-its-bracket-from-its-type)).
  `[ ]` and `| |` are their own delimiters, since their meaning never
  depends on a type.
- [ ] **b. Explicit brackets on output.** May a macro set `Round` or
  `Curly` on a form it builds? Leaning: yes, and it is checked like
  written code (`#wrong_bracket`). A form copied from the input keeps its
  bracket, so it is checked in either case.
- [ ] **c. Template brackets (from `#open_macros`).** In a macro's template,
  do `( )` and `{ }` mean the same and go unchecked? Leaning: yes, and both
  read as `Unset`, except that `{fn ...}` reads as `Curly`, since fn always
  makes a function (`#fn_in_braces`). Whether most template forms make a
  function depends on the code passed in, as with an if whose branches are
  passed, so the template cannot know their bracket.

### Symbol tokens for macros

`$` and `!` are not in the fixed set of `#maximal_munch`, so code using
them does not lex today, and giving either a meaning later breaks nothing.
Each would have one meaning, fixed by the language. Neither is a token a
macro gives its own meaning to, which would bring back per-macro operator
syntax ([why](#macros-add-no-symbol-tokens)).

- [ ] **a. `$` as unquote in templates.** Leaning: yes. A template needs a
  splice marker that ordinary code cannot contain, or a template cannot
  quote code that uses it. `$` already marks a splice in fancy strings
  (`${name}`, `#fancy_string_parameters`).
  - `$` is consumed when the template expands, so it never reaches a
    macro's input or output. `Op` stays closed
    ([constraints, 1](#constraints)).
  - Cost: a macro that writes a macro needs an escape, such as `$$`.
- [ ] **b. `!` to mark a macro call (`name!`).** Leaning: undecided.
  - For: the brackets around a macro call follow its expansion
    (`#generated_forms_bracket`), so without a mark neither a reader nor
    the extension can tell a macro call from a function call, or which
    bracket rule applies.
  - Against: more syntax, and `;!` already starts a lint command
    (`#lint_command_syntax`). That clash is visual, not lexical.

### Methods

Methods can be added later without breaking macros, so only the shape
needs to be settled now.

- [ ] **a. TokenStream.** Leaning: `new`, `from` (a list of trees),
  iteration, `len`, `get`, `append`, `concat`, `span` (covering the
  whole stream), `parse : [string -> [Result TokenStream Diagnostic]]`
  through the real lexer, and `to_text` ([methods, f](#methods)).
- [ ] **b. Group.** Leaning: `delim`, `stream`, `span`, `open_span`,
  `close_span`, `with_stream` (new contents, same delimiter and spans),
  `with_bracket` and `is_unit` ([the token tree, d](#the-token-tree)).
- [ ] **c. Ident, Keyword and Punct.** Leaning: `Ident.new name span`,
  which fails on a keyword, on a name with `-` (`#minus_token`) and on a
  symbol name other than the operators
  ([the token tree, c](#the-token-tree)); `name`, `span` and `with_span`.
  `Keyword` and `Punct` are built only from `Kw` and `Op`, and have `kw` or
  `op`, and `span`.
- [ ] **d. Literal.** Leaning: `int value suffix`, `float decimal suffix`,
  `string`, `char`, `bool`, `fancy parts`; a reader for each field;
  `suffix` and `with_suffix`. Strings are escaped when printed (`#escapes`).
  Whether a value fits its type is left to the compiler
  (`#literal_fits_type`), since the type may come from where the literal is
  used.
- [ ] **e. Span and diagnostics.** Leaning: `call_site`, `def_site`,
  `join`, `resolved_at` and `located_at` (as in Rust), plus `error msg` and
  `warning lint msg`. A warning names a lint of `#lint_commands`, so a
  `;! allow` above the call can silence it.
- [ ] **f. Printing.** Leaning: `to_text` lays a stream out by `#layout`,
  the way canonical text is laid out from its tokens (`#canonical_layout`).
  `to_text` followed by `parse` gives the same stream, apart from spans
  ([constraints, 2](#constraints)).

### Beyond tokens

- [ ] **a. Types for macros.** Should a macro ever be able to ask for a
  type? Leaning: no. It would mean expanding after type checking, and
  `#generated_forms_bracket` rests on macros not knowing types.
- [ ] **b. Derives as macros (`#open_macros`).** Can a program write a
  derive (`#open_automatic_impls`) as a macro? Tokens alone do not settle
  it, but [the token tree, e](#the-token-tree) is what would let a derive
  read the item's docs.
- [ ] **c. Working names.** `TokenTree`, `TokenStream`, `Group`, `Ident`,
  `Keyword`, `Punct`, `Op`, `Kw`, `Attached`, `Lit`, `Span` and
  `Bracket.Unset` are working names, settled with the rest of
  `#open_macros`.

## Constraints

The token model is still open ([open questions](#open-questions)).
Whatever it becomes, it must be:

1. **Lexically closed**, or macros could add symbol tokens
   ([why](#macros-add-no-symbol-tokens)).
   - No value of the token types can stand for a token the lexer would
     not produce.
2. **Round-trippable**, or expanded code shown to a user does not mean
   what ran.
   - Printing a stream and lexing the text gives the same tokens. The
     printer needs the spacing rules of `#required_whitespace`, and the
     space between `-` and a number ([literals, e](#literals)).
3. **Faithful to written brackets**, or `#generated_forms_bracket`'s check
   on code passed in is lost.
   - A group from the input keeps `Round` or `Curly` through the macro.
4. **Exact in its literals**, or a literal can mean another number.
   - No literal is rounded or narrowed before its type is known
     (`#literal_fits_type`).
5. **Located**, or errors in expanded code point nowhere.
   - Every token has a span that leads back to source text, through each
     expansion.

The parts still open are in [open questions](#open-questions).

## Notes

- 2026-12-02, starting point: considered Rust's `proc_macro` as it is,
  and a version adapted to tsc. Leaning to adapt it: the fixed token set
  removes the need for `Spacing`, keywords stay a separate class as in
  `#token_classes`, and literals are parsed values because of
  `#literal_fits_type`.
- 2026-12-02, operators: the first draft put the operators in `Op`.
  `#token_classes` and `#function_values_are_values` make them identifiers,
  so `Op` holds only the ten punctuation tokens of `#punctuation`
  ([the token tree, c](#the-token-tree)).
- 2026-12-04, from the spec: when repo-spec-ids spread the open questions
  over the spec files, `#open_macros` moved here. Its two open questions
  were already here ([brackets in macro code, c](#brackets-in-macro-code)
  and [beyond tokens, b](#beyond-tokens)), so they left the spec. Its
  settled rules were already Decisions. `#open_macros` stays in
  `spec/programs.tscd` as a pointer to this todo, since the spec cites it.
