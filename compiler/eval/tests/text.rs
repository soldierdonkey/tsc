//! Canonical text (`#canonical_text`), against the spec's examples under
//! `#value_text`, `#function_text`, `#canonical_layout` and
//! `#canonical_of`, and the built-ins that make it: canonical,
//! canonical_of, debug and assert_eq (`#output_and_failure`).
//!
//! The spec's examples belong to no module (`#examples_have_no_module`).
//! Here they are written in the module main, so each name of a program's
//! own carries the path main:: (`#full_paths`).

mod common;

use common::run_main;
use syntax::{FileId, Span};

/// The items the examples use, from the spec.
const ITEMS: &str = "
(struct Employee |
    name   : string
    age    : u32
    dept   : string = \"unknown\"
    salary : f64|)
(struct Hacker |skill : string salary : f64|)
(struct Team |name : string lead : Hacker|)
(struct Point |x : i32 y : i32|)
(struct Range |start : i32 stop : i32 @ step : i32 = 1|)
(struct [Couple A B] |first : A second : B|)
(struct [Dial (Max : usize)] |reading : usize|)
(struct Size |wide : i32|)
(define jane = (Employee name = \"jane\" age = 22 salary = 2.5))
(define make_adder = {fn |x : u32 -> [u32 -> u32]| {fn |y : u32 -> u32| (+ x y)}})
(define add_to = {fn |x : u32 -> [u32 -> u32]| {fn add |y : u32 -> u32| (+ x y)}})
(define keep = {fn [forall T] |x : T -> [-> T]| {fn fetch |-> T| x}})
(define factorial = {fn fact |n : u64 -> u64|
    (if (== n 0_u64) 1 (* n (fact (- n 1_u64))))})
(define sum_u32 = + [u32])
(define price = {fn |rate : u32 base : u32 -> [u32 -> u32]|
    {fn total |n : u32 -> u32| (+ base (* n rate))}})
(define show_all = {fn [forall T] |xs : [List T] -> Unit| (debug xs)})
";

/// What `(debug expr)` writes, without its newline. The text read back from
/// its tokens is laid out the same (`#canonical_layout`).
#[track_caller]
fn text(expr: &str) -> String {
    let r = run_main(ITEMS, &format!("(debug {expr})"));
    r.ok();
    let t = r.err.strip_suffix('\n').expect("debug ends its line");
    let nowhere = Span::new(FileId(0), 0, 0);
    let again = eval::layout::lay_out(t, nowhere).unwrap();
    assert_eq!(again.as_deref(), Ok(t));
    t.to_string()
}

/// What `(print expr)` prints, without its newline, for an expr that gives
/// a string.
#[track_caller]
fn printed(expr: &str) -> String {
    let r = run_main(ITEMS, &format!("(print {expr})"));
    r.ok()
        .strip_suffix('\n')
        .expect("print ends its line")
        .to_string()
}

#[test]
fn numbers() {
    // #number_text, #float_text
    assert_eq!(text("5_u8"), "5");
    assert_eq!(text("-7"), "-7");
    assert_eq!(text("5_u256"), "5");
    assert_eq!(
        text("(Option.Some value = -170141183460469231731687303715884105728_i128)"),
        "(Option.Some [i128] value = -170141183460469231731687303715884105728)"
    );
    assert_eq!(text("(+ 0.1 0.2)"), "0.30000000000000004");
    assert_eq!(text("100000.0"), "100000.0");
    assert_eq!(text("0.00001"), "1e-05");
    assert_eq!(text("0.0001"), "0.0001");
    assert_eq!(text("10000000000000000.0"), "1e+16");
    assert_eq!(text("1000000000000000.0"), "1000000000000000.0");
    assert_eq!(text("-0.0"), "-0.0");
    assert_eq!(text("0.0"), "0.0");
    assert_eq!(text("(/ 1.0 0.0)"), "inf");
    assert_eq!(text("(/ -1.0 0.0)"), "-inf");
    assert_eq!(text("(/ 0.0 0.0)"), "nan");
    assert_eq!(text("0.1_f32"), "0.1");
}

#[test]
fn primitives() {
    // #value_text, #string_and_char_text
    assert_eq!(text("true"), "true");
    assert_eq!(text("()"), "()");
    assert_eq!(text("\"tab\\there \\u{E9}\""), "\"tab\\there é\"");
    assert_eq!(text("'\\x41'"), "'A'");
    assert_eq!(text("\"a\\\"b\\nc\\\\\""), "\"a\\\"b\\nc\\\\\"");
    assert_eq!(text("'\\''"), "'\\''");
    assert_eq!(text("\"\\x07\""), "\"\\u{7}\"");
}

#[test]
fn constructed_values() {
    // #constructed_value_text, #full_paths
    assert_eq!(text("(list [u8])"), "(list [u8])");
    assert_eq!(text("(list 1 2)"), "(list 1 2)");
    assert_eq!(text("(fill [3] 7_u8)"), "(array 7 7 7)");
    assert_eq!(text("(array [u8])"), "(array [u8])");
    assert_eq!(text("(try_as [u8] 300)"), "(Option.None [u8])");
    assert_eq!(text("(box 5)"), "(box 5)");
    assert_eq!(
        text("jane"),
        "(main::Employee name = \"jane\" age = 22 dept = \"unknown\" salary = 2.5)"
    );
    assert_eq!(text("(Option.Some 5)"), "(Option.Some [i32] value = 5)");
    assert_eq!(
        text("(Range 0 10)"),
        "(main::Range start = 0 stop = 10 step = 1)"
    );
    assert_eq!(
        text("(Couple [u8] [string] first = 1 second = \"one\")"),
        "(main::Couple [u8] [string] first = 1 second = \"one\")"
    );
    assert_eq!(
        text("(Result.Ok [u32] [string] value = 42)"),
        "(Result.Ok [u32] [string] value = 42)"
    );
    assert_eq!(
        text("(parse [u8] \"x\")"),
        "(Result.Error [u8] [ParseError]\n    error = (ParseError.Invalid at = 0))"
    );
}

#[test]
fn a_type_argument_has_one_pair_of_brackets() {
    // #constructed_value_text, #one_argument_per_bracket: code may write two
    assert_eq!(text("(list [[List u8]])"), "(list [List u8])");
    for (expr, want) in [
        ("(list [List u8])", "(list [List u8])"),
        ("(list [Option Point])", "(list [Option main::Point])"),
        ("(array [Array u8 3])", "(array [Array u8 3])"),
        ("(list [i32 -> i32])", "(list [i32 -> i32])"),
        ("(list [Unit])", "(list [Unit])"),
        (
            "(Option.Some (list 1))",
            "(Option.Some [List i32]\n    value = (list 1))",
        ),
        (
            "(Option.Some (fill [3] 7_u8))",
            "(Option.Some [Array u8 3]\n    value = (array 7 7 7))",
        ),
        (
            "(Option.None [[Pair u8 string]])",
            "(Option.None [Pair u8 string])",
        ),
        // a constructor as a value; its type's own brackets stay
        (
            "Option.Some [List i32]",
            "<fn Option.Some [List i32] [[List i32] -> [Option [List i32]]]>",
        ),
        (
            "Option.Some [u8 -> u8]",
            "<fn Option.Some [u8 -> u8] [[u8 -> u8] -> [Option [u8 -> u8]]]>",
        ),
        // a group that can hold several arguments keeps its own
        // (#function_text_form)
        (
            "{keep [List u8] (list 1_u8)}",
            "<fn main::keep::fetch [[List u8]] [-> [List u8]] |\n    x = (list 1)|>",
        ),
    ] {
        assert_eq!(text(expr), want, "{expr}");
    }
}

#[test]
fn value_arguments() {
    // #value_argument_text
    assert_eq!(
        text("(Dial [(+ 2 3)] reading = 1)"),
        "(main::Dial [5] reading = 1)"
    );
}

#[test]
fn fancy_strings() {
    // #fancy_string_text
    assert_eq!(text("`hi ${name}`"), "`hi ${name}`");
    assert_eq!(text("`a \\` b`"), "`a \\` b`");
}

#[test]
fn functions() {
    // #function_text_form, #function_path, #capture_text
    assert_eq!(
        text("{make_adder 1}"),
        "<fn main::make_adder::fn.0 [u32 -> u32] |x = 1|>"
    );
    assert_eq!(
        text("{add_to 1}"),
        "<fn main::add_to::add [u32 -> u32] |x = 1|>"
    );
    assert_eq!(
        text("{keep [u8] 5}"),
        "<fn main::keep::fetch [u8] [-> u8] |x = 5|>"
    );
    assert_eq!(
        text("{price 3 10}"),
        "<fn main::price::total [u32 -> u32] |base = 10 rate = 3|>"
    );
    // #define_fn_path
    assert_eq!(text("factorial"), "<fn main::factorial [u64 -> u64]>");
    // #text_describes_value, #builtin_function_text
    assert_eq!(
        text("sum_u32"),
        "<fn std::prelude::+ [u32] [u32 u32 -> u32]>"
    );
    assert_eq!(text("not"), "<fn not [bool -> bool]>");
    assert_eq!(
        text("Employee.dept"),
        "<fn main::Employee.dept [main::Employee -> string]>"
    );
    assert_eq!(text("Point"), "<fn main::Point [i32 i32 -> main::Point]>");
    assert_eq!(
        text("Option.Some [u8]"),
        "<fn Option.Some [u8] [u8 -> [Option u8]]>"
    );
    assert_eq!(
        text("Couple.first [u8] [string]"),
        "<fn main::Couple.first [u8] [string] [[main::Couple u8 string] -> u8]>"
    );
    // #shared_fields: of an enum too
    let shape = "(enum Shape Dot |x : u8| Line |y : i32 x : u8|)";
    let r = run_main(shape, "(debug Shape.x)");
    r.ok();
    assert_eq!(r.err, "<fn main::Shape.x [main::Shape -> u8]>\n");
    // #example_fn_path: a closure in main's own body
    assert_eq!(
        text("{fn |n : u8 -> u8| n}"),
        "<fn main::main::fn.0 [u8 -> u8]>"
    );
}

#[test]
fn layout() {
    // #no_line_width
    assert_eq!(
        text("(Option.Some [Point] value = (Point x = 1 y = 2))"),
        "(Option.Some [main::Point]\n    value = (main::Point x = 1 y = 2))"
    );
    assert_eq!(
        text("(list (box 1) (box 2))"),
        "(list\n    (box 1)\n    (box 2))"
    );
    // <fn ...> counts as a form
    assert_eq!(
        text("(list {make_adder 1})"),
        "(list\n    <fn main::make_adder::fn.0 [u32 -> u32] |x = 1|>)"
    );
    // #spread_fn_layout
    let r = run_main(
        ITEMS,
        "(do (let p = (Point x = 1 y = 2)) (debug {fn |-> i32| p.x}))",
    );
    r.ok();
    assert_eq!(
        r.err,
        "<fn main::main::fn.0 [-> i32] |\n    p = (main::Point x = 1 y = 2)|>\n"
    );
}

#[test]
fn every_text_reads_back_from_its_tokens() {
    // #canonical_layout: text() lays each text out again from its tokens
    assert_eq!(
        text("(list (/ -1.0 0.0) (/ 0.0 0.0) 0.00001)"),
        "(list -inf nan 1e-05)"
    );
    // a closure that captured a closure
    assert_eq!(
        text("{keep [[u32 -> u32]] {price 3 10}}"),
        "<fn main::keep::fetch [[u32 -> u32]] [-> [u32 -> u32]] |
    x = <fn main::price::total [u32 -> u32] |base = 10 rate = 3|>|>"
    );
    // a fn in a field's default (#default_fn_path)
    let items = "(struct S |run : [-> u8] = {fn |-> u8| 0}|)";
    let r = run_main(items, "(debug (S))");
    r.ok();
    let t = "(main::S\n    run = <fn main::S::run::=fn.0 [-> u8]>)";
    assert_eq!(r.err, format!("{t}\n"));
    let nowhere = Span::new(FileId(0), 0, 0);
    assert_eq!(eval::layout::lay_out(t, nowhere).unwrap(), Ok(t.into()));
    // functions named by operators
    assert_eq!(
        text("(list [[i32 i32 -> bool]] < [i32])"),
        "(list\n    <fn std::prelude::< [i32] [i32 i32 -> bool]>)"
    );
    assert_eq!(
        text("(list [[i32 i32 -> bool]] > [i32])"),
        "(list\n    <fn std::prelude::> [i32] [i32 i32 -> bool]>)"
    );
}

#[test]
fn canonical_and_canonical_of() {
    // #canonical_and_magic, #builtin_canonical_impls, #canonical_of_magic
    assert_eq!(printed("(canonical 5)"), "5");
    assert_eq!(printed("(canonical (list 1 2))"), "(list 1 2)");
    assert_eq!(printed("(canonical_of 5_u8)"), "5");
    assert_eq!(
        printed("(canonical_of (Size wide = 1))"),
        "(main::Size wide = 1)"
    );
}

#[test]
fn function_types_have_a_canonical_impl() {
    // #function_canonical_impl: canonical takes a function, and a function
    // type meets [Canonical T], in a call's bound and in an impl's
    assert_eq!(
        printed("(canonical factorial)"),
        "<fn main::factorial [u64 -> u64]>"
    );
    assert_eq!(
        printed("(canonical (list factorial))"),
        "(list\n    <fn main::factorial [u64 -> u64]>)"
    );
    let items = format!(
        "{ITEMS}(define show_some = {{fn [forall T with [Canonical T]] |x : T -> string| (canonical x)}})
        (define show_item = {{fn [forall T with [Canonical T]] |xs : [List T] -> string| (canonical xs)}})"
    );
    let r = run_main(
        &items,
        "(do (print (show_some sum_u32)) (print (show_item (list {add_to 1}))))",
    );
    assert_eq!(
        r.ok(),
        "<fn std::prelude::+ [u32] [u32 u32 -> u32]>\n(list\n    <fn main::add_to::add [u32 -> u32] |x = 1|>)\n"
    );
}

#[test]
fn debug_writes_to_standard_error() {
    // #debug, #magic_per_part
    let r = run_main(ITEMS, "(do (print \"out\") (debug (Size wide = 1)))");
    assert_eq!(r.ok(), "out\n");
    assert_eq!(r.err, "(main::Size wide = 1)\n");
    // #generic_canonical_text: the same text as anywhere
    let r = run_main(ITEMS, "(show_all [Size] (list (Size wide = 1)))");
    r.ok();
    assert_eq!(r.err, "(list\n    (main::Size wide = 1))\n");
}

#[test]
fn assert_eq_compares_text() {
    // #assert_eq
    assert_eq!(run_main(ITEMS, "(assert_eq 2 (+ 1 1))").ok(), "");
    // nan matches nan as text, and 0.0 is not -0.0 (#float_text)
    assert_eq!(
        run_main(ITEMS, "(assert_eq (/ 0.0 0.0) (/ 0.0 0.0))").ok(),
        ""
    );
    let r = run_main(ITEMS, "(assert_eq 0.0 -0.0)");
    r.panics("assertion");
    let r = run_main(ITEMS, "(assert_eq 1 2 \"math broke\")");
    r.panics("assertion");
    assert!(
        r.failure.as_deref().unwrap().ends_with(
            "panic (assertion): assertion failed: math broke\n--- left\n+++ right\n-1\n+2"
        ),
        "{:?}",
        r.failure
    );
    let r = run_main(
        ITEMS,
        "(assert_eq
            (Team name = \"core\" lead = (Hacker skill = \"locks\" salary = 1.0))
            (Team name = \"core\" lead = (Hacker skill = \"locks\" salary = 2.0))
            \"teams differ\")",
    );
    r.panics("assertion");
    assert!(
        r.failure.as_deref().unwrap().ends_with(
            "panic (assertion): assertion failed: teams differ
--- left
+++ right
 (main::Team
     name = \"core\"
-    lead = (main::Hacker skill = \"locks\" salary = 1.0))
+    lead = (main::Hacker skill = \"locks\" salary = 2.0))"
        ),
        "{:?}",
        r.failure
    );
}

#[test]
fn a_deep_value_is_written_or_runs_out_of_stack() {
    // #resource_panics: a value too deep to write panics; it never crashes
    let items = "(enum Chain Link |next : [Box Chain]| End)
        (define chain = {fn |n : u32 -> Chain|
            (loop |i : u32 = 0 c : Chain = (Chain.End) -> Chain|
                (if (== i n) c (recur i = (+ i 1_u32) c = (Chain.Link next = (box c)))))})";
    let r = run_main(items, "(debug (chain 1000))");
    r.ok();
    assert!(r.err.starts_with("(main::Chain.Link\n    next = (box\n"));
    let r = run_main(items, "(debug (chain 3000000))");
    r.panics("stack_overflow");
}

#[test]
fn methods() {
    // #method_text: a trait's method used as a value is its path, then the
    // trait's type arguments as one group; #example_fn_path: so is a closure
    // inside an impl's method
    let items = "(trait [Convert A B] convert : [A -> B])
        (trait [Later A B] later : [A -> [-> B]])
        (struct Meters |n : u32|)
        (impl [Convert Meters u32] convert = {fn |m : Meters -> u32| m.n})
        (impl [Later Meters u32] later = {fn |m : Meters -> [-> u32]| {fn |-> u32| m.n}})";
    let r = run_main(items, "(debug convert [Meters] [u32])");
    r.ok();
    assert_eq!(
        r.err,
        "<fn main::convert [main::Meters u32] [main::Meters -> u32]>\n"
    );
    let r = run_main(items, "(debug {later [Meters] [u32] (Meters n = 2)})");
    r.ok();
    assert_eq!(
        r.err,
        "<fn main::later::fn.0 [main::Meters u32] [-> u32] |\n    m = (main::Meters n = 2)|>\n"
    );
}

#[test]
fn a_methods_own_type_arguments_are_a_group() {
    // #method_text, #method_forall: after the trait's, in the method and in
    // a closure inside it, whether the impl or the trait gives the body
    let items = "(trait [Pick A]
            pick : [[forall (I : usize)] A -> usize]
            both = {fn [forall U] |a : A u : U -> [-> U]| {fn |-> U| u}})
        (impl [Pick u8] pick = {fn [forall (I : usize)] |_ : u8 -> usize| (value_of [I])})
        (trait [Late A] late : [[forall U] A U -> [-> U]])
        (impl [Late u8] late = {fn [forall U] |a : u8 u : U -> [-> U]| {fn |-> U| u}})";
    for (expr, want) in [
        ("pick [u8] [3]", "<fn main::pick [u8] [3] [u8 -> usize]>"),
        ("pick [u8] [4]", "<fn main::pick [u8] [4] [u8 -> usize]>"),
        (
            "both [u8] [i32]",
            "<fn main::both [u8] [i32] [u8 i32 -> [-> i32]]>",
        ),
        (
            "{both [u8] [i32] 1 2}",
            "<fn main::both::fn.0 [u8] [i32] [-> i32] |u = 2|>",
        ),
        (
            "{late [u8] [i32] 1 2}",
            "<fn main::late::fn.0 [u8] [i32] [-> i32] |u = 2|>",
        ),
    ] {
        let r = run_main(items, &format!("(debug {expr})"));
        r.ok();
        assert_eq!(r.err, format!("{want}\n"), "{expr}");
    }
}

#[test]
fn a_fn_in_a_generic_types_default_has_the_types_group() {
    // #function_text_form, #default_fn_path: a struct or enum with type
    // parameters is a generic on the path
    let two = "(struct [Two A B] |a : A b : B @ f : [-> i32] = {fn |-> i32| 1}|)
        (define swap = {fn [forall A B] |a : A b : B -> Unit|
            (do (let t = (Two b a)) (debug t.f))})";
    for (items, body, want) in [
        (
            "(struct [Tag T] |v : T @ f : [-> i32] = {fn |-> i32| 1}|)",
            "(debug {Tag.f (Tag 1_u8)})",
            "<fn main::Tag::f::=fn.0 [u8] [-> i32]>",
        ),
        (
            "(struct [Tag T] |v : T @ f : [-> i32] = {fn |-> i32| 1}|)",
            "(debug {Tag.f (Tag (list 1_u8))})",
            "<fn main::Tag::f::=fn.0 [[List u8]] [-> i32]>",
        ),
        // a value parameter is in the group too
        (
            "(struct [Flag (On : bool)] |n : u8 @ f : [-> bool] = {fn |-> bool| (value_of [On])}|)",
            "(debug {Flag.f (Flag [true] 1)})",
            "<fn main::Flag::f::=fn.0 [true] [-> bool]>",
        ),
        (
            "(enum [E T (Size : usize)]
                V |v : [Array T Size] @ f : [-> usize] = {fn go |-> usize| (value_of [Size])}|
                W)",
            "(match (E.V (array 1_u8 2_u8)) (E.V f = f ..) => (debug f) _ => ())",
            "<fn main::E::V::f::=go [u8 2] [-> usize]>",
        ),
        // so has a fn inside the default's fn
        (
            "(struct [In T] |v : T @ f : [-> [-> T]] = {fn |-> [-> T]| {fn |-> T| v}}|)",
            "(do (let i = (In 1_u8)) (debug {i.f}))",
            "<fn main::In::f::=fn.0::fn.0 [u8] [-> u8] |v = 1|>",
        ),
        // the group is the struct's, not that of the fn that builds it
        (
            two,
            "(swap 1_u8 true)",
            "<fn main::Two::f::=fn.0 [bool u8] [-> i32]>",
        ),
        // #generic_fn_text: a captured generic fn has it too
        (
            "(struct [L T] |v : T @ f : [-> T] = {do
                (let id = {fn same [forall U] |x : U -> U| x})
                {fn hold |-> T| (id v)}}|)",
            "(debug {L.f (L 1_u8)})",
            "<fn main::L::f::=hold [u8] [-> u8] |
    id = <fn main::L::f::=same [u8] [[forall U] U -> U]>
    v = 1|>",
        ),
        // a generic fn inside the default adds its group after the type's
        (
            "(struct [Copied T] |v : T @ f : [i32 -> i32] = {do
                (let id = {fn same [forall U] |x : U -> U| x})
                id [i32]}|)",
            "(debug {Copied.f (Copied 1_u8)})",
            "<fn main::Copied::f::=same [u8] [i32] [i32 -> i32]>",
        ),
        (
            "(struct [Direct T] |v : T @ f : [-> i32] =
                {{fn [forall U] |y : U -> [-> U]| {fn |-> U| y}} 7}|)",
            "(debug {Direct.f (Direct 1_u8)})",
            "<fn main::Direct::f::=fn.0::fn.0 [u8] [i32] [-> i32] |y = 7|>",
        ),
        // the default of a parameter, inside the default of a field
        (
            "(struct [Deep T] |v : T @ f : [-> i32] = {do
                (let k = {fn kk |g : [-> i32] = {fn |-> i32| 1} -> [-> i32]| g})
                {k}}|)",
            "(debug {Deep.f (Deep 1_u8)})",
            "<fn main::Deep::f::=kk::g::=fn.0 [u8] [-> i32]>",
        ),
        // a default that builds its own type at other arguments
        (
            "(struct [N T (Size : usize)] |x : T last : bool @ f : [-> usize] = {fn |-> usize|
                (do (if last () (debug {N.f (N [T] [3] x true)})) (value_of [Size]))}|)",
            "(do (let n = (N [u8] [4] 1 false)) (debug n.f) (n.f) ())",
            "<fn main::N::f::=fn.0 [u8 4] [-> usize] |last = false x = 1|>
