//! The type pass on the forms: calls and their arguments (`#calls`),
//! constructors (`#struct_construction`, `#generic_constructors`),
//! brackets (`#parens_vs_braces`), if and match (`#if`, `#match`),
//! `#uncalled_variant`, defines (`#annotation_cycles`) and value
//! parameters (`#value_arguments`). Each test names the ids it checks.

mod common;

use common::typed;

fn assert_errors(t: &common::Typed, want: &[&str]) {
    assert_eq!(t.errors, want, "\n{}", t.reports.join("\n"));
}

#[test]
fn arguments_bind_by_position_then_by_name() {
    // #positional_arguments, #named_arguments, #omitted_arguments
    let t = typed(
        "(define pick = {fn |x : u32 = 1 y : u32 -> u32| (+ x y)})\n\
         (define a = (pick 5 6))\n\
         (define b = (pick 5))\n\
         (define c = (pick y = 6))\n\
         (define d = (pick y = 6 x = 2))\n\
         (define e = (pick 2 y = 6))\n\
         (define f = (pick y = 6 2))\n\
         (define g = (pick 2 x = 3))\n\
         (define h = (pick z = 1))\n\
         (define i = (+ 1 2 3))",
    );
    assert_errors(
        &t,
        &["3 arity", "7 arity", "8 arity", "9 arity", "10 arity"],
    );
    assert_eq!(t.ty("c"), "u32");
}

#[test]
fn names_are_known_only_for_some_callees() {
    // #names_known_at_call, #parameter_separator
    let t = typed(
        "(define pick = {fn |x : u32 = 1 y : u32 -> u32| (+ x y)})\n\
         (define sorted = {fn |xs : [List u32] @ descending : bool = false -> [List u32]| xs})\n\
         (define a = (sorted (list 3_u32 1_u32) descending = true))\n\
         (define b = (sorted (list 3_u32 1_u32) true))\n\
         (define c = (do (let p = pick) (p 2 6)))\n\
         (define d = (do (let p = pick) (p y = 6)))\n\
         (define e = ({fn |x : u32 -> u32| x} x = 1))\n\
         (define f = (do (let inc = {fn |x : u32 -> u32| x}) (inc x = 1)))",
    );
    assert_errors(&t, &["4 arity", "6 arity", "7 arity"]);
    assert_eq!(t.ty("c"), "u32");
    assert_eq!(t.ty("f"), "u32");
}

#[test]
fn structs_are_built_by_name() {
    // #struct_construction, #field_binding_errors, #copying_fields
    let t = typed(
        "(struct Point |x : i32 y : i32|)\n\
         (struct Range |start : i32 stop : i32 @ step : i32 = 1|)\n\
         (define a = (Point 1 2))\n\
         (define b = (Point x = 1 y = 2 z = 3))\n\
         (define c = (Range 0 10))\n\
         (define d = (Range 0 10 2))\n\
         (define e = (Point x = 1))\n\
         (define o : Point = (Point x = 0 y = 0))\n\
         (define f = (Point ..o x = 5))\n\
         (define g = (Range ..c 5))\n\
         (define h = Point)\n\
         (define i = o.x)\n\
         (define j = Point.y)\n\
         (define k = o.z)",
    );
    assert_errors(
        &t,
        &[
            "3 arity", "4 arity", "6 arity", "7 arity", "10 arity", "14 type",
        ],
    );
    assert_eq!(t.ty("f"), "Point");
    assert_eq!(t.ty("h"), "[i32 i32 -> Point]");
    assert_eq!(t.ty("i"), "i32");
    assert_eq!(t.ty("j"), "[Point -> i32]");
}

#[test]
fn generic_constructors_settle_from_their_fields() {
    // #generic_constructors, #option_type_arguments, #generic_accessors
    let t = typed(
        "(struct [Couple A B] |first : A second : B|)\n\
         (define a = (Couple [u8] [string] first = 1 second = \"one\"))\n\
         (define b = (Couple first = 1 second = \"one\"))\n\
         (define c = (Couple [u8] first = 1 second = \"one\"))\n\
         (define d = (Option.Some 5))\n\
         (define e = (Option.Some [u8] 5))\n\
         (define f = (Option.None [i32]))\n\
         (define g = (Result.Error [u32] error = \"bad input\"))\n\
         (define h = (Result.Ok value = 1))\n\
         (define i = (Option.None))\n\
         (define j = Couple.first)\n\
         (define k = (Couple.first a))\n\
         (define l = (Pair 1 \"one\"))\n\
         (define m = (Result.Error [u32] \"bad input\"))",
    );
    assert_errors(&t, &["9 type", "10 type", "11 type", "14 arity"]);
    assert_eq!(t.ty("a"), "[Couple u8 string]");
    assert_eq!(t.ty("b"), "[Couple i32 string]");
    assert_eq!(t.ty("c"), "[Couple u8 string]");
    assert_eq!(t.ty("d"), "[Option i32]");
    assert_eq!(t.ty("e"), "[Option u8]");
    assert_eq!(t.ty("g"), "[Result u32 string]");
    assert_eq!(t.ty("k"), "u8");
    assert_eq!(t.ty("l"), "[Pair i32 string]");
}

#[test]
fn a_form_is_in_braces_when_it_gives_a_function() {
    // #braces_for_functions, #wrong_bracket, #bracket_by_known_type,
    // #generic_value_parens
    let t = typed(
        "(define make_adder = {fn |x : u32 -> [u32 -> u32]| {fn |y : u32 -> u32| (+ x y)}})\n\
         (define identity = {fn [forall T] |x : T -> T| x})\n\
         (define a = {make_adder 1})\n\
         (define b = (make_adder 1))\n\
         (define c = {+ 1 2})\n\
         (define d = {if true {make_adder 1} {make_adder 2}})\n\
         (define e = (if true {make_adder 1} {make_adder 2}))\n\
         (define f = {identity [u32 -> u32] {make_adder 1}})\n\
         (define g = (identity [u32 -> u32] {make_adder 1}))\n\
         (define h = {fn [forall T] |x : T -> T| (identity x)})",
    );
    assert_errors(&t, &["4 bracket", "5 bracket", "7 bracket", "9 bracket"]);
    assert_eq!(t.ty("a"), "[u32 -> u32]");
}

#[test]
fn a_value_in_the_wrong_bracket_is_reported_once() {
    // #wrong_bracket: where a function is wanted, the braces of {print "x"} are
    // right and its type is not. In ( ) it would be no better
    let items = "(define d = {fn |-> Unit| ()})
(define mk = {fn |x : u8 -> [-> Unit]| {fn |-> Unit| (debug x)}})
(define call = {fn |g : [-> Unit] -> Unit| (g)})
(define half = {fn |n : u8 -> u8| n})
(define two = {fn [forall T] |a : T b : T -> T| a})
";
    let mismatch = |found: &str| format!("(type_mismatch): {found}");
    let unit = "(bracket): the call gives a Unit, not a function; write it in ( )";
    let function = "(bracket): the call gives a function, a [-> Unit]; write it in { }";
    let one = |form: &str, want: &[&str]| {
        let t = typed(&format!("{items}{form}"));
        let want: Vec<String> = want
            .iter()
            .map(|w| format!("src/main.tsc:6: error {w}"))
            .collect();
        assert_eq!(t.reports, want, "{form}");
    };
    for (form, found) in [
        (
            "(define main = {print \"x\"})",
            "expected a [-> Unit] for main, found a Unit",
        ),
        (
            "(define a : [-> Unit] = {print \"x\"})",
            "expected a [-> Unit] for the define's annotation, found a Unit",
        ),
        (
            "(define a : u8 = (mk 1))",
            "expected a u8 for the define's annotation, found a [-> Unit]",
        ),
        (
            "(define a = (do (let g : [-> Unit] = {print \"x\"}) (g)))",
            "expected a [-> Unit] for the let's annotation, found a Unit",
        ),
        (
            "(define a = (call {print \"x\"}))",
            "expected a [-> Unit] for g, found a Unit",
        ),
        (
            "(define a = (half (mk 1)))",
            "expected a u8 for n, found a [-> Unit]",
        ),
        (
            "(define a = {two [[-> Unit]] d {print \"x\"}})",
            "expected a [-> Unit] for b, found a Unit",
        ),
        (
            "(define a = (list [i32] 1 (mk 1)))",
            "expected an i32 for an item, found a [-> Unit]",
        ),
        (
            "(define a : [-> Unit] = {if true d {print \"x\"}})",
            "expected a [-> Unit] for the branch, found a Unit",
        ),
        (
            "(define a : [-> Unit] = {if true {print \"x\"} d})",
            "expected a [-> Unit] for the branch, found a Unit",
        ),
        (
            "(define a : u8 = (if true (mk 1) 1))",
            "expected a u8 for the branch, found a [-> Unit]",
        ),
        (
            "(define a : [-> Unit] = {match 1 1 => d _ => {print \"x\"}})",
            "expected a [-> Unit] for the arm, found a Unit",
        ),
        (
            "(define a = (if (mk 1) 1 2))",
            "the condition must be a bool, not a [-> Unit]",
        ),
        (
            "(define a = ({print \"x\"} 1))",
            "{print \"x\"} is a Unit, not a function",
        ),
    ] {
        one(form, &[&mismatch(found)]);
        // so is one that a form inside gives, whatever its bracket
        for form_of in [
            "do @",
            "do (let y = 1) @",
            "do {do @}",
            "do (do @)",
            "if true @ @",
            "match 1 0 => ditto 1 => @ _ => @",
            "if true {match 1 _ => @} {do @}",
        ] {
            let wrapped = |text: &str| {
                let (unit, function) = ("{print \"x\"}", "(mk 1)");
                text.replace(unit, &format!("{{{}}}", form_of.replace('@', unit)))
                    .replace(function, &format!("({})", form_of.replace('@', function)))
            };
            one(&wrapped(form), &[&mismatch(&wrapped(found))]);
        }
    }
    // main's type is known with no annotation
    for form in [
        "{if true d {print \"x\"}}",
        "{if true {print \"x\"} d}",
        "{match 1 1 => d _ => {do {print \"x\"}}}",
        "{do {match 1 1 => {print \"x\"} 2 => d _ => {fn |-> Unit| ()}}}",
    ] {
        let place = if form.contains("match") {
            "arm"
        } else {
            "branch"
        };
        let found = format!("expected a [-> Unit] for the {place}, found a Unit");
        one(&format!("(define main = {form})"), &[&mismatch(&found)]);
        one(
            &format!("(define main : [-> Unit] = {form})"),
            &[&mismatch(&found)],
        );
    }
    one(
        "(define main = {if true (mk 1) {match 1 1 => 5 _ => d}})",
        &[
            function,
            &mismatch("expected a [-> Unit] for the arm, found an i32"),
        ],
    );
    // nothing settles T, since the argument is no Pair, or no function
    let nothing = |f: &str| format!("(type): nothing settles T; write {f} [T]");
    for (form, want) in [
        ("(q (mk 1))", vec![nothing("q")]),
        ("(q (do (mk 1)))", vec![nothing("q")]),
        ("(q (do {mk 1}))", vec![nothing("q")]),
        ("(r {print \"x\"})", vec![nothing("r")]),
        ("(r {do {print \"x\"}})", vec![nothing("r")]),
        // the bracket is wrong for a Pair too
        ("(q {print \"x\"})", vec![unit.to_string(), nothing("q")]),
        // a T may be a function
        ("{two (mk 1) (mk 1)}", vec![function.to_string(); 2]),
        (
            "{two (mk 1) ()}",
            vec![
                function.to_string(),
                mismatch("T is [-> Unit] from (mk 1) but Unit from ()"),
            ],
        ),
    ] {
        let want: Vec<&str> = want.iter().map(|w| w.as_str()).collect();
        let fns = "(define q = {fn [forall T] |p : [Pair T T] -> Unit| ()}) \
             (define r = {fn [forall T] |g : [T -> T] -> Unit| ()})";
        one(&format!("{fns} (define a = {form})"), &want);
    }
    // The bracket's report goes only if nothing is open once that argument is
    // corrected: what is open for another reason says nothing about it
    let arity = "(arity): y has no default";
    let nothing =
        |names: &str, args: &str| format!("(type): nothing settles {names}; write q {args}");
    for (sig, call, want) in [
        (
            "[forall T U] |x : [List T] y : T -> [List U]|",
            "(q (mk 1))",
            vec![arity, function, &nothing("U", "[T] [U]")],
        ),
        (
            "[forall T U] |x : [List T] y : [Pair T T] -> [List U]|",
            "(q (mk 1) (Pair 1 \"a\"))",
            vec![
                function,
                &mismatch("T is both i32 and string from (Pair 1 \"a\")"),
                &nothing("U", "[T] [U]"),
            ],
        ),
        (
            "[forall (N : usize) U with [Le 5 N]] |x : [Array u8 N] y : [Array u8 (- N 5)] -> [List U]|",
            "(q (array 1_u8) (mk 1))",
            vec![
                function,
                &nothing("U", "[1] [U]"),
                "(impl): [Le 5 1] does not hold",
            ],
        ),
        (
            "[forall T U] |x : [List T] -> [List U]|",
            "(q (mk 1))",
            vec![function, &nothing("T or U", "[T] [U]")],
        ),
        // it is open for want of both
        (
            "[forall T U] |x : [List T] y : [List U] -> Unit|",
            "(q (mk 1) (mk 2))",
            vec![function, function, &nothing("T or U", "[T] [U]")],
        ),
        // either one settles T
        (
            "[forall T] |x : [List T] y : [Pair T T] -> Unit|",
            "(q (mk 1) (mk 2))",
            vec![&nothing("T", "[T]")],
        ),
        (
            "[forall T U] |x : [List T] y : [Pair T U] -> Unit|",
            "(q (list 1) (mk 2))",
            vec![&nothing("U", "[i32] [U]")],
        ),
        // the N of (+ N 1) is not settled by x
        (
            "[forall T (N : usize)] |x : [Array T (+ N 1)] -> Unit|",
            "(q (mk 1))",
            vec![function, &nothing("T or N", "[T] [N]")],
        ),
        // x settles C, and the bound then T. y settles only T
        (
            "[forall C T with [Conv C T]] |x : [List C] y : [Pair T T] -> Unit|",
            "(q (mk 1) (Pair true true))",
            vec![&nothing("C", "[C]")],
        ),
        (
            "[forall C T with [Conv C T]] |x : [List C] y : [Pair T T] -> Unit|",
            "(q \"s\" (mk 1))",
            vec![function, &nothing("C", "[C]")],
        ),
    ] {
        let q = format!(
            "(trait [Conv C T] given C) (impl [Conv u8 bool]) (define q = {{fn {sig} (panic \"\")}})"
        );
        one(&format!("{q} (define a = {call})"), &want);
    }
    // each branch has another wrong type
    one(
        "(define a : [-> Unit] = {if true {do {print \"x\"}} 5})",
        &[
            &mismatch("expected a [-> Unit] for the branch, found a Unit"),
            &mismatch("expected a [-> Unit] for the branch, found an i32"),
        ],
    );
    // these brackets are wrong whatever the form gives
    let number = "(bracket): the call gives an i32, not a function; write it in ( )";
    let wants_fn = mismatch("expected a [-> Unit] for the define's annotation, found a Unit");
    let wants_u8 = mismatch("expected a u8 for the define's annotation, found a Unit");
    for (form, want) in [
        ("{do {+ 1 2} {print \"x\"}}", [number, &wants_fn]),
        (
            "{do (let y = {print \"y\"}) {print \"x\"}}",
            [unit, &wants_fn],
        ),
        ("{when true {print \"x\"}}", [unit, &wants_fn]),
        (
            "{loop |i : i32 = 0 -> Unit| {print \"x\"}}",
            [unit, &wants_fn],
        ),
        ("(do {print \"x\"})", [unit, &wants_u8]),
    ] {
        let ty = if want[1] == wants_u8 {
            "u8"
        } else {
            "[-> Unit]"
        };
        one(&format!("(define a : {ty} = {form})"), &want);
    }
    // the bracket is the one mistake
    for (form, want) in [
        ("(define a = {print \"x\"})", unit),
        ("(define a : Unit = {print \"x\"})", unit),
        ("(define a = (mk 1))", function),
        ("(define main = (mk 1))", function),
        ("(define a = (call (mk 1)))", function),
    ] {
        one(form, &[want]);
    }
    // the bracket and the type are both wrong
    one(
        "(define a : [-> u8] = (mk 1))",
        &[
            function,
            &mismatch("expected a [-> u8] for the define's annotation, found a [-> Unit]"),
        ],
    );
    one(
        "(define a : u8 = {print \"x\"})",
        &[
            unit,
            &mismatch("expected a u8 for the define's annotation, found a Unit"),
        ],
    );
    // both branches are in the wrong bracket, and one has the wrong type
    let both = "(if true (mk 1) {print \"x\"})";
    one(
        &format!("(define a : [-> Unit] = {{{}}})", &both[1..both.len() - 1]),
        &[
            function,
            &mismatch("expected a [-> Unit] for the branch, found a Unit"),
        ],
    );
    one(
        &format!("(define a : Unit = {both})"),
        &[
            unit,
            &mismatch("expected a Unit for the branch, found a [-> Unit]"),
        ],
    );
    // no type is written, so either value may be the wrong one
    one(
        &format!("(define a = {both})"),
        &[
            function,
            unit,
            &mismatch("the branches are a [-> Unit] and a Unit"),
        ],
    );
    for (form, bracket, found) in [
        (
            "(define a = {if true d {print \"x\"}})",
            unit,
            "the branches are a [-> Unit] and a Unit",
        ),
        (
            "(define a = (if true (mk 1) ()))",
            function,
            "the branches are a [-> Unit] and a Unit",
        ),
        (
            "(define a = {two d {print \"x\"}})",
            unit,
            "T is [-> Unit] from d but Unit from {print \"x\"}",
        ),
        (
            "(define a = (list () (mk 1)))",
            function,
            "a Unit and a [-> Unit] in one list",
        ),
    ] {
        one(form, &[bracket, &mismatch(found)]);
    }
}

