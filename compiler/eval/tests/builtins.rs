//! Each built-in against the spec's examples under its id (`#builtins`).
//! Values to_string cannot show are compared by == (`#equality`).

mod common;

use common::{panic_kind, run_main, same, shown};

#[test]
fn builtin_functions_are_values() {
    // #builtin_functions_are_values, #operators_are_methods,
    // #list_array_not_values
    let items = "(define combine = {fn [forall T] |a : T b : T f : [T T -> T] -> T| (f a b)})\n\
                 (define three = {fn |a : i32 b : i32 c : i32 -> [List i32]| (list a b c)})\n\
                 (define add_u32 = + [u32])";
    assert_eq!(shown(items, "(combine [i32] 2 3 + [i32])"), "5");
    assert_eq!(
        shown(items, "(combine [string] \"ab\" \"cd\" + [string])"),
        "abcd"
    );
    assert_eq!(shown(items, "(combine [i32] 2 3 max [i32])"), "3");
    assert_eq!(shown(items, "(add_u32 2 3)"), "5");
    same(items, "(three 1 2 3)", "(list 1 2 3)");
}

#[test]
fn value_of() {
    // #value_of
    let items = "(struct [Dial (Max : usize)] |reading : usize|)\n\
                 (define dial_max = {fn [forall (N : usize)] |_ : [Dial N] -> usize| (value_of [N])})";
    assert_eq!(shown(items, "(dial_max (Dial [10] reading = 3))"), "10");
    assert_eq!(shown(items, "(value_of [(+ 2 3)])"), "5");
    // given, not called: a function that takes nothing
    let r = run_main(
        "",
        "(do (let four = value_of [4]) (print (to_string (four))))",
    );
    assert_eq!(r.ok(), "4\n");
}

#[test]
fn arithmetic() {
    // #arithmetic_operand_types, #minus_and_neg, #zero_and_one,
    // #string_plus
    assert_eq!(shown("", "(+ 2 3)"), "5");
    assert_eq!(shown("", "(- 7 2)"), "5");
    assert_eq!(shown("", "(neg 5)"), "-5");
    assert_eq!(shown("", "(zero [u32])"), "0");
    assert_eq!(shown("", "(one [f64])"), "1.0");
    assert_eq!(shown("", "(+ \"ab\" \"cd\")"), "abcd");
    assert_eq!(shown("", "(* 2.5 2.0)"), "5.0");
    assert_eq!(shown("", "(% 7 3)"), "1");
    assert_eq!(shown("", "(abs -4)"), "4");
    assert_eq!(shown("", "(min 3 8)"), "3");
    assert_eq!(shown("", "(max 3 8)"), "8");
}

#[test]
fn integer_division() {
    // #integer_division
    assert_eq!(shown("", "(/ 7.0 2.0)"), "3.5");
    assert_eq!(shown("", "(/ 7 2)"), "3");
    assert_eq!(shown("", "(/ -7 2)"), "-3");
    assert_eq!(shown("", "(% -7 2)"), "-1");
    assert_eq!(shown("", "(% 7 -2)"), "1");
    assert_eq!(shown("", "(% -7.5 2.0)"), "-1.5");
    assert_eq!(
        panic_kind("", "(print (to_string (/ 1 0)))"),
        Some("division_by_zero")
    );
    assert_eq!(
        panic_kind("", "(print (to_string (% 1 0)))"),
        Some("division_by_zero")
    );
    assert_eq!(shown("", "(/ 1.0 0.0)"), "inf");
    assert_eq!(shown("", "(/ -1.0 0.0)"), "-inf");
    assert_eq!(shown("", "(/ 0.0 0.0)"), "nan");
}

#[test]
fn pow() {
    // #pow
    assert_eq!(shown("", "(pow 2 10)"), "1024");
    assert_eq!(shown("", "(pow 2.0 3)"), "8.0");
    assert_eq!(shown("", "(pow 0 0)"), "1");
    assert_eq!(shown("", "(pow -2 3)"), "-8");
    assert_eq!(shown("", "(powf 2.0 0.5)"), "1.4142135623730951");
    assert_eq!(shown("", "(powf 2.0 -1.0)"), "0.5");
    assert_eq!(
        panic_kind("", "(print (to_string (pow 2 31)))"),
        Some("overflow")
    );
    assert_eq!(shown("", "(pow 2_i64 62)"), "4611686018427387904");
    assert_eq!(
        panic_kind("", "(print (to_string (pow 10_u64 4000000000)))"),
        Some("overflow")
    );
    assert_eq!(shown("", "(pow 1 4000000000)"), "1");
}