<fn main::N::f::=fn.0 [u8 3] [-> usize] |last = true x = 1|>",
        ),
    ] {
        let r = run_main(items, body);
        r.ok();
        assert_eq!(r.err, format!("{want}\n"), "{body}");
    }
    // so two functions that do different things have different texts
    let items = "(struct [S T] |v : T @ f : [-> i32] = {fn |-> i32| (do (debug (list [T])) 1)}|)";
    let lets = "(let a = (S 1_u8)) (let b = (S true))";
    let r = run_main(items, &format!("(do {lets} (assert_eq a.f b.f))"));
    r.panics("assertion");
    let r = run_main(
        items,
        &format!("(do {lets} (debug a.f) (debug b.f) (print (to_string (+ (a.f) (b.f)))))"),
    );
    assert_eq!(r.ok(), "2\n");
    assert_eq!(
        r.err,
        "<fn main::S::f::=fn.0 [u8] [-> i32]>\n<fn main::S::f::=fn.0 [bool] [-> i32]>\n\
         (list [u8])\n(list [bool])\n"
    );
}

#[test]
fn a_default_that_is_a_fn_from_elsewhere_keeps_its_text() {
    // #text_describes_value: it was not made in the struct, so it has no
    // group for it
    for (items, body, want) in [
        (
            "(define helper = {fn |-> i32| 1})
            (struct [Named T] |v : T @ f : [-> i32] = helper|)",
            "(debug {Named.f (Named 1_u8)})",
            "<fn main::helper [-> i32]>",
        ),
        (
            "(define mk = {fn [forall U] |x : U -> [-> U]| {fn |-> U| x}})
            (struct [Made T] |v : T @ f : [-> T] = {mk v}|)",
            "(debug {Made.f (Made 1_u8)})",
            "<fn main::mk::fn.0 [u8] [-> u8] |x = 1|>",
        ),
    ] {
        let r = run_main(items, body);
        r.ok();
        assert_eq!(r.err, format!("{want}\n"), "{body}");
    }
}