#[test]
fn a_fn_literal_in_parens_is_reported_once() {
    // #fn_in_braces, wherever it stands
    let items = "(define call = {fn |g : [-> Unit] -> Unit| (g)})
(define any = {fn [forall T] |x : T -> T| x})
";
    let brackets = "(bracket): fn makes a function; write {fn ...}";
    let mismatch = |found: &str| format!("(type_mismatch): {found}");
    let one = |form: &str, want: &[&str]| {
        let t = typed(&format!("{items}{form}"));
        let got: Vec<&str> = (t.reports.iter())
            .map(|r| r.split_once("error ").unwrap().1)
            .collect();
        assert_eq!(got, want, "{form}");
    };
    for form in [
        "(define a = @)",
        "(define a : [-> Unit] = @)",
        "(define main = @)",
        "(define a = (do (let g = @) (g)))",
        "(define a = (do (let g : [-> Unit] = @) (g)))",
        "(define a = (call @))",
        "(define a = {any @})",
        "(define a = (@))",
        "(define a = (list @))",
        "(define a = {do @})",
        "(define a = {if true @ {fn |-> Unit| ()}})",
        "(define a = {fn |g : [-> Unit] = @ -> Unit| (g)})",
        "(define a = {fn |-> [-> Unit]| @})",
        "(define a = (do @ 1))",
    ] {
        one(&form.replace('@', "(fn |-> Unit| ())"), &[brackets]);
        one(&form.replace('@', "{fn |-> Unit| ()}"), &[]);
    }
    one("(define a = (fn [forall T] |x : T -> T| x))", &[brackets]);
    one(
        "(define a = ((fn [forall T] |x : T -> T| x) 1))",
        &[brackets],
    );
    // two in ( ), and the do around one
    one(
        "(define a = (fn |-> [-> Unit]| (fn |-> Unit| ())))",
        &[brackets, brackets],
    );
    one(
        "(define a = (do (fn |-> Unit| ())))",
        &[
            brackets,
            "(bracket): the do gives a function, a [-> Unit]; write it in { }",
        ],
    );
    // another mistake of a function
    one(
        "(define a = (fn |x : u8 -> u8| \"s\"))",
        &[
            brackets,
            &mismatch("expected a u8 for the fn's output, found a string"),
        ],
    );
    one(
        "(define a = (call (fn |x : u8 -> Unit| ())))",
        &[
            brackets,
            &mismatch("expected a [-> Unit] for g, found a [u8 -> Unit]"),
        ],
    );
    one(
        "(define a = (list () (fn |-> Unit| ())))",
        &[brackets, &mismatch("a Unit and a [-> Unit] in one list")],
    );
    // no function is wanted, so the type is what is wrong, as with (mk 1) above
    one(
        "(define a : u8 = (do (fn |-> Unit| ())))",
        &[&mismatch(
            "expected a u8 for the define's annotation, found a [-> Unit]",
        )],
    );
}

#[test]
fn a_wrong_bracket_beside_another_mistake_is_reported() {
    // #wrong_bracket: the type wanted is a function, so the () or the
    // (print "none") is what is wrong. Once it is d, (mk 1) is still in ( )
    let items = "(define d = {fn |-> Unit| (print \"d\")})
(define mk = {fn |x : u8 -> [-> Unit]| {fn |-> Unit| (debug x)}})
";
    let bracket = |line: u32| {
        format!(
            "src/main.tsc:{line}: error (bracket): the call gives a function, a [-> Unit]; \
             write it in {{ }}"
        )
    };
    let mismatch =
        |line: u32, found: &str| format!("src/main.tsc:{line}: error (type_mismatch): {found}");
    for (form, want) in [
        (
            "(define pick : [-> Unit] =
    {if true
        (mk 1)
        ()})",
            [
                bracket(5),
                mismatch(6, "expected a [-> Unit] for the branch, found a Unit"),
            ],
        ),
        (
            "(define pick = {fn |n : u8 -> [-> Unit]|
    {match n
        0 => (mk 1)
        1 => d
        _ => (print \"none\")}})",
            [
                bracket(5),
                mismatch(7, "expected a [-> Unit] for the arm, found a Unit"),
            ],
        ),
        (
            "(define pick : [-> Unit] =
    {if true
        ()
        (mk 1)})",
            [
                bracket(6),
                mismatch(5, "expected a [-> Unit] for the branch, found a Unit"),
            ],
        ),
    ] {
        let t = typed(&format!("{items}{form}"));
        assert_eq!(t.reports, want, "{form}");
    }
}

#[test]
fn if_and_match_branches_have_one_type() {
    // #if_condition, #if_branch_types, #never_fits_anywhere, #arm_types
    let t = typed(
        "(define a = (if 1 2 3))\n\
         (define b = (if true 5 2.5))\n\
         (define c = (if true 5 (panic)))\n\
         (define d = (match 3 n if (> n 2) => \"big\" n => \"small\"))\n\
         (define e = (match 3 1 => 1.0 _ => \"none\"))\n\
         (define f : u32 = (panic \"no size\"))",
    );
    assert_errors(
        &t,
        &["1 type_mismatch", "2 type_mismatch", "5 type_mismatch"],
    );
    assert_eq!(t.ty("c"), "i32");
    assert_eq!(t.ty("d"), "string");
}

#[test]
fn a_branch_is_compared_with_the_type_that_is_written() {
    // #if_branch_types, #arm_types: where a type is written, it tells which
    // branch is wrong. The define is on line 7
    let items = "(define d = {fn |-> Unit| (print \"d\")})
(define s = {fn |x : string -> i32| 1})
(define two = {fn [forall T] |x : T y : T -> T| x})
(enum W Fist Sword)
(define c = true)
(define n = 1)
";
    let check = |form: &str, want: &[(u32, &str)]| {
        let t = typed(&format!("{items}{form}"));
        let line = |(l, w): &(u32, &str)| {
            let kind = match w.contains("is a constructor") {
                true => "uncalled_variant",
                false => "type_mismatch",
            };
            let kind = match w.starts_with("the call gives") {
                true => "bracket",
                false => kind,
            };
            format!("src/main.tsc:{l}: error ({kind}): {w}")
        };
        let want: Vec<String> = want.iter().map(line).collect();
        assert_eq!(t.reports, want, "{form}");
    };
    let i32_arm = "expected a string for the arm, found an i32";
    let i32_branch = "expected a string for the branch, found an i32";
    let char_arm = "expected a string for the arm, found a char";
    // one is wrong, whichever it is
    for (form, want) in [
        ("(match n\n0 => 5\n1 => \"a\"\n_ => \"b\")", (9, i32_arm)),
        ("(match n\n0 => \"a\"\n1 => 5\n_ => \"b\")", (10, i32_arm)),
        ("(match n\n0 => \"a\"\n1 => \"b\"\n_ => 5)", (11, i32_arm)),
        ("(match n\n0 => ditto\n1 => 5\n_ => \"b\")", (10, i32_arm)),
        ("(if c\n5\n\"a\")", (9, i32_branch)),
        ("(if c\n\"a\"\n5)", (10, i32_branch)),
        // what never ends is not the wrong one
        (
            "(match n\n0 => (panic \"\")\n1 => 5\n_ => \"b\")",
            (10, i32_arm),
        ),
        ("(if c\n(panic \"\")\n5)", (10, i32_branch)),
        // the type reaches what gives the form's value
        ("(if c\n\"a\"\n(if c\n\"b\"\n5))", (12, i32_branch)),
        (
            "(do ()\n(match n\n0 => (do (if c\n5\n\"a\"))\n_ => \"b\"))",
            (11, i32_branch),
        ),
        // the branches of a branch that are all wrong are one mistake
        ("(if c\n(if c 5\n6)\n\"a\")", (9, i32_branch)),
    ] {
        check(&format!("(define a : string =\n{form})"), &[want]);
        check(&format!("(define a = {{fn |-> string|\n{form}}})"), &[want]);
        check(&format!("(define a = (s\n{form}))"), &[want]);
        check(
            &format!("(define a = (two [string] \"\"\n{form}))"),
            &[want],
        );
        check(&format!("(define a = (list [string]\n{form}))"), &[want]);
    }
    // each wrong one has its own report
    for (form, want) in [
        (
            "(match n\n0 => 5\n1 => 'a'\n_ => \"b\")",
            vec![(9, i32_arm), (10, char_arm)],
        ),
        (
            "(match n\n0 => 5\n1 => \"b\"\n_ => 6)",
            vec![(9, i32_arm), (11, i32_arm)],
        ),
        (
            "(if c\n'a'\n5)",
            vec![
                (9, "expected a string for the branch, found a char"),
                (10, i32_branch),
            ],
        ),
        (
            "(if c\n(if c 'a'\n5)\n6)",
            vec![
                (9, "expected a string for the branch, found a char"),
                (10, i32_branch),
                (11, i32_branch),
            ],
        ),
    ] {
        check(&format!("(define a : string =\n{form})"), &want);
    }
    // all are wrong in one way, so the form is
    for form in [
        "(match n 0 => 5 1 => 6 _ => 7)",
        "(match n 0 => 5 1 => (panic \"\") _ => 7)",
        "(if c (if c 5 6) 7)",
        "(if c (match n _ => 5) 7)",
    ] {
        let found = "expected a string for the define's annotation, found an i32";
        check(&format!("(define a : string =\n{form})"), &[(8, found)]);
    }
    // no type is written, so any of them may be the wrong one
    let arms = "the arms are an i32 and a string";
    for form in [
        "(define a = (match n\n0 => 5\n1 => \"a\"\n_ => \"b\"))",
        "(define a = (two \"a\" (match n\n0 => 5\n1 => \"a\"\n_ => \"b\")))",
    ] {
        let t = typed(&format!("{items}{form}"));
        for line in [9, 10] {
            let want = format!("src/main.tsc:{line}: error (type_mismatch): {arms}");
            assert!(t.reports.contains(&want), "{form}\n{:?}", t.reports);
        }
    }
    for (form, want) in [
        // a number takes the type
        (
            "(define a : u8 = (match n\n0 => 5\n1 => 2.5\n_ => (if c 6 7_u8)))",
            vec![(9, "expected a u8 for the arm, found an f64")],
        ),
        // a condition is a bool, a when's body a Unit, a loop's what it says
        (
            "(define a = (if (match n\n0 => 5\n_ => true) 1 2))",
            vec![(8, "expected a bool for the arm, found an i32")],
        ),
        (
            "(define a = (when c (if c\n5\n())))",
            vec![(8, "expected a Unit for the branch, found an i32")],
        ),
        (
            "(define a = (loop |i : i32 = 0 -> string| (match i\n0 => 5\n1 => \"a\"\n_ => (recur 1))))",
            vec![(8, i32_arm)],
        ),
        (
            "(define a = {fn |-> W| (match n\n0 => W.Fist\n1 => (W.Sword)\n_ => (W.Fist))})",
            vec![(
                8,
                "W.Fist is a constructor, a [-> W], where a W is expected; write (W.Fist)",
            )],
        ),
        // the branch that is right is still in the wrong bracket
        (
            "(define a : string = (if c\n5\n{two \"a\" \"b\"}))",
            vec![
                (
                    9,
                    "the call gives a string, not a function; write it in ( )",
                ),
                (8, i32_branch),
            ],
        ),
    ] {
        check(form, &want);
    }
    // of a type with an error, the rest is compared, and then what fits it
    let t = typed(&format!(
        "{items}(define a : [Pair nope i32] = (match n\n0 => 5\n1 => (Pair 1 2)\n_ => (Pair \"a\" 2)))"
    ));
    assert_eq!(
        t.reports[1..],
        [
            "src/main.tsc:8: error (type_mismatch): expected a [Pair ? i32] for the arm, found an i32",
            "src/main.tsc:10: error (type_mismatch): the arms are a [Pair i32 i32] and a [Pair string i32]",
        ]
    );
}

