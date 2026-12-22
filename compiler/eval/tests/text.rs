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
    assert_eq!(text("(list [[List u8]])"), "(list [[List u8]])");
    assert_eq!(
        text("(list [[Option Point]])"),
        "(list [[Option main::Point]])"
    );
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
    assert_eq!(text("sum_u32"), "<fn + [u32 u32 -> u32]>");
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
        "(list\n    <fn < [i32 i32 -> bool]>)"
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
        "<fn + [u32 u32 -> u32]>\n(list\n    <fn main::add_to::add [u32 -> u32] |x = 1|>)\n"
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
    // #builtin_function_text: a trait's method used as a value is its path,
    // then the trait's type arguments as one group; #example_fn_path: so is
    // a closure inside an impl's method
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