#[test]
fn integer_overflow() {
    // #integer_overflow
    assert_eq!(
        panic_kind("", "(print (to_string (+ 255_u8 1_u8)))"),
        Some("overflow")
    );
    assert_eq!(
        panic_kind("", "(print (to_string (neg -128_i8)))"),
        Some("overflow")
    );
    assert_eq!(
        panic_kind("", "(print (to_string (abs -128_i8)))"),
        Some("overflow")
    );
    assert_eq!(
        panic_kind("", "(print (to_string (- 0_u32 1_u32)))"),
        Some("overflow")
    );
    assert_eq!(
        panic_kind("", "(print (to_string (/ -2147483648 -1)))"),
        Some("overflow")
    );
    assert_eq!(
        panic_kind("", "(print (to_string (* 18446744073709551615_u64 2_u64)))"),
        Some("overflow")
    );
    assert_eq!(shown("", "(wrap [u8] (+ 255 1))"), "0");
    // with n : u8 holding 200
    assert_eq!(
        panic_kind("", "(do (let n : u8 = 200) (print (to_string (* n 2_u8))))"),
        Some("overflow")
    );
    assert_eq!(
        shown("", "(+ 9223372036854775807_i64 0_i64)"),
        "9223372036854775807"
    );
}

#[test]
fn integer_overflow_line() {
    // #exit_codes: the line names the file, the line and the kind
    let r = run_main("", "\n    (print (to_string (+ 255_u8 1_u8)))");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:3: panic (overflow): the result of + does not fit in a u8")
    );
}

#[test]
fn clamp() {
    // #clamp
    assert_eq!(shown("", "(clamp 15 0 10)"), "10");
    assert_eq!(shown("", "(clamp -5 0 10)"), "0");
    assert_eq!(shown("", "(clamp 5 0 10)"), "5");
    assert_eq!(
        panic_kind("", "(print (to_string (clamp 5 10 0)))"),
        Some("bad_bounds")
    );
    assert_eq!(shown("", "(clamp 5.0 (/ 0.0 0.0) 10.0)"), "nan");
    assert_eq!(shown("", "(clamp (/ 0.0 0.0) 0.0 10.0)"), "nan");
}

#[test]
fn min_max_with_nan() {
    // #min_max_clamp: the float impls give nan for a NaN in either place
    assert_eq!(shown("", "(min 1.0 (/ 0.0 0.0))"), "nan");
    assert_eq!(shown("", "(min (/ 0.0 0.0) 1.0)"), "nan");
    assert_eq!(shown("", "(max (/ 0.0 0.0) 1.0)"), "nan");
    assert_eq!(shown("", "(max 1.0 (/ 0.0 0.0))"), "nan");
    assert_eq!(shown("", "(min 1.5 -2.5)"), "-2.5");
}

#[test]
fn min_max_clamp_on_every_ordered_type() {
    // #min_max_clamp: PartialOrd's own bodies, built from <
    assert_eq!(shown("", "(min \"b\" \"a\")"), "a");
    assert_eq!(shown("", "(max 'a' 'z')"), "z");
    assert_eq!(shown("", "(min true false)"), "false");
    assert_eq!(shown("", "(clamp \"m\" \"a\" \"f\")"), "f");
    same("", "(max (list 1 2) (list 1 3))", "(list 1 3)");
    assert_eq!(
        panic_kind("", "(print (clamp \"a\" \"z\" \"b\"))"),
        Some("bad_bounds")
    );
}

#[test]
fn clamp_on_containers() {
    // #clamp: the containers run PartialOrd's own body too
    same("", "(clamp (list 5) (list 1) (list 3))", "(list 3)");
    same(
        "",
        "(clamp (array 0 9) (array 1 2) (array 3 4))",
        "(array 1 2)",
    );
    same(
        "",
        "(clamp (Pair 2 \"b\") (Pair 1 \"z\") (Pair 2 \"c\"))",
        "(Pair 2 \"b\")",
    );
    same(
        "",
        "(clamp (Option.None [i32]) (Option.Some value = 1) (Option.Some value = 3))",
        "(Option.Some value = 1)",
    );
    same("", "(clamp (box 7) (box 1) (box 3))", "(box 3)");
    // #panic_kind: the panic is the prelude's, so its line is too
    let r = run_main("", "(debug (clamp (list 2) (list 9) (list 1)))");
    r.panics("bad_bounds");
    let f = r.failure.unwrap();
    assert!(
        f.starts_with("std/prelude.tsc:")
            && f.ends_with(": panic (bad_bounds): low is greater than high"),
        "{f}"
    );
}

#[test]
fn comparison() {
    // #comparison_operand_types, #equality, #ordered_types
    assert_eq!(shown("", "(== 2 2)"), "true");
    assert_eq!(shown("", "(== \"a\" \"b\")"), "false");
    same("", "(list 1 2)", "(list 1 2)");
    same("", "(array 1 2)", "(array 1 2)");
    assert_eq!(shown("", "(== (list 1 2) (list 1 2 3))"), "false");
    assert_eq!(shown("", "(< 2 3)"), "true");
    assert_eq!(shown("", "(>= 3 3)"), "true");
    assert_eq!(shown("", "(<= 4 3)"), "false");
    assert_eq!(shown("", "(> 2.5 2.4)"), "true");
    // != from PartialEq's own body (#comparison_traits)
    assert_eq!(shown("", "(!= 1 2)"), "true");
    assert_eq!(shown("", "(!= \"a\" \"a\")"), "false");
}