#[test]
fn a_match_must_be_exhaustive() {
    // #exhaustive_match, #guards_not_exhaustive, #list_patterns,
    // #array_pattern_fit, #ditto_not_last, #ditto_same_bindings
    let t = typed(
        "(enum Weapon Bow |damage : f64| Fist)\n\
         (define w : Weapon = (Weapon.Fist))\n\
         (define numbers : [List i32] = (list 1 2 3))\n\
         (define t1 = (match 5 1 => \"one\" 2 => \"two\"))\n\
         (define t2 = (match true true => \"yes\" false => \"no\"))\n\
         (define t3 = (match w (Weapon.Bow damage = d) if (> d 10.0) => true (Weapon.Fist) => false))\n\
         (define t4 = (match numbers (list) => 0 (list _) => 1 (list _ _ ..) => 2))\n\
         (define t5 = (match (array [u8] 255 0 0) (array 255 _ _) => 1 (array _ ..) => 2))\n\
         (define t6 = (match (array 1 2 3) (array a b) => (+ a b)))\n\
         (define t7 = (match 2 1 => \"one\" _ => ditto))\n\
         (define t8 = (match w (Weapon.Bow damage = d) => ditto _ => \"other\"))\n\
         (define t9 = (match w (Weapon.Bow damage = d) if (> d 10.0) => ditto (Weapon.Bow damage = d) => (* d 2.0) _ => 0.0))",
    );
    assert_errors(
        &t,
        &[
            "4 match",
            "6 match",
            "9 type_mismatch",
            "10 match",
            "11 match",
        ],
    );
}

#[test]
fn a_wildcard_between_two_rests_needs_an_item() {
    // #exhaustive_match, #several_rest_patterns, #guards_not_exhaustive
    let t = typed(
        "(define l : [List i32] = (list 1))\n\
         (define a = (match l (list .. _ ..) => 1))\n\
         (define b = (match l (list) => 0 (list .. _ ..) => 1))\n\
         (define c = (match l (list .. _ ..) => 1 (list) => 0))\n\
         (define d = (match l (list) => 0 (list _) => 1 (list _ .. _ .. _) => 2))\n\
         (define e = (match l (list) => 0 (list _) => 1 (list _ .. _ ..) => 2))\n\
         (define f = (match l (list) => 0 (list .. _ .. _ ..) => 1))\n\
         (define g = (match l (list) => 0 (list .. 1 ..) => 1 (list .. _ ..) => 2))\n\
         (define h = (match l (list) => 0 (list .. 1 ..) => 1))\n\
         (define i = (match l (list) => 0 (list .. _ ..) if (> 2 1) => 1))\n\
         (define j = (match (Option.Some l) (Option.None) => 0 (Option.Some (list .. _ ..)) => 1))\n\
         (define k = (match (Option.Some l) (Option.None) => 0 (Option.Some (list .. _ ..)) => 1 (Option.Some (list)) => 2))",
    );
    assert_errors(
        &t,
        &[
            "2 match", "5 match", "7 match", "9 match", "10 match", "11 match",
        ],
    );
}

#[test]
fn a_wildcard_between_two_rests_of_an_array() {
    // #array_pattern_fit: the items between two .. count, and an array
    // pattern that fits covers its length. c and e do not fit, which is
    // their only error.
    let t = typed(
        "(define a = (match (array 1 2 3) (array .. _ ..) => 1))\n\
         (define b = (match (array 1 2 3) (array _ .. _ .. _) => 1))\n\
         (define c = (match (array 1 2) (array _ .. _ .. _) => 1))\n\
         (define d = {fn [forall (N : usize) with [Lt 0 N]] |xs : [Array i32 N] -> i32| (match xs (array .. _ ..) => 1)})\n\
         (define e = {fn [forall (N : usize)] |xs : [Array i32 N] -> i32| (match xs (array .. _ ..) => 1)})\n\
         (define f = (match (array true false) (array true .. _ ..) => 1 (array false ..) => 2))",
    );
    assert_errors(&t, &["3 type_mismatch", "5 type_mismatch"]);
}

#[test]
fn a_match_on_long_lists_must_be_exhaustive() {
    // #exhaustive_match: in a list of 3 the second item is also the second
    // from the end, and in a longer one it is not. No arm of a has b.
    let t = typed(
        "(define b : [List bool] = (list true false true true))\n\
         (define a = (match b (list) => 0 (list _) => 1 (list _ _) => 2 (list _ true ..) => 3 (list .. false _) => 4))\n\
         (define c = (match b (list) => 0 (list _) => 1 (list _ true ..) => 2 (list .. false _) => 3 (list _ false ..) => 4))\n\
         (define d = (match b (list) => 0 (list _) => 1 (list _ true ..) => 2 (list .. _ _) => 3))",
    );
    assert_errors(&t, &["2 match"]);
}

#[test]
fn a_match_with_a_catch_all_is_checked_at_once() {
    // #exhaustive_match: the last arm matches every list, so the check need
    // not split the others, whose combinations take more than a minute.
    let mut arms = String::new();
    for k in 0..6 {
        let skip = "_ ".repeat(k);
        let skip_end = " _".repeat(k);
        arms += &format!("(list {skip}(list true ..) ..) => 1 ");
        arms += &format!("(list .. (list .. true){skip_end}) => 2 ");
    }
    let t = typed(&format!(
        "(define l : [List [List bool]] = (list (list true)))\n\
         (define a = (match l {arms}_ => 0))"
    ));
    assert_errors(&t, &[]);
}

#[test]
fn a_match_on_a_recursive_type_is_checked() {
    // #exhaustive_match: only the parts a pattern looks into are taken
    // apart, so the check ends. Void has no value, so f's match leaves none
    // out.
    let t = typed(
        "(enum Chain Link |next : [Box Chain]| End)\n\
         (define c : Chain = (Chain.End))\n\
         (define t1 = (match c (Chain.Link next = x) => 1 (Chain.End) => 2))\n\
         (define t2 = (match (Pair c c) (Pair (Chain.End) (Chain.End)) => 1 _ => 2))\n\
         (define t3 = (match c (Chain.Link next = (box (Chain.End))) => 1 (Chain.End) => 2))\n\
         (define t4 = (match (Pair c c) (Pair (Chain.End) _) => 1 (Pair _ (Chain.End)) => 2))\n\
         (enum Void)\n\
         (define f = {fn |v : [Box Void] n : i32 -> i32| (match (Pair v n) (Pair _ 1) => 1)})",
    );
    assert_errors(&t, &["5 match", "6 match"]);
}

#[test]
fn a_value_that_cannot_exist_needs_no_arm() {
    // #exhaustive_match: a variant with a field that has no finite value
    // (#uninhabited) needs no arm, and may have one. An empty array and a
    // function are values, and a T is taken to have some.
    let t = typed(
        "(enum Void)\n\
         (enum [Tree T] Leaf Node |left : [Box [Tree T]] value : T right : [Box [Tree T]]|)\n\
         (struct Spiral |next : [Box Spiral]|)\n\
         (enum Loop More |next : [Box Loop]|)\n\
         (define a = {fn |o : [Option Never] -> i32| (match o (Option.None) => 1)})\n\
         (define b = {fn |o : [Option Void] -> i32| (match o (Option.None) => 1)})\n\
         (define c = {fn |l : [List Never] -> i32| (match l (list) => 1)})\n\
         (define d = {fn |t : [Tree Never] -> i32| (match t (Tree.Leaf) => 1)})\n\
         (define e = {fn |o : [Option [Option Never]] -> i32| (match o (Option.None) => 1 (Option.Some (Option.None)) => 2)})\n\
         (define g = {fn |o : [Option [Box Never]] -> i32| (match o (Option.None) => 1)})\n\
         (define h = {fn |o : [Option Spiral] -> i32| (match o (Option.None) => 1)})\n\
         (define i = {fn |o : [Option Loop] -> i32| (match o (Option.None) => 1)})\n\
         (define j = {fn |o : [Option [Array Never 2]] -> i32| (match o (Option.None) => 1)})\n\
         (define k = {fn |o : [Option [Array Never 0]] -> i32| (match o (Option.None) => 1)})\n\
         (define l = {fn |r : [Result i32 Never] -> i32| (match r (Result.Ok value = x) => x (Result.Error error = _) => 2)})\n\
         (define m = {fn |r : [Result i32 [Pair i32 Never]] -> i32| (match r (Result.Ok value = x) => x)})\n\
         (define n = {fn |r : [Result i32 [-> Never]] -> i32| (match r (Result.Ok value = x) => x)})\n\
         (define o = {fn [forall T] |r : [Result i32 T] -> i32| (match r (Result.Ok value = x) => x)})\n\
         (define p = {fn |v : Void -> i32| (match v)})\n\
         (define q = {fn |r : [Result i32 [List Never]] -> i32| (match r (Result.Ok value = x) => x (Result.Error error = (list)) => 0)})",
    );
    assert_errors(&t, &["14 match", "17 match", "18 match"]);
}

#[test]
fn only_the_empty_list_of_never_exists() {
    // #exhaustive_match, #uninhabited: so an arm that needs an item leaves
    // it out. A Map and an array of a generic length may be empty too.
    let t = typed(
        "(define a = {fn |l : [List Never] -> i32| (match l (list _ ..) => 1)})\n\
         (define b = {fn |o : [Option [Map Never Never]] -> i32| (match o (Option.None) => 1)})\n\
         (define c = {fn |l : [List [Option Never]] -> i32| (match l (list) => 0 (list (Option.None) ..) => 1)})\n\
         (define d = {fn |r : [Result Never Never] -> i32| (match r)})\n\
         (define e = {fn [forall (N : usize)] |o : [Option [Array Never N]] -> i32| (match o (Option.None) => 1)})\n\
         (define f = {fn |p : [Pair [Option Never] bool] -> i32| (match p (Pair (Option.None) true) => 1 (Pair _ false) => 2)})\n\
         (define g = {fn |x : Never -> i32| (match x _ if true => 1)})\n\
         (define h = {fn |a : [Array [Option Never] 2] -> i32| (match a (array (Option.None) (Option.None)) => 1)})",
    );
    assert_errors(&t, &["1 match", "2 match", "5 match"]);
}

#[test]
fn a_match_with_no_arms() {
    // #exhaustive_match: enough where the matched type has no value.
    // #arm_types: its type is Never, which alone fits a Never output
    let t = typed(
        "(define f = {fn |x : Never -> i32| (match x)})\n\
         (define g = {fn |x : [Pair i32 Never] -> i32| (match x)})\n\
         (define h = {fn |x : i32 -> i32| (match x)})\n\
         (enum Void)\n\
         (define v = {fn |x : Void -> i32| (match x)})\n\
         (define a = {fn |x : Never -> Never| (match x)})\n\
         (define b = {fn |x : Void -> Never| (match x)})\n\
         (define c = {fn |x : Void -> string| (do (let y = (match x)) y)})\n\
         (define d = {fn |x : Void -> [List i32]| (list (match x))})",
    );
    // as with any Never, the last one settles no T (#settled_by_arguments)
    assert_errors(&t, &["3 match", "9 type"]);
}

#[test]
fn what_has_a_value_is_found_at_once() {
    // #uninhabited: each type is looked at once, though its fields reach it
    // in 2^40 ways
    let chain = |last: &str| {
        let mut text = String::from(
            "(define f = {fn |x : [Pair S0 i32] -> i32| (match x (Pair _ 1) => 1)})\n",
        );
        for i in 0..40 {
            let next = i + 1;
            text += &format!("(struct S{i} |a : [Box S{next}] b : [Box S{next}]|)\n");
        }
        typed(&format!("{text}(struct S40 |a : {last}|)"))
    };
    assert_errors(&chain("i32"), &["1 match"]);
    assert_errors(&chain("Never"), &[]);
}

#[test]
fn a_bracket_report_has_the_right_article() {
    // #braces_for_functions
    for (form, says) in [
        ("{+ 1 2}", "the call gives an i32"),
        ("{+ 1.0 2.0}", "the call gives an f64"),
        ("{do 1_i8}", "the do gives an i8"),
        ("{do 1_u8}", "the do gives a u8"),
        (
            "{if true (Option.None [i32]) (Option.Some 1)}",
            "the if gives an [Option i32]",
        ),
    ] {
        let t = typed(&format!("(define a = {form})"));
        let want =
            format!("src/main.tsc:1: error (bracket): {says}, not a function; write it in ( )");
        assert_eq!(t.reports, [want], "{form}");
    }
}

#[test]
fn a_bare_variant_with_no_fields_is_uncalled() {
    // #uncalled_variant, #fieldless_variant_pattern
    let t = typed(
        "(enum Weapon Bow |damage : f64| Fist)\n\
         (define bare_hands : Weapon = (Weapon.Fist))\n\
         (define fist : Weapon = Weapon.Fist)\n\
         (define a = (list bare_hands Weapon.Fist))\n\
         (define b = (if true bare_hands Weapon.Fist))\n\
         (define c = (match bare_hands Weapon.Fist => 1 _ => 2))\n\
         (define d = (do (let f = Weapon.Fist) (let x : Weapon = f) x))\n\
         (define e = Weapon.Fist)",
    );
    assert_errors(
        &t,
        &[
            "3 uncalled_variant",
            "4 uncalled_variant",
            "5 uncalled_variant",
            "6 uncalled_variant",
            "7 uncalled_variant",
        ],
    );
    assert_eq!(t.ty("e"), "[-> Weapon]");
}

#[test]
fn a_bare_variant_in_a_list_whose_item_type_is_given() {
    // #uncalled_variant: the item type is from an item only if none is given
    let t = typed(
        "(enum W Fist Sword)
(define a = (list [W] W.Fist))
(define b = (list [W] (W.Sword) W.Fist))
(define c = (array [W] W.Fist))
(define d = (list (W.Sword) W.Fist))
(define e = (array (W.Sword) (W.Fist) W.Fist))",
    );
    let given = "W.Fist is a constructor, a [-> W], where a W is expected; write (W.Fist)";
    let settled = "W.Fist is a constructor; T is W from (W.Sword); write (W.Fist)";
    let says = [given, given, given, settled, settled];
    let line = |(i, says)| format!("src/main.tsc:{}: error (uncalled_variant): {says}", i + 2);
    let want: Vec<String> = says.iter().enumerate().map(line).collect();
    assert_eq!(t.reports, want);
}

#[test]
fn defines_that_need_each_others_types() {
    // #annotation_optional, #annotation_cycles
    let t = typed(
        "(define E = 2.718)\n\
         (define LIMIT = (+ 2 5))\n\
         (define primes = (list 2 3 5))\n\
         (define C = (twice 2))\n\
         (define twice = {fn |n : i32 -> i32| (* n 2)})\n\
         (define A = B)\n\
         (define B = A)",
    );
    assert!(
        t.errors.iter().any(|e| e.ends_with(" cycle")),
        "{:?}",
        t.reports
    );
    assert_eq!(t.ty("E"), "f64");
    assert_eq!(t.ty("LIMIT"), "i32");
    assert_eq!(t.ty("primes"), "[List i32]");
    assert_eq!(t.ty("C"), "i32");
}

