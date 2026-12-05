# repo-spec-ids map

Temporary: deleted with [repo-spec-ids.md](repo-spec-ids.md). One row
per target that gets an id: every header, and every rule or lettered
item that something cites. `Cites` counts citations in the spec and in
the other files (docs, extension, README). Ids are drafts until
reviewed.

Headers: 177. Cited rules: 673. Cited lettered items: 0.

| Number | Kind | Cites | Proposed id | First line |
| --- | --- | --- | --- | --- |
| 0 | header | 5 | #conventions | how to read this file |
| 0.1 | header | 3 | #headers | headers and numbering |
| 0.1.1 | rule | 5 | #header_levels | A line starting with four semicolons starts a section, three start an |
| 0.1.3 | rule | 2 | #sub_entries_hold_rules | An entry that has sub-entries keeps all of its rules in them. |
| 0.1.4 | rule | 2 | #references | A number in parentheses, such as (2.4.2), points at an entry or a rule. |
| 0.2 | header | 5 | #grammar_notation | grammar notation |
| 0.2.1 | rule | 2 | #notation_category | <Name> is a syntactic category (2.5). Some categories take a type: |
| 0.2.4 | rule | 2 | #notation_optional | X? means X may be left out. |
| 0.3 | header | 2 | #example_annotations | example annotations |
| 0.3.1 | rule | 2 | #examples_are_fragments | Examples are fragments. A define, struct, enum, type, trait or impl |
| 0.3.2 | rule | 2 | #example_outcomes | A trailing comment states the outcome, with the outcome words of doc |
| 0.3.3 | rule | 3 | #rule_tags | A tag such as [5.5.3] at the end of the comment names the rule the |
| 0.3.5 | rule | 2 | #prelude_trait_examples | The operators and the other built-in functions of section 8 are methods |
| 0.3.7 | rule | 2 | #examples_have_no_module | The examples in this file belong to no module. So the names in their |
| 0.4 | header | 4 | #reasons | reasons |
| 1 | header | 3 | #lexical | lexical rules |
| 1.1 | header | 3 | #comments | comments |
| 1.1.1 | rule | 2 | #comment_syntax | A comment starts with ; and runs to the end of the line. The compiler |
| 1.1.2 | rule | 2 | #comment_levels | The number of semicolons at the start of a comment sets its level. |
| 1.1.3 | rule | 7 | #doc_comment_syntax | A comment starting with exactly ;: is a doc comment for the item below |
| 1.1.4 | rule | 7 | #lint_command_syntax | A comment starting with exactly ;! is a lint command for the item |
| 1.2 | header | 9 | #tokens | tokens and whitespace |
| 1.2.1 | rule | 4 | #whitespace_separates | Whitespace separates tokens. It is required only where leaving it out |
| 1.2.2 | rule | 4 | #arrow_token | -> is always a token of its own, even between letters. |
| 1.2.3 | rule | 7 | #negative_literal_token | A token that starts with - followed by a digit is a number literal. A |
| 1.2.4 | rule | 2 | #line_breaks | A line break is whitespace, except that it ends a comment. |
| 1.2.5 | rule | 7 | #pin_token | ^ is always a token of its own. It is written directly before the name |
| 1.2.6 | rule | 5 | #minus_token | - is never part of an identifier. Outside a number literal (rule 3) |
| 1.2.7 | rule | 15 | #maximal_munch | The lexer always takes the longest token it can (maximal munch). The |
| 1.2.8 | rule | 6 | #spacing_categories | For spacing, each token falls into one of four categories. These are |
| 1.2.9 | rule | 8 | #required_whitespace | Whitespace is required between two tokens when writing them together |
| 1.2.10 | rule | 13 | #joiner_spacing | Whitespace around . is an error, as it is after ^ (rule 5). Whitespace |
| 1.3 | header | 3 | #literals | literals |
| 1.3.1 | header | 5 | #number_literals | numbers |
| 1.3.1.1 | rule | 3 | #decimal_integer | A decimal integer literal is one or more digits, optionally preceded |
| 1.3.1.2 | rule | 5 | #radix_integer | A radix integer literal is 0x followed by hex digits (0 to 9, a to f, |
| 1.3.1.3 | rule | 5 | #float_literal | A float literal is digits, a ., and more digits, optionally preceded by |
| 1.3.1.4 | rule | 5 | #exponent | A decimal literal may end in an exponent: e, an optional + or -, and |
| 1.3.1.5 | rule | 6 | #digit_separator | A single _ between two digits separates them and is ignored: 1_000. |
| 1.3.1.6 | rule | 11 | #type_suffix | A number literal may end in a type suffix: _ followed by the name of a |
| 1.3.1.7 | rule | 12 | #suffix_kinds | An integer suffix (u8 to u256, ubig, usize, i8 to i256, ibig, isize) |
| 1.3.1.8 | rule | 4 | #radix_suffix | When a radix literal ends in _ and a suffix name, the suffix wins over |
| 1.3.1.9 | rule | 15 | #literal_fits_type | A literal whose value does not fit its type is an error, whether the |
| 1.3.1.10 | rule | 5 | #leading_zero | A decimal integer, or the part of a float before the ., that starts |
| 1.3.2 | header | 2 | #bool_and_unit_literals | booleans and unit |
| 1.3.2.1 | rule | 2 | #bool_literals | true and false are the two bool literals. |
| 1.3.2.2 | rule | 3 | #unit_literal | () is the literal for the single value of Unit (3.2). |
| 1.3.3 | header | 5 | #char_literals | characters |
| 1.3.3.1 | rule | 2 | #char_literal_syntax | A char literal is a single character between single quotes: 'c'. |
| 1.3.3.2 | rule | 3 | #single_quotes | Single quotes never delimit strings. |
| 1.3.3.3 | rule | 7 | #unicode_scalar | A char is one Unicode scalar value: a code point from U+0000 to |
| 1.3.3.4 | rule | 6 | #char_not_numerical | char is not a numerical type (3.1.2). (as [u32] c) gives the code |
| 1.3.4 | header | 5 | #string_literals | strings |
| 1.3.4.1 | rule | 2 | #simple_strings | A simple string is written between double quotes: "hello world!". |
| 1.3.4.2 | rule | 3 | #fancy_string_syntax | A fancy string is written between backticks: `hello ${name}`. It may |
| 1.3.4.3 | rule | 3 | #fancy_string_parameters | Inside a fancy string, ${<Identifier>} marks a parameter. |
| 1.3.4.4 | rule | 2 | #fancy_string_is_function | A fancy string is not a string. It is a function value (5.1.2). |
| 1.3.4.5 | rule | 4 | #utf8_strings | A string is a sequence of chars (1.3.3.3), stored as UTF-8, and is |
| 1.3.5 | header | 4 | #escapes | escapes |
| 1.3.5.1 | rule | 7 | #escape_list | A backslash starts an escape. Simple strings, fancy strings and char |
| 1.3.5.2 | rule | 6 | #unicode_escape | \u{H} takes 1 to 6 hex digits between the braces. H must be a Unicode |
| 1.3.5.3 | rule | 4 | #hex_escape | \xHH takes exactly 2 hex digits, from 00 to 7F. |
| 1.3.5.4 | rule | 2 | #null_escape | \0 is never the start of a longer escape: "\01" is a null char |
| 1.3.5.5 | rule | 3 | #unknown_escape | Any other escape is an error. |
| 1.3.5.6 | rule | 2 | #escapes_everywhere | Every escape works in every kind of literal, even where it is not |
| 1.4 | header | 3 | #naming_conventions | naming conventions |
| 1.4.1 | rule | 10 | #pascal_case | PascalCase names types, enum variants, constructors, traits (7.5) |
| 1.4.2 | rule | 2 | #snake_case | snake_case names values and functions: add_one, person_1. |
| 1.4.3 | rule | 3 | #screaming_snake_case | SCREAMING_SNAKE_CASE names constants. A constant is a define whose type |
| 1.4.4 | rule | 5 | #naming | Breaking 1 to 3 is a warning (lint naming, 4.7.3), not an error. |
| 1.4.5 | rule | 11 | #long_identifier | An identifier longer than 30 characters is a warning (lint |
| 1.5 | header | 23 | #layout | layout |
| 1.5.1 | rule | 14 | #category_spacing | Spacing between the categories of 1.2.8: |
| 1.5.2 | rule | 5 | #indent_width | Each level of nesting indents 4 spaces. |
| 1.5.3 | rule | 3 | #long_forms | A form too long for one line keeps its head, and the items that fit, |
| 1.5.5 | rule | 2 | #one_item_per_line | A form spread over lines puts one item on each line: each item of a |
| 1.5.6 | rule | 7 | #closers_stack | Closers stack at the end of the last line. A closer never starts a |
| 1.5.7 | rule | 3 | #long_arms | An arm too long for one line breaks after =>. Its value goes on the |
| 1.5.8 | rule | 4 | #trailing_comments | A trailing comment has at least two spaces before its ;. Trailing |
| 1.5.9 | rule | 9 | #column_alignment | In a form spread over lines, one separator on each item's line sits |
| 1.5.10 | rule | 2 | #parameter_gap | Two spaces may separate the parameters of a signature on one line: |
| 1.5.11 | rule | 5 | #doc_columns | Every line of one doc (4.6.1) starts its ;: in the same column. For a |
| 2 | header | 1 | #grammar | grammar |
| 2.1 | header | 5 | #token_classes | token classes |
| 2.1.1 | rule | 2 | #one_class_per_token | Every token belongs to exactly one of these classes. |
| 2.1.2 | rule | 2 | #qualified_name_tokens | A qualified name such as Weapon.Bow is two or more identifiers joined |
| 2.2 | header | 6 | #keywords | keywords |
| 2.2.1 | rule | 6 | #keywords_reserved | Keywords are reserved and are not values. A keyword cannot be bound, |
| 2.2.2 | rule | 4 | #special_forms | The built-ins print, panic, assert, assert_eq, debug and canonical_of |
| 2.3 | header | 5 | #punctuation | punctuation |
| 2.3.1 | rule | 5 | #qualified_names | A . between two identifiers forms a qualified name: Weapon.Bow, |
| 2.3.2 | rule | 2 | #dot_field | name.field, where name is bound to a struct, reads that field (4.4.3); |
| 2.3.3 | rule | 4 | #dot_index | name.N, where name is bound to a list or an array and N is an integer |
| 2.3.4 | rule | 9 | #dot_left_side | The left side of . must be an identifier or a qualified name, and so |
| 2.3.5 | rule | 3 | #path_binds_tighter | :: binds tighter than ., so it is read first. A prefix followed by an |
| 2.3.7 | rule | 2 | #at_sign | @ has two meanings, which never meet. In a pattern it follows a name |
| 2.4 | header | 5 | #delimiters | delimiters |
| 2.4.1 | header | 1 | #delimiter_contents | what each delimiter wraps |
| 2.4.1.1 | rule | 6 | #brackets_wrap_types | [ ] never wrap an expression, and ( ) and { } never wrap a type. |
| 2.4.1.2 | rule | 5 | #bar_pairing | Bars pair up within one level of brackets. A \| \| pair inside a nested |
| 2.4.2 | header | 13 | #parens_vs_braces | ( ) versus { } |
| 2.4.2.1 | rule | 7 | #braces_for_functions | A form is written in { } when its value is a function, and in ( ) |
| 2.4.2.2 | rule | 7 | #bracket_by_known_type | What counts is the type known at that point in the code. A value whose |
| 2.4.2.3 | rule | 5 | #wrong_bracket | Using the wrong bracket is a compile error. |
| 2.4.2.4 | rule | 4 | #brace_calls | {f} calls f with no arguments and expects a function back. It does not |
| 2.4.2.5 | rule | 5 | #fn_in_braces | fn always produces a function, so it is always written {fn ...}. |
| 2.4.2.6 | rule | 7 | #generated_forms_bracket | Rules 1 to 5 apply to code as it is written. When macros come |
| 2.5 | header | 8 | #syntactic_categories | syntactic categories |
| 2.5.1 | header | 1 | #values_and_expressions | values and expressions |
| 2.5.1.1 | rule | 2 | #declarations_return_unit | Every <Declaration> returns Unit, so it is an <Expression Unit> and a |
| 2.5.1.2 | rule | 6 | #function_values_are_values | Both function values and other values are <Value T>s. An identifier |
| 2.5.1.3 | rule | 8 | #declaration_value | A <Declaration>'s () is meant to be discarded. Using it as a value |
| 2.5.2 | header | 4 | #types_parameters_fields | types, parameters and fields |
| 2.5.2.1 | rule | 7 | #signature_output | A <Signature> always has an output type after ->. A bar list with no -> |
| 2.5.2.2 | rule | 3 | #type_identifiers | A type identifier is read as a <Type> wherever a type is expected, |
| 2.5.2.3 | rule | 3 | #headers_and_bounds_alike | A <Type Header>, a <Trait Header> and a <Bound> are written alike. What |
| 2.5.3 | header | 1 | #arms_and_patterns | arms and patterns |
| 2.6 | header | 5 | #worked_breakdowns | worked breakdowns |
| 2.6.1 | header | 2 | #breakdown_constant | a constant definition |
| 2.6.2 | header | 1 | #breakdown_anonymous_fn | an anonymous function |
| 2.6.3 | header | 3 | #breakdown_fn_default | a function-valued default |
| 2.6.4 | header | 1 | #breakdown_match_arm | a match arm |
| 2.6.5 | header | 1 | #breakdown_loop | a loop |
| 2.6.6 | header | 1 | #breakdown_generic_fn | a generic function |
| 2.6.7 | header | 1 | #breakdown_type_arguments | a call with type arguments |
| 3 | header | 3 | #types | types |
| 3.1 | header | 3 | #primitive_types | primitive types |
| 3.1.1 | rule | 2 | #primitive_names_lowercase | Primitive type names are lowercase. |
| 3.1.2 | rule | 6 | #numerical_types | The integer and float types are the numerical types. bool and char are |
| 3.1.3 | rule | 9 | #no_implicit_conversions | There are no implicit conversions. A value changes type only through an |
| 3.1.4 | rule | 5 | #fixed_size_integers | u8 to u256 and i8 to i256 are the fixed-size integer types. A u type |
| 3.1.5 | rule | 5 | #fixed_size_floats | f32 to f256 are the fixed-size float types: the IEEE 754 binary32, |
| 3.1.7 | rule | 5 | #big_types | ubig and ibig are the big types. A ubig holds any integer from 0 up, |
| 3.1.8 | rule | 4 | #big_values_on_heap | A big type value's size is not known at compile time. Its digits sit |
| 3.1.9 | rule | 5 | #size_types | usize and isize are the size types. Their width W is the width of a |
| 3.1.10 | rule | 8 | #size_types_checked_at_32 | The size types are the only numerical types whose range depends on |
| 3.2 | header | 5 | #unit_and_never | Unit and Never |
| 3.2.1 | rule | 3 | #unit_value | () is the value of an empty expression, such as (do) (5.3). |
| 3.2.2 | rule | 6 | #discarded_value | Discarding a Unit or Never value never warns. Discarding a value of |
| 3.2.3 | rule | 2 | #never_has_no_value | No expression of type Never produces a value. panic returns Never |
| 3.2.4 | rule | 4 | #never_fits_anywhere | A Never value fits wherever a value of any other type is expected: |
| 3.2.5 | rule | 4 | #unreachable | Code that can only run after a Never expression is unreachable, and |
| 3.3 | header | 2 | #function_types | function types |
| 3.3.1 | rule | 6 | #function_type_syntax | A bracketed type whose outermost level contains -> is a function type. |
| 3.3.2 | rule | 3 | #one_output_type | A function has exactly one output type. |
| 3.3.3 | rule | 2 | #function_values_in_braces | A value of a function type is produced in { } (2.4.2). |
| 3.3.4 | rule | 2 | #emptiest_function_type | [-> Unit] takes nothing and returns Unit. It is the emptiest function |
| 3.3.5 | rule | 2 | #generic_function_type | The type of a generic function starts with its forall list: |
| 3.3.6 | rule | 7 | #functions_not_comparable | Function values cannot be compared: no function type has ==, and none |
| 3.3.7 | rule | 2 | #function_value_size | A function value is a fixed size, whatever its type: it refers to its |
| 3.3.8 | rule | 6 | #function_types_no_defaults | A function type does not record which parameters have defaults. Only a |
| 3.3.9 | rule | 4 | #function_types_no_names | A function type does not record parameter names, nor which parameters |
| 3.4 | header | 5 | #list | List |
| 3.4.1 | header | 1 | #list_type | the type |
| 3.4.1.1 | rule | 3 | #list_elements_same_type | All elements of a list have the same type T. |
| 3.4.1.2 | rule | 6 | #list_indices | Indices are usize and start at 0, as an array's are (3.5.1.4). |
| 3.4.1.3 | rule | 2 | #list_building | list builds a list (8.7.1), and get reads an element safely (8.7.2). |
| 3.4.2 | header | 4 | #list_literal_indexing | literal indexing |
| 3.4.2.1 | rule | 4 | #list_dot_index | name.N, where name is bound to a list and N is an integer literal, |
| 3.4.2.2 | rule | 3 | #list_index_panics | If N is out of range, name.N panics. |
| 3.4.2.3 | rule | 3 | #list_index_literal | N must be a literal. For any other index, use get (8.7.2). |
| 3.5 | header | 7 | #array | Array |
| 3.5.1 | header | 1 | #array_type | the type |
| 3.5.1.1 | rule | 2 | #array_parameters | Array is a built-in generic type, as if declared [Array T (N : usize)]: |
| 3.5.1.2 | rule | 3 | #array_length_in_type | N is the array's length, and it is part of the type: [Array u8 3] |
| 3.5.1.3 | rule | 5 | #arrays_inline | An array keeps its items inline, one after another, with no heap |
| 3.5.1.4 | rule | 4 | #array_indices | Indices are usize and start at 0, as a list's are (3.4.1.2). The |
| 3.5.1.6 | rule | 3 | #large_array | A concrete array type over 64 KiB warns (lint large_array, 4.7.3), |
| 3.5.1.7 | rule | 3 | #list_array_conversion | Nothing turns a list into an array, or an array into a list, without |
| 3.5.2 | header | 7 | #array_literal_indexing | literal indexing |
| 3.5.2.1 | rule | 3 | #array_dot_index | name.N, where name is bound to an array and N is an integer literal, |
| 3.5.2.2 | rule | 6 | #array_index_bound | N must be less than the array's length: [Lt N Len] must hold, where |
| 3.6 | header | 3 | #map | Map (todo) |
| 3.6.1 | rule | 2 | #map_on_heap | A Map keeps its contents on the heap in a buffer, as a List keeps its |
| 3.7 | header | 1 | #option_and_result | Option and Result |
| 3.7.1 | rule | 2 | #option_result_variants | Their variants are qualified like any other: Option.Some, Option.None, |
| 3.7.2 | rule | 3 | #option_none_constructor | Option.None has no fields, so its constructor has no parameters |
| 3.7.3 | rule | 7 | #option_type_arguments | Like any generic constructor, they leave out the type arguments their |
| 3.7.4 | rule | 6 | #option_some_positional | Option.Some's field is positional (5.2.6), so (Option.Some 5) is |
| 3.8 | header | 8 | #box | Box |
| 3.8.1 | rule | 5 | #box_type | Box is a built-in generic type. A [Box T] is built with box and read |
| 3.8.2 | rule | 8 | #no_inline_recursion | Every type has a fixed size, so a type may not contain itself inline. |
| 3.8.3 | rule | 2 | #box_not_transparent | A reading never sees through a box by itself. A [Box T] is not a T: |
| 3.8.4 | rule | 11 | #indirection | Box, List, Map and function types are indirection. Each is a fixed |
| 3.8.5 | rule | 7 | #enums_inline | An enum such as Option is inline (3.7.4), so [Option [Tree T]] inside |
| 3.8.6 | rule | 6 | #uninhabited | A type with no finite value is a warning (lint uninhabited, 4.7.3). |
| 3.9 | header | 7 | #pair | Pair |
| 3.9.1 | rule | 5 | #pair_is_a_struct | Like any generic struct, a pair is built by calling its constructor |
| 3.9.2 | rule | 4 | #when_to_use_pair | Pair holds two values that have no better names, such as the two |
| 3.9.3 | rule | 4 | #pair_fields_positional | Both fields are positional (5.2.6), and they settle A and B (7.4.4), |
| 3.9.4 | rule | 2 | #pair_inline | Like any struct, a pair holds its parts inline. It is not |
| 3.9.5 | rule | 6 | #pair_equality | A pair has == when both of its types do (8.3.2). Whether pairs, like |
| 4 | header | 1 | #declarations | declarations |
| 4.1 | header | 4 | #bindings_and_scope | bindings and scope |
| 4.1.1 | rule | 5 | #bindings_immutable | A binding gives a name to a value. Bindings are immutable: nothing in |
| 4.1.2 | rule | 4 | #global_scope | define binds in the global scope. Global definitions are |
| 4.1.3 | rule | 10 | #let_scope | let binds inside the form that directly contains it. Its name is |
| 4.1.4 | rule | 2 | #end_of_scope | When a block ends, the names it bound go out of scope, and their values |
| 4.1.5 | rule | 11 | #shadowing_allowed | A local binding may reuse the name of any local binding in scope, in |
| 4.1.6 | rule | 3 | #shadowing_changes_nothing | Shadowing changes no binding. The shadowed one is unreachable by name |
| 4.1.7 | rule | 18 | #unique_top_level_names | Two top-level names may not be the same. This covers define, struct, |
| 4.1.8 | rule | 16 | #shadowing | A local binding that hides a top-level or built-in name is a warning |
| 4.1.9 | rule | 6 | #reserved_names | No binding, top-level or local, may take the name of a keyword (2.2) |
| 4.1.10 | rule | 16 | #unused_binding | A local binding that is never read warns (lint unused_binding, |
| 4.1.11 | rule | 8 | #top_level_only | define, struct, enum, type (4.8), trait, impl (7.5), mod (9.4) and |
| 4.2 | header | 4 | #define | define |
| 4.2.1 | rule | 2 | #define_binds_globally | define binds a name in the global scope. |
| 4.2.2 | rule | 9 | #annotation_optional | The annotation may be left out. The name then has its value's type, |
| 4.2.3 | rule | 3 | #annotation_cycles | Defines without annotations may not need each other's types in a cycle, |
| 4.2.4 | rule | 5 | #define_evaluation_order | Every define's value is evaluated once, before main runs. A define is |
| 4.2.5 | rule | 3 | #define_side_effects | A define's value may have side effects: it may print, debug or panic. |
| 4.2.6 | rule | 6 | #define_dependencies | To find what a define uses, the compiler follows every top-level name |
| 4.3 | header | 4 | #let | let |
| 4.3.1 | rule | 2 | #let_binds_locally | let binds a name for the rest of the form that directly contains it |
| 4.3.2 | rule | 5 | #let_annotation | As with define, the annotation may be left out (4.2.2). |
| 4.3.3 | rule | 2 | #let_shadows | let may shadow an earlier binding (4.1.5). |
| 4.4 | header | 4 | #struct | struct |
| 4.4.1 | header | 3 | #struct_definition | definition |
| 4.4.1.1 | rule | 2 | #struct_is_product | A struct is a product type: each value holds all of its fields. |
| 4.4.1.2 | rule | 2 | #struct_name | The definition's <Identifier> becomes a type, and the name of that |
| 4.4.1.3 | rule | 5 | #struct_fields | Every field is a named <Parameter>, and may have a default value. |
| 4.4.1.4 | rule | 7 | #name_only_fields | A field is name-only unless the separator @ says otherwise (5.2.6): |
| 4.4.2 | header | 8 | #struct_construction | construction |
| 4.4.2.1 | rule | 2 | #struct_constructor | A struct's name is its constructor: a function whose parameters are |
| 4.4.2.2 | rule | 8 | #field_binding | A field is bound by name, and bindings may come in any order. A field |
| 4.4.2.3 | rule | 3 | #field_defaults | A field with a default may be left out, and then takes its default |
| 4.4.2.4 | rule | 7 | #field_binding_errors | It is a compile error to leave out a field that has no default, to bind |
| 4.4.2.5 | rule | 9 | #constructor_is_function | The constructor is a function value, like any other (5.2.8): Employee |
| 4.4.3 | header | 9 | #struct_field_access | field access |
| 4.4.3.1 | rule | 4 | #accessor_functions | Every field F of a struct S has an accessor function S.F of type |
| 4.4.3.2 | rule | 5 | #dot_field_read | name.F reads field F of the struct bound to name. For a value that is |
| 4.4.3.3 | rule | 3 | #accessor_positional | An accessor's one parameter has no name, so a call binds it by |
| 4.4.4 | header | 9 | #copying_fields | copying fields |
| 4.4.4.1 | rule | 6 | #copy_source | ..source copies every field of source, which is a value of the same |
| 4.4.4.2 | rule | 4 | #copy_override | A binding after ..source replaces the copied value of that field. |
| 4.4.4.3 | rule | 4 | #copy_only_bindings | Only bindings follow ..source. A positional argument, before it or |
| 4.5 | header | 6 | #enum | enum |
| 4.5.1 | header | 2 | #enum_definition | definition |
| 4.5.1.1 | rule | 2 | #enum_is_sum | An enum is a sum type: each value is exactly one of its variants. |
| 4.5.1.2 | rule | 2 | #enum_variants | The <Identifier> becomes a type. Each <Definition> becomes a variant, |
| 4.5.1.3 | rule | 4 | #variant_fields | A variant's fields follow the struct rules (4.4.1.3, 4.4.1.4): every |
| 4.5.1.4 | rule | 3 | #fieldless_variant | A variant with no fields is a constructor with no parameters, like any |
| 4.5.2 | header | 4 | #enum_construction | construction |
| 4.5.2.1 | rule | 7 | #variant_constructor | A variant is built like a struct (4.4.2), with the qualified name |
| 4.5.2.2 | rule | 6 | #fieldless_variant_call | A variant with no fields is built by calling it with no arguments: |
| 4.5.2.3 | rule | 3 | #variants_qualified | A variant's name is always qualified with its enum's name. |
| 4.5.2.4 | rule | 9 | #uncalled_variant | A variant with no fields written without a call, where calling it |
| 4.5.3 | header | 2 | #enum_field_access | field access |
| 4.5.3.1 | rule | 2 | #shared_fields | A field F that every variant of an enum E has, with the same type T, |
| 4.5.3.2 | rule | 2 | #shared_field_read | name.F reads the shared field F of the enum value bound to name, |
| 4.5.3.3 | rule | 2 | #unshared_fields | A field that is missing from some variant, or has different types in |
| 4.5.3.4 | rule | 2 | #enum_access_like_struct | The rest of the field access rules are those of 4.4.3. |
| 4.6 | header | 7 | #doc_comments | doc comments |
| 4.6.1 | header | 6 | #doc_attachment | attachment |
| 4.6.1.1 | rule | 2 | #doc_lines | A doc is one or more ;: lines with nothing else between them. |
| 4.6.1.2 | rule | 2 | #doc_above_declaration | A doc on the lines directly above a top-level define, struct, enum, |
| 4.6.1.3 | rule | 6 | #doc_in_place | A field or variant on a line of its own may be documented in place: |
| 4.6.1.4 | rule | 2 | #in_place_docs_one_side | In one struct, or in one enum, the in-place docs are either all above |
| 4.6.1.5 | rule | 3 | #shared_line_fields | A field that shares its line with other fields is documented by a |
| 4.6.1.6 | rule | 2 | #documented_once | Any field or variant may be documented by an entry instead of in |
| 4.6.1.7 | rule | 6 | #doc_documents_nothing | A doc that documents nothing is an error: one above a let, an export, |
| 4.6.2 | header | 5 | #doc_entries | entries |
| 4.6.2.1 | rule | 4 | #doc_summary | A doc starts with its summary, the text before its first entry. The |
| 4.6.2.4 | rule | 3 | #param_entry | param x: describes the parameter x. param 1: describes the first |
| 4.6.2.5 | rule | 3 | #default_entry | default x: describes what leaving out the parameter or field x means. |
| 4.6.2.8 | rule | 4 | #panics_entry | panics: describes when a function panics (8.9). A function doc with |
| 4.6.2.9 | rule | 2 | #example_entries | example main:, example:, example main compile: and example compile: |
| 4.6.2.10 | rule | 5 | #field_entry | field x: describes the field x. In an enum's doc, the field x of the |
| 4.6.2.11 | rule | 2 | #variant_entry | variant V: describes the variant V. |
| 4.6.2.12 | rule | 4 | #law_entry | law: states a property that every impl of a trait must keep, such as |
| 4.6.2.13 | rule | 2 | #no_empty_entries | No summary or entry may be empty. An example entry needs at least one |
| 4.6.2.15 | rule | 2 | #entry_order | Entries come in this order: type, law:, param and default, variant |
| 4.6.2.16 | rule | 4 | #entry_must_apply | An entry that names something that does not exist, or a word that |
| 4.6.2.17 | rule | 5 | #code_spans | The text of a summary or entry is plain text, not Markdown. Text |
| 4.6.3 | header | 8 | #doc_needs | what a doc needs |
| 4.6.3.1 | rule | 17 | #doc_covers_parts | Every doc needs a summary (4.6.2.1), and an entry for each part of |
| 4.6.3.2 | rule | 2 | #in_place_doc_needs | A doc in place is a doc like any other, for the field, variant or |
| 4.6.3.3 | rule | 2 | #examples_optional | Every doc may have examples (4.6.6). |
| 4.6.3.4 | rule | 7 | #doc_needs_by_kind | What a doc documents decides which other entries it needs or allows: |
| 4.6.4 | header | 6 | #function_docs | function defines |
| 4.6.4.1 | rule | 2 | #function_define | A define whose type is a function type is a function define, and any |
| 4.6.4.2 | rule | 3 | #positional_param_entries | When the define's value is not a fn literal, its parameters have no |
| 4.6.4.3 | rule | 2 | #returns_unit | returns: is required even when the output type is Unit. Write |
| 4.6.4.4 | rule | 2 | #panics_unchecked | The compiler does not check panics: against the body. It is the |
| 4.6.4.5 | rule | 3 | #function_parameter_docs | A parameter of function type is documented by its param entry alone, |
| 4.6.5 | header | 4 | #trait_docs | traits and impls |
| 4.6.5.1 | rule | 2 | #method_docs | Every method in a trait's body needs a doc, in place (4.6.1.3). It is |
| 4.6.5.2 | rule | 4 | #required_method_docs | A required method has no fn, so its parameters go by position: |
| 4.6.5.3 | rule | 3 | #optional_parameter_default | The default entry of a parameter that the trait marks optional says |
| 4.6.5.5 | rule | 5 | #impl_docs | An impl's doc is optional, and an impl with no doc gets no warning |
| 4.6.5.6 | rule | 5 | #impl_method_docs | A doc on a method inside an impl is optional too. It takes no type, |
| 4.6.6 | header | 18 | #doc_examples | examples |
| 4.6.6.1 | rule | 2 | #example_code | An example is the code on the lines after an example entry, up to the |
| 4.6.6.2 | rule | 4 | #example_kinds | The example entry says where the code goes, and whether it runs: |
| 4.6.6.3 | rule | 4 | #example_scope | Each example is a program of its own. Every top-level name of the |
| 4.6.6.4 | rule | 2 | #outcome_words | A trailing comment on a line of an example states outcomes when it |
| 4.6.6.5 | rule | 4 | #outcome_placement | Where outcomes may go: |
| 4.6.6.6 | rule | 5 | #outcome_category | The first word after error:, warning: or panics: is the outcome's |
| 4.6.6.7 | rule | 7 | #returns_as_text | returns: X is checked as text. X is written as an expression, but is |
| 4.6.6.8 | rule | 5 | #prints_check | prints: X checks all of the item's output, one line of output per |
| 4.6.6.9 | rule | 3 | #errors_stated | Every error in an example must be stated by an error: on its line. A |
| 4.6.6.10 | rule | 4 | #example_checking | Examples are checked in two steps: |
| 4.6.6.11 | rule | 2 | #example_define_order | Before its first line, an example evaluates the top-level defines it |
| 4.6.6.12 | rule | 2 | #type_outcomes | type: T and name : T are checked as types, not as text: T matches |
| 4.6.7 | header | 1 | #doc_completeness | missing and incomplete docs |
| 4.6.7.1 | rule | 7 | #missing_doc | A define, struct, enum, type alias or trait with no doc at all, on it |
| 4.6.7.2 | rule | 3 | #complete_docs | Once any of its docs is there, the declaration must be documented in |
| 4.6.8 | header | 2 | #doc_style | style |
| 4.6.8.5 | rule | 3 | #panics_style | panics: lists each cause as a "when ..." clause, separated by ;. A |
| 4.6.8.7 | rule | 3 | #errors_vs_panics | Bad input is a Result.Error, documented under errors:. A panic is for |
| 4.6.9 | header | 4 | #module_docs | module docs |
| 4.6.9.2 | rule | 4 | #module_doc_placement | A module doc comes before the module's first form and before every |
| 4.6.9.3 | rule | 2 | #module_doc_contents | A module doc follows 4.6.2 and 4.6.3 with ;:: in place of ;:. A |
| 4.6.9.4 | rule | 2 | #missing_module_doc | A module with no module doc is a warning (lint missing_doc, 4.7.3). |
| 4.7 | header | 13 | #lint_commands | lint commands |
| 4.7.1 | header | 4 | #lint_command_form | form and attachment |
| 4.7.1.2 | rule | 2 | #lint_items | An item is anything a doc can attach to: a define, struct, enum, type |
| 4.7.1.3 | rule | 6 | #lint_after_doc | When an item has a doc and lint commands, the doc comes first. The ;! |
| 4.7.1.4 | rule | 2 | #lint_item_scope | A ;! applies to every warning inside its item: in a define's body, a |
| 4.7.1.5 | rule | 4 | #module_lint_commands | A ;!! comment is a lint command for the whole module. It never |
| 4.7.1.8 | rule | 2 | #unknown_lint | An unknown lint is an error, and so is an argument that does not |
| 4.7.2 | header | 1 | #lint_precedence | which command applies |
| 4.7.2.1 | rule | 4 | #closest_command_wins | The closest command wins. A ;! on an item beats a ;!! in the module, |
| 4.7.2.2 | rule | 2 | #conflicting_commands | Two commands for one lint at the same place are an error. |
| 4.7.2.3 | rule | 4 | #unused_lint | An unused lint command is a warning (lint unused_lint). A ;!! is |
| 4.7.2.5 | rule | 3 | #warnings_name_lints | Every warning names its lint in its message, as in |
| 4.7.2.6 | rule | 5 | #lint_subsets | A lint may be a subset of another: each of its warnings belongs to the |
| 4.7.3 | header | 36 | #lints | the lints |
| 4.7.3.4 | rule | 4 | #debug_use | debug_use is a subset of release_only_error (4.7.2.6): a debug call's |
| 4.8 | header | 10 | #type_aliases | type aliases |
| 4.8.1 | rule | 8 | #alias_is_expansion | A type alias gives a name to a type, its expansion: the <Type> after |
| 4.8.2 | rule | 2 | #alias_naming | An alias is a top-level name (4.1.7), named in PascalCase (1.4.1), |
| 4.8.3 | rule | 3 | #alias_parameters | In the header [Name T U...], T U... are the alias's type parameters. |
| 4.8.4 | rule | 4 | #generic_alias_use | A generic alias is used like a generic type (7.2.2), with all of its |
| 4.8.5 | rule | 5 | #alias_expansion | The expansion may be any <Type>, a generic function type with its own |
| 4.8.6 | rule | 4 | #recursive_alias | An alias whose expansion reaches itself, directly or through other |
| 4.8.7 | rule | 6 | #alias_only_a_type | An alias is only a <Type>. It is not a value, a constructor, an |
| 4.8.8 | rule | 5 | #structure_checks_expand | Every check that looks at a type's structure looks at its expansion: |
| 4.8.9 | rule | 6 | #alias_canonical_text | Canonical text writes every alias as its expansion (8.10.2.6). A |
| 4.8.10 | rule | 3 | #alias_display | An error message, a doc or a tool shows a type as the code wrote it, |
| 4.8.12 | rule | 4 | #alias_value_flattening | A use whose expansion puts one value expression inside another is |
| 5 | header | 1 | #expressions | expressions |
| 5.1 | header | 1 | #literal_expressions | literals |
| 5.1.1 | header | 9 | #literal_types | number literals |
| 5.1.1.1 | rule | 4 | #suffix_gives_type | A literal with a type suffix has that type: 200_u8 is a u8 (1.3.1.6). |
| 5.1.1.2 | rule | 17 | #literal_takes_written_type | A literal without a suffix takes a type written where it appears: |
| 5.1.1.3 | rule | 10 | #default_literal_types | Anywhere else, an integer literal is an i32, or an i64 if it is too |
| 5.1.1.4 | rule | 2 | #float_literals_stay_float | A float literal never takes an integer type. An integer literal takes a |
| 5.1.1.5 | rule | 4 | #literals_not_generic | A literal is never a value of a type parameter. Inside a generic body, |
| 5.1.2 | header | 9 | #fancy_strings | fancy strings |
| 5.1.2.1 | rule | 5 | #fancy_string_value | A fancy string is a function value. Each distinct ${name} is a |
| 5.1.2.2 | rule | 3 | #repeated_fancy_parameter | When the same name appears more than once, it is one parameter. |
| 5.1.2.3 | rule | 3 | #fancy_parameters_are_strings | Every parameter is a string. Convert other values with to_string (8.6). |
| 5.1.2.4 | rule | 2 | #fancy_names_not_bindings | ${name} names a parameter. It never reads a binding called name from |
| 5.1.2.5 | rule | 3 | #fancy_string_without_parameters | A fancy string with no ${} has type [-> string]. |
| 5.2 | header | 4 | #calls | calls |
| 5.2.1 | rule | 6 | #call_evaluation_order | A call evaluates its callee, then its arguments in the order they are |
| 5.2.2 | rule | 5 | #positional_arguments | Positional arguments bind to parameters from left to right. A function |
| 5.2.3 | rule | 10 | #omitted_arguments | A parameter that no argument binds takes its default. Leaving out a |
| 5.2.4 | rule | 4 | #no_overloads | No name has more than one function behind it: there are no overloads. |
| 5.2.5 | rule | 10 | #named_arguments | A <Binding> name = value binds the parameter name. Positional |
| 5.2.6 | rule | 22 | #parameter_separator | A bar list of parameters may hold the separator @ once: first, |
| 5.2.7 | rule | 4 | #redundant_separator | @ in its default place, last in a signature or first in a field list, |
| 5.2.8 | rule | 13 | #names_known_at_call | A call binds by name only when its callee's names are known where the |
| 5.3 | header | 5 | #do | do |
| 5.3.1 | rule | 2 | #do_order | A do block evaluates its items in order. |
| 5.3.2 | rule | 3 | #do_value | The block's value is the value of its last item. |
| 5.3.3 | rule | 3 | #do_scope | A let inside the block binds for the items after it, and the binding |
| 5.3.4 | rule | 6 | #do_discards | Every item but the last is discarded. Discarding a value that is not |
| 5.3.5 | rule | 2 | #empty_do | An empty block returns (). |
| 5.4 | header | 3 | #fn | fn |
| 5.4.1 | header | 4 | #anonymous_functions | anonymous functions |
| 5.4.1.1 | rule | 2 | #fn_value | fn creates a function value, so it is always written in { } (2.4.2.5). |
| 5.4.1.2 | rule | 2 | #fn_signature | The <Signature> lists the parameters and, after ->, the single output |
| 5.4.1.3 | rule | 3 | #fn_body | The parameters are bound in the body. The body can be any value, |
| 5.4.1.4 | rule | 8 | #closures | The body may also use any binding in scope where the fn is written. The |
| 5.4.1.5 | rule | 3 | #fn_type | The type F of the fn is built from its parameter and output types: |
| 5.4.1.6 | rule | 8 | #parameter_shadowing | A parameter may shadow any local in scope where the fn is written |
| 5.4.1.7 | rule | 4 | #unique_parameters | Two parameters of one signature may not have the same name. |
| 5.4.1.8 | rule | 5 | #positional_parameters | A parameter is positional unless the separator @ says otherwise |
| 5.4.2 | header | 2 | #default_parameters | default parameters |
| 5.4.2.1 | rule | 3 | #parameter_default | A parameter written name : Type = value has a default, used when a call |
| 5.4.2.2 | rule | 3 | #function_default | A default may be a function value. Its fn brings a second pair of bars |
| 5.4.2.3 | rule | 6 | #defaults_see_earlier_parameters | A default may use the parameters before it. As with let (4.1.3), each |
| 5.4.2.4 | rule | 5 | #default_evaluation | A default is evaluated at each call that leaves its parameter out, |
| 5.4.3 | header | 5 | #named_functions | named functions |
| 5.4.3.1 | rule | 2 | #fn_name_binding | In {fn name <Signature> <Value T>}, name is bound to the function |
| 5.4.3.2 | rule | 3 | #fn_self_call | The name lets the body call the function itself. |
| 5.4.3.3 | rule | 2 | #fn_name_local | The name is not bound outside the fn. |
| 5.4.3.4 | rule | 2 | #fn_name_not_parameter | The name may not be the same as one of the fn's parameters. |
| 5.4.3.5 | rule | 2 | #fn_name_shadows | The name may shadow a binding outside the fn (4.1.5). |
| 5.4.3.6 | rule | 4 | #fn_name_per_call | The name refers to the function being called. It is supplied to the |
| 5.4.3.7 | rule | 4 | #unused_fn_name | The name is a binding like any other: a named fn whose name is never |
| 5.5 | header | 4 | #if | if |
| 5.5.1 | rule | 2 | #if_condition | The condition is a <Value bool>. |
| 5.5.2 | rule | 4 | #if_branches | When the condition is true, the if evaluates the first branch and |
| 5.5.3 | rule | 9 | #if_branch_types | Both branches have the same type T. A mismatch is a compile error, and |
| 5.5.4 | rule | 3 | #braced_if | The braced form is used exactly when T is a function type (2.4.2). |
| 5.6 | header | 3 | #when_and_unless | when and unless |
| 5.6.1 | rule | 2 | #when | when evaluates its body only if the condition is true. |
| 5.6.2 | rule | 2 | #unless | unless evaluates its body only if the condition is false. |
| 5.6.3 | rule | 4 | #when_body_unit | The body is a single <Value Unit>, and the form returns (). There is no |
| 5.6.4 | rule | 2 | #when_as_if | (when c v) is the same as (if c v ()), and (unless c v) is the same as |
| 5.7 | header | 2 | #match | match |
| 5.7.1 | header | 3 | #arms_and_guards | arms and guards |
| 5.7.1.1 | rule | 2 | #arm_parts | Each arm has a pattern, an optional guard, and then a value or next |
| 5.7.1.2 | rule | 3 | #arm_applies | An arm applies when its pattern matches and its guard, if it has one, |
| 5.7.1.3 | rule | 5 | #arm_bindings | The bindings a pattern makes are visible in that arm's guard and value |
| 5.7.1.4 | rule | 2 | #guard_not_if | The if of a guard is part of the arm, not an if form (5.5). |
| 5.7.1.5 | rule | 2 | #arm_types | Every arm's value has the same type U. |
| 5.7.1.6 | rule | 6 | #unused_arm_binding | A binding that the arm never uses warns (4.1.10; lint unused_binding). |
| 5.7.2 | header | 1 | #match_order | order and exhaustiveness |
| 5.7.2.1 | rule | 4 | #first_arm_wins | Arms are tried in order. The first arm that applies is chosen, and only |
| 5.7.2.2 | rule | 5 | #exhaustive_match | A match must be exhaustive: for every possible value of type T, some |
| 5.7.2.3 | rule | 3 | #guards_not_exhaustive | An arm with a guard does not count toward exhaustiveness. |
| 5.7.3 | header | 3 | #next | next |
| 5.7.3.1 | rule | 3 | #next_shares_value | An arm whose value is next shares the value of the arm after it. When |
| 5.7.3.2 | rule | 4 | #next_same_bindings | All arms that share one value must bind the same names, with the same |
| 5.7.3.3 | rule | 2 | #next_not_last | The last arm cannot be next. That is a compile error. |
| 5.8 | header | 5 | #loop | loop |
| 5.8.1 | rule | 4 | #loop_defaults | Every parameter needs a default, which is its value on the first pass. |
| 5.8.2 | rule | 3 | #loop_output_type | The output type in the signature is the type of the whole loop, and is |
| 5.8.3 | rule | 3 | #loop_passes | Each pass evaluates the body with the parameters bound. A recur in the |
| 5.8.4 | rule | 2 | #loop_value | The loop's value is the value of its first pass, where each recur |
| 5.8.5 | rule | 2 | #braced_loop | When the output type is a function type, the loop is written in { }, |
| 5.8.6 | rule | 6 | #loop_parameters | Loop parameters follow the rules for fn parameters: they may shadow |
| 5.9 | header | 3 | #recur | recur |
| 5.9.1 | rule | 4 | #recur_target | recur starts a new pass of the innermost loop or fn that contains it. |
| 5.9.2 | rule | 9 | #recur_arguments | Each argument gives a parameter its value for the new pass. recur |
| 5.9.3 | rule | 3 | #recur_names | A binding's name must be a parameter of that loop or fn. |
| 5.9.4 | rule | 2 | #recur_type | recur evaluates to the value of the pass it starts, so its type T is |
| 5.9.5 | rule | 2 | #tail_position | A recur is in tail position when its value becomes the value of the |
| 5.9.6 | rule | 3 | #recur_not_tail | recur may appear anywhere, but one that is not in tail position warns |
| 5.9.7 | rule | 3 | #tail_recur_is_jump | A recur in tail position runs in constant stack space: it is a jump, |
| 5.10 | header | 7 | #for | for |
| 5.10.1 | rule | 2 | #for_is_loop | for is sugar for a loop that returns Unit. Its parameters are written |
| 5.10.2 | rule | 4 | #for_expansion | A for expands to: |
| 5.10.3 | rule | 3 | #for_passes | The condition is checked before every pass. If it holds, the body runs, |
| 5.10.4 | rule | 2 | #for_defaults | As in loop, every parameter needs a default (5.8.1). |
| 5.10.5 | rule | 3 | #for_parameters | As in loop, the parameters follow the rules for fn parameters (5.8.6), |
| 6 | header | 1 | #patterns | patterns |
| 6.1 | header | 3 | #wildcard | wildcard |
| 6.1.1 | rule | 3 | #wildcard_pattern | _ matches any one value and binds nothing. |
| 6.2 | header | 1 | #identifier_patterns | identifiers |
| 6.2.1 | rule | 5 | #identifier_binds | An identifier matches any value, and binds it to that name. If a local |
| 6.2.2 | rule | 5 | #unpinned_name | An identifier that names a top-level or built-in name does not bind. |
| 6.2.3 | rule | 3 | #unique_pattern_names | One pattern may not bind the same name twice. To require two parts to |
| 6.3 | header | 1 | #literal_patterns | literals |
| 6.3.1 | rule | 4 | #literal_matches_equal | A literal matches a value equal to it. |
| 6.4 | header | 8 | #constructor_patterns | constructor patterns |
| 6.4.1 | rule | 5 | #constructor_matches | A constructor pattern matches a struct or variant value built by that |
| 6.4.2 | rule | 4 | #full_constructor_name | The constructor's name is written in full, as when building: |
| 6.4.3 | rule | 9 | #pattern_fields | A field is matched as it is bound when building (4.4.2.2): by name, |
| 6.4.4 | rule | 6 | #skipping_fields | Every field must be listed, unless the pattern ends with .., which |
| 6.4.5 | rule | 7 | #fieldless_variant_pattern | A variant with no fields is matched as it is built, by a call with no |
| 6.4.6 | rule | 2 | #no_pattern_through_box | A constructor pattern never sees through a box: a field of type |
| 6.5 | header | 4 | #list_and_array_patterns | list and array patterns |
| 6.5.1 | rule | 4 | #list_patterns | (list p...) matches a list whose elements match the patterns, in order. |
| 6.5.2 | rule | 5 | #rest_pattern | .. matches zero or more elements and binds nothing. |
| 6.5.3 | rule | 5 | #several_rest_patterns | .. may appear more than once, as long as no binding sits between two |
| 6.5.4 | rule | 2 | #array_patterns | (array p...) matches an array (3.5) by the same rules, item by item, |
| 6.5.5 | rule | 6 | #array_pattern_fit | An array's length is in its type, so whether an array pattern fits |
| 6.6 | header | 6 | #box_patterns | box patterns |
| 6.6.1 | rule | 2 | #box_pattern | (box p) matches a [Box T] (3.8) when the value inside the box matches |
| 6.6.2 | rule | 2 | #box_pattern_one_field | It takes exactly one pattern, in a fixed place, not name = pattern. |
| 6.6.3 | rule | 2 | #nested_box_patterns | Box patterns nest: inside a constructor pattern, a list or array |
| 6.6.5 | rule | 2 | #only_box_sees_through | (box p) matches only a [Box T]. No other pattern sees through a box: |
| 6.6.6 | rule | 2 | #unbox_then_match | A boxed value can also be read with unbox and then matched, like any |
| 6.7 | header | 7 | #whole_value_binding | whole-value binding |
| 6.7.1 | rule | 4 | #at_binding | name @ pattern matches when pattern does, and also binds the whole |
| 6.8 | header | 6 | #pins | pins |
| 6.8.1 | rule | 4 | #pin_compares | ^name matches only a value equal to the value bound to name, by == |
| 6.8.2 | rule | 2 | #pin_needs_binding | The pinned name must already be bound outside the pattern: a local, or |
| 6.8.3 | rule | 2 | #pin_between_rests | Since a pin binds nothing, it may sit between two .. in a list or |
| 6.8.4 | rule | 2 | #no_pin_before_at | The name before @ always binds (6.7), so it cannot be pinned. |
| 7 | header | 1 | #generics | generics |
| 7.1 | header | 4 | #type_parameters | type parameters |
| 7.1.1 | rule | 4 | #declared_type_parameters | Every type parameter must be declared: in a type header for a struct or |
| 7.1.2 | rule | 5 | #no_reused_type_parameters | A type parameter may not reuse the name of a type parameter that is |
| 7.1.3 | rule | 4 | #type_parameter_not_a_type | A type parameter may not have the name of an existing type, built-in or |
| 7.1.4 | rule | 2 | #type_parameter_not_a_trait | A type parameter may not have the name of a trait either (7.5.1.7). |
| 7.1.5 | rule | 4 | #value_parameters_in_generics | A forall list, type header or trait header may also declare value |
| 7.2 | header | 18 | #generic_types | generic structs and enums |
| 7.2.1 | rule | 4 | #type_header | In the header [Name T U...], Name is the new generic type and T U... |
| 7.2.2 | rule | 7 | #generic_type_use | A generic type is used by giving it type arguments: |
| 7.2.3 | rule | 16 | #generic_constructors | A generic struct's or variant's constructor is a generic function |
| 7.2.4 | rule | 7 | #generic_accessors | A generic struct's accessors are generic functions: Couple.first has |
| 7.2.5 | rule | 15 | #recursive_groups | A type may refer to itself, directly or through other types, as long |
| 7.2.6 | rule | 2 | #no_bounds_in_headers | Whether a type may contain itself without a Box is a separate rule |
| 7.3 | header | 14 | #generic_functions | generic functions |
| 7.3.1 | rule | 3 | #forall_list | [forall T U...] declares the function's type parameters, which can be |
| 7.3.2 | rule | 2 | #forall_in_type | The function's type starts with the same forall list. |
| 7.3.3 | rule | 6 | #type_parameters_per_call | Each call fills the type parameters: from the type arguments it |
| 7.3.4 | rule | 4 | #generic_value_parens | Inside the body, a value whose type is a type parameter is not known to |
| 7.3.5 | rule | 2 | #forall_bounds | A forall list may end with the keyword with and one or more bounds: |
| 7.3.6 | rule | 4 | #checked_once | The body is checked once, where the function is written, against its |
| 7.3.7 | rule | 3 | #monomorphization | Generics are monomorphized: each distinct set of type and value |
| 7.3.8 | rule | 7 | #no_growing_recursion | A generic function may not call itself, directly or through other |
| 7.4 | header | 22 | #type_arguments | type arguments |
| 7.4.1 | rule | 4 | #type_argument_order | A name followed by type arguments is that name with its type parameters |
| 7.4.2 | rule | 5 | #type_arguments_in_calls | In the callee position, this is a call: (first_or [i32] xs 0) calls |
| 7.4.3 | rule | 2 | #one_argument_per_bracket | Each [ ] holds exactly one type or one value argument (7.6.2): [u32], |
| 7.4.4 | rule | 20 | #omitted_type_arguments | A call of a generic function may leave type arguments out. The ones it |
| 7.4.6 | rule | 3 | #no_pattern_type_arguments | Patterns take no type arguments. A pattern gets its types from the |
| 7.4.7 | rule | 15 | #settled_by_arguments | A type parameter that is not given is settled by the call's arguments, |
| 7.4.8 | rule | 24 | #unsettled_type_parameter | A type parameter that neither the arguments nor a functional |
| 7.4.9 | rule | 8 | #type_argument_conflicts | A given type argument and an argument that disagree are an error. Two |
| 7.4.10 | rule | 10 | #literal_argument_types | An unsuffixed literal argument takes its parameter's type only when |
| 7.4.11 | rule | 2 | #no_infinite_types | A type parameter cannot be settled as a type that contains it, such |
| 7.5 | header | 13 | #traits | traits |
| 7.5.1 | header | 14 | #trait_declarations | trait declarations |
| 7.5.1.2 | rule | 2 | #trait_header | In the header [Name T U...], Name is the new trait and T U... are its |
| 7.5.1.3 | rule | 4 | #trait_body | The body holds only methods, and each method has exactly one entry. |
| 7.5.1.4 | rule | 2 | #required_methods | name : <Method Type> is a required method: every impl must supply it |
| 7.5.1.5 | rule | 2 | #auto_implemented_methods | name = {fn ...} is an auto-implemented method: a method with a body, |
| 7.5.1.6 | rule | 3 | #auto_body_checked_once | An auto-implemented body is checked once, as if its fn began with a |
| 7.5.1.7 | rule | 7 | #trait_names | A trait's name is capitalized, like a type's (1.4.1). It may not be the |
| 7.5.1.8 | rule | 2 | #trait_not_a_type | A trait is not a type. It appears in a bound (7.5.4), in an impl's |
| 7.5.1.9 | rule | 4 | #empty_traits | A trait with no methods is allowed. It is useful with supertraits |
| 7.5.1.10 | rule | 13 | #trait_inputs | A trait may name its inputs: given after the header, then some of its |
| 7.5.1.11 | rule | 5 | #given_list | Each name after given is a parameter of the header, named once. given |
| 7.5.1.12 | rule | 3 | #given_before_with | With supertraits, given comes first, then with (7.5.5.1). |
| 7.5.1.13 | rule | 7 | #input_positions | In a trait's header, and in every impl header, bound or goal for the |
| 7.5.2 | header | 6 | #methods | methods |
| 7.5.2.1 | rule | 5 | #method_is_top_level | A trait's method is a top-level name of the trait's module. It belongs |
| 7.5.2.2 | rule | 3 | #method_is_generic | A method is a generic function. Its forall list is the trait's |
| 7.5.2.3 | rule | 10 | #trait_parameter_order | Declaration order is use order: a trait's parameters are given as |
| 7.5.2.4 | rule | 2 | #method_forall | A method may have a forall list of its own. Its type parameters come |
| 7.5.2.5 | rule | 5 | #unmentioned_trait_parameters | A method need not mention every parameter of its trait. The arguments |
| 7.5.2.6 | rule | 3 | #method_not_builtin_name | A method may not take a built-in or prelude name (4.1.7). So an |
| 7.5.2.7 | rule | 5 | #method_shadowing | A local binding that hides a method warns, like any top-level name |
| 7.5.2.8 | rule | 13 | #optional_parameters | A required method marks a parameter optional by writing = _ after its |
| 7.5.2.9 | rule | 3 | #optional_values_per_impl | The trait decides which parameters are optional, and each impl decides |
| 7.5.3 | header | 13 | #impls | impls |
| 7.5.3.1 | rule | 2 | #impl_header | impl implements a trait for the types in its header. The header is |
| 7.5.3.2 | rule | 4 | #impl_entries | Each entry is name = {fn ...}, and gives one of the trait's methods |
| 7.5.3.3 | rule | 8 | #impl_completeness | Every required method must have an entry. An auto-implemented method |
| 7.5.3.5 | rule | 3 | #impl_forall | An impl may begin with a forall list, written exactly as a function's |
| 7.5.3.6 | rule | 2 | #impl_parameters_in_header | Every type parameter of an impl must appear in its header. |
| 7.5.3.7 | rule | 6 | #impl_method_types | Each method's type must equal the trait's declared type, with the |
| 7.5.3.8 | rule | 5 | #function_types_in_impls | A function type may appear in a header, like any built-in type: |
| 7.5.3.9 | rule | 5 | #no_generic_function_headers | A function type with a forall list of its own, such as |
| 7.5.3.10 | rule | 9 | #covered_outputs | Every type parameter in an impl header's output positions (7.5.1.13) |
| 7.5.3.11 | rule | 4 | #impl_input_parameters | An impl's input parameters are the type parameters in its header's |
| 7.5.3.12 | rule | 8 | #impl_value_arguments | An impl header's input positions hold only literals and value |
| 7.5.4 | header | 15 | #bounds | bounds |
| 7.5.4.1 | rule | 7 | #bound_syntax | A bound is a full trait application, [Trait Type...], written like a |
| 7.5.4.2 | rule | 4 | #bound_names | A bound may name concrete types, and any type parameter in scope: its |
| 7.5.4.3 | rule | 6 | #only_functions_take_bounds | Only functions and impls take bounds. The header of a struct or enum |
| 7.5.4.4 | rule | 9 | #bounds_permit_calls | A generic body may call a trait's method on a type parameter only if |
| 7.5.4.5 | rule | 5 | #bounds_proved_at_call | At each call, the type arguments, given or settled (7.4), are put |
| 7.5.4.6 | rule | 5 | #bounds_prove_in_body | Inside a generic body, a goal over its type parameters is proved by |
| 7.5.4.7 | rule | 5 | #duplicate_bounds | Duplicate bounds are allowed: with [Shape T] [Shape T] means the same |
| 7.5.4.8 | rule | 3 | #no_generic_function_bounds | A function type with a forall list of its own cannot appear in a |
| 7.5.4.9 | rule | 5 | #bounds_settle_outputs | A function's bounds settle outputs (7.5.1.10) in the order they are |
| 7.5.4.10 | rule | 3 | #bound_value_arguments | A bound's value arguments are literals and value parameters, never |
| 7.5.5 | header | 10 | #supertraits | supertraits |
| 7.5.5.1 | rule | 4 | #supertrait_list | A trait may list supertraits after its header, and after its given |
| 7.5.5.2 | rule | 3 | #supertrait_bare_parameters | A supertrait bound names only the trait's own parameters, bare: |
| 7.5.5.3 | rule | 6 | #supertraits_required | Supertraits are required at the impl. An impl of a trait is an error |
| 7.5.5.4 | rule | 10 | #supertraits_implied | Supertraits are implied at the bound, transitively. A bound stands |
| 7.5.5.5 | rule | 2 | #supertrait_cycles | A trait that reaches itself by following supertraits is an error at |
| 7.5.5.6 | rule | 4 | #trait_aliases | A trait with supertraits and no methods (7.5.1.9) works as one name |
| 7.5.6 | header | 2 | #coherence | coherence |
| 7.5.6.1 | rule | 13 | #orphan_rule | The orphan rule: an impl with the header [Trait A1 ... An] may be |
| 7.5.6.2 | rule | 7 | #local_types | A type the module defines is a struct or enum declared in it, with any |
| 7.5.6.3 | rule | 16 | #no_overlap | Two impls of one trait may not overlap. They overlap when their |
| 7.5.6.4 | rule | 8 | #impl_search_scope | A module finds impls, and checks overlap, in itself and in every |
| 7.5.6.5 | rule | 5 | #bound_overlap_judgment | Whether the bounds of two impls could hold at once is judged by the |
| 7.5.6.6 | rule | 6 | #one_impl_per_inputs | Two impls with the same inputs always overlap. So a program holds at |
| 7.5.7 | header | 5 | #impl_lookup | impl lookup |
| 7.5.7.1 | rule | 16 | #bounds_must_not_grow | An impl's bounds must not grow. For each bound in an impl's forall |
| 7.5.7.2 | rule | 5 | #type_size | Size counts 1 for every type name and for every occurrence of a type |
| 7.5.7.3 | rule | 6 | #goal_stack | A lookup keeps a stack of the goals it is proving. A new goal whose |
| 7.5.7.4 | rule | 4 | #lookup_terminates | With rules 1 and 3, every lookup finishes. No goal in a lookup has |
| 7.5.7.5 | rule | 3 | #repeat_error_site | The repeat error appears where the goal is needed, which may be in |
| 7.5.7.6 | rule | 8 | #lookup_by_inputs | Lookup matches a goal against impl headers on their inputs |
| 7.5.8 | header | 5 | #latent_overlap | latent overlap |
| 7.5.8.1 | rule | 6 | #latent_overlap_warning | Two impls whose headers' inputs unify (7.5.6.3), and that are kept |
| 7.5.8.2 | rule | 4 | #latent_overlap_message | The warning names both impls, the types where their headers meet, and |
| 7.5.8.3 | rule | 3 | #latent_overlap_reporting | A module reports the warning for a pair of impls when both are in its |
| 7.5.8.5 | rule | 5 | #latent_overlap_silencing | Silencing, with lint commands (4.7): |
| 7.6 | header | 10 | #value_parameters | value parameters |
| 7.6.1 | header | 9 | #value_parameter_declaration | declaration |
| 7.6.1.1 | rule | 4 | #value_parameter_syntax | A type header (7.2), a forall list (7.3) or a trait header (7.5.1) may |
| 7.6.1.2 | rule | 4 | #value_parameter_kinds | The kinds are usize and bool. Any other type after : is an error. |
| 7.6.1.3 | rule | 2 | #value_parameter_naming | A value parameter is named in PascalCase (1.4.1). |
| 7.6.1.4 | rule | 2 | #mixed_parameter_order | Value and type parameters may be mixed in any order. Declaration order |
| 7.6.1.5 | rule | 3 | #value_parameter_not_value | A value parameter is not a value. It appears only in value arguments |
| 7.6.2 | header | 11 | #value_arguments | value arguments |
| 7.6.2.1 | rule | 5 | #value_argument_forms | A value argument fills a value parameter. It is written in [ ], like a |
| 7.6.2.2 | rule | 4 | #value_operators | The operators are fixed: |
| 7.6.2.3 | rule | 3 | #flat_operands | An operand is a literal or a value parameter, never an expression: |
| 7.6.2.6 | rule | 4 | #where_expressions_appear | An expression may appear in a type in a signature or a field, in a |
| 7.6.2.7 | rule | 4 | #parameter_kind_errors | A type where a value parameter is expected, a value where a type |
| 7.6.3 | header | 3 | #equal_value_arguments | equal value arguments |
| 7.6.3.1 | rule | 8 | #normal_form | Two value arguments are equal when their normal forms are the same. |
| 7.6.3.2 | rule | 6 | #nested_expressions_flatten | Filling in parameters can put one expression inside another: at a |
| 7.6.4 | header | 2 | #value_overflow | overflow and underflow |
| 7.6.4.1 | rule | 3 | #value_argument_fits_kind | A value argument whose value does not fit its kind is a compile |
| 7.6.4.2 | rule | 5 | #subtraction_needs_bound | In generic code, (- A B) is an error unless the facts in scope prove |
| 7.6.4.3 | rule | 3 | #no_subtraction_in_headers | A type header takes no bounds (7.5.4.3), so a field cannot use - on a |
| 7.6.4.4 | rule | 5 | #sum_overflow | + needs no bound. A sum that does not fit is an error at the call |
| 7.6.5 | header | 2 | #lt_and_le | Lt and Le |
| 7.6.5.1 | rule | 3 | #lt_le_meaning | [Lt A B] holds when A < B, and [Le A B] when A <= B. They are built-in |
| 7.6.5.2 | rule | 3 | #lt_le_built_in | The compiler decides them (7.6.6). They have no methods, and a program |
| 7.6.5.3 | rule | 3 | #no_equality_bound | There is no equality bound, and no Gt or Ge. Two numbers that must be |
| 7.6.5.4 | rule | 5 | #lt_le_supertraits | A trait may list Lt and Le as supertraits (7.5.5), over literals and |
| 7.6.5.5 | rule | 5 | #literal_bound | A bound with one literal has a preferred spelling: Lt for a lower |
| 7.6.6 | header | 7 | #bound_facts | what bounds prove |
| 7.6.6.1 | rule | 9 | #facts_in_scope | The facts in scope are the Lt and Le bounds of every forall list in |
| 7.6.6.2 | rule | 5 | #goals_at_call | At a call, the callee's Lt and Le bounds, with the call's value |
| 7.6.6.3 | rule | 3 | #runtime_tests_add_no_facts | A test at run time adds no fact. Both branches of an if are checked |
| 7.6.6.4 | rule | 2 | #contradictory_bounds | Bounds that rule 1 proves cannot all hold, such as [Lt N N], or |
| 7.6.6.5 | rule | 2 | #redundant_value_parameters | Bounds from which rule 1 derives that two parameters are equal, such |
| 7.6.6.6 | rule | 4 | #simplifiable_value | An expression that the facts in scope could simplify, such as |
| 7.6.6.7 | rule | 4 | #bounds_separate_impls | Two impls kept apart by Lt and Le bounds that rule 1 proves cannot |
| 8 | header | 7 | #builtins | built-ins |
| 8.1 | header | 4 | #builtin_functions_and_forms | functions and special forms |
| 8.1.1 | rule | 7 | #builtin_functions_are_values | A built-in that only takes input values and returns an output, with no |
| 8.1.2 | rule | 9 | #builtin_special_forms | The other built-ins are special forms: print, panic, assert, |
| 8.1.3 | rule | 22 | #operators_are_methods | A built-in function that works on several types, such as +, is the |
| 8.1.4 | rule | 5 | #list_array_not_values | list and array take any number of arguments, so neither has a single |
| 8.1.5 | rule | 2 | #cast_target_argument | The casts take their target type as a type argument: (as [i64] x) |
| 8.1.6 | rule | 2 | #operators_by_impl | A program cannot take a built-in name for a method of its own |
| 8.1.7 | rule | 10 | #value_of | value_of reads a value parameter (7.6): (value_of [N]) is N's value, |
| 8.2 | header | 7 | #arithmetic | arithmetic |
| 8.2.1 | rule | 11 | #arithmetic_operand_types | All operands have the same type, which is also the type of the result, |
| 8.2.2 | rule | 9 | #minus_and_neg | - always takes two arguments. Negation is neg. The signed integer |
| 8.2.3 | rule | 3 | #string_plus | + on two strings joins them. Whether that stays, or joining gets a |
| 8.2.4 | rule | 14 | #integer_division | / on integers gives an integer, by rule 1, rounded toward zero: |
| 8.2.5 | rule | 8 | #clamp | (clamp a b c) returns b if a < b, c if a > c, and a otherwise. When |
| 8.2.6 | rule | 9 | #zero_and_one | zero and one take no arguments, so their T is always given (7.4.8). |
| 8.2.7 | rule | 11 | #arithmetic_traits | All of these are methods of prelude traits (8.1.3, todo), one trait |
| 8.2.8 | rule | 12 | #integer_overflow | On the integer types, a result that does not fit the type panics with |
| 8.2.9 | rule | 11 | #pow | pow : [T u32 -> T], on every numerical type, raises a to a whole |
| 8.3 | header | 3 | #comparison | comparison |
| 8.3.1 | rule | 4 | #comparison_operand_types | Both operands have the same type, and the result is a bool. |
| 8.3.2 | rule | 20 | #equality | == is the method of PartialEq (rule 5), and works on the types that |
| 8.3.3 | rule | 8 | #nan_comparison | NaN is not equal to NaN, and every ordering comparison that involves |
| 8.3.4 | rule | 7 | #ordering_numerical_only | <, >, <= and >= work on numerical types only. Whether string, char |
| 8.3.5 | rule | 9 | #comparison_traits | These are methods of prelude traits (8.1.3, todo). The working design |
| 8.3.6 | rule | 7 | #bineq | bineq compares the binary representations of two values: the |
| 8.4 | header | 1 | #boolean_logic | boolean logic |
| 8.4.1 | rule | 6 | #boolean_operands | The operands and the result are bools. |
| 8.4.2 | rule | 3 | #eager_logic | and, or and xor are eager. As functions (8.1.1), they evaluate both |
| 8.4.3 | rule | 2 | #logic_not_methods | These are plain functions on bool, not trait methods (8.1.3), so they |
| 8.5 | header | 1 | #bitwise | bitwise |
| 8.5.1 | rule | 9 | #bitwise_stack_types | These work on all stack types, which include the fixed-size integer |
| 8.5.2 | rule | 3 | #shift_amount | n defaults to 1 in shl and shr. n is written as a u32 in their |
| 8.5.3 | rule | 4 | #bits_trait | These are methods of a prelude trait (8.1.3, todo), with the working |
| 8.6 | header | 10 | #casting | casting and conversion |
| 8.6.1 | rule | 8 | #casts_are_methods | The casts are the only way to change a value's type (3.1.3). Each cast |
| 8.6.2 | rule | 14 | #as_widens | as only compiles when the target type is wider than the value's type, |
| 8.6.3 | rule | 7 | #try_as | try_as returns Option.None when the value does not fit the target type. |
| 8.6.4 | rule | 9 | #wrap | wrap wraps around on overflow. It is native for numerical types. Its |
| 8.6.5 | rule | 9 | #parse | parse reads a string as a value of the target type. It returns |
| 8.6.6 | rule | 16 | #to_string | to_string turns a value into display text, the text a program shows |
| 8.6.7 | rule | 9 | #widen_impls | Widen has one impl for each pair that rule 2 calls wider, and an |
| 8.6.8 | rule | 4 | #cast_traits | The traits are prelude traits (8.1.3, todo). Widen and ToString |
| 8.6.9 | rule | 10 | #parse_error | ParseError is a built-in enum, defined as if by: |
| 8.7 | header | 4 | #list_array_builtins | lists and arrays |
| 8.7.1 | header | 4 | #list_builtin | list |
| 8.7.1.1 | rule | 3 | #list_returns_arguments | list returns a list of its arguments, in order. |
| 8.7.1.2 | rule | 5 | #list_variadic | list takes any number of arguments. It cannot be passed as a value |
| 8.7.1.3 | rule | 6 | #empty_list | (list [T]) is an empty [List T]. With no arguments, list needs its type |
| 8.7.1.4 | rule | 3 | #list_special_builtin | list is a special built-in: neither a trait method nor a generic |
| 8.7.2 | header | 10 | #get | get |
| 8.7.2.1 | rule | 4 | #get_returns_option | get returns (Option.Some [T] value = x) when x is the item at the |
| 8.7.2.2 | rule | 3 | #get_runtime_index | The index can be any usize value, not just a literal (compare 3.4.2 |
| 8.7.2.3 | rule | 6 | #get_trait | get is the method of the prelude trait Get, declared as if by: |
| 8.7.2.4 | rule | 3 | #get_only_runtime_read | get is the only read that takes an index known only at run time. |
| 8.7.3 | header | 3 | #array_builtin | array |
| 8.7.3.1 | rule | 2 | #array_returns_arguments | array returns an array of its arguments, in order (3.5). N is the |
| 8.7.3.2 | rule | 4 | #array_like_list | array works as list does (8.7.1.2 to 8.7.1.4): it takes any number of |
| 8.7.3.3 | rule | 2 | #array_length_from_count | An annotation never settles T or N (7.4.7). N always comes from the |
| 8.7.4 | header | 1 | #fill_and_build | fill and build |
| 8.7.4.1 | rule | 3 | #fill | fill returns an array of N copies of its value. Its type is |
| 8.7.4.2 | rule | 2 | #build | build calls f with each index from 0 up to N - 1, in order, and |
| 8.7.4.3 | rule | 2 | #built_array_length | N may be a literal, a value parameter or one expression (7.6.2), so |
| 8.7.5 | header | 2 | #to_list_to_array | to_list and to_array |
| 8.7.5.1 | rule | 2 | #to_list | to_list returns a list of an array's items, in order. Its type is |
| 8.7.5.2 | rule | 3 | #to_array | to_array returns the list's items as an array when the list has |
| 8.7.6 | header | 3 | #head_rest_append | head, rest and append |
| 8.7.6.1 | rule | 5 | #head_and_rest | head returns an array's first item, and rest the array without it. |
| 8.7.6.2 | rule | 2 | #append | append returns the items of its first array, then those of its |
| 8.7.7 | header | 5 | #take_drop_split | take, drop and split |
| 8.7.7.1 | rule | 3 | #take_and_drop | take returns the first N items of an array of N + M items, and drop |
| 8.7.7.2 | rule | 4 | #take_drop_lengths | The input's length is an expression, which never settles N or M |
| 8.7.7.3 | rule | 3 | #split | split returns both parts at once, as a pair (3.9): first the first N |
| 8.7.8 | header | 3 | #at_set_set_at | at, set and set_at |
| 8.7.8.1 | rule | 4 | #at | at returns item I, where I is a value argument. Its type is |
| 8.7.8.2 | rule | 2 | #set_returns_new_array | Values are immutable (4.1.1), so set and set_at return a new array: |
| 8.7.8.3 | rule | 3 | #set | set takes an index known only at run time. It returns the new array |
| 8.7.8.4 | rule | 2 | #set_at | set_at takes its index as a value argument, under [Lt I N], so it |
| 8.7.9 | header | 5 | #map_fold_zip | map, fold and zip |
| 8.7.9.1 | rule | 3 | #map_items | map calls f on each item, in order, and returns the results in a |
| 8.7.9.2 | rule | 2 | #fold | fold calls step with the value so far, starting from init, and each |
| 8.7.9.3 | rule | 4 | #zip | zip calls f on the two items at each index of two containers, and |
| 8.7.9.4 | rule | 2 | #map_fold_zip_traits | They are the methods of prelude traits, declared as if by: |
| 8.8 | header | 7 | #box_builtins | boxes |
| 8.8.1 | rule | 3 | #box_function | box puts a value on the heap and returns a [Box T] that refers to it |
| 8.8.2 | rule | 9 | #unbox | unbox returns the value inside a box. Anything in the value that is |
| 8.8.3 | rule | 2 | #box_plain_generic | box is a plain generic function, not a trait method, so its type |
| 8.8.5 | rule | 2 | #box_copy_shares | Copying a box, by binding it, passing it or copying a field with |
| 8.8.6 | rule | 2 | #box_identity_hidden | A box's identity cannot be observed: no operation tells whether two |
| 8.9 | header | 11 | #output_and_failure | output and failure |
| 8.9.1 | rule | 4 | #print | print writes its string to the console, then a newline. It only takes |
| 8.9.2 | rule | 4 | #panic | panic stops the program with its message, which defaults to "panic". It |
| 8.9.3 | rule | 5 | #assert | assert does nothing when its condition is true. When it is false, it |
| 8.9.4 | rule | 6 | #debug | debug writes a value of any type to standard error: its canonical text |
| 8.9.5 | rule | 4 | #debug_test_only | debug is an anti-pattern outside of debugging. It is test-only |
| 8.9.6 | rule | 12 | #assert_eq | assert_eq compares its two values, which have the same type, by their |
| 8.9.7 | rule | 2 | #assert_eq_test_only | assert_eq is a testing tool, so it is test-only (9.9.2): outside test |
| 8.9.8 | rule | 3 | #prefer_assert | When the type of assert_eq's values has == (8.3.2), assert_eq warns |
| 8.10 | header | 12 | #canonical_text | canonical text |
| 8.10.1 | header | 9 | #canonical_and_magic | Canonical and magic |
| 8.10.1.2 | rule | 3 | #magic | A type with no Canonical impl gets magic stringification, or magic: |
| 8.10.1.3 | rule | 2 | #magic_per_part | Each part of a value uses its own type's impl, and magic where it has |
| 8.10.1.4 | rule | 4 | #builtin_canonical_impls | The built-in impls cover the numbers, bool, char, string and Unit, |
| 8.10.1.5 | rule | 6 | #generic_canonical_text | In a generic body, a value of T, or one that holds a T however |
| 8.10.1.6 | rule | 4 | #magic_string | In a dev build (9.9.1), each place that uses magic outside test |
| 8.10.1.7 | rule | 5 | #canonical_follows_equality | law: canonical text follows the type's equality. Values equal by its |
| 8.10.2 | header | 3 | #value_text | the text of values |
| 8.10.2.1 | rule | 3 | #number_text | A number has no type suffix: 5_u8 gives 5. |
| 8.10.2.2 | rule | 7 | #float_text | A float gives the shortest text that reads back as the same value, so |
| 8.10.2.4 | rule | 4 | #string_and_char_text | A string or char is written as its literal (1.3.3, 1.3.4). Only \\, |
| 8.10.2.5 | rule | 12 | #constructed_value_text | A struct, a variant, a list, an array and a box are written in one |
| 8.10.2.6 | rule | 7 | #full_paths | Every name of a program's type or value is written with its module's |
| 8.10.2.7 | rule | 2 | #text_shows_everything | Canonical text shows everything. A value of a type private to another |
| 8.10.2.8 | rule | 3 | #pending_type_text | The text of a Map (11.3.3) and of a struct with no fields (11.3.4) is |
| 8.10.2.9 | rule | 2 | #fancy_string_text | A fancy string (5.1.2), though a function, is written as its backtick |
| 8.10.2.10 | rule | 2 | #value_argument_text | A value argument is written in its normal form (7.6.3.1), so |
| 8.10.3 | header | 4 | #function_text | the text of functions |
| 8.10.3.1 | rule | 3 | #function_text_form | A function value's text is <fn, its path (rules 2 to 8), one [...] |
| 8.10.3.2 | rule | 3 | #function_path | The path is the module's full path (8.10.2.6), then the names of the |
| 8.10.3.3 | rule | 4 | #define_fn_path | A fn literal that is a define's value has the define's path, named or |
| 8.10.3.4 | rule | 2 | #same_name_positions | When several named fns directly under one path share a name, as in |
| 8.10.3.5 | rule | 3 | #default_fn_path | A fn written in a default value adds the name of the field or |
| 8.10.3.6 | rule | 2 | #example_fn_path | The items of a doc example take the documented module's path, as if |
| 8.10.3.7 | rule | 5 | #builtin_function_text | A built-in function has no path: <fn + [u32 u32 -> u32]>. A trait's |
| 8.10.3.8 | rule | 3 | #text_describes_value | The text describes the value, not the name it was reached through: |
| 8.10.3.9 | rule | 3 | #capture_text | Captures are sorted by name, and each is written like any value |
| 8.10.3.11 | rule | 4 | #function_canonical_impl | Every function type has a built-in Canonical impl, generic function |
| 8.10.3.12 | rule | 5 | #unnamed_test_fn | A written returns: text that names a closure by its position, fn.N, |
| 8.10.4 | header | 5 | #canonical_layout | layout |
| 8.10.4.2 | rule | 2 | #no_line_width | There is no line width. A form that holds no other form stays on one |
| 8.10.4.3 | rule | 2 | #spread_fn_layout | A spread <fn ...> keeps <fn, the path, the type arguments and the |
| 8.10.4.4 | rule | 3 | #fn_text_spacing | <fn is written together, and > has no space before it. The :: and = |
| 8.10.5 | header | 2 | #canonical_of | canonical_of |
| 8.10.5.1 | rule | 3 | #canonical_of_magic | canonical_of gives the magic text of its value, ignoring the |
| 8.10.5.2 | rule | 2 | #canonical_of_purpose | It is for a hand-written Canonical impl that keeps magic's form for |
| 8.10.5.3 | rule | 3 | #canonical_of_test_only | Every call is a magic use and a test-only use (9.9.2). Inside a |
| 9 | header | 1 | #programs | programs |
| 9.1 | header | 4 | #main | main |
| 9.1.1 | rule | 3 | #main_type | Every program defines main, a function of type [-> Unit]. Running the |
| 9.1.2 | rule | 4 | #exit_codes | When main returns, the program exits with code 0. A panic that ends |
| 9.2 | header | 2 | #memory | memory |
| 9.2.1 | rule | 2 | #reference_counting | Memory is managed by reference counting, which programs never see. |
| 9.2.2 | rule | 6 | #lifetime_by_reference | A value stays alive while anything refers to it. A function value |
| 9.2.3 | rule | 7 | #acyclic_values | Values are acyclic. A value can only refer to values that existed |
| 9.2.4 | rule | 5 | #no_hidden_cycles | Two things that look like cycles are not. A named fn's name is |
| 9.2.5 | rule | 3 | #box_allocation | box (8.8) makes one heap allocation that holds a T, counted like |
| 9.2.6 | rule | 2 | #box_reuse | When a box is not used again, a new box built from its contents is |
| 9.3 | header | 1 | #modules | modules and files |
| 9.3.1 | rule | 2 | #file_is_module | Each .tsc file is exactly one module. |
| 9.3.2 | rule | 6 | #module_path | A module's path is its file path from the project root, without .tsc, |
| 9.3.3 | rule | 3 | #directory_namespace | A directory is only a namespace. It is not a module, and has no file of |
| 9.3.4 | rule | 4 | #path_segments_snake_case | Every segment of a path is snake_case (1.4). Breaking this is a |
| 9.3.5 | rule | 3 | #entry_module | The file that defines main (9.1) is the entry module. It sits at the |
| 9.4 | header | 11 | #mod | mod |
| 9.4.2 | rule | 2 | #root_paths | A path always starts at the project root. There are no relative paths. |
| 9.4.3 | rule | 2 | #default_prefix | (mod a::b::c) binds the prefix c, the path's last segment. It is the |
| 9.4.4 | rule | 4 | #suffix_prefix | (mod b::c = a::b::c) binds the prefix b::c instead. The left side must |
| 9.4.5 | rule | 3 | #explicit_default_prefix | Writing the default prefix out, as in (mod c = a::b::c), is a warning |
| 9.4.6 | rule | 6 | #prefix_qualified_access | Every item the module exports (9.6) is reachable as prefix::item in the |
| 9.4.7 | rule | 2 | #prefix_not_value | A prefix is not a value. It can only appear on the left of ::. |
| 9.4.8 | rule | 2 | #duplicate_imports | Two mod forms that bind the same prefix are an error, and so is |
| 9.4.9 | rule | 5 | #prefix_name_clashes | A prefix may not have the name of a define, struct, enum, type alias, |
| 9.5 | header | 3 | #module_visibility | visibility of modules |
| 9.5.1 | rule | 5 | #internal_modules | A module whose path contains the segment internal can only be imported |
| 9.5.2 | rule | 2 | #nested_internal | If a path contains internal more than once, rule 1 applies to each one. |
| 9.5.3 | rule | 4 | #no_sibling_imports | A module cannot import a module in its own directory (a sibling). Code |
| 9.5.4 | rule | 4 | #import_cycles | An import cycle, where a module reaches itself by following mod forms, |
| 9.5.5 | rule | 2 | #modules_in_directories | Because of 3, the entry module cannot import other files at the project |
| 9.6 | header | 7 | #export | export |
| 9.6.1 | rule | 3 | #export_anywhere | export may appear anywhere in the file, any number of times. |
| 9.6.2 | rule | 4 | #exportable_names | Each identifier must name a define, struct, enum, type alias or trait |
| 9.6.3 | rule | 6 | #export_includes_parts | Exporting a struct exports its type, constructor and fields. Exporting |
| 9.6.4 | rule | 3 | #private_by_default | A name that is not exported is private. Reaching it through :: is an |
| 9.6.5 | rule | 2 | #export_once | Exporting a name twice, in one form or across forms, is an error. |
| 9.6.6 | rule | 7 | #private_in_public | Private in public: an exported item may not mention a private type, |
| 9.6.7 | rule | 4 | #impl_visibility | An impl has no visibility of its own, and is never exported. It is |
| 9.7 | header | 2 | #sugar | sugar |
| 9.7.1 | rule | 2 | #builtin_sugar | All syntactic sugar, such as for (5.10) and fancy strings (5.1.2), is |
| 9.8 | header | 5 | #tests | tests |
| 9.8.1 | rule | 8 | #tsc_test | tsc test runs every doc example in the project (4.6.6). tsc test |
| 9.8.5 | rule | 3 | #failed_example_report | A failing example is reported at its failing line, with the outcome |
| 9.8.7 | rule | 4 | #canonical_text_checks | While examples run, every string that a Canonical impl returns |
| 9.9 | header | 2 | #builds | builds |
| 9.9.1 | rule | 3 | #dev_and_release | tsc build compiles a program as a dev build. tsc build --release |
| 9.9.2 | rule | 7 | #test_only_uses | The test-only uses are a call of debug, assert_eq or canonical_of, and |
| 9.9.3 | rule | 7 | #test_context | Test context is the code of doc examples (4.6.6) and the bodies of |
| 9.9.4 | rule | 13 | #release_only_error | Outside test context, a test-only use is an error in a release build |
| 10 | header | 5 | #example_programs | example programs |
| 10.1 | header | 1 | #fizzbuzz | fizzbuzz |
| 10.2 | header | 1 | #summing_a_list | summing a list |
| 10.3 | header | 1 | #shapes | shapes |
| 10.4 | header | 1 | #parsing_with_result | parsing with Result |
| 10.5 | header | 1 | #functions_as_values | functions as values |
| 11 | header | 7 | #open_questions | open questions |
| 11.1 | header | 2 | #open_lexical | lexical |
| 11.1.1 | rule | 10 | #open_error_categories | Doc examples and tests (4.6.6, 9.8). Open: |
| 11.1.2 | rule | 3 | #open_long_identifier | The lint long_identifier (1.4.5). Its name and its limit of 30 |
| 11.2 | header | 3 | #open_grammar | grammar |
| 11.3 | header | 2 | #open_types | types |
| 11.3.1 | rule | 5 | #open_bits_types | Which types implement the bitwise trait, Bits (8.5.3)? Today the rule |
| 11.3.2 | rule | 4 | #open_char_ordering | Can chars be compared with <? (char is not numerical: 1.3.3.4.) |
| 11.3.3 | rule | 5 | #open_map | How is a [Map K V] built, read and matched? (todo) Its canonical text |
| 11.3.4 | rule | 3 | #open_empty_struct | Is a struct with no fields allowed, such as (struct Empty)? If so, it |
| 11.3.6 | rule | 2 | #open_function_defaults | Should a function value keep its defaults in its type when it is |
| 11.3.7 | rule | 3 | #open_value_kinds | Should value parameters have other kinds than usize and bool |
| 11.3.8 | rule | 2 | #open_bound_branches | Should a branch be chosen at compile time by whether a bound holds, |
| 11.4 | header | 2 | #open_declarations | declarations |
| 11.5 | header | 2 | #open_expressions | expressions |
| 11.5.1 | rule | 2 | #open_float_from_integer | Can an unsuffixed integer literal take a float type from where it is |
| 11.5.4 | rule | 4 | #open_number_literals | Refine the number literal rules (1.3.1, 5.1.1). (todo) |
| 11.6 | header | 2 | #open_patterns | patterns |
| 11.7 | header | 4 | #open_generics_builtins | generics and built-ins |
| 11.7.1 | rule | 1 | #open_structural_equality | Should a program's struct or enum get a structural == without writing |
| 11.7.2 | rule | 4 | #open_widen_pairs | Which pairs have a Widen impl (8.6.7)? Is i32 to f64 wider? i64 to |
| 11.7.3 | rule | 4 | #open_to_string_text | What text does to_string produce for containers, a box and a pair |
| 11.7.4 | rule | 6 | #open_list_operations | Which list operations exist: len, push, filter, set? (len is used |
| 11.7.6 | rule | 3 | #open_variadic_functions | Are variadic functions allowed? Will the useer be allowed to define their own? |
| 11.7.7 | rule | 18 | #open_prelude_traits | The prelude's traits. (todo) Section 7.5 defines how traits work. The |
| 11.7.8 | rule | 7 | #open_automatic_impls | Automatic impls. (todo) == (8.3.2) and to_string (8.6.6) work only on |
| 11.7.9 | rule | 3 | #open_diagnostic_wording | The wording of the new errors and warnings: |
| 11.7.10 | rule | 2 | #open_function_impls | One impl over a function type covers one number of parameters |
| 11.7.11 | rule | 2 | #open_structural_cycles | (later) Should a repeated goal succeed when the cycle follows the |
| 11.7.12 | rule | 5 | #open_inference_sugar | (later) Sugar. Today everything the arguments cannot settle is |
| 11.7.13 | rule | 2 | #open_indirection_rule | The indirection list of 3.8.4 is written out. It should become a |
| 11.7.14 | rule | 2 | #open_panicking_read | Should lists and arrays have a read beside get (8.7.2.4) that panics |
| 11.8 | header | 2 | #open_programs | programs |
| 11.8.1 | rule | 3 | #open_input_output | Input and output beyond print, such as reading input or files. (old |
| 11.8.2 | rule | 2 | #open_arguments_exit_codes | Command-line arguments, and a way for a program to choose its own |
| 11.8.4 | rule | 17 | #open_macros | Macros, so programs can define their own sugar. (old notes: "macros |
| 11.8.5 | rule | 8 | #open_standard_library | The standard library. (todo) Settled: a small unqualified prelude, |
| 11.8.7 | rule | 3 | #open_project_root | How does the compiler find the entry module, and where is the root of |
| 11.8.8 | rule | 3 | #open_linting | Linting (4.7). Open: |
| 11.9 | header | 5 | #open_hypothetical_examples | hypothetical examples |