#[test]
fn built_in_functions_have_no_path() {
    // #builtin_function_text: their type arguments are one group, so two
    // functions that differ only there have different text
    for (expr, want) in [
        ("not", "not [bool -> bool]"),
        ("and", "and [bool bool -> bool]"),
        ("box [u8]", "box [u8] [u8 -> [Box u8]]"),
        (
            "box [List u8]",
            "box [[List u8]] [[List u8] -> [Box [List u8]]]",
        ),
        ("fill [3] [u8]", "fill [3 u8] [u8 -> [Array u8 3]]"),
        ("at [1] [i32] [5]", "at [1 i32 5] [[Array i32 5] -> i32]"),
        ("at [2] [i32] [5]", "at [2 i32 5] [[Array i32 5] -> i32]"),
        ("value_of [4]", "value_of [4] [-> usize]"),
        ("value_of [true]", "value_of [true] [-> bool]"),
    ] {
        assert_eq!(text(expr), format!("<fn {want}>"), "{expr}");
    }
}

#[test]
fn prelude_methods_have_a_path() {
    // #method_text: whether the body is intrinsic or written in TSC
    for (expr, want) in [
        ("+ [u32]", "+ [u32] [u32 u32 -> u32]"),
        ("- [u32]", "- [u32] [u32 u32 -> u32]"),
        ("/ [f64]", "/ [f64] [f64 f64 -> f64]"),
        ("< [u8]", "< [u8] [u8 u8 -> bool]"),
        ("> [u8]", "> [u8] [u8 u8 -> bool]"),
        ("<= [u8]", "<= [u8] [u8 u8 -> bool]"),
        ("== [u8]", "== [u8] [u8 u8 -> bool]"),
        ("max [i32]", "max [i32] [i32 i32 -> i32]"),
        ("max [f64]", "max [f64] [f64 f64 -> f64]"),
        ("len [List i32]", "len [[List i32]] [[List i32] -> usize]"),
        (
            "len [Array i32 3]",
            "len [[Array i32 3]] [[Array i32 3] -> usize]",
        ),
        ("as [i64] [u8]", "as [i64 u8] [u8 -> i64]"),
        (
            "set [Array i32 3]",
            "set [[Array i32 3] i32] [[Array i32 3] usize i32 -> [Option [Array i32 3]]]",
        ),
        (
            "fold [List i32] [i32] [u64]",
            "fold [[List i32] i32] [u64] [[List i32] u64 [u64 i32 -> u64] -> u64]",
        ),
        (
            "fold [Array i32 3] [i32] [u64]",
            "fold [[Array i32 3] i32] [u64] [[Array i32 3] u64 [u64 i32 -> u64] -> u64]",
        ),
        // a function type's impl is built into the compiler
        (
            "canonical [u8 -> u8]",
            "canonical [[u8 -> u8]] [[u8 -> u8] -> string]",
        ),
        ("canonical [u8]", "canonical [u8] [u8 -> string]"),
    ] {
        assert_eq!(text(expr), format!("<fn std::prelude::{want}>"), "{expr}");
    }
    // a program's own impl of a prelude trait
    let items = "(struct Vec2 |x : i32|)
        (impl [Add Vec2] + = {fn |a : Vec2 b : Vec2 -> Vec2| a})";
    let r = run_main(items, "(debug + [Vec2])");
    r.ok();
    assert_eq!(
        r.err,
        "<fn std::prelude::+ [main::Vec2] [main::Vec2 main::Vec2 -> main::Vec2]>\n"
    );
}

