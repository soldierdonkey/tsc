# Typed Symbolic Code (.tsc, .tscd)

Syntax highlighting, folding, whitespace checks and checked rule ids for the draft TSC language, following the spec in `spec/*.tscd`. Programs are `.tsc` files (language `tsc`); spec documents are `.tscd` files (language `tscd`). Both get every feature below, except grammar notation and the skipped spec examples, which are part of spec documents only.

- Edit `build-grammar.js` (keywords, special forms, built-ins, primitive and built-in types, grammar categories and lint levels are lists at the top), then run `node build-grammar.js` and reload the VS Code window. It writes `syntaxes/tsc.tmLanguage.json` (`source.tsc`) and `syntaxes/tscd.tmLanguage.json` (`source.tscd`) from one grammar; both use the same scope names.
- `;;;;` (section), `;;;` (entry) and `;;` (sub-entry) header comments fold. A header with N semicolons runs until the next header with N or more, so sections contain their entries. `;;:` and `;;!` are ordinary comments, not headers. Multi-line `()`, `[]` and `{}` forms also fold.
- Enter on a comment line continues the comment with the same kind on the new line, at the same indentation: `;`, `;;`, `;;;`, `;;;;`, `;:`, `;::`, `;!`, `;!!`, `;;:` and `;;!`. After a rule bullet (`; - `, `;   - `) or its continuation lines, the new line lines up with the bullet's text; after a doc example's code (`;:   `), it stays in the example. Trailing comments after code are not continued. The rules are the `onEnterRules` of `language-configuration.json`.

Whitespace (spec `#tokens` and `#layout`):