#[test]
fn fns_check_their_bodies_and_recur() {
    // #fn_body, #recur_target, #recur_arguments, #loop_defaults,
    // #when_body_unit, #for_is_loop
    let t = typed(
        "(define a = {fn |x : u32 -> string| x})\n\
         (define b = (loop |n : u32 = 1 -> u32| (if (< n 9_u32) (recur n = (* n 2_u32)) n)))\n\
         (define c = (loop |i : u32 = 0 @ limit : u32 = 3 -> u32| (if (< i limit) (recur (+ i 1_u32) 4) i)))\n\
         (define d = (loop |n : u32 -> u32| n))\n\
         (define e = (loop |i : u32 = 0 -> u32| (if (< i 3_u32) (recur j = 1) i)))\n\
         (define f = (recur n = 1))\n\
         (define g = {fn |x : u32 -> Unit| (when (> x 3_u32) 7)})\n\
         (define h = {fn |-> Unit| (for |i : u32 = 0| (< i 3_u32) (recur i = (+ i 1_u32)) (print \"x\"))})",
    );
    assert_errors(
        &t,
        &[
            "1 type_mismatch",
            "3 arity",
            "4 arity",
            "5 arity",
            "6 arity",
            "7 type_mismatch",
        ],
    );
    assert_eq!(t.ty("b"), "u32");
}

#[test]
fn fancy_strings_are_functions_of_strings() {
    // #fancy_string_value, #repeated_fancy_parameter,
    // #fancy_parameters_are_strings, #fancy_string_without_parameters
    let t = typed(
        "(define a = `name: ${name}, number: ${num}`)\n\
         (define b = `${a} and ${a} again`)\n\
         (define c = (`count: ${n}` 5))\n\
         (define d = `hello`)\n\
         (define e = (`hi ${x}` \"there\"))",
    );
    assert_errors(&t, &["3 type_mismatch"]);
    assert_eq!(t.ty("a"), "[string string -> string]");
    assert_eq!(t.ty("b"), "[string -> string]");
    assert_eq!(t.ty("d"), "[-> string]");
    assert_eq!(t.ty("e"), "string");
}

#[test]
fn arrays_keep_their_length_in_their_type() {
    // #array_length_in_type, #array_index_bound, #head_and_rest, #append,
    // #take_drop_lengths, #fill, #value_of, #nested_expressions_flatten
    let t = typed(
        "(define rgb = (array [u8] 255 128 0))\n\
         (define none = (array [u8]))\n\
         (define four : [Array u8 4] = rgb)\n\
         (define a = rgb.2)\n\
         (define b = rgb.3)\n\
         (define c = (head (array 1 2 3)))\n\
         (define d = (head (array [u8])))\n\
         (define e = (append (array 1 2) (array 3)))\n\
         (define five = (array 1 2 3 4 5))\n\
         (define f = (take [2] [3] five))\n\
         (define g = (take [2] [2] five))\n\
         (define h = (fill [4] 0))\n\
         (define i = (fill 0))\n\
         (define j = (value_of [(+ 2 3)]))\n\
         (define k = {fn [forall T (N : usize)] |xs : [Array T N] -> T| (head xs)})\n\
         (define l = {fn [forall T (N : usize) with [Lt 0 N]] |xs : [Array T N] -> [Array T (- N 1)]| (rest xs)})\n\
         (define m = {fn [forall T (N : usize)] |xs : [Array T N] x : [Array T 1] -> [Array T N]| (rest (append xs x))})\n\
         (define n = {fn [forall T (N : usize) (M : usize) with [Lt 0 N]] |xs : [Array T N] ys : [Array T M] -> T| (head (rest (append xs ys)))})",
    );
    assert_errors(
        &t,
        &[
            "3 type_mismatch",
            "5 impl",
            "7 impl",
            "11 type_mismatch",
            "13 type",
            "15 impl",
            "18 type",
        ],
    );
    assert_eq!(t.ty("rgb"), "[Array u8 3]");
    assert_eq!(t.ty("none"), "[Array u8 0]");
    assert_eq!(t.ty("e"), "[Array i32 3]");
    assert_eq!(t.ty("f"), "[Array i32 2]");
    assert_eq!(t.ty("h"), "[Array i32 4]");
    assert_eq!(t.ty("j"), "usize");
}

#[test]
fn a_let_bound_generic_fn_is_instantiated_where_it_is_used() {
    // #no_reused_type_parameters, #monomorphization
    let t = typed(
        "(define f = {fn [forall T] |x : T -> T| (do
            (let keep_x = {fn [forall U] |y : U -> T| x})
            (keep_x [i32] 1)
            (keep_x [string] \"s\"))})
         (define r = (f [u8] 3))
         (define g = {fn [forall T] |x : T -> T| (do
            (let keep_x = {fn [forall T] |y : T -> T| y})
            (keep_x [i32] 1)
            x)})",
    );
    assert_errors(&t, &["7 type"]);
    assert_eq!(t.ty("r"), "u8");
    let t = typed(
        "(define f = {fn [forall T] |x : T -> T| (do
            (let keep_x = {fn [forall U] |y : U -> T| x})
            (keep_x [i32] 1)
            (keep_x [string] \"s\"))})
         (define r = (f [u8] 3))",
    );
    let p = t.c.program.as_ref().unwrap();
    let inst = p
        .instances
        .iter()
        .find(|i| i.def.path == "main::f")
        .unwrap();
    let check::ir::ExprKind::Do(items) = &inst.def.body.kind else {
        panic!()
    };
    let check::ir::ExprKind::Let { value, .. } = &items[0].kind else {
        panic!()
    };
    let check::ir::ExprKind::GenericClosure { instances, .. } = &value.kind else {
        panic!()
    };
    assert_eq!(instances.len(), 2);
}

#[test]
fn a_generic_fn_literal_called_directly_gets_copies() {
    // #type_parameters_per_call, #fn_name_per_call, #monomorphization: one for
    // the call, and one for the other types it calls itself at
    use check::ir::{Callee, ExprKind as E};
    let t = typed(
        "(define main = {fn |-> Unit|
            ({fn go [forall A B] |a : A b : B n : u32 -> Unit|
                (if (== n 0_u32) () (go b a (- n 1_u32)))} 1_u8 \"x\" 1_u32)})",
    );
    assert_errors(&t, &[]);
    let p = t.c.program.as_ref().unwrap();
    let inst = p
        .instances
        .iter()
        .find(|i| i.def.path == "main::main")
        .unwrap();
    let E::Call(c) = &inst.def.body.kind else {
        panic!()
    };
    let Callee::Value(v) = &c.callee else {
        panic!()
    };
    let E::Instantiate { value, index, .. } = &v.kind else {
        panic!()
    };
    let E::GenericClosure { instances, .. } = &value.kind else {
        panic!()
    };
    assert_eq!((*index, instances.len()), (0, 2));
}

#[test]
fn a_default_has_one_copy_for_each_set_of_type_arguments() {
    // #field_defaults, #monomorphization: three calls fill it in, two of them
    // at one type
    let t = typed(
        "(struct [S T] |x : T y : T = x|)
         (define main = {fn |-> Unit| (do (S x = 1_u8) (S x = 2_u8) (S x = \"a\") ())})",
    );
    assert_errors(&t, &[]);
    let p = t.c.program.as_ref().unwrap();
    let copies = p.instances.iter().filter(|i| i.def.path == "main::S::y::=");
    assert_eq!(copies.count(), 2);
}

#[test]
fn a_generic_fns_own_name_makes_no_copy_of_its_own() {
    // #fn_name_per_call, #monomorphization: a call by the fn's own name and
    // one by its define's or its method's run the same copy. Each program
    // swaps two types, so it needs two
    for text in [
        "(define swap = {fn go [forall X Y] |x : X y : Y -> Unit| (do (go y x) (swap y x))})
         (define main = {fn |-> Unit| (swap 1_u8 \"x\")})",
        // an impl whose parameters are not in the order of the trait's
        "(trait [Sw A B] swap : [[forall X Y] A B X Y -> Unit])
         (impl [forall K T] [Sw [List T] [Option K]] swap =
             {fn go [forall X Y] |s : [List T] o : [Option K] x : X y : Y -> Unit| (do
                 (go s o y x)
                 (swap s o y x))})
         (define main = {fn |-> Unit| (swap (list 1_u8) (Option.Some 'c') 2 \"x\")})",
        // a trait's own body
        "(trait [Sw A B] swap = {fn go [forall X Y] |s : A o : B x : X y : Y -> Unit| (do
             (go s o y x)
             (swap s o y x))})
         (impl [Sw u8 char])
         (define main = {fn |-> Unit| (swap 1_u8 'c' 2 \"x\")})",
    ] {
        let t = typed(text);
        assert_errors(&t, &[]);
        let p = t.c.program.as_ref().unwrap();
        let copies = p.instances.iter().filter(|i| i.def.path == "main::swap");
        assert_eq!(copies.count(), 2, "{text}");
    }
}

#[test]
fn a_let_bound_generic_fn_settles_outputs_by_its_bounds() {
    // #unsettled_type_parameter, #bounds_settle_outputs: as a define's fn
    // does, and the message keeps the type arguments given
    let t = typed(
        "(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})
(define f = {fn |-> string| (do
    (let id = {fn [forall T U with [Open T U]] |x : T -> U| (open x)})
    (let a = id [i32])
    (let b = id [u8])
    (let c : string = (b 1))
    (let pair = {fn [forall A B] |x : A y : B -> B| y})
    (let d = pair [u8])
    (let e = id [u8] [i32])
    (id [u8] 5))})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:5: error (impl): i32 has no Open impl",
            "src/main.tsc:9: error (type): nothing settles B; write pair [u8] [B]",
            "src/main.tsc:10: error (type_mismatch): Out is i32 as given, but the impl [Open u8 string] gives string"
        ]
    );
}

#[test]
fn a_call_of_a_let_bound_generic_fn_is_checked_like_a_defines() {
    // #omitted_type_arguments, #type_argument_conflicts,
    // #names_known_at_call: the same messages, with the parameter's name
    let t = typed(
        "(define f = {fn |-> Unit| (do
    (let two = {fn [forall A B] |x : A y : B -> B| y})
    (two [u8] [u8] [u8] 1 2)
    (two [u8] \"a\" 1)
    (two [u8] [u8] 1)
    (two [u8] z = 1 x = 1)
    ())})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:3: error (type): two takes two type arguments",
            "src/main.tsc:4: error (type_mismatch): expected a u8 for x, found a string",
            "src/main.tsc:5: error (arity): y has no default",
            "src/main.tsc:6: error (arity): two has no parameter z",
        ]
    );
}

#[test]
fn errors_in_a_direct_call_of_a_generic_fn_literal() {
    // #names_known_at_call: it binds by position and leaves nothing out, as
    // one that is not generic. #unsettled_type_parameter, #dot_left_side: no
    // type argument can follow it. #bounds_proved_at_call
    let t = typed(
        "(trait [Id A] id_of : [A -> u32])
         (define f = {fn |-> Unit| (do
            ({fn [forall T] |x : T n : u8 = 3 -> T| x} 1_u8)
            ({fn [forall T] |x : T -> T| x} x = 1_u8)
            ({fn [forall T] |-> Unit| ()})
            ({fn [forall T U] |x : U -> Unit| ()} 1_u8)
            ({fn [forall T with [Id T]] |x : T -> Unit| ()} \"s\"))})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:3: error (arity): the function takes two arguments",
            "src/main.tsc:4: error (arity): the function's names are not known here, so it binds by position",
            "src/main.tsc:5: error (type): nothing settles T; type arguments follow a name, so bind the fn first",
            "src/main.tsc:6: error (type): nothing settles T; type arguments follow a name, so bind the fn first",
            "src/main.tsc:7: error (impl): string has no Id impl",
        ]
    );
}

#[test]
fn a_generic_fn_used_as_a_value_needs_its_type_arguments() {
    // #unsettled_type_parameter, #dot_left_side: one report for each name or
    // literal, and none for the do, if or match around it
    let t = typed(
        "(define id = {fn [forall U] |x : U -> U| x})
(struct S |f : [[forall T] T -> T]|)
(define h = {fn |g : [[forall T] T -> T] -> u8| (g 1_u8)})
(define f = {fn |b : bool -> Unit| (do
    (h {fn [forall T] |x : T -> T| x})
    (list {fn [forall T] |x : T -> T| x})
    (S f = {fn [forall T] |x : T -> T| x})
    (let a = {do {fn [forall T] |x : T -> T| x}})
    (let c = {if b id {fn [forall T] |x : T -> T| x}})
    (let d = {match b true => id _ => id [u8]})
    ({do {fn [forall T] |x : T -> T| x}} 1_u8)
    ({if b id id} 1_u8)
    id
    +
    {fn [forall T] |x : T -> T| x}
    ())})
(define r = {fn |-> [[forall T] T -> T]| id})
(define s = {fn |-> [[forall T] T -> T]| {fn [forall T] |x : T -> T| x}})
(define t = {do id})
(define u = {fn |b : bool -> Unit| (do
    (when b id)
    (if id () ())
    (match {fn [forall T] |x : T -> T| x} _ => ())
    (5 id))})",
    );
    let name = |n: u32| format!("src/main.tsc:{n}: error (type): nothing settles U; write id [U]");
    let bind = |n: u32| {
        format!(
            "src/main.tsc:{n}: error (type): nothing settles T; \
             type arguments follow a name, so bind the fn first"
        )
    };
    assert_eq!(
        t.reports,
        [
            bind(5),
            bind(6),
            bind(7),
            bind(8),
            name(9),
            bind(9),
            name(10),
            bind(11),
            name(12),
            name(12),
            name(13),
            "src/main.tsc:14: error (type): nothing settles T; write + [T]".into(),
            bind(15),
            name(17),
            bind(18),
            name(19),
            name(21),
            name(22),
            bind(23),
            "src/main.tsc:24: error (type_mismatch): 5 is an i32, not a function".into(),
            name(24),
        ]
    );
}

#[test]
fn a_generic_fn_used_as_a_value_settles_by_its_bounds() {
    // #unsettled_type_parameter, #bounds_settle_outputs: where a bound fails, a
    // literal, a let-bound fn and a define's have the same error, at the use.
    // #dot_left_side: only what a literal is told to do about a parameter left
    // open differs
    let literal = |params: &str, open: &str| {
        let items = "(trait [Open T Out] given T open : [T -> Out])
(trait [No A]) (trait [Leng T (N : usize)] given T) (impl [Leng u8 3]) (impl [Leng bool 9])
(struct [W T] |v : T|)
(impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})";
        let fun = format!("{{fn [forall {params}] |x : u8 -> Unit| ()}}");
        let direct = typed(&format!(
            "{items}\n(define z = {{fn |x : u8 -> u8| x}})
(define f = {{fn |-> [u8 -> Unit]| {fun}}})"
        ));
        let named = typed(&format!(
            "{items}\n(define z = {fun})\n(define f = {{fn |-> [u8 -> Unit]| z}})"
        ));
        let bound = typed(&format!(
            "{items}\n(define f = {{fn |-> [u8 -> Unit]| {{do (let z = {fun})\nz}}}})"
        ));
        let report = |r: &str| match r {
            "" => Vec::new(),
            r => vec![format!("src/main.tsc:6: error {r}")],
        };
        assert_eq!(named.reports, report(open), "{params}");
        assert_eq!(bound.reports, report(open), "{params}");
        let bind = "type arguments follow a name, so bind the fn first";
        let open = match open.split_once("write z") {
            Some((start, _)) => format!("{start}{bind}"),
            None => open.to_string(),
        };
        assert_eq!(direct.reports, report(&open), "{params}");
    };
    literal("U with [Open u8 U]", "");
    literal("U with [Open bool U]", "(impl): bool has no Open impl");
    literal("U with [Open u8 U] [No U]", "(impl): string has no No impl");
    literal(
        "U with [Open u8 [W U]]",
        "(type_mismatch): Out is [W U] in the bound [Open u8 [W U]], \
         but the impl [Open u8 string] gives string",
    );
    // a value parameter, and a bound on what another settles
    literal("(N : usize) with [Leng u8 N] [Lt N 5]", "");
    literal(
        "(N : usize) with [Leng bool N] [Lt N 5]",
        "(impl): [Lt 9 5] does not hold",
    );
    // only what the bounds leave open is named. An Lt settles nothing
    literal(
        "T U with [Open u8 U]",
        "(type): nothing settles T; write z [T]",
    );
    literal(
        "U T with [Open u8 U]",
        "(type): nothing settles T; write z [string] [T]",
    );
    literal(
        "(N : usize) with [Lt N 1]",
        "(type): nothing settles N; write z [N]",
    );
}

#[test]
fn a_let_bound_generic_fn_with_a_wrong_bound_has_one_report() {
    // #unsettled_type_parameter: what the bound was meant to settle is not
    // known, so no use of the fn asks for it
    for params in ["U", "T U", "U T"] {
        let t = typed(&format!(
            "(define f = {{fn |-> Unit| (do
    (let c = {{fn go [forall {params} with [Opn u8 U]] |x : u8 -> U| (do (let h = go) (h x))}})
    (let d = c)
    (list c c)
    ())}})"
        ));
        let want = ["src/main.tsc:2: error (name): Opn is not bound"];
        assert_eq!(t.reports, want, "{params}");
    }
}

#[test]
fn a_generic_fns_own_name_settles_by_its_bounds() {
    // #fn_name_per_call, #bounds_prove_in_body: as a value, the name takes what
    // the bounds of its own list settle
    let reports = |params: &str| {
        let go = format!(
            "{{fn go [forall {params}] |x : u8 -> U| (do
    (let h = go)
    (h x))}}"
        );
        let traits = "(trait [Open T Out] given T open : [T -> Out]) \
            (impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})";
        [
            format!("{traits} (define f = {go})"),
            format!("{traits} (define f = {{fn |-> Unit| (do (let c = {go}) ())}})"),
            // called where it is written
            format!("{traits} (define f = {{fn |-> string| ({go} 1)}})"),
        ]
        .map(|text| typed(&text).reports)
    };
    let none: [Vec<String>; 3] = Default::default();
    assert_eq!(reports("U with [Open u8 U]"), none);
    let open = "src/main.tsc:2: error (type): nothing settles T; write go [T]".to_string();
    // nor does the call settle it, where there is one
    let call = "src/main.tsc:1: error (type): nothing settles T; \
        type arguments follow a name, so bind the fn first";
    let want = [
        vec![open.clone()],
        vec![open.clone()],
        vec![open, call.to_string()],
    ];
    assert_eq!(reports("T U with [Open u8 U]"), want);
}

#[test]
fn a_let_bound_generic_fn_in_a_generic_fn_settles_by_the_outer_bounds() {
    // #bounds_prove_in_body, #bounds_proved_at_call: used as a value, its
    // bounds are proved from those of the fn around it
    let t = typed(
        "(trait [Open T Out] given T open : [T -> Out])
(trait [Leng T (N : usize)] given T)
(define a = {fn [forall T] |x : T -> Unit| (do
    (let c = {fn [forall U with [Open T U]] |y : T -> U| (open y)})
    (let d = c)
    ())})
(define b = {fn [forall T V with [Open T V]] |x : T -> [List V]| (do
    (let c = {fn [forall U with [Open T U]] |y : T -> [List U]| (list [U])})
    (let d = c)
    (d x))})
(define e = {fn [forall T (M : usize) with [Leng T M] [Lt M 5]] |x : T -> usize| (do
    (let c = {fn [forall (N : usize) with [Leng T N] [Lt N 6]] |y : T -> usize| (value_of [N])})
    (let d = {fn [forall (N : usize) with [Leng T N] [Lt N 4]] |y : T -> usize| (value_of [N])})
    (let g = c)
    (let h = d)
    (g x))})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:5: error (impl): no [Open T _] bound",
            "src/main.tsc:15: error (impl): [Lt M 4] is not proved",
        ]
    );
}

#[test]
fn a_default_needs_its_type_arguments_too() {
    // #unsettled_type_parameter in #field_defaults, #default_parameters,
    // #loop_defaults and #recur_arguments
    let t = typed(
        "(define id = {fn [forall U] |x : U -> U| x})
(struct S |f : [[forall T] T -> T] = id|)
(enum E A |f : [[forall T] T -> T] = {fn [forall T] |x : T -> T| x}| B)
(define p = {fn |g : [[forall T] T -> T] = {fn [forall T] |x : T -> T| x} -> u8| (g 1_u8)})
(define l = {fn |-> Unit|
    (loop |g : [[forall T] T -> T] = {fn [forall T] |x : T -> T| x} -> Unit| ())})
(define q = {fn |g : [[forall T] T -> T] -> Unit| (recur {fn [forall T] |x : T -> T| x})})
(define u = {fn |g : [[forall T] T -> T] -> Unit| (recur g)})",
    );
    let bind = "nothing settles T; type arguments follow a name, so bind the fn first";
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (type): nothing settles U; write id [U]".to_string(),
            format!("src/main.tsc:3: error (type): {bind}"),
            format!("src/main.tsc:4: error (type): {bind}"),
            format!("src/main.tsc:6: error (type): {bind}"),
            format!("src/main.tsc:7: error (type): {bind}"),
            "src/main.tsc:8: error (type): nothing settles T; g takes no type arguments, so it can only be called".to_string(),
        ]
    );
}

#[test]
fn a_call_gives_no_generic_fn_as_a_value() {
    // #unsettled_type_parameter: called right away, its arguments settle T. A
    // let of the call would be the same error again, so the advice is another
    let t = typed(
        "(define make = {fn |-> [[forall T] T -> T]| (panic \"x\")})
(define f = {fn |-> u8| (do
    (let a = {make})
    ({make} 1_u8))})",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:3: error (type): nothing settles T; \
             give type arguments where the function is named"]
    );
}

