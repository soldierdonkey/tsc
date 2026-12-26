//! The type pass: the spec's `type:` and `error:` examples under
//! `#literal_types` and `#type_arguments`, each test naming the ids it
//! checks. An example's top-level expression or let is written as a
//! define here, and its error is checked by line and category; the wording
//! of a report is open (`#open_error_categories`).

mod common;

use common::{MAIN, follows, typed, typed_files};

fn assert_errors(t: &common::Typed, want: &[&str]) {
    assert_eq!(t.errors, want, "\n{}", t.reports.join("\n"));
}

// ---- #literal_types ----

#[test]
fn a_written_type_reaches_a_literal() {
    // #literal_takes_written_type
    let t = typed(
        "(define small : u8 = 200)\n\
         (define a = (+ [u8] small 1))\n\
         (define b = (get (list 4 5) 1))\n\
         (define ratio : f32 = 0.5)\n\
         (define chosen : u8 = (if true 1 2))\n\
         (define wide = {fn |-> u64| 7})\n\
         (define huge : ubig = 100000000000000000000)",
    );
    assert_errors(&t, &[]);
    assert_eq!(t.ty("small"), "u8");
    assert_eq!(t.ty("a"), "u8");
    assert_eq!(t.ty("b"), "[Option i32]");
    assert_eq!(t.ty("ratio"), "f32");
    assert_eq!(t.ty("chosen"), "u8");
    assert_eq!(t.ty("wide"), "[-> u64]");
    assert_eq!(t.ty("huge"), "ubig");
}

#[test]
fn a_suffix_gives_the_type() {
    // #suffix_gives_type
    let t = typed(
        "(define small : u8 = 200)\n\
         (define a = (+ small 1_u8))\n\
         (define b = 100000000000000000000_i128)\n\
         (define c = 42_u8)",
    );
    assert_errors(&t, &[]);
    assert_eq!(t.ty("a"), "u8");
    assert_eq!(t.ty("b"), "i128");
    assert_eq!(t.ty("c"), "u8");
}

#[test]
fn an_unwritten_literal_takes_its_default() {
    // #default_literal_types
    let t = typed(
        "(define small : u8 = 200)\n\
         (define a = (+ small 1))\n\
         (define b = 42)\n\
         (define c = 3000000000)\n\
         (define d = 100000000000000000000)\n\
         (define e = 2.5)",
    );
    assert_errors(&t, &["2 type_mismatch", "5 literal"]);
    assert_eq!(
        t.reports[0],
        "src/main.tsc:2: error (type_mismatch): T is u8 from small but i32 from 1"
    );
    assert_eq!(t.ty("b"), "i32");
    assert_eq!(t.ty("c"), "i64");
    assert_eq!(t.ty("e"), "f64");
}

#[test]
fn a_float_literal_stays_a_float() {
    // #float_literals_stay_float
    let t = typed("(define tiny : u8 = 2.5)");
    assert_errors(&t, &["1 type_mismatch"]);
}

#[test]
fn a_literal_is_never_a_type_parameter() {
    // #literals_not_generic
    let t = typed("(define f = {fn [forall T] |x : T -> T| 0})");
    assert_errors(&t, &["1 type_mismatch"]);
}

#[test]
fn a_literal_must_fit_its_type() {
    // #literal_fits_type, #size_types_checked_at_32
    let t = typed(
        "(define a : u8 = 300)\n\
         (define b = 300_u8)\n\
         (define c = -1_u8)\n\
         (define d = -0x80_i8)\n\
         (define e = 4294967295_usize)\n\
         (define f = 4294967296_usize)\n\
         (define g = 1e400_f64)\n\
         (define h = 1e400_f128)\n\
         (define i = 340282366920938463463374607431768211455_u128)\n\
         (define j = 340282366920938463463374607431768211456_u128)",
    );
    assert_errors(
        &t,
        &[
            "1 literal",
            "2 literal",
            "3 literal",
            "6 literal",
            "7 literal",
            "10 literal",
        ],
    );
    assert_eq!(t.ty("d"), "i8");
    assert_eq!(t.ty("h"), "f128");
}

// ---- #type_arguments ----

const FIRST_OR: &str = "(define first_or = {fn [forall T] |xs : [List T] fallback : T -> T|
    (match (get xs 0)
        (Option.Some value = first) => first
        (Option.None)               => fallback)})
(define numbers : [List i32] = (list 1 2 3))
";

#[test]
fn type_arguments_fill_the_forall_list_in_order() {
    // #type_argument_order, #type_arguments_in_calls, #forall_in_type
    let t = typed(&format!(
        "{FIRST_OR}(define a = (first_or [i32] numbers 0))\n\
         (define b = first_or [i32])\n\
         (define c = (first_or [string] (list [string]) \"none\"))"
    ));
    assert_errors(&t, &[]);
    assert_eq!(t.ty("first_or"), "[[forall T] [List T] T -> T]");
    assert_eq!(t.ty("a"), "i32");
    assert_eq!(t.ty("b"), "[[List i32] i32 -> i32]");
    assert_eq!(t.ty("c"), "string");
}

#[test]
fn a_generic_type_is_written_with_kinds_and_sorted_operands() {
    // #value_parameter_syntax, #forall_bounds, #normal_form: names in
    // alphabetical order, whatever order declared them
    let t = typed(
        "(define total = {fn [forall (N : usize) (M : usize)]
            |a : [Array u8 N] b : [Array u8 M] -> [Array u8 (+ N M 1)]|
            (fill [(+ N M 1)] 0_u8)})\n\
         (struct [Flags (B : bool)] |n : u8|)\n\
         (define flags = {fn [forall T (B : bool) (A : bool) with [Canonical T]]
            |x : T -> [Flags (and B A)]| (Flags [(and B A)] n = 1)})",
    );
    assert_errors(&t, &[]);
    assert_eq!(
        t.ty("total"),
        "[[forall (N : usize) (M : usize)] [Array u8 N] [Array u8 M] -> [Array u8 (+ 1 M N)]]"
    );
    assert_eq!(
        t.ty("flags"),
        "[[forall T (B : bool) (A : bool) with [Canonical T]] T -> [Flags (and A B)]]"
    );
}

#[test]
fn the_arguments_settle_the_rest() {
    // #omitted_type_arguments, #literal_argument_types
    let t = typed(
        "(struct [Couple A B] |first : A second : B|)\n\
         (define pair_up = {fn [forall A B] |a : A b : B -> [Couple A B]| (Couple [A] [B] first = a second = b)})\n\
         (define a = (pair_up [i32] [string] 1 \"one\"))\n\
         (define b = (pair_up 1 \"one\"))\n\
         (define c = (pair_up [i64] 1 \"one\"))\n\
         (define x : u32 = 7)\n\
         (define d = (+ x x))\n\
         (define e = (+ x 1_u32))\n\
         (define f = (+ [u32] x 1))\n\
         (define g = (as [i64] x))\n\
         (define h = (as [i64] [u32] x))",
    );
    assert_errors(&t, &[]);
    assert_eq!(t.ty("a"), "[Couple i32 string]");
    assert_eq!(t.ty("b"), "[Couple i32 string]");
    assert_eq!(t.ty("c"), "[Couple i64 string]");
    assert_eq!(t.ty("d"), "u32");
    assert_eq!(t.ty("f"), "u32");
    assert_eq!(t.ty("g"), "i64");
    assert_eq!(t.ty("h"), "i64");
}

#[test]
fn too_many_type_arguments_are_an_error() {
    // #omitted_type_arguments, #one_argument_per_bracket
    let t = typed(
        "(struct [Couple A B] |first : A second : B|)\n\
         (define pair_up = {fn [forall A B] |a : A b : B -> [Couple A B]| (Couple [A] [B] first = a second = b)})\n\
         (define a = (pair_up [i32] [string] [bool] 1 \"one\"))\n\
         (define b = (pair_up [i32 string] 1 \"one\"))",
    );
    assert_errors(&t, &["3 type", "4 type"]);
    assert_eq!(
        t.reports[0],
        "src/main.tsc:3: error (type): pair_up takes two type arguments"
    );
}

/// Where a type may be written, one place on a line, with `$` for the type u8.
const TYPE_PLACES: &str = "\
(define ann : $ = 1)
(define let_ann = {fn |-> Unit| (do (let x : $ = 1) (debug x))})
(define let_inner = {fn |-> Unit| (do (let x : [List $] = (list [u8] 1)) (debug x))})
(define param = {fn |x : $ -> Unit| ()})
(define param_default = {fn |x : $ = 1 -> Unit| ()})
(define called = {fn |-> u8| ({fn |x : $ -> u8| x} 1)})
(define output = {fn |-> $| 1})
(define looped = (loop |i : $ = 0 -> u8| (if (> i 3_u8) i (recur (+ i 1_u8)))))
(struct Field |a : $|)
(struct [Generic T] |a : $ b : T|)
(enum Kinds One |a : $| Two)
(type Alias = $)
(type [Paired T] = [Pair $ T])
(define argument = {fn |x : [Option $] -> Unit| ()})
(define items = {fn |x : [Array $ 2] -> Unit| ()})
(define fn_param = {fn |g : [$ -> Unit] -> Unit| ()})
(define fn_output = {fn |g : [-> $] -> Unit| ()})
(type GenericFn = [[forall T] T $ -> T])
(define bound = {fn [forall T with [Widen T $]] |x : T -> Unit| ()})
(type AliasBound = [[forall T with [Widen T $]] T -> T])
(impl [A $] a = {fn |x : u8 -> u8| x})
(impl [B [List $]] b = {fn |x : [List u8] -> u8| 1})
(impl [C u8] c = {fn |x : $ -> u8| x})
(trait [D T] d : [T -> $])
(trait [E T] e = {fn |x : T -> $| 1})
(define in_argument = {fn |-> Unit| (debug (list [List $]))})
";

/// What the places use, on one line.
const TYPE_PLACES_USE: &str = "(trait [A T] a : [T -> u8]) \
    (trait [B T] b : [T -> u8]) (trait [C T] c : [T -> u8]) (type [Id T] = T)\n";