#[test]
fn ordered_types() {
    // #ordered_types, #ordered_enums
    assert_eq!(shown("", "(< \"a\" \"b\")"), "true");
    assert_eq!(shown("", "(< \"Z\" \"a\")"), "true");
    assert_eq!(shown("", "(< \"ab\" \"a\")"), "false");
    assert_eq!(shown("", "(< 'a' 'b')"), "true");
    assert_eq!(shown("", "(< false true)"), "true");
    assert_eq!(shown("", "(< () ())"), "false");
    assert_eq!(shown("", "(<= () ())"), "true");
    assert_eq!(shown("", "(< (list 1 2) (list 1 2 0))"), "true");
    assert_eq!(shown("", "(< (list 1 9) (list 2 0))"), "true");
    assert_eq!(shown("", "(> (array 3 1) (array 2 9))"), "true");
    assert_eq!(shown("", "(< (Pair 1 \"b\") (Pair 1 \"a\"))"), "false");
    assert_eq!(shown("", "(< (box 1) (box 2))"), "true");
    assert_eq!(
        shown("", "(< (Option.None [i32]) (Option.Some value = 0))"),
        "true"
    );
    assert_eq!(
        shown("", "(< (Option.Some value = 2) (Option.Some value = 1))"),
        "false"
    );
    // a NaN inside a list leaves the lists unordered (#nan_comparison)
    assert_eq!(shown("", "(< (list (/ 0.0 0.0)) (list 1.0))"), "false");
}

#[test]
fn nan_comparison_and_bineq() {
    // #nan_comparison, #bineq
    let nan = |e: &str| {
        let r = run_main(
            "",
            &format!("(do (let nan : f64 = (/ 0.0 0.0)) (print (to_string {e})))"),
        );
        r.ok().trim_end().to_string()
    };
    assert_eq!(nan("(== nan nan)"), "false");
    assert_eq!(nan("(< nan 1.0)"), "false");
    assert_eq!(nan("(>= nan nan)"), "false");
    assert_eq!(nan("(bineq nan nan)"), "true");
    assert_eq!(shown("", "(bineq 0.0 -0.0)"), "false");
    assert_eq!(shown("", "(== 0.0 -0.0)"), "true");
    assert_eq!(shown("", "(bineq 5 5)"), "true");
}

#[test]
fn boolean_logic() {
    // #boolean_operands, #logic_not_methods
    assert_eq!(shown("", "(not true)"), "false");
    assert_eq!(shown("", "(and true false)"), "false");
    assert_eq!(shown("", "(or true false)"), "true");
    assert_eq!(shown("", "(xor true true)"), "false");
    assert_eq!(shown("(define both = and)", "(both true true)"), "true");
}

#[test]
fn eager_logic() {
    // #eager_logic
    let r = run_main(
        "",
        "(print (to_string (or true (do (print \"evaluated\") false))))",
    );
    assert_eq!(r.ok(), "evaluated\ntrue\n");
    let r = run_main(
        "",
        "(do (let numbers : [List i32] = (list 1 2 3)) (print (to_string (and false (== numbers.9 1)))))",
    );
    r.panics("index");
}

#[test]
fn bitwise() {
    // #bitwise_types, #shift_amount, #shl_drops_bits, #shr_sign
    let b = |e: &str| {
        let r = run_main(
            "",
            &format!("(do (let b : u8 = 12) (print (to_string {e})))"),
        );
        r.ok().trim_end().to_string()
    };
    assert_eq!(b("(bit_and b 10_u8)"), "8");
    assert_eq!(b("(bit_or b 10_u8)"), "14");
    assert_eq!(b("(bit_xor b 10_u8)"), "6");
    assert_eq!(b("(bit_not b)"), "243");
    assert_eq!(b("(shl b 2)"), "48");
    assert_eq!(b("(shr b 2)"), "3");
    assert_eq!(b("(shl b)"), "24");
    assert_eq!(shown("", "(shl 200_u8)"), "144");
    assert_eq!(shown("", "(shl 64_i8)"), "-128");
    assert_eq!(shown("", "(shr -7_i8)"), "-4");
    assert_eq!(shown("", "(shr 249_u8)"), "124");
    assert_eq!(shown("", "(wrap [i8] (shr (wrap [u8] -8_i8)))"), "124");
    assert_eq!(shown("", "(bit_not 0_i32)"), "-1");
    assert_eq!(shown("", "(shl 1_u64 63)"), "9223372036854775808");
    assert_eq!(shown("", "(shl -1_i64 63)"), "-9223372036854775808");
}