#[test]
fn what_has_a_generic_type_takes_no_type_arguments() {
    // #open_generic_function_values: a parameter, a field or a define with a
    // generic type is no value, and no type argument can follow its name. So it
    // is told what works: a call, as in {fn |x : u8 -> u8| (g x)}
    let reports = |ty: &str, used: &str| {
        let t = typed(&format!(
            "(struct S |f : {ty}|)
(define gl : {ty} = (panic \"x\"))
(define h = {{fn |g : {ty} s : S mk : [-> {ty}] -> Unit| (do {used} ())}})"
        ));
        let strip = |r: &String| {
            let r = r.strip_prefix("src/main.tsc:3: error (type): ");
            r.unwrap_or_else(|| panic!("{}", t.reports.join("\n")))
                .to_string()
        };
        t.reports.iter().map(strip).collect::<Vec<_>>()
    };
    let none: [&str; 0] = [];
    let id = "[[forall T] T -> T]";
    // used as a value, by any of its names
    for name in ["g", "s.f", "gl"] {
        let only = format!("{name} takes no type arguments");
        assert_eq!(
            reports(id, &format!("(let a = {name})")),
            [format!(
                "nothing settles T; {only}, so it can only be called"
            )]
        );
        // type arguments have one report, with the whole name
        for used in [
            format!("(let a = {name} [u8])"),
            format!("({name} [u8] 1)"),
            format!("({name} [u8] 1_u16)"),
        ] {
            assert_eq!(reports(id, &used), [only.as_str()], "{used}");
        }
        // so does a call that leaves one open
        assert_eq!(
            reports(id, &format!("({name} (panic))")),
            [format!(
                "nothing settles T; {only}, so only its arguments can settle T"
            )]
        );
        // what it is told to do
        for used in [
            format!("(let a = {{fn |x : u8 -> u8| ({name} x)}})"),
            format!("({name} 1)"),
        ] {
            assert_eq!(reports(id, &used), none, "{used}");
        }
    }
    // what a call gives has no name
    assert_eq!(
        reports(id, "({mk} (panic))"),
        ["nothing settles T; the function takes no type arguments, \
          so only its arguments can settle T"]
    );
    assert_eq!(reports(id, "({mk} 1)"), none);
    // what the bounds settle is not named, nor what a bound that fails leaves
    let only = "g takes no type arguments, so it can only be called";
    for bound in ["[Get string U]", "[Get bool U]"] {
        let ty = format!("[[forall U with {bound}] u8 -> [Option U]]");
        assert_eq!(reports(&ty, "(let a = g)"), [only]);
        assert_eq!(
            reports(&ty, "(let a = {mk})"),
            ["give type arguments where the function is named"]
        );
    }
    let ty = "[[forall T U with [Get T U]] u8 -> [Option U]]";
    assert_eq!(
        reports(ty, "(let a = g)"),
        [format!("nothing settles T; {only}")]
    );
    // no argument settles what no parameter's type names
    let ty = "[[forall T U] T -> [Pair T U]]";
    let start = "takes no type arguments, and no argument can settle U";
    assert_eq!(
        reports(ty, "(g 1)"),
        [format!("nothing settles U; g {start}")]
    );
    assert_eq!(
        reports(ty, "({mk} (panic))"),
        [format!("nothing settles T or U; the function {start}")]
    );
    // a field that is not there is the only error, with type arguments or not
    assert_eq!(
        reports(id, "(let a = s.nope [u8])"),
        ["S has no field nope"]
    );
    assert_eq!(reports(id, "(s.nope [u8] 1)"), ["S has no field nope"]);
}

#[test]
fn what_the_arguments_can_settle_counts_the_bounds() {
    // #settled_by_arguments, #bounds_settle_outputs: a parameter with a generic
    // type is told whether its arguments can settle what is open. They do so
    // through a bound too, and not where a type has a value parameter only in
    // an expression
    let items = "(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})
(trait [Conv L R Out] given L R conv : [L R -> Out])
(impl [Conv string bool u8] conv = {fn |x : string y : bool -> u8| 1})";
    let reports = |ty: &str, used: &str| {
        let t = typed(&format!(
            "{items}\n(define h = {{fn |g : {ty} xs : [Array u8 1] ys : [Array u8 0] -> Unit| (do {used} ())}})"
        ));
        t.reports
    };
    let only = |names: &str| {
        format!(
            "nothing settles {names}; g takes no type arguments, so only its arguments can settle {names}"
        )
    };
    let never = |names: &str, hidden: &str| {
        format!(
            "nothing settles {names}; g takes no type arguments, and no argument can settle {hidden}"
        )
    };
    let value = |names: &str| {
        format!("nothing settles {names}; g takes no type arguments, so it can only be called")
    };
    let first = "[[forall U T with [Open T U]] T -> U]";
    let late = "[[forall B D C A with [Conv C D A] [Open B C]] C B D -> A]";
    let sum = "[[forall (N : usize)] [Array u8 (+ N 1)] -> u8]";
    let both = "[[forall (N : usize)] [Array u8 (+ N 1)] [Array u8 N] -> u8]";
    let table = [
        // an output that stands before its input
        (first, "(let a = g)", value("T")),
        (first, "(g (panic))", only("T")),
        // C is known in time from an argument, not from [Open B C]
        (late, "(g (panic) 1_u8 (panic))", only("D or A")),
        (late, "(g \"s\" 1_u8 (panic))", only("D")),
        // a value parameter in an expression
        (sum, "(g (panic))", never("N", "N")),
        (
            "[[forall (N : usize)] [Array u8 (max N 3)] -> u8]",
            "(g (panic))",
            never("N", "N"),
        ),
        (both, "(g (panic) (panic))", only("N")),
        // an input that only a generic function type names, and its output
        (
            "[[forall U T with [Open T U]] [[forall X] X -> T] -> U]",
            "(g (panic))",
            never("T", "T"),
        ),
        // one of each
        (
            "[[forall U T V with [Open T U]] T -> [Pair U V]]",
            "(g (panic))",
            never("T or V", "V"),
        ),
    ];
    for (ty, used, message) in table {
        assert_eq!(
            reports(ty, used),
            [format!("src/main.tsc:5: error (type): {message}")],
            "{ty} {used}"
        );
    }
    // the arguments that settle them
    for (ty, used) in [
        (first, "(g 1_u8)"),
        (late, "(g \"s\" 1_u8 true)"),
        (both, "(g xs ys)"),
    ] {
        assert_eq!(reports(ty, used), [""; 0], "{ty} {used}");
    }
    // and one that can't
    assert_eq!(
        reports(sum, "(g xs)")[0],
        format!("src/main.tsc:5: error (type): {}", never("N", "N"))
    );
}

#[test]
fn a_generic_fn_has_no_fields() {
    // #dot_field_read: a let-bound generic fn, a generic fn's own name and a
    // define have the same error, with type arguments after the field or
    // without
    let literal = "{fn [forall T X] |x : T -> T| x}";
    for used in [
        "(let d = c.foo)",
        "(let d = c.foo [u8])",
        "(let d = c.foo [u8] [i32])",
        "(let d = c.foo [u8] [i32] [i32])",
        "(c.foo [u8] [i32] 1)",
        "(c.foo 1)",
        "(c.foo.0 [u8] 1)",
        "(c.foo.bar [u8])",
    ] {
        let want = ["src/main.tsc:2: error (type): a [[forall T X] T -> T] has no field foo"];
        let let_bound = typed(&format!(
            "(define f = {{fn |-> Unit| (do (let c = {literal})\n{used} ())}})"
        ));
        assert_eq!(let_bound.reports, want, "{used}");
        let define = typed(&format!(
            "(define c = {literal})\n(define f = {{fn |-> Unit| (do {used} ())}})"
        ));
        assert_eq!(define.reports, want, "{used}");
    }
    let t = typed(
        "(define a = {fn go [forall T] |x : T n : u8 -> T| (if (== n 0_u8) x (go.zz [T] x 0_u8))})",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:1: error (type): a [[forall T] T u8 -> T] has no field zz"]
    );
}

#[test]
fn a_method_or_a_builtin_function_has_no_fields() {
    // #dot_field_read: called or as a value, with type arguments or without
    for (name, used) in [
        ("to_string", "(to_string.foo 1)"),
        ("to_string", "(let a = to_string.foo [u8])"),
        ("to_string", "(to_string.foo.bar 1)"),
        ("mk", "(mk.0 [u8] 1)"),
        ("+", "(+.foo 1 2)"),
        ("bineq", "(bineq.foo 1 2)"),
        ("bineq", "(let a = bineq.foo [u8])"),
        ("value_of", "(value_of.foo [3])"),
        ("value_of", "(let a = value_of.foo [3])"),
        ("list", "(list.foo 1)"),
        ("array", "(array.0 1)"),
        ("panic", "(panic.foo \"x\")"),
        ("print", "(print.foo \"x\")"),
    ] {
        let t = typed(&format!(
            "(trait [Mk T] mk : [T -> T]) (impl [Mk u8] mk = {{fn |x : u8 -> u8| x}})
(define f = {{fn |-> Unit| (do {used} ())}})"
        ));
        let want = format!("src/main.tsc:2: error (type): {name} is a function, with no fields");
        assert_eq!(t.reports, [want], "{used}");
    }
    // name resolution reports these, once
    let t = typed("(define a = list.foo)\n(define b = print.foo)");
    assert_errors(&t, &["1 name", "2 name"]);
}

#[test]
fn a_generic_fn_can_be_bound_and_called() {
    // #unsettled_type_parameter: none of these uses one as a value.
    // #generic_function_type: a parameter or a field can have such a type
    let t = typed(
        "(struct [Bx T] |v : T|)
(struct S |f : [[forall T] T -> T]|)
(define same : [[forall T] T -> T] = {fn [forall A] |x : A -> A| x})
(define called = {fn |g : [[forall T] T -> T] -> u8| (g 1_u8)})
(define inside = {fn |g : [[forall T] T -> T] -> [-> u8]| {fn |-> u8| (g 1_u8)}})
(define field = {fn |s : S -> u8| (s.f 2_u8)})
(define lets = {fn |-> u8| (do
    (let _ = {fn [forall T] |x : T -> T| x})
    (let i : [[forall T] T -> T] = {fn [forall U] |x : U -> U| x})
    (i (same (Bx.v (Bx v = 3_u8)))))})",
    );
    assert_errors(&t, &[]);
}

#[test]
fn an_annotated_generic_fn_keeps_its_own_type() {
    // #let, #generic_fn_text: the annotation is checked, but the type
    // parameters keep the names of the literal, here in a message
    let t = typed(
        "(define f = {fn |-> u8| (do
            (let id : [[forall T] T -> T] = {fn [forall U] |x : U -> U| x})
            (let s : string = (id \"s\"))
            (let g = id)
            (id x = 1_u8))})",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:4: error (type): nothing settles U; write id [U]"]
    );
    // one that does not fit is an error, whatever the uses are
    let t = typed(
        "(define f = {fn |-> u8| (do
            (let id : u8 = {fn [forall U] |x : U -> U| x})
            (id [u8] 1))})
         (define g = {fn |-> u8| (do
            (let id : [[forall T] T -> u8] = {fn [forall U] |x : U -> U| x})
            (id [u8] 1))})",
    );
    assert_errors(&t, &["2 type_mismatch", "5 type_mismatch"]);
}