/// The same for a type argument, with `$` for u8 in the brackets of a call.
const ARGUMENT_PLACES: &str = "\
(define items = {fn |-> Unit| (debug (list [$] 1))})
(define function = + [$])
(define constructor = Option.Some [$])
(define variant = {fn |-> Unit| (debug (Option.None [$]))})
(define accessor = {fn |p : [Pair u8 i32] -> Unit| (debug (Pair.first [$] p))})
(define cast = {fn |-> Unit| (debug (as [$] 1_u8))})
(define parsed = {fn |-> Unit| (debug (parse [$] \"1\"))})
";

/// Checks that `right` for `$` in the places has no report, and each of `wrong`
/// one report in each place, with one message.
fn assert_in_each(places: &str, right: &str, wrong: &[&str], message: &str) {
    let with = |ty: &str| {
        let mut t = typed(&format!("{TYPE_PLACES_USE}{}", places.replace('$', ty)));
        let line = |r: &String| r.split(':').nth(1).and_then(|n| n.parse::<usize>().ok());
        t.reports.sort_by_key(line);
        t.reports
    };
    assert_eq!(with(right), [""; 0], "{right}");
    for ty in wrong {
        let want: Vec<String> = (0..places.lines().count())
            .map(|i| format!("src/main.tsc:{}: error (type): {message}", i + 2))
            .collect();
        assert_eq!(with(ty), want, "{ty}");
    }
}

#[test]
fn a_type_that_takes_no_arguments_has_no_brackets() {
    // #no_bracketed_names: one report for each, and nothing follows from it
    for (places, write) in [(TYPE_PLACES, "u8"), (ARGUMENT_PLACES, "[u8]")] {
        let message = format!("u8 takes no type arguments; write {write}");
        assert_in_each(places, "u8", &["[u8]", "[[u8]]"], &message);
    }
    // a struct, an enum, an alias, a type parameter and a value's kind too, and
    // the whole of two pairs of brackets is one mistake
    let items = "(struct S |a : u8|) (enum E A B) (type B = u8) (type F = [u8 -> u8]) \
                 (type [G T] = [List T]) (trait [Show T] show : [T -> u8])\n";
    for (text, name) in [
        ("(define f = {fn |x : [S] -> u8| x.a})", "S"),
        ("(define f = {fn |x : [List [[E]]] -> Unit| ()})", "E"),
        ("(define x : [B] = 1)", "B"),
        ("(define f : [F] = {fn |x : u8 -> u8| x})", "F"),
        (
            "(type M = [-> Unit]) (define main : [M] = {fn |-> Unit| ()})",
            "M",
        ),
        ("(define f = {fn |-> [Unit]| ()})", "Unit"),
        ("(define f = {fn |-> [Never]| (panic)})", "Never"),
        ("(define x : [ParseError] = (panic))", "ParseError"),
        // the call settles T still
        (
            "(define f = {fn [forall T] |x : [T] -> T| x}) (define a : i32 = (f 1))",
            "T",
        ),
        ("(struct [Q T] |a : [T]|) (define q = (Q a = 1))", "T"),
        (
            "(type [Q T] = [T]) (define x : [Q u8] = 1) (define y : [Q bool] = true)",
            "T",
        ),
        ("(trait [Q T] with [Show [T]])", "T"),
        ("(trait [Q T] q : [[T] -> u8])", "T"),
        (
            "(impl [forall T] [Show [G [T]]] show = {fn |x : [List T] -> u8| 1})",
            "T",
        ),
        (
            "(define f = {fn [forall (N : [usize])] |x : [Array u8 N] -> Unit| ()})",
            "usize",
        ),
        ("(struct [Q (N : [[bool]])] |x : u8|)", "bool"),
        // its error stands for the type, so a use has no second one
        (
            "(type Q = [u8]) (define x : Q = 1) (define y : [List Q] = (list x))",
            "u8",
        ),
    ] {
        let t = typed(&format!("{items}{text}"));
        let want =
            format!("src/main.tsc:2: error (type): {name} takes no type arguments; write {name}");
        assert_eq!(t.reports, [want], "{text}");
    }
    // two mistakes: correcting one leaves the other
    for (text, other) in [
        ("(define x : [u8] = \"s\")", "2 type_mismatch"),
        ("(define f : [u8] = {fn |-> u8| 1})", "2 type_mismatch"),
        ("(type Q = [[u8] -> [u8]])", "2 type"),
        ("(trait [Q T] with [Show [u8]])", "2 type"),
        // a function type is wanted, and the alias of another one needs no
        // brackets either
        ("(define main : [F] = {fn |-> Unit| ()})", "2 type_mismatch"),
        (
            "(type M = F) (define main : [[M]] = {fn |-> Unit| ()})",
            "2 type_mismatch",
        ),
    ] {
        let t = typed(&format!("{items}{text}"));
        assert_errors(&t, &["2 type", other]);
    }
    // a struct of another module, by its prefix
    let t = typed_files(&[
        (
            "main",
            "(mod geo::shapes)\n\
             (define f = {fn |x : [shapes::Dot] -> u8| x.a})\n\
             (define main = {fn |-> Unit| (debug (f (shapes::Dot a = 1)))})\n",
        ),
        ("geo::shapes", "(struct Dot |a : u8|)\n(export Dot)\n"),
    ]);
    assert_eq!(
        t.reports,
        ["src/main.tsc:2: error (type): shapes::Dot takes no type arguments; write shapes::Dot"]
    );
}

#[test]
fn a_type_with_brackets_of_its_own_has_no_more() {
    // #no_bracketed_names: `[Id u8]` is u8, so that it fits in every place
    let own = "the brackets around [Id u8] add nothing; write [Id u8]";
    assert_in_each(TYPE_PLACES, "[Id u8]", &["[[Id u8]]", "[[[Id u8]]]"], own);
    // in a call it may stand in the call's own [ ] as it is
    let inner = "the inner brackets around [Id u8] add nothing; write [Id u8]";
    let wrong = &["[[Id u8]]", "[[[Id u8]]]"];
    assert_in_each(ARGUMENT_PLACES, "[Id u8]", wrong, inner);
    let param = "(define f = {fn |x : @ -> Unit| ()})";
    let main = "(define main : @ = {fn |-> Unit| ()})";
    let method = "(trait [Q T] q : @)";
    let value = "(define id = {fn [forall T] |x : T -> T| x}) (define f = id [@])";
    let call = "(define f = (list [@]))";
    for (program, right, wrong) in [
        (param, "[List u8]", vec!["[[List u8]]", "[[[List u8]]]"]),
        (param, "[u8 -> u8]", vec!["[[u8 -> u8]]", "[[[u8 -> u8]]]"]),
        (param, "[-> u8]", vec!["[[-> u8]]"]),
        (
            param,
            "[[u8 -> u8] -> [List u8]]",
            vec![
                "[[[u8 -> u8] -> [List u8]]]",
                "[ [[ ; c [\n u8 -> u8] ->\n [List u8] ]]",
            ],
        ),
        (
            param,
            "[[forall T (N : usize) with [PartialEq T] [Lt 0 N]] [Array T N] -> T]",
            vec!["[[[forall T (N : usize) with [PartialEq T] [Lt 0 N]] [Array T N] -> T]]"],
        ),
        (main, "[-> Unit]", vec!["[[-> Unit]]", "[[[-> Unit]]]"]),
        (method, "[T -> u8]", vec!["[[T -> u8]]"]),
        (method, "[T u8 = _ -> u8]", vec!["[[T u8 = _ -> u8]]"]),
        (value, "[u8 -> u8]", vec!["[[u8 -> u8]]"]),
        (call, "[List u8]", vec!["[[List u8]]", "[[[List u8]]]"]),
        (call, "[[forall T] T -> T]", vec!["[[[forall T] T -> T]]"]),
    ] {
        assert_reports(&[(program, right, &[])]);
        let inner = if program.contains("[@]") {
            "inner "
        } else {
            ""
        };
        let says = format!(
            "1: error (type): the {inner}brackets around {right} add nothing; write {right}"
        );
        for word in wrong {
            assert_reports(&[(program, word, &[&says])]);
        }
    }
    // each place has its own, also inside another type
    let around = |what: &str| {
        format!("1: error (type): the brackets around {what} add nothing; write {what}")
    };
    let (list, function) = (around("[List u8]"), around("[u8 -> u8]"));
    assert_reports(&[
        (param, "[List [[List u8]]]", &[&list]),
        (param, "[List [[u8 -> u8]]]", &[&function]),
        (param, "[-> [[u8 -> u8]]]", &[&function]),
        (param, "[[[u8 -> u8]] -> u8]", &[&function]),
        (param, "[[[List u8]] [[List u8]] -> u8]", &[&list, &list]),
        (param, "[-> [u8 -> u8]]", &[]),
        (param, "[[u8 -> u8] -> u8]", &[]),
        (param, "[List [u8 -> u8]]", &[]),
        // in the [ ] of the call as it is
        (call, "u8 -> u8", &[]),
        (call, "List u8", &[]),
        (call, "[forall T] T -> T", &[]),
    ]);
}

/// Where a value argument may be written, one place on a line, with `$` for 2.
const VALUE_PLACES: &str = "\
(define a : [Array u8 $] = (array [u8] 1 2))
(define b = {fn |-> Unit| (do (let x : [Array u8 $] = (array [u8] 1 2)) (debug x))})
(define c = {fn |x : [Array u8 $] -> Unit| ()})
(define d = {fn |-> [Array u8 $]| (array [u8] 1 2)})
(define e = (loop |i : [Array u8 $] = (array [u8] 1 2) -> u8| 1))
(struct F |a : [Array u8 $]|)
(struct [G T] |a : [Array T $]|)
(enum H One |a : [Array u8 $]| Two)
(type I = [Array u8 $])
(define j = {fn |g : [[Array u8 $] -> u8] -> Unit| ()})
(define k = {fn |g : [-> [Array u8 $]] -> Unit| ()})
(define l = {fn [forall T with [Sz T $]] |x : T -> Unit| ()})
(define m = {fn [forall (N : usize) with [Lt $ N]] |x : [Array u8 N] -> Unit| ()})
(type N1 = [[forall T with [Sz T $]] T -> T])
(impl [Sz u8 $] sz = {fn |x : u8 -> [Array u8 2]| (array [u8] 1 2)})
(impl [Sg u8 $] sg = {fn |x : u8 -> [Array u8 2]| (array [u8] 1 2)})
(impl [Ln $] ln = {fn |x : [Array u8 2] -> usize| 2})
(impl [Sz i8 2] sz = {fn |x : i8 -> [Array u8 $]| (array [u8] 1 2)})
(trait [O T] o : [T -> [Array u8 $]])
(trait [P T] p = {fn |x : T -> [Array u8 $]| (panic)})
(trait [Q T (N : usize)] with [Lt $ N])
(define r : [Al $] = (array [u8] 1 2))
(define s = {fn |-> Unit| (debug (Option.None [[Array u8 $]]))})
(define t = {fn |x : [Array u8 (+ $ 1)] -> Unit| ()})
(define u = {fn |x : [Array u8 (max 1 $)] -> Unit| ()})
(define v = {fn |-> usize| (value_of [(+ $ 1)])})
";

/// The same in the brackets of a call.
const VALUE_ARGUMENT_PLACES: &str = "\
(define a = {fn |-> Unit| (debug (fill [$] 1_u8))})
(define b = fill [$] [u8])
(define c = {fn |-> usize| (value_of [$])})
(define d = value_of [$])
(define e = (V [$] n = 1))
";

#[test]
fn a_value_argument_has_no_brackets() {
    // #no_bracketed_names, #value_argument_forms: one report for each
    let items = "(trait [Sz T (N : usize)] sz : [T -> [Array u8 N]]) \
                 (trait [Sg T (N : usize)] given T sg : [T -> [Array u8 N]]) \
                 (trait [Ln (N : usize)] ln : [[Array u8 N] -> usize]) \
                 (struct [V (N : usize)] |n : usize|) (type [Al (N : usize)] = [Array u8 N])\n";
    for (places, message) in [
        (VALUE_PLACES, "the brackets around 2 add nothing; write 2"),
        (
            VALUE_ARGUMENT_PLACES,
            "the inner brackets around 2 add nothing; write [2]",
        ),
    ] {
        let lines: Vec<String> = places.lines().map(str::to_string).collect();
        for (value, want) in [
            ("2", None),
            ("[2]", Some(message)),
            ("[[2]]", Some(message)),
        ] {
            let of_each: Vec<String> = lines.iter().map(|l| l.replace('$', value)).collect();
            let want: Vec<String> = want.iter().map(|m| format!("(type): {m}")).collect();
            for (line, got) in lines.iter().zip(common::reports_of_each(items, &of_each)) {
                assert_eq!(got, want, "{line}\nwith {value}");
            }
        }
    }
    let nm = "(struct [Gate (Open : bool)] |n : u8|) \
              (define f = {fn [forall (N : usize) (M : usize) (B : bool) with [Lt 1 N]] \
              |n : [Array u8 N] m : [Array u8 M] b : [Gate B] x : @ -> Unit| ()})";
    let around = |what: &str| {
        format!("1: error (type): the brackets around {what} add nothing; write {what}")
    };
    let name = |n: &str| format!("1: error (type): {n} takes no type arguments; write {n}");
    for (written, right, reports) in [
        ("[Gate [true]]", "[Gate true]", vec![around("true")]),
        ("[Gate [B]]", "[Gate B]", vec![name("B")]),
        (
            "[Gate [(not B)]]",
            "[Gate (not B)]",
            vec![around("(not B)")],
        ),
        ("[Gate (not [B])]", "[Gate (not B)]", vec![name("B")]),
        (
            "[Gate (and [B] [true])]",
            "[Gate (and B true)]",
            vec![name("B"), around("true")],
        ),
        ("[Array u8 [N]]", "[Array u8 N]", vec![name("N")]),
        ("[Array u8 [[N]]]", "[Array u8 N]", vec![name("N")]),
        ("[Array u8 [0x10]]", "[Array u8 0x10]", vec![around("0x10")]),
        (
            "[Array u8 [(+ N 1)]]",
            "[Array u8 (+ N 1)]",
            vec![around("(+ N 1)")],
        ),
        (
            "[Array u8 [[(min N M)]]]",
            "[Array u8 (min N M)]",
            vec![around("(min N M)")],
        ),
        (
            "[Array u8 [(- N 1)]]",
            "[Array u8 (- N 1)]",
            vec![around("(- N 1)")],
        ),
        (
            "[Array u8 (+ N [1])]",
            "[Array u8 (+ N 1)]",
            vec![around("1")],
        ),
        (
            "[Array u8 (- [N] [1])]",
            "[Array u8 (- N 1)]",
            vec![name("N"), around("1")],
        ),
        (
            "[Array u8 (max [N] [M])]",
            "[Array u8 (max N M)]",
            vec![name("N"), name("M")],
        ),
        // each is a mistake of its own, and to follow the advice on the outer ones
        // corrects them all
        (
            "[Array u8 [(+ [N] 1)]]",
            "[Array u8 (+ N 1)]",
            vec![name("N"), around("(+ N 1)")],
        ),
        (
            "[Array [[List u8]] [4]]",
            "[Array [List u8] 4]",
            vec![around("[List u8]"), around("4")],
        ),
        (
            "[[Array u8 [4]]]",
            "[Array u8 4]",
            vec![around("4"), around("[Array u8 4]")],
        ),
    ] {
        let reports: Vec<&str> = reports.iter().map(String::as_str).collect();
        assert_reports(&[(nm, written, &reports), (nm, right, &[])]);
    }
    // what stands in the [ ] of a call as it is
    let used = "(define f = {fn [forall (N : usize)] |x : [Array u8 N] -> usize| @})";
    assert_reports(&[
        (used, "(value_of [(+ N 1)])", &[]),
        (used, "(value_of [N])", &[]),
        (
            used,
            "(value_of [[N]])",
            &["1: error (type): N takes no type arguments; write [N]"],
        ),
        (
            used,
            "(value_of [[(+ N 1)]])",
            &["1: error (type): the inner brackets around (+ N 1) add nothing; write [(+ N 1)]"],
        ),
    ]);
}

#[test]
fn brackets_that_stay_wrong_have_a_report_beside_the_other_mistake() {
    // #no_bracketed_names: with no advice if it would not compile
    let items = "(struct [Gate (Open : bool)] |n : u8|) \
                 (trait [Show T] show : [T -> u8]) \
                 (define id = {fn [forall T] |x : T -> T| x})";
    let program = |text: &str| format!("{items} {text}");
    let field =
        program("(define f = {fn [forall (N : usize)] |n : [Array u8 N] x : @ -> Unit| ()})");
    let value = program("(define f = {fn [forall (N : usize)] |n : [Array u8 N] -> usize| @})");
    let ann = program("(define x : @ = \"s\")");
    let main = "(define main : @ = {fn |-> Unit| ()})".to_string();
    let method = program("(trait [Q T] q : @)");
    let bound =
        program("(define f = {fn [forall (N : usize) T with @] |x : [Array T N] -> Unit| ()})");
    let list = "error (type): the brackets around [List u8] add nothing; write [List u8]";
    for (program, written, reports) in [
        (
            &field,
            "[[List [u8]]]",
            vec!["error (type): u8 takes no type arguments; write u8", list],
        ),
        // not where one of several mistakes in them is another one
        (
            &field,
            "[[Array [u8] [16_usize]]]",
            vec![
                "error (type): u8 takes no type arguments; write u8",
                "error (type): a value argument's literal takes no suffix",
                "error (type): the brackets around 16_usize add nothing",
                "error (type): the brackets around [Array u8 16_usize] add nothing",
            ],
        ),
        (
            &field,
            "[[Array [u8] [(- [N] 1)]]]",
            vec![
                "error (type): u8 takes no type arguments; write u8",
                "error (type): N takes no type arguments; write N",
                "error (type): (- N 1) may underflow; add [Lt 0 N]",
                "error (type): the brackets around (- N 1) add nothing",
                "error (type): the brackets around [Array u8 (- N 1)] add nothing",
            ],
        ),
        // a bound's own report comes at the end, on the same brackets
        (
            &field,
            "[[[forall (M : usize) with [Lt 0 [(+ M 1)]]] [Array u8 M] -> u8]]",
            vec![
                "error (type): the brackets around (+ M 1) add nothing; write (+ M 1)",
                "error (type): a bound holds no expression",
                "error (type): the brackets around [[forall (M : usize) with [Lt 0 (+ M 1)]] [Array u8 M] -> u8] add nothing",
            ],
        ),
        (
            &field,
            "[[List NoSuch]]",
            vec![
                "error (name): NoSuch is not bound",
                "error (type): the brackets around [List NoSuch] add nothing",
            ],
        ),
        (
            &field,
            "[[NoSuch u8]]",
            vec![
                "error (name): NoSuch is not bound",
                "error (type): the brackets around [NoSuch u8] add nothing",
            ],
        ),
        (
            &field,
            "[[[forall (M : NoSuch)] u8 -> u8]]",
            vec![
                "error (name): NoSuch is not bound",
                "error (type): the brackets around [[forall (M : NoSuch)] u8 -> u8] add nothing",
            ],
        ),
        (
            &field,
            "[[List u8 u8]]",
            vec![
                "error (type): List takes one type argument",
                "error (type): the brackets around [List u8 u8] add nothing",
            ],
        ),
        (
            &field,
            "[[Show u8]]",
            vec![
                "error (type): Show is a trait, not a type",
                "error (type): the brackets around [Show u8] add nothing",
            ],
        ),
        (
            &field,
            "[Array u8 [16_usize]]",
            vec![
                "error (type): a value argument's literal takes no suffix",
                "error (type): the brackets around 16_usize add nothing",
            ],
        ),
        (
            &field,
            "[Array u8 [(- N 1)]]",
            vec![
                "error (type): (- N 1) may underflow; add [Lt 0 N]",
                "error (type): the brackets around (- N 1) add nothing",
            ],
        ),
        (
            &field,
            "[Array u8 [true]]",
            vec![
                "error (type): N expects a usize value, found a bool",
                "error (type): the brackets around true add nothing",
            ],
        ),
        (
            &ann,
            "[[List u8]]",
            vec![
                list,
                "error (type_mismatch): expected a [List u8] for the define's annotation, found a string",
            ],
        ),
        (
            &bound,
            "[Show [[List T]]]",
            vec!["error (type): the brackets around [List T] add nothing; write [List T]"],
        ),
        (
            &bound,
            "[Lt 0 [(+ N 1)]]",
            vec![
                "error (type): the brackets around (+ N 1) add nothing; write (+ N 1)",
                "error (type): a bound holds no expression",
            ],
        ),
        (
            &value,
            "(value_of [[(+ [N] [1])]])",
            vec![
                "error (type): N takes no type arguments; write N",
                "error (type): the brackets around 1 add nothing; write 1",
                "error (type): the inner brackets around (+ N 1) add nothing; write [(+ N 1)]",
            ],
        ),
        (
            &value,
            "(value_of [[16_usize]])",
            vec![
                "error (type): a value argument's literal takes no suffix",
                "error (type): the inner brackets around 16_usize add nothing",
            ],
        ),
        // a function type is wanted: another one has a pair too many, and a type
        // that is none is the one mistake
        (
            &main,
            "[[u8 -> u8]]",
            vec![
                "error (type): the brackets around [u8 -> u8] add nothing; write [u8 -> u8]",
                "error (type_mismatch): expected a [-> Unit] for main, found a [u8 -> u8]",
            ],
        ),
        (
            &main,
            "[[List u8]]",
            vec!["error (type_mismatch): expected a [-> Unit] for main, found a [List u8]"],
        ),
        (
            &main,
            "[[List [u8]]]",
            vec![
                "error (type): u8 takes no type arguments; write u8",
                "error (type_mismatch): expected a [-> Unit] for main, found a [List u8]",
            ],
        ),
        (
            &main,
            "[[List NoSuch]]",
            vec![
                "error (name): NoSuch is not bound",
                "error (type_mismatch): expected a [-> Unit] for main, found a [List ?]",
            ],
        ),
        (
            &method,
            "[[List T]]",
            vec!["error (type): a trait holds only methods, and [List T] is not a function type"],
        ),
        (
            &method,
            "[[u8 T]]",
            vec![
                "error (type): u8 takes no type arguments",
                "error (type): a trait holds only methods, and u8 is not a function type",
            ],
        ),
        // the report that says why it is an error is not taken for the other one
        (
            &method,
            "[Show]",
            vec!["error (type): Show is a trait, not a type"],
        ),
        (
            &method,
            "[[Show]]",
            vec!["error (type): Show is a trait, not a type"],
        ),
        (
            &method,
            "[[Show T]]",
            vec![
                "error (type): Show is a trait, not a type",
                "error (type): the brackets around [Show T] add nothing",
            ],
        ),
    ] {
        let want: Vec<String> = reports.iter().map(|r| format!("1: {r}")).collect();
        let want: Vec<&str> = want.iter().map(String::as_str).collect();
        assert_reports(&[(program, written, &want)]);
    }
    // what is wanted there replaces what is in the brackets, so they go with it
    for (program, written, report) in [
        (
            &field,
            "[Array u8 [[List u8]]]",
            "N expects a usize value, found a type",
        ),
        (
            &field,
            "[Array u8 (+ [[List u8]] 1)]",
            "N expects a usize value, found a type",
        ),
        (
            &field,
            "[Array u8 (+ [(+ N 1)] 2)]",
            "an operand cannot be an expression; write one operator over its operands",
        ),
        (&field, "[Array u8 [N 1]]", "N takes no type arguments"),
        (
            &field,
            "[List [4]]",
            "T expects a type, found a usize value",
        ),
        (&field, "[[4]]", "a value argument is not a type here"),
        (&field, "[(+ 1 2)]", "a value argument is not a type here"),
        (
            &value,
            "(value_of [[[List u8]]])",
            "[List u8] is a type, not a value argument",
        ),
        // these are not read
        (
            &value,
            "(id [usize] [[[List u8]]] 1)",
            "id takes one type argument",
        ),
    ] {
        let want = format!("1: error (type): {report}");
        assert_reports(&[(program, written, &[&want])]);
    }
}

#[test]
fn brackets_that_are_not_around_a_types_name() {
    // #type_identifiers, #one_argument_per_bracket, #no_bracketed_names
    let items = "(struct S |a : u8|) (type B = u8) (type [G T] = [List T]) \
                 (trait [Show T] show : [T -> u8]) (type Bad = NoSuch) \
                 (struct [Wrong] |a : u8|) (struct [V (N : usize)] |n : usize|) \
                 (define id = {fn [forall T] |x : T -> T| x})\n";
    let alone = typed(items).reports;
    assert_eq!(alone.len(), 2, "{}", alone.join("\n"));
    for text in [
        "(define f : [u8 -> u8] = id [u8])",
        "(define f : [-> u8] = {fn |-> u8| 1})",
        "(type P = [[forall T] T -> T])",
        "(define x : [List u8] = (list [u8] 1 2))",
        "(define x : [G u8] = (list [u8] 1))",
        "(define x = (list [[List u8]]))",
        "(define f = {fn [forall (N : usize)] |x : [Array u8 N] -> Unit| \
             (debug (Option.None [[Array u8 (+ N 1)]]))})",
        "(define f = {fn [forall (N : usize) with [Show [Array u8 N]] [Lt 0 N]] \
             |x : [Array u8 N] -> usize| (value_of [N])})",
        "(define x = (value_of [4]))",
        "(define f = {fn [forall (N : usize)] |x : [Array u8 N] -> usize| \
             (value_of [(+ N 1)])})",
        "(define x = (V [4] n = 1))",
        "(define x = (id [B] 1))",
        "(define x = id [u8])",
        // the header has its report, and the use none
        "(define f = {fn |x : [Wrong] -> Unit| ()})",
        "(define f = {fn |x : [Bad] -> Unit| ()})",
    ] {
        let t = typed(&format!("{items}{text}"));
        assert_eq!(t.reports, alone, "{text}");
    }
    // these have the report that says more, and no other
    for (text, want) in [
        ("(define x : [NoSuch2] = 1)", "NoSuch2 is not bound"),
        ("(define x : [u8 i32] = 1)", "u8 takes no type arguments"),
        (
            "(define x : [List] = (list 1))",
            "List takes one type argument",
        ),
        ("(define x : [G] = (list 1))", "G takes one type argument"),
        ("(define x : [Show] = 1)", "Show is a trait, not a type"),
        (
            "(define x : [Lt] = 1)",
            "Lt is a built-in bound, not a type",
        ),
        ("(define x : [id] = 1)", "id is not a type"),
        (
            "(define x : [4] = 1)",
            "a value argument is not a type here",
        ),
        (
            "(define f = {fn [forall (N : usize)] |x : [N] -> Unit| ()})",
            "N is a value parameter, not a type",
        ),
        (
            "(define f = {fn |x : [Array u8 [B]] -> Unit| ()})",
            "N expects a usize value, found the type B",
        ),
        (
            "(define f = {fn [forall T with [Show]] |x : T -> Unit| ()})",
            "Show takes one type argument",
        ),
        (
            "(define f = {fn [forall (N : [u8])] |x : [Array u8 N] -> Unit| ()})",
            "the kinds are usize and bool",
        ),
        ("(define x = (S [u8] a = 1))", "S takes no type arguments"),
        (
            "(define x = (id [u8] [[u8]] 1))",
            "id takes one type argument",
        ),
        // a function type is wanted, and written as one its brackets are right
        (
            "(trait [Q T] q : [u8])",
            "a trait holds only methods, and u8 is not a function type",
        ),
        (
            "(trait [Q T] q : [[T]])",
            "a trait holds only methods, and T is not a function type",
        ),
        (
            "(define main : [Unit] = {fn |-> Unit| ()})",
            "expected a [-> Unit] for main, found a Unit",
        ),
    ] {
        let t = typed(&format!("{items}{text}"));
        let new: Vec<&String> = t.reports.iter().filter(|r| !alone.contains(r)).collect();
        assert_eq!(new.len(), 1, "{text}\n{}", t.reports.join("\n"));
        assert!(new[0].ends_with(&format!(": {want}")), "{text}\n{}", new[0]);
    }
}

#[test]
fn advice_can_be_followed() {
    // #unsettled_type_parameter, #omitted_type_arguments: what to write has
    // every type argument up to the last open one, those that are written or
    // settled as well
    let items = "(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})
(trait [Make T] make : [[forall X] X -> T])
(impl [Make u8] make = {fn [forall X] |x : X -> u8| 7})
(struct [Trip A B C] |a : A b : B c : C|)
(enum [Tw A B] X Y |a : A|)
(enum [Sh A B] P |k : A| Q |k : A|)
(struct [N (Size : usize) B] |xs : [Array B Size]|)";
    let pick = "pick = {fn [forall T X] |x : T -> T| x}";
    let e = "e = {fn [forall U T with [Open u8 U]] |x : T -> U| (open 1_u8)}";
    let fns = [
        ("pick [u8]", "X; write pick [u8] [X]", "pick [u8] [i32]"),
        (
            "(pick [u8] 1)",
            "X; write pick [u8] [X]",
            "(pick [u8] [i32] 1)",
        ),
        (
            "(pick [u8] x = 1)",
            "X; write pick [u8] [X]",
            "(pick [u8] [i32] x = 1)",
        ),
        ("pick", "T or X; write pick [T] [X]", "pick [u8] [i32]"),
        ("e", "T; write e [string] [T]", "e [string] [i32]"),
        ("e [string]", "T; write e [string] [T]", "e [string] [i32]"),
    ];
    let define = |used: &str| format!("(define a = {used})");
    let local = |used: &str| format!("(define a = {{fn |-> Unit| (do (let b = {used}) ())}})");
    follows(
        &format!("{items}\n(define {pick})\n(define {e})"),
        define,
        &fns,
    );
    // a let-bound fn says the same
    let lets = |used: &str| {
        format!("(define a = {{fn |-> Unit| (do (let {pick}) (let {e}) (let b = {used}) ())}})")
    };
    follows(items, lets, &fns);
    let others = [
        (
            "Trip [u8]",
            "B or C; write Trip [u8] [B] [C]",
            "Trip [u8] [i32] [bool]",
        ),
        (
            "Trip.b [u8]",
            "B or C; write Trip.b [u8] [B] [C]",
            "Trip.b [u8] [i32] [bool]",
        ),
        // an accessor that is called
        (
            "(Trip.b (panic))",
            "A or B or C; write Trip.b [A] [B] [C]",
            "(Trip.b [u8] [i32] [bool] (panic))",
        ),
        (
            "(Trip.b [u8] (panic))",
            "B or C; write Trip.b [u8] [B] [C]",
            "(Trip.b [u8] [i32] [bool] (panic))",
        ),
        (
            "(Sh.k [u8] (panic))",
            "B; write Sh.k [u8] [B]",
            "(Sh.k [u8] [i32] (panic))",
        ),
        ("Sh.k [u8]", "B; write Sh.k [u8] [B]", "Sh.k [u8] [i32]"),
        ("Tw.X", "A or B; write Tw.X [A] [B]", "Tw.X [u8] [i32]"),
        ("Tw.X [u8]", "B; write Tw.X [u8] [B]", "Tw.X [u8] [i32]"),
        ("(Tw.X)", "A or B; write Tw.X [A] [B]", "(Tw.X [u8] [i32])"),
        ("(Tw.X [u8])", "B; write Tw.X [u8] [B]", "(Tw.X [u8] [i32])"),
        (
            "(Tw.Y a = 1)",
            "B; write Tw.Y [i32] [B]",
            "(Tw.Y [i32] [u8] a = 1)",
        ),
        ("N [3]", "B; write N [3] [B]", "N [3] [u8]"),
        ("N.xs [3]", "B; write N.xs [3] [B]", "N.xs [3] [u8]"),
        ("make [u8]", "X; write make [u8] [X]", "make [u8] [string]"),
        ("fill [3]", "T; write fill [3] [T]", "fill [3] [u8]"),
        (
            "Option.None",
            "T; write Option.None [T]",
            "Option.None [u8]",
        ),
    ];
    follows(items, define, &others);
    follows(items, local, &others);
    // a variant with one type parameter has no other to name
    let t = typed("(define a = (Option.None))\n(define b = (Option.None [u8]))");
    assert_eq!(
        t.reports,
        ["src/main.tsc:1: error (type): Option.None needs its type argument"]
    );
}

#[test]
fn a_place_to_fill_in_has_no_name_that_the_advice_shows() {
    // #unsettled_type_parameter: T is the caller's own, so the other T, which
    // is to be filled in, is `_`. One that the text does not show is no reason
    let items = "(define pick = {fn [forall A T] |a : A -> A| a})
(define first = {fn [forall T A] |a : A -> A| a})";
    let within = |params: &'static str, ty: &'static str| {
        move |used: &str| format!("(define f = {{fn [forall {params}] |x : {ty} -> {ty}| {used}}})")
    };
    follows(
        items,
        within("T", "T"),
        &[
            ("(pick x)", "T; write pick [T] [_]", "(pick [T] [i32] x)"),
            ("(first x)", "T; write first [T]", "(first [i32] x)"),
            (
                "(do (let h = pick [List T]) x)",
                "T; write pick [List T] [_]",
                "(do (let h = pick [List T] [i32]) x)",
            ),
            (
                "(do (let h = pick) x)",
                "A or T; write pick [A] [T]",
                "(do (let h = pick [i32] [u8]) x)",
            ),
        ],
    );
    follows(
        items,
        within("(T : usize)", "[Array u8 T]"),
        &[(
            "(pick x)",
            "T; write pick [Array u8 T] [_]",
            "(pick [Array u8 T] [i32] x)",
        )],
    );
    // nor has it the name of a parameter inside a type that is shown
    let two = "(define two = {fn [forall T X] |x : [Option T] -> Unit| ()})";
    let with = |used: &str| {
        format!("(define a = {{fn |o : [Option [[forall X] X -> X]] -> Unit| {used}}})")
    };
    let ty = "[[forall X] X -> X]";
    follows(
        two,
        with,
        &[(
            "(two o)",
            &format!("X; write two {ty} [_]"),
            &format!("(two {ty} [u8] o)"),
        )],
    );
}

#[test]
fn advice_writes_one_pair_of_brackets() {
    // #one_argument_per_bracket: as canonical text does
    let t = typed(
        "(define none_for = {fn [forall A B] |a : A -> [Option B]| (Option.None [B])})\n\
         (define a = (none_for (list 1)))\n\
         (define b = (none_for 1))\n\
         (define c : [Option [List i32]] = Option.None [List i32])",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (type): nothing settles B; write none_for [List i32] [B]",
            "src/main.tsc:3: error (type): nothing settles B; write none_for [i32] [B]",
            "src/main.tsc:4: error (uncalled_variant): Option.None [List i32] is a constructor, a [-> [Option [List i32]]], where an [Option [List i32]] is expected; write (Option.None [List i32])",
        ]
    );
}

#[test]
fn advice_repeats_a_type_argument_with_no_brackets_that_are_an_error() {
    // #no_bracketed_names: what is written after a name is in the advice as code
    // writes it, with no comment and no line break
    let items = "(type P = [u8 -> u8]) (enum [Tw A B] X Y |a : A|) \
                 (enum [En (N : usize)] A B |xs : [Array u8 N]|) \
                 (define two = {fn [forall T] |a : T b : T -> T| a})\n";
    for (place, written, call) in [
        (
            "(define x : [Option u8] = @)",
            "Option.None [[u8]]",
            "(Option.None [u8])",
        ),
        (
            "(define x : [Option [List u8]] = @)",
            "Option.None [[List u8]]",
            "(Option.None [List u8])",
        ),
        (
            "(define x : [Option [List u8]] = @)",
            "Option.None [List [u8]]",
            "(Option.None [List u8])",
        ),
        (
            "(define x : [Option [List u8]] = @)",
            "Option.None[[ List ; as in [i32]\n  u8 ]]",
            "(Option.None [List u8])",
        ),
        (
            "(define x : [Option [Array u8 16]] = @)",
            "Option.None [[Array u8 0x10]]",
            "(Option.None [Array u8 0x10])",
        ),
        (
            "(define x : [Option P] = @)",
            "Option.None [[[u8] -> u8]]",
            "(Option.None [u8 -> u8])",
        ),
        (
            "(define x : [Option [-> P]] = @)",
            "Option.None [[-> [u8 -> u8]]]",
            "(Option.None [-> [u8 -> u8]])",
        ),
        (
            "(define x : [Option [[forall T (N : usize) with [PartialEq T] [Lt 0 N]] \
             T [Array T (+ N 1)] -> T]] = @)",
            "Option.None [[[forall T (N : [usize]) with [PartialEq [T]] [Lt 0 N]] \
             T [Array T (+ N 1)] -> T]]",
            "(Option.None [[forall T (N : usize) with [PartialEq T] [Lt 0 N]] \
             T [Array T (+ N 1)] -> T])",
        ),
        ("(define x : [En 3] = @)", "En.A [3]", "(En.A [3])"),
        (
            "(define x : [Tw u8 i32] = @)",
            "Tw.X [[u8]]",
            "(Tw.X [u8] [i32])",
        ),
        (
            "(define x : [Tw [List u8] i32] = @)",
            "Tw.X [[List u8]]",
            "(Tw.X [List u8] [i32])",
        ),
        (
            "(define x = (two (Option.None [List u8]) @))",
            "Option.None [[List u8]]",
            "(Option.None [List u8])",
        ),
        (
            "(define n = @) (define x : [Option [List u8]] = n)",
            "Option.None [[List u8]]",
            "(Option.None [List u8])",
        ),
        (
            "(define f = {fn |-> [Option [List u8]]| (do (let n = @) n)})",
            "Option.None [[List u8]]",
            "(Option.None [List u8])",
        ),
    ] {
        let t = typed(&format!("{items}{}", place.replace('@', written)));
        let uncalled = |r: &&String| r.contains("error (uncalled_variant): ");
        let said: Vec<&String> = t.reports.iter().filter(uncalled).collect();
        assert_eq!(said.len(), 1, "{written}\n{}", t.reports.join("\n"));
        let advice = match said[0].strip_suffix(" where n is bound") {
            Some(said) => said.rsplit_once("; write (n), or "),
            None => said[0].rsplit_once("; write "),
        };
        assert_eq!(advice.map(|a| a.1), Some(call), "{written}\n{}", said[0]);
        let t = typed(&format!("{items}{}", place.replace('@', call)));
        assert_eq!(t.reports, [""; 0], "{call}");
    }
}

#[test]
fn a_type_parameter_is_settled_by_the_arguments_only() {
    // #settled_by_arguments, #unsettled_type_parameter
    let t = typed(&format!(
        "{FIRST_OR}(define a = (first_or numbers 0))\n\
         (define first_any = first_or)\n\
         (define empty = (list [u8]))\n\
         (define none_yet : [List u8] = (list))\n\
         (define total : u64 = (+ 2 3))\n\
         (define add_u32 = + [u32])\n\
         (define plus = +)\n\
         (define add : [u32 u32 -> u32] = +)\n\
         (define x : u32 = 7)\n\
         (define c = (as x))\n\
         (define p = (parse [u32] \"42\"))\n\
         (define q = (parse \"42\"))"
    ));
    assert_errors(
        &t,
        &[
            "7 type",
            "9 type",
            "10 type_mismatch",
            "12 type",
            "13 type",
            "15 type",
            "17 type",
        ],
    );
    assert_eq!(t.ty("a"), "i32");
    assert_eq!(t.ty("empty"), "[List u8]");
    assert_eq!(t.ty("add_u32"), "[u32 u32 -> u32]");
    assert_eq!(t.ty("p"), "[Result u32 ParseError]");
}

#[test]
fn a_type_that_holds_never_settles_a_parameter() {
    // #settled_by_arguments, #type_argument_conflicts: a [List Never] is a
    // type like any other. Only an argument that is itself a Never fits any
    // T (#never_fits_anywhere), so it settles none.
    let t = typed(
        "(struct [Couple A B] |a : A b : [List B]|)\n\
         (define count = {fn [forall T] |xs : [List T] -> i32| 7})\n\
         (define apply = {fn [forall T U] |x : T f : [T -> U] -> U| (f x)})\n\
         (define pick = {fn [forall T] |d : T xs : [List T] -> T| d})\n\
         (define a = (count (list [Never])))\n\
         (define b = (Couple a = 1 b = (list [Never])))\n\
         (define c = (Couple ..b a = 2))\n\
         (define d = {fn |-> i32| (apply 1 {fn |x : i32 -> Never| (panic \"\")})})\n\
         (define e = {fn |-> i32| (pick (panic \"\") (list 1))})\n\
         (define f = {fn |-> i32| (pick (panic \"\") (list [Never]))})\n\
         (define g = {fn |-> i32| (pick 5 (list [Never]))})\n\
         (define h = (Couple.b b))",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:11: error (type_mismatch): T is i32 from 5 but Never from (list [Never])"]
    );
    assert_eq!(t.ty("b"), "[Couple i32 Never]");
    assert_eq!(t.ty("c"), "[Couple i32 Never]");
    assert_eq!(t.ty("h"), "[List Never]");
}

#[test]
fn an_argument_of_type_never_settles_no_parameter() {
    // #settled_by_arguments: T is given, or another argument settles it
    let t = typed(
        "(define identity = {fn [forall T] |x : T -> T| x})\n\
         (define a = {fn |-> i32| (identity (panic))})\n\
         (define b = {fn |-> [List i32]| (list (panic))})\n\
         (define c = {fn |-> i32| (identity [i32] (panic))})\n\
         (define d = {fn |-> [List i32]| (list [i32] (panic))})\n\
         (define e = {fn |-> [List i32]| (list 1 (panic))})\n\
         (define f = {fn |-> [List i32]| (list (panic) 1)})\n\
         (define g = (identity (list [Never])))",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (type): nothing settles T; write identity [T]",
            "src/main.tsc:3: error (type): nothing settles T; write (list [T] ...)",
        ]
    );
    assert_eq!(t.ty("g"), "[List Never]");
}

#[test]
fn a_generic_constructor_used_as_a_value_needs_its_type_arguments() {
    // #unsettled_type_parameter, #constructor_is_function
    let t = typed(
        "(define s = Option.Some [i32])\n\
         (define m = (map (array 1 2) Option.Some [i32]))\n\
         (define n = (map (array 1 2) Option.Some))",
    );
    assert_errors(&t, &["3 type"]);
    assert_eq!(t.ty("s"), "[i32 -> [Option i32]]");
    assert_eq!(t.ty("m"), "[Array [Option i32] 2]");
}

#[test]
fn a_given_type_argument_and_an_argument_that_disagree() {
    // #type_argument_conflicts
    let t = typed(
        "(struct [Couple A B] |first : A second : B|)\n\
         (define pair_up = {fn [forall A B] |a : A b : B -> [Couple A B]| (Couple [A] [B] first = a second = b)})\n\
         (define n : i32 = 1)\n\
         (define a = (pair_up [i64] n \"one\"))\n\
         (define x : u32 = 7)\n\
         (define b = (+ x \"b\"))\n\
         (define c = (+ x 1))",
    );
    assert_errors(
        &t,
        &["4 type_mismatch", "6 type_mismatch", "7 type_mismatch"],
    );
    assert_eq!(
        t.reports[1],
        "src/main.tsc:6: error (type_mismatch): T is u32 from x but string from \"b\""
    );
}

#[test]
fn an_argument_that_disagrees_with_itself() {
    // #type_argument_conflicts: the message names an earlier argument only if
    // that one settled the type
    let same = "(define same = {fn [forall T] |x : [Pair T T] -> Unit| ()})";
    let after = "(define same = {fn [forall T] |a : T x : [Pair T T] -> Unit| ()})";
    let cases = [
        (
            same,
            "(same (Pair 1 \"a\"))",
            "T is both i32 and string from (Pair 1 \"a\")",
        ),
        (
            "(define same = {fn [forall T] |f : [T -> T] -> Unit| ()})",
            "(same {fn |x : i32 -> bool| true})",
            "T is both i32 and bool from {fn |x : i32 -> bool| true}",
        ),
        (
            "(define same = {fn [forall (N : usize)] |x : [Pair [Array u8 N] [Array u8 N]] -> Unit| ()})",
            "(same (Pair (array 1_u8) (array 1_u8 2_u8)))",
            "N is both 1 and 2 from (Pair (array 1_u8) (array 1_u8 2_u8))",
        ),
        // nothing says what T is in a Never
        (
            after,
            "(same (panic \"\") (Pair 1 \"a\"))",
            "T is both i32 and string from (Pair 1 \"a\")",
        ),
        (
            after,
            "(same 1 (Pair 1 \"a\"))",
            "T is i32 from 1 but string from (Pair 1 \"a\")",
        ),
        (
            after,
            "(same 1 (Pair \"a\" 1))",
            "T is i32 from 1 but string from (Pair \"a\" 1)",
        ),
    ];
    for (define, call, says) in cases {
        let t = typed(&format!("{define}\n(define a = {call})"));
        let want = format!("src/main.tsc:2: error (type_mismatch): {says}");
        assert_eq!(t.reports, [want]);
    }
    // the first argument has an error in its type, which the second fills in
    let t = typed(&format!(
        "{after}\n(define f = {{fn |p : [Pair Nope u8] -> Unit|
    (same p (Pair (Pair 1_u8 1_u8) (Pair \"a\" 1_u8)))}})"
    ));
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (name): Nope is not bound",
            "src/main.tsc:3: error (type_mismatch): T is both [Pair u8 u8] and [Pair string u8] from (Pair (Pair 1_u8 1_u8) (Pair \"a\" 1_u8))",
        ]
    );
}

#[test]
fn what_a_wrong_argument_leaves_open_is_not_asked_for() {
    // #unsettled_type_parameter: once the argument is corrected it settles the
    // parameter. What no argument settles is asked for still
    let program = "(trait [Open T U] given T) (impl [Open i32 u8]) (trait [Sh T]) (impl [Sh i32])
(struct [Bx T] |x : T b : u8|) (define s = \"s\") (define bx = (Bx x = 'a' b = 1))
(define same = {fn [forall T] |x : [Pair T T] -> Unit| ()})
(define more = {fn [forall T U] |x : [Pair T T] -> [Option U]| (Option.None [U])})
(define out = {fn [forall T U with [Open T U]] |x : [Pair T T] -> Unit| ()})
(define last = {fn [forall T U X with [Open T U]] |x : [Pair T T] -> [Option X]| (Option.None [X])})
(define bound = {fn [forall T U with [Sh U]] |x : [Pair T T] y : U -> Unit| ()})
(define both = {fn [forall T U] |x : T y : [Pair T U] -> Unit| ()})
(define items = {fn [forall (N : usize)] |x : [Array u8 N] -> Unit| ()})
(define sizes = {fn [forall (N : usize) (M : usize)] |x : [Array u8 N] -> [Array u8 M]| (panic \"\")})
(define a = @)";
    let twice = "11: error (type_mismatch): T is both i32 and string from (Pair 1 \"a\")";
    let items = "11: error (type_mismatch): expected an [Array u8 ?] for x, found a [List string]";
    assert_reports(&[
        (program, "(same (Pair 1 2))", &[]),
        (program, "(same (Pair 1 \"a\"))", &[twice]),
        (program, "(more [i32] [u8] (Pair 1 2))", &[]),
        (
            program,
            "(more (Pair 1 \"a\"))",
            &[
                twice,
                "11: error (type): nothing settles U; write more [T] [U]",
            ],
        ),
        // the bound settles U from T
        (program, "(out (Pair 1 2))", &[]),
        (program, "(out (Pair 1 \"a\"))", &[twice]),
        (
            program,
            "(last (Pair 1 \"a\"))",
            &[
                twice,
                "11: error (type): nothing settles X; write last [T] [U] [X]",
            ],
        ),
        (program, "(bound (Pair 1 2) 1)", &[]),
        (program, "(bound (Pair 1 \"a\") 1)", &[twice]),
        (
            program,
            "(bound (Pair 1 \"a\") true)",
            &[twice, "11: error (impl): bool has no Sh impl"],
        ),
        // the argument before it settled T, and this one would settle U
        (program, "(both 1 (Pair 1 true))", &[]),
        (
            program,
            "(both 1 (Pair \"a\" true))",
            &["11: error (type_mismatch): T is i32 from 1 but string from (Pair \"a\" true)"],
        ),
        // an argument that does not fit at all
        (program, "(items (array 1_u8))", &[]),
        (program, "(items (list \"a\"))", &[items]),
        (program, "(sizes [1] [2] (array 1_u8))", &[]),
        (
            program,
            "(sizes (list \"a\"))",
            &[
                "11: error (type): nothing settles M; write sizes [N] [M]",
                items,
            ],
        ),
        // a source settles every parameter
        (program, "(Bx ..bx b = 2)", &[]),
        (
            program,
            "(Bx ..s b = 2)",
            &["11: error (type_mismatch): s is a string, not a [Bx T]"],
        ),
        (
            program,
            "(Bx ..s b = \"b\")",
            &[
                "11: error (type_mismatch): s is a string, not a [Bx T]",
                "11: error (type_mismatch): expected a u8 for b, found a string",
            ],
        ),
    ]);
}

#[test]
fn a_call_of_a_fn_with_a_wrong_output_type_has_no_report() {
    // #calls: the fn is no enum's name, which is not to be called
    let program = "(enum Weapon Fist Sword)
(define f = {fn |-> Nope| (panic \"\")})
(define a = @)";
    let nope = "2: error (name): Nope is not bound";
    assert_reports(&[
        (&program.replace("Nope", "Weapon"), "(f)", &[]),
        (program, "(f)", &[nope]),
        (program, "{f}", &[nope]),
        (
            program,
            "(f 5)",
            &[nope, "3: error (arity): f takes no arguments"],
        ),
        (
            program,
            "(f nope)",
            &[
                nope,
                "3: error (name): nope is not bound",
                "3: error (arity): f takes no arguments",
            ],
        ),
        (
            &program.replace("Nope", "u8"),
            "(Weapon)",
            &["3: error (type): Weapon is a type, not a value; build one of its variants"],
        ),
        (
            &program.replace("Nope", "u8"),
            "(Option)",
            &["3: error (type): Option is a type, not a value; build one of its variants"],
        ),
    ]);
}

#[test]
fn a_bare_variant_that_disagrees_with_itself() {
    // #uncalled_variant, #type_argument_conflicts: a function is wanted, so
    // the variant is right to be bare
    let program = "(enum [V (N : usize) (M : usize)] A)
(define q = {fn [forall (N : usize)] |x : [-> [V N N]] -> Unit| ()})
(define a = (q V.A @))";
    assert_reports(&[
        (program, "[1] [1]", &[]),
        (
            program,
            "[1] [2]",
            &["3: error (type_mismatch): N is both 1 and 2 from V.A [1] [2]"],
        ),
    ]);
    // and where an argument before it settled one of them
    let program = "(enum [V (N : usize) (M : usize)] A)
(define q = {fn [forall (N : usize)] |y : [Array u8 N] x : @ -> Unit| ()})
(define a = (q (array 1_u8) V.A %))";
    let wants_fn = program.replace('@', "[-> [V N 2]]");
    let wants_v = program.replace('@', "[V N 2]");
    let differ = "3: error (type_mismatch): N is 1 from (array 1_u8) but 3 from V.A [3] [2]";
    let call = "3: error (uncalled_variant): V.A [1] [2] is a constructor, a [-> [V 1 2]], where a [V 1 2] is expected; write (V.A [1] [2])";
    assert_reports(&[
        (&wants_fn.replace('%', "[1] [2]"), "", &[]),
        (&wants_fn.replace('%', "[3] [2]"), "", &[differ]),
        (&wants_v.replace('%', "[1] [2]"), "", &[call]),
    ]);
}

/// Items that the programs with a bare variant share.
const VARIANTS: &str = "(enum W Fist Sword Bow |d : f64|)
(enum [Tw A B] X Y |a : A b : B|)
(enum [En (N : usize)] A B |x : [Array u8 N]|)
(struct [St T] |o : [Option T] n : T|)
(struct Pl |o : [Option i32]|)
(type Oi = [Option i32])
(define w : W = (W.Sword))
(define o : [Option i32] = (Option.None [i32]))
(define c = true)
(define two = {fn [forall T] |x : T y : T -> Unit| ()})
(define tk = {fn |x : [Option i32] -> Unit| ()})
(define tk2 = {fn |x : [St W] -> Unit| ()})
(define pt = {fn [forall T] |x : [Pair [St i32] T] -> Unit| ()})
(define tkd = {fn |n : i32 x : [Option i32] = (Option.None [i32]) -> Unit| ()})
(define isn = {fn [forall T] |x : [Option T] -> bool| true})
(define orr = {fn [forall T] |x : [Option T] d : T -> T| d})
(define mk = {fn [forall T] |f : [-> T] -> T| (f)})
(define xs = (list 1 2))
(define ws = (list w))
(struct [St2 T] |o : [Option T]|)
(define pairs = {fn [forall T U V] |x : [Pair T U] y : [Pair T V] -> Unit| ()})
(define half = {fn [forall T] |x : [Tw u8 T] -> Unit| ()})
(define three = {fn [forall T] |x : T y : T z : T -> Unit| ()})
(define tl = {fn [forall T] |x : T y : [List T] z : T -> Unit| ()})
(define whole = {fn [forall T] |x : [Tw T u8] -> Unit| ()})
(enum [Tr T] Leaf Node |l : [Tr T] v : T r : [Tr T]|)
(struct [G T] |a : T b : i32|)
(struct [G2 A B] |a : A b : B p : [Pair A B]|)
(define gw = (G a = w b = 1))
(define gi = (G a = 1 b = 1))
(define gf = (G a = W.Fist b = 1))
(define gg = (G2 a = w b = w p = (Pair w w)))
(define sw = (St o = (Option.Some w) n = w))
";

/// The reports of each of some items, which follow [`VARIANTS`] in one program,
/// each on a line of its own. A define is named a in each.
fn reports_of_each(items: &[String]) -> Vec<Vec<String>> {
    let first = VARIANTS.lines().count() + 1;
    let named = |(i, item): (usize, &String)| item.replace("(define a ", &format!("(define a{i} "));
    let lines: Vec<String> = items.iter().enumerate().map(named).collect();
    let t = typed(&format!("{VARIANTS}{}", lines.join("\n")));
    let mut out = vec![Vec::new(); items.len()];
    for r in &t.reports {
        let (line, says) = r["src/main.tsc:".len()..].split_once(": error ").unwrap();
        let i = line.parse::<usize>().unwrap() - first;
        out[i].push(says.to_string());
    }
    out
}

/// Checks items that have a bare variant in place of `@`: the report for it, and
/// that there is none once the call in that report is written. A type argument
/// that the report leaves to the reader is given in the call after it.
fn assert_uncalled(cases: &[(&str, &str, &str, &str, &str)]) {
    let wrong: Vec<String> = cases.iter().map(|c| c.0.replace('@', c.1)).collect();
    let called = |c: &(&str, &str, &str, &str, &str)| {
        let call = if c.4.is_empty() { c.3 } else { c.4 };
        c.0.replace('@', call)
    };
    let right: Vec<String> = cases.iter().map(called).collect();
    for (i, got) in reports_of_each(&wrong).iter().enumerate() {
        let (place, variant, says, call, _) = cases[i];
        let want = format!("(uncalled_variant): {variant} is a constructor{says}; write {call}");
        assert_eq!(got, &vec![want; place.matches('@').count()], "{}", wrong[i]);
    }
    for (item, got) in right.iter().zip(reports_of_each(&right)) {
        assert_eq!(got, [""; 0], "{item}");
    }
}

#[test]
fn a_bare_variant_whose_type_argument_is_missing() {
    // #uncalled_variant replaces the error of #unsettled_type_parameter wherever
    // a value of the variant's enum is expected
    let says = ", a [-> [Option i32]], where an [Option i32] is expected";
    let none = |place| (place, "Option.None", says, "(Option.None [i32])", "");
    let places = [
        "(define a : [Option i32] = @)",
        "(define a : Oi = @)",
        "(define a = {fn |-> Unit| (do (let x : [Option i32] = @) ())})",
        "(define a = {fn |-> [Option i32]| @})",
        "(define a = {fn |-> [Option i32]| (do (print \"x\") @)})",
        "(define a = {fn |x : i32 -> [Option i32]| (if (> x 1) (Option.Some x) @)})",
        "(define a = {fn |x : i32 -> [Option i32]| (match x 0 => @ n => (Option.Some n))})",
        // an argument, a default and a field
        "(define a = (tk @))",
        "(define a = (tkd 1 x = @))",
        "(define a = ({fn |x : [Option i32] -> Unit| ()} @))",
        "(define a = {fn |x : [Option i32] = @ -> Unit| ()})",
        "(struct P2 |o : [Option i32] = @|)",
        "(define a = (Pl o = @))",
        "(define a = (St [i32] o = @ n = 1))",
        "(define a = (St o = @ n = 1))",
        // another argument says what T is, before or after
        "(define a = (two o @))",
        "(define a = (two @ o))",
        "(define a = (orr @ 1))",
        "(define a = (isn [i32] @))",
        "(define a = {fn |-> i32| (do (let g = {fn [forall T] |x : T y : [Option T] -> T| x}) (g 1 @))})",
        "(define a = (== o @))",
        "(define a = (== @ o))",
        "(define a = (!= o (do @)))",
        "(define a = {fn |-> Unit| (assert_eq o @)})",
        "(define a = {fn |-> Unit| (assert_eq @ o)})",
        "(define a = (match o x if (== x @) => 1 _ => 2))",
        // and another item
        "(define a = (list [[Option i32]] @))",
        "(define a = (list o @))",
        "(define a = (list @ o))",
        "(define a = (array o @))",
        "(define a = (list o (if c @ @)))",
        // a branch or an arm, with a type that is written and without
        "(define a : [Option i32] = (if c @ o))",
        "(define a : [Option i32] = (if c o @))",
        "(define a : [Option i32] = (if c @ @))",
        "(define a : [Option i32] = (match 1 0 => @ _ => o))",
        "(define a = (if c @ o))",
        "(define a = (if c o @))",
        "(define a = (if c (if c @ @) o))",
        "(define a = (match 1 0 => @ 1 => o _ => @))",
        "(define a = (match 1 0 => ditto 1 => @ _ => o))",
        // a loop
        "(define a = (loop |i : i32 = 0 -> [Option i32]| @))",
        "(define a = (loop |x : [Option i32] = @ -> i32| 1))",
        "(define a = (loop |i : i32 = 0 x : [Option i32] = o -> i32| (if (> i 3) i (recur (+ i 1) @))))",
        "(define a = {fn |-> Unit| (for |x : [Option i32] = o| false (recur @) ())})",
    ];
    assert_uncalled(&places.map(none));
    // the type arguments that are written stay, and the others are read off the
    // type expected
    let tw = ", a [-> [Tw u8 i32]], where a [Tw u8 i32] is expected";
    let en = ", a [-> [En 3]], where an [En 3] is expected";
    let sum = "(define a = {fn [forall (N : usize)] |x : [En (+ N 1)] -> [En (+ N 1)]| @})";
    let list = "(define a : [Option [List i32]] = @)";
    let func = "(define a : [Option [i32 -> i32]] = @)";
    let generic = "(define a : [Option [[forall T] T -> T]] = @)";
    let own = "(define a = {fn [forall T] |x : T -> [Option T]| @})";
    assert_uncalled(&[
        (
            "(define a : [Tw u8 i32] = @)",
            "Tw.X",
            tw,
            "(Tw.X [u8] [i32])",
            "",
        ),
        (
            "(define a : [Tw u8 i32] = @)",
            "Tw.X [u8]",
            tw,
            "(Tw.X [u8] [i32])",
            "",
        ),
        ("(define a : [En 3] = @)", "En.A", en, "(En.A [3])", ""),
        (
            sum,
            "En.A",
            ", a [-> [En (+ 1 N)]], where an [En (+ 1 N)] is expected",
            "(En.A [(+ 1 N)])",
            "",
        ),
        (
            list,
            "Option.None",
            ", a [-> [Option [List i32]]], where an [Option [List i32]] is expected",
            "(Option.None [List i32])",
            "",
        ),
        (
            func,
            "Option.None",
            ", a [-> [Option [i32 -> i32]]], where an [Option [i32 -> i32]] is expected",
            "(Option.None [i32 -> i32])",
            "",
        ),
        (
            generic,
            "Option.None",
            ", a [-> [Option [[forall T] T -> T]]], where an [Option [[forall T] T -> T]] is expected",
            "(Option.None [[forall T] T -> T])",
            "",
        ),
        (
            own,
            "Option.None",
            ", a [-> [Option T]], where an [Option T] is expected",
            "(Option.None [T])",
            "",
        ),
    ]);
}

#[test]
fn a_bare_variant_of_a_type_known_in_part() {
    // #uncalled_variant: what is not known has the name of the enum's parameter,
    // or _ where that name stands for something else beside it
    let some = ", where an Option is expected";
    let tw = ", where a Tw is expected";
    let isn = "(define a = (isn @))";
    let half = "(define a = (half @))";
    let own = "(define a = {fn [forall B] |x : B -> Unit| (whole @)})";
    assert_uncalled(&[
        (
            isn,
            "Option.None",
            some,
            "(Option.None [T])",
            "(Option.None [i32])",
        ),
        (half, "Tw.X", tw, "(Tw.X [u8] [B])", "(Tw.X [u8] [i32])"),
        (
            half,
            "Tw.X [u8]",
            tw,
            "(Tw.X [u8] [B])",
            "(Tw.X [u8] [i32])",
        ),
        (own, "Tw.X [B]", tw, "(Tw.X [B] [u8])", ""),
    ]);
    let report = |item: &str, says: &str| {
        let got = reports_of_each(&[item.to_string()]);
        let uncalled = format!("(uncalled_variant): {says}");
        assert_eq!(got[0], ["(name): nope is not bound", &uncalled], "{item}");
    };
    // the unbound name is a mistake of its own
    report(
        "(define a : [Option nope] = Option.None)",
        "Option.None is a constructor, where an Option is expected; write (Option.None [T])",
    );
    report(
        "(define a : [Option [List nope]] = Option.None [List i32])",
        "Option.None [List i32] is a constructor, where an Option is expected; write (Option.None [List i32])",
    );
    report(
        "(define a : [Tw nope u8] = Tw.X)",
        "Tw.X is a constructor, where a Tw is expected; write (Tw.X [A] [u8])",
    );
    report(
        "(define a : [Tw u8 i32] = Tw.X [nope])",
        "Tw.X [nope] is a constructor, a [-> [Tw u8 i32]], where a [Tw u8 i32] is expected; write (Tw.X [u8] [i32])",
    );
    report(
        "(define a = {fn [forall B] |x : B -> [Tw B nope]| Tw.X})",
        "Tw.X is a constructor, where a Tw is expected; write (Tw.X [B] [_])",
    );
}

#[test]
fn a_bare_variant_where_its_call_is_not_what_is_missing() {
    // #unsettled_type_parameter: where no type is expected, or a function is, or
    // a type that the call would not have either
    let none = "(type): nothing settles T; write Option.None [T]";
    let some = "(type): nothing settles T; write Option.Some [T]";
    let all = |places: &[&str], want: &[&str]| {
        let items: Vec<String> = places.iter().map(|p| p.to_string()).collect();
        for (item, got) in items.iter().zip(reports_of_each(&items)) {
            assert_eq!(got, want, "{item}");
        }
    };
    let places = [
        "(define a = Option.None)",
        "(define a = {fn |-> Unit| (do (let x = Option.None) ())})",
        "(define a = {fn |-> Unit| (do Option.None ())})",
        "(define a = (do (print \"x\") Option.None))",
        "(define a = (Option.Some Option.None))",
        "(define a = (Pair Option.None 1))",
        "(define a = (list Option.None))",
        "(define a : [-> [Option i32]] = Option.None)",
        "(define a = (mk Option.None))",
        "(define a = (map xs Option.None))",
        "(define a = {if c Option.None Option.None [i32]})",
        "(define a : i32 = Option.None)",
        "(define a : [List i32] = Option.None)",
        "(define a = (if c Option.None 5))",
        "(define a = (if Option.None 1 2))",
        "(define a = {fn |-> Unit| (when c Option.None)})",
        "(define a = (match Option.None (Option.None) => 1 _ => 2))",
        "(define a = ({do Option.None}))",
    ];
    all(&places, &[none]);
    // main has a type of its own
    assert_reports(&[(
        "(define main = @)",
        "Option.None",
        &[&format!("1: error {none}")],
    )]);
    // a type argument that is written and does not fit
    let tw = "(type): nothing settles B; write Tw.X [bool] [B]";
    all(&["(define a : [Tw u8 i32] = Tw.X [bool])"], &[tw]);
    // its constructor takes a field, so a call needs one
    all(
        &[
            "(define a : [Option i32] = Option.Some)",
            "(define a = (map xs Option.Some))",
        ],
        &[some],
    );
    // what stands beside it is wrong by itself
    let says = "a [-> [Option i32]], where an [Option i32] is expected; write (Option.None [i32])";
    let uncalled = format!("(uncalled_variant): Option.None is a constructor, {says}");
    let string = "(type_mismatch): expected an i32 for n, found a string";
    all(
        &["(define a = (tkd \"a\" x = Option.None))"],
        &[&uncalled, string],
    );
    let many = "(arity): tk takes one argument";
    all(&["(define a = (tk Option.None 5))"], &[many, &uncalled]);
    let branch = "(type_mismatch): expected an [Option i32] for the branch, found an i32";
    all(
        &["(define a : [Option i32] = (if c 5 Option.None))"],
        &[&uncalled, branch],
    );
    let bracket = "(bracket): the if gives an [Option i32], not a function; write it in ( )";
    all(
        &["(define a : [Option i32] = {if c Option.None o})"],
        &[&uncalled, bracket],
    );
    let bracket = "(bracket): the call gives a Unit, not a function; write it in ( )";
    all(&["(define a = {tk Option.None})"], &[&uncalled, bracket]);
    // the first item says that the others are i32s
    let items = "(type_mismatch): an i32 and an [Option i32] in one list";
    all(&["(define a = (list 1 o Option.None))"], &[items, none]);
    // and right programs stay right
    let places = [
        "(define a : [-> [Option i32]] = Option.None [i32])",
        "(define a = Option.None [i32])",
        "(define a = (mk Option.None [i32]))",
        "(define a = (map xs Option.Some [i32]))",
        "(define a = (list Option.None [i32] Option.None [i32]))",
        "(define a = {if c Option.None [i32] Option.None [i32]})",
        "(define a = (two W.Fist {fn |-> W| w}))",
        "(define a = (two W.Fist W.Sword))",
    ];
    all(&places, &[]);
}

#[test]
fn a_bare_variant_in_a_pattern() {
    // #fieldless_variant_pattern: a pattern checks only the variant, and takes no
    // type arguments, so its call has none
    let cases = [
        ("(define a = (match o % => 1 _ => 2))", "Option.None"),
        ("(define a = (match o % => 1 _ => 2))", "^Option.None"),
        ("(define a = (match o z @ % => 1 _ => 2))", "Option.None"),
        ("(define a = (match o z @ % => 1 _ => 2))", "^Option.None"),
        (
            "(define a = (match o Option @ % => 1 _ => 2))",
            "Option.None",
        ),
        (
            "(define a = (match (Option.Some o) (Option.Some %) => 1 _ => 2))",
            "Option.None",
        ),
        (
            "(define a = (match (list o) (list % ..) => 1 _ => 2))",
            "Option.None",
        ),
        ("(define a = (match w % => 1 _ => 2))", "W.Fist"),
        ("(define a = (match w % => 1 _ => 2))", "^W.Fist"),
        (
            "(define a = {fn |x : [En 3] -> i32| (match x % => 1 _ => 2)})",
            "En.A",
        ),
        (
            "(define a = {fn |x : [Tw u8 i32] -> i32| (match x % => 1 _ => 2)})",
            "^Tw.X",
        ),
        (
            "(define a = {fn [forall (N : usize)] |x : [En (+ N 1)] -> i32| (match x % => 1 _ => 2)})",
            "En.A",
        ),
        (
            "(define a = {fn [forall T] |x : [Option T] -> i32| (match x % => 1 _ => 2)})",
            "Option.None",
        ),
    ];
    let wrong = cases.map(|(place, variant)| place.replace('%', variant));
    for ((_, variant), (item, got)) in cases.iter().zip(wrong.iter().zip(reports_of_each(&wrong))) {
        let name = variant.trim_start_matches('^');
        let want = format!("(uncalled_variant): {name} is a constructor; write ({name})");
        assert_eq!(got, [want], "{item}");
    }
    let called = |(place, variant): (&str, &str)| {
        let call = format!("({})", variant.trim_start_matches('^'));
        place.replace('%', &call)
    };
    let right = cases.map(called);
    for (item, got) in right.iter().zip(reports_of_each(&right)) {
        assert_eq!(got, [""; 0], "{item}");
    }
    // a type of the value that has an error in it is known well enough
    let nope = "(define a = {fn |x : [Tw u8 nope] -> i32| (match x Tw.X => 1 _ => 2)})";
    let says = "(uncalled_variant): Tw.X is a constructor; write (Tw.X)";
    let got = reports_of_each(&[nope.to_string()]);
    assert_eq!(got[0], ["(name): nope is not bound", says]);
    // no call fits a value of another type, and a variant with a field needs one
    for (pattern, value, found) in [
        (
            "Option.None",
            "5",
            "expected an i32 for the pattern, found a [[forall T] -> [Option T]]",
        ),
        (
            "Option.None",
            "w",
            "expected a W for the pattern, found a [[forall T] -> [Option T]]",
        ),
        (
            "W.Fist",
            "o",
            "expected an [Option i32] for the pattern, found a [-> W]",
        ),
        (
            "W.Bow",
            "w",
            "expected a W for the pattern, found an [f64 -> W]",
        ),
    ] {
        let item = format!("(define a = (match {value} {pattern} => 1 _ => 2))");
        let got = reports_of_each(std::slice::from_ref(&item));
        assert_eq!(got[0], [format!("(type_mismatch): {found}")], "{item}");
    }
}

#[test]
fn each_bare_variant_that_gives_a_form_its_value_is_uncalled() {
    // #uncalled_variant, #if_branch_types, #arm_types: each needs its own call.
    // Once they are written, the form gives no function, so its bracket is right
    let w = ", a [-> W], where a W is expected";
    let settled = "; T is W from w";
    let some = ", where an Option is expected";
    let none = "Option.None [i32]";
    let fist = |place, says| (place, "W.Fist", says, "(W.Fist)", "");
    assert_uncalled(&[
        // where a type is written
        fist("(define a : W = (if c @ @))", w),
        fist("(define a : W = (do @))", w),
        fist("(define a : W = (match 1 0 => @ 1 => @ _ => @))", w),
        fist(
            "(define a : W = (match 1 0 => ditto _ => (do (print \"x\") @)))",
            w,
        ),
        fist("(define a : W = (if c (do @) (if c @ @)))", w),
        fist("(define a = {fn |-> W| (do (print \"x\") @)})", w),
        fist("(define a = (list [W] (do @)))", w),
        fist("(define a = (loop |x : W = (do @) -> W| (if c @ x)))", w),
        fist("(define a = (two [W] (do @) (if c @ @)))", w),
        // and where another value says the type
        fist("(define a = (if c (do @) w))", ""),
        fist("(define a = (if c w (do @)))", ""),
        fist("(define a = (if c (if c @ @) w))", ""),
        fist("(define a = (match 1 0 => w 1 => @ _ => (do @)))", ""),
        fist("(define a = (two w (do @)))", settled),
        fist("(define a = (list w (if c @ @)))", settled),
        // the arms after the first ones say it
        fist("(define a = (match 1 0 => @ _ => w))", ""),
        fist("(define a = (match 1 0 => @ 1 => w _ => w))", ""),
        fist("(define a = (match 1 0 => @ 1 => @ _ => w))", ""),
        fist("(define a = (match 1 0 => @ 1 => w _ => @))", ""),
        fist("(define a = (match 1 0 => ditto 1 => @ _ => w))", ""),
        fist("(define a = (match 1 0 => (panic \"\") 1 => @ _ => w))", ""),
        // a parameter that nothing else settles
        (
            "(define a = (isn @))",
            none,
            some,
            "(Option.None [i32])",
            "",
        ),
        (
            "(define a = (isn (do @)))",
            none,
            some,
            "(Option.None [i32])",
            "",
        ),
    ]);
    let check = |item: &str, want: &[&str]| {
        let got = reports_of_each(&[item.to_string()]);
        assert_eq!(got[0], want, "{item}");
    };
    let uncalled = "(uncalled_variant): W.Fist is a constructor, a [-> W], where a W is expected; write (W.Fist)";
    let beside = "(uncalled_variant): W.Fist is a constructor; write (W.Fist)";
    // a function that is none of them needs another change, so the form is the one
    // mistake
    let form = "(type_mismatch): expected a W for the define's annotation, found a [-> W]";
    check("(define a : W = (if c W.Fist {fn |-> W| w}))", &[form]);
    check(
        "(define a : W = (if c W.Fist W.Fist))",
        &[uncalled, uncalled],
    );
    // and a value of a third type is a mistake of its own
    let branch = "(type_mismatch): expected a W for the branch, found an i32";
    check("(define a : W = (if c 5 W.Fist))", &[branch, uncalled]);
    let arms = "(type_mismatch): the arms are a [-> W] and an i32";
    check(
        "(define a = (match 1 0 => W.Fist 1 => 5 _ => w))",
        &[arms, beside],
    );
    let branches = "(type_mismatch): the branches are a [-> W] and an i32";
    check("(define a = {if c W.Fist 5})", &[branches]);
    // a { } is wrong around what the calls give
    let bracket =
        |what: &str| format!("(bracket): the {what} gives a W, not a function; write it in ( )");
    check("(define a : W = {do W.Fist})", &[&bracket("do"), uncalled]);
    let settled = "(uncalled_variant): W.Fist is a constructor; T is W from w; write (W.Fist)";
    check(
        "(define a = (list w {do W.Fist}))",
        &[&bracket("do"), settled],
    );
    check(
        "(define a : W = {if c W.Fist {do W.Fist}})",
        &[&bracket("if"), &bracket("do"), uncalled, uncalled],
    );
    // where a function is wanted, and where nothing is, there is no mistake
    for item in [
        "(define a : [-> W] = {if c W.Fist W.Sword})",
        "(define a = {if c W.Fist {do W.Sword}})",
        "(define a = ({if c W.Fist W.Sword}))",
        "(define a = (mk {if c W.Fist W.Sword}))",
    ] {
        check(item, &[]);
    }
}

#[test]
fn a_bare_variant_before_the_value_that_says_the_type() {
    // #uncalled_variant, #type_argument_conflicts: a bare variant does not say what
    // T is if a later value does, and its call would fit that
    let w = ", a [-> W], where a W is expected";
    let settled = "; T is W from w";
    let none = "Option.None [i32]";
    let option = ", a [-> [Option i32]], where an [Option i32] is expected";
    let fist = |place, says| (place, "W.Fist", says, "(W.Fist)", "");
    assert_uncalled(&[
        fist("(define a = (two @ w))", w),
        fist("(define a = (two (do @) w))", w),
        fist("(define a = (two (if c @ @) w))", w),
        fist("(define a = (three @ w w))", w),
        fist("(define a = (three @ @ w))", w),
        fist("(define a = (tl @ (list w) w))", w),
        fist("(define a = (tl @ (list @) w))", w),
        fist("(define a = (three (do @) @ w))", w),
        // a bound says what the T of a [Push C T] is
        fist("(define a = (push ws @))", w),
        fist("(define a = (push ws (do @)))", w),
        fist(
            "(define a = (push (list (Option.Some w)) (Option.Some @)))",
            w,
        ),
        fist("(define a = (two (list @) ws))", w),
        fist("(define a = (list @ w))", settled),
        fist("(define a = (list @ @ w w))", settled),
        fist("(define a = (list (do @) (panic \"\") w))", settled),
        fist("(define a = (array @ w))", settled),
        // beside a type that is still open
        fist("(define a = (pairs (Pair w 1) (Pair @ \"b\")))", w),
        fist("(define a = (pairs (Pair @ 1) (Pair w \"b\")))", w),
        // == has no other mistake then, such as that functions have none
        (
            "(define a = (== @ o))",
            none,
            option,
            "(Option.None [i32])",
            "",
        ),
        (
            "(define a = {fn |-> Unit| (assert_eq @ o)})",
            none,
            option,
            "(Option.None [i32])",
            "",
        ),
    ]);
    let check = |item: &str, want: &[&str]| {
        let got = reports_of_each(&[item.to_string()]);
        assert_eq!(got[0], want, "{item}");
    };
    // beside another mistake
    let uncalled = "(uncalled_variant): W.Fist is a constructor, a [-> W], where a W is expected; write (W.Fist)";
    let item = "(uncalled_variant): W.Fist is a constructor; T is W from w; write (W.Fist)";
    check(
        "(define a = (three W.Fist 5 w))",
        &[
            "(type_mismatch): T is [-> W] from W.Fist but i32 from 5",
            uncalled,
        ],
    );
    check(
        "(define a = (three W.Fist w 5))",
        &["(type_mismatch): T is W from w but i32 from 5", uncalled],
    );
    check(
        "(define a = (list W.Fist 5 w))",
        &["(type_mismatch): a [-> W] and an i32 in one list", item],
    );
    check(
        "(define a = (list W.Fist w 5))",
        &[item, "(type_mismatch): a W and an i32 in one list"],
    );
    // the call would not fit, or a function stands beside it
    check(
        "(define a = (two W.Fist 5))",
        &["(type_mismatch): T is [-> W] from W.Fist but i32 from 5"],
    );
    check(
        "(define a = (three W.Fist {fn |-> W| w} w))",
        &["(type_mismatch): T is [-> W] from W.Fist but W from w"],
    );
    check(
        "(define a = (tl W.Fist (list {fn |-> W| w}) w))",
        &["(type_mismatch): T is [-> W] from W.Fist but W from w"],
    );
    // what disagrees with a bare variant before it has its report, and the variant
    // has its own
    let match_w = "(define a = (match 1 0 => W.Fist 1 => (match 1 0 => W.Fist _ => \"a\") _ => w))";
    let arms = "(type_mismatch): the arms are a [-> W] and a string";
    let beside = "(uncalled_variant): W.Fist is a constructor; write (W.Fist)";
    check(match_w, &[arms, beside, beside]);
    let bracket = "(bracket): the do gives an i32, not a function; write it in ( )";
    let one_match = "(type_mismatch): the arms are a [-> W] and an i32";
    check(
        "(define a : W = (do (match 1 0 => W.Fist _ => {do 5})))",
        &[
            bracket,
            uncalled,
            "(type_mismatch): expected a W for the arm, found an i32",
        ],
    );
    check(
        "(define a = (two (match 1 0 => W.Fist _ => {do 5}) w))",
        &[bracket, one_match, uncalled],
    );
    let one_list = "(type_mismatch): a [-> W] and an i32 in one list";
    check(
        "(define a : [List W] = (list W.Fist 5))",
        &[one_list, uncalled],
    );
    // a type that has an error in it is not shown
    let nope = "(name): nope is not bound";
    check(
        "(define a = (two (Pair nope w) (Pair 1 W.Fist)))",
        &[nope, uncalled],
    );
    check(
        "(define a = (list (Pair 1 W.Fist) (Pair nope w)))",
        &[nope, uncalled],
    );
    let push = "(type_mismatch): T is i32 from 5, but the impl [Push [List T] T] gives W";
    check("(define a = (push ws 5))", &[push]);
    check(
        "(define a = (list W.Fist {fn |-> W| w} w))",
        &["(type_mismatch): a [-> W] and a W in one list"],
    );
    for item in [
        "(define a = (two W.Fist W.Sword))",
        "(define a = (three W.Fist {fn |-> W| w} W.Sword))",
        "(define a = (tl W.Fist (list W.Fist) W.Sword))",
        "(define a = (list W.Fist W.Sword {fn |-> W| w}))",
    ] {
        check(item, &[]);
    }
}

#[test]
fn a_name_that_stands_for_a_bare_variant_is_uncalled() {
    // #uncalled_variant: the report points at the binding. The call may stand
    // there too if every use of the name needs it, and the program has no report
    // with either
    let place = ", a [-> W] bound without a call, where a W is expected";
    let option = ", a [-> [Option i32]] bound without a call, where an [Option i32] is expected";
    let settled = ", bound without a call; T is W from w";
    let beside = ", bound without a call";
    let of_let = |body: &str| format!("(define a = {{fn |-> Unit| (do (let f = @) {body} ())}})");
    let both = [
        ("(define f0 = @) (define a : W = %)", "W.Fist", "f0", place),
        ("(define a : W = %) (define f1 = @)", "W.Fist", "f1", place),
        (
            "(define f2 = @) (define a : W = %) (define g2 : W = %)",
            "W.Fist",
            "f2",
            place,
        ),
        (
            "(define f3 = @) (define a = (list w %))",
            "W.Fist",
            "f3",
            settled,
        ),
        (
            "(define f4 = @) (define a : W = (if c % %))",
            "W.Fist",
            "f4",
            place,
        ),
        (
            "(define f5 = @) (define a : [Option i32] = %)",
            "Option.None [i32]",
            "f5",
            option,
        ),
        (&of_let("(let x : W = %)"), "W.Fist", "f", place),
        (&of_let("(let x = (two w %))"), "W.Fist", "f", settled),
        (&of_let("(let x = (if c w (do %)))"), "W.Fist", "f", beside),
        (&of_let("(let x = {fn |-> W| %})"), "W.Fist", "f", place),
        (
            &of_let("(let x : [Option i32] = %)"),
            "Option.None [i32]",
            "f",
            option,
        ),
    ];
    let fill = |(item, variant, name, _): &(&str, &str, &str, &str), call_at: &str| {
        let at = |place: &str, text: &str| match place == call_at {
            true => format!("({text})"),
            false => text.to_string(),
        };
        let item = item.replace('@', &at("binding", variant));
        item.replace('%', &at("use", name))
    };
    let wrong: Vec<String> = both.iter().map(|b| fill(b, "")).collect();
    for ((item, variant, name, says), got) in both.iter().zip(reports_of_each(&wrong)) {
        let want = format!(
            "(uncalled_variant): {name} is {variant}{says}; write ({name}), or ({variant}) where {name} is bound"
        );
        assert_eq!(got, vec![want; item.matches('%').count()], "{item}");
    }
    for call_at in ["binding", "use"] {
        let right: Vec<String> = both.iter().map(|b| fill(b, call_at)).collect();
        for (item, got) in right.iter().zip(reports_of_each(&right)) {
            assert_eq!(got, [""; 0], "{item}");
        }
    }
    // where the binding is right for another use, or is said to be a function, only
    // the use is wrong
    let only_use = [
        "(define f0 = W.Fist) (define a : W = %f0^) (define g0 = (f0))",
        "(define f1 = W.Fist) (define a : W = %f1^) (define g1 = (mk f1))",
        "(define f2 = W.Fist) (define a : W = %f2^) (define g2 : [-> W] = f2)",
        "(define f3 = W.Fist) (define a : W = %f3^) (define g3 = f3)",
        "(define f4 : [-> W] = W.Fist) (define a : W = %f4^)",
        "(define a = {fn |-> W| (do (let f = W.Fist) (let y = (f)) %f^)})",
        "(define a = {fn |-> W| (do (let f : [-> W] = W.Fist) %f^)})",
    ];
    let wrong = only_use.map(|item| item.replace(['%', '^'], ""));
    let right = only_use.map(|item| item.replace('%', "(").replace('^', ")"));
    for (item, got) in wrong.iter().zip(reports_of_each(&wrong)) {
        let name = &item[item.find("let f").map_or(8, |i| i + 4)..];
        let name = &name[..name.find(' ').unwrap()];
        let want = format!("(uncalled_variant): {name} is W.Fist{place}; write ({name})");
        assert_eq!(got, [want], "{item}");
    }
    for (item, got) in right.iter().zip(reports_of_each(&right)) {
        assert_eq!(got, [""; 0], "{item}");
    }
    // a name bound to such a name: the call may stand at the nearer binding
    let chain = "(define f = W.Fist) (define g = @) (define a : W = %)";
    let uncalled = |says: &str| format!("(uncalled_variant): {says}");
    let check = |item: &str, want: &[&str]| {
        let got = reports_of_each(&[item.to_string()]);
        assert_eq!(got[0], want, "{item}");
    };
    let g = uncalled(&format!(
        "g is W.Fist{place}; write (g), or (f) where g is bound"
    ));
    check(&chain.replace('@', "f").replace('%', "g"), &[&g]);
    check(&chain.replace('@', "(f)").replace('%', "g"), &[]);
    check(&chain.replace('@', "f").replace('%', "(g)"), &[]);
    // a pattern names the variant, or compares by == what the name stands for
    let of_o =
        |f: &str, x: &str| format!("(define f = {f}) (define a = (match o {x} => 1 _ => 2))");
    let is_none = "f is Option.None [i32], bound without a call; write (Option.None)";
    let both = uncalled(&format!(
        "{is_none}, or (Option.None [i32]) where f is bound"
    ));
    check(&of_o("Option.None [i32]", "f"), &[&both]);
    check(&of_o("Option.None [i32]", "^f"), &[&both]);
    check(&of_o("(Option.None [i32])", "f"), &[]);
    check(&of_o("Option.None [i32]", "(Option.None)"), &[]);
    let other = "f is Option.None [u8], bound without a call; write (Option.None)";
    check(&of_o("Option.None [u8]", "f"), &[&uncalled(other)]);
    let w = "(define f = W.Fist) (define a = (match w ^f => 1 _ => 2))";
    let is_w = "f is W.Fist, bound without a call; write (W.Fist)";
    check(w, &[&uncalled(is_w)]);
    // the call would not fit, or is not known to be missing
    let number = "(type_mismatch): expected an i32 for the define's annotation, found a [-> W]";
    check("(define f = W.Fist) (define a : i32 = f)", &[number]);
    let param = "(type_mismatch): expected a W for the fn's output, found a [-> W]";
    check("(define a = {fn |f : [-> W] -> W| f})", &[param]);
}

#[test]
fn a_long_chain_of_names_for_a_bare_variant_is_followed() {
    // #uncalled_variant: each name is looked up once, however many use it. This
    // took over a minute when each use followed the whole chain
    let n = 4000;
    let mut program = "(enum W Fist Sword) (define k0 = W.Fist)\n".to_string();
    for i in 0..n {
        program += &format!("(define k{} = k{i}) (define a{i} : W = k{i})\n", i + 1);
    }
    let t = typed(&program);
    assert_eq!(t.reports.len(), n);
    let says = "is W.Fist, a [-> W] bound without a call, where a W is expected";
    for (i, got) in t.reports.iter().enumerate() {
        let start = format!("src/main.tsc:{}: error (uncalled_variant): k{i}", i + 2);
        // k0, k1 and so on each have another use, which is right: the next name
        assert_eq!(got, &format!("{start} {says}; write (k{i})"));
    }
    // a chain that ends in no variant, or that comes back to itself
    let t = typed("(define k0 = 1) (define k1 = k0) (define a : [-> i32] = k1)");
    let found = "expected a [-> i32] for the define's annotation, found an i32";
    let report = format!("src/main.tsc:1: error (type_mismatch): {found}");
    assert_eq!(t.reports, [report]);
    let t =
        typed("(define k1 : [-> bool] = k2) (define k2 : [-> bool] = k1) (define a : bool = k1)");
    let found = "expected a bool for the define's annotation, found a [-> bool]";
    assert_eq!(t.reports.len(), 2, "{}", t.reports.join("\n"));
    assert!(t.reports.iter().any(|r| r.ends_with(found)));
}

#[test]
fn a_bare_variant_that_a_values_type_is_from_is_uncalled() {
    // #uncalled_variant: a field of a struct or a variant, or an item of a list,
    // says the type of the whole (#settled_by_arguments), so its call is what is
    // missing where another type is expected of that
    let w = ", a [-> W], where a W is expected";
    let option = ", a [-> [Option i32]], where an [Option i32] is expected";
    let none = |place| (place, "Option.None", option, "(Option.None [i32])", "");
    let fist = |place, says| (place, "W.Fist", says, "(W.Fist)", "");
    assert_uncalled(&[
        fist("(define a : [Option W] = (Option.Some @))", w),
        fist("(define a : [Option W] = (Option.Some value = (do @)))", w),
        fist(
            "(define a = {fn |-> [Option W]| (if c (Option.Some @) (Option.None [W]))})",
            w,
        ),
        fist("(define a : [Pair i32 W] = (Pair 1 @))", w),
        fist("(define a : [List W] = (list @ @))", w),
        fist("(define a : [Array W 2] = (array w @))", "; T is W from w"),
        fist("(define a : [Array W 2] = (array @ @))", w),
        fist("(define a : [Box W] = (box @))", w),
        fist(
            "(define a : [List [Pair i32 W]] = (list (Pair 1 @) (Pair 2 @)))",
            w,
        ),
        fist("(define a : [St2 W] = (St2 o = (Option.Some @)))", w),
        fist(
            "(define a = (two (Option.Some w) (Option.Some @)))",
            "; T is [Option W] from (Option.Some w)",
        ),
        fist(
            "(define a = (list (Pair 1 w) (Pair 2 @)))",
            "; T is [Pair i32 W] from (Pair 1 w)",
        ),
        fist("(define a = (if c (Pair 1 w) (Pair 1 @)))", ""),
        none("(define a : [Option [Option i32]] = (Option.Some @))"),
        none("(define a : [List [Option i32]] = (list @))"),
        none("(define a : [Pair [Option i32] W] = (Pair @ w))"),
        none("(define a = (list (Option.Some o) (Option.Some @)))"),
    ]);
    let check = |item: &str, want: &[&str]| {
        let got = reports_of_each(&[item.to_string()]);
        assert_eq!(got[0], want, "{item}");
    };
    // a form around such a value has its own bracket
    let uncalled = "(uncalled_variant): W.Fist is a constructor, a [-> W], where a W is expected; write (W.Fist)";
    let bracket =
        |given: &str| format!("(bracket): the do gives {given}, not a function; write it in ( )");
    check(
        "(define a : [Option W] = {do (Option.Some W.Fist)})",
        &[&bracket("an [Option [-> W]]"), uncalled],
    );
    check(
        "(define a : [Option W] = (Option.Some {do W.Fist}))",
        &[&bracket("a W"), uncalled],
    );
    // the call is not all that is missing
    let whole = |want: &str, found: &str| {
        format!("(type_mismatch): expected a {want} for the define's annotation, found a {found}")
    };
    check(
        "(define a : [Pair string W] = (Pair 1 W.Fist))",
        &[&whole("[Pair string W]", "[Pair i32 [-> W]]")],
    );
    check(
        "(define a : [List W] = (list W.Fist {fn |-> W| w}))",
        &[&whole("[List W]", "[List [-> W]]")],
    );
    check(
        "(define a : [List W] = (list [[-> W]] W.Fist))",
        &[&whole("[List W]", "[List [-> W]]")],
    );
    let array = "(type_mismatch): expected an [Array W 3] for the define's annotation, found an [Array [-> W] 1]";
    check("(define a : [Array W 3] = (array W.Fist))", &[array]);
    // a function is what it should be
    for item in [
        "(define a : [Option [-> W]] = (Option.Some W.Fist))",
        "(define a : [List [-> W]] = (list W.Fist W.Sword))",
        "(define a = (Pair W.Fist 1))",
    ] {
        check(item, &[]);
    }
}

/// Checks items in which each `«variant args»` is a bare variant that lacks its
/// call, `(variant args)`: that each has the one report that says to write that,
/// and that there is none once all of those calls are written.
fn assert_all_uncalled(items: &[&str]) {
    let wrong: Vec<String> = items
        .iter()
        .map(|item| {
            let mut parts = item.split('«');
            let mut out = parts.next().unwrap().to_string();
            for part in parts {
                let (call, rest) = part.split_once('»').unwrap();
                out += call.split(' ').next().unwrap();
                out += rest;
            }
            out
        })
        .collect();
    for (item, got) in items.iter().zip(reports_of_each(&wrong)) {
        let calls = item.split('«').skip(1);
        let mut want: Vec<&str> = calls.map(|c| c.split_once('»').unwrap().0).collect();
        let advice = |r: &String| {
            assert!(r.starts_with("(uncalled_variant): "), "{item}\n{r}");
            let call = r.split_once("; write (").unwrap().1;
            call.strip_suffix(')').unwrap().to_string()
        };
        let mut said: Vec<String> = got.iter().map(advice).collect();
        want.sort();
        said.sort();
        assert_eq!(said, want, "{item}");
    }
    let right: Vec<String> = items
        .iter()
        .map(|item| item.replace('«', "(").replace('»', ")"))
        .collect();
    for (item, got) in right.iter().zip(reports_of_each(&right)) {
        assert_eq!(got, [""; 0], "{item}");
    }
}

#[test]
fn an_open_variant_beside_a_bare_one_has_the_type_from_outside() {
    // #uncalled_variant, #settled_by_arguments: what is expected of the whole says
    // what the type argument is, and not the type of the bare variant beside
    assert_all_uncalled(&[
        "(define a : [St W] = (St o = «Option.None [W]» n = «W.Fist»))",
        "(define a = {fn |-> [St W]| (St o = «Option.None [W]» n = «W.Fist»)})",
        "(define a : [Tr W] = (Tr.Node l = «Tr.Leaf [W]» v = «W.Fist» r = «Tr.Leaf [W]»))",
        "(define a : [List [Option W]] = (list «Option.None [W]» (Option.Some «W.Fist»)))",
        "(define a : [List [Option W]] = (list (Option.Some «W.Fist») «Option.None [W]»))",
        "(define a : [Array [Option W] 2] = (array «Option.None [W]» (Option.Some «W.Fist»)))",
        "(define a : [Tr [Option i32]] = (Tr.Node l = «Tr.Leaf [Option i32]» v = «Option.None [i32]» r = «Tr.Leaf [Option i32]»))",
        // further in
        "(define a : [Option [St W]] = (Option.Some (St o = «Option.None [W]» n = «W.Fist»)))",
        "(define a : [Pair [List [Option W]] i32] = (Pair (list «Option.None [W]» (Option.Some «W.Fist»)) 1))",
        "(define a : [Box [List [Option [St W]]]] = (box (list (Option.Some (St o = «Option.None [W]» n = «W.Fist»)) «Option.None [St W]»)))",
        "(define a : [Tr W] = (Tr.Node l = (Tr.Node l = «Tr.Leaf [W]» v = «W.Fist» r = «Tr.Leaf [W]») v = w r = «Tr.Leaf [W]»))",
        // through a form
        "(define a : [St W] = (if c (St o = «Option.None [W]» n = «W.Fist») (St o = «Option.None [W]» n = «W.Sword»)))",
        "(define a : [St W] = (match 1 0 => (St o = «Option.None [W]» n = «W.Fist») _ => (do (print \"x\") (St o = «Option.None [W]» n = «W.Sword»))))",
        "(define a : [St W] = (St o = (if c «Option.None [W]» (Option.Some «W.Fist»)) n = (do «W.Fist»)))",
        "(define a : [List [Option W]] = (list (if c «Option.None [W]» (match 1 0 => «Option.None [W]» _ => (Option.Some «W.Fist»)))))",
        // where another value says the type of the whole
        "(define a = (tk2 (St o = «Option.None [W]» n = «W.Fist»)))",
        "(define a = (two (St o = «Option.None [W]» n = «W.Fist») (St o = «Option.None [W]» n = w)))",
        "(define a = (two (St o = «Option.None [W]» n = w) (St o = «Option.None [W]» n = «W.Fist»)))",
        "(define a = (list (St o = «Option.None [W]» n = «W.Fist») (St o = «Option.None [W]» n = w)))",
        "(define a = (if c (St o = «Option.None [W]» n = «W.Fist») (St o = «Option.None [W]» n = w)))",
        "(define a = (Tr.Node l = (Tr.Node l = «Tr.Leaf [W]» v = «W.Fist» r = «Tr.Leaf [W]») v = w r = «Tr.Leaf [W]»))",
        // the function is what is wanted, so W.Fist is right
        "(define a : [St [-> W]] = (St o = «Option.None [-> W]» n = W.Fist))",
    ]);
    // what is not known outside is as the value beside the variant says
    let part = "(define a : [St nope] = (St o = Option.None n = 1))";
    let got = reports_of_each(&[part.to_string()]);
    let says = "Option.None is a constructor, a [-> [Option i32]], where an [Option i32] is expected; write (Option.None [i32])";
    let uncalled = format!("(uncalled_variant): {says}");
    assert_eq!(got[0], ["(name): nope is not bound", &uncalled], "{part}");
}

#[test]
fn a_suggested_type_argument_does_not_come_from_a_mistake() {
    // #uncalled_variant: the type of a bare variant does not say what the variant
    // beside it needs, since it may lack its call. Each report that suggests
    // something is shown by that alone
    let shown = |r: &String| {
        let suggested = r.split_once("; write ").map(|(_, call)| call.to_string());
        let suggested = suggested.filter(|call| !call.starts_with("it in"));
        suggested.unwrap_or_else(|| r.split_once("): ").unwrap().1.to_string())
    };
    let cases: &[(&str, &[&str])] = &[
        // the type of the whole reaches the variant whatever is wrong with the call:
        // an argument left out, one too many or twice
        (
            "(define a : [Tr W] = (Tr.Node l = Tr.Leaf v = W.Fist))",
            &["r has no default", "(Tr.Leaf [W])"],
        ),
        (
            "(define a : [Tr W] = (Tr.Node l = Tr.Leaf v = 5))",
            &["r has no default", "(Tr.Leaf [W])"],
        ),
        (
            "(define a : [G [St W]] = (G a = (St o = Option.None n = W.Fist)))",
            &["b has no default", "(Option.None [W])"],
        ),
        (
            "(define a : [Pair [Option W] W] = (Pair Option.None W.Fist 3))",
            &["Pair takes two arguments", "(Option.None [W])"],
        ),
        (
            "(define a : [St W] = (St o = Option.None n = W.Fist n = w))",
            &["n is bound twice", "(Option.None [W])"],
        ),
        (
            "(define a : [St W] = (St o = Option.None n = W.Fist zz = 1))",
            &["St has no parameter zz", "(Option.None [W])"],
        ),
        // another length, or an array for a list or a box
        (
            "(define a : [Array [Option W] 3] = (array Option.None (Option.Some W.Fist)))",
            &[
                "expected an [Array [Option W] 3] for the define's annotation, found an [Array [Option [-> W]] 2]",
                "(Option.None [W])",
            ],
        ),
        (
            "(define a : [List [Option W]] = (array Option.None (Option.Some W.Fist)))",
            &[
                "expected a [List [Option W]] for the define's annotation, found an [Array [Option [-> W]] 2]",
                "(Option.None [W])",
            ],
        ),
        (
            "(define a : [Box [St W]] = (list (St o = Option.None n = W.Fist)))",
            &[
                "expected a [Box [St W]] for the define's annotation, found a [List [St [-> W]]]",
                "(Option.None [W])",
            ],
        ),
        // a source that is unbound or of another type
        (
            "(define a : [St W] = (St ..nope o = Option.None n = W.Fist))",
            &[
                "nope is not bound",
                "expected a [St W] for the define's annotation, found a [St [-> W]]",
                "(Option.None [W])",
            ],
        ),
        (
            "(define a : [St W] = (St ..w o = Option.None n = W.Fist))",
            &[
                "expected a [St W] for the define's annotation, found a [St [-> W]]",
                "w is a W, not a [St [-> W]]",
                "(Option.None [W])",
            ],
        ),
        (
            "(define a : [Option [St i32]] = (Option.Some (St ..sw o = Option.None)))",
            &[
                "expected an [Option [St i32]] for the define's annotation, found an [Option [St W]]",
                "(Option.None [i32])",
            ],
        ),
        // where it does not, or there is none, the reader fills it in
        (
            "(define a = (St o = Option.None n = W.Fist))",
            &["(Option.None [T])"],
        ),
        (
            "(define a = (Tr.Node l = Tr.Leaf v = W.Fist r = Tr.Leaf))",
            &["(Tr.Leaf [T])", "(Tr.Leaf [T])"],
        ),
        (
            "(define a = (list Option.None (Option.Some W.Fist)))",
            &["(Option.None [T])"],
        ),
        (
            "(define a = (if c (St o = Option.None n = W.Fist) (St o = Option.None n = W.Sword)))",
            &["(Option.None [T])", "(Option.None [T])"],
        ),
        (
            "(define a = (match 1 0 => Option.None _ => (Option.Some W.Fist)))",
            &["(Option.None [T])"],
        ),
        (
            "(define a = {pick Option.None W.Fist W.Sword})",
            &["(Option.None [T])"],
        ),
        (
            "(define a = (St o = Option.None n = {same W.Fist}))",
            &["(Option.None [T])"],
        ),
        // through a name for it, or for a value with it
        (
            "(define a = (do (let f = W.Fist) (St o = Option.None n = f)))",
            &["(Option.None [T])"],
        ),
        (
            "(define a = (St o = Option.None n = oneof))",
            &["(Option.None [T])"],
        ),
        (
            "(define a = (match (Pair (Option.Some W.Fist) 1) (Pair g _) => (list Option.None g)))",
            &["(Option.None [T])"],
        ),
        // through the source of a copy, whatever else is wrong
        (
            "(define a = (St ..sf o = Option.None))",
            &["(Option.None [T])"],
        ),
        (
            "(define a = (eqs1 (St ..sf o = Option.None)))",
            &["(Option.None [T])", "functions cannot be compared"],
        ),
        (
            "(define a = (St ..sf o = Option.None n = w))",
            &["(Option.None [T])", "sf is a [St [-> W]], not a [St W]"],
        ),
        (
            "(define a = (St ..sw o = Option.None))",
            &["(Option.None [W])"],
        ),
        // for each part of the type by itself
        (
            "(define a = (list Tw.X (Tw.Y a = W.Fist b = 1)))",
            &["(Tw.X [A] [i32])"],
        ),
        (
            "(define a = (match (Pair W.Fist mki) (Pair g h) => (list Tw.X (Tw.Y a = g b = h))))",
            &["(Tw.X [A] [-> i32])"],
        ),
        (
            "(define a = (H o = Tw.X n = W.Fist))",
            &["(Tw.X [-> W] [B])"],
        ),
        // where a bound on it fails, or settles another parameter from it
        (
            "(define a = (e2 Option.None W.Fist Option.None))",
            &["(Option.None [T])", "(Option.None [T])"],
        ),
        (
            "(define a = (b2 (list W.Fist) Option.None))",
            &["(Option.None [T])"],
        ),
        // where a function is wanted, the variant is right and says its type
        (
            "(define a = {fof W.Fist Option.None mkw})",
            &["(Option.None [W])"],
        ),
        (
            "(define a = {fof {if c W.Fist W.Sword} Option.None mkw})",
            &["(Option.None [W])"],
        ),
        (
            "(define a = {fof Option.None [i32] Option.None mkw})",
            &["(Option.None [Option i32])"],
        ),
        (
            "(define a = {fof2 (Option.Some W.Fist) Option.None mkw})",
            &["(Option.None [W])"],
        ),
        // where a bound carries the variant's type, only what comes from it is open
        (
            "(define a = (push (list (Option.Some W.Fist)) Option.None))",
            &["(Option.None [T])"],
        ),
        (
            "(define a : [List [Option W]] = (push (list (Option.Some W.Fist)) Option.None))",
            &[
                "expected a [List [Option W]] for the define's annotation, found a [List [Option [-> W]]]",
                "(Option.None [T])",
            ],
        ),
        (
            "(define a = (list Option.None (unbox (box (Option.Some W.Fist)))))",
            &["(Option.None [T])"],
        ),
        (
            "(define a = (push (list (Tw.Y a = 1 b = W.Fist)) Tw.X))",
            &["(Tw.X [i32] [B])"],
        ),
        (
            "(define a = (push (list (Tw.Y a = mki b = W.Fist)) Tw.X))",
            &["(Tw.X [-> i32] [B])"],
        ),
        // an impl for the function itself says another type
        (
            "(define a = (rn W.Fist Option.None))",
            &["(Option.None [W])"],
        ),
        // a value that disagrees with one before it says nothing
        (
            "(define a = (three (Option.Some W.Fist) Option.None (Option.Some 1)))",
            &[
                "(Option.None [T])",
                "T is [Option [-> W]] from (Option.Some W.Fist) but [Option i32] from (Option.Some 1)",
            ],
        ),
        (
            "(define a = (tkfn (Option.Some W.Fist) {fn |x : W -> i32| 1} Option.None))",
            &[
                "(Option.None [T])",
                "T is [-> W] from (Option.Some W.Fist) but i32 from {fn |x : W -> i32| 1}",
            ],
        ),
        (
            "(define a = (three (Pair W.Fist Option.None) (Pair 1 (Option.Some 2)) (Pair mkw Option.None)))",
            &[
                "Option.None [T]",
                "Option.None [T]",
                "T is [Pair [-> W] ?] from (Pair W.Fist Option.None) but [Pair i32 [Option i32]] from (Pair 1 (Option.Some 2))",
            ],
        ),
        (
            "(define a = (if c (Pair W.Fist Option.None) (Pair 1 (Option.Some 2))))",
            &[
                "Option.None [T]",
                "the branches are a [Pair [-> W] ?] and a [Pair i32 [Option i32]]",
            ],
        ),
        (
            "(define a = (if c (Pair (Option.Some w) 1) (Pair Option.None w)))",
            &[
                "Option.None [T]",
                "the branches are a [Pair [Option W] i32] and a [Pair ? W]",
            ],
        ),
        (
            "(define a = (match 1 0 => (Pair W.Fist Option.None) _ => (Pair 1 (Option.Some 2))))",
            &[
                "Option.None [T]",
                "the arms are a [Pair [-> W] ?] and a [Pair i32 [Option i32]]",
            ],
        ),
        (
            "(define a = (list (Pair W.Fist Option.None) (Pair 1 (Option.Some 2))))",
            &[
                "Option.None [T]",
                "a [Pair [-> W] ?] and a [Pair i32 [Option i32]] in one list",
            ],
        ),
        // beside another mistake too
        (
            "(define a : W = (pick Option.None W.Fist))",
            &["r has no default", "(Option.None [T])"],
        ),
        (
            "(define a = (pick Option.None W.Fist nope))",
            &[
                "nope is not bound",
                "(Option.None [T])",
                "the call gives a function, a [-> W]; write it in { }",
            ],
        ),
        (
            "(define a = (if c (St o = Option.None n = W.Fist) nope))",
            &["nope is not bound", "(Option.None [T])"],
        ),
        (
            "(define a = (list Option.None (Option.Some W.Fist) nope))",
            &["nope is not bound", "(Option.None [T])"],
        ),
        (
            "(define a = (St o = Option.None n = W.Fist zz = 1))",
            &["St has no parameter zz", "(Option.None [T])"],
        ),
        // so with the type arguments of a call
        (
            "(define a : [Two W i32] = (Two.One v = W.Fist))",
            &["(W.Fist)", "Two.One [A] [B]"],
        ),
        ("(define a = (Two.One v = W.Fist))", &["Two.One [A] [B]"]),
        ("(define a = (b1 (list W.Fist)))", &["b1 [C] [T] [U]"]),
        // the type alone decides, so a function that is meant leaves it open too
        (
            "(define a = (St o = Option.None n = mkw))",
            &["(Option.None [T])"],
        ),
        (
            "(define a = (Pair (St o = Option.None n = {mkf 1}) nope))",
            &["nope is not bound", "(Option.None [T])"],
        ),
        ("(define a = (Two.One v = mkw))", &["Two.One [A] [B]"]),
        // a struct with no fields counts as such a variant
        (
            "(define a = (e2 Option.None Un Option.None))",
            &["(Option.None [T])", "(Option.None [T])"],
        ),
        (
            "(define a = (pick Option.None Un un))",
            &[
                "(Option.None [T])",
                "T is [-> Un] from Un but Un from un",
                "the call gives a function, a [-> Un]; write it in { }",
            ],
        ),
        (
            "(define a = (list (St o = Option.None n = Un) (St o = (Option.None [Un]) n = un)))",
            &[
                "(Option.None [T])",
                "a [St [-> Un]] and a [St Un] in one list",
            ],
        ),
        (
            "(define a = (eqs1 (St o = Option.None n = Un)))",
            &["(Option.None [T])", "functions cannot be compared"],
        ),
        (
            "(define a = (St o = Option.None n = Ph [i32]))",
            &["(Option.None [T])"],
        ),
        // not a struct with fields, or an enum whose variants all have some
        (
            "(define a = (St o = Option.None n = {fn |-> Pt| (Pt)}))",
            &["(Option.None [-> Pt])"],
        ),
        (
            "(define a = (St o = Option.None n = {fn |-> Full| (Full.A x = 1)}))",
            &["(Option.None [-> Full])"],
        ),
        // a type that is written counts, there or for a whole around it
        (
            "(define a : [List [Option [-> W]]] = (list Option.None (Option.Some mkw)))",
            &["(Option.None [-> W])"],
        ),
        (
            "(define a = (list [[Option [-> W]]] Option.None (Option.Some W.Fist)))",
            &["(Option.None [-> W])"],
        ),
        (
            "(define a = (Pair (H o = Tw.X n = 1) nope))",
            &["nope is not bound", "(Tw.X [-> W] [i32])"],
        ),
        (
            "(define a = (if c (St o = Option.None n = w) nope))",
            &["nope is not bound", "(Option.None [W])"],
        ),
        (
            "(define a = (Pair (tkf Option.None) nope))",
            &["nope is not bound", "(Option.None [-> W])"],
        ),
        (
            "(define a = (Pair (St [[-> W]] o = Option.None n = W.Fist) nope))",
            &["nope is not bound", "(Option.None [-> W])"],
        ),
    ];
    let more = "(define pick = {fn [forall T] |x : [Option T] v : T r : T -> T| v})
(define tkf = {fn |x : [Option [-> W]] -> Unit| ()})
(enum [Two A B] One |v : A| Other |b : B|)
(struct [H T] |o : [Tw [-> W] T] n : T|)
(impl [PartialEq W] == = {fn |x : W y : W -> bool| true})
(define mkw = {fn |-> W| w})
(define mkf = {fn |n : i32 -> [-> W]| mkw})
(define mki = {fn |-> i32| 1})
(struct Un ||)
(struct [Ph T] ||)
(struct Pt |x : i32 = 1|)
(define un = (Un))
(impl [PartialEq Un] == = {fn |x : Un y : Un -> bool| true})
(enum Full A |x : i32| B |y : i32|)
(define sf = (St o = (Option.Some W.Fist) n = W.Fist))
(define eqs1 = {fn [forall T with [PartialEq T]] |x : [St T] -> bool| true})
(define tkfn = {fn [forall T] |a : [Option T] f : [W -> T] o : [Option T] -> Unit| ()})
(define same = {fn [forall T] |x : T -> T| x})
(define e2 = {fn [forall T U with [PartialEq T]] |x : [Option T] y : T z : [Option U] -> bool| (== y y)})
(define b1 = {fn [forall C T U with [Push C T]] |c : C -> [Option U]| (panic \"\")})
(define b2 = {fn [forall C T with [Push C T]] |c : C o : [Option T] -> C| c})
(trait [Runs F O] given F runs : [F -> O])
(impl [Runs [-> W] [Option W]] runs = {fn |f : [-> W] -> [Option W]| (Option.None [W])})
(define oneof = {if c W.Fist W.Sword})
(define fof = {fn [forall T U] |f : [-> T] o : [Option T] u : U -> U| u})
(define fof2 = {fn [forall T U] |f : [Option [-> T]] o : [Option T] u : U -> U| u})
(define rn = {fn [forall F O with [Runs F O]] |f : F o : O -> Unit| ()})";
    for (item, want) in cases {
        let t = typed(&format!("{VARIANTS}{more}\n{item}"));
        let mut got: Vec<String> = t.reports.iter().map(shown).collect();
        got.sort();
        let mut want = want.to_vec();
        want.sort_unstable();
        assert_eq!(got, want, "{item}");
    }
}

#[test]
fn a_bracket_in_a_comment_is_no_type_argument() {
    // #uncalled_variant, #comments: only a type argument that is written says what
    // the values in a call are
    let fist = "(uncalled_variant): W.Fist is a constructor, a [-> W], where a W is expected; write (W.Fist)";
    let none = |t: &str| {
        let ty = format!("[Option {t}]");
        format!(
            "(uncalled_variant): Option.None is a constructor, a [-> {ty}], where an {ty} is expected; write (Option.None [{t}])"
        )
    };
    let whole = |want: &str, found: &str| {
        format!("(type_mismatch): expected a {want} for the define's annotation, found a {found}")
    };
    for (item, want) in [
        (
            "(define a : [List W] = (list ; as in [Fist]\nW.Fist))",
            vec![fist.to_string()],
        ),
        (
            "(define a : [St W] = (St ; as in [Fist]\no = Option.None n = W.Fist))",
            vec![none("W"), fist.to_string()],
        ),
        (
            "(define a : [Option W] = (Option.Some ; [\nW.Fist))",
            vec![fist.to_string()],
        ),
        // a type argument that is written does
        (
            "(define a : [List W] = (list ; no\n[[-> W]] W.Fist))",
            vec![whole("[List W]", "[List [-> W]]")],
        ),
        (
            "(define a : [St W] = (St [[-> W]] o = (Option.Some W.Fist) n = W.Fist))",
            vec![whole("[St W]", "[St [-> W]]")],
        ),
    ] {
        // on the lines of one item
        let t = typed(&format!("{VARIANTS}{item}"));
        let says = |r: &String| r.split_once(": error ").unwrap().1.to_string();
        let got: Vec<String> = t.reports.iter().map(says).collect();
        assert_eq!(got, want, "{item}");
    }
}

#[test]
fn a_bare_variant_in_a_copy_is_uncalled() {
    // #uncalled_variant, #copy_source: the source says every type argument, so a
    // bare variant given for a field lacks its call
    let w = ", a [-> W], where a W is expected";
    assert_uncalled(&[("(define a = (G ..gw a = @))", "W.Fist", w, "(W.Fist)", "")]);
    assert_all_uncalled(&[
        "(define a : [G W] = (G ..gw a = «W.Fist»))",
        "(define a = (G ..gw a = (if c «W.Fist» (do «W.Sword»))))",
        "(define a = (G ..gw a = (if c «W.Fist» w)))",
        "(define a = (G ..gw b = 2 a = «W.Fist»))",
        "(define a = (Option.Some (G ..gw a = «W.Fist»)))",
        "(define a = (St ..sw n = «W.Fist»))",
        "(define a = (St ..sw o = (Option.Some «W.Fist»)))",
        "(define a = (St ..sw o = «Option.None [W]» n = «W.Fist»))",
        "(define a = (St ..sw n = «W.Fist» o = «Option.None [W]»))",
        "(define a : [Option [St W]] = (Option.Some (St ..sw o = «Option.None [W]» n = «W.Fist»)))",
        "(define a = (G2 ..gg a = «W.Fist» b = «W.Sword»))",
        "(define a = (G2 ..gg p = (Pair «W.Fist» «W.Sword»)))",
        "(define a = (G2 ..gg p = (Pair «W.Fist» w) b = w))",
    ]);
    let check = |item: &str, want: &[&str]| {
        let got = reports_of_each(&[item.to_string()]);
        assert_eq!(got[0], want, "{item}");
    };
    // beside another mistake
    let uncalled = "(uncalled_variant): W.Fist is a constructor, a [-> W], where a W is expected; write (W.Fist)";
    check(
        "(define a = (G2 ..gg a = W.Fist b = 5))",
        &[
            "(type_mismatch): gg is a [G2 W W], not a [G2 W i32]",
            uncalled,
        ],
    );
    check(
        "(define a = (St ..sw n = W.Fist o = (Option.Some 5)))",
        &[
            "(type_mismatch): T is [-> W] from W.Fist but i32 from (Option.Some 5)",
            uncalled,
        ],
    );
    check(
        "(define a : [G i32] = (G ..gw a = W.Fist))",
        &[
            uncalled,
            "(type_mismatch): expected a [G i32] for the define's annotation, found a [G W]",
        ],
    );
    let none = "(uncalled_variant): Option.None is a constructor, a [-> [Option W]], where an [Option W] is expected; write (Option.None [W])";
    check(
        "(define a = (St ..sw o = Option.None n = 5))",
        &[none, "(type_mismatch): sw is a [St W], not a [St i32]"],
    );
    // the call is not what is missing
    check(
        "(define a = (G ..gw a = 5))",
        &["(type_mismatch): gw is a [G W], not a [G i32]"],
    );
    let is_fn = "(type_mismatch): gw is a [G W], not a [G [-> W]]";
    check("(define a = (G ..gw a = {fn |-> W| w}))", &[is_fn]);
    let open = "(type_mismatch): gi is a [G i32], not a [G [-> W]]";
    check("(define a = (G ..gi a = W.Fist))", &[open]);
    for item in [
        "(define a = (G ..gf a = W.Fist))",
        "(define a = (G ..gw b = 2))",
        "(define a = (G ..gw a = (W.Fist)))",
    ] {
        check(item, &[]);
    }
}

#[test]
fn a_bare_variant_of_another_module() {
    // #uncalled_variant, #prefix_qualified_access: the call has the names that the
    // file of the report can write
    let module = "(enum [Sh T] Dot Sq |a : T|)
(enum Pl Aa Bb)
(type Si = [Sh i32])
(define grab = {fn |x : [Sh i32] -> Unit| ()})
(define pl : Pl = (Pl.Aa))
(export Sh Pl Si grab pl)
";
    let sh = "a [-> [Sh i32]], where a [Sh i32] is expected";
    let of_pl = "a [-> [Sh Pl]], where a [Sh Pl] is expected";
    for (place, variant, says, call) in [
        (
            "(define a : [shapes::Sh i32] = @)",
            "shapes::Sh.Dot",
            sh,
            "(shapes::Sh.Dot [i32])",
        ),
        (
            "(define a : [shapes::Sh i32] = @)",
            "shapes::Sh.Dot [i32]",
            sh,
            "(shapes::Sh.Dot [i32])",
        ),
        (
            "(define a : shapes::Si = @)",
            "shapes::Sh.Dot",
            sh,
            "(shapes::Sh.Dot [i32])",
        ),
        (
            "(define a = (shapes::grab @))",
            "shapes::Sh.Dot",
            sh,
            "(shapes::Sh.Dot [i32])",
        ),
        (
            "(define a : [shapes::Sh shapes::Pl] = @)",
            "shapes::Sh.Dot",
            of_pl,
            "(shapes::Sh.Dot [shapes::Pl])",
        ),
        (
            "(define a = (list shapes::pl @))",
            "shapes::Pl.Aa",
            "T is Pl from shapes::pl",
            "(shapes::Pl.Aa)",
        ),
    ] {
        let check = |text: &str| {
            let main = format!("(mod geo::shapes)\n{}\n{MAIN}", place.replace('@', text));
            typed_files(&[("main", &main), ("geo::shapes", module)]).reports
        };
        let is = if says.starts_with("T is") {
            "constructor;"
        } else {
            "constructor,"
        };
        let want = format!(
            "src/main.tsc:2: error (uncalled_variant): {variant} is a {is} {says}; write {call}"
        );
        assert_eq!(check(variant), [want], "{place}");
        assert_eq!(check(call), [""; 0], "{place} with {call}");
    }
}

#[test]
fn a_bare_variant_of_a_type_that_the_file_cannot_name() {
    // #uncalled_variant, #prefix_qualified_access: a type argument that the file
    // of the report has no name for is left to the reader, as one that is not known
    let shapes = "(enum Pl Aa Bb) (export Pl)\n";
    let other = "(mod lib::shapes)
(enum [Tw A B] X Y |a : A b : B|)
(enum [En T] A)
(enum Own Aa)
(define grab = {fn |x : [Option shapes::Pl] -> Unit| ()})
(define list_of = {fn |x : [Option [List shapes::Pl]] -> Unit| ()})
(define fn_of = {fn |x : [Option [shapes::Pl -> u8]] -> Unit| ()})
(define two_of = {fn |x : [Tw shapes::Pl i32] -> Unit| ()})
(define own_of = {fn |x : [Option Own] -> Unit| ()})
(define en_of = {fn |x : [En shapes::Pl] -> Unit| ()})
(define en : [En shapes::Pl] = (En.A [shapes::Pl]))
(define some = (Option.Some (shapes::Pl.Aa)))
(define none = Option.None [shapes::Pl])
(type Op = [Option shapes::Pl])
(export Tw En grab list_of fn_of two_of own_of en_of en some none Op)
";
    let check = |mods: &str, items: &str, call: &str| {
        let main = format!("(mod geo::other) {mods}\n{items}\n{MAIN}");
        let files = [
            ("main", &main[..]),
            ("geo::other", other),
            ("lib::shapes", shapes),
        ];
        let t = typed_files(&files);
        assert_eq!(t.reports.len(), 1, "{items}\n{}", t.reports.join("\n"));
        let start = "src/main.tsc:2: error (uncalled_variant): ";
        assert!(t.reports[0].starts_with(start), "{items}\n{}", t.reports[0]);
        let said = t.reports[0].split_once("; write ").unwrap().1;
        assert_eq!(said, call, "{items}");
    };
    let grab = "(define a = (other::grab Option.None))";
    for (items, call) in [
        (grab, "(Option.None [T])"),
        ("(define a : other::Op = Option.None)", "(Option.None [T])"),
        (
            "(define a = (list other::some Option.None))",
            "(Option.None [T])",
        ),
        (
            "(define a = (other::list_of Option.None))",
            "(Option.None [T])",
        ),
        (
            "(define a = (other::fn_of Option.None))",
            "(Option.None [T])",
        ),
        // a type that its module does not export
        (
            "(define a = (other::own_of Option.None))",
            "(Option.None [T])",
        ),
        (
            "(define a = (other::en_of other::En.A))",
            "(other::En.A [T])",
        ),
        (
            "(define a = (other::two_of other::Tw.X))",
            "(other::Tw.X [A] [i32])",
        ),
        // the file's own type of that name is another
        (
            "(enum Pl Zz) (define a = (other::grab Option.None))",
            "(Option.None [T])",
        ),
        // and what the parameter's name stands for here is another type too
        (
            "(enum T Zz) (define a = (other::grab Option.None))",
            "(Option.None [_])",
        ),
        (
            "(define a = {fn [forall T] |x : T -> Unit| (other::grab Option.None)})",
            "(Option.None [_])",
        ),
        (
            "(define a = {fn [forall T] |x : T -> Unit| (do (let f = {fn [forall U] |y : [Option U] -> Unit| ()}) (f Option.None))})",
            "(Option.None [_])",
        ),
    ] {
        check("", items, call);
    }
    check("(mod lib::shapes)", grab, "(Option.None [shapes::Pl])");
    // a pattern takes no type argument, and a name that is bound needs none
    check(
        "",
        "(define a = (match other::en other::En.A => 1))",
        "(other::En.A)",
    );
    check(
        "",
        "(define a = (other::grab other::none))",
        "(other::none), or (Option.None [shapes::Pl]) where other::none is bound",
    );
}

#[test]
fn a_bare_variant_that_another_module_binds() {
    // #uncalled_variant, #fieldless_variant_pattern: the call at the binding is as
    // that module writes it, and the pattern as this one does, if it can
    let check = |export: &str, item: &str, want: &[&str]| {
        let module = format!(
            "(enum Pl Aa Bb)
(impl [PartialEq Pl] == = {{fn |x : Pl y : Pl -> bool| true}})
(define pl = (Pl.Bb))
(define bare = Pl.Aa)
(export {export})"
        );
        let main = format!("(mod geo::shapes)\n{item}\n{MAIN}");
        let t = typed_files(&[("main", &main), ("geo::shapes", &module)]);
        let start = "src/main.tsc:2: error (uncalled_variant): shapes::bare is Pl.Aa";
        let want: Vec<String> = want.iter().map(|w| format!("{start}{w}")).collect();
        assert_eq!(t.reports, want, "{item}");
    };
    let says = ", bound without a call; T is Pl from shapes::pl; write (shapes::bare)";
    let there = ", or (Pl.Aa) where shapes::bare is bound";
    let list = "(define a = (list shapes::pl shapes::bare))";
    check("Pl pl bare", list, &[&format!("{says}{there}")]);
    // the function is wanted elsewhere
    let more = format!("{list} (define b = (shapes::bare))");
    check("Pl pl bare", &more, &[says]);
    let pattern = "(define a = (match shapes::pl ^shapes::bare => 1 _ => 2))";
    let says = ", bound without a call; write (shapes::Pl.Aa)";
    check("Pl pl bare", pattern, &[&format!("{says}{there}")]);
    let says = ", bound without a call; write the call of that variant";
    check("pl bare", pattern, &[&format!("{says}{there}")]);
}

#[test]
fn a_name_in_the_wrong_place_is_called_what_it_is() {
    // #casts_are_methods, #parameter_kind_errors, #value_of
    let bare = |t: &str| {
        format!("3: error (type): {t} is a type, not a value; as a type argument, write [{t}]")
    };
    let value = "(trait [Sh T] sh : [T -> u8]) (struct Rod |x : u8|) (define two = 2)
(define g = {fn [forall T (N : usize)] |x : T y : [Array u8 N] -> Unit| ()})
(define a = @)";
    assert_reports(&[
        (value, "u8", &[&bare("u8")]),
        (value, "u8.max", &[&bare("u8")]),
        (value, "(bool 1)", &[&bare("bool")]),
        (value, "(as Unit 1)", &[&bare("Unit")]),
        // [List] is no type argument
        (
            value,
            "List",
            &["3: error (type): List is a type, not a value"],
        ),
        (
            value,
            "(len Box)",
            &["3: error (type): Box is a type, not a value"],
        ),
    ]);
    for (name, noun) in [
        ("u8", "type"),
        ("Option", "type"),
        ("Rod", "type"),
        ("Lt", "built-in bound"),
        ("Sh", "trait"),
        ("print", "special form"),
        ("list", "built-in function"),
        ("sh", "method"),
        ("two", "define"),
    ] {
        let found = format!("3: error (type): N expects a usize value, found the {noun} {name}");
        assert_reports(&[
            (
                value,
                &format!("(value_of [{name}])"),
                &[&format!(
                    "3: error (type): {name} is a {noun}, not a value argument"
                )],
            ),
            (
                value,
                &format!("(g [u8] [{name}] 1 (array 1_u8))"),
                &[&found],
            ),
            (
                value,
                &format!("{{fn |x : [Array u8 {name}] -> Unit| ()}}"),
                &[&found],
            ),
            (
                value,
                &format!("{{fn |x : [Array u8 (+ 1 {name})] -> Unit| ()}}"),
                &[&found],
            ),
        ]);
    }
    // with arguments, it is what its head names
    for (form, noun) in [
        ("List u8", "type"),
        ("Option u8", "type"),
        ("Rod u8", "type"),
        ("u8 -> u8", "type"),
        ("Sh u8", "trait"),
        ("Lt 1 2", "built-in bound"),
        ("Le 1 2", "built-in bound"),
        ("print u8", "special form"),
        ("list u8", "built-in function"),
        ("sh u8", "method"),
        ("two u8", "define"),
    ] {
        let found = format!("3: error (type): N expects a usize value, found a {noun}");
        let no_value = format!("3: error (type): [{form}] is a {noun}, not a value argument");
        assert_reports(&[
            (value, &format!("(value_of [[{form}]])"), &[&no_value]),
            (value, &format!("(value_of [[[{form}]]])"), &[&no_value]),
            (
                value,
                &format!("(g [u8] [[{form}]] 1 (array 1_u8))"),
                &[&found],
            ),
            (
                value,
                &format!("{{fn |x : [Array u8 [{form}]] -> Unit| ()}}"),
                &[&found],
            ),
            (
                value,
                &format!("{{fn |x : [Array u8 (+ 1 [{form}])] -> Unit| ()}}"),
                &[&found],
            ),
        ]);
    }
    // and so in another module
    let t = typed_files(&[
        (
            "main",
            "(mod lib::geo)
(define a = (value_of [geo::Sh]))
(define b = (value_of [[geo::Sh u8]]))
(define c = {fn |x : [Array u8 geo::Sh] -> Unit| ()})
(define d = {fn |x : [Array u8 [geo::Sh u8]] -> Unit| ()})
(define e = {fn |x : [Array u8 [geo::two u8]] -> Unit| ()})
(define main = {fn |-> Unit| ()})
",
        ),
        (
            "lib::geo",
            "(trait [Sh T] sh : [T -> u8])\n(define two = 2)\n(export Sh two)\n",
        ),
    ]);
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (type): geo::Sh is a trait, not a value argument",
            "src/main.tsc:3: error (type): [geo::Sh u8] is a trait, not a value argument",
            "src/main.tsc:4: error (type): N expects a usize value, found the trait geo::Sh",
            "src/main.tsc:5: error (type): N expects a usize value, found a trait",
            "src/main.tsc:6: error (type): N expects a usize value, found a define",
        ]
    );
}

#[test]
fn a_type_where_a_value_is_wanted_is_shown_whole() {
    // #value_of, #one_argument_per_bracket: in one pair of brackets, however many
    // are written
    let program = "(define a = (value_of @))";
    for (written, shown) in [
        ("[u8]", "u8"),
        ("[ u8 ]", "u8"),
        ("[List u8]", "[List u8]"),
        ("[[List u8]]", "[List u8]"),
        ("[ [List u8] ]", "[List u8]"),
        ("[[List [List u8]]]", "[List [List u8]]"),
        ("[u8 -> u8]", "[u8 -> u8]"),
        ("[[u8 -> u8] -> [List u8]]", "[[u8 -> u8] -> [List u8]]"),
        ("[[[u8 -> u8] -> [List u8]]]", "[[u8 -> u8] -> [List u8]]"),
        ("[[forall T] T -> T]", "[[forall T] T -> T]"),
        ("[[[forall T] T -> T]]", "[[forall T] T -> T]"),
        // a bracket in a comment is none of the type's
        ("[[List ; ]\nu8]]", "[List u8]"),
        ("[[[u8 ; [\n-> u8]]]", "[u8 -> u8]"),
    ] {
        let says = format!("1: error (type): {shown} is a type, not a value argument");
        assert_reports(&[(program, written, &[&says])]);
    }
    assert_reports(&[(
        program,
        "[(foo 1)]",
        &["1: error (type): foo is not a value operator"],
    )]);
}

#[test]
fn a_head_that_is_no_type_is_the_only_mistake_in_a_value_argument() {
    // #value_argument_forms: a name that is not bound, or a value parameter, which
    // takes no arguments
    let program = "(define f = {fn [forall (N : usize) T] |x : [Array T N] -> usize| @})";
    let field = "(define f = {fn [forall (N : usize) T] |x : [Array T @] -> usize| 1})";
    let unbound: &[&str] = &["1: error (name): NoSuch is not bound"];
    let takes_none: &[&str] = &["1: error (type): N takes no type arguments"];
    assert_reports(&[
        (program, "(value_of [N])", &[]),
        (program, "(value_of [[NoSuch u8]])", unbound),
        (program, "(value_of [(+ [NoSuch u8] 1)])", unbound),
        (program, "(value_of [[N 1]])", takes_none),
        (program, "(value_of [N 1])", takes_none),
        (program, "(value_of [(+ [N 1] 1)])", takes_none),
        (field, "(+ N 1)", &[]),
        (field, "[NoSuch u8]", unbound),
        (field, "(+ [NoSuch u8] 1)", unbound),
        (field, "[N 1]", takes_none),
        (field, "(+ [N 1] 1)", takes_none),
        // a type is one still, whatever is wrong in it
        (
            field,
            "[T 1]",
            &["1: error (type): N expects a usize value, found a type"],
        ),
        // each name that is not bound is a mistake
        (
            field,
            "[NoSuch NoTwo]",
            &[
                "1: error (name): NoSuch is not bound",
                "1: error (name): NoTwo is not bound",
            ],
        ),
    ]);
}

#[test]
fn a_type_with_no_brackets_is_no_argument_too_many() {
    // #casts_are_methods: the type argument lacks its [ ]
    let program = "(define n : u32 = 7)
(define plus = {fn |x : u8 -> u8| (+ x 1_u8)})
(define a = @)";
    let bare = "3: error (type): u64 is a type, not a value; as a type argument, write [u64]";
    let many = |f: &str| format!("3: error (arity): {f} takes one argument");
    assert_reports(&[
        (program, "(as [u64] n)", &[]),
        (program, "(as u64 n)", &[bare]),
        (program, "(as n u64)", &[bare]),
        (program, "(plus u64 1)", &[bare]),
        // with the type corrected or gone, there is one too many still
        (program, "(as [u64] n 2)", &[&many("as")]),
        (program, "(as u64 n 2)", &[bare, &many("as")]),
        (program, "(plus u64 1 2)", &[bare, &many("plus")]),
        (program, "(plus 1 2)", &[&many("plus")]),
        // an argument of its own that is wrong
        (
            program,
            "(as u64 nope)",
            &["3: error (name): nope is not bound", bare],
        ),
        (
            program,
            "(loop |i : u8 = 0 -> u8| (if (== i 3_u8) i (recur u64 1)))",
            &[bare],
        ),
        (
            program,
            "(loop |i : u8 = 0 -> u8| (if (== i 3_u8) i (recur u64 1 2)))",
            &[bare, &many("recur")],
        ),
        // a name of the program is a value, so it is one too many
        (
            "(struct Rod |x : u8|)
(define plus = {fn |x : u8 -> u8| (+ x 1_u8)})
(define a = @)",
            "(plus 1 Rod)",
            &[&many("plus")],
        ),
    ]);
}

#[test]
fn a_type_with_no_brackets_shifts_no_argument() {
    // #casts_are_methods, #positional_arguments: with one argument too many, the
    // type is meant for a type argument, so the others bind as they do without it
    let program = "(trait [Sh T] sh : [T -> u8]) (impl [Sh u8] sh = {fn |x : u8 -> u8| x})
(define n : u32 = 7) (define plus = {fn |x : u8 -> u8| (+ x 1_u8)})
(struct [Bx T] |x : T b : u8|)
(define same = {fn [forall T] |x : T -> T| x})
(define two = {fn [forall T] |x : T y : T -> T| x})
(define mix = {fn [forall T] |x : T y : string z : bool -> T| x})
(define ap = {fn [forall T U] |x : T y : U -> U| y})
(define need = {fn [forall T with [Sh T]] |x : T -> T| x})
(define size = {fn [forall (N : usize)] |x : [Array u8 N] y : u8 -> Unit| ()})
(define opt = {fn [forall T U] |x : T -> [Option U]| (Option.None [U])})
(define three = {fn [forall T] |x : T y : T z : T -> T| x})
(define items = {fn [forall T] |x : T y : T z : [List T] -> T| x})
(define sh_x = {fn [forall T U with [Sh T]] |x : T y : U -> U| y})
(trait [Op T U] given T) (impl [Op u8 bool]) (impl [Op bool u8]) (define i : i32 = 7)
(define op = {fn [forall T U with [Op T U]] |x : T y : U -> U| y})
(define a = {fn |-> Unit| (do";
    let bare = "error (type): u8 is a type, not a value; as a type argument, write [u8]";
    let string = "error (type): string is a type, not a value; as a type argument, write [string]";
    let list = "error (type): List is a type, not a value";
    let differs = |s: &str| format!("error (type_mismatch): expected {s}");
    let says = |s: &str| format!("error (type_mismatch): {s}");
    let many = |f: &str| format!("error (arity): {f} takes two arguments");
    let cases: &[(&str, &[&str])] = &[
        ("(get (list 1_u8) 0)", &[]),
        ("(get u8 (list 1_u8) 0)", &[bare]),
        ("(get (list 1_u8) u8 0)", &[bare]),
        ("(get (list 1_u8) 0 u8)", &[bare]),
        ("(append u8 (array 1_u8) (array 2_u8))", &[bare]),
        ("(mix u8 1 \"s\" true)", &[bare]),
        ("(two u8 1 y = 2)", &[bare]),
        ("(Bx u8 x = 1 b = 2)", &[bare]),
        // a later argument that is wrong too
        (
            "(get u8 (list 1_u8) \"a\")",
            &[
                bare,
                &differs("a usize for argument 2 of get, found a string"),
            ],
        ),
        (
            "(mix u8 1 2 true)",
            &[bare, &differs("a string for y, found an i32")],
        ),
        (
            "(mix u8 1 \"s\" 2)",
            &[bare, &differs("a bool for z, found an i32")],
        ),
        (
            "(plus u8 \"a\")",
            &[bare, &differs("a u8 for x, found a string")],
        ),
        // the arguments say what the type argument is
        (
            "(two u8 2_u8 true)",
            &[bare, &says("T is u8 from 2_u8 but bool from true")],
        ),
        (
            "(plus (same string \"a\"))",
            &[string, &differs("a u8 for x, found a string")],
        ),
        ("(need u8 2_u8)", &[bare]),
        (
            "(need u8 true)",
            &[bare, "error (impl): bool has no Sh impl"],
        ),
        (
            "(need u8 (list 1))",
            &[bare, "error (impl): [List i32] has no Sh impl"],
        ),
        ("(ap u8 1 true)", &[bare]),
        (
            "(plus (ap u8 1 true))",
            &[bare, &differs("a u8 for x, found a bool")],
        ),
        ("(size u8 (array 1_u8) 2)", &[bare]),
        ("(opt u8 1)", &[bare]),
        ("(same [u8] u8 1)", &[bare]),
        (
            "(same [u8] u8 true)",
            &[bare, &differs("a u8 for x, found a bool")],
        ),
        // but a number with no suffix may have another type with [ ]
        ("(two u8 1 2_u8)", &[bare]),
        ("(two u8 1 (plus 1_u8))", &[bare]),
        ("(plus (same u8 1))", &[bare]),
        ("(need u8 1)", &[bare]),
        ("(need u8 (if true 1 2))", &[bare]),
        ("(need u8 (do (print \"\") 1))", &[bare]),
        ("(need u8 (match n 7 => 1 _ => 2))", &[bare]),
        (
            "(need u8 (if true 1 \"a\"))",
            &[
                bare,
                "error (type_mismatch): the branches are an i32 and a string",
            ],
        ),
        ("(two List 1 2)", &[list]),
        ("(== n 1 u8)", &[bare]),
        ("(two u8 1 3000000000)", &[bare]),
        ("(two u8 -128 2_i8)", &[bare]),
        ("(two u8 1.5 2.5_f32)", &[bare]),
        ("(three u8 -1 300 (if true 1 (panic \"\")))", &[bare]),
        ("(op u8 true 5)", &[bare]),
        // it is still a number, whatever is done with the type
        (
            "(== 1 true u8)",
            &[bare, &says("T is i32 from 1 but bool from true")],
        ),
        (
            "(== u8 1 true)",
            &[bare, &says("T is i32 from 1 but bool from true")],
        ),
        (
            "(+ 1 \"a\" u8)",
            &[bare, &says("T is i32 from 1 but string from \"a\"")],
        ),
        (
            "(two u8 true 1)",
            &[bare, &says("T is bool from true but i32 from 1")],
        ),
        (
            "(append 1 (array 1_u8) u8)",
            &[
                bare,
                &differs("an [Array u8 ?] for argument 1 of append, found an i32"),
            ],
        ),
        (
            "(items u8 1 2 3)",
            &[bare, &differs("a [List ?] for z, found an i32")],
        ),
        // #float_literals_stay_float, #literal_fits_type
        (
            "(two 1_u8 2.5 u8)",
            &[bare, &says("T is u8 from 1_u8 but f64 from 2.5")],
        ),
        (
            "(two u8 1 2.5)",
            &[bare, &says("T is i32 from 1 but f64 from 2.5")],
        ),
        (
            "(two u8 -1 2_u8)",
            &[bare, &says("T is i32 from -1 but u8 from 2_u8")],
        ),
        (
            "(three u8 1 300 2_u8)",
            &[bare, &says("T is i32 from 300 but u8 from 2_u8")],
        ),
        (
            "(two u8 (if true i 1) 2_u8)",
            &[bare, &says("T is i32 from (if true i 1) but u8 from 2_u8")],
        ),
        // nor does it hide what a bound says of another argument
        (
            "(sh_x true 2 u8)",
            &[bare, "error (impl): bool has no Sh impl"],
        ),
        (
            "(op u8 1_u8 5)",
            &[
                bare,
                &says("U is i32 from 5, but the impl [Op u8 bool] gives bool"),
            ],
        ),
        // two of them, one more than the arguments that are too many
        ("(two u8 string 1 2)", &[bare, string]),
        ("(two u8 string 1)", &[bare, string]),
        // there are too many without it
        ("(two u8 1 2 3)", &[bare, &many("two")]),
        ("(get u8 (list 1_u8) 0 1)", &[bare, &many("get")]),
        // none is too many
        ("(two u8)", &["error (arity): y has no default", bare]),
        ("(two u8 1)", &[bare]),
        (
            "(loop |i : u8 = 0 s : string = \"\" -> u8| (if (== i 3_u8) i (recur u8 1 \"\")))",
            &[bare],
        ),
        (
            "(loop |i : u8 = 0 s : string = \"\" -> u8| (if (== i 3_u8) i (recur u8 1 2)))",
            &[bare, &differs("a string for the parameter, found an i32")],
        ),
    ];
    assert_calls(program, cases);
}

#[test]
fn what_a_left_out_argument_would_settle_is_not_asked_for() {
    // #omitted_arguments, #unsettled_type_parameter: the argument settles it
    // once it is there. What no argument settles is asked for still
    let program = "(trait [Open T U] given T) (impl [Open i32 u8]) (trait [Sh T] sh : [T -> u8])
(struct [Bx T] |x : T b : u8|) (struct [Sz (N : usize)] |xs : [Array u8 (+ N 1)]|)
(define same = {fn [forall T] |x : T -> T| x})
(define two = {fn [forall T U] |x : T y : U -> U| y})
(define dd = {fn [forall T U] |x : T -> [Option U]| (Option.None [U])})
(define all = {fn [forall T U X] |x : T y : [List U] z : u8 -> [Option X]| (Option.None [X])})
(define out = {fn [forall T U with [Open T U]] |x : T -> Unit| ()})
(define back = {fn [forall T U with [Open T U]] |x : U -> Unit| ()})
(define need = {fn [forall T U with [Sh T]] |x : T y : U -> Unit| ()})
(define items = {fn [forall (N : usize)] |x : [Array u8 N] -> Unit| ()})
(define more = {fn [forall (N : usize)] |x : [Array u8 (+ N 1)] -> Unit| ()})
(define dflt = {fn [forall T U] |x : T y : [List U] = (list [U]) -> Unit| ()})
(define a = {fn |g : [[forall T U] T -> [Option U]] -> Unit| (do
(let id = {fn [forall T U] |x : T -> [Option U]| (Option.None [U])})
(let me = {fn [forall T] |x : T -> T| x})";
    let lacks = |name: &str| format!("error (arity): {name} has no default");
    let takes = |f: &str, n: &str| format!("error (arity): {f} takes {n}");
    let open = |s: &str| format!("error (type): nothing settles {s}");
    let (x, y) = (&lacks("x"), &lacks("y"));
    let cases: &[(&str, &[&str])] = &[
        ("(same 1)", &[]),
        ("(same)", &[x]),
        ("(same [u8])", &[x]),
        ("(two)", &[x]),
        ("(two 1)", &[y]),
        ("(two y = 1)", &[x]),
        // what no argument settles
        ("(dd)", &[x, &open("U; write dd [T] [U]")]),
        ("(dd 1)", &[&open("U; write dd [i32] [U]")]),
        ("(dd [u8] [u8])", &[x]),
        // every argument that is left out counts, not only the one reported
        ("(all)", &[x, &open("X; write all [T] [U] [X]")]),
        ("(all [u8] [u8] [u8])", &[x]),
        ("(all 1 z = 1)", &[y, &open("X; write all [i32] [U] [X]")]),
        // one with a default is not left out
        ("(dflt)", &[x, &open("U; write dflt [T] [U]")]),
        ("(dflt y = (list 1))", &[x]),
        // the bound settles U from T, and nothing settles T from U
        ("(out)", &[x]),
        ("(back)", &[x, &open("T; write back [T]")]),
        // an argument settles N, but not where N is in an expression
        ("(items)", &[x]),
        ("(more)", &[x, &open("N; write more [N]")]),
        ("(Sz)", &[&lacks("xs"), &open("N; write Sz [N]")]),
        // constructors, built-ins and methods
        ("(Bx b = 1)", &[x]),
        (
            "(Bx b = \"b\")",
            &[
                x,
                "error (type_mismatch): expected a u8 for b, found a string",
            ],
        ),
        ("(Pair 1)", &[&lacks("second")]),
        ("(Option.Some)", &[&lacks("value")]),
        ("(Bx.x)", &[&takes("Bx.x", "one argument")]),
        ("(sh)", &[&takes("sh", "one argument")]),
        ("(get)", &[&takes("get", "two arguments")]),
        ("(map (list 1))", &[&takes("map", "two arguments")]),
        ("(append (array 1))", &[&takes("append", "two arguments")]),
        ("(as [u8])", &[&takes("as", "one argument")]),
        (
            "(as)",
            &[&takes("as", "one argument"), &open("To; write as [To]")],
        ),
        // a let's fn, a literal and a parameter
        ("(me)", &[x]),
        ("(id)", &[x, &open("U; write id [T] [U]")]),
        (
            "(g)",
            &[
                &takes("g", "one argument"),
                &open("U; g takes no type arguments, and no argument can settle U"),
            ],
        ),
        (
            "({fn [forall T] |x : T -> T| x})",
            &[&takes("the function", "one argument")],
        ),
        (
            "({fn [forall T] |x : u8 y : [List T] = (list [T]) -> Unit| ()} 1)",
            &[&takes("the function", "two arguments")],
        ),
        // the names or the number of the arguments are wrong
        ("(same 1 2)", &[&takes("same", "one argument")]),
        ("(two 1 2 3)", &[&takes("two", "two arguments")]),
        ("(two z = 2)", &["error (arity): two has no parameter z"]),
        ("(two 1 z = 2)", &["error (arity): two has no parameter z"]),
        // another argument that is wrong
        ("(two nope)", &["error (name): nope is not bound", y]),
        ("(need 1)", &[y, "error (impl): i32 has no Sh impl"]),
    ];
    assert_calls(program, cases);
}

/// Checks the reports of calls, each on a line of its own at the end of one
/// program. They are given without the file and the line.
fn assert_calls(program: &str, cases: &[(&str, &[&str])]) {
    let calls: Vec<&str> = cases.iter().map(|(call, _)| *call).collect();
    let t = typed(&format!("{program}\n{}\n())}})", calls.join("\n")));
    let first = program.lines().count() + 1;
    let mut count = 0;
    for (i, (call, want)) in cases.iter().enumerate() {
        let place = format!("src/main.tsc:{}: ", first + i);
        let reports = t.reports.iter().filter_map(|r| r.strip_prefix(&place));
        let reports: Vec<&str> = reports.collect();
        assert_eq!(&reports, want, "{call}");
        count += want.len();
    }
    assert_eq!(t.reports.len(), count, "{:?}", t.reports);
}

#[test]
fn a_generic_fns_own_name_is_checked_like_its_define() {
    // #fn_name_per_call, #type_argument_conflicts,
    // #unsettled_type_parameter, #bounds_proved_at_call
    let t = typed(
        "(define f = {fn go [forall A B] |a : A b : B -> Unit| (do
    (go [A] [B] [A] b a)
    (go [A] b a)
    (let g = go)
    (go [B] [A] b a))})
(define h = {fn go [forall A B] |a : A -> Unit| (go a)})
(define k = {fn go [forall A B with [Canonical A]] |a : A b : B -> Unit| (go b a)})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (type): go takes two type arguments",
            "src/main.tsc:3: error (type_mismatch): expected an A for a, found a B",
            "src/main.tsc:4: error (type): nothing settles A or B; write go [A] [B]",
            "src/main.tsc:6: error (type): nothing settles B; write go [A] [B]",
            "src/main.tsc:7: error (impl): no [Canonical B] bound",
        ]
    );
}

#[test]
fn a_call_of_a_fn_in_itself_names_the_bound_that_fails() {
    // #type_parameters_per_call, #bounds_proved_at_call: in k, the T of the
    // call is the caller's U, for which nothing is known
    let t = typed(
        "(trait [Open T Out] given T open : [T -> Out])
(define g = {fn [forall T U with [Open T U]] |x : T -> Unit| (g (list x))})
(define k = {fn [forall T U with [Open T U]] |x : T -> Unit| (k (open x))})
(define l = {fn go [forall T U with [Open T U]] |x : T -> Unit| (do
    (let m = go [U])
    (let n = l [U])
    ())})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (impl): no [Open [List T] _] bound",
            "src/main.tsc:3: error (impl): no [Open U _] bound",
            "src/main.tsc:5: error (impl): no [Open U _] bound",
            "src/main.tsc:6: error (impl): no [Open U _] bound",
        ]
    );
}

#[test]
fn a_type_argument_is_a_type_and_a_name_is_a_value() {
    // #type_arguments_in_calls
    let t = typed(
        "(struct Employee |name : string age : u32|)\n\
         (define jane : Employee = (Employee name = \"jane\" age = 22))\n\
         (define identity = {fn [forall T] |x : T -> T| x})\n\
         (define a = (identity [Employee] jane))\n\
         (define b = (identity Employee jane))",
    );
    assert_errors(&t, &["5 arity"]);
    assert_eq!(t.ty("a"), "Employee");
}

#[test]
fn patterns_take_no_type_arguments() {
    // #no_pattern_type_arguments
    let t = typed(
        "(define a = (match (Option.Some 3)
            (Option.Some v) => v
            (Option.None)   => 0))",
    );
    assert_errors(&t, &[]);
    assert_eq!(t.ty("a"), "i32");
}

#[test]
fn a_constructor_takes_its_value_arguments() {
    // #value_parameter_syntax, #value_of: a value argument on a
    // constructor reaches the type it builds
    let t = typed(
        "(struct [Dial (Max : usize)] |reading : usize|)\n\
         (define dial_max = {fn [forall (N : usize)] |_ : [Dial N] -> usize| (value_of [N])})\n\
         (define d = (Dial [10] reading = 3))\n\
         (define m = (dial_max d))",
    );
    assert_errors(&t, &[]);
    assert_eq!(t.ty("d"), "[Dial 10]");
    assert_eq!(t.ty("m"), "usize");
}

// ---- #nested_expressions_flatten ----

/// A struct whose field has a length that is one expression of the struct's
/// number, so reading the field of a [Bx (max M 3)] gives a nested one.
const BX: &str = "(struct [Bx (N : usize)] |xs : [Array u8 (+ N 1)] @|)\n";
const BX_NESTS: &str = "error (type): (+ 1 (max 3 M)) cannot be one expression";

#[test]
fn an_operand_that_changes_nothing_goes() {
    // #nested_expressions_flatten, #normal_form: also when another operand is
    // an expression, whatever the order of the two
    let t = typed(
        "(struct [By (N : usize) (K : usize)] |xs : [Array u8 (+ N K)]|)
(struct [On (A : bool)] |n : u8|)
(struct [Gate (A : bool) (B : bool)] |on : [On (and A B)]|)
(define a = {fn [forall (M : usize)] |b : [By (max M 3) 0] -> [Array u8 (max M 3)]| (By.xs b)})
(define b = {fn [forall (M : usize)] |b : [By (max M 3) 0] -> [Array u8 (max M 3)]| b.xs})
(define c = {fn [forall (M : usize)] |a : [Array u8 (max M 3)] b : [Array u8 0] -> [Array u8 (max M 3)]|
    (append a b)})
(define d = {fn [forall (A : bool) (B : bool)] |g : [Gate (or A B) false] -> [On false]| (Gate.on g)})
(define e = {fn [forall (A : bool) (B : bool)] |g : [Gate false (or A B)] -> [On false]| (Gate.on g)})
(define f = {fn [forall (A : bool) (B : bool)] |g : [Gate true (or A B)] -> [On (or A B)]| (Gate.on g)})",
    );
    assert_eq!(t.reports, [] as [&str; 0]);
}

#[test]
fn a_pattern_reads_a_field_unless_it_is_a_wildcard() {
    // #nested_expressions_flatten: a _ and a .. do not read the field, and the
    // type of the whole value is one expression
    let cases = [
        ("(Bx xs = _) => (value_of [M])", false),
        ("(Bx _) => (value_of [M])", false),
        ("(Bx ..) => (value_of [M])", false),
        ("whole @ (Bx ..) => (len_of whole)", false),
        ("whole => (len_of whole)", false),
        ("(Bx xs = q) => 0", true),
        ("(Bx q) => 0", true),
        ("(Bx xs = q @ _) => 0", true),
        ("(Bx xs = (array x ..)) => (as [usize] x)", true),
        ("(Bx xs = (array _ ..)) => 0", true),
        ("(Bx xs = ^k) => 0\n    _ => 1", true),
    ];
    for (arm, reads) in cases {
        let t = typed(&format!(
            "{BX}(define len_of = {{fn [forall (N : usize)] |b : [Bx N] -> usize| (value_of [N])}})
(define k : [Array u8 1] = (array 1_u8))
(define f = {{fn [forall (M : usize)] |b : [Bx (max M 3)] -> usize| (match b
    {arm})}})"
        ));
        let want: Vec<String> = if reads {
            vec![format!("src/main.tsc:5: {BX_NESTS}")]
        } else {
            vec![]
        };
        assert_eq!(t.reports, want, "{arm}");
    }
}

#[test]
fn a_nested_field_in_a_ditto_arm_is_reported_once() {
    // #nested_expressions_flatten, #ditto_same_bindings: what the arm binds
    // has an error type, which is not compared
    let t = typed(
        "(enum [E (N : usize)] A |xs : [Array u8 (+ N 1)]| B |ys : [Array u8 N]|)
(define f = {fn [forall (M : usize)] |e : [E (max M 3)] -> u8| (match e
    (E.A xs = q) => ditto
    (E.B ys = q) => 1)})
(define g = {fn [forall (M : usize)] |e : [E (max M 3)] -> u8| (match e
    (E.B ys = q) => ditto
    (E.A xs = q) => 1)})",
    );
    assert_eq!(
        t.reports,
        [
            format!("src/main.tsc:3: {BX_NESTS}"),
            format!("src/main.tsc:7: {BX_NESTS}"),
        ]
    );
}

#[test]
fn a_field_that_holds_a_struct_is_not_nested() {
    // #nested_expressions_flatten: [Bx (max M 3)] is one expression, though
    // the type of its own field is not. A type that holds the array is nested,
    // so reading it is an error whatever is read from it
    let t = typed(&format!(
        "{BX}(struct [Out (N : usize)] |b : [Bx (max N 3)] p : [Pair [Array u8 (+ N 1)] u8]|)
(define inner = {{fn [forall (M : usize)] |o : [Out M] -> [Bx (max M 3)]| (match o
    (Out b = q p = (Pair _ s)) => (if (> s 0_u8) q o.b))}})
(define deep = {{fn [forall (M : usize)] |o : [Out M] -> Unit| (do
    (let q = o.b.xs)
    (match o
        (Out b = (Bx q) ..) => ()))}})
(define pair = {{fn [forall (M : usize)] |o : [Out (max M 3)] -> u8| (match o
    (Out
        b = q
        p = (Pair _ s)) =>
        (+ s
            o.p.second))}})"
    ));
    let lines = [6, 8, 12, 14];
    let want = lines.map(|n| format!("src/main.tsc:{n}: {BX_NESTS}"));
    assert_eq!(t.reports, want);
}

#[test]
fn a_field_read_is_reported_once() {
    // #nested_expressions_flatten: what reads the field has no error of its
    // own, wherever the field stands
    let cases = [
        "(let x = b.xs)",
        "(let x : u8 = b.xs.0)",
        "(let x : [Array u8 9] = b.xs)",
        "(let x = (Bx xs = b.xs))",
        "(let x : u8 = (l.f (array 1_u8)))",
        "(let x = e.xs)",
        "(+ [u8] 1 (match b.xs (array y ..) => y))",
    ];
    for item in cases {
        let t = typed(&format!(
            "{BX}(struct [L (N : usize)] |f : [[Array u8 (+ N 1)] -> u8]|)
(enum [E (N : usize)] A |xs : [Array u8 (+ N 1)]| B |xs : [Array u8 (+ N 1)]|)
(define f = {{fn [forall (M : usize)] |b : [Bx (max M 3)] l : [L (max M 3)] e : [E (max M 3)] -> Unit| (do
    {item}
    ())}})"
        ));
        assert_eq!(t.reports, [format!("src/main.tsc:5: {BX_NESTS}")], "{item}");
    }
}

#[test]
fn an_operand_that_changes_nothing_stays_if_it_is_alone() {
    // #normal_form: every operand of these changes nothing, so the value is
    // that operand, written or once the parameters are filled in
    let t = typed(&format!(
        "{BX}(type [Up (N : usize)] = [Array u8 (+ N 1)])
(struct [Two (N : usize) (M : usize)] |b : [Bx (max N M)]|)
(struct [On (A : bool)] |n : u8|)
(struct [Sum (N : usize) (M : usize)] |xs : [Array u8 (+ N M)]|)
(struct [Gate (A : bool) (B : bool)] |all : [On (and A B)] any : [On (or A B)]|)
(define a = {{fn |x : [Array u8 (max 0 0)] -> [Array u8 0]| x}})
(define b = {{fn |x : [Up (max 0 0)] -> [Array u8 1]| x}})
(define c = {{fn |t : [Two 0 0] -> u8| t.b.xs.0}})
(define d = {{fn |t : [Two 0 0] -> u8| (match t (Two b = (Bx xs = (array x))) => x)}})
(define wide = {{fn [forall (N : usize) (M : usize)]
    |a : [Array u8 N] b : [Array u8 M] -> [Bx (max N M)]| (panic \"\")}})
(define e = {{fn |x : [Array u8 0] -> [Array u8 1]| (do (let b = (wide x x)) b.xs)}})
(define f = {{fn [forall (N : usize)] |t : [Two (- N N) (- N N)] -> [Array u8 1]| t.b.xs}})
(define g = {{fn |s : [Sum 0 0] -> [Array u8 0]| s.xs}})
(define h = {{fn |g : [Gate true true] -> [On true]| g.all}})
(define i = {{fn |g : [Gate false false] -> [On false]| g.any}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
}

/// An alias for each of + and -, whose use puts one expression inside another.
const UP_DOWN: &str = "(type [Up (K : usize) (J : usize)] = [Array u8 (+ K J)])
(type [Dn (K : usize) (J : usize)] = [Array u8 (- K J)])
";

#[test]
fn literal_offsets_combine_on_both_sides_of_a_subtraction() {
    // #nested_expressions_flatten
    let t = typed(
        "(define f = {fn [forall (N : usize) with [Le N 8]]
    |pad : [Array u8 (- 8 N)] one : [Array u8 1] -> [Array u8 (- 9 N)]|
    (append pad one)})",
    );
    assert_eq!(t.reports, [] as [&str; 0]);
    let t = typed(&format!(
        "{UP_DOWN}(define a = {{fn [forall (N : usize) with [Le N 8]] |x : [Up (- 8 N) 1] -> [Array u8 (- 9 N)]| x}})
(define b = {{fn [forall (N : usize) with [Le N 8]] |x : [Dn 9 (+ N 1)] -> [Array u8 (- 8 N)]| x}})
(define c = {{fn [forall (N : usize) with [Lt 0 N] [Le N 10]] |x : [Dn 9 (- N 1)] -> [Array u8 (- 10 N)]| x}})
(define d = {{fn [forall (N : usize) with [Le N 3]] |x : [Dn 9 (- 3 N)] -> [Array u8 (+ N 6)]| x}})
(define e = {{fn [forall (N : usize) with [Lt 5 N] [Le N 9]] |x : [Dn 3 (- 9 N)] -> [Array u8 (- N 6)]| x}})
(define f = {{fn [forall (N : usize) with [Le N 9]] |x : [Dn 9 (- 9 N)] -> [Array u8 N]| x}})
(define g = {{fn [forall (N : usize) with [Le N 7]] |x : [Dn (- 9 N) 2] -> [Array u8 (- 7 N)]| x}})
(define h = {{fn [forall (N : usize) (M : usize) with [Le M N]] |x : [Dn (+ N 1) (+ M 1)] -> [Array u8 (- N M)]| x}})
(define i = {{fn [forall (N : usize) (M : usize) with [Le N 8] [Lt 7 M]] |x : [Up (- 8 N) (- M 8)] -> [Array u8 (- M N)]| x}})
(define j = {{fn [forall (N : usize) (M : usize) with [Le M 5]] |x : [Dn (+ N 5) (- 5 M)] -> [Array u8 (+ N M)]| x}})
(define k = {{fn [forall (N : usize) with [Le N 8]] |x : [Array u8 (- 9 N)] -> [Array u8 1]| (take [1] [(- 8 N)] x)}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
    let refused = [
        ("[Dn 9 (+ N M)]", "(- 9 (+ M N))"),
        ("[Up (- 8 N) M]", "(- (+ 8 M) N)"),
        ("[Up (- N M) 1]", "(- (+ 1 N) M)"),
        ("[Up (- 8 N) 4294967295]", "(+ 4294967295 (- 8 N))"),
    ];
    for (ty, shown) in refused {
        let t = typed(&format!(
            "{UP_DOWN}(define f = {{fn [forall (N : usize) (M : usize) with [Le N 8] [Le M N]] |x : {ty} -> Unit| ()}})"
        ));
        let want = format!("src/main.tsc:3: error (type): {shown} cannot be one expression");
        assert_eq!(t.reports, [want], "{ty}");
    }
}

#[test]
fn a_name_that_is_added_and_subtracted_cancels() {
    // #nested_expressions_flatten: what is left is in normal form
    let t = typed(&format!(
        "{UP_DOWN}(struct [Row (K : usize) (J : usize)] |xs : [Array u8 (+ K J)]|)
(define a = {{fn [forall (N : usize) with [Le N 8]]
    |pad : [Array u8 (- 8 N)] xs : [Array u8 N] -> [Array u8 8]|
    (append pad xs)}})
(define b = {{fn [forall (N : usize) (M : usize)] |x : [Dn (+ N M) M] -> [Array u8 N]| x}})
(define c = {{fn [forall (N : usize)] |x : [Dn (+ N N) N] -> [Array u8 N]| x}})
(define d = {{fn [forall (N : usize)] |x : [Dn (+ N 3) (+ N 1)] -> [Array u8 2]| x}})
(define e = {{fn [forall (N : usize) (M : usize) (L : usize) with [Le L N]] |x : [Dn (+ N M) (+ M L)] -> [Array u8 (- N L)]| x}})
(define f = {{fn [forall (N : usize) with [Le N 8]] |r : [Row (- 8 N) N] -> [Array u8 8]| r.xs}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
    // more than one name is left
    let t = typed(&format!(
        "{UP_DOWN}(define f = {{fn [forall (N : usize) (M : usize) (L : usize)] |x : [Dn (+ N M) (+ L 1)] -> Unit| ()}})"
    ));
    let want = "src/main.tsc:3: error (type): (- (+ M N) (+ 1 L)) cannot be one expression";
    assert_eq!(t.reports, [want]);
}

#[test]
fn a_name_that_cancels_still_needs_its_bound() {
    // #nested_expressions_flatten, #bounds_proved_at_call: the length is 8
    // for every N, but the bound that (- 8 N) needs is not met. A call gives
    // that report, and none for the (- 8 9) or (- 8 M) that it fills in
    let t = typed(
        "(define f = {fn [forall (N : usize) with [Le N 8]]
    |pad : [Array u8 (- 8 N)] xs : [Array u8 N] -> [Array u8 8]|
    (append pad xs)})
(define g = {fn |xs : [Array u8 9] -> [Array u8 8]| (f [9] (panic \"\") xs)})
(define h = {fn [forall (M : usize)] |xs : [Array u8 M] -> [Array u8 8]|
    (f [M] (panic \"\") xs)})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:4: error (impl): [Le 9 8] does not hold",
            "src/main.tsc:6: error (impl): [Le M 8] is not proved",
        ]
    );
}

#[test]
fn a_call_counts_only_the_parameters_that_it_gives() {
    // #nested_expressions_flatten, #omitted_arguments, #copy_source: b, and xs
    // of a [Bn (max M 3)], have a type that is left nested
    let head = "(define g = {fn [forall (N : usize)]
    |a : [Array u8 N]
     b : [Option [Array u8 (+ N 1)]] = (Option.None [[Array u8 (+ N 1)]])
        -> usize|
    (value_of [N])})
(struct [Bn (N : usize)] |n : u8 xs : [Array u8 (+ N 1)]|)
";
    let cases = [
        // left out, and copied
        ("|x : [Array u8 (max M 3)] -> usize| (g x)", false),
        (
            "|b : [Bn (max M 3)] -> [Bn (max M 3)]| (Bn ..b n = 2)",
            false,
        ),
        // given, also beside a copy, and in a function used as a value
        (
            "|x : [Array u8 (max M 3)] -> usize| (g x b = (panic \"\"))",
            true,
        ),
        (
            "|b : [Bn (max M 3)] -> [Bn (max M 3)]| (Bn ..b xs = (panic \"\"))",
            true,
        ),
        (
            "|b : [Bn (max M 3)] -> Unit| (do (let k = g [(max M 3)]) ())",
            true,
        ),
    ];
    for (code, counts) in cases {
        let t = typed(&format!(
            "{head}(define f = {{fn [forall (M : usize)] {code}}})"
        ));
        let want: Vec<String> = if counts {
            vec![format!("src/main.tsc:7: {BX_NESTS}")]
        } else {
            vec![]
        };
        assert_eq!(t.reports, want, "{code}");
    }
}

#[test]
fn an_alias_that_nests_is_reported_where_it_is_used() {
    // #alias_value_flattening, #nested_expressions_flatten: one error, at the
    // use, wherever a type is written
    let cases = [
        "(define f = {fn [forall (M : usize)] |b : [Up (max M 3)] -> Unit| ()})",
        "(define f = {fn [forall (M : usize)] |b : [Bx M] -> [Up (max M 3)]| (panic \"\")})",
        "(define f = {fn [forall (M : usize)] |b : [Bx M] -> Unit| (do (let x : [Up (max M 3)] = (panic \"\")) ())})",
        "(define f = {fn [forall (M : usize)] |b : [List [Up (max M 3)]] -> Unit| ()})",
        "(struct [S (M : usize)] |xs : [Up (max M 3)]|)",
        "(type [Up2 (M : usize)] = [Up (max M 3)])",
        "(type [Up2 (M : usize)] = [Up (max M 3)])\n(define f = {fn [forall (K : usize)] |b : [Up2 K] -> Unit| ()})",
        "(define f = {fn [forall (M : usize) with [Show [Up (max M 3)]]] |b : [Bx M] -> Unit| ()})",
        "(impl [forall (M : usize)] [Show [Up (max M 3)]] show = {fn |b : [Bx M] -> string| \"\"})",
    ];
    for text in cases {
        let t = typed(&format!(
            "{BX}(type [Up (N : usize)] = [Array u8 (+ N 1)])
(trait [Show T] show : [T -> string])
{text}"
        ));
        assert_eq!(t.reports, [format!("src/main.tsc:4: {BX_NESTS}")], "{text}");
    }
    let t = typed(
        "(type [Up (N : usize)] = [Array u8 (+ N 1)])
(type [Up2 (M : usize)] = [Up (+ M 1)])
(define f = {fn [forall (M : usize)] |b : [Up (+ M 1)] c : [Up2 M] -> [Array u8 (+ M 2)]| (if true b c)})
(define g = {fn |b : [Up (max 2 3)] -> [Array u8 4]| b})",
    );
    assert_eq!(t.reports, [] as [&str; 0]);
}

// ---- #facts_in_scope ----

#[test]
fn bounds_are_proved_by_every_rule() {
    // #facts_in_scope, #goals_at_call: with the facts and not without them
    let cases = [
        // facts chain, and a parameter fits its kind
        ("[Le N M] [Lt M L]", "[Le (+ N 1) L]"),
        ("[Le N 8] [Lt 7 M]", "[Le N M]"),
        ("", "[Le N 4294967295]"),
        ("", "[Le (+ N M) 4294967295]"),
        // the interval of each expression
        ("[Le N 32] [Le M 32]", "[Le (+ N M) 64]"),
        ("[Le N K] [Le K 32] [Le M 32]", "[Lt (+ N M) 65]"),
        ("[Le 3 N] [Le 4 M]", "[Le 7 (+ N M)]"),
        ("[Le N 9] [Le M N] [Le 2 M]", "[Le (- N M) 7]"),
        ("[Le 9 N] [Le M 4]", "[Le 5 (- N M)]"),
        ("[Lt 0 N]", "[Le 1 (min N 9)]"),
        ("[Le N 9]", "[Le (max N 3) 9]"),
        // an operand of an expression
        ("[Lt 0 N]", "[Lt 0 (+ N M)]"),
        ("[Le L N]", "[Le L (+ N M)]"),
        ("[Le L N]", "[Le (+ L 2) (+ N M 2)]"),
        ("[Le N L]", "[Le (min N M) L]"),
        ("[Le N L] [Le M L]", "[Le (max N M) L]"),
        ("[Le L N]", "[Le L (max N M)]"),
        ("[Le L N] [Le L M]", "[Le L (min N M)]"),
        ("[Le N L] [Le M N]", "[Le (- N M) L]"),
        ("[Le N L] [Le M L]", "[Le (max N M) (max L 3)]"),
        ("", "[Le (min N M) (max N M)]"),
        ("[Le N L] [Le 4 N]", "[Le (- N 4) (- L 4)]"),
        // an expression is at most itself, also with an offset taken off
        ("", "[Le (+ N M) (+ M N)]"),
        ("", "[Le (+ N N) (+ N N)]"),
        ("", "[Lt (+ N M) (+ N M 1)]"),
        ("", "[Le (+ N M 2) (+ N M 5)]"),
        ("[Le M N]", "[Le (- N M) (- N M)]"),
        ("[Le N 8]", "[Le (- 8 N) (- 8 N)]"),
    ];
    let head = "(define le = {fn [forall (A : usize) (B : usize) with [Le A B]] |-> Unit| ()})
(define lt = {fn [forall (A : usize) (B : usize) with [Lt A B]] |-> Unit| ()})
";
    // a goal as the call that has it
    let call = |goal: &str| {
        let goal = goal.trim_matches(['[', ']']);
        let split = |s: &str| match s.strip_prefix('(') {
            Some(rest) => rest.find(')').unwrap() + 2,
            None => s.find(' ').unwrap_or(s.len()),
        };
        let (f, args) = goal.split_once(' ').unwrap();
        let (a, b) = args.split_at(split(args));
        format!("({} [{a}] [{}])", f.to_lowercase(), b.trim())
    };
    let check = |facts: &str, goal: &str| {
        let t = typed(&format!(
            "{head}(define f = {{fn [forall (N : usize) (M : usize) (L : usize) (K : usize)
    with {facts} [Le K 4294967295]] |-> Unit|
    {}}})",
            call(goal)
        ));
        t.reports
    };
    for (facts, goal) in cases {
        assert_eq!(check(facts, goal), [] as [&str; 0], "{facts} {goal}");
        // without the facts, a (- N M) that is written is an error of its own
        if !facts.is_empty() && !goal.contains("(- ") {
            let without = check("", goal);
            assert!(
                without.len() == 1 && without[0].ends_with("is not proved"),
                "{goal}: {without:?}"
            );
        }
    }
    let open = [
        // false
        ("", "[Lt (+ N M) (+ M N)]", "[Lt (+ M N) (+ M N)]"),
        ("", "[Le (+ N M 1) (+ N M)]", "[Le (+ 1 M N) (+ M N)]"),
        ("[Le M N]", "[Lt (- N M) (- N M)]", "[Lt (- N M) (- N M)]"),
        // true, but no rule reaches it, and that list is complete
        ("[Le M L]", "[Le (+ N M) (+ N L)]", "[Le (+ M N) (+ L N)]"),
        ("", "[Le (+ N M) (+ N M L)]", "[Le (+ M N) (+ L M N)]"),
        ("[Le N 8]", "[Le (- 8 N) (- 9 N)]", "[Le (- 8 N) (- 9 N)]"),
    ];
    for (facts, goal, shown) in open {
        let want = format!("src/main.tsc:5: error (impl): {shown} is not proved");
        assert_eq!(check(facts, goal), [want], "{facts} {goal}");
    }
}

// ---- #subtraction_needs_bound ----

/// The reports for `code`, a fn after its forall list of N and M with `bounds`,
/// on line 3.
fn with_bounds(bounds: &str, code: &str) -> Vec<String> {
    let list = match bounds {
        "" => String::new(),
        _ => format!(" with {bounds}"),
    };
    typed(&format!(
        "{UP_DOWN}(define f = {{fn [forall (N : usize) (M : usize){list}] {code}}})"
    ))
    .reports
}

#[test]
fn a_subtraction_that_no_bound_proves_is_an_error() {
    // #subtraction_needs_bound: one report, wherever a type or a value
    // argument is written. The bound that it names is enough
    let cases = [
        (
            "|-> [Array u8 (- N 1)]| (panic \"\")",
            "(- N 1)",
            "[Lt 0 N]",
        ),
        (
            "|-> [Array u8 (- N 3)]| (panic \"\")",
            "(- N 3)",
            "[Lt 2 N]",
        ),
        ("|x : [Array u8 (- 8 N)] -> Unit| ()", "(- 8 N)", "[Le N 8]"),
        ("|x : [Array u8 (- N M)] -> Unit| ()", "(- N M)", "[Le M N]"),
        (
            "|xs : [Array u8 8] -> [Array u8 N]| (take [N] [(- 8 N)] xs)",
            "(- 8 N)",
            "[Le N 8]",
        ),
        ("|-> usize| (value_of [(- N 1)])", "(- N 1)", "[Lt 0 N]"),
        (
            "|-> Unit| (do (let x : [Array u8 (- N 1)] = (panic \"\")) ())",
            "(- N 1)",
            "[Lt 0 N]",
        ),
        (
            "|a : usize b : usize = (value_of [(- N 1)]) -> Unit| ()",
            "(- N 1)",
            "[Lt 0 N]",
        ),
        (
            "|-> Unit| (do (let x = (Option.None [[Array u8 (- N 1)]])) ())",
            "(- N 1)",
            "[Lt 0 N]",
        ),
        (
            "|g : [[forall (K : usize)] [Array u8 K] -> [Array u8 (- N 1)]] -> Unit| ()",
            "(- N 1)",
            "[Lt 0 N]",
        ),
        // #runtime_tests_add_no_facts
        (
            "|-> usize| (if (> (value_of [N]) 0_usize) (value_of [(- N 1)]) 0)",
            "(- N 1)",
            "[Lt 0 N]",
        ),
        // in a fn inside, the list around it is in scope too
        (
            "|-> Unit| (do (let g = {fn |-> usize| (value_of [(- N 1)])}) ())",
            "(- N 1)",
            "[Lt 0 N]",
        ),
    ];
    for (code, shown, bound) in cases {
        let want = format!("src/main.tsc:3: error (type): {shown} may underflow; add {bound}");
        assert_eq!(with_bounds("", code), [want], "{code}");
        assert_eq!(with_bounds(bound, code), [] as [&str; 0], "{code}");
    }
    let inner = |bounds: &str| {
        format!(
            "|-> Unit| (do (let g = {{fn [forall (K : usize){bounds}] |-> usize| (value_of [(- K 1)])}}) ())"
        )
    };
    assert_eq!(
        with_bounds("[Lt 0 N]", &inner("")),
        ["src/main.tsc:3: error (type): (- K 1) may underflow; add [Lt 0 K]"]
    );
    assert_eq!(with_bounds("", &inner(" with [Lt 0 K]")), [] as [&str; 0]);
}

#[test]
fn a_subtraction_at_most_itself_still_needs_its_bound() {
    // #subtraction_needs_bound, #facts_in_scope: [Le E E] says nothing of
    // whether E goes below 0, and has no report of its own
    for (goal, bound) in [
        ("(le [(- N M)] [(- N M)])", "[Le M N]"),
        ("(le [(- 8 N)] [(- 8 N)])", "[Le N 8]"),
    ] {
        let reports = |bounds: &str| {
            typed(&format!(
                "(define le = {{fn [forall (A : usize) (B : usize) with [Le A B]] |-> Unit| ()}})
(define f = {{fn [forall (N : usize) (M : usize) with {bounds} [Le M 9]] |-> Unit| {goal}}})"
            ))
            .reports
        };
        let shown = &goal[5..12];
        let want = format!("src/main.tsc:2: error (type): {shown} may underflow; add {bound}");
        assert_eq!(reports(""), [want], "{goal}");
        assert_eq!(reports(bound), [] as [&str; 0], "{goal}");
    }
}

#[test]
fn what_the_facts_prove_needs_no_bound_of_its_own() {
    // #subtraction_needs_bound, #facts_in_scope, #normal_form
    let cases = [
        ("[Le N 8]", "(- 9 N)"),
        ("[Lt N 8]", "(- 8 N)"),
        ("[Le N M] [Le M 8]", "(- 8 N)"),
        ("[Lt 1 N]", "(- N 2)"),
        ("[Le N 8] [Lt 7 M]", "(- M N)"),
        ("", "(- 4294967295 N)"),
        ("", "(- N N)"),
        ("", "(- N 0)"),
        ("", "(- 5 3)"),
    ];
    for (bounds, value) in cases {
        let code = format!("|x : [Array u8 {value}] -> Unit| ()");
        assert_eq!(with_bounds(bounds, &code), [] as [&str; 0], "{value}");
    }
    // a trait bound implies it (#supertraits_implied)
    let t = typed(
        "(trait [Full T (N : usize)] given T with [Lt 0 N] full : [T -> [Array u8 N]])
(define f = {fn [forall T (N : usize) with [Full T N]] |x : T -> [Array u8 (- N 1)]| (rest (full x))})",
    );
    assert_eq!(t.reports, [] as [&str; 0]);
}

#[test]
fn a_call_does_not_prove_a_subtraction_again() {
    // #checked_once, #goals_at_call: the callee's bound is the goal, and
    // proves what the call fills in
    let head = "(define g = {fn [forall (N : usize) with [Lt 0 N]] |x : [Array u8 N] -> [Array u8 (- N 1)]| (rest x)})";
    let t = typed(&format!(
        "{head}
(define a = {{fn [forall (M : usize)] |x : [Array u8 (+ M 1)] -> [Array u8 M]| (g x)}})
(define b = {{fn [forall (M : usize) with [Le 5 M]] |x : [Array u8 M] -> Unit| (do (let y = (g x)) (let h = g [M]) ())}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
    let t = typed(&format!(
        "{head}
(define a = {{fn [forall (M : usize)] |x : [Array u8 M] -> Unit| (do (let y = (g x)) ())}})"
    ));
    assert_eq!(
        t.reports,
        ["src/main.tsc:2: error (impl): [Lt 0 M] is not proved"]
    );
}

#[test]
fn a_type_header_proves_no_subtraction() {
    // #no_subtraction_in_headers: a field, also through an alias, and a
    // default
    let cases = [
        (
            "(struct [S (N : usize)] |xs : [Array u8 (- N 1)]|)",
            "(- N 1)",
        ),
        (
            "(enum [E (N : usize)] A |xs : [Array u8 (- 8 N)]| B)",
            "(- 8 N)",
        ),
        (
            "(struct [S (N : usize) (M : usize)] |xs : [Dn N M]|)",
            "(- N M)",
        ),
        ("(struct [S (N : usize)] |xs : [Up2 N]|)", "(- N 1)"),
        (
            "(struct [S (N : usize)] |xs : [Array u8 N] n : usize = (value_of [(- N 1)])|)",
            "(- N 1)",
        ),
        (
            "(struct [S (N : usize)] |xs : [Array u8 N] f : [-> usize] = {fn |-> usize| (value_of [(- N 1)])}|)",
            "(- N 1)",
        ),
    ];
    for (item, shown) in cases {
        let t = typed(&format!(
            "{UP_DOWN}(type [Up2 (A : usize)] = [Up (- A 1) 1])\n{item}"
        ));
        let want = format!(
            "src/main.tsc:4: error (type): a type header has no bounds, so {shown} cannot be proved"
        );
        assert_eq!(t.reports, [want], "{item}");
    }
    // the list of a function type or a fn inside has bounds
    let t = typed(
        "(struct [Cutter (N : usize)] |cut : [[forall (K : usize) with [Le N K]] [Array u8 K] -> [Array u8 (- K N)]]|)
(struct [S (N : usize)] |xs : [Array u8 N] n : usize = (do
    (let g = {fn [forall (K : usize) with [Lt 0 K]] |x : [Array u8 K] -> usize| (value_of [(- K 1)])})
    (g (array 1_u8)))|)
(struct [Rm (N : usize)] |xs : [Array u8 (- 4294967295 N)]|)",
    );
    assert_eq!(t.reports, [] as [&str; 0]);
    // and there a bound can be added
    let t = typed(
        "(struct [Cutter (N : usize)] |cut : [[forall (K : usize)] [Array u8 K] -> [Array u8 (- K N)]]|)",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:1: error (type): (- K N) may underflow; add [Le N K]"]
    );
}

#[test]
fn an_alias_is_proved_where_it_is_used() {
    // #alias_value_flattening, #subtraction_needs_bound: also a - that
    // flattening takes away. The definitions have no report
    let cases = [
        ("[Dn N 1]", "(- N 1)", "[Lt 0 N]"),
        ("[Q N]", "(- N 1)", "[Lt 0 N]"),
        ("[R N]", "(- N 1)", "[Lt 0 N]"),
        ("[P N M]", "(- N M)", "[Le M N]"),
        ("[Q (+ N M)]", "(- (+ M N) 1)", "[Lt 0 N]"),
        ("[Q (min N 9)]", "(- (min 9 N) 1)", "[Lt 0 N]"),
    ];
    let reports = |ty: &str, bounds: &str| {
        let list = match bounds {
            "" => String::new(),
            _ => format!(" with {bounds}"),
        };
        typed(&format!(
            "{UP_DOWN}{HIDDEN}(define f = {{fn [forall (N : usize) (M : usize){list}] |x : {ty} -> Unit| ()}})"
        ))
        .reports
    };
    for (ty, shown, bound) in cases {
        // a bound holds no expression, so there is none to add for one
        let why = match shown.matches('(').count() {
            1 => format!("; add {bound}"),
            _ => format!(
                ", since [Le 1 {} is not proved",
                &shown[3..].replace(" 1)", "]")
            ),
        };
        let want = format!("src/main.tsc:6: error (type): {shown} may underflow{why}");
        assert_eq!(reports(ty, ""), [want], "{ty}");
        assert_eq!(reports(ty, bound), [] as [&str; 0], "{ty}");
    }
    for ty in ["[Q (max M 3)]", "[Q (+ N 1)]", "[P (+ N M) M]", "[Q 1]"] {
        assert_eq!(reports(ty, ""), [] as [&str; 0], "{ty}");
    }
}

#[test]
fn a_forall_list_in_an_alias_proves_its_own_subtractions() {
    // #alias_value_flattening, #facts_in_scope
    let own = "(type [W (A : usize) (B : usize)] =
    [[forall (N : usize) with [Le A N]] [Array u8 N] -> [Array u8 (- N B)]])
(type [Wf (A : usize)] = [W A A])
";
    let t = typed(&format!(
        "{own}(define f = {{fn [forall (A : usize) (B : usize) with [Le B A]] |g : [W A B] h : [Wf A] i : [W 5 3] -> Unit| ()}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
    // N has no name at the use, so there is no bound to add
    let t = typed(&format!(
        "{own}(define f = {{fn [forall (A : usize) (B : usize)] |g : [W A B] -> Unit| ()}})
(define g = {{fn |g : [W 3 5] -> Unit| ()}})"
    ));
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:4: error (type): (- N B) may underflow, since [Le B N] is not proved",
            "src/main.tsc:5: error (type): (- N 5) may underflow, since [Le 5 N] is not proved",
        ]
    );
    // no use can prove this one, so it is an error of the alias, and only that
    let t = typed(
        "(type T1 = [[forall (N : usize)] [Array u8 N] -> [Array u8 (- N 1)]])
(type [T2 (A : usize)] = [Pair T1 [Array u8 A]])
(define f = {fn |g : T1 h : [T2 3] -> Unit| ()})",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:1: error (type): (- N 1) may underflow; add [Lt 0 N]"]
    );
}

#[test]
fn a_bound_waits_for_its_whole_list() {
    // #facts_in_scope: every bound of the list is in scope in each of them
    let head = "(trait [Tr T] tr : [T -> u8])
(type [Up (K : usize) (J : usize)] = [Array u8 (+ K J)])
(type [Q (A : usize)] = [Up (- A 1) 1])
";
    let cases = [
        ("[Tr [Q N]] [Lt 0 N]", ""),
        ("[Tr [Q N]]", "(- N 1) may underflow; add [Lt 0 N]"),
        (
            "[Tr [Array u8 (- N 1)]]",
            "a bound holds no expression, and [Array u8 (- N 1)] holds (- N 1)",
        ),
        // the list of a function type in the bound
        (
            "[Tr [[forall (K : usize) with [Lt 0 K]] [Q K] -> [Array u8 N]]]",
            "",
        ),
        (
            "[Tr [[forall (K : usize) with [Le N K]] [Q K] -> [Array u8 N]]] [Lt 0 N]",
            "",
        ),
        (
            "[Tr [[forall (K : usize) with [Le N K]] [Q K] -> [Array u8 N]]]",
            "(- K 1) may underflow; add [Lt 0 K]",
        ),
    ];
    for (bounds, says) in cases {
        let t = typed(&format!(
            "{head}(define f = {{fn [forall (N : usize) with {bounds}] |x : [Array u8 N] -> Unit| ()}})"
        ));
        let mut want = Vec::new();
        if !says.is_empty() {
            want.push(format!("src/main.tsc:4: error (type): {says}"));
        }
        assert_eq!(t.reports, want, "{bounds}");
    }
}

// ---- #value_argument_fits_kind ----

/// Aliases that flattening and cancelling take a - away from: a [Q A] is an
/// [Array u8 A], and a [P A B] a pair of an [Array u8 B] and an [Array u8 A].
const HIDDEN: &str = "(type [Q (A : usize)] = [Up (- A 1) 1])
(type [P (A : usize) (B : usize)] = [Pair [Array u8 B] [Up (- A B) B]])
(type [R (X : usize)] = [Q X])
";

#[test]
fn a_value_that_does_not_fit_is_an_error_where_its_type_is_written() {
    // #value_argument_fits_kind, #alias_value_flattening: one report, wherever
    // a type is written, also for a value that flattening takes away
    let types = [
        ("[Array u8 (- 2 5)]", "(- 2 5) underflows"),
        ("[Dn 2 5]", "(- 2 5) underflows"),
        ("[Array u8 (+ 4294967295 1)]", "(+ 1 4294967295) overflows"),
        ("[Up 4294967295 1]", "(+ 1 4294967295) overflows"),
        ("[Q 0]", "(- 0 1) underflows"),
        ("[R 0]", "(- 0 1) underflows"),
        ("[P 8 9]", "(- 8 9) underflows"),
    ];
    let places = [
        "(define f = {fn |x : BAD -> Unit| ()})",
        "(define f = {fn |-> BAD| (panic \"\")})",
        "(define f = {fn |-> Unit| (do (let x : BAD = (array 1_u8)) ())})",
        "(define f = {fn |x : [List BAD] -> Unit| ()})",
        "(define f = {fn |-> Unit| (do (let x = (Option.None [BAD])) ())})",
        "(struct S |xs : BAD n : u8|)\n(define f = {fn |s : S -> u8| s.n})",
        "(type Al = BAD)\n(define f = {fn |x : Al -> Al| x})",
        "(type [Al A] = [Pair A BAD])\n(define f = {fn |x : [Al u8] -> [Al u8]| x})",
        "(define f = {fn [forall T with [Kin T BAD]] |x : T -> Unit| (kin x)})",
        "(impl [Show BAD] show = {fn |x : [Array u8 1] -> string| \"\"})",
        "(impl [Kin u8 BAD])\n(define f = {fn |-> Unit| (kin 1_u8)})",
    ];
    for (ty, says) in types {
        for place in places {
            let place = place.replace("BAD", ty);
            let t = typed(&format!(
                "{UP_DOWN}{HIDDEN}(trait [Show T] show : [T -> string])
(trait [Kin T U] given T)
(define kin = {{fn [forall T U with [Kin T U]] |x : T -> Unit| ()}})
{place}"
            ));
            let want = format!("src/main.tsc:9: error (type): {says}");
            assert_eq!(t.reports, [want], "{place}");
        }
    }
}

#[test]
fn an_alias_that_hides_a_subtraction_still_flattens() {
    // #alias_value_flattening: a value that only nests is no error if
    // flattening takes it away
    let t = typed(&format!(
        "{UP_DOWN}{HIDDEN}(define a = {{fn [forall (A : usize) with [Lt 0 A]] |x : [Q A] y : [R A] -> [Array u8 A]| (if true x y)}})
(define b = {{fn |x : [Q 1] -> [Array u8 1]| x}})
(define c = {{fn [forall (M : usize) with [Lt 0 M]] |x : [Q (max M 3)] -> [Array u8 (max M 3)]| x}})
(define d = {{fn |x : [P 9 8] -> [Pair [Array u8 8] [Array u8 9]]| x}})
(type [Wf (A : usize)] = [[forall (N : usize) with [Le A N]] [Array u8 N] -> [Array u8 (- N A)]])
(define e = {{fn |g : [Wf 3] -> Unit| ()}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
}

#[test]
fn a_use_does_not_repeat_what_its_alias_reports() {
    // #alias_value_flattening: the expansion's own error is at the
    // definition. What a use makes of the rest is an error of the use
    let bound = "error (type): a bound holds no expression";
    let cases = [
        (
            "[[forall (N : usize) with [Le (- A 1) N]] [Array u8 N] -> [Array u8 A]]",
            bound,
            false,
        ),
        (
            "[Pair [Array u8 A] [Two (- A 1) 3]]",
            "error (type): T expects a type, found a usize value",
            false,
        ),
        ("[Pair [Q A] Nope]", "error (name): Nope is not bound", true),
    ];
    for (expansion, own, more) in cases {
        let t = typed(&format!(
            "{UP_DOWN}{HIDDEN}(type [Two (A : usize) T] = [Pair [Array u8 A] T])
(type [Own (A : usize)] = {expansion})
(define f = {{fn |x : [Own 0] -> Unit| ()}})"
        ));
        let mut want = vec![format!("src/main.tsc:7: {own}")];
        if more {
            want.push("src/main.tsc:8: error (type): (- 0 1) underflows".into());
        }
        assert_eq!(t.reports, want, "{expansion}");
    }
}

#[test]
fn a_value_that_fits_for_no_parameter_is_an_error() {
    // #value_argument_fits_kind: no bound can help
    let never = [
        ("[Dn 1 (+ N 3)]", "(- 1 (+ 3 N)) underflows"),
        ("[Dn N (+ N 1)]", "(- N (+ 1 N)) underflows"),
        (
            "[Dn (- N 4294967295) 5]",
            "(- (- N 4294967295) 5) underflows",
        ),
        (
            "[Up (+ N 4294967295) 5]",
            "(+ 5 (+ 4294967295 N)) overflows",
        ),
    ];
    for (ty, says) in never {
        let t = typed(&format!(
            "{UP_DOWN}(define f = {{fn [forall (N : usize) with [Le 4294967295 N]] |x : {ty} -> Unit| ()}})"
        ));
        let want = format!("src/main.tsc:3: error (type): {says}");
        assert_eq!(t.reports, [want], "{ty}");
    }
    let t = typed(&format!(
        "{UP_DOWN}(define f = {{fn [forall (N : usize)] |x : [Up N 4294967295] -> Unit| ()}})
(define g = {{fn [forall (N : usize) with [Le N 0]] |x : [Dn 0 N] -> Unit| ()}})
(define h = {{fn [forall (N : usize) with [Le 4294967295 N]] |x : [Dn N 4294967295] -> Unit| ()}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
}

#[test]
fn an_alias_keeps_each_expression_once() {
    // #alias_value_flattening: Fst drops a type, which is an error, but not
    // what the type writes. So each alias would have twice as many as the last
    let mut aliases = String::new();
    for i in 1..=40 {
        let last = i - 1;
        aliases += &format!("(type [A{i} (X : usize)] = [Fst [A{last} X] [A{last} X]])\n");
    }
    let t = typed(&format!(
        "(type [Fst T U] = T)
(type [A0 (X : usize)] = [Array u8 (+ X 1)])
{aliases}(define f = {{fn |x : [A40 3] y : [A40 4294967295] -> Unit| ()}})"
    ));
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:1: error (type): U is not used in the expansion of Fst",
            "src/main.tsc:43: error (type): (+ 1 4294967295) overflows"
        ]
    );
}

#[test]
fn a_max_or_min_in_a_value_counts_for_what_it_can_be() {
    // #value_argument_fits_kind: (max N 3) is at least 3, and (min N 3) at
    // most. #alias_value_flattening: the expansion of H leaves K alone
    let hidden = "(type [H (K : usize)] = [Pair [Array u8 K] [Dn (+ K 4294967295) K]])\n";
    let cases = [
        ("[H (max N 3)]", "(+ 4294967295 (max 3 N)) overflows"),
        ("[H (min N 3)]", ""),
        ("[Dn 2 (max N 3)]", "(- 2 (max 3 N)) underflows"),
        ("[Dn (min N 3) 4]", "(- (min 3 N) 4) underflows"),
        (
            "[Up 4294967295 (max N 3)]",
            "(+ 4294967295 (max 3 N)) overflows",
        ),
        (
            "[Dn 3 (max N 3)]",
            "(- 3 (max 3 N)) cannot be one expression",
        ),
        (
            "[Up 4294967292 (max N 3)]",
            "(+ 4294967292 (max 3 N)) cannot be one expression",
        ),
        (
            "[Dn 3 (min N 4)]",
            "(- 3 (min 4 N)) cannot be one expression",
        ),
    ];
    for (ty, says) in cases {
        let t = typed(&format!(
            "{UP_DOWN}{hidden}(define f = {{fn [forall (N : usize)] |x : {ty} -> Unit| ()}})"
        ));
        let mut want = Vec::new();
        if !says.is_empty() {
            want.push(format!("src/main.tsc:4: error (type): {says}"));
        }
        assert_eq!(t.reports, want, "{ty}");
    }
}

/// What a use of N + 1 at the largest number says.
const OVER: &str = "error (type): (+ 1 4294967295) overflows";

#[test]
fn a_field_that_does_not_fit_is_reported_where_it_is_read() {
    // #value_argument_fits_kind, #nested_expressions_flatten: a field that
    // nothing reads is no error
    let cases = [
        ("a.n", false),
        ("(match a (Hi n = n xs = _) => n)", false),
        ("(match a (Hi n = n ..) => n)", false),
        ("(Hi.n (Hi ..a n = 2))", false),
        ("(do (let x = a.xs) 1)", true),
        ("(do (let x = Hi.xs [4294967295]) 1)", true),
        ("(do (let x = (Hi.xs a)) 1)", true),
        ("(do (let x = e.xs) 1)", true),
        ("(match a (Hi xs = q ..) => 1)", true),
        ("(match a (Hi xs = (array x ..) ..) => x)", true),
        ("(Hi.n (Hi ..a xs = (array 1_u8)))", true),
    ];
    for (code, reads) in cases {
        let t = typed(&format!(
            "(struct [Hi (N : usize)] |n : u8 xs : [Array u8 (+ N 1)] @|)
(enum [En (N : usize)] A |xs : [Array u8 (+ N 1)]| B |xs : [Array u8 (+ N 1)]|)
(define f = {{fn |a : [Hi 4294967295] e : [En 4294967295] -> u8| {code}}})"
        ));
        let want: Vec<String> = if reads {
            vec![format!("src/main.tsc:3: {OVER}")]
        } else {
            vec![]
        };
        assert_eq!(t.reports, want, "{code}");
    }
}

#[test]
fn a_call_that_does_not_fit_is_reported_once() {
    // #value_argument_fits_kind: a parameter that the call gives, or its
    // result, and the type of a function used as a value
    let twice = "error (type): (+ 4294967295 4294967295) overflows";
    let cases = [
        ("(g [4294967295] (panic \"\"))", OVER),
        ("(g [4294967295] (array 1_u8))", OVER),
        ("(let k = g [4294967295])", OVER),
        ("(local [4294967295] (panic \"\"))", OVER),
        ("(let k = local [4294967295])", OVER),
        ("(let k = append [u8] [4294967295] [1])", OVER),
        ("(let k = cnt [u8] [4294967295])", OVER),
        ("(append big big)", twice),
        ("(let y = (rest (append big one)))", OVER),
    ];
    for (item, says) in cases {
        let t = typed(&format!(
            "(trait [Cnt T] cnt : [[forall (N : usize)] T [Array u8 N] -> [Array u8 (+ N 1)]])
(impl [Cnt u8] cnt = {{fn [forall (N : usize)] |x : u8 a : [Array u8 N] -> [Array u8 (+ N 1)]| (fill [(+ N 1)] x)}})
(define g = {{fn [forall (N : usize)] |pad : [Array u8 (+ N 1)] -> Unit| ()}})
(define f = {{fn |big : [Array u8 4294967295] one : [Array u8 1] -> Unit| (do
    (let local = {{fn [forall (N : usize)] |pad : [Array u8 (+ N 1)] -> Unit| ()}})
    {item}
    ())}})"
        ));
        assert_eq!(t.reports, [format!("src/main.tsc:6: {says}")], "{item}");
    }
}

/// Checks the reports of programs, each with a word to put in for `@`. They are
/// given without the file.
fn assert_reports(cases: &[(&str, &str, &[&str])]) {
    for (program, word, want) in cases {
        let t = typed(&program.replace('@', word));
        let reports: Vec<&str> = t
            .reports
            .iter()
            .map(|r| r.strip_prefix("src/main.tsc:").unwrap())
            .collect();
        assert_eq!(&reports, want, "{program}\nwith {word}");
    }
}

#[test]
fn a_missing_output_type_is_reported_once() {
    // #fn_signature: the parser says what to write
    let syntax =
        "1: error (syntax): a fn's signature needs an output type: write |... -> T|".to_string();
    let call = "(define f = {fn [forall T] |g : [-> T] -> T| (g)})\n(define a = @)";
    let two = syntax.replacen('1', "2", 1);
    assert_reports(&[
        ("(define f = {fn |x : u8@| x})", " -> u8", &[]),
        ("(define f = {fn |x : u8@| x})", "", &[&syntax]),
        ("(define f = {fn |@| ()})", "", &[&syntax]),
        (
            "(define f = {fn go [forall T] |x : T| (go x)})",
            "",
            &[&syntax],
        ),
        ("(define main = {fn |@| ()})", "", &[&syntax]),
        // what uses it has none
        (call, "(f {fn || 1})", &[&two]),
        (
            call,
            "(do (let g = {fn |x : u8| x}) (+ (g 1) \"s\"))",
            &[&two],
        ),
        (call, "{fn |x : u8 -> [-> u8]| {fn || x}}", &[&two]),
        (
            "(trait [Sh T] sh : [T -> u8] hi = {fn |x : T@| 1})",
            "",
            &[&syntax],
        ),
        (
            "(trait [Sh T] sh : [T -> u8]) (impl [Sh u8] sh = {fn |x : u8@| x})",
            "",
            &[&syntax],
        ),
        // another mistake of the fn, of its body, or of a use
        (
            "(define f = {fn |x : nope@| (+ 1 \"s\")})",
            "",
            &[
                &syntax,
                "1: error (name): nope is not bound",
                "1: error (type_mismatch): T is i32 from 1 but string from \"s\"",
            ],
        ),
        (
            "(define f = {fn |x : u8@| x})\n(define a = (f \"s\"))",
            "",
            &[
                &syntax,
                "2: error (type_mismatch): expected a u8 for x, found a string",
            ],
        ),
        (
            "(define f : u8 = {fn |x : u8@| x})",
            "",
            &[
                &syntax,
                "1: error (type_mismatch): expected a u8 for the define's annotation, found a [u8 -> ?]",
            ],
        ),
    ]);
}

#[test]
fn an_output_type_of_a_for_is_reported_once() {
    // #for_is_loop: the parser reports it
    let program =
        "(define f = {fn |-> Unit| (for |i : i32 = 0 @| (< i 3) (recur (+ i 1)) (print \"\"))})";
    let syntax = "1: error (syntax): for takes no ->: its output is always Unit";
    assert_reports(&[
        (program, "", &[]),
        (program, "-> Unit", &[syntax]),
        (program, "-> u8", &[syntax]),
        (
            program,
            "-> nope",
            &[syntax, "1: error (name): nope is not bound"],
        ),
        (
            &program.replace("= 0", ""),
            "-> Unit",
            &[
                syntax,
                "1: error (arity): i has no starting value; give it a default",
            ],
        ),
    ]);
}

#[test]
fn an_unbound_kind_is_reported_once() {
    // #value_parameter_kinds
    let kinds = "1: error (type): the kinds are usize and bool";
    let unbound = |name: &str| format!("1: error (name): {name} is not bound");
    let nope = unbound("nope");
    let f = "(define f = {fn [forall (N : @)] |x : [Array u8 N] -> usize| (value_of [N])})
(define a = (f (array 1_u8)))
(define b = (f [1] (array 1_u8)))";
    assert_reports(&[
        (f, "usize", &[]),
        (f, "nope", &[&nope]),
        (f, "[nope]", &[&nope]),
    ]);
    for program in [
        "(struct [S (N : nope)] |x : [Array u8 N]|)",
        "(enum [S (N : nope)] A |x : [Array u8 N]| B)",
        "(type [S (N : nope)] = [Array u8 N])",
        "(trait [S T (N : nope)] given T)",
        "(trait [S T]) (impl [forall (N : nope)] [S [Array u8 N]])",
        "(define f = {fn |g : [[forall (N : nope)] [Array u8 N] -> u8] -> u8| 1})",
    ] {
        assert_reports(&[(program, "", &[&nope])]);
    }
    // its uses are checked against the kind that its name was meant to be
    let bool = "(define f = {fn [forall (N : @)] |x : u8 -> bool| (value_of [N])})
(define g = {fn [forall (N : bool)] |x : u8 -> bool| (f [(not N)] x)})
(define a = (f [true] 1))";
    let ty = "(struct [S (T : @)] |x : [List T]|)
(define f = {fn [forall (T : @)] |x : T y : [List T] -> [S T]| (S x = y)})
(define a = (f [u8] 1 (list 2_u8)))
(define b = (f 1 (list 2)))";
    let (boolean, a_type) = (unbound("Boolean"), unbound("Type"));
    assert_reports(&[
        (bool, "bool", &[]),
        (bool, "Bool", &[&unbound("Bool")]),
        (bool, "Boolean", &[&boolean]),
        (
            &bool.replace("[true]", "[1]"),
            "Boolean",
            &[
                &boolean,
                "3: error (type): N expects a bool value, found a number",
            ],
        ),
        (ty, "Type", &[&a_type, &a_type.replacen('1', "2", 1)]),
        (
            &ty.replace("[u8]", "[3]"),
            "Type",
            &[
                &a_type,
                &a_type.replacen('1', "2", 1),
                "3: error (type): T expects a type, found a usize value",
            ],
        ),
    ]);
    // a name that is bound, another kind, and another mistake
    let two = "(define f = {fn [forall (N : @) (M : u8)] |x : u8 -> u8| x})";
    assert_reports(&[
        (two, "usize", &[kinds]),
        (two, "nope", &[&nope, kinds]),
        (two, "u8", &[kinds, kinds]),
        (two, "[List nope]", &[&nope, kinds, kinds]),
        (
            "(define f = {fn [forall (N : @)] |x : u8 -> u8| x})",
            "nope) (N : usize",
            &[&nope, "1: error (type): N is already a type parameter here"],
        ),
        (
            &f.replace("[1]", "[2]"),
            "nope",
            &[
                &nope,
                "3: error (type_mismatch): expected an [Array u8 2] for x, found an [Array u8 1]",
            ],
        ),
    ]);
}

#[test]
fn an_open_value_parameter_has_one_report() {
    // #unsettled_type_parameter: a type that holds the parameter is not
    // compared there. The rest of the type is, for a mistake of its own
    let field = "(struct [Sized (Size : usize)] |xs : [Array u8 (+ Size 1)] b : u8 = 1|)
(define f = {fn [forall (M : usize)] |a : [Array u8 (+ M 1)] s : [Array string M] -> Unit| (do
    @ ())})";
    let nothing = "3: error (type): nothing settles Size; write Sized [Size]";
    let call = "(define g = {fn [forall (N : usize)] |x : [Array u8 (+ N 1)] -> Unit| ()})
(define h = {fn [forall T (N : usize)] |x : T y : [Array T (+ N 1)] -> Unit| ()})
(define f = {fn [forall (M : usize)] |xs : [Array u8 (+ M 1)] -> Unit| @})";
    let open = "3: error (type): nothing settles N; write g [N]";
    // the function that is called leaves its own output open
    let made =
        "(define mk = {fn [forall (N : usize)] |x : u8 -> [Array u8 (+ N 1)]| (fill [(+ N 1)] x)})
(struct [Bx (N : usize)] |xs : [Array u8 N]|)
(define bx = {fn [forall (N : usize)] |x : u8 -> [Bx (+ N 1)]| (Bx xs = (mk [N] x))})
(define h = {fn [forall T (N : usize)] |x : T y : [Array T N] -> Unit| ()})
(define b = (bx @ 1))
(define f = {fn |y : [Array u8 4] -> [Array u8 4]| (do
    (let r = (mk @ 1))
    ";
    let made = |item: &str| format!("{made}{item})}})");
    let (b, r) = (
        "5: error (type): nothing settles N; write bx [N]",
        "7: error (type): nothing settles N; write mk [N]",
    );
    assert_reports(&[
        (field, "(let n = (Sized [M] xs = a))", &[]),
        (field, "(let n = (Sized xs = a))", &[nothing]),
        (
            field,
            "(let n = (Sized xs = a b = \"s\"))",
            &[
                nothing,
                "3: error (type_mismatch): expected a u8 for b, found a string",
            ],
        ),
        (
            field,
            "(let n = (Sized xs = s))",
            &[
                nothing,
                "3: error (type_mismatch): expected an [Array u8 ?] for xs, found an [Array string M]",
            ],
        ),
        (
            field,
            "(let n = (Sized xs = 5))",
            &[
                nothing,
                "3: error (type_mismatch): expected an [Array u8 ?] for xs, found an i32",
            ],
        ),
        (call, "(g [M] xs)", &[]),
        (call, "(g xs)", &[open]),
        // the error in the first argument's type says nothing of the second
        (
            call,
            "(h (Option.None [Nope]) 5)",
            &[
                "3: error (name): Nope is not bound",
                "3: error (type_mismatch): expected an [Array [Option ?] ?] for y, found an i32",
            ],
        ),
    ]);
    // what is made of a type with such a length, right and with a mistake
    for item in [
        "r",
        "(do (let q = r.3) y)",
        "(do (let q = b.xs.3) y)",
        "(match r (array p q s t) => (array t s q p))",
        "(match r (array p .. q) => r)",
        "(match b (Bx xs = (array _ _ _ _)) => y)",
        "(do (let c = (Bx ..b)) c.xs)",
        "(do (h r (array y y)) (rest (append (array 1_u8) r)))",
        "(if true r y)",
    ] {
        let program = made(item);
        assert_reports(&[(&program, "[3]", &[]), (&program, "", &[b, r])]);
    }
    for (item, says) in [
        (
            "\"s\"",
            "expected an [Array u8 4] for the fn's output, found a string",
        ),
        (
            "(array r.0)",
            "expected an [Array u8 4] for the fn's output, found an [Array u8 1]",
        ),
        (
            "(match r (array \"s\" ..) => y)",
            "the pattern is a string, and the value a u8",
        ),
        (
            "(match r (list ..) => y)",
            "a list pattern cannot match an [Array u8 ?]",
        ),
        (
            "(do (h r 5) y)",
            "expected an [Array [Array u8 ?] ?] for y, found an i32",
        ),
    ] {
        let program = made(item);
        let line = if says.contains("fn's output") { 6 } else { 8 };
        let says = format!("{line}: error (type_mismatch): {says}");
        assert_reports(&[(&program, "", &[b, r, &says])]);
    }
}

#[test]
fn a_value_parameter_that_an_error_leaves_open_has_one_report() {
    // #value_argument_fits_kind, #nested_expressions_flatten,
    // #subtraction_needs_bound: what the call gives is not compared where it
    // holds the parameter
    let rest =
        "(define f = {fn [forall (M : usize)] |big : [Array u8 4294967295] one : [Array u8 1]
    xs : [Array u8 (max M 3)] ys : [Array u8 M] -> @})";
    let (over, nests) = (
        "2: error (type): (+ 1 4294967295) overflows",
        "2: error (type): (+ M (max 3 M)) cannot be one expression",
    );
    let fill = "(define f = {fn [forall (N : usize)] |xs : [Array u8 N] -> @| (append (fill [(- 8 N)] 0_u8) xs)})";
    let may = "1: error (type): (- 8 N) may underflow; add [Le N 8]";
    let header = "(struct [D (N : usize)] |xs : [Array u8 N] ys : [Array u8 8] = @|)";
    let copy = "(struct [Bx T] |x : T b : u8|)
(define bx = (Bx x = 'a' b = 1))
(define a = (Bx @))";
    let nope = "3: error (name): nope is not bound";
    assert_reports(&[
        (rest, "[Array u8 1]| (rest (append one one))", &[]),
        (rest, "[Array u8 9]| (rest (append big one))", &[over]),
        (
            rest,
            "[Array u8 9]| (rest (append big big))",
            &["2: error (type): (+ 4294967295 4294967295) overflows"],
        ),
        (rest, "[Array u8 9]| (rest (append xs ys))", &[nests]),
        (
            rest,
            "string| (rest (append xs ys))",
            &[
                nests,
                "2: error (type_mismatch): expected a string for the fn's output, found an [Array ? ?]",
            ],
        ),
        // an item, or a pattern of it
        (
            rest,
            "u8| (do (let r = (rest (append big one))) r.0)",
            &[over],
        ),
        (
            rest,
            "u8| (match (rest (append big one)) (array p) => 1)",
            &[over],
        ),
        (
            rest,
            "u8| (match (rest (append big one)) (array p ..) => \"s\")",
            &[
                over,
                "2: error (type_mismatch): expected a u8 for the fn's output, found a string",
            ],
        ),
        (
            &fill.replace("usize)", "usize) with [Le N 8]"),
            "[Array u8 8]",
            &[],
        ),
        (fill, "[Array u8 8]", &[may]),
        (
            fill,
            "string",
            &[
                may,
                "1: error (type_mismatch): expected a string for the fn's output, found an [Array u8 ?]",
            ],
        ),
        (header, "(append (fill [0] 0_u8) (fill [8] 0_u8))", &[]),
        (
            header,
            "(append (fill [(- 8 N)] 0_u8) xs)",
            &["1: error (type): a type header has no bounds, so (- 8 N) cannot be proved"],
        ),
        (
            header,
            "(append (fill [(- 2 5)] 0_u8) (array 1_u8))",
            &["1: error (type): (- 2 5) underflows"],
        ),
        // a source that has an error settles nothing, and is why
        (copy, "..bx b = 2", &[]),
        (copy, "..nope b = 2", &[nope]),
        (
            copy,
            "..nope b = \"s\"",
            &[
                nope,
                "3: error (type_mismatch): expected a u8 for b, found a string",
            ],
        ),
    ]);
    // the field's type and its default each write the subtraction
    let header = "1: error (type): a type header has no bounds, so (- 8 N) cannot be proved";
    assert_reports(&[(
        "(struct [Pad (N : usize)] |xs : [Array u8 N] pad : [Array u8 (- 8 N)] = (fill [(- 8 N)] 0_u8)|)
(define all = {fn [forall (N : usize)] |p : [Pad N] -> [Array u8 8]| (append p.pad p.xs)})",
        "",
        &[header, header],
    )]);
}

#[test]
fn a_bound_that_fails_is_the_only_report() {
    // #bounds_proved_at_call, #value_argument_fits_kind: the bound is why the
    // value does not fit
    let cases = [
        ("(let y = (rest none))", "[Lt 0 0]"),
        ("(let y = rest [u8] [0])", "[Lt 0 0]"),
        ("(pad [9] (panic \"\"))", "[Le 9 8]"),
        (
            "(let y : [Array u8 1] = (pad [9] (array 1_u8)))",
            "[Le 9 8]",
        ),
        ("(let y = pad [9])", "[Le 9 8]"),
        ("(let y = local [9])", "[Le 9 8]"),
    ];
    for (item, goal) in cases {
        let pad = "{fn [forall (N : usize) with [Le N 8]] |x : [Array u8 (- 8 N)] -> [Array u8 (- 8 N)]| x}";
        let t = typed(&format!(
            "(define pad = {pad})
(define f = {{fn |none : [Array u8 0] -> Unit| (do
    (let local = {pad})
    {item}
    ())}})"
        ));
        let want = format!("src/main.tsc:4: error (impl): {goal} does not hold");
        assert_eq!(t.reports, [want], "{item}");
    }
}

#[test]
fn an_error_inside_a_type_is_not_compared() {
    // #alias_value_flattening, #list_builtin, #if_branch_types, #arm_types,
    // #type_argument_conflicts: the type's own report is the only one,
    // whatever stands beside it
    let bad = [
        ("[Up (max M 3)]", BX_NESTS),
        ("[Array u8]", "error (type): Array takes two type arguments"),
    ];
    // the bad type is on line 5, in P, and what meets it is right
    let cases = [
        "|a : [Array u8 M]| (let w : [List P] = (list (array 1_u8)))",
        "|a : [Array u8 M]| (let w : [Option P] = (Option.None [[Array u8 4]]))",
        "|a : [Array u8 M]| (let w : [[List P] -> u8] = {fn |x : [List u8] -> u8| 1})",
        "|a : [Array u8 M]| (let w = {fn |x : [List u8] -> [List P]| x})",
        "|a : [Array u8 M]| (let w = {fn |x : u8 y : [List P] = (list [u8]) -> u8| x})",
        "|a : [Array u8 M]| (let w = {fn |x : [List P] -> u8| (recur (list [u8]))})",
        "|a : [List P] b : [List u8]| (if true a b)",
        "|a : [List P] b : [List u8]| (if true b a)",
        "|a : [List P] b : [List u8]| (match 1\n    0 => a\n    1 => b\n    _ => a)",
        "|a : [List P] b : [List u8]| (list b a b)",
        "|a : [List P] b : [List u8]| (list a b)",
        "|a : [List P] b : [List u8]| (list [[List u8]] a b)",
        "|a : [List P] b : [List u8]| (both a b)",
        "|a : [List P] b : [List u8]| (both b a)",
        "|a : [List P] b : [List u8]| (both [[List u8]] a b)",
        "|a : [List P] b : [List u8]| (let c = (Cell ..k x = a))",
        "|a : [List P] b : [List u8]| (loop |x : [List u8] = a -> [List u8]| x)",
    ];
    for (ty, report) in bad {
        for case in cases {
            let (params, item) = case[1..].split_once('|').unwrap();
            let item = item.replace('P', ty);
            let params = params.replace('P', ty);
            let t = typed(&format!(
                "{BX}(type [Up (N : usize)] = [Array u8 (+ N 1)])
(define both = {{fn [forall T] |x : T y : T -> Unit| ()}})
(struct [Cell T] |x : T @|) (define k = (Cell (list 1_u8)))
(define f = {{fn [forall (M : usize)] |{params} -> Unit| (do {item} ())}})"
            ));
            assert_eq!(
                t.reports,
                [format!("src/main.tsc:5: {report}")],
                "{ty} {case}"
            );
        }
    }
}

#[test]
fn a_type_with_an_error_inside_still_differs_elsewhere() {
    // type_mismatch: what is no part of the error is compared, so a second
    // mistake is reported too
    let cases = [
        (
            "(let w : [List P] = 5_u8)",
            "expected a [List ?] for the let's annotation, found a u8",
        ),
        (
            "(let w : [Pair u8 P] = (Pair \"\" (list 1_u8)))",
            "expected a [Pair u8 ?] for the let's annotation, found a [Pair string [List u8]]",
        ),
        ("(if true a 5_u8)", "the branches are a [List ?] and a u8"),
        (
            "(match 1\n        0 => a\n        1 => b\n        _ => c)",
            "the arms are a [List u8] and a [List string]",
        ),
        (
            "(match 1\n        0 => a\n        1 => 5_u8\n        _ => b)",
            "the arms are a [List ?] and a u8",
        ),
        (
            "(list a b c)",
            "a [List u8] and a [List string] in one list",
        ),
        (
            "(one3 a b c)",
            "T is [List u8] from b but [List string] from c",
        ),
        (
            "(one3 b a c)",
            "T is [List u8] from b but [List string] from c",
        ),
    ];
    for (item, second) in cases {
        let item = item.replace(" P", " [Array u8]");
        let t = typed(&format!(
            "(define one3 = {{fn [forall T] |x : T y : T z : T -> Unit| ()}})
(define f = {{fn |a : [List [Array u8]] b : [List u8] c : [List string] -> Unit| (do
    {item}
    ())}})"
        ));
        let array = "error (type): Array takes two type arguments";
        let mut want = vec![array.to_string()];
        if item.contains("Array") {
            want.push(array.to_string());
        }
        want.push(format!("error (type_mismatch): {second}"));
        let got: Vec<&str> = (t.reports.iter())
            .map(|r| r.splitn(3, ':').nth(2).unwrap().trim_start())
            .collect();
        assert_eq!(got, want, "{item}");
    }
}

#[test]
fn two_types_that_fit_say_together_what_each_says() {
    // type_mismatch, #never_fits_anywhere: branches, arms, items and arguments
    // take from each type the part that is no error. So a later mistake is
    // reported, and nothing that only follows from an error
    let list = "|a : [List P] b : [List u8] -> Unit|";
    let pairs = "|p : [Pair P u8] q : [Pair P P] r : [Pair u8 string] s : [Pair u8 P] -> Unit|";
    let lists = "|f : [List [[forall A] P -> A]] g : [List [[forall B] B -> P]] -> Unit|";
    let cases = [
        // a Never changes nothing
        (list, "(list a (panic \"\") b)", ""),
        (list, "(array a (panic \"\") b)", ""),
        (
            "|a : [List P] -> [List [List P]]|",
            "(list a (panic \"\"))",
            "",
        ),
        (
            list,
            "(let c : [List [List u8]] = (list a (panic \"\")))",
            "",
        ),
        (
            list,
            "(list a (panic \"\") 5_u8)",
            "a [List ?] and a u8 in one list",
        ),
        (
            "|o : [Option u8] -> Unit|",
            "(match 1 0 => Option.None [P] 1 => (panic \"\") _ => o)",
            "Option.None [[Array u8]] is a constructor; write (Option.None [u8])",
        ),
        // nor does an error
        (
            list,
            "(list a nope 5_u8)",
            "a [List ?] and a u8 in one list",
        ),
        (
            list,
            "(match 1 0 => a 1 => nope _ => 5_u8)",
            "the arms are a [List ?] and a u8",
        ),
        (
            list,
            "(one3 a nope 5_u8)",
            "T is [List ?] from a but u8 from 5_u8",
        ),
        // and any other type takes its place
        (
            "|b : u8 -> Unit|",
            "(let c : [List string] = (list nope b))",
            "expected a [List string] for the let's annotation, found a [List u8]",
        ),
        (
            "|b : u8 -> Unit|",
            "(let c : string = (if true nope b))",
            "expected a string for the branch, found a u8",
        ),
        (
            "|-> Unit|",
            "(list nope 1_u8 \"s\")",
            "a u8 and a string in one list",
        ),
        (
            "|-> Unit|",
            "(match 1 0 => nope 1 => 1_u8 _ => \"s\")",
            "the arms are a u8 and a string",
        ),
        (
            "|-> Unit|",
            "(one3 nope 1_u8 \"s\")",
            "T is u8 from 1_u8 but string from \"s\"",
        ),
        // a type with more errors, or with others
        (
            pairs,
            "(list p q r)",
            "a [Pair ? u8] and a [Pair u8 string] in one list",
        ),
        (
            pairs,
            "(match 1 0 => p 1 => q _ => r)",
            "the arms are a [Pair ? u8] and a [Pair u8 string]",
        ),
        (
            pairs,
            "(one3 p q r)",
            "T is [Pair ? u8] from p but [Pair u8 string] from r",
        ),
        (
            pairs,
            "(let c : [Pair u8 string] = (if true p q))",
            "expected a [Pair u8 string] for the branch, found a [Pair ? u8]",
        ),
        (
            pairs,
            "(list s p r)",
            "a [Pair u8 u8] and a [Pair u8 string] in one list",
        ),
        // in a generic function's type, whose parameters have other names
        (
            lists,
            "(let c : [List u8] = (if true f g))",
            "expected a [List u8] for the let's annotation, found a [List [[forall A] A -> A]]",
        ),
        (
            lists,
            "(let c : [List [[forall C] C -> C]] = (if true f g))",
            "",
        ),
    ];
    for (head, item, mistake) in cases {
        let body = match head.contains("Unit") {
            true => format!("(do {item} ())"),
            false => item.to_string(),
        };
        let f = format!("(define f = {{fn {head} {body}}})");
        let t = typed(&format!(
            "(define one3 = {{fn [forall T] |x : T y : T z : T -> Unit| ()}})\n{}",
            f.replace('P', "[Array u8]")
                .replace("[Array u8]air", "Pair")
        ));
        // each error has its own report
        let mut want = vec!["nope is not bound"; item.matches("nope").count()];
        let bad = f.matches('P').count() - f.matches("Pair").count();
        want.extend(vec!["Array takes two type arguments"; bad]);
        want.extend(Some(mistake).filter(|m| !m.is_empty()));
        let mut got: Vec<&str> = (t.reports.iter())
            .map(|r| r.split_once("): ").unwrap().1)
            .collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "{item}");
    }
}

#[test]
fn an_error_in_a_type_is_not_reported_as_a_missing_parameter() {
    // #alias_parameters, #bound_names, #impl_parameters_in_header: the type
    // that has the error may be what names the parameter
    let t = typed(
        "(trait [Show T] show : [T -> string])
(type [Q T] = [Array T])
(impl [forall (M : usize)] [Show [Array M]] show = {fn |x : [Array u8 M] -> string| \"\"})
(define f = {fn [forall (M : usize) with [Show [Array M]]] |b : [Array u8 M] -> Unit| ()})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (type): Array takes two type arguments",
            "src/main.tsc:3: error (type): Array takes two type arguments",
            "src/main.tsc:4: error (type): Array takes two type arguments",
        ]
    );
}

#[test]
fn a_generic_function_used_as_a_value_is_flat() {
    // #nested_expressions_flatten: its whole type is, its parameters too
    let t = typed(&format!(
        "{BX}(trait [Mk T] mk : [[forall (N : usize)] T [Array u8 N] -> [Array u8 (+ N 1)]])
(impl [Mk u8] mk = {{fn [forall (N : usize)] |x : u8 a : [Array u8 N] -> [Array u8 (+ N 1)]| (fill [(+ N 1)] x)}})
(define longer = {{fn go [forall (N : usize)] |a : [Array u8 N] b : [Array u8 (+ N 1)] -> Unit| (do
    (let fine = go [(+ N 1)])
    (let own = go [(max N 3)])
    ())}})
(define f = {{fn [forall (M : usize)] |a : [Array u8 M] -> Unit| (do
    (let k = {{fn [forall (N : usize)] |a : [Array u8 N] -> [Array u8 (+ N 1)]| (fill [(+ N 1)] 0_u8)}})
    k [M] mk [u8] [M] Bx.xs [M] append [u8] [M] [1]
    (let whole = longer [(max M 3)])
    (let built_in = append [u8] [(max M 3)] [1])
    (let method = mk [u8] [(max M 3)])
    (let ctor = Bx [(max M 3)])
    (let accessor = Bx.xs [(max M 3)])
    (let local = k [(max M 3)])
    ())}})"
    ));
    let nests = |n: u32, m: &str| {
        format!("src/main.tsc:{n}: error (type): (+ 1 (max 3 {m})) cannot be one expression")
    };
    let mut want = vec![nests(6, "N")];
    want.extend([11, 12, 13, 14, 15, 16].map(|n| nests(n, "M")));
    assert_eq!(t.reports, want);
}

#[test]
fn a_parameter_that_nests_is_reported_at_the_call() {
    // #nested_expressions_flatten: no argument can fit it, so what was given
    // is not compared, and it is not only the result that counts
    let t = typed(&format!(
        "{BX}(struct [By (N : usize) (K : usize)] |xs : [Array u8 (+ N K)]|)
(define g = {{fn [forall (N : usize)] |f : [Array u8 (+ N 1)] n : [Array u8 N] -> Unit| ()}})
(define both = {{fn [forall (N : usize)] |n : [Array u8 N] f : [Array u8 (+ N 1)] -> [Array u8 (+ N 1)]| f}})
(define f = {{fn [forall (M : usize)] |n : [Array u8 (max M 3)] b : [By (max M 3) 0] -> Unit| (do
    (g (array 1_u8) n)
    (Bx [(max M 3)] xs = (panic \"\"))
    (both n (array 1_u8))
    (let fine = (By.xs [(max M 3)] b))
    ())}})"
    ));
    let want = [6, 7, 8].map(|n| format!("src/main.tsc:{n}: {BX_NESTS}"));
    assert_eq!(t.reports, want);
}

#[test]
fn the_advice_for_a_type_parameter_named_as_a_type_is_free() {
    // #type_parameter_not_a_type
    let t = typed(
        "(struct T |a : u8|)
(struct Up |a : u8|)
(struct UpType |a : u8|)
(struct Employee |a : u8|)
(trait [Grow T] grow : [T -> u8])
(trait [Shrink U Up] shrink : [U Up -> u8])
(trait [Hire Employee] hire : [Employee -> u8])",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:5: error (type): T is an existing type; write TType",
            "src/main.tsc:6: error (type): Up is an existing type",
            "src/main.tsc:7: error (type): Employee is an existing type; write E or EmployeeType",
        ],
    );
}
