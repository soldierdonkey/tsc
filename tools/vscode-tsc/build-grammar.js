// Generates syntaxes/tsc.tmLanguage.json (source.tsc, programs) and
// syntaxes/tscd.tmLanguage.json (source.tscd, spec documents) from one
// grammar. Run: node build-grammar.js
//
// Follows typed_symbolic_code.tsc (the working-draft spec). Section numbers in
// the comments below point into it.
//
// Delimiters (#delimiters):
//   ( ... )   a value that is not a function   -> the head is the callee
//   { ... }   a value that is a function
//   [ ... ]   a type, type header, forall list or type argument
//   | ... |   a signature or a field list
// Grammar notation (#grammar_notation): <Category T>, X..., X?, and -> T after a form.
const fs = require("fs");
const path = require("path");

const esc = (s) => s.replace(/[.*+?^${}()|[\]\\\/]/g, "\\$&");
const alt = (words) => [...words].sort((a, b) => b.length - a.length).map(esc).join("|");

// ---- word lists (keep in sync with the spec) -----------------------------

// #keywords
const KEYWORDS = [
  "do", "fn", "forall", "with", "given", "define", "let", "if", "when", "unless",
  "struct", "enum", "type", "trait", "impl", "match", "next", "loop", "recur", "for",
  "mod", "export",
];
// #builtin_special_forms: called like functions, but never values
const SPECIAL_FORMS = ["print", "panic", "assert", "assert_eq", "debug", "canonical_of"];
// #builtins, #canonical_text: built-in functions with names
const BUILTINS = [
  "pow", "powf", "abs", "neg", "zero", "one", "min", "max", "clamp",
  "not", "and", "or", "xor",
  "bit_not", "bit_and", "bit_or", "bit_xor", "shl", "shr",
  "as", "try_as", "wrap", "parse", "to_string", "bineq", "canonical",
  "list", "get", "box", "unbox",
  "array", "fill", "build", "to_list", "to_array", "head", "rest", "append",
  "take", "drop", "split", "at", "set", "set_at", "map", "fold", "zip",
];
// #arithmetic, #comparison: built-in operators
const OPERATORS = ["==", "<=", ">=", "+", "-", "*", "/", "%", "<", ">"];
// #primitive_types
const PRIMITIVES = [
  "u8", "u16", "u32", "u64", "u128", "u256", "ubig", "usize",
  "i8", "i16", "i32", "i64", "i128", "i256", "ibig", "isize",
  "f32", "f64", "f128", "f256",
  "bool", "char", "string"];
// #unit_and_never, #list, #array, #map, #option_and_result, #box, #pair, #parse_error
const BUILTIN_TYPES = ["Unit", "Never", "List", "Array", "Map", "Option", "Result", "Box", "Pair", "ParseError"];
// #bool_and_unit_literals
const BOOLEANS = ["true", "false"];
// #syntactic_categories: categories used in general forms; anything else after <Category is a type
const CATEGORIES = [
  "Special", "Declaration", "Callee", "Application", "Expression", "Value",
  "Type Argument", "Type Header", "Type", "Annotated", "Parameter", "Fields",
  "Signature", "Definition", "Binding", "Forall", "Pattern",
  "Field Pattern", "Box Pattern", "Pin", "Guard", "Arm", "Identifier",
  "Literal", "Path", "Suffix", "Name", "Bound", "Trait Header", "Method Type",
  "Trait Entry", "Impl Entry", "Level", "Lint", "Argument",
];
// #lint_command_form: lint command levels
const LINT_LEVELS = ["allow", "warn", "deny"];

// ---- token building blocks ------------------------------------------------

const ID = "[A-Za-z_][A-Za-z0-9_]*";
// A whole word: not part of a longer identifier, qualified name or path.
const B = "(?<![A-Za-z0-9_.:])";
const E = "(?![A-Za-z0-9_:]|\\.[A-Za-z0-9_])";
const word = (words) => `${B}(?:${alt(words)})${E}`;
// An operator stands alone: followed by whitespace, a delimiter or line end.
const OP = `(?:${alt(OPERATORS)})(?=[\\s()\\[\\]{}|;]|$)`;
// A possibly qualified name: circle::Shape.Round, Employee.dept, numbers.0
const QNAME = `(?:[a-z_][A-Za-z0-9_]*::)*${ID}(?:\\.(?:${ID}|\\d+))*`;
// A single type token after : or ->, such as u32 or circle::Circle
const TYPE_ATOM = `(?:[a-z_][A-Za-z0-9_]*::)*${ID}`;
// #number_literals: digits with single _ separators (#digit_separator); a float is decimal with a
// . or an exponent (#float_literal, #exponent) and takes only a float suffix; an integer is
// decimal or radix (#radix_integer) and takes any suffix (#type_suffix, #suffix_kinds).
// A - ends any identifier before it (#minus_token), so x-1 is x and -1.
const DIGITS = (d) => `${d}(?:_?${d})*`;
const DEC = DIGITS("\\d");
const INT_SUFFIX = "_[ui](?:8|16|32|64|128|256|big|size)";
const FLOAT_SUFFIX = "_f(?:32|64|128|256)";
const FLOAT_LIT = `${DEC}(?:\\.${DEC}(?:e[+-]?${DEC})?|e[+-]?${DEC})(?:${FLOAT_SUFFIX})?`;
const INT_LIT =
  `(?:0x${DIGITS("[0-9A-Fa-f]")}|0o${DIGITS("[0-7]")}|0b${DIGITS("[01]")}|${DEC})` +
  `(?:${INT_SUFFIX}|${FLOAT_SUFFIX})?`;