#[test]
fn an_annotation_must_have_the_kinds_of_the_fn() {
    // #generic_function_type, #value_parameter_syntax: a type, a usize and a
    // bool are three kinds of parameter. The let keeps the literal's own type,
    // so a use that fits it is not reported again
    let t = typed(
        "(define f = {fn |-> u8| (do
            (let f : [[forall (N : usize)] u8 -> u8] = {fn [forall T] |x : u8 -> u8| x})
            (f [bool] 1))})
         (define g : [[forall (B : bool)] u8 -> u8] = {fn [forall (N : usize)] |x : u8 -> u8| x})
         (define h : [[forall (N : usize) T] u8 -> u8] =
             {fn [forall T (N : usize)] |x : u8 -> u8| x})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (type_mismatch): expected a [[forall (N : usize)] u8 -> u8] for the let's annotation, found a [[forall T] u8 -> u8]",
            "src/main.tsc:4: error (type_mismatch): expected a [[forall (B : bool)] u8 -> u8] for the define's annotation, found a [[forall (N : usize)] u8 -> u8]",
            "src/main.tsc:6: error (type_mismatch): expected a [[forall (N : usize) T] u8 -> u8] for the define's annotation, found a [[forall T (N : usize)] u8 -> u8]",
        ]
    );
}

#[test]
fn a_kind_inside_a_type_is_compared() {
    // #generic_function_type: wherever two types meet, they differ when a
    // generic function type inside them has another kind of parameter
    let t = typed(
        "(define k = {fn |g : [[forall (N : usize)] u8 -> u8] -> u8| 1})
         (define m = {fn |g : [[forall (B : bool)] u8 -> u8] -> u8| 2})
         (define h = {fn |g : [[[forall T] u8 -> u8] -> u8] -> u8| 1})
         (struct S |f : [[[forall T] u8 -> u8] -> u8]|)
         (type Al = [[[forall T] u8 -> u8] -> u8])
         (enum E
             A |f : [[[forall T] u8 -> u8] -> u8]|
             B |f : [[[forall (N : usize)] u8 -> u8] -> u8]|)
         (define two = {fn [forall U] |x : U y : U -> U| x})
         (define a1 = {fn |-> u8| (h k)})
         (define a2 = {fn |-> S| (S f = k)})
         (define a3 = {fn |-> [[[forall T] u8 -> u8] -> u8]| k})
         (define a4 = {fn |c : bool -> u8| (do (let x = {if c k m}) 1)})
         (define a5 = {fn |c : bool -> u8| (do (let x = {match c true => k false => m}) 1)})
         (define a6 = {fn |-> u8| (do (let x = (list k m)) 1)})
         (define a7 = {fn |-> u8| (do (let x : [List Al] = (list k)) 1)})
         (define a8 = {fn |-> u8| (do {two k m} 1)})
         (define a9 = {fn |e : E -> Unit| (do (let x = e.f) ())})
         (define b1 : Al = k)",
    );
    assert_errors(
        &t,
        &[
            "10 type_mismatch",
            "11 type_mismatch",
            "12 type_mismatch",
            "13 type_mismatch",
            "14 type_mismatch",
            "15 type_mismatch",
            "16 type_mismatch",
            "17 type_mismatch",
            "18 type",
            "19 type_mismatch",
        ],
    );
    // the message shows where they differ
    assert_eq!(
        t.reports[3],
        "src/main.tsc:13: error (type_mismatch): the branches are a [[[forall (N : usize)] u8 -> u8] -> u8] and a [[[forall (B : bool)] u8 -> u8] -> u8]"
    );
}

#[test]
fn names_in_a_forall_list_do_not_count() {
    // #generic_function_type, #forall_bounds: two generic function types that
    // differ only in the names of their parameters are one type. The last one
    // swaps two value parameters, in an expression and in a bound
    let t = typed(
        "(trait [Leng T (N : usize)] given T)
         (define a : [[forall T (N : usize) (B : bool)] T [Array u8 N] -> u8] =
             {fn [forall U (M : usize) (C : bool)] |x : U y : [Array u8 M] -> u8| 1})
         (define b : [[forall T (N : usize) with [Leng T N]] T -> u8] =
             {fn [forall U (M : usize) with [Leng U M]] |x : U -> u8| 1})
         (define c : [[forall (N : usize) (M : usize) with [Lt N M]] [Array u8 (+ N M)] -> u8] =
             {fn [forall (M : usize) (N : usize) with [Lt M N]] |x : [Array u8 (+ N M)] -> u8| 1})",
    );
    assert_errors(&t, &[]);
}

#[test]
fn the_order_of_bounds_does_not_count() {
    // #forall_bounds: nor does one that is there twice, wherever two types meet
    let t = typed(
        "(trait [Aa T] aa : [T -> u8])
         (trait [Bb T] bb : [T -> u8])
         (trait [Leng T (N : usize)] given T)
         (type Ab = [[forall T with [Aa T] [Bb T]] T -> u8])
         (type Ba = [[forall U with [Bb U] [Aa U] [Bb U]] U -> u8])
         (define a : Ab = {fn [forall T with [Bb T] [Aa T]] |x : T -> u8| (aa x)})
         (define b : [[forall T with [Aa T] [Aa T]] T -> u8] = {fn [forall T with [Aa T]] |x : T -> u8| (aa x)})
         (define c : [[forall T (N : usize) with [Aa T] [Leng T N] [Lt 0 N]] T [Array u8 N] -> u8] =
             {fn [forall T (N : usize) with [Lt 0 N] [Aa T] [Leng T N]] |x : T y : [Array u8 N] -> u8| (aa x)})
         (define k = {fn |g : Ab -> u8| 1})
         (define m = {fn |g : Ba -> u8| 2})
         (struct S |f : [Ab -> u8]|)
         (enum E A |f : [Ab -> u8]| B |f : [Ba -> u8]|)
         (define arg = {fn |h : [[Ab -> u8] -> u8] -> u8| (h m)})
         (define field = {fn |-> S| (S f = m)})
         (define branches = {fn |c : bool -> u8| (do (let x = {if c k m}) 1)})
         (define items = {fn |-> u8| (do (let x = (list k m)) 1)})
         (define shared = {fn |e : E -> Unit| (do (let x = e.f) ())})
         (define two = {fn [forall U] |x : U y : U -> U| x})
         (define settled = {fn |-> u8| (do {two k m} 1)})
         (define annotated = {fn |-> u8| (do (let x : Ba = {fn [forall T with [Aa T] [Bb T]] |x : T -> u8| 1}) 1)})",
    );
    assert_eq!(t.reports, Vec::<String>::new());

    // each list has a bound that the other has not
    let t = typed(
        "(trait [Aa T] aa : [T -> u8])
         (trait [Bb T] bb : [T -> u8])
         (trait [Sub T] with [Aa T])
         (define a : [[forall T with [Sub T]] T -> u8] = {fn [forall T with [Aa T]] |x : T -> u8| 1})
         (define b : [[forall T with [Aa T] [Aa T]] T -> u8] = {fn [forall T with [Aa T] [Bb T]] |x : T -> u8| 1})
         (define c : [[forall T U with [Aa T]] T U -> u8] = {fn [forall T U with [Aa U]] |x : T y : U -> u8| 1})
         (define d : [[forall T] T -> u8] = {fn [forall T with [Aa T]] |x : T -> u8| 1})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:4: error (type_mismatch): expected a [[forall T with [Sub T]] T -> u8] for the define's annotation, found a [[forall T with [Aa T]] T -> u8]",
            "src/main.tsc:5: error (type_mismatch): expected a [[forall T with [Aa T] [Aa T]] T -> u8] for the define's annotation, found a [[forall T with [Aa T] [Bb T]] T -> u8]",
            "src/main.tsc:6: error (type_mismatch): expected a [[forall T U with [Aa T]] T U -> u8] for the define's annotation, found a [[forall T U with [Aa U]] T U -> u8]",
            "src/main.tsc:7: error (type_mismatch): expected a [[forall T] T -> u8] for the define's annotation, found a [[forall T with [Aa T]] T -> u8]",
        ]
    );
}

#[test]
fn a_bound_that_another_implies_makes_no_other_type() {
    // #forall_bounds, #supertraits_implied: wherever two types meet
    let t = typed(
        "(trait [Aa T] aa : [T -> u8])
         (trait [Sub T] with [Aa T])
         (trait [Top T] with [Sub T])
         (define a : [[forall T with [Sub T]] T -> u8] = {fn [forall T with [Sub T] [Aa T]] |x : T -> u8| (aa x)})
         (define b : [[forall T with [Aa T] [Sub T]] T -> u8] = {fn [forall T with [Sub T]] |x : T -> u8| (aa x)})
         (define c : [[forall T with [Top T]] T -> u8] = {fn [forall T with [Aa T] [Top T] [Aa T]] |x : T -> u8| (aa x)})
         (type A1 = [[forall T with [Sub T]] T -> u8])
         (type A2 = [[forall U with [Aa U] [Sub U]] U -> u8])
         (define k = {fn |g : A1 -> u8| 1})
         (define m = {fn |g : A2 -> u8| 2})
         (struct S |f : [A1 -> u8]|)
         (enum E A |f : [A1 -> u8]| B |f : [A2 -> u8]|)
         (define arg = {fn |h : [[A1 -> u8] -> u8] -> u8| (h m)})
         (define field = {fn |-> S| (S f = m)})
         (define branches = {fn |c : bool -> u8| (do (let x = {if c k m}) 1)})
         (define items = {fn |-> u8| (do (let x = (list k m)) 1)})
         (define shared = {fn |e : E -> Unit| (do (let x = e.f) ())})
         (define two = {fn [forall U] |x : U y : U -> U| x})
         (define settled = {fn |-> u8| (do {two k m} 1)})",
    );
    assert_eq!(t.reports, [] as [&str; 0]);

    // The Lt that a trait asks for. Its body may count on it
    let t = typed(
        "(trait [Ne T (N : usize)] with [Lt 0 N] ne : [T [Array u8 N] -> u8])
         (define a : [[forall T (N : usize) with [Ne T N]] T [Array u8 N] -> [Array u8 (- N 1)]] =
             {fn [forall T (N : usize) with [Ne T N] [Lt 0 N]] |x : T y : [Array u8 N] -> [Array u8 (- N 1)]| (rest y)})
         (define b : [[forall T (N : usize) with [Ne T N]] T [Array u8 N] -> u8] =
             {fn [forall T (N : usize) with [Ne T N] [Le 1 N]] |x : T y : [Array u8 N] -> u8| 1})
         (define c : [[forall (N : usize) (M : usize) with [Lt N M]] [Array u8 N] [Array u8 M] -> u8] =
             {fn [forall (N : usize) (M : usize) with [Lt N M] [Le N M]] |x : [Array u8 N] y : [Array u8 M] -> u8| 1})
         (trait [Aa T] aa : [T -> u8])
         (trait [Sub T] with [Aa T])
         (define d = {fn [forall T with [Sub T]] |x : T -> u8| (do
             (let g : [[forall U with [Aa T]] U -> u8] = {fn [forall U] |u : U -> u8| 1})
             1)})",
    );
    // what only follows from a fact, or from a list around the type, counts
    assert_errors(
        &t,
        &["5 type_mismatch", "7 type_mismatch", "11 type_mismatch"],
    );
}

#[test]
fn an_error_beside_an_implied_bound_is_one_error() {
    // #forall_bounds: a may be b or c, which are one type, and d is another
    let t = typed(
        "(trait [Aa T U] aa : [T U -> u8])
         (trait [Sub T U] with [Aa T U])
         (define f = {fn |a : [[[forall T with [Sub T [Array u8]]] T -> u8] -> u8]
             b : [[[forall T with [Sub T u8] [Aa T u8]] T -> u8] -> u8]
             c : [[[forall T with [Sub T u8]] T -> u8] -> u8]
             d : [[[forall T with [Sub T u16] [Aa T u16]] T -> u8] -> u8] -> Unit| (do
           (let l = (list a b c))
           (let m = (list c a b))
           (let n = (list a c d))
           ())})",
    );
    assert_errors(&t, &["3 type", "9 type_mismatch"]);

    // a trait whose supertrait has an error may imply what T is asked for
    for (list, want) in [
        ("[Sub T] [Aa T]", &["1 name"] as &[&str]),
        ("[Aa T] [Sub T]", &["1 name"]),
        ("[Aa T]", &["1 name", "3 type_mismatch"]),
        ("[Sub T] [Aa U]", &["1 name", "3 type_mismatch"]),
    ] {
        let t = typed(&format!(
            "(trait [Sub T] with [Aaa T])
(trait [Aa T] aa : [T -> u8])
(define f : [[forall T U with [Sub T]] T U -> u8] = {{fn [forall T U with {list}] |x : T y : U -> u8| 1}})"
        ));
        assert_errors(&t, want);
    }
}