/// The type of a function that takes a generic one, whose type parameter has
/// this name.
fn takes_generic(name: &str) -> String {
    format!("[[[forall {name}] {name} -> {name}] -> u8]")
}

/// `text` with each `X[A]` written out by [`takes_generic`], for any name.
fn with_types(text: &str) -> String {
    let mut parts = text.split("X[");
    let mut out = parts.next().unwrap_or_default().to_string();
    for p in parts {
        let (name, rest) = p.split_once(']').expect("X[ is closed");
        out.push_str(&takes_generic(name));
        out.push_str(rest);
    }
    out
}

#[test]
fn a_functions_type_has_its_own_names() {
    // #text_describes_value: the names that its fn literal gives the type
    // parameters inside its type, or its declaration, not those of the place
    // it was reached through
    let items = "(define show = {fn |f : X[Z] -> Unit| (debug f)})
        (define ann : X[A] = {fn |_ : [[forall U] U -> U] -> u8| 1})
        (define again : X[B] = ann)
        (define give = {fn |-> X[A]| {fn |_ : [[forall U] U -> U] -> u8| 1}})
        (struct S |run : X[A]|)
        (define show_new = {fn |f : [X[Z] -> S] -> Unit| (debug f)})
        (define show_run = {fn |f : [S -> X[Z]] -> Unit| (debug f)})
        (define show_box = {fn |f : [X[Z] -> [Box X[Z]]] -> Unit| (debug f)})
        (define show_len = {fn |f : [[List X[Z]] -> usize] -> Unit| (debug f)})
        (define sized : [[[forall (M : usize)] [Array u8 M] -> u8] -> u8] =
            {fn |_ : [[forall (N : usize)] [Array u8 N] -> u8] -> u8| 1})
        (define deep : [X[A] -> u8] = {fn |_ : X[U] -> u8| 1})
        (define bounded : [[[forall A with [Canonical A]] A -> string] -> u8] =
            {fn |_ : [[forall U with [Canonical U]] U -> string] -> u8| 1})
        (define poly = {fn [forall T] |x : T -> [[[forall A] A T -> A] -> u8]|
            {fn |_ : [[forall U] U T -> U] -> u8| (do (let _ = x) 1)}})";
    for (body, want) in [
        // passed to a parameter
        (
            "(do (let f = {fn |g : [[forall U] U -> U] -> u8| 1_u8}) (debug f) (show f))",
            "<fn main::main::fn.0 X[U]>\n<fn main::main::fn.0 X[U]>",
        ),
        // a define's or a let's annotation
        ("(debug ann)", "<fn main::ann X[U]>"),
        ("(debug again)", "<fn main::ann X[U]>"),
        ("(show ann)", "<fn main::ann X[U]>"),
        (
            "(do (let f : X[A] = {fn |_ : [[forall U] U -> U] -> u8| 1}) (debug f))",
            "<fn main::main::fn.0 X[U]>",
        ),
        // an output, a field, a list's items
        ("(debug {give})", "<fn main::give::fn.0 X[U]>"),
        (
            "(debug (S run = ann))",
            "(main::S\n    run = <fn main::ann X[U]>)",
        ),
        (
            "(debug (list ann {give}))",
            "(list\n    <fn main::ann X[U]>\n    <fn main::give::fn.0 X[U]>)",
        ),
        // a capture
        (
            "(do (let f : X[A] = {fn |_ : [[forall U] U -> U] -> u8| 1})
                (debug {fn |-> Unit| (show f)}))",
            "<fn main::main::fn.1 [-> Unit] |\n    f = <fn main::main::fn.0 X[U]>|>",
        ),
        // a constructor, an accessor, a built-in and an intrinsic method
        // have the names of their declaration
        ("(show_new S)", "<fn main::S [X[A] -> main::S]>"),
        ("(show_run S.run)", "<fn main::S.run [main::S -> X[A]]>"),
        (
            "(show_box box [X[A]])",
            "<fn box [X[A]] [X[A] -> [Box X[A]]]>",
        ),
        (
            "(show_len len [List X[A]])",
            "<fn std::prelude::len [[List X[A]]] [[List X[A]] -> usize]>",
        ),
        // value parameters, a generic type further inside, and bounds
        (
            "(debug sized)",
            "<fn main::sized [[[forall (N : usize)] [Array u8 N] -> u8] -> u8]>",
        ),
        ("(debug deep)", "<fn main::deep [X[U] -> u8]>"),
        (
            "(debug bounded)",
            "<fn main::bounded [[[forall U with [Canonical U]] U -> string] -> u8]>",
        ),
        // in a copy of a generic fn, a define's or a let's
        (
            "(debug {poly [u8] 1})",
            "<fn main::poly::fn.0 [u8] [[[forall U] U u8 -> U] -> u8] |x = 1|>",
        ),
        (
            "(do (let gen = {fn [forall T] |x : T _ : [[forall U] U T -> U] -> T| x})
                (let cp : [u8 [[forall A] A u8 -> A] -> u8] = gen [u8])
                (debug cp))",
            "<fn main::main::fn.0 [u8] [u8 [[forall U] U u8 -> U] -> u8]>",
        ),
    ] {
        let r = run_main(&with_types(items), &with_types(body));
        r.ok();
        assert_eq!(r.err, format!("{}\n", with_types(want)), "{body}");
    }
    // so it is one function wherever it comes from
    run_main(&with_types(items), "(assert_eq ann again)").ok();
}

#[test]
fn a_shared_fields_accessor_has_the_first_variants_names() {
    // #text_describes_value, #shared_fields: each variant declares the field,
    // and may name the type parameters inside its type otherwise
    let show = "(define show = {fn |f : [E -> X[Z]] -> Unit| (debug f)})";
    for (variants, name) in [
        ("P |run : X[A]| Q |run : X[B]|", "A"),
        ("Q |run : X[B]| P |run : X[A]|", "B"),
        ("P |n : u8 run : X[A]| Q |run : X[B]| R |run : X[C]|", "A"),
    ] {
        let items = with_types(&format!("(enum E {variants}) {show}"));
        let want = with_types(&format!("<fn main::E.run [main::E -> X[{name}]]>\n"));
        for body in ["(debug E.run)", "(show E.run)"] {
            let r = run_main(&items, body);
            r.ok();
            assert_eq!(r.err, want, "{variants}: {body}");
        }
    }
}

#[test]
fn a_methods_type_has_the_names_of_its_fn() {
    // #text_describes_value, #method_text: the names of the fn literal that
    // runs, by the method's name and by the fn's own
    let items = "(trait [Mk T]
            mk : [T -> X[A]]
            other = {fn |x : T -> X[W]| {mk x}})
        (impl [Mk u8] mk = {fn me |x : u8 -> X[U]|
            {do (debug me) {fn |_ : [[forall V] V -> V] -> u8| x}}})";
    let r = run_main(
        &with_types(items),
        "(do (debug mk [u8]) (debug {mk 1_u8}) (debug other [u8]))",
    );
    r.ok();
    let want = "<fn main::mk [u8] [u8 -> X[U]]>
<fn main::mk [u8] [u8 -> X[U]]>
<fn main::mk::fn.0 [u8] X[V] |x = 1|>
<fn main::other [u8] [u8 -> X[W]]>
";
    assert_eq!(r.err, with_types(want));
}

#[test]
fn a_programs_impl_writes_a_function_with_its_own_names() {
    // #magic_per_part, #text_describes_value
    let items = "(define ann : X[A] = {fn |_ : [[forall U] U -> U] -> u8| 1})
        (define again : X[B] = ann)
        (struct [W T] |v : T n : u8|)
        (impl [forall T with [Canonical T]] [Canonical [W T]]
            canonical = {fn |w : [W T] -> string| (canonical w.v)})";
    let r = run_main(
        &with_types(items),
        "(print (canonical (W v = again n = 1)))",
    );
    assert_eq!(r.ok(), with_types("<fn main::ann X[U]>\n"));
}

// ---- a program's own Canonical impls (#canonical_and_magic) ----

/// The spec's Ratio (`#canonical_of`), and an impl that returns words with
/// no form around them.
const IMPLS: &str = "
(struct Ratio |num : i32 den : i32|)
(define gcd = {fn |a : i32 b : i32 -> i32| (if (== b 0) a (gcd b (% a b)))})
(impl [Canonical Ratio]
    canonical = {fn |r : Ratio -> string| (do
        (let g = (gcd r.num r.den))
        (canonical_of (Ratio num = (/ r.num g) den = (/ r.den g))))})