#[test]
fn shift_width() {
    // #shift_width
    assert_eq!(
        panic_kind("", "(do (let b : u8 = 12) (print (to_string (shl b 8))))"),
        Some("overflow")
    );
    assert_eq!(
        panic_kind(
            "",
            "(do (let b : u8 = 12) (let k : u32 = 8) (print (to_string (shr b k))))"
        ),
        Some("overflow")
    );
    assert_eq!(
        panic_kind("", "(print (to_string (shl 1_i64 64)))"),
        Some("overflow")
    );
    assert_eq!(shown("", "(shr 1_usize 63)"), "0");
}

#[test]
fn casts() {
    // #as_widens, #try_as, #wrap, #widen_impls, #casts_are_methods
    assert_eq!(shown("", "(as [i64] 5)"), "5");
    same("", "(try_as [u8] 200)", "(Option.Some [u8] value = 200)");
    same("", "(try_as [u8] 300)", "(Option.None [u8])");
    assert_eq!(shown("", "(as [u32] 'A')"), "65");
    same(
        "",
        "(try_as [char] 65_u32)",
        "(Option.Some [char] value = 'A')",
    );
    same("", "(try_as [char] 0xD800_u32)", "(Option.None [char])");
    assert_eq!(shown("", "(as [usize] 7_u32)"), "7");
    assert_eq!(shown("", "(as [u64] 7_usize)"), "7");
    assert_eq!(shown("", "(wrap [u8] 300)"), "44");
    // Size types: usize is 64 bits in the interpreter
    assert_eq!(shown("", "(wrap [usize] -1)"), "18446744073709551615");
    same("", "(try_as [i8] -129)", "(Option.None [i8])");
    same("", "(try_as [u32] -1)", "(Option.None [u32])");
    assert_eq!(shown("", "(as [f64] 2.5_f32)"), "2.5");
    same("", "(try_as [f32] 1e300)", "(Option.None [f32])");
    same(
        "",
        "(try_as [f32] 0.5)",
        "(Option.Some [f32] value = 0.5_f32)",
    );
    // #try_as: Some only when the target holds the value exactly
    same("", "(try_as [f64] 7)", "(Option.Some [f64] value = 7.0)");
    same("", "(try_as [i32] 2.5)", "(Option.None [i32])");
    same("", "(try_as [i32] 2.0)", "(Option.Some [i32] value = 2)");
    same("", "(try_as [u8] -1.0)", "(Option.None [u8])");
    same("", "(try_as [i64] (/ 0.0 0.0))", "(Option.None [i64])");
    same(
        "",
        "(try_as [f64] 9007199254740993_i64)",
        "(Option.None [f64])",
    );
    same("", "(try_as [f32] 0.1)", "(Option.None [f32])");
    same("", "(try_as [f64] 2.5)", "(Option.Some [f64] value = 2.5)");
    // #as_widens: wider is transitive, so char widens to i64 through u32
    assert_eq!(shown("", "(as [i64] 'A')"), "65");
    assert_eq!(shown("", "(as [i16] 200_u8)"), "200");
    let n = "(define n : u32 = 7)";
    assert_eq!(shown(n, "(as [i64] [u32] n)"), "7");
    assert_eq!(shown(n, "(as [u32] n)"), "7");
}

#[test]
fn big_types_are_not_run_yet() {
    // Big and wide numbers: the type pass accepts them, and the evaluator
    // reports them as not supported yet
    let r = run_main("", "(print (to_string (as [i128] 5)))");
    assert_eq!(r.kind, None);
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:2: not supported by the interpreter yet: i128")
    );
    let r = run_main("", "(print (to_string 5_u128))");
    assert!(
        r.failure
            .unwrap()
            .ends_with("not supported by the interpreter yet: u128")
    );
}