const NUMBER = `(?:(?<![A-Za-z0-9_.])|(?=-))-?(?:${FLOAT_LIT}|${INT_LIT})(?![A-Za-z0-9_.])`;
// A named id (repo-spec-ids): #name, name in snake_case.
const NAME_ID = "#[a-z][a-z0-9_]*";
const ID_B = "(?<![A-Za-z0-9_#&])";
const ID_E = "(?![A-Za-z0-9_#])";
// #escapes: the escapes a string or char literal may hold
const ESCAPE = "\\\\(?:[nrt0\\\\`$\"']|x[0-7][0-9A-Fa-f]|u\\{[0-9A-Fa-f]{1,6}\\})";

// `= {...}`, `= \`...\`` or `: [... -> ...]` after a defined name means the
// name is bound to a function (#parens_vs_braces, #function_type_syntax). Group 4 is the recursive bracket.
const FN_FOLLOWS =
  `(?=\\s*(?:=\\s*[{\`]|:\\s*\\[(?:[^\\[\\]-]|-(?!>)|(\\[(?:[^\\[\\]]|\\g<4>)*\\]))*->))`;

const typeName = (name) => ({ name, patterns: [{ include: "#type-name" }] });

const grammar = {
  $schema: "https://raw.githubusercontent.com/martinring/tmlanguage/master/tmlanguage.json",
  name: "Typed Symbolic Code",
  scopeName: "source.tsc",
  patterns: [{ include: "#value" }],
  repository: {
    // ---- comments (#headers, #example_annotations, #reasons, #comments) ------------------------------------
    comment: {
      patterns: [
        // ;;;; section, ;;; entry, ;; sub-entry (#header_levels): "N title (todo)",
        // or "title #id (todo)"
        ...[[";;;;+", 4], [";;;", 3], [";;", 2]].map(([semis, level]) => ({
          match: `^\\s*(${semis})(?![;:!])\\s*(\\d+(?:\\.\\d+)*)?\\s*(.*?)\\s*(${ID_B}${NAME_ID})?\\s*(\\((?:old )?todo\\))?\\s*$`,
          name: `comment.line.header.level-${level}.tsc`,
          captures: {
            1: { name: "punctuation.definition.comment.tsc" },
            2: { name: "markup.heading.number.tsc constant.numeric.section.tsc" },
            3: { name: "markup.heading.tsc", patterns: [{ include: "#id-reference" }] },
            4: { name: "entity.name.section.id.tsc" },
            5: { name: "keyword.other.todo.tsc" },
          },
        })),
        {
          // ;! and ;!! lint commands (#lint_command_syntax, #lint_command_form): level, lint, argument
          begin: "(;)(!!?)(?!!)",
          end: "$",
          beginCaptures: {
            1: { name: "punctuation.definition.comment.tsc" },
            2: { name: "punctuation.definition.lint-command.tsc" },
          },
          name: "meta.preprocessor.lint-command.tsc",
          patterns: [
            {
              match: `\\G\\s*(${alt(LINT_LEVELS)})\\b(?:\\s+([a-z_][a-z0-9_]*))?`,
              captures: {
                1: { name: "keyword.other.lint-level.tsc" },
                2: { name: "constant.other.lint.tsc" },
              },
            },
            { include: "#category" },
            { match: "(?<=>)\\?", name: "keyword.operator.optional.notation.tsc" },
            { include: "#bound" },
            { include: "#comment" },
          ],
        },
        {
          // example main:, example:, example main compile:, example compile:
          // and the code below them (#doc_examples): each following ;: line with at
          // least three spaces is ordinary code, so a form may span several
          // lines (#doc_columns), and a blank ;: line does not end the example
          begin: "(;)(::?)\\s*(example(?:\\s+main)?(?:\\s+compile)?)(:)\\s*$",
          while: "^\\s*(;)(::?)(?=\\s{3,}\\S|\\s*$)",
          beginCaptures: {
            0: { name: "comment.line.documentation.tsc" },
            1: { name: "punctuation.definition.comment.tsc" },
            2: { name: "punctuation.definition.comment.doc.tsc" },
            3: { name: "keyword.other.doc.entry.tsc" },
            4: { name: "punctuation.separator.doc.tsc" },
          },
          whileCaptures: {
            0: { name: "comment.line.documentation.tsc" },
            1: { name: "punctuation.definition.comment.tsc" },
            2: { name: "punctuation.definition.comment.doc.tsc" },
          },
          name: "meta.embedded.example.tsc",
          patterns: [{ include: "#value" }],
        },
        {
          // ;: doc comment and ;:: module doc (#doc_comment_syntax, #module_docs); ;;: is an
          // ordinary comment
          begin: "(;)(::?)",
          end: "$",
          beginCaptures: {
            1: { name: "punctuation.definition.comment.tsc" },
            2: { name: "punctuation.definition.comment.doc.tsc" },
          },
          name: "comment.line.documentation.tsc",
          patterns: [
            { include: "#doc-entries" },
            // `name` or `code`: a code span (#code_spans)
            { match: "`[^`]*`", name: "markup.inline.raw.tsc" },
            { include: "#comment-annotations" },
          ],
        },
        {
          begin: ";+",
          end: "$",
          beginCaptures: { 0: { name: "punctuation.definition.comment.tsc" } },
          name: "comment.line.semicolon.tsc",
          patterns: [
            // numbered rule: "; 3. ..." and sub-items "a. ..."
            { match: "\\G\\s*(\\d+\\.|[a-z]\\.)(?=\\s)", captures: { 1: { name: "markup.list.numbered.tsc constant.numeric.rule.tsc" } } },
            // rule bullet, with the id it defines: "; - #id ..." or "; - ..."
            {
              match: `\\G\\s*(-)(?:\\s+(${NAME_ID})${ID_E})?(?=\\s|$)`,
              captures: {
                1: { name: "markup.list.unnumbered.tsc punctuation.definition.list.tsc" },
                2: { name: "entity.name.section.id.tsc" },
              },
            },
            // ;       : 2, a further line of prints: (#prints_check)
            { match: "\\G\\s+(:)(?=\\s|$)", captures: { 1: { name: "keyword.other.outcome.tsc" } } },
            { include: "#comment-annotations" },
          ],
        },
      ],
    },
    // #doc_entries: doc entries
    "doc-entries": {
      patterns: [
        // type T:, param x:, param 1:, default x:, default 2:, field V.x:,
        // field x y:, variant V:
        {
          match: `\\G\\s*(type|param|default|field|variant)\\s+((?:${ID}(?:\\.${ID})?|\\d+)(?:\\s+(?:${ID}(?:\\.${ID})?|\\d+))*)\\s*(:)`,
          captures: {
            1: { name: "keyword.other.doc.entry.tsc" },
            2: { name: "variable.parameter.doc.tsc" },
            3: { name: "punctuation.separator.doc.tsc" },
          },
        },
        // returns:, errors:, panics:, law:, a field's own default:, and the
        // example entries when no code follows
        {
          match: "\\G\\s*(returns|errors|panics|law|default|example(?:\\s+main)?(?:\\s+compile)?)(:)",
          captures: {
            1: { name: "keyword.other.doc.entry.tsc" },
            2: { name: "punctuation.separator.doc.tsc" },
          },
        },
      ],
    },
    "comment-annotations": {
      patterns: [
        // #reasons: reasons
        { match: "\\G\\s*(why\\?:)", captures: { 1: { name: "keyword.other.reason.unconfirmed.tsc" } } },
        { match: "\\G\\s*(why:)", captures: { 1: { name: "keyword.other.reason.tsc" } } },
        { match: "\\G\\s*(hypothetical:)", captures: { 1: { name: "keyword.other.hypothetical.tsc" } } },
        // #example_outcomes: outcomes
        // #outcome_category: the category after error:, warning: or panics:, such as
        // error: type_mismatch, ... or panics: explicit, ...
        {
          match: "(?<=error:|warning:|panics:)\\s+([a-z][a-z0-9_]*)(?=,|\\s*(?:;|$))",
          captures: { 1: { name: "support.constant.outcome.category.tsc" } },
        },
        { match: "\\berror:", name: "invalid.illegal.outcome.error.tsc" },
        { match: "\\bpanics:", name: "invalid.illegal.outcome.panic.tsc" },
        { match: "\\bwarning:", name: "invalid.deprecated.outcome.warning.tsc" },
        { match: "\\b(?:prints|type):", name: "keyword.other.outcome.tsc" },
        { match: "\\G\\s*(returns)\\b", captures: { 1: { name: "keyword.other.outcome.tsc" } } },
        { match: "(?<=;\\s)returns\\b", name: "keyword.other.outcome.tsc" },
        // #rule_tags: [5.5.3] or [4.1.5, 4.1.3], [#id] or [#a, #b]
        { match: "\\[\\d+(?:\\.\\d+)+(?:,\\s*\\d+(?:\\.\\d+)+)*\\]", name: "constant.other.rule-tag.tsc" },
        { match: `\\[${NAME_ID}(?:,\\s*${NAME_ID})*\\]`, name: "constant.other.rule-tag.tsc" },
        // #references: (2.4.2) or (7.5.4, 8.6)
        { match: "\\(\\d+(?:\\.\\d+)*(?:,\\s*\\d+(?:\\.\\d+)*)*\\)", name: "markup.underline.link.reference.tsc" },
        { match: "\\((?:old )?todo\\)", name: "keyword.other.todo.tsc" },
        { include: "#id-reference" },
      ],
    },
    // #id anywhere in a comment, as in (#option_result)
    "id-reference": {
      match: `${ID_B}${NAME_ID}${ID_E}`,
      name: "markup.underline.link.reference.id.tsc",
    },

    // ---- literals (#literals) ---------------------------------------------------
    literal: {
      patterns: [
        { include: "#string" },
        { include: "#fancy-string" },
        { include: "#char" },
        { match: "\\(\\s*\\)", name: "constant.language.unit.tsc" },
        { match: NUMBER, name: "constant.numeric.tsc" },
        // a malformed number such as 2.5_u8 or 42u8
        { match: "(?:(?<![A-Za-z0-9_.])|(?=-))-?\\d[A-Za-z0-9_.]*", name: "invalid.illegal.numeric.tsc" },
        { match: word(BOOLEANS), name: "constant.language.boolean.tsc" },
      ],
    },
    escape: {
      patterns: [
        { match: ESCAPE, name: "constant.character.escape.tsc" },
        // #unknown_escape: any other escape is an error
        { match: "\\\\.", name: "invalid.illegal.escape.tsc" },
      ],
    },
    string: {
      begin: '"',
      end: '"',
      beginCaptures: { 0: { name: "punctuation.definition.string.begin.tsc" } },
      endCaptures: { 0: { name: "punctuation.definition.string.end.tsc" } },
      name: "string.quoted.double.tsc",
      patterns: [{ include: "#escape" }],
    },
    "fancy-string": {
      // #fancy_string_syntax, #fancy_strings: a function value; each ${name} is a string parameter
      begin: "`",
      end: "`",
      beginCaptures: { 0: { name: "punctuation.definition.string.begin.tsc" } },
      endCaptures: { 0: { name: "punctuation.definition.string.end.tsc" } },
      name: "string.template.tsc",
      patterns: [
        { include: "#escape" },
        {
          match: `(\\$\\{)\\s*(${ID})\\s*(\\})`,
          name: "meta.template.expression.tsc",
          captures: {
            1: { name: "punctuation.definition.template-expression.begin.tsc" },
            2: { name: "variable.parameter.tsc" },
            3: { name: "punctuation.definition.template-expression.end.tsc" },
          },
        },
      ],
    },
    char: {
      patterns: [
        {
          // #char_literals: a single character
          match: `(')(?:[^'\\\\]|(${ESCAPE}))(')`,
          name: "string.quoted.single.char.tsc",
          captures: {
            1: { name: "punctuation.definition.string.begin.tsc" },
            2: { name: "constant.character.escape.tsc" },
            3: { name: "punctuation.definition.string.end.tsc" },
          },
        },
        // #single_quotes: ' never delimits a string
        { match: "'[^'\\n]*'", name: "invalid.illegal.char.tsc" },
      ],
    },

    // ---- value context -------------------------------------------------
    value: {
      patterns: [
        { include: "#comment" },
        { include: "#literal" },
        { include: "#define" },
        { include: "#type-decl" },
        { include: "#trait-decl" },
        { include: "#impl" },
        { include: "#mod" },
        { include: "#fn" },
        { include: "#paren" },
        { include: "#brace" },
        { include: "#forall" },
        { include: "#type-application" },
        { include: "#type-bracket" },
        { include: "#category" },
        { include: "#signature" },
        { include: "#punctuation" },
        { include: "#annotation" },
        { include: "#binding-name" },
        { include: "#name" },
        { match: "[)\\]}]", name: "invalid.illegal.stray-bracket.tsc" },
      ],
    },

    // (define name = ...) and (let name : T = ...) (#define, #let)
    define: {
      patterns: [
        {
          begin: `(\\()\\s*(define|let)\\s+(${ID})${FN_FOLLOWS}`,
          beginCaptures: {
            1: { name: "punctuation.section.parens.begin.tsc" },
            2: { name: "keyword.control.tsc" },
            3: { name: "entity.name.function.tsc" },
          },
          end: "\\)",
          endCaptures: { 0: { name: "punctuation.section.parens.end.tsc" } },
          name: "meta.definition.function.tsc",
          patterns: [{ include: "#value" }],
        },
        {
          begin: `(\\()\\s*(define|let)\\s+(?:([A-Z][A-Z0-9_]*)|(${ID}))${E}`,
          beginCaptures: {
            1: { name: "punctuation.section.parens.begin.tsc" },
            2: { name: "keyword.control.tsc" },
            3: { name: "variable.other.constant.tsc" },
            4: { name: "variable.other.definition.tsc" },
          },
          end: "\\)",
          endCaptures: { 0: { name: "punctuation.section.parens.end.tsc" } },
          name: "meta.definition.variable.tsc",
          patterns: [{ include: "#value" }],
        },
      ],
    },

    // (struct Name |...|), (struct [Pair A B] |...|), (enum Name Variant |...| ...),
    // (type Name = T), (type [Name T] = T) (#struct, #enum, #type_aliases, #generic_types)
    "type-decl": {
      patterns: ["struct", "enum", "type"].map((kw) => ({
        begin: `(\\()\\s*(${kw})${E}\\s*(?:(\\[)\\s*(${ID})((?:\\s+${ID})*)\\s*(\\])|(${ID}))?`,
        beginCaptures: {
          1: { name: "punctuation.section.parens.begin.tsc" },
          2: { name: "keyword.control.tsc" },
          3: { name: "punctuation.definition.type.begin.tsc" },
          // the name in a type header (#generic_types)
          4: { name: `entity.name.type.header.${kw}.tsc` },
          5: { patterns: [{ match: ID, name: "entity.name.type.parameter.tsc" }] },
          6: { name: "punctuation.definition.type.end.tsc" },
          7: { name: `entity.name.type.${kw}.tsc` },
        },
        end: "\\)",
        endCaptures: { 0: { name: "punctuation.section.parens.end.tsc" } },
        name: `meta.definition.${kw}.tsc`,
        patterns:
          kw === "enum"
            ? [
                { include: "#comment" },
                { include: "#signature" },
                { include: "#category" },
                // each bare name outside | | defines a variant
                { match: `${B}[A-Z][A-Za-z0-9_]*${E}`, name: "variable.other.enummember.tsc" },
                { include: "#value" },
              ]
            : [{ include: "#value" }],
      })),
    },

    // (trait [Name T U] given T with [Bound]... entries...) (#trait_declarations, #supertraits)
    "trait-decl": {
      begin: `(\\()\\s*(trait)${E}\\s*(?:(\\[)\\s*(${ID})((?:\\s+${ID})*)\\s*(\\])|(${ID}))?`,
      beginCaptures: {
        1: { name: "punctuation.section.parens.begin.tsc" },
        2: { name: "keyword.control.tsc" },
        3: { name: "punctuation.definition.type.begin.tsc" },
        4: { name: "entity.name.type.trait.tsc" },
        5: { patterns: [{ match: ID, name: "entity.name.type.parameter.tsc" }] },
        6: { name: "punctuation.definition.type.end.tsc" },
        7: { name: "entity.name.type.trait.tsc" },
      },
      end: "\\)",
      endCaptures: { 0: { name: "punctuation.section.parens.end.tsc" } },
      name: "meta.definition.trait.tsc",
      patterns: [
        { include: "#comment" },
        { include: "#given-clause" },
        { include: "#with-clause" },
        { include: "#method-entry" },
        { include: "#value" },
      ],
    },

    // (impl [forall T with [Bound]]? [Trait Types...] entries...) (#impls)
    impl: {
      begin: `(\\()\\s*(impl)${E}`,
      beginCaptures: {
        1: { name: "punctuation.section.parens.begin.tsc" },
        2: { name: "keyword.control.tsc" },
      },
      end: "\\)",
      endCaptures: { 0: { name: "punctuation.section.parens.end.tsc" } },
      name: "meta.definition.impl.tsc",
      patterns: [
        { include: "#comment" },
        { include: "#forall" },
        { include: "#bound" },
        { include: "#method-entry" },
        { include: "#value" },
      ],
    },

    // area : [T -> f64] or area = {fn ...}: a trait or impl entry (#types_parameters_fields)
    "method-entry": {
      match: `(?<![^\\s(])(${ID}|${alt(OPERATORS)})\\s*(?:(:)(?!:)|(?==(?![=>])))`,
      captures: {
        1: { name: "entity.name.function.method.tsc" },
        2: { name: "punctuation.separator.type.tsc" },
      },
    },

    // given L R: a trait's inputs (#trait_inputs); ends at with, or at the first
    // entry, whose name is followed by : or = (#given_list)
    "given-clause": {
      begin: `${B}(given)${E}`,
      beginCaptures: { 1: { name: "keyword.control.tsc" } },
      end: `(?=${B}with${E}|[^\\s;A-Za-z_]|${ID}\\s*(?::(?!:)|=(?![=>])))`,
      patterns: [
        { include: "#comment" },
        { match: ID, name: "entity.name.type.parameter.tsc" },
      ],
    },

    // with [Bound] [Bound]...: the bounds of a forall list, or a trait's
    // supertraits (#bounds, #supertraits); ends at the first thing that is not a bound
    "with-clause": {
      begin: `${B}(with)${E}`,
      beginCaptures: { 1: { name: "keyword.control.tsc" } },
      end: "(?=[^\\s\\[;])",
      patterns: [{ include: "#comment" }, { include: "#bound" }],
    },

    // [Trait Type...]: a trait applied to types (#bound_syntax)
    bound: {
      begin: `(\\[)\\s*((?:[a-z_][A-Za-z0-9_]*::)*)(${ID})(?=[\\s\\]])`,
      beginCaptures: {
        1: { name: "punctuation.definition.type.begin.tsc" },
        2: {
          patterns: [
            { match: "[a-z_][A-Za-z0-9_]*", name: "entity.name.namespace.tsc" },
            { match: "::", name: "punctuation.separator.namespace.tsc" },
          ],
        },
        3: { name: "entity.name.type.bound.trait.tsc" },
      },
      end: "\\]",
      endCaptures: { 0: { name: "punctuation.definition.type.end.tsc" } },
      name: "meta.type.bound.tsc",
      patterns: [{ include: "#type" }],
    },

    // (mod a::b::c), (mod b::c = a::b::c) (#mod)
    mod: {
      begin: `(\\()\\s*(mod)${E}`,
      beginCaptures: {
        1: { name: "punctuation.section.parens.begin.tsc" },
        2: { name: "keyword.control.tsc" },
      },
      end: "\\)",
      endCaptures: { 0: { name: "punctuation.section.parens.end.tsc" } },
      name: "meta.import.tsc",
      patterns: [
        { include: "#comment" },
        { include: "#category" },
        { match: "::", name: "punctuation.separator.namespace.tsc" },
        { match: "=", name: "keyword.operator.assignment.tsc" },
        { match: ID, name: "entity.name.namespace.tsc" },
      ],
    },

    // {fn name? [forall T]? |...| body} (#fn, #generic_functions)
    fn: {
      begin: `(\\{)\\s*(fn)${E}(?:\\s+(${ID})(?=\\s*[\\[|<]))?`,
      beginCaptures: {
        1: { name: "punctuation.section.braces.begin.tsc storage.type.function.brace.begin.tsc" },
        2: { name: "keyword.control.tsc storage.type.function.tsc" },
        3: { name: "entity.name.function.tsc" },
      },
      end: "\\}",
      endCaptures: { 0: { name: "punctuation.section.braces.end.tsc storage.type.function.brace.end.tsc" } },
      name: "meta.function.tsc",
      patterns: [{ include: "#value" }],
    },

    // ( head args... ): a value that is not a function
    paren: {
      begin: `(\\()\\s*(${QNAME}|${OP})?`,
      beginCaptures: {
        1: { name: "punctuation.section.parens.begin.tsc" },
        2: { patterns: [{ include: "#head" }] },
      },
      end: "\\)",
      endCaptures: { 0: { name: "punctuation.section.parens.end.tsc" } },
      name: "meta.expression.value.tsc",
      patterns: [{ include: "#value" }],
    },

    // { head args... }: a value that is a function
    brace: {
      begin: `(\\{)\\s*(${QNAME}|${OP})?`,
      beginCaptures: {
        1: { name: "punctuation.section.braces.begin.tsc storage.type.function.brace.begin.tsc" },
        2: { patterns: [{ include: "#head" }] },
      },
      end: "\\}",
      endCaptures: { 0: { name: "punctuation.section.braces.end.tsc storage.type.function.brace.end.tsc" } },
      name: "meta.expression.function.tsc",
      patterns: [{ include: "#value" }],
    },

    // the name in callee position
    head: {
      patterns: [
        { match: word(KEYWORDS), name: "keyword.control.tsc" },
        { match: word(SPECIAL_FORMS), name: "keyword.other.special-form.tsc" },
        { match: word(BUILTINS), name: "support.function.builtin.tsc" },
        { match: OP, name: "support.function.builtin.operator.tsc" },
        { match: `${B}(?:${alt(BUILTIN_TYPES)})(?=\\.[A-Z])`, name: "support.type.builtin.tsc" },
        { match: "[a-z_][A-Za-z0-9_]*(?=::)", name: "entity.name.namespace.tsc" },
        { match: "::", name: "punctuation.separator.namespace.tsc" },
        { match: "\\.", name: "punctuation.accessor.tsc" },
        // Weapon.Bow: a variant used as a constructor
        { match: "(?<=[A-Za-z0-9_]\\.)[A-Z][A-Za-z0-9_]*", name: "variable.other.enummember.tsc" },
        // Employee.dept: an accessor function
        { match: "(?<=[A-Za-z0-9_]\\.)[a-z_][A-Za-z0-9_]*", name: "entity.name.function.accessor.tsc" },
        // Employee: a struct constructor
        { match: "[A-Z][A-Za-z0-9_]*", name: "entity.name.type.tsc" },
        { match: "[a-z_][A-Za-z0-9_]*", name: "entity.name.function.tsc" },
      ],
    },

    // a binding by name: name = value in calls, recur and patterns (#named_arguments)
    "binding-name": {
      match: `${B}(${ID})(?=\\s*=(?![=>]))`,
      captures: { 1: { name: "variable.other.property.binding.tsc" } },
    },

    // : Type (#define, #let)
    annotation: {
      match: `(:)(?!:)\\s*(${TYPE_ATOM})?`,
      captures: {
        1: { name: "punctuation.separator.type.tsc" },
        2: typeName("meta.type.tsc"),
      },
    },

    punctuation: {
      patterns: [
        { match: "->", name: "storage.type.function.arrow.tsc" },
        { match: "=>", name: "keyword.operator.arm.tsc" },
        { match: "\\.\\.\\.", name: "keyword.operator.repetition.notation.tsc" },
        { match: "\\.\\.", name: "keyword.operator.spread.tsc" },
        { match: "::", name: "punctuation.separator.namespace.tsc" },
        {
          // ^name pins a name in a pattern (#pins)
          match: `(\\^)(${QNAME})?`,
          captures: {
            1: { name: "keyword.operator.pin.tsc" },
            2: { name: "variable.other.pinned.tsc", patterns: [{ include: "#name" }] },
          },
        },
        { match: "@", name: "keyword.operator.binding.tsc" },
        { match: "==", name: "support.function.builtin.operator.tsc" },
        { match: "=", name: "keyword.operator.assignment.tsc" },
        { match: `${B}_${E}`, name: "variable.language.wildcard.tsc" },
        { match: OP, name: "support.function.builtin.operator.tsc" },
        // X? in grammar notation (#notation_optional)
        { match: "(?<=[>)\\]|}])\\?", name: "keyword.operator.optional.notation.tsc" },
      ],
    },

    // identifiers and qualified names, anywhere
    name: {
      patterns: [
        { match: word(KEYWORDS), name: "keyword.control.tsc" },
        { match: word(SPECIAL_FORMS), name: "keyword.other.special-form.tsc" },
        { match: word(BUILTINS), name: "support.function.builtin.tsc" },
        { match: word(PRIMITIVES), name: "support.type.primitive.tsc" },
        { match: word(BUILTIN_TYPES), name: "support.type.builtin.tsc" },
        { match: word(BOOLEANS), name: "constant.language.boolean.tsc" },
        { match: `${B}(?:${alt(BUILTIN_TYPES)})(?=\\.[A-Z])`, name: "support.type.builtin.tsc" },
        { match: "[a-z_][A-Za-z0-9_]*(?=::)", name: "entity.name.namespace.tsc" },
        { match: "::", name: "punctuation.separator.namespace.tsc" },
        { match: "(?<=[A-Za-z0-9_])\\.(?=[A-Za-z0-9_])", name: "punctuation.accessor.tsc" },
        { match: "(?<=[A-Za-z0-9_]\\.)\\d+", name: "constant.numeric.index.tsc" },
        { match: "(?<=[A-Za-z0-9_]\\.)[A-Z][A-Za-z0-9_]*", name: "variable.other.enummember.tsc" },
        { match: "(?<=[A-Za-z0-9_]\\.)[a-z_][A-Za-z0-9_]*", name: "variable.other.property.tsc" },
        { match: `${B}[A-Z]${E}`, name: "entity.name.type.parameter.tsc" },
        { match: `${B}[A-Z][A-Z0-9_]+${E}`, name: "variable.other.constant.tsc" },
        { match: "[A-Z][A-Za-z0-9_]*", name: "entity.name.type.tsc" },
        { match: "[a-z_][A-Za-z0-9_]*", name: "variable.other.tsc" },
        { match: "\\.", name: "punctuation.accessor.tsc" },
      ],
    },

    // ---- type context --------------------------------------------------
    // [forall T U] (#generic_functions)
    forall: {
      begin: `(\\[)\\s*(forall)${E}`,
      beginCaptures: {
        1: { name: "punctuation.definition.type.begin.tsc" },
        2: { name: "keyword.control.tsc" },
      },
      end: "\\]",
      endCaptures: { 0: { name: "punctuation.definition.type.end.tsc" } },
      name: "meta.type.forall.tsc",
      patterns: [
        { include: "#comment" },
        { include: "#with-clause" },
        { include: "#category" },
        { match: ID, name: "entity.name.type.parameter.tsc" },
        { match: "\\.\\.\\.", name: "keyword.operator.repetition.notation.tsc" },
      ],
    },
    // [List T], [Pair i32 string]: a generic type given its type arguments
    // (#generic_type_use). The head is followed by at least one type, and no -> at the
    // bracket's own level (so [T -> f64] is a function type). Group 4 is the
    // recursive bracket.
    "type-application": {
      begin:
        `(\\[)\\s*((?:[a-z_][A-Za-z0-9_]*::)*)(?!forall${E})(${ID})` +
        `(?=\\s+(?!->|\\])(?:[^\\[\\]-]|-(?!>)|(\\[(?:[^\\[\\]]|\\g<4>)*\\]))*\\])`,
      beginCaptures: {
        1: { name: "punctuation.definition.type.begin.tsc" },
        2: {
          patterns: [
            { match: "[a-z_][A-Za-z0-9_]*", name: "entity.name.namespace.tsc" },
            { match: "::", name: "punctuation.separator.namespace.tsc" },
          ],
        },
        3: { name: "entity.name.type.applied.tsc" },
      },
      end: "\\]",
      endCaptures: { 0: { name: "punctuation.definition.type.end.tsc" } },
      name: "meta.type.tsc",
      patterns: [{ include: "#type" }],
    },
    "type-bracket": {
      begin: "\\[",
      end: "\\]",
      beginCaptures: { 0: { name: "punctuation.definition.type.begin.tsc" } },
      endCaptures: { 0: { name: "punctuation.definition.type.end.tsc" } },
      name: "meta.type.tsc",
      patterns: [{ include: "#type" }],
    },
    type: {
      patterns: [
        { include: "#comment" },
        { include: "#forall" },
        { include: "#type-application" },
        { include: "#type-bracket" },
        { include: "#category" },
        { match: "->", name: "storage.type.function.arrow.tsc" },
        { match: "\\.\\.\\.", name: "keyword.operator.repetition.notation.tsc" },
        { match: "(?<=[>)\\]|}])\\?", name: "keyword.operator.optional.notation.tsc" },
        // [T f64 = _ -> T]: an optional parameter of a required method (#optional_parameters)
        { match: "=", name: "keyword.operator.assignment.tsc" },
        { match: `${B}_${E}`, name: "variable.language.wildcard.tsc" },
        { include: "#literal" },
        { include: "#type-name" },
      ],
    },
    "type-name": {
      patterns: [
        { match: word(PRIMITIVES), name: "support.type.primitive.tsc" },
        { match: word(BUILTIN_TYPES), name: "support.type.builtin.tsc" },
        { match: word(KEYWORDS), name: "keyword.control.tsc" },
        { match: "[a-z_][A-Za-z0-9_]*(?=::)", name: "entity.name.namespace.tsc" },
        { match: "::", name: "punctuation.separator.namespace.tsc" },
        { match: `${B}[A-Z]${E}`, name: "entity.name.type.parameter.tsc" },
        { match: ID, name: "entity.name.type.tsc" },
      ],
    },

    // <Category T> in general forms (#notation_category, #syntactic_categories)
    category: {
      begin: `(<)(${alt(CATEGORIES)})(?![A-Za-z])`,
      beginCaptures: {
        1: { name: "punctuation.definition.tag.begin.tsc" },
        2: { name: "entity.name.tag.category.tsc" },
      },
      end: ">",
      endCaptures: { 0: { name: "punctuation.definition.tag.end.tsc" } },
      name: "meta.category.tsc",
      patterns: [{ include: "#type" }],
    },

    // | name : Type = default ... -> Type | (#types_parameters_fields)
    signature: {
      begin: "\\|",
      end: "\\|",
      beginCaptures: { 0: { name: "punctuation.definition.parameters.begin.tsc" } },
      endCaptures: { 0: { name: "punctuation.definition.parameters.end.tsc" } },
      name: "meta.parameters.tsc",
      patterns: [
        { include: "#comment" },
        {
          match: `(${ID})\\s*(:)(?!:)\\s*(${TYPE_ATOM})?`,
          captures: {
            1: { name: "variable.parameter.tsc" },
            2: { name: "punctuation.separator.type.tsc" },
            3: typeName("meta.type.tsc"),
          },
        },
        // @ separates positional parameters from name-only ones (#parameter_separator)
        { match: "@", name: "punctuation.separator.parameters.tsc" },
        {
          // the output type
          match: `(->)\\s*(${TYPE_ATOM})?`,
          captures: {
            1: { name: "storage.type.function.arrow.tsc" },
            2: typeName("meta.type.tsc"),
          },
        },
        { include: "#value" },
      ],
    },
  },
};