- Spacing that breaks the layout rules is a warning; whitespace around `.` or after `^` is an error (`#pin_token`, `#joiner_spacing`). Each message names the rule it comes from.
- Every warning has a quick fix (lightbulb, or Cmd+.), plus **Fix all whitespace in this file**. **Format Document** and the **TSC: Fix All Whitespace** command (Command Palette) apply the same fixes.
- To fix on save, add `"editor.codeActionsOnSave": { "source.fixAll.tsc": "explicit" }` under `"[tsc]"` in `settings.json`, or turn on `editor.formatOnSave`.
- Turn the checks off with `"tsc.whitespace.enable": false`.
- The code of each doc `example:` (spec `#doc_examples`) is checked as code of its own, indented from the column it starts in (two spaces past the `example:` entry's text, `#doc_columns`).
- In a spec document, examples whose comment states a warning or error with a rule tag (`; warning: ...  [#maximal_munch]`), grammar notation (`<Value T>`), and the worked breakdowns of `#worked_breakdowns` are not checked. A program has none of them, so every line of a `.tsc` file is checked.
- The checks live in `whitespace.js`, which has no VS Code dependency. Run the tests with `node test/whitespace.test.js`.

Lints (spec `#lints`):

- `long_identifier`: an identifier longer than 30 characters is a warning (`#long_identifier`). Each part of a qualified name or module path counts on its own. The diagnostic's code is the lint's name.
- Lint commands are honored for these lints: `;!! allow long_identifier` for the whole file, and `;! allow long_identifier` directly above an item (among its doc's `;:` lines) for that item. `deny` makes the warning an error. A doc example is checked as a program of its own, with only its own commands.
- In a spec document, examples whose comment states a warning or error with a rule tag are not checked, as for whitespace.
- Turn the lints off with `"tsc.lints.enable": false`. They have no quick fix.
- The lints live in `lints.js`. Run the tests with `node test/lints.test.js`.

Named ids:

- A header defines an id with a trailing `#<name>` (`;;; option and result #option_result`), and a rule bullet with one first on its line (`; - #outcome_category The first word ...`). Any other `#<name>` in a comment cites one: `(#option_result)` in prose, `[#outcome_category]` as an example's rule tag. In markdown, a code span holding only the id cites it. Names are snake_case.
- A citation of an id that is defined nowhere, and every definition of an id defined more than once, is an error. All `.tsc`, `.tscd` and `.md` files of the workspace are checked, open or not.
- On a `#<name>`: **Go to Definition**, **Find All References**, **Rename Symbol** (across every file, markdown included), and a hover with the rule or the start of the entry. **Go to Symbol in Workspace** (Cmd+T) lists every id; type `#` and part of the name.
- From the command line, `node check-refs.js [repo root]` runs the same check and exits 1 on any issue.
- To rename ids outside VS Code, `node rename-ids.js old new` renames one, and `node rename-ids.js --map renames.txt` renames many at once (one `old new` per line; `//` starts a comment line). Swaps and chains work. `--dry-run` lists the changes without writing. Nothing is written if an old id is unknown or a new name is taken or not snake_case.
- The parsing lives in `refs.js`, which has no VS Code dependency. Run the tests with `node test/refs.test.js`.

Defines, trait methods and built-ins (spec `#define`, `#traits`, `#builtins`, `#doc_comments`):

- Hovering a name, in code or in a doc (`;:` lines: code spans and example code), shows what it names:
  - a define, as written (`(define head_or = {fn [forall T] |xs : [List T] fallback : T -> T| …})` for a function), then its doc: the summary, the `type`, `param`, `default`, `returns:`, `errors:` and `panics:` entries, and the examples;
  - a trait method, such as `min`, `+` or one of your own traits' methods: the trait's header and the method's entry (`min = {fn |a : T b : T -> T| …}`, `+ : [T T -> T]`), the method's doc, and the trait's summary;
  - a built-in that is not a trait method (`print`, `list`, `fill`, `not`, ...): its notation lines from the spec, such as `(fill [N] <Value T>) -> [Array T N]`, and the spec's rules that start with its name, with a link to the spec entry.
- Operators (`+`, `<=`, `==`, ...) count as names when they stand alone, as the head of a call or as an argument.
- In a call, **signature help** shows the signature with the argument under the cursor highlighted, and that parameter's `param` and `default` entries. Positional arguments take the parameters before `@` in order, a binding `name = value` takes its own, and type arguments (`[i32]`) right after the name are skipped. A built-in gets one signature per notation line, and a variadic last piece (`<Value T>...`) takes every argument from there on. It opens on a space or `(` in a call, and with Cmd+Shift+Space.
- A bare name is looked up in its own file, first among its defines (in a spec document, the define around the cursor or the closest one above it), then among its traits' methods; then among the prelude's methods (`std/prelude.tsc`, `#prelude`); then among the built-ins of `spec/builtins.tscd` and `spec/canonical-text.tscd`. `prefix::name` is looked up in the module the file's `mod` form binds to `prefix` (`#mod`), in the `.tsc` file of that path nearest the current file; `std::prelude::name` in the prelude.
- The prelude and the spec are read from the repo the extension folder sits in, so hovers work in any workspace. When they are open in the editor, their unsaved text is used.
- A define or method whose value is not a fn literal gets its parameters from its function type (`(define sum_u32 : [u32 u32 -> u32] = + [u32])`, `fold : [[forall U] C U [U T -> U] -> U]`), or else from its doc's `param 1:`, `param 2:` entries, with unknown types.
- The parsing lives in `defines.js`, which has no VS Code dependency. Run the tests with `node test/defines.test.js`.

What gets its own scope:

- code: keywords, special forms (`print`, `panic`, `assert`, `assert_eq`, `debug`, `canonical_of`), built-ins and operators, types and type parameters (including `Box`), `[forall ... with [Bound] ...]`, signatures and field lists, struct/enum names and variants, traits (`(trait [Name T] with [Bound] ...)`, and `given L R` with its input names as type parameters), impls, trait names in bounds and impl headers, method entries (`area : [T -> f64]`, `area = {fn ...}`), `= _` in method types, module paths, `=`, `=>`, `->`, `@` (in a pattern, and as the separator in a bar list), `^` pins, `..`, `_`, field bindings (`name = value`), char/string/fancy-string literals and number suffixes
- grammar notation, in spec documents only: `<Category T>`, `X...`, `X?`
- doc comments (spec `#doc_comments`): `;:` item docs and `;::` module docs; the entries `type T:`, `law:`, `param x:`, `default x:`, `field x:` (also `field x y:`), `variant V:`, `returns:`, `errors:`, `panics:` and `example main:`, `example:`, `example main compile:`, `example compile:`, and the names each entry documents; and `` `code spans` ``. The code of an example (the `;:` lines after an example entry with three or more spaces, plus blank `;:` lines) is highlighted as ordinary code, and a form may span several of those lines
- lint commands (spec `#lint_commands`): `;!` and `;!!` with their level (`allow`, `warn`, `deny`), lint name and an optional bound argument
- comments: header titles, the `#<name>` a header or rule bullet defines (`entity.name.section.id.tsc`), rule bullets (nested ones too), `[#<name>]` rule tags, other `#<name>` references (`markup.underline.link.reference.id.tsc`), `(todo)`, `why:` / `why?:`, `hypothetical:`, the outcomes `returns`, `type:`, `prints:` (and its `;  : line` continuations), `warning:`, `error:`, `panics:`, and the category after an outcome (`error: type_mismatch, ...`)

Bound trait names (`[Shape T]` after `with` or in an impl header) are `entity.name.type.bound.trait.tsc`, and the name in a definition's type header (`(struct [Pair A B] ...)`, `(enum [...] ...)`, `(type [...] = ...)`) is `entity.name.type.header.<struct|enum|type>.tsc`. The generic name at the head of an applied type (`List` in `[List T]`, `Pair` in `[Pair i32 string]`, but not `[i32]` or `[T -> f64]`) is `entity.name.type.applied.tsc`. The repo's `.vscode/settings.json` colours bounds in a darker green and headers and applied types in a slightly different green, with the selectors `entity.name.type.bound`, `entity.name.type.header` and `entity.name.type.applied`.

Optional: to style headers and annotations, add this to your user `settings.json`:

```json
"editor.tokenColorCustomizations": {
  "textMateRules": [
    { "scope": "comment.line.header.level-4.tsc", "settings": { "fontStyle": "bold underline" } },
    { "scope": "comment.line.header.level-3.tsc", "settings": { "fontStyle": "bold" } },
    { "scope": "comment.line.header.level-2.tsc", "settings": { "fontStyle": "italic" } },
    { "scope": "keyword.other.reason.unconfirmed.tsc", "settings": { "fontStyle": "italic" } },
    { "scope": "constant.other.rule-tag.tsc", "settings": { "foreground": "#808080" } }
  ]
}
```