#[test]
fn parse() {
    // #parse, #parse_error
    let ok = |t: &str, text: &str, v: &str| {
        same(
            "",
            &format!("(parse [{t}] \"{text}\")"),
            &format!("(Result.Ok [{t}] [ParseError] value = {v})"),
        )
    };
    let err = |t: &str, text: &str, e: &str| {
        same(
            "",
            &format!("(parse [{t}] \"{text}\")"),
            &format!("(Result.Error [{t}] [ParseError] error = {e})"),
        )
    };
    ok("u32", "42", "42");
    err("u32", "forty-two", "(ParseError.Invalid at = 0)");
    err("u32", "4x", "(ParseError.Invalid at = 1)");
    err("u32", "", "(ParseError.Empty)");
    err("u8", "300", "(ParseError.OutOfRange)");
    err("u32", "-1", "(ParseError.OutOfRange)");
    err("u8", "5_u8", "(ParseError.Invalid at = 1)");
    err("u32", " 5", "(ParseError.Invalid at = 0)");
    ok("u32", "1_000", "1000");
    ok("u32", "0xFF", "255");
    ok("f64", "1e-05", "1e-05");
    ok("bool", "true", "true");
    ok("char", "c", "'c'");
    err("char", "ab", "(ParseError.Invalid at = 1)");
    let r = run_main(
        "",
        "(match (parse [f64] \"-inf\")
            (Result.Ok value = v) => (print (to_string v))
            _                     => (print \"error\"))",
    );
    assert_eq!(r.ok(), "-inf\n");
}

#[test]
fn to_string() {
    // #to_string
    assert_eq!(shown("", "42"), "42");
    assert_eq!(shown("", "5_u8"), "5");
    assert_eq!(shown("", "true"), "true");
    assert_eq!(shown("", "'c'"), "c");
    assert_eq!(shown("", "\"hi\""), "hi");
    assert_eq!(shown("", "()"), "()");
    assert_eq!(shown("", "(+ 0.1 0.2)"), "0.30000000000000004");
    assert_eq!(shown("", "100000.0"), "100000.0");
    assert_eq!(shown("", "1e16"), "1e+16");
    assert_eq!(shown("", "0.00001"), "1e-05");
    assert_eq!(shown("", "-0.0"), "-0.0");
    assert_eq!(shown("", "0.1_f32"), "0.1");
}

#[test]
fn lists() {
    // #list_returns_arguments, #empty_list, #get_returns_option,
    // #get_runtime_index, #get_trait, #list_dot_index
    let numbers = "(define numbers : [List i32] = (list 1 2 3))";
    same(numbers, "(get numbers 1)", "(Option.Some [i32] value = 2)");
    same(numbers, "(get numbers 5)", "(Option.None [i32])");
    same(
        numbers,
        "(get numbers (+ [usize] 1 1))",
        "(Option.Some [i32] value = 3)",
    );
    same("", "(get (array 4 5 6) 2)", "(Option.Some [i32] value = 6)");
    assert_eq!(shown(numbers, "numbers.0"), "1");
    assert_eq!(shown(numbers, "numbers.2"), "3");
    same("", "(list [u8])", "(list [u8])");
    same("", "(list [u8] 1 2)", "(list 1_u8 2_u8)");
}

#[test]
fn list_index_panics() {
    // #list_index_panics
    let r = run_main(
        "(define numbers : [List i32] = (list 1 2 3))",
        "(print (to_string numbers.3))",
    );
    r.panics("index");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:2: panic (index): index 3 is out of range for a list of 3 items")
    );
}

#[test]
fn fill_and_build() {
    // #fill, #build, #built_array_length
    same("", "(fill [4] 0)", "(array 0 0 0 0)");
    same(
        "",
        "(build [4] {fn |i : usize -> usize| (* i i)})",
        "(array [usize] 0 1 4 9)",
    );
    let blank = "(define blank = {fn [forall (N : usize)] |-> [Array u8 N]| (fill [N] 0_u8)})";
    same(blank, "(blank [3])", "(array [u8] 0 0 0)");
    let r = run_main(
        "",
        "(do (build [3] {fn |i : usize -> Unit| (print (to_string i))}) ())",
    );
    assert_eq!(r.ok(), "0\n1\n2\n");
}

#[test]
fn to_list_and_to_array() {
    // #to_list, #to_array
    same("", "(to_list (array 1 2 3))", "(list 1 2 3)");
    same(
        "",
        "(to_array [3] (list 1 2 3))",
        "(Option.Some [Array i32 3] value = (array 1 2 3))",
    );
    same(
        "",
        "(to_array [2] (list 1 2 3))",
        "(Option.None [Array i32 2])",
    );
}

#[test]
fn head_rest_append() {
    // #head_and_rest, #append
    assert_eq!(shown("", "(head (array 1 2 3))"), "1");
    same("", "(rest (array 1 2 3))", "(array 2 3)");
    same("", "(append (array 1 2) (array 3))", "(array 1 2 3)");
}

#[test]
fn take_drop_split() {
    // #take_and_drop, #split, #take_drop_lengths
    let five = "(define five = (array 1 2 3 4 5))";
    same(five, "(take [2] [3] five)", "(array 1 2)");
    same(five, "(drop [2] [3] five)", "(array 3 4 5)");
    same(
        five,
        "(split [2] [3] five)",
        "(Pair [Array i32 2] [Array i32 3] first = (array 1 2) second = (array 3 4 5))",
    );
    same(
        five,
        "(match (split [2] [3] five) (Pair front back) => (append back front))",
        "(array 3 4 5 1 2)",
    );
    let shift = "(define tail = {fn [forall T (N : usize) with [Lt 0 N]] |xs : [Array T N] -> [Array T (- N 1)]|\n\
                 (drop [1] [(- N 1)] xs)})";
    same(shift, "(tail (array 7 8 9))", "(array 8 9)");
}

#[test]
fn at_set_set_at() {
    // #at, #set, #set_at, #set_returns_new_array
    let rgb = "(define rgb = (array [u8] 255 128 0))";
    assert_eq!(shown(rgb, "(at [1] rgb)"), "128");
    same(
        rgb,
        "(set rgb 2 64_u8)",
        "(Option.Some [Array u8 3] value = (array [u8] 255 128 64))",
    );
    same(rgb, "(set rgb 5 64_u8)", "(Option.None [Array u8 3])");
    same(rgb, "(set_at [0] rgb 0_u8)", "(array [u8] 0 128 0)");
    let r = run_main(
        rgb,
        "(do (let changed = (set_at [0] rgb 0_u8)) (print (to_string (== rgb (array [u8] 255 128 0)))))",
    );
    assert_eq!(r.ok(), "true\n");
}