#[test]
fn two_bounds_may_become_one() {
    // #forall_bounds: once N is filled in, one bound is there twice
    let t = typed(
        "(trait [Leng T (N : usize)] given T)
         (define mk = {fn [forall (N : usize)]
                 |x : [Array u8 N] -> [[[forall T with [Leng T N] [Leng T 3]] T -> u8] -> u8]|
             {fn |g : [[forall T with [Leng T N] [Leng T 3]] T -> u8] -> u8| 1}})
         (define ok : [[[forall T with [Leng T 3]] T -> u8] -> u8] = {mk (array 1_u8 2_u8 3_u8)})
         (define bad : [[[forall T with [Leng T 3]] T -> u8] -> u8] = {mk (array 1_u8 2_u8)})",
    );
    assert_errors(&t, &["6 type_mismatch"]);
}

#[test]
fn an_error_in_a_bound_is_one_error_in_any_order() {
    // #forall_bounds: c differs from b, whatever a's bound was meant to be
    let takes = |bounds: &str| format!("[[[forall T with {bounds}] T -> u8] -> u8]");
    for (a, b, c) in [
        (
            "[Aa T] [Cv T [Array u8]]",
            "[Cv T u8] [Aa T]",
            "[Cv T u16] [Aa T]",
        ),
        (
            "[Cv T [Array u8]] [Aa T]",
            "[Cv T u8] [Aa T]",
            "[Aa T] [Cv T u16]",
        ),
        (
            "[Aa T] [Cv T [Array u8]] [Aa T]",
            "[Aa T] [Cv T u8]",
            "[Cv T u16] [Aa T] [Aa T]",
        ),
    ] {
        let t = typed(&format!(
            "(trait [Cv T U] cv : [T U -> u8])
             (trait [Aa T] aa : [T -> u8])
             (define f = {{fn |a : {}
                 b : {}
                 c : {} -> Unit| (do
                 (let l = (list a b))
                 (let m = (list b a))
                 (let n = (list a b c))
                 ())}})",
            takes(a),
            takes(b),
            takes(c)
        ));
        assert_eq!(
            t.reports,
            [
                "src/main.tsc:3: error (type): Array takes two type arguments".to_string(),
                format!(
                    "src/main.tsc:8: error (type_mismatch): a {} and a {} in one list",
                    takes(b),
                    takes(c)
                ),
            ]
        );
    }

    // the wrong bound of b may be any, so no two of the three have to differ
    let array = "src/main.tsc:3: error (type): Array takes two type arguments";
    let nope = "src/main.tsc:4: error (name): Nope is not bound";
    for (a, b, c) in [
        ("[Cv T [Array u8]]", "[Nope T U]", "[Cv T u8]"),
        (
            "[Cv T [Array u8]] [Cv T u16]",
            "[Cv T u16] [Nope T U]",
            "[Cv T u8] [Cv T u16]",
        ),
    ] {
        let takes = |bounds: &str| format!("[[[forall T U with {bounds}] T U -> u8] -> u8]");
        for items in ["a b c", "b a c", "c a b", "b c a"] {
            let t = typed(&format!(
                "(trait [Cv T U] cv : [T U -> u8])
                 (define f = {{fn |
                     a : {}
                     b : {}
                     c : {} -> Unit| (do
                     (let l = (list {items}))
                     ())}})",
                takes(a),
                takes(b),
                takes(c)
            ));
            let mut reports = t.reports.clone();
            reports.sort();
            assert_eq!(reports, [array, nope], "{b} {items}");
        }
    }
}

#[test]
fn a_forall_list_inside_its_own_copy_is_compared() {
    // #generic_function_type, #alias_is_expansion: both lists of [P [P u8]]
    // are copies of one, but each type parameter belongs to its own list
    let t = typed(
        "(type [P X] = [[forall T] T X -> u8])
         (define k = {fn |g : [P [P u8]] -> u8| 1})
         (define bad : [[[forall A] A [[forall B] A u8 -> u8] -> u8] -> u8] = k)
         (define ok : [[[forall A] A [[forall B] B u8 -> u8] -> u8] -> u8] = k)",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:3: error (type_mismatch): expected a [[[forall A] A [[forall B] A u8 -> u8] -> u8] -> u8] for the define's annotation, found a [[[forall T] T [[forall T] T u8 -> u8] -> u8] -> u8]"
        ]
    );
    // three deep
    let t = typed(
        "(type [P X] = [[forall T] T X -> u8])
         (define k = {fn |g : [P [P [P u8]]] -> u8| 1})
         (define ok : [[[forall A] A [[forall B] B [[forall C] C u8 -> u8] -> u8] -> u8] -> u8] = k)
         (define bad1 : [[[forall A] A [[forall B] B [[forall C] A u8 -> u8] -> u8] -> u8] -> u8] = k)
         (define bad2 : [[[forall A] A [[forall B] B [[forall C] B u8 -> u8] -> u8] -> u8] -> u8] = k)",
    );
    assert_errors(&t, &["4 type_mismatch", "5 type_mismatch"]);
    // value parameters
    let t = typed(
        "(type [P X] = [[forall (N : usize)] [Array u8 N] X -> u8])
         (define k = {fn |g : [P [P u8]] -> u8| 1})
         (define ok : [[[forall (A : usize)] [Array u8 A] [[forall (B : usize)] [Array u8 B] u8 -> u8] -> u8] -> u8] = k)
         (define bad : [[[forall (A : usize)] [Array u8 A] [[forall (B : usize)] [Array u8 A] u8 -> u8] -> u8] -> u8] = k)",
    );
    assert_errors(&t, &["4 type_mismatch"]);
    // a difference that is only in a bound
    let t = typed(
        "(trait [Shape T] area : [T -> u8])
         (type [P X] = [[forall T with [Shape T]] X -> u8])
         (define k = {fn |g : [P [P u8]] -> u8| 1})
         (define ok : [[[forall A with [Shape A]] [[forall B with [Shape B]] u8 -> u8] -> u8] -> u8] = k)
         (define bad : [[[forall A with [Shape A]] [[forall B with [Shape A]] u8 -> u8] -> u8] -> u8] = k)",
    );
    assert_errors(&t, &["5 type_mismatch"]);
}

#[test]
fn a_copied_forall_list_is_compared_wherever_types_meet() {
    // #generic_function_type: Al and Bl are two types, whichever of them is
    // the found one
    let t = typed(
        "(type [P X] = [[forall T] T X -> u8])
         (type Al = [[P [P u8]] -> u8])
         (type Bl = [[[forall A] A [[forall B] A u8 -> u8] -> u8] -> u8])
         (define k = {fn |g : [P [P u8]] -> u8| 1})
         (define m = {fn |g : [[forall A] A [[forall B] A u8 -> u8] -> u8] -> u8| 2})
         (define h = {fn |g : Bl -> u8| 1})
         (define h2 = {fn |g : Al -> u8| 1})
         (define two = {fn [forall U] |x : U y : U -> U| x})
         (struct S |f : Bl|)
         (enum E A |f : Al| B |f : Bl|)
         (define argument = {fn |-> u8| (h k)})
         (define field = {fn |-> S| (S f = k)})
         (define output = {fn |-> Bl| k})
         (define branches = {fn |c : bool -> u8| (do (let x = {if c k m}) 1)})
         (define arms = {fn |c : bool -> u8| (do (let x = {match c true => k false => m}) 1)})
         (define items = {fn |-> u8| (do (let x = (list k m)) 1)})
         (define annotated = {fn |-> u8| (do (let x : [List Bl] = (list k)) 1)})
         (define one_u = {fn |-> u8| (do {two k m} 1)})
         (define shared_field = {fn |e : E -> Unit| (do (let x = e.f) ())})
         (define argument2 = {fn |-> u8| (h2 m)})
         (define one_u2 = {fn |-> u8| (do {two m k} 1)})",
    );
    assert_errors(
        &t,
        &[
            "11 type_mismatch",
            "12 type_mismatch",
            "13 type_mismatch",
            "14 type_mismatch",
            "15 type_mismatch",
            "16 type_mismatch",
            "17 type_mismatch",
            "18 type_mismatch",
            "19 type",
            "20 type_mismatch",
            "21 type_mismatch",
        ],
    );
}

#[test]
fn a_forall_list_is_copied_without_an_alias() {
    // #generic_function_type: the output of a generic fn, filled in with
    // another output of it
    let t = typed(
        "(define mk = {fn [forall X] |x : X -> [[[forall T] T X -> u8] -> u8]|
             {fn |g : [[forall U] U X -> u8] -> u8| 1}})
         (define ok : [[[forall A] A [[[forall B] B u8 -> u8] -> u8] -> u8] -> u8] = {mk {mk 1_u8}})
         (define bad : [[[forall A] A [[[forall B] A u8 -> u8] -> u8] -> u8] -> u8] = {mk {mk 1_u8}})",
    );
    assert_errors(&t, &["4 type_mismatch"]);
    // with an expression of two value parameters
    let t = typed(
        "(define mk = {fn [forall X] |x : X
                 -> [[[forall (N : usize) (M : usize)] [Array u8 (+ N M)] X -> u8] -> u8]|
             {fn |g : [[forall (K : usize) (L : usize)] [Array u8 (+ K L)] X -> u8] -> u8| 1}})
         (define ok : [[[forall (M : usize) (N : usize)] [Array u8 (+ N M)]
                 [[[forall (D : usize) (C : usize)] [Array u8 (+ D C)] u8 -> u8] -> u8] -> u8] -> u8] =
             {mk {mk 1_u8}})
         (define bad : [[[forall (A : usize) (B : usize)] [Array u8 (+ A B)]
                 [[[forall (C : usize) (D : usize)] [Array u8 (+ A D)] u8 -> u8] -> u8] -> u8] -> u8] =
             {mk {mk 1_u8}})",
    );
    assert_errors(&t, &["9 type_mismatch"]);
    // a field of a generic struct
    let t = typed(
        "(struct [S X] |f : [[[forall T] T X -> u8] -> u8]|)
         (define w = {fn [forall X] |x : X -> [S X]|
             (S [X] f = {fn |g : [[forall T] T X -> u8] -> u8| 1})})
         (define h = {fn |s : [S u8] -> Unit| (do
             (let two = (w s.f))
             (let ok : [[[forall A] A [[[forall B] B u8 -> u8] -> u8] -> u8] -> u8] = two.f)
             (let bad : [[[forall A] A [[[forall B] A u8 -> u8] -> u8] -> u8] -> u8] = two.f)
             ())})",
    );
    assert_errors(&t, &["7 type_mismatch"]);
    // the output of an impl, from a bound that the same impl proves
    let t = typed(
        "(struct [W T] |i : T|)
         (trait [O T Out] given T o : [T -> Out])
         (impl [O u8 u8] o = {fn |x : u8 -> u8| x})
         (impl [forall T U with [O T U]] [O [W T] [[[forall Q] Q U -> u8] -> u8]]
             o = {fn |w : [W T] -> [[[forall Q] Q U -> u8] -> u8]|
                 {fn |g : [[forall Q] Q U -> u8] -> u8| 1}})
         (define ok : [[[forall A] A [[[forall B] B u8 -> u8] -> u8] -> u8] -> u8] =
             {o (W i = (W i = 1_u8))})
         (define bad : [[[forall A] A [[[forall B] A u8 -> u8] -> u8] -> u8] -> u8] =
             {o (W i = (W i = 1_u8))})",
    );
    assert_errors(&t, &["10 type_mismatch"]);
}

#[test]
fn an_error_beside_a_copied_forall_list_has_one_report() {
    // #type_mismatch: but for the error, the types of a and b are the same, so
    // nothing is said of the list or the branches
    let t = typed(
        "(type [P X] = [[forall T] T X -> u8])
         (define f = {fn |a : [[P [Array u8]] -> u8] b : [[[forall A] A [P A] -> u8] -> u8] -> Unit|
             (do (let l = (list a b b)) ())})
         (define g = {fn |c : bool a : [[P [Array u8]] -> u8] b : [[[forall A] A [P A] -> u8] -> u8]
                 -> [[[forall A] A [P A] -> u8] -> u8]|
             {if c a b}})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (type): Array takes two type arguments",
            "src/main.tsc:4: error (type): Array takes two type arguments",
        ]
    );
    // what b says where a has an error is kept, so c differs from it (3 and 4),
    // though a list inside b has the parameter of a's list
    let t = typed(
        "(type [Q X Y] = [[forall T] T X Y -> u8])
         (define f = {fn |a : [[Q [Array u8] [Array u8]] -> u8]
                 b : [[[forall A] A [Array u8 3] [Q A A] -> u8] -> u8]
                 c : [[[forall A] A [Array u8 4] [Q A A] -> u8] -> u8] -> Unit| (do
             (let one = (list a b c))
             (let two = (list b a c))
             ())})",
    );
    assert_errors(
        &t,
        &["2 type", "2 type", "5 type_mismatch", "6 type_mismatch"],
    );
}

#[test]
fn a_ditto_arm_and_its_guard_read_the_shared_locals() {
    // #ditto_shares_value, #ditto_same_bindings: the shared value reads the
    // target arm's locals, so the ditto arm's pattern binds them, and its
    // guard reads them too
    use check::ir::{ExprKind as E, PatKind as P};
    let t = typed(
        "(enum Weapon Bow |damage : f64| Fist)\n\
         (define f = {fn |w : Weapon -> f64| (match w
            (Weapon.Bow damage = d) if (> d 10.0) => ditto
            (Weapon.Bow damage = d)               => (* d 2.0)
            _                                     => 0.0)})",
    );
    assert_errors(&t, &[]);
    let p = t.c.program.as_ref().unwrap();
    let inst = p
        .instances
        .iter()
        .find(|i| i.def.path == "main::f")
        .unwrap();
    let E::Match { arms, .. } = &inst.def.body.kind else {
        panic!()
    };
    let bound = |pat: &check::ir::Pat| {
        let P::Ctor { fields, .. } = &pat.kind else {
            panic!()
        };
        let P::Bind(l) = &fields[0].1.kind else {
            panic!()
        };
        *l
    };
    let E::Call(c) = &arms[0].guard.as_ref().unwrap().kind else {
        panic!()
    };
    let E::Local(read) = &c.args[0].1.kind else {
        panic!()
    };
    assert_eq!(bound(&arms[0].pat), bound(&arms[1].pat));
    assert_eq!(*read, bound(&arms[1].pat));
}

#[test]
fn a_shared_field_has_an_accessor() {
    // #shared_fields, #unshared_fields: a field every variant has with one
    // type gives the enum an accessor; one whose types differ does not,
    // and a name that is neither a variant nor such a field is an error
    let t = typed(
        "(enum Shape
            Circle |name : string radius : f64|
            Square |name : string side : f64|)\n\
         (enum Mixed A |x : i32| B |x : string|)\n\
         (define a = Shape.name)\n\
         (define b = Mixed.x)\n\
         (define c = Shape.radius)\n\
         (define d = Shape.Circel)",
    );
    // resolution reports first, then the type pass; each error once
    assert_errors(&t, &["7 name", "8 name", "6 type"]);
    assert_eq!(t.ty("a"), "[Shape -> string]");
    assert_eq!(
        t.reports[2],
        "src/main.tsc:6: error (type): Mixed has no shared field x"
    );
}