// ---- the two grammars ----------------------------------------------------

// Grammar notation (#grammar_notation: <Category T>, X..., X?) is part of spec documents
// only. Until the spec is split into .tscd files (repo-spec-ids), the .tsc
// grammar keeps it too, since the spec is still typed_symbolic_code.tsc.
const NOTATION_IN_TSC = true;

// A copy of the grammar without grammar notation: drops #category and every
// pattern whose scope is a .notation. one.
function withoutNotation(g) {
  const keep = (p) => p.include !== "#category" && !(p.name && p.name.includes(".notation."));
  const strip = (node) => {
    if (Array.isArray(node)) return node.filter((p) => typeof p !== "object" || keep(p)).map(strip);
    if (node && typeof node === "object") {
      const out = {};
      for (const [k, v] of Object.entries(node)) if (k !== "category") out[k] = strip(v);
      return out;
    }
    return node;
  };
  return strip(g);
}

const outputs = [
  ["tsc.tmLanguage.json", { ...(NOTATION_IN_TSC ? grammar : withoutNotation(grammar)) }],
  ["tscd.tmLanguage.json", { ...grammar, name: "Typed Symbolic Code Spec", scopeName: "source.tscd" }],
];
for (const [file, g] of outputs) {
  const out = path.join(__dirname, "syntaxes", file);
  fs.writeFileSync(out, JSON.stringify(g, null, 2) + "\n");
  console.log("wrote", out);
}