#[test]
fn map_fold_zip() {
    // #map_items, #fold, #zip
    let xs = "(define xs = (array 1 2 3))";
    same(
        xs,
        "(map xs {fn |x : i32 -> i32| (* x 10)})",
        "(array 10 20 30)",
    );
    same(xs, "(map xs to_string [i32])", "(array \"1\" \"2\" \"3\")");
    assert_eq!(shown(xs, "(fold xs 0 + [i32])"), "6");
    same(xs, "(zip xs (array 4 5 6) + [i32])", "(array 5 7 9)");
    same(
        xs,
        "(zip xs (array \"a\" \"b\" \"c\") Pair [i32] [string])",
        "(array (Pair 1 \"a\") (Pair 2 \"b\") (Pair 3 \"c\"))",
    );
}

#[test]
fn boxes() {
    // #box_function, #unbox, #box_plain_generic, #box_identity_hidden
    let b = "(define b = (box 5_u8))";
    assert_eq!(shown(b, "(unbox b)"), "5");
    assert_eq!(shown(b, "(+ (unbox b) 1_u8)"), "6");
    assert_eq!(shown(b, "(== b (box 5_u8))"), "true");
    assert_eq!(shown("", "(unbox (box [u64] 5))"), "5");
}

#[test]
fn print() {
    // #print
    assert_eq!(run_main("", "(print \"hello\")").ok(), "hello\n");
    assert_eq!(run_main("", "(print (to_string 42))").ok(), "42\n");
}

#[test]
fn panic() {
    // #panic, #exit_codes
    let r = run_main("", "(panic)");
    r.panics("explicit");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:2: panic (explicit): panic")
    );
    let r = crate::common::run("(define main = {fn |-> Unit| (panic \"out of fuel\")})");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:1: panic (explicit): out of fuel")
    );
}

#[test]
fn assert() {
    // #assert
    assert_eq!(run_main("", "(assert (== 1 1))").ok(), "");
    let r = run_main("", "(assert (== 1 2))");
    r.panics("assertion");
    assert!(
        r.failure
            .unwrap()
            .ends_with("panic (assertion): assertion failed")
    );
    let r = run_main("", "(assert (== 1 2) \"math broke\")");
    assert!(
        r.failure
            .unwrap()
            .ends_with("panic (assertion): math broke")
    );
}

#[test]
fn clamp_default_panics_with_bad_bounds() {
    // #clamp, #panic_kind: a program's own ordered type meets the prelude's
    // default body, which gives the kind in source
    let items = "(struct Point |x : i32|)\n\
                 (impl [PartialOrd Point]\n\
                     < = {fn |a : Point b : Point -> bool| (< a.x b.x)})";
    assert_eq!(
        panic_kind(
            items,
            "(print (to_string (Point.x (clamp (Point x = 5) (Point x = 9) (Point x = 1)))))"
        ),
        Some("bad_bounds")
    );
    assert_eq!(
        shown(
            items,
            "(Point.x (clamp (Point x = 15) (Point x = 0) (Point x = 10)))"
        ),
        "10"
    );
}

#[test]
fn prelude_traits_in_programs() {
    // #prelude_module, #operators_by_impl, #num_bundle, #scale
    let items = "(struct Point |x : i32 y : i32|)\n\
                 (impl [PartialEq Point]\n\
                     == = {fn |a : Point b : Point -> bool| (and (== a.x b.x) (== a.y b.y))})\n\
                 (impl [PartialOrd Point]\n\
                     < = {fn |a : Point b : Point -> bool| (< a.x b.x)})\n\
                 (struct Vec2 |x : f64 y : f64|)\n\
                 (impl [Scale Vec2 f64 Vec2]\n\
                     scale = {fn |v : Vec2 k : f64 -> Vec2| (Vec2 x = (* v.x k) y = (* v.y k))})\n\
                 (define mean = {fn [forall T with [Num T]] |a : T b : T -> T|\n\
                     (/ (+ a b) (+ (one [T]) (one [T])))})";
    assert_eq!(
        shown(items, "(!= (Point x = 1 y = 2) (Point x = 1 y = 3))"),
        "true"
    );
    assert_eq!(
        shown(items, "(> (Point x = 2 y = 0) (Point x = 1 y = 9))"),
        "true"
    );
    same(
        items,
        "(max (Point x = 2 y = 0) (Point x = 1 y = 9))",
        "(Point x = 2 y = 0)",
    );
    assert_eq!(shown(items, "(mean 3.0 4.0)"), "3.5");
    assert_eq!(
        shown(items, "(Vec2.y (scale (Vec2 x = 1.0 y = 2.0) 3.0))"),
        "6.0"
    );
    // qualified, with no mod form
    assert_eq!(shown(items, "(std::prelude::+ 2 3)"), "5");
    // a container calls its items' own impl
    same(
        items,
        "(list (Point x = 1 y = 2))",
        "(list (Point x = 1 y = 2))",
    );
}