(struct Half |n : i32|)
(impl [Canonical Half] canonical = {fn |h : Half -> string| \"1/2\"})
(define half : Half = (Half n = 1))
(define two : Ratio = (Ratio num = 2 den = 4))
(struct Size |wide : i32|)
(define size : Size = (Size wide = 1))
(struct Mix |name : string ratio : Ratio|)
(enum Shape Dot |at : Ratio| Empty)
(enum Tree Leaf |r : Ratio| Node |left : [Box Tree] right : [Box Tree]|)
(struct [Crate T] |item : T|)
(struct [Holds T] |inner : T|)
(impl [forall T with [Canonical T]] [Canonical [Holds T]]
    canonical = {fn |w : [Holds T] -> string| (+ \"holds \" (canonical w.inner))})
(define show_all = {fn [forall T] |xs : [List T] -> Unit| (debug xs)})
(define show_some = {fn [forall T with [Canonical T]] |xs : [List T] -> Unit| (debug xs)})
(define shown = {fn [forall T with [Canonical T]] |x : T -> string| (canonical x)})
(define keep = {fn [forall T] |x : T -> [-> T]| {fn fetch |-> T| x}})
";

/// What `body` writes with debug, run as main's body after [`IMPLS`].
#[track_caller]
fn debugged(body: &str) -> String {
    let r = run_main(IMPLS, body);
    r.ok();
    r.err
}

#[test]
fn a_programs_impl_writes_its_type() {
    // #canonical_of_magic, #canonical_of_purpose
    let half = "(main::Ratio num = 1 den = 2)";
    let r = run_main(
        IMPLS,
        "(do (debug two) (print (canonical two)) (print (canonical_of two)) (print (shown two)))",
    );
    assert_eq!(
        r.ok(),
        format!("{half}\n(main::Ratio num = 2 den = 4)\n{half}\n")
    );
    assert_eq!(r.err, format!("{half}\n"));
    // #generic_canonical_text: the same text in a generic body, with a
    // bound or without one
    for show in ["show_all", "show_some"] {
        assert_eq!(
            debugged(&format!("({show} [Ratio] (list two))")),
            format!("(list\n    {half})\n")
        );
    }
    assert_eq!(
        debugged("(show_all [Size] (list size))"),
        "(list\n    (main::Size wide = 1))\n"
    );
}

#[test]
fn a_part_is_written_by_its_own_impl() {
    // #magic_per_part, #builtin_canonical_impls: in magic, in a built-in
    // impl, and in a container whose type arguments lack impls
    let half = "(main::Ratio num = 1 den = 2)";
    for (expr, want) in [
        (
            "(Mix name = \"m\" ratio = two)",
            format!("(main::Mix\n    name = \"m\"\n    ratio = {half})"),
        ),
        (
            "(Shape.Dot at = two)",
            format!("(main::Shape.Dot\n    at = {half})"),
        ),
        ("(list two)", format!("(list\n    {half})")),
        ("(array two)", format!("(array\n    {half})")),
        ("(box two)", format!("(box\n    {half})")),
        (
            "(Option.Some two)",
            format!("(Option.Some [main::Ratio]\n    value = {half})"),
        ),
        (
            "(Result.Error [Size] [Ratio] error = two)",
            format!("(Result.Error [main::Size] [main::Ratio]\n    error = {half})"),
        ),
        (
            "(Pair first = size second = two)",
            format!(
                "(Pair [main::Size] [main::Ratio]\n    first = (main::Size wide = 1)\n    second = {half})"
            ),
        ),
        (
            "(list (list two))",
            format!("(list\n    (list\n        {half}))"),
        ),
        (
            "(Crate [Ratio] item = two)",
            format!("(main::Crate [main::Ratio]\n    item = {half})"),
        ),
        (
            "(Tree.Node left = (box (Tree.Leaf r = two)) right = (box (Tree.Leaf r = two)))",
            format!(
                "(main::Tree.Node\n    left = (box\n        (main::Tree.Leaf\n            r = {half}))\n    \
                 right = (box\n        (main::Tree.Leaf\n            r = {half})))"
            ),
        ),
    ] {
        assert_eq!(debugged(&format!("(debug {expr})")), format!("{want}\n"));
        // canonical_of ignores the value's own impl only (#canonical_of_magic)
        let r = run_main(IMPLS, &format!("(print (canonical_of {expr}))"));
        assert_eq!(r.ok(), format!("{want}\n"));
    }
}

#[test]
fn a_parts_own_type_may_be_the_values() {
    // #canonical_of_magic: canonical_of on a Tree ignores the impl for the
    // whole value, and uses it for the trees inside
    let items = "(enum Tree Leaf Node |left : [Box Tree]|)
        (impl [Canonical Tree] canonical = {fn |t : Tree -> string| \"tree\"})";
    let r = run_main(
        items,
        "(do (let t = (Tree.Node left = (box (Tree.Leaf))))
            (debug t) (print (canonical_of t)))",
    );
    assert_eq!(r.ok(), "(main::Tree.Node\n    left = (box tree))\n");
    assert_eq!(r.err, "tree\n");
}

#[test]
fn a_generic_impl_needs_its_bounds() {
    // #builtin_canonical_impls: with no impl for its type argument, a
    // generic impl is no impl, and the parts still use theirs
    assert_eq!(
        debugged("(debug (Holds [Ratio] inner = two))"),
        "holds (main::Ratio num = 1 den = 2)\n"
    );
    assert_eq!(
        debugged("(debug (Holds [Size] inner = size))"),
        "(main::Holds [main::Size]\n    inner = (main::Size wide = 1))\n"
    );
    assert_eq!(
        debugged("(debug (Holds [[Pair Half Size]] inner = (Pair first = half second = size)))"),
        "(main::Holds [Pair main::Half main::Size]
    inner = (Pair [main::Half] [main::Size]
        first = 1 / 2
        second = (main::Size wide = 1)))\n"
    );
    // a function type has an impl (#function_canonical_impl)
    assert_eq!(
        debugged("(debug (Holds [[i32 i32 -> i32]] inner = gcd))"),
        "holds <fn main::gcd [i32 i32 -> i32]>\n"
    );
}

#[test]
fn a_part_has_the_impl_whose_bounds_hold() {
    // #several_headers_match, #magic_per_part, #generic_canonical_text:
    // both headers match a [W Size], and Size has no impl
    let generic = "(impl [forall T with [Canonical T]] [Canonical [W T]]
        canonical = {fn |w : [W T] -> string| \"generic\"})\n";
    let own = "(impl [Canonical [W Size]]
        canonical = {fn |w : [W Size] -> string| \"its own\"})\n";
    for impls in [[generic, own], [own, generic]] {
        let items = format!(
            "(struct Size |n : i32|)
             (struct [W T] |inner : T|)
             {}
             (define show = {{fn [forall T] |x : T -> Unit| (debug (W inner = x))}})
             (define some = {{fn [forall T with [Canonical [W T]]] |x : T -> string|
                 (canonical (W inner = x))}})",
            impls.concat()
        );
        for (body, err) in [
            ("(debug (W inner = (Size n = 1)))", "its own\n"),
            ("(debug (W inner = 1))", "generic\n"),
            (
                "(debug (list (W inner = (Size n = 1))))",
                "(list its own)\n",
            ),
            ("(show (Size n = 1))", "its own\n"),
            ("(show 1)", "generic\n"),
        ] {
            let r = run_main(&items, body);
            r.ok();
            assert_eq!(r.err, err, "{body}");
        }
        for body in [
            "(print (canonical (W inner = (Size n = 1))))",
            "(print (some (Size n = 1)))",
        ] {
            assert_eq!(run_main(&items, body).ok(), "its own\n", "{body}");
        }
    }
}

#[test]
fn a_part_has_its_own_impl_when_a_goal_repeats() {
    // #goal_stack, #magic_per_part: the goal of the impl on the cycle
    // repeats, and the other one still writes the part
    let own = "(impl [Canonical [Crate Size]]
        canonical = {fn |c : [Crate Size] -> string| \"its own\"})\n";
    let cycle = "(impl [forall T with [Pong [Crate T]]] [Canonical [Crate T]]
        canonical = {fn |c : [Crate T] -> string| \"cycle\"})\n";
    let magic = "(main::Crate [main::Size]\n    item = (main::Size n = 1))\n";
    for (impls, whole, part) in [
        ([cycle, own], "its own\n", "(list its own)\n"),
        ([own, cycle], "its own\n", "(list its own)\n"),
        // with no impl left it is magic (#magic)
        (
            [cycle, ""],
            magic,
            "(list\n    (main::Crate [main::Size]\n        item = (main::Size n = 1)))\n",
        ),
    ] {
        let items = format!(
            "(struct [Crate T] |item : T|)
             (struct Size |n : i32|)
             (trait [Pong T] pong : [T -> string])
             {}
             (impl [forall T with [Canonical [Crate T]] [Canonical T]] [Pong [Crate T]]
                 pong = {{fn |c : [Crate T] -> string| \"cycle\"}})",
            impls.concat()
        );
        for (body, err) in [
            ("(debug (Crate item = (Size n = 1)))", whole),
            ("(debug (list (Crate item = (Size n = 1))))", part),
        ] {
            let r = run_main(&items, body);
            r.ok();
            assert_eq!(r.err, err, "{body}");
        }
    }
}

#[test]
fn a_part_has_the_impl_whose_bounds_name_its_output() {
    // #several_headers_match, #lookup_by_inputs, #magic_per_part
    let number = "(impl [forall T with [Open T i32]] [Canonical [W T]]
        canonical = {fn |w : [W T] -> string| (to_string (+ 1 (open w.inner)))})\n";
    let text = "(impl [forall T with [Open T string]] [Canonical [W T]]
        canonical = {fn |w : [W T] -> string| (open w.inner)})\n";
    for impls in [[number, text], [text, number]] {
        let items = format!(
            "(struct [W T] |inner : T|)
             (trait [Open T Out] given T open : [T -> Out])
             (impl [Open u8 string] open = {{fn |x : u8 -> string| \"opened\"}})
             (impl [Open i32 i32] open = {{fn |x : i32 -> i32| (+ x 1)}})
             (impl [Open bool bool] open = {{fn |x : bool -> bool| x}})
             {}",
            impls.concat()
        );
        for (body, err) in [
            ("(debug (W inner = 1_u8))", "opened\n"),
            ("(debug (W inner = 1))", "3\n"),
            // neither bound holds, so it is magic
            (
                "(debug (W inner = true))",
                "(main::W [bool] inner = true)\n",
            ),
        ] {
            let r = run_main(&items, body);
            r.ok();
            assert_eq!(r.err, err, "{body}");
        }
    }
}

#[test]
fn an_impl_writes_a_type_that_holds_never() {
    // #magic_per_part, #lookup_by_inputs: the header [W T] matches [W Never]
    let items = "(struct [W T] |items : [List T]|)
        (impl [forall T] [Canonical [W T]] canonical = {fn |w : [W T] -> string| \"its own\"})";
    for body in [
        "(debug (W items = (list 1)))",
        "(debug (W [Never] items = (list [Never])))",
    ] {
        let r = run_main(items, body);
        r.ok();
        assert_eq!(r.err, "its own\n", "{body}");
    }
}

#[test]
fn an_impl_may_be_reached_only_from_another() {
    // #magic_per_part: Outer's impl takes the text of an Inner, which no
    // other code does
    let items = "(struct Inner |n : i32|)
        (impl [Canonical Inner] canonical = {fn |i : Inner -> string| \"inner\"})
        (struct Outer |n : i32|)
        (impl [Canonical Outer]
            canonical = {fn |o : Outer -> string| (canonical_of (list (Inner n = o.n)))})";
    let r = run_main(items, "(debug (Outer n = 1))");
    r.ok();
    assert_eq!(r.err, "(list inner)\n");
}

#[test]
fn a_captured_value_is_written_by_its_own_impl() {
    // #capture_text: the function's type does not name the capture's
    let half = "(main::Ratio num = 1 den = 2)";
    let items = format!(
        "{IMPLS}
        (define made = {{fn |r : Ratio -> [-> i32]| {{fn num |-> i32| r.num}}}})
        (struct Holder |run : [-> i32]|)"
    );
    let captured = format!("<fn main::made::num [-> i32] |\n    r = {half}|>");
    for (body, want) in [
        (
            "(do (let r = two) (debug {fn |-> i32| r.num}))",
            format!("<fn main::main::fn.0 [-> i32] |\n    r = {half}|>"),
        ),
        ("(debug {made two})", captured.clone()),
        (
            "(debug (Holder run = {made two}))",
            format!(
                "(main::Holder\n    run = {})",
                captured.replace('\n', "\n    ")
            ),
        ),
        (
            "(debug {keep [[-> i32]] {made two}})",
            format!(
                "<fn main::keep::fetch [[-> i32]] [-> [-> i32]] |\n    x = {}|>",
                captured.replace('\n', "\n    ")
            ),
        ),
        (
            "(debug {keep [Ratio] two})",
            format!("<fn main::keep::fetch [main::Ratio] [-> main::Ratio] |\n    x = {half}|>"),
        ),
        (
            "(do (let r = two)
                (let pick = {fn [forall T] |x : T -> i32| r.num})
                (debug pick [u8]))",
            format!("<fn main::main::fn.0 [u8] [u8 -> i32] |\n    r = {half}|>"),
        ),
    ] {
        let r = run_main(&items, body);
        r.ok();
        assert_eq!(r.err, format!("{want}\n"), "{body}");
    }
}

#[test]
fn a_functions_bounds_are_written_as_its_literal_lists_them() {
    // #text_describes_value, #forall_bounds: not as the place that it was
    // reached through does. What it captured has its own impl's text all the
    // same (#text_dependencies)
    let items = format!(
        "{IMPLS}
        (trait [Aa T] aa : [T -> u8])
        (trait [Bb T] bb : [T -> u8])
        (impl [Aa u8] aa = {{fn |x : u8 -> u8| 1}})
        (impl [Bb u8] bb = {{fn |x : u8 -> u8| 2}})
        (type Ab = [[forall T with [Aa T] [Bb T]] T -> u8])
        (type Ba = [[forall U with [Bb U] [Aa U] [Bb U]] U -> u8])
        (struct S |f : [Ba -> u8]|)
        (enum E A |f : [Ab -> u8]| B |f : [Ba -> u8]|)
        (define held = {{fn [forall T] |x : T -> [-> T]| {{fn |-> T| x}}}})
        (struct [W T] |x : T|)
        (impl [forall T] [Canonical [W T]] canonical = {{fn |w : [W T] -> string| \"w!\"}})"
    );
    let of =
        |bounds: &str, name: &str| format!("[[[forall {name} with {bounds}] {name} -> u8] -> u8]");
    let one = of("[main::Aa T] [main::Bb T]", "T");
    let two = of("[main::Bb U] [main::Aa U] [main::Bb U]", "U");
    let written = format!("<fn main::main::fn.0 {one} |r = w!|>");
    let make = "(let r = (W x = 1_u8)) (let k : [Ba -> u8] = {fn |g : Ab -> u8| (do r 1)})";
    for (body, want) in [
        (format!("(do {make} (debug k))"), written.clone()),
        (
            format!("(do {make} (debug (list k)))"),
            format!("(list\n    {written})"),
        ),
        (
            format!("(do {make} (debug (S f = k)))"),
            format!("(main::S\n    f = {written})"),
        ),
        // a field, whose first variant declares it so
        (
            "(debug E.f)".into(),
            format!("<fn main::E.f [main::E -> {one}]>"),
        ),
        // a captured generic fn, not as its annotation has it
        (
            "(do (let c : Ba = {fn [forall T with [Aa T] [Bb T]] |x : T -> u8| (aa x)})
                (debug {fn |-> u8| (c 1_u8)}))"
                .into(),
            "<fn main::main::fn.1 [-> u8] |
    c = <fn main::main::fn.0 [[forall T with [main::Aa T] [main::Bb T]] T -> u8]>|>"
                .into(),
        ),
        // the value of a type argument, which was given as a Ba
        (
            format!("(do {make} (debug {{held [[W [Ba -> u8]]] (W [[Ab -> u8]] x = k)}}))"),
            format!("<fn main::held::fn.0 [[main::W {two}]] [-> [main::W {two}]] |x = w!|>"),
        ),
    ] {
        let r = run_main(&items, &body);
        r.ok();
        assert_eq!(r.err, format!("{want}\n"), "{body}");
    }
}

#[test]
fn an_implied_bound_is_written_where_the_literal_has_it() {
    // #text_describes_value, #forall_bounds, #text_dependencies: as above
    let items = format!(
        "{IMPLS}
        (trait [Aa T] aa : [T -> u8])
        (trait [Sub T] with [Aa T])
        (type Sa = [[forall T with [Sub T]] T -> u8])
        (type As = [[forall U with [Aa U] [Sub U]] U -> u8])
        (enum E A |f : [As -> u8]| B |f : [Sa -> u8]|)
        (struct [W T] |x : T|)
        (impl [forall T] [Canonical [W T]] canonical = {{fn |w : [W T] -> string| \"w!\"}})"
    );
    let one = "[[[forall T with [main::Sub T]] T -> u8] -> u8]";
    let two = "[[[forall U with [main::Aa U] [main::Sub U]] U -> u8] -> u8]";
    let make = "(let r = (W x = 1_u8)) (let k : [As -> u8] = {fn |g : Sa -> u8| (do r 1)})";
    for (body, want) in [
        (
            format!("(do {make} (debug k))"),
            format!("<fn main::main::fn.0 {one} |r = w!|>"),
        ),
        (
            "(debug E.f)".into(),
            format!("<fn main::E.f [main::E -> {two}]>"),
        ),
    ] {
        let r = run_main(&items, &body);
        r.ok();
        assert_eq!(r.err, format!("{want}\n"), "{body}");
    }
}

#[test]
fn a_captured_generic_fn_is_written() {
    // #generic_fn_text, #capture_text
    let items = format!(
        "{IMPLS}
        (trait [Area T] area : [T -> u32])
        (impl [Area u8] area = {{fn |x : u8 -> u32| 1_u32}})
        (trait [Later A] later : [[forall U] A U -> [-> U]])
        (impl [forall T] [Later [List T]]
            later = {{fn go [forall U] |a : [List T] u : U -> [-> U]| {{fn |-> U| ({{go a u}})}}}})
        (struct Holder |run : [-> i32]|)
        (define outer = {{fn [forall T] |x : T -> [-> T]| {{do
            (let pick = {{fn [forall U] |u : U y : T -> T| x}})
            {{fn use |-> T| (pick [u8] 1 x)}}}}}})
        (define again = {{fn go [forall T] |x : T n : u32 -> [-> T]|
            {{fn |-> T| ({{go x n}})}}}})
        (define top = {{fn [forall T] |x : T -> T| x}})"
    );
    let id = "(let id = {fn [forall T] |x : T -> T| x})";
    let todays = "<fn main::main::fn.1 [u8 -> u8] |
    id = <fn main::main::fn.0 [[forall T] T -> T]>|>";
    for (body, want) in [
        (
            format!("(do {id} (debug {{fn |n : u8 -> u8| (id [u8] n)}}))"),
            todays,
        ),
        // whatever types its uses are at, and whether they run or not
        (
            format!(
                "(do {id} (debug {{fn |n : u8 -> u8|
                    (if false (id [u8] n) (do (id [bool] true) n))}}))"
            ),
            todays,
        ),
        (
            format!("(do {id} (debug (list {{fn |n : u8 -> u8| (id [u8] n)}})))"),
            "(list
    <fn main::main::fn.1 [u8 -> u8] |
        id = <fn main::main::fn.0 [[forall T] T -> T]>|>)",
        ),
        // it captured another
        (
            format!(
                "(do {id}
                    (let twice = {{fn [forall U] |x : U -> U| (id [U] (id [U] x))}})
                    (debug {{fn |n : u8 -> u8| (twice [u8] n)}}))"
            ),
            "<fn main::main::fn.2 [u8 -> u8] |
    twice = <fn main::main::fn.1 [[forall U] U -> U] |
        id = <fn main::main::fn.0 [[forall T] T -> T]>|>|>",
        ),
        // it captured a value with an impl (#text_dependencies)
        (
            "(do (let r = two)
                (let pick = {fn [forall T] |x : T -> i32| r.num})
                (debug (Holder run = {fn |-> i32| (pick [u8] 1)})))"
                .into(),
            "(main::Holder
    run = <fn main::main::fn.1 [-> i32] |
        pick = <fn main::main::fn.0 [[forall T] T -> i32] |
            r = (main::Ratio num = 1 den = 2)|>|>)",
        ),
        // value parameters with their kind, and bounds (#forall_bounds)
        (
            "(do
                (let grow = {fn [forall (N : usize) T with [Area T] [Canonical T]]
                    |x : T xs : [Array u8 N] -> [Array u8 (+ N 1)]| (fill [(+ N 1)] 0_u8)})
                (debug {fn |-> [Array u8 3]| (grow [2] [u8] 1_u8 (array 1_u8 2_u8))}))"
                .into(),
            "<fn main::main::fn.1 [-> [Array u8 3]] |
    grow = <fn main::main::fn.0 [[forall (N : usize) T with [main::Area T] [Canonical T]] T [Array u8 N] -> [Array u8 (+ 1 N)]]>|>",
        ),
        // made inside a generic fn, and in a copy of a generic let
        (
            "(debug {outer [i32] 5})".into(),
            "<fn main::outer::use [i32] [-> i32] |
    pick = <fn main::outer::fn.0 [i32] [[forall U] U i32 -> i32] |x = 5|>
    x = 5|>",
        ),
        (
            "(do
                (let make = {fn [forall T] |x : T -> [-> T]| {do
                    (let inner = {fn [forall U] |u : U y : T -> T| y})
                    {fn use |-> T| (inner [bool] true x)}}})
                (debug {make [u8] 5}))"
                .into(),
            "<fn main::main::fn.0::use [u8] [-> u8] |
    inner = <fn main::main::fn.0::fn.0 [u8] [[forall U] U u8 -> u8]>
    x = 5|>",
        ),
        // a generic fn's own name (#fn_name_per_call): a define's, a let's,
        // which has its captures, and a method's
        (
            "(debug {again [u8] 1 2_u32})".into(),
            "<fn main::again::fn.0 [u8] [-> u8] |
    go = <fn main::again [[forall T] T u32 -> [-> T]]>
    n = 2
    x = 1|>",
        ),
        (
            "(do (let r = two)
                (let again = {fn go [forall T] |x : T n : i32 -> [-> T]|
                    {fn |-> T| ({go x (+ n r.num)})}})
                (debug {again [u8] 1 2}))"
                .into(),
            "<fn main::main::go::fn.0 [u8] [-> u8] |
    go = <fn main::main::go [[forall T] T i32 -> [-> T]] |
        r = (main::Ratio num = 1 den = 2)|>
    n = 2
    r = (main::Ratio num = 1 den = 2)
    x = 1|>",
        ),
        // the names are its author's, whatever a let's annotation calls them,
        // and its own name has the same ones
        (
            "(do
                (let id : [[forall T] T u32 -> [-> T]] = {fn go [forall U] |x : U n : u32 -> [-> U]|
                    {fn |-> U| ({go x n})}})
                (debug {fn |n : u8 -> [-> u8]| {id [u8] n 1}}))"
                .into(),
            "<fn main::main::fn.0 [u8 -> [-> u8]] |
    id = <fn main::main::go [[forall U] U u32 -> [-> U]]>|>",
        ),
        (
            "(do
                (let id : [[forall T] T u32 -> [-> T]] = {fn go [forall U] |x : U n : u32 -> [-> U]|
                    {fn |-> U| ({go x n})}})
                (debug {id [u8] 1 2}))"
                .into(),
            "<fn main::main::go::fn.0 [u8] [-> u8] |
    go = <fn main::main::go [[forall U] U u32 -> [-> U]]>
    n = 2
    x = 1|>",
        ),
        (
            "(do
                (let first : [[forall A (M : usize) with [Area A] [Canonical A]] A [Array u8 M] -> A] =
                    {fn [forall T (N : usize) with [Area T] [Canonical T]]
                        |x : T xs : [Array u8 N] -> T| x})
                (debug {fn |n : u8 -> u8| (first n (array 1_u8 2_u8))}))"
                .into(),
            "<fn main::main::fn.1 [u8 -> u8] |
    first = <fn main::main::fn.0 [[forall T (N : usize) with [main::Area T] [Canonical T]] T [Array u8 N] -> T]>|>",
        ),
        (
            "(debug {later [List u8] [i32] (list 1_u8) 2})".into(),
            "<fn main::later::fn.0 [[List u8]] [i32] [-> i32] |
    a = (list 1)
    go = <fn main::later [[List u8]] [[forall U] [List u8] U -> [-> U]]>
    u = 2|>",
        ),
        // a top-level one is never captured (#closures)
        (
            "(debug {fn |n : u8 -> u8| (top [u8] n)})".into(),
            "<fn main::main::fn.0 [u8 -> u8]>",
        ),
        // the type alone, with no function
        (
            "(debug (list [[[forall T] T -> T]]))".into(),
            "(list [[forall T] T -> T])",
        ),
    ] {
        let r = run_main(&items, &body);
        r.ok();
        assert_eq!(r.err, format!("{want}\n"), "{body}");
        let nowhere = Span::new(FileId(0), 0, 0);
        let again = eval::layout::lay_out(want, nowhere).unwrap();
        assert_eq!(again.as_deref(), Ok(want));
    }
}

#[test]
fn a_generic_fns_own_name_is_written() {
    // #function_text_form, #generic_fn_text, #fn_name_per_call: with type
    // arguments it is the copy at them. Captured, it is the generic fn, and
    // still called at other types afterwards
    let given = "{fn go [forall A B] |a : A b : B -> Unit| (debug go [B] [A])}";
    let captured = "{fn go [forall A B] |a : A b : B n : u32 -> Unit|
        (if (== n 0_u32) (debug a) (do
            (let k = {fn |-> Unit| (go b a (- n 1_u32))})
            (debug k)
            (k)))}";
    for (items, body, want) in [
        (
            format!("(define f = {given})"),
            "(f 1_u8 \"x\")".to_string(),
            "<fn main::f [string u8] [string u8 -> Unit]>\n",
        ),
        (
            String::new(),
            format!("(do (let r = 5_u8) (let f = {given}) (f 1_u8 \"x\"))"),
            "<fn main::main::go [string u8] [string u8 -> Unit]>\n",
        ),
        // called where it is written, it has the path that it has in a let
        (
            String::new(),
            format!("({given} 1_u8 \"x\")"),
            "<fn main::main::go [string u8] [string u8 -> Unit]>\n",
        ),
        // a copy of a let has the let's captures
        (
            String::new(),
            "(do
                (let r = 5_u8)
                (let f = {fn go [forall A B] |a : A b : B n : u8 -> Unit|
                    (if (== n r) () (debug go [B] [A]))})
                (f 1_u8 \"x\" 1_u8))"
                .into(),
            "<fn main::main::go [string u8] [string u8 u8 -> Unit] |r = 5|>\n",
        ),
        (
            "(trait [Sw A] swap : [[forall X Y] A X Y -> Unit])
             (impl [forall T] [Sw [List T]] swap =
                 {fn go [forall X Y] |s : [List T] x : X y : Y -> Unit| (debug go [Y] [X])})"
                .into(),
            "(swap (list 1_u8) 2 \"x\")".into(),
            "<fn main::swap [[List u8]] [string i32] [[List u8] string i32 -> Unit]>\n",
        ),
        (
            "(trait [Sw A] swap = {fn go [forall X Y] |s : A x : X y : Y -> Unit|
                 (debug go [Y] [X])})
             (impl [Sw u8])"
                .into(),
            "(swap 1_u8 2 \"x\")".into(),
            "<fn main::swap [u8] [string i32] [u8 string i32 -> Unit]>\n",
        ),
        (
            format!("(define f = {captured})"),
            "(f 1_u8 \"x\" 1_u32)".into(),
            "<fn main::f::fn.0 [u8 string] [-> Unit] |
    a = 1
    b = \"x\"
    go = <fn main::f [[forall A B] A B u32 -> Unit]>
    n = 1|>\n\"x\"\n",
        ),
        (
            String::new(),
            format!("(do (let f = {captured}) (f 1_u8 \"x\" 1_u32))"),
            "<fn main::main::go::fn.0 [u8 string] [-> Unit] |
    a = 1
    b = \"x\"
    go = <fn main::main::go [[forall A B] A B u32 -> Unit]>
    n = 1|>\n\"x\"\n",
        ),
        (
            String::new(),
            format!("({captured} 1_u8 \"x\" 1_u32)"),
            "<fn main::main::go::fn.0 [u8 string] [-> Unit] |
    a = 1
    b = \"x\"
    go = <fn main::main::go [[forall A B] A B u32 -> Unit]>
    n = 1|>\n\"x\"\n",
        ),
        // a fn made in one with no name has its type arguments too
        (
            String::new(),
            "(debug {{fn [forall T] |x : T -> [-> T]| {fn |-> T| x}} 1_u8})".into(),
            "<fn main::main::fn.0::fn.0 [u8] [-> u8] |x = 1|>\n",
        ),
    ] {
        let r = run_main(&items, &body);
        r.ok();
        assert_eq!(r.err, want, "{items}\n{body}");
    }
}

/// [`IMPLS`] with a struct Item whose impl returns the string literal
/// `text`.
fn returning(text: &str) -> String {
    format!(
        "{IMPLS}(struct Item |n : i32|)
        (impl [Canonical Item] canonical = {{fn |t : Item -> string| {text}}})
        (struct Duo |a : Item b : Size|)
        (define t : Item = (Item n = 1))"
    )
}

#[test]
fn an_impls_text_is_laid_out_again() {
    // #canonical_layout: from its tokens, whatever spacing it returned
    let write = |text: &str, body: &str| {
        let r = run_main(&returning(text), body);
        r.ok();
        format!("{}{}", r.out, r.err)
    };
    assert_eq!(write("\"( Ratio   1 )\"", "(debug t)"), "(Ratio 1)\n");
    assert_eq!(write("\"1/2\"", "(debug t)"), "1 / 2\n");
    assert_eq!(
        write("\"1/2\"", "(debug (list t t))"),
        "(list 1 / 2 1 / 2)\n"
    );
    // #part_is_one_item
    assert_eq!(
        write("\"1/2\"", "(debug (Duo a = t b = size))"),
        "(main::Duo\n    a = 1 / 2\n    b = (main::Size wide = 1))\n"
    );
    assert_eq!(
        write("\"(a\\n(b\\n  1)\\n 2)\"", "(debug (Duo a = t b = size))"),
        "(main::Duo\n    a = (a\n        (b 1)\n        2)\n    b = (main::Size wide = 1))\n"
    );
    assert_eq!(write("\"\"", "(debug t)"), "\n");
    assert_eq!(write("\"\"", "(debug (list t t))"), "(list)\n");
}

#[test]
fn canonical_gives_the_impls_own_string() {
    // #canonical_call: a string is left as the impl returned it, and laid
    // out only where the compiler writes it
    let (own, laid) = ("( a   1 )", "(a 1)");
    let items = returning(&format!("\"{own}\""));
    for (expr, want) in [
        ("(canonical t)", own.to_string()),
        // in a generic body
        ("(shown t)", own.to_string()),
        // an impl that calls canonical on a part
        ("(canonical (Holds inner = t))", format!("holds {own}")),
        ("(shown (Holds inner = t))", format!("holds {own}")),
        // a list's impl is built in, so the compiler writes it
        ("(canonical (list t))", format!("(list\n    {laid})")),
        ("(shown (list t))", format!("(list\n    {laid})")),
        ("(canonical_of (list t))", format!("(list\n    {laid})")),
    ] {
        let r = run_main(&items, &format!("(print {expr})"));
        assert_eq!(r.ok(), format!("{want}\n"), "{expr}");
    }
    for (expr, want) in [
        ("(debug t)", laid.to_string()),
        ("(debug (Holds inner = t))", format!("holds {laid}")),
        // canonical as a value
        (
            "(debug (map (list t) canonical [Item]))",
            format!("(list \"{own}\")"),
        ),
    ] {
        let r = run_main(&items, expr);
        r.ok();
        assert_eq!(r.err, format!("{want}\n"), "{expr}");
    }
    // the spec's Half
    let items = "(struct Half |n : i32|)
        (impl [Canonical Half]
            canonical = {fn |h : Half -> string| (`${n}/2` (to_string h.n))})
        (define half : Half = (Half n = 1))";
    let r = run_main(
        items,
        "(do (print (canonical half)) (print (canonical (list half))) (debug half))",
    );
    assert_eq!(r.ok(), "1/2\n(list 1 / 2)\n");
    assert_eq!(r.err, "1 / 2\n");
}

#[test]
fn the_specs_part_is_one_item() {
    // the example of #part_is_one_item
    assert_eq!(
        debugged("(debug (Pair first = half second = size))"),
        "(Pair [main::Half] [main::Size]\n    first = 1 / 2\n    second = (main::Size wide = 1))\n"
    );
}

#[test]
fn text_that_fails_its_check_is_left_alone_outside_examples() {
    // #failing_text_as_returned
    for bad in ["(Couple  1 2", "a ;  b"] {
        let items = returning(&format!("\"{bad}\""));
        let r = run_main(
            &items,
            "(do (debug t) (debug (list t)) (print (canonical t)))",
        );
        assert_eq!(r.ok(), format!("{bad}\n"));
        assert_eq!(r.err, format!("{bad}\n(list {bad})\n"));
    }
}

#[test]
fn assert_eq_compares_what_the_impls_return() {
    // #assert_eq, #canonical_follows_equality
    let r = run_main(
        IMPLS,
        "(do (assert_eq (Ratio num = 1 den = 2) two) (assert_eq (list two) (list two)))",
    );
    r.ok();
    // the spaces between tokens do not count (#canonical_layout)
    let items = "(struct Item |n : i32|)
        (impl [Canonical Item]
            canonical = {fn |t : Item -> string| (if (== t.n 1) \"(a  1)\" \"( a 1 )\")})";
    run_main(items, "(assert_eq (Item n = 1) (Item n = 2))").ok();
    let r = run_main(
        IMPLS,
        "(assert_eq (list two) (list (Ratio num = 2 den = 6)))",
    );
    r.panics("assertion");
    assert!(
        r.failure.as_deref().unwrap().ends_with(
            "assertion failed\n--- left\n+++ right\n (list\n\
             -    (main::Ratio num = 1 den = 2))\n+    (main::Ratio num = 1 den = 3))"
        ),
        "{:?}",
        r.failure
    );
}

#[test]
fn an_impl_that_fails_stops_the_text() {
    // #canonical_and_magic: a panic is the impl's own, at its line
    let items = "(struct Item |n : i32|)
        (impl [Canonical Item] canonical = {fn |t : Item -> string|
            (panic \"no text\")})";
    let r = run_main(items, "(debug (list (Item n = 1)))");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:3: panic (explicit): no text")
    );
    // #resource_panics: an impl that takes its own value's text never ends
    let items = "(struct Item |n : i32|)
        (impl [Canonical Item] canonical = {fn |t : Item -> string| (do (debug t) \"\")})";
    run_main(items, "(debug (Item n = 1))").panics("stack_overflow");
}

#[test]
fn an_impl_in_another_module_writes_its_type() {
    // #orphan_rule, #full_paths: one text in every module
    let shapes = "(struct Dot |x : i32|)
        (impl [Canonical Dot] canonical = {fn |d : Dot -> string| (canonical_of (Dot x = 0))})
        (define show = {fn |d : Dot -> Unit| (debug d)})
        (export Dot show)";
    let main = "(mod geometry::shapes)
        (define main = {fn |-> Unit| (do
            (debug (list (shapes::Dot x = 5))) (shapes::show (shapes::Dot x = 5)))})";
    let r = eval::with_stack(|| {
        common::run_project(&common::project(&[
            ("main", main),
            ("geometry::shapes", shapes),
        ]))
    });
    r.ok();
    assert_eq!(
        r.err,
        "(list\n    (geometry::shapes::Dot x = 0))\n(geometry::shapes::Dot x = 0)\n"
    );
}

#[test]
fn impls_in_two_modules_may_match_one_value() {
    // #several_headers_match, #impl_search_scope, #orphan_rule
    let main = "(mod boxes::cover)
        (mod units::size)
        (define main = {fn |-> Unit| (do
            (debug (cover::W inner = (size::Size n = 1)))
            (print (canonical (cover::W inner = (size::Size n = 1)))))})";
    let cover = "(struct [W T] |inner : T|)
        (impl [forall T with [Canonical T]] [Canonical [W T]]
            canonical = {fn |w : [W T] -> string| \"generic\"})
        (export W)";
    let size = "(mod boxes::cover)
        (struct Size |n : i32|)
        (impl [Canonical [cover::W Size]]
            canonical = {fn |w : [cover::W Size] -> string| \"its own\"})
        (export Size)";
    // lookup goes through the impls in the order of the modules
    for libraries in [
        [("boxes::cover", cover), ("units::size", size)],
        [("units::size", size), ("boxes::cover", cover)],
    ] {
        let [first, second] = libraries;
        let r = eval::with_stack(|| {
            common::run_project(&common::project(&[("main", main), first, second]))
        });
        assert_eq!(r.ok(), "its own\n");
        assert_eq!(r.err, "its own\n");
    }
}