/// What the items of [`reports_of_each`] use.
const NAMES: &str = "(trait [Shape T] area : [T -> u8])
(struct P |a : u8|)
(define h = {fn |x : u8 -> u8| x})
";

/// The reports on each item, without the place, which is the item's line. The
/// items are one program, after [`NAMES`], and `~` in one stands for its number.
fn reports_of_each(items: &[String]) -> Vec<Vec<String>> {
    let mut text = NAMES.to_string();
    for (i, item) in items.iter().enumerate() {
        assert!(!item.contains('\n'), "{item}");
        text.push_str(&item.replace('~', &i.to_string()));
        text.push('\n');
    }
    let mut out = vec![Vec::new(); items.len()];
    for r in typed(&text).reports {
        let at = r
            .strip_prefix("src/main.tsc:")
            .and_then(|r| r.split_once(": error "));
        let (line, report) = at.unwrap_or_else(|| panic!("{r}"));
        let line: usize = line.parse().unwrap();
        let item = line.checked_sub(NAMES.lines().count() + 1);
        out[item.unwrap_or_else(|| panic!("{r}"))].push(report.to_string());
    }
    out
}

#[test]
fn a_built_in_bound_is_no_value() {
    // #lt_le_built_in: with the reports of a trait's name, whatever stands
    // around it
    let items = [
        "(define a~ = @)",
        "(define a~ : u8 = @)",
        "(define a~ = {fn |-> u8| @})",
        "(define a~ = {fn |-> u8| (do @ 1)})",
        "(define a~ = {fn |-> u8| (do (let q = @) 1)})",
        "(define a~ = {fn |-> u8| (do (let q : u8 = @) 1)})",
        "(define a~ = {fn |-> u8| (h @)})",
        "(define a~ = {fn |-> u8| (h x = @)})",
        "(define a~ = (list @ 1_u8))",
        "(define a~ = {fn |-> u8| (if @ 1 2)})",
        "(define a~ = {fn |-> Unit| (when true @)})",
        "(define a~ = {fn |x : u8 -> u8| (match @ _ => 1)})",
        "(define a~ = {fn |x : u8 -> u8| (match x 1 => @ _ => 1)})",
        "(define a~ = {fn |x : u8 -> u8| (match x _ if @ => 1 _ => 2)})",
        "(define a~ = {fn |x : u8 = @ -> u8| x})",
        "(struct Q~ |x : u8 = @|)",
        "(trait [Au T] au = {fn |x : T -> u8| @})",
        "(define main = @)",
        // called, with type arguments, with a field
        "(define a~ = (@))",
        "(define a~ = (@ 1))",
        "(define a~ = {@ 1 2})",
        "(define a~ = (@ [u8] 1))",
        "(define a~ = (@ [1] [2]))",
        "(define a~ = @ [u8])",
        "(define a~ = @ [1] [2])",
        "(define a~ = @.foo)",
        "(define a~ = @.0)",
        "(define a~ = @.foo [u8])",
        "(define a~ = (@.foo 1))",
        "(define a~ = (@.foo [u8] 1))",
        // #copy_source
        "(define a~ = (P ..@))",
        "(define a~ = (P ..@ a = 1))",
        // #unpinned_name, #pin_compares: each of these matched everything
        "(define a~ = {fn |x : u8 -> u8| (match x @ => 2 _ => 1)})",
        "(define a~ = {fn |x : u8 -> u8| (match x ^@ => 2 _ => 1)})",
        "(define a~ = {fn |x : u8 -> u8| (match x @.foo => 2 _ => 1)})",
        "(define a~ = {fn |x : [Option u8] -> u8| (match x (Option.Some ^@) => 2 _ => 1)})",
    ];
    for (name, what) in [
        ("Shape", "a trait"),
        ("Lt", "a built-in bound"),
        ("Le", "a built-in bound"),
    ] {
        let items = items.map(|item| item.replace('@', name));
        let want = [format!("(type): {name} is {what}, not a value")];
        for (item, reports) in items.iter().zip(reports_of_each(&items)) {
            assert_eq!(reports, want, "{item}");
        }
    }
    // what stands beside it is still checked
    let lt = "(type): Lt is a built-in bound, not a value";
    let table: [(&str, &[&str]); 5] = [
        ("(define a~ = (Lt Lt))", &[lt, lt]),
        (
            "(define a~ = (Lt nope))",
            &["(name): nope is not bound", lt],
        ),
        (
            "(define a~ = Lt [Nope])",
            &["(name): Nope is not bound", lt],
        ),
        // a variant or a field may have the name: neither is top-level
        ("(enum E Lt B) (define a~ = (E.Lt))", &[]),
        ("(struct Q |Lt : u8|) (define a~ = (Q.Lt (Q Lt = 1)))", &[]),
    ];
    let items = table.map(|(item, _)| item.to_string());
    for ((item, want), reports) in table.iter().zip(reports_of_each(&items)) {
        assert_eq!(reports, *want, "{item}");
    }
}

#[test]
fn a_special_form_and_list_are_no_values() {
    // #builtin_special_forms, #list_array_not_values
    let special = |n: &str| {
        let what = "is a special form; it can only be called, not passed";
        vec![format!("(name): {n} {what}")]
    };
    let variadic = |n: &str| {
        vec![format!(
            "(name): {n} cannot be passed as a value; wrap it in a fn"
        )]
    };
    let one = |s: &str| vec![s.to_string()];
    let table = [
        ("(define a~ = print)", special("print")),
        ("(define a~ : [string -> Unit] = print)", special("print")),
        ("(define a~ : [i32 -> [List i32]] = list)", variadic("list")),
        ("(define a~ = list [u8])", variadic("list")),
        ("(define a~ = print.x)", special("print")),
        ("(define a~ = list.x [u8])", variadic("list")),
        ("(define a~ = {fn |-> u8| (do print 1)})", special("print")),
        (
            "(define a~ = {fn |-> Unit| ({do print} \"x\")})",
            special("print"),
        ),
        (
            "(define a~ = {fn |x : u8 = list -> u8| x})",
            variadic("list"),
        ),
        ("(struct Q~ |x : u8 = list|)", variadic("list")),
        (
            "(define a~ = {fn |x : u8 -> u8| (match x _ if panic => 1 _ => 2)})",
            special("panic"),
        ),
        ("(define a~ = (h print))", special("print")),
        // #copy_source
        ("(define a~ = (P ..print))", special("print")),
        ("(define a~ = (P ..print.x))", special("print")),
        ("(define a~ = (P ..list a = 1))", variadic("list")),
        // #unpinned_name, #pin_compares: each of these matched everything
        (
            "(define a~ = {fn |x : u8 -> u8| (match x list => 2 _ => 1)})",
            variadic("list"),
        ),
        (
            "(define a~ = {fn |x : u8 -> u8| (match x ^array => 2 _ => 1)})",
            variadic("array"),
        ),
        (
            "(define a~ = {fn |x : u8 -> u8| (match x ^print => 2 _ => 1)})",
            special("print"),
        ),
        (
            "(define a~ = {fn |x : u8 -> u8| (match x debug.y => 2 _ => 1)})",
            special("debug"),
        ),
        (
            "(define a~ = {fn |x : [Option u8] -> u8| (match x (Option.Some ^list) => 2 _ => 1)})",
            variadic("list"),
        ),
        // one mistake each, which has a report of its own
        (
            "(define a~ = (h ..print))",
            one("(arity): h cannot copy fields; only a struct's constructor can"),
        ),
        (
            "(define a~ = (print.x 1))",
            one("(type): print is a function, with no fields"),
        ),
        (
            "(impl [Shape u8] area = print)",
            one("(impl): an impl entry is name = {fn ...}"),
        ),
        (
            "(trait [Au T] au = print)",
            one("(type): an auto-implemented method is a fn literal"),
        ),
    ];
    let items = table.each_ref().map(|(item, _)| item.to_string());
    for ((item, want), reports) in table.iter().zip(reports_of_each(&items)) {
        assert_eq!(reports, *want, "{item}");
    }
}

/// What the main of these tests is, or is not.
const DEFINES: &str = "(define d = {fn |-> Unit| (print \"hi\")})
(define eat = {fn |x : u8 -> Unit| ()})
(define opt = {fn |x : u8 = 1 -> Unit| ()})
(define byte = {fn |-> u8| 1})
(define never = {fn |-> Never| (panic \"no\")})
(define any = {fn [forall T] |-> Unit| ()})
(define mk = {fn |x : u8 -> [-> Unit]| {fn |-> Unit| (debug x)}})
(define id = {fn [forall T] |x : T -> T| x})
(trait [Go T] go : [-> Unit])
(impl [Go u8] go = {fn |-> Unit| ()})
(trait [Op U V] given U op : [U -> V])
(impl [Op u8 u32] op = {fn |x : u8 -> u32| 1})
(define pick = {fn [forall V with [Op u8 V]] |-> Unit| ()})
(struct S |f : [-> Unit]|)
(define s = (S f = d))
(type Go2 = [-> Unit])
(type Nil = Unit)
";

#[test]
fn main_is_a_function_of_its_type() {
    // #main_type
    let one = |main: &str, want: &[&str]| {
        let t = typed(&format!("{DEFINES}(define main {main})"));
        let line = DEFINES.lines().count() + 1;
        let want: Vec<String> = want
            .iter()
            .map(|w| format!("src/main.tsc:{line}: error {w}"))
            .collect();
        assert_eq!(t.reports, want, "{main}");
    };
    // a value of another type: one report, whatever form the value has
    for (main, found) in [
        ("= 1", "an i32"),
        ("= \"hi\"", "a string"),
        ("= ()", "a Unit"),
        ("= (print \"hi\")", "a Unit"),
        ("= (d)", "a Unit"),
        ("= (Option.None [u8])", "an [Option u8]"),
        ("= Option.None [u8]", "a [-> [Option u8]]"),
        ("= S", "a [[-> Unit] -> S]"),
        ("= S.f", "a [S -> [-> Unit]]"),
        ("= to_string [u8]", "a [u8 -> string]"),
        ("= {fn |x : u8 -> Unit| ()}", "a [u8 -> Unit]"),
        ("= eat", "a [u8 -> Unit]"),
        // #function_types_no_defaults
        ("= {fn |x : u8 = 1 -> Unit| ()}", "a [u8 -> Unit]"),
        ("= opt", "a [u8 -> Unit]"),
        ("= {fn |-> u8| 1}", "a [-> u8]"),
        ("= byte", "a [-> u8]"),
        ("= {fn |-> Never| (panic \"no\")}", "a [-> Never]"),
        ("= never", "a [-> Never]"),
        // #generic_function_type: also if its bounds settle it
        ("= {fn [forall T] |-> Unit| ()}", "a [[forall T] -> Unit]"),
        (
            "= {fn [forall V with [Op u8 V]] |-> Unit| ()}",
            "a [[forall V with [Op u8 V]] -> Unit]",
        ),
        // a wrong annotation is the one mistake, whatever the value is
        (": u8 = 1", "a u8"),
        (": u8 = d", "a u8"),
        (": u8 = {fn |-> Unit| ()}", "a u8"),
        (": [-> u8] = d", "a [-> u8]"),
        (
            ": [[forall T] -> Unit] = {fn [forall T] |-> Unit| ()}",
            "a [[forall T] -> Unit]",
        ),
    ] {
        let want = format!("(type_mismatch): expected a [-> Unit] for main, found {found}");
        one(main, &[&want]);
    }
    // what has a report of its own has no second one
    let annotated = "(type_mismatch): expected a [-> Unit] for the define's annotation, found";
    for (main, want) in [
        ("= zork", "(name): zork is not bound"),
        (": Zork = d", "(name): Zork is not bound"),
        ("= {fn |-> Unit| zork}", "(name): zork is not bound"),
        ("= {fn |-> Zork| ()}", "(name): Zork is not bound"),
        ("= d.x", "(type): a [-> Unit] has no field x"),
        ("= (list)", "(type): list has no arguments, so it needs [T]"),
        ("= any", "(type): nothing settles T; write any [T]"),
        (
            "= {do {fn [forall T] |-> Unit| ()}}",
            "(type): nothing settles T; type arguments follow a name, so bind the fn first",
        ),
        (
            "= print",
            "(name): print is a special form; it can only be called, not passed",
        ),
        (
            "= (do d)",
            "(bracket): the do gives a function, a [-> Unit]; write it in { }",
        ),
        (": [-> Unit] = main", "(cycle): cycle main -> main"),
        (": [-> Unit] = 1", &format!("{annotated} an i32")),
        (": Go2 = byte", &format!("{annotated} a [-> u8]")),
    ] {
        one(main, &[want]);
    }
    // any other value of the type, and a Never (#never_fits_anywhere)
    for main in [
        "= {fn |-> Unit| ()}",
        "= {fn go |-> Nil| (if false (go) ())}",
        "= d",
        "= {do (print \"a\") d}",
        "= {if true d {fn |-> Unit| ()}}",
        "= {mk 1}",
        "= {id d}",
        "= s.f",
        "= go [u8]",
        "= any [u8]",
        // #bounds_settle_outputs: a name is settled where it is used
        "= pick",
        "= {do {fn [forall V with [Op u8 V]] |-> Unit| ()}}",
        ": [-> Unit] = d",
        ": Go2 = d",
        ": Go2 = {fn |-> Unit| ()}",
        "= (panic \"no\")",
        ": [-> Unit] = (panic \"no\")",
    ] {
        one(main, &[]);
    }
}

#[test]
fn only_the_programs_main_has_its_type_checked() {
    // #entry_module: one in another module has its report already
    let reports = |files: &[(&str, &str)]| {
        let project = common::project(files);
        let c = check::check(&project);
        let reports = c.diagnostics.iter();
        reports
            .map(|d| d.render(&project.sources))
            .collect::<Vec<_>>()
    };
    let main = "(mod lib::util)\n(define main = {fn |-> Unit| ()})";
    assert_eq!(
        reports(&[("main", main), ("lib::util", "(define main = 1)")]),
        ["src/lib/util.tsc:1: error (name): only the entry module may define main"]
    );
    // so has a second main
    assert_eq!(
        typed("(define main = {fn |-> Unit| ()})\n(define main = 1)").reports,
        ["src/main.tsc:2: error (name): main is already bound"]
    );
    // a define that uses main first finds its type, and main is still checked,
    // once
    assert_eq!(
        typed("(define x = main)\n(define main = (do (print \"a\") 1))").reports,
        ["src/main.tsc:2: error (type_mismatch): expected a [-> Unit] for main, found an i32"]
    );
    // the annotation is main's type for the rest of the program
    assert_eq!(
        typed("(define main : u8 = \"a\")\n(define x : u8 = main)").reports,
        ["src/main.tsc:1: error (type_mismatch): expected a [-> Unit] for main, found a u8"]
    );
}