/// Asserts what each comparison gives, with `nan` bound to a NaN.
#[track_caller]
fn compares(items: &str, cases: &[(&str, bool)]) {
    for (e, want) in cases {
        let r = run_main(
            items,
            &format!("(do (let nan : f64 = (/ 0.0 0.0)) (print (to_string {e})))"),
        );
        assert_eq!(r.ok(), format!("{want}\n"), "{e}");
    }
}

#[test]
fn containers_compare_by_their_items() {
    // #equality, #ordered_types, #ordered_enums, #nan_comparison
    compares(
        "",
        &[
            // two empty lists, and a list that starts the other
            ("(== (list [i32]) (list [i32]))", true),
            ("(< (list [i32]) (list [i32]))", false),
            ("(== (list 1) (list 1 2))", false),
            ("(== (list 1 2) (list 1))", false),
            ("(< (list 1) (list 1 2))", true),
            ("(< (list 1 2) (list 1))", false),
            // a NaN where the lists first differ leaves them unordered
            ("(== (list nan 1.0) (list nan 1.0))", false),
            ("(< (list nan 1.0) (list 0.0 2.0))", false),
            ("(< (list 0.0 1.0) (list nan 2.0))", false),
            ("(<= (list nan) (list nan))", false),
            ("(>= (list nan) (list nan))", false),
            ("(< (list 1.0 nan) (list 1.0 2.0))", false),
            // an item before the NaN decides
            ("(< (list 1.0 nan) (list 2.0 nan))", true),
            ("(== (list 0.0) (list -0.0))", true),
            ("(< (list -0.0 1.0) (list 0.0 2.0))", true),
            ("(== (array 1 2) (array 1 3))", false),
            ("(< (array 1 2) (array 1 3))", true),
            ("(== (array [u8]) (array [u8]))", true),
            ("(< (array [u8]) (array [u8]))", false),
            ("(== (Pair 1 \"a\") (Pair 1 \"a\"))", true),
            ("(== (Pair 1 \"a\") (Pair 1 \"b\"))", false),
            ("(< (Pair 1 \"b\") (Pair 2 \"a\"))", true),
            ("(< (Pair nan 1) (Pair nan 2))", false),
            ("(== (Option.None [i32]) (Option.None [i32]))", true),
            ("(== (Option.None [i32]) (Option.Some value = 0))", false),
            ("(== (Option.Some value = 1) (Option.Some value = 1))", true),
            ("(< (Option.None [i32]) (Option.None [i32]))", false),
            ("(< (Option.Some value = 0) (Option.None [i32]))", false),
            ("(< (Option.Some value = 1) (Option.Some value = 2))", true),
            (
                "(== (Result.Ok [i32] [i32] value = 1) (Result.Ok [i32] [i32] value = 1))",
                true,
            ),
            (
                "(== (Result.Ok [i32] [i32] value = 1) (Result.Error [i32] [i32] error = 1))",
                false,
            ),
            (
                "(== (Result.Error [i32] [i32] error = 1) (Result.Error [i32] [i32] error = 2))",
                false,
            ),
            ("(== (box 1) (box 1))", true),
            ("(< (box 2) (box 1))", false),
            (
                "(== (list (list 1) (list 2)) (list (list 1) (list 2)))",
                true,
            ),
            (
                "(< (list (list 1) (list 2)) (list (list 1) (list 2 0)))",
                true,
            ),
        ],
    );
}

#[test]
fn min_and_max_of_containers_with_a_nan() {
    // #min_max_clamp: only the float types give nan; min gives b where b is
    // less than a, and a otherwise
    compares(
        "",
        &[
            ("(== (min (box 1.0) (box nan)) (box 1.0))", true),
            ("(== (min (box nan) (box 1.0)) (box 1.0))", false),
            ("(== (max (box nan) (box 1.0)) (box 1.0))", true),
            ("(== (max (box 1.0) (box nan)) (box 1.0))", false),
        ],
    );
}

#[test]
fn containers_of_a_programs_type() {
    // #equality, #ordered_types: Point's == reads both fields, and its < only
    // x. p2 and p3 differ and neither is less.
    let items = "(struct Point |x : i32 y : i32|)\n\
                 (impl [PartialEq Point]\n\
                     == = {fn |a : Point b : Point -> bool| (and (== a.x b.x) (== a.y b.y))})\n\
                 (impl [PartialOrd Point]\n\
                     < = {fn |a : Point b : Point -> bool| (< a.x b.x)})\n\
                 (define p2 : Point = (Point x = 1 y = 2))\n\
                 (define p3 : Point = (Point x = 1 y = 3))\n\
                 (define q : Point = (Point x = 2 y = 0))\n\
                 (define r : Point = (Point x = 3 y = 0))\n\
                 (define ok = {fn |p : Point -> [Result Point Point]| (Result.Ok [Point] [Point] value = p)})\n\
                 (define bad = {fn |p : Point -> [Result Point Point]| (Result.Error [Point] [Point] error = p)})";
    for wrap in [
        "(list @)",
        "(array @)",
        "(Option.Some value = @)",
        "(Pair @ 1)",
        "(Pair 1 @)",
        "(box @)",
        "(list (Pair (box @) 'a'))",
    ] {
        let w = |p: &str| wrap.replace('@', p);
        let (p2, p3, q, r) = (w("p2"), w("p3"), w("q"), w("r"));
        compares(
            items,
            &[
                (&format!("(== {p2} {p2})"), true),
                (&format!("(== {p2} {p3})"), false),
                (&format!("(!= {p2} {p3})"), true),
                (&format!("(< {p2} {q})"), true),
                (&format!("(> {p2} {q})"), false),
                (&format!("(<= {p2} {p2})"), true),
                (&format!("(== (min {q} {p2}) {p2})"), true),
                (&format!("(== (max {q} {p2}) {q})"), true),
                (&format!("(== (clamp {r} {p2} {q}) {q})"), true),
                (&format!("(< {p2} {p3})"), false),
                (&format!("(<= {p2} {p3})"), false),
                (&format!("(>= {p2} {p3})"), false),
            ],
        );
    }
    compares(
        items,
        &[
            ("(== (ok p2) (ok p2))", true),
            ("(== (ok p2) (ok p3))", false),
            ("(== (bad p2) (bad p2))", true),
            ("(!= (ok p2) (bad p2))", true),
            // #pin_compares
            (
                "(do (let l = (list p2)) (match (list p2) ^l => true _ => false))",
                true,
            ),
            (
                "(do (let l = (list p2)) (match (list p3) ^l => true _ => false))",
                false,
            ),
        ],
    );
}

#[test]
fn a_recursive_type_compares_through_its_containers() {
    // #equality: [Rose T]'s == and [List [Rose T]]'s call each other
    let items = "(struct [Rose T] |value : T kids : [List [Rose T]]|)\n\
                 (impl [forall T with [PartialEq T]] [PartialEq [Rose T]]\n\
                     == = {fn |a : [Rose T] b : [Rose T] -> bool|\n\
                         (and (== a.value b.value) (== a.kids b.kids))})\n\
                 (define leaf = {fn |n : i32 -> [Rose i32]| (Rose value = n kids = (list [[Rose i32]]))})\n\
                 (define tree = {fn |n : i32 -> [Rose i32]| (Rose value = 0 kids = (list (leaf 1) (leaf n)))})";
    compares(
        items,
        &[
            ("(== (tree 2) (tree 2))", true),
            ("(== (tree 2) (tree 3))", false),
            ("(== (tree 2) (leaf 0))", false),
        ],
    );
}

#[test]
fn comparing_long_lists_uses_no_stack() {
    // #tail_recur_is_jump: the walk over the items is a loop
    let items = "(define long = (to_list (fill [200000] 1_u8)))";
    compares(items, &[("(== long long)", true), ("(< long long)", false)]);
}

#[test]
fn comparing_a_deep_value_may_run_out_of_stack() {
    // #resource_panics: a value too deep to compare panics; it never crashes
    let items = "(enum Chain Link |next : [Box Chain]| End)\n\
                 (impl [PartialEq Chain]\n\
                     == = {fn |a : Chain b : Chain -> bool|\n\
                         (match (Pair a b)\n\
                             (Pair (Chain.Link next = x) (Chain.Link next = y)) => (== x y)\n\
                             (Pair (Chain.End) (Chain.End)) => true\n\
                             _ => false)})\n\
                 (define chain = {fn |n : u32 -> Chain|\n\
                     (loop |i : u32 = 0 c : Chain = (Chain.End) -> Chain|\n\
                         (if (== i n) c (recur i = (+ i 1_u32) c = (Chain.Link next = (box c)))))})";
    compares(
        items,
        &[
            ("(== (chain 1000) (chain 1000))", true),
            ("(== (chain 1000) (chain 999))", false),
        ],
    );
    run_main(
        items,
        "(print (to_string (== (chain 3000000) (chain 3000000))))",
    )
    .panics("stack_overflow");
}

#[test]
fn a_panic_in_an_items_impl_keeps_its_line() {
    // #exit_codes: the program's line, not the prelude's
    let r = run_main(
        "(struct Point |x : u8|)\n\
         (impl [PartialEq Point]\n\
             == = {fn |a : Point b : Point -> bool| (== (+ a.x b.x) 0_u8)})",
        "(print (to_string (== (list (Point x = 200)) (list (Point x = 100)))))",
    );
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:3: panic (overflow): the result of + does not fit in a u8")
    );
}
