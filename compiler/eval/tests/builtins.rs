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
    // the bound holds by the intervals of N and M (#facts_in_scope)
    let items = "(struct [Dial (Max : usize)] |reading : usize|)
                 (define small = {fn [forall (K : usize) with [Le K 64]] |_ : [Dial K] -> usize|
                     (value_of [K])})
                 (define both = {fn [forall (N : usize) (M : usize) with [Le N 32] [Le M 32]]
                     |d : [Dial (+ N M)] -> usize|
                     (small d)})";
    assert_eq!(shown(items, "(both [3] [4] (Dial [7] reading = 1))"), "7");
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
}

#[test]
fn clamp_with_nan() {
    // #clamp: reversed bounds panic even when the value is a NaN; otherwise
    // a NaN in any place gives nan, and one as a bound never panics
    for t in ["f32", "f64"] {
        let call = |a: &str, b: &str, c: &str| {
            let arg = |x: &str| match x {
                "nan" => format!("(/ 0.0_{t} 0.0_{t})"),
                _ => format!("{x}_{t}"),
            };
            format!("(clamp {} {} {})", arg(a), arg(b), arg(c))
        };
        for a in ["nan", "7.0"] {
            let reversed = call(a, "10.0", "5.0");
            assert_eq!(
                panic_kind("", &format!("(print (to_string {reversed}))")),
                Some("bad_bounds"),
                "{reversed}"
            );
        }
        for (a, b, c) in [
            ("nan", "5.0", "10.0"),
            ("nan", "5.0", "5.0"),
            ("7.0", "nan", "10.0"),
            ("7.0", "nan", "5.0"),
            ("7.0", "5.0", "nan"),
            ("7.0", "10.0", "nan"),
            ("7.0", "nan", "nan"),
            ("nan", "nan", "5.0"),
            ("nan", "10.0", "nan"),
            ("nan", "nan", "nan"),
        ] {
            let call = call(a, b, c);
            assert_eq!(shown("", &call), "nan", "{call}");
        }
    }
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
fn min_max_of_zeros() {
    // #min_max_clamp: -0.0 is less than 0.0, in either order. == cannot
    // tell them apart, but their text and 1 divided by them can
    for t in ["f32", "f64"] {
        for (call, zero, inverse) in [
            ("min 0.0 -0.0", "-0.0", "-inf"),
            ("min -0.0 0.0", "-0.0", "-inf"),
            ("min -0.0 -0.0", "-0.0", "-inf"),
            ("min 0.0 0.0", "0.0", "inf"),
            ("max 0.0 -0.0", "0.0", "inf"),
            ("max -0.0 0.0", "0.0", "inf"),
            ("max 0.0 0.0", "0.0", "inf"),
            ("max -0.0 -0.0", "-0.0", "-inf"),
        ] {
            let call = format!("({})", call.replace(".0", &format!(".0_{t}")));
            assert_eq!(shown("", &call), zero, "{call}");
            let divided = format!("(/ 1.0_{t} {call})");
            assert_eq!(shown("", &divided), inverse, "{divided}");
        }
    }
    // equal values other than zeros
    assert_eq!(shown("", "(min -1.5 -1.5)"), "-1.5");
    assert_eq!(shown("", "(max 1.5 1.5)"), "1.5");
    // only min and max order them: == and < do not, so neither do clamp
    // (#clamp) and a container's own min and max
    assert_eq!(shown("", "(== 0.0 -0.0)"), "true");
    assert_eq!(shown("", "(< -0.0 0.0)"), "false");
    assert_eq!(shown("", "(clamp -0.0 0.0 1.0)"), "-0.0");
    assert_eq!(shown("", "(clamp 0.0 -1.0 -0.0)"), "0.0");
    same("", "(min (list 0.0) (list -0.0))", "(list 0.0)");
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

/// Asserts what to_string gives for each expression, all in one program.
#[track_caller]
fn show_each(items: &str, cases: &[(&str, &str)]) {
    let body: String = cases
        .iter()
        .map(|(e, _)| format!("(print (to_string {e}))\n"))
        .collect();
    let r = run_main(items, &format!("(do\n{body})"));
    let lines: Vec<&str> = r.ok().lines().collect();
    assert_eq!(lines.len(), cases.len());
    for ((e, want), got) in cases.iter().zip(lines) {
        assert_eq!(got, *want, "{e}");
    }
}

/// Asserts that each expression panics with `kind`.
#[track_caller]
fn each_panics(kind: &str, cases: &[&str]) {
    for e in cases {
        let r = run_main(WIDE, &format!("(print (to_string {e}))"));
        assert_eq!(r.kind, Some(kind), "{e}: {:?}", r.failure);
    }
}

/// The ends of the ranges of the types of 128 and 256 bits.
const WIDE: &str = "
(define u128_max = 340282366920938463463374607431768211455_u128)
(define i128_max = 170141183460469231731687303715884105727_i128)
(define i128_min = -170141183460469231731687303715884105728_i128)
(define u256_max =
    115792089237316195423570985008687907853269984665640564039457584007913129639935_u256)
(define i256_max =
    57896044618658097711785492504343953926634992332820282019728792003956564819967_i256)
(define i256_min =
    -57896044618658097711785492504343953926634992332820282019728792003956564819968_i256)
";

#[test]
fn wide_integer_arithmetic() {
    // #fixed_size_integers, #integer_division, #pow, #abs_unsigned,
    // #zero_and_one, #comparison_traits
    show_each(
        WIDE,
        &[
            ("(+ 2_u128 3_u128)", "5"),
            ("(+ i128_max i128_min)", "-1"),
            ("(- u128_max u128_max)", "0"),
            (
                "(* 18446744073709551615_u128 18446744073709551615_u128)",
                "340282366920938463426481119284349108225",
            ),
            (
                "(* (as [u256] u128_max) (as [u256] u128_max))",
                "115792089237316195423570985008687907852589419931798687112530834793049593217025",
            ),
            (
                "(/ u256_max (as [u256] u128_max))",
                "340282366920938463463374607431768211457",
            ),
            ("(% u256_max (as [u256] u128_max))", "0"),
            ("(/ -7_i256 2_i256)", "-3"),
            ("(% -7_i256 2_i256)", "-1"),
            ("(% 7_i256 -2_i256)", "1"),
            ("(% i128_min -1_i128)", "0"),
            ("(% i256_min -1_i256)", "0"),
            (
                "(pow 2_u128 127)",
                "170141183460469231731687303715884105728",
            ),
            ("(== (pow -2_i128 127) i128_min)", "true"),
            ("(== (pow -2_i256 255) i256_min)", "true"),
            (
                "(pow 3_u256 161)",
                "65542350158517637872691969508970705427701150314738255642438471845988797065603",
            ),
            ("(pow 1_u256 4294967295)", "1"),
            ("(pow 0_i256 0)", "1"),
            ("(abs i128_max)", "170141183460469231731687303715884105727"),
            ("(abs -5_i256)", "5"),
            ("(abs 5_u256)", "5"),
            ("(neg i128_max)", "-170141183460469231731687303715884105727"),
            ("(neg 0_i256)", "0"),
            ("(+ (zero [u128]) (one [u128]))", "1"),
            ("(- (zero [i256]) (one [i256]))", "-1"),
            ("(== 5_u256 (+ 2_u256 3_u256))", "true"),
            ("(!= i128_min i128_max)", "true"),
            ("(< i256_min i256_max)", "true"),
            ("(< -5_i256 -6_i256)", "false"),
            ("(>= u128_max u128_max)", "true"),
            ("(min -3_i128 2_i128)", "-3"),
            (
                "(max u256_max 2_u256)",
                "115792089237316195423570985008687907853269984665640564039457584007913129639935",
            ),
            ("(clamp 11_u128 0_u128 10_u128)", "10"),
            ("(bineq -1_i256 -1_i256)", "true"),
        ],
    );
}

#[test]
fn wide_integer_overflow() {
    // #integer_overflow, #integer_division
    each_panics(
        "overflow",
        &[
            "(+ u128_max 1_u128)",
            "(+ i128_max 1_i128)",
            "(+ u256_max 1_u256)",
            "(+ i256_max 1_i256)",
            "(- 0_u128 1_u128)",
            "(- 0_u256 1_u256)",
            "(- i256_min 1_i256)",
            "(* u128_max 2_u128)",
            "(* u256_max u256_max)",
            "(/ i128_min -1_i128)",
            "(/ i256_min -1_i256)",
            "(neg i128_min)",
            "(neg i256_min)",
            "(abs i128_min)",
            "(abs i256_min)",
            "(pow 2_u128 128)",
            "(pow 2_i128 127)",
            "(pow 3_u256 162)",
            "(pow 2_u256 4294967295)",
        ],
    );
    each_panics(
        "division_by_zero",
        &["(/ 1_u256 0_u256)", "(% 1_i128 0_i128)"],
    );
    // the narrow types' own messages
    let r = run_main("", "(print (to_string (- 0_u128 1_u128)))");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:2: panic (overflow): the result of - does not fit in a u128")
    );
}

#[test]
fn wide_bitwise() {
    // #bitwise_types, #shift_amount, #shl_drops_bits, #shr_sign,
    // #shift_width
    show_each(
        WIDE,
        &[
            ("(== (bit_not 0_u128) u128_max)", "true"),
            ("(== (bit_not i256_max) i256_min)", "true"),
            ("(bit_not 5_i128)", "-6"),
            ("(bit_and -1_i256 255_i256)", "255"),
            (
                "(bit_or -18446744073709551616_i128 5_i128)",
                "-18446744073709551611",
            ),
            ("(bit_xor u256_max u256_max)", "0"),
            ("(bit_xor -1_i128 5_i128)", "-6"),
            ("(shl 3_u128)", "6"),
            ("(== (shl 1_i128 127) i128_min)", "true"),
            (
                "(shl 3_u128 127)",
                "170141183460469231731687303715884105728",
            ),
            (
                "(shl 1_u256 255)",
                "57896044618658097711785492504343953926634992332820282019728792003956564819968",
            ),
            ("(shr -7_i128)", "-4"),
            ("(shr i256_min 255)", "-1"),
            ("(shr u256_max 255)", "1"),
        ],
    );
    each_panics(
        "overflow",
        &[
            "(shl 1_u128 128)",
            "(shr 1_i128 128)",
            "(shl 1_i256 256)",
            "(shr 1_u256 256)",
        ],
    );
}

#[test]
fn wide_casts() {
    // #as_widens, #try_as, #wrap
    let some = |t: &str, e: &str, v: &str| {
        format!("(== (try_as [{t}] {e}) (Option.Some [{t}] value = {v}))")
    };
    let none = |t: &str, e: &str| format!("(== (try_as [{t}] {e}) (Option.None [{t}]))");
    let pairs = [
        some(
            "u128",
            "i128_max",
            "170141183460469231731687303715884105727",
        ),
        none("i128", "u128_max"),
        none("i128", "(shl 1_u256 127)"),
        none("u256", "-1_i256"),
        none("u128", "-1"),
        none("u64", "18446744073709551616_u128"),
        some("u64", "18446744073709551615_i256", "18446744073709551615"),
        // between integers and floats: only when no digit is lost
        none("f64", "9007199254740993_i128"),
        some("f64", "9007199254740992_i128", "9007199254740992.0"),
        some("f32", "(shl 1_u256 127)", "1.7014118e+38"),
        none("f32", "(shl 1_u256 128)"),
        none("u128", "1e40"),
        some("u256", "1e40", "10000000000000000303786028427003666890752"),
        some("i128", "-0.0", "0"),
        none("u256", "-1.0"),
        none("i256", "2.5"),
        none("i256", "(/ 1.0 0.0)"),
        some("i256", "3.0_f32", "3"),
    ];
    let mut cases: Vec<(&str, &str)> = pairs.iter().map(|e| (e.as_str(), "true")).collect();
    cases.extend([
        ("(as [i256] 'A')", "65"),
        ("(+ (as [u128] 7_usize) 1_u128)", "8"),
        (
            "(as [i128] 18446744073709551615_u64)",
            "18446744073709551615",
        ),
        (
            "(as [i256] i128_min)",
            "-170141183460469231731687303715884105728",
        ),
        ("(== (wrap [u128] -1) u128_max)", "true"),
        ("(== (wrap [u256] -1_i128) u256_max)", "true"),
        ("(wrap [i256] u256_max)", "-1"),
        ("(wrap [u8] u256_max)", "255"),
        ("(wrap [i64] 18446744073709551621_u128)", "5"),
        ("(wrap [i8] -129_i256)", "127"),
    ]);
    show_each(WIDE, &cases);
}

#[test]
fn every_cast_gives_its_types_form() {
    // the sum stops the run when a cast gives a value in another type's form
    let ints = [
        ("u8", 8, false),
        ("u16", 16, false),
        ("u32", 32, false),
        ("u64", 64, false),
        ("u128", 128, false),
        ("u256", 256, false),
        ("i8", 8, true),
        ("i16", 16, true),
        ("i32", 32, true),
        ("i64", 64, true),
        ("i128", 128, true),
        ("i256", 256, true),
        ("usize", 0, false),
        ("isize", 0, true),
    ];
    let floats = ["f32", "f64"];
    let number = |t: &str, n: u32| {
        if floats.contains(&t) {
            format!("{n}.0_{t}")
        } else {
            format!("{n}_{t}")
        }
    };
    let mut cases = Vec::new();
    let names = || ints.iter().map(|t| t.0).chain(floats);
    for to in names() {
        for from in names() {
            let sum = if floats.contains(&to) { "6.0" } else { "6" };
            let (x, one) = (number(from, 5), number(to, 1));
            cases.push((
                format!(
                    "(match (try_as [{to}] {x}) \
                     (Option.Some value = v) => (+ v {one}) (Option.None) => {one})"
                ),
                sum,
            ));
        }
    }
    for (to, to_bits, to_signed) in ints {
        for (from, bits, signed) in ints {
            let (x, one) = (number(from, 5), number(to, 1));
            cases.push((format!("(+ (wrap [{to}] {x}) {one})"), "6"));
            // #widen_impls: the size types apart
            let wider = if signed == to_signed {
                bits <= to_bits
            } else {
                to_signed && bits < to_bits
            };
            if wider && bits > 0 {
                cases.push((format!("(+ (as [{to}] {x}) {one})"), "6"));
            }
        }
    }
    let cases: Vec<(&str, &str)> = cases.iter().map(|(e, v)| (e.as_str(), *v)).collect();
    show_each("", &cases);
}

#[test]
fn wide_parse() {
    // #parse, #parse_error
    let hex = "f".repeat(64);
    let over = format!("1{hex}");
    let ok = |t: &str, text: &str, v: &str| {
        format!("(== (parse [{t}] \"{text}\") (Result.Ok [{t}] [ParseError] value = {v}))")
    };
    let err = |t: &str, text: &str, e: &str| {
        format!("(== (parse [{t}] \"{text}\") (Result.Error [{t}] [ParseError] error = {e}))")
    };
    let cases = [
        ok(
            "u128",
            "340282366920938463463374607431768211455",
            "u128_max",
        ),
        ok(
            "i128",
            "-170141183460469231731687303715884105728",
            "i128_min",
        ),
        ok("u256", &format!("0x{hex}"), "u256_max"),
        ok("i256", "-1_000", "-1000"),
        err("u256", &format!("0x{over}"), "(ParseError.OutOfRange)"),
        err("u256", "-1", "(ParseError.OutOfRange)"),
        err(
            "i128",
            "170141183460469231731687303715884105728",
            "(ParseError.OutOfRange)",
        ),
        err("u256", "1_x", "(ParseError.Invalid at = 1)"),
        err("i128", "", "(ParseError.Empty)"),
    ];
    let cases: Vec<(&str, &str)> = cases.iter().map(|e| (e.as_str(), "true")).collect();
    show_each(WIDE, &cases);
}

#[test]
fn wide_patterns() {
    // #literal_matches_equal, #pin_compares
    let items = format!(
        "{WIDE}
(define size = {{fn |n : u128 -> string|
    (match n
        0                                       => \"zero\"
        340282366920938463463374607431768211455 => \"max\"
        _                                       => \"other\")}})
(define sign = {{fn |n : [Option i256] -> string|
    (match n
        (Option.Some value = -1) => \"minus one\"
        (Option.Some value = _)  => \"other\"
        (Option.None)            => \"none\")}})
(define is_max = {{fn |n : u256 -> bool| (match n ^u256_max => true _ => false)}})"
    );
    show_each(
        &items,
        &[
            ("(size 0)", "zero"),
            ("(size u128_max)", "max"),
            ("(size (- u128_max 1_u128))", "other"),
            (
                "(sign (Option.Some value = (- 0_i256 1_i256)))",
                "minus one",
            ),
            ("(sign (Option.Some value = 1_i256))", "other"),
            ("(is_max (bit_not 0_u256))", "true"),
            ("(is_max 0_u256)", "false"),
        ],
    );
}

#[test]
fn wide_integers_in_containers_and_generic_code() {
    // #equality, #ordered_types, #zero_and_one
    let items = format!(
        "{WIDE}
(define sum_of = {{fn [forall T with [Add T] [Zero T]] |xs : [List T] -> T|
    (loop |i : usize = 0 total : T = (zero [T]) -> T|
        (match (get xs i)
            (Option.Some value = x) => (recur i = (+ i 1_usize) total = (+ total x))
            (Option.None)           => total))}})
(define factorial = {{fn fact |n : u256 -> u256|
    (if (== n 0_u256) 1 (* n (fact (- n 1_u256))))}})"
    );
    show_each(
        &items,
        &[
            ("(sum_of (list 1_u256 2_u256 3_u256))", "6"),
            ("(sum_of (list i128_min i128_max))", "-1"),
            ("(== (list 1_u128 u128_max) (list 1_u128 u128_max))", "true"),
            ("(< (list 1_u128 2_u128) (list 1_u128 3_u128))", "true"),
            (
                "(< (Option.Some value = i256_max) (Option.Some value = i256_min))",
                "false",
            ),
            (
                "(factorial 57)",
                "40526919504877216755680601905432322134980384796226602145184481280000000000000",
            ),
        ],
    );
    let r = run_main(&items, "(print (to_string (factorial 58)))");
    r.panics("overflow");
}

#[test]
fn the_widest_numbers_are_not_run_yet() {
    // Big and wide numbers: the type pass accepts them, and the evaluator
    // reports them as not supported yet
    let r = run_main("", "(print (to_string (as [ubig] 5_u32)))");
    assert_eq!(r.kind, None);
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:2: not supported by the interpreter yet: ubig")
    );
    for (e, t) in [
        ("5_ibig", "ibig"),
        ("2.5_f128", "f128"),
        ("(zero [f256])", "f256"),
        ("(try_as [ubig] 5_u128)", "ubig"),
    ] {
        let r = run_main("", &format!("(debug {e})"));
        assert_eq!(r.kind, None, "{e}");
        let want = format!("not supported by the interpreter yet: {t}");
        assert!(r.failure.as_ref().unwrap().ends_with(&want), "{e}");
    }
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

/// A usize past every index, which no usize literal can be
/// (`#size_types_checked_at_32`).
const LARGEST: &str = "(wrap [usize] 18446744073709551615_u64)";

#[test]
fn set_on_lists() {
    // #set, #set_returns_new_array
    let numbers = "(define numbers : [List i32] = (list 1 2 3))";
    let past = format!("(set numbers {LARGEST} 9)");
    for (expr, want) in [
        (
            "(set numbers 0 9)",
            "(Option.Some [List i32] value = (list 9 2 3))",
        ),
        (
            "(set numbers 2 9)",
            "(Option.Some [List i32] value = (list 1 2 9))",
        ),
        ("(set numbers 3 9)", "(Option.None [List i32])"),
        (&past, "(Option.None [List i32])"),
        ("(set (list [i32]) 0 9)", "(Option.None [List i32])"),
        // with its type arguments written, C first
        (
            "(set [List i32] numbers 1 9)",
            "(Option.Some [List i32] value = (list 1 9 3))",
        ),
        (
            "(set [Array u8 2] [u8] (array 1_u8 2_u8) 1 9)",
            "(Option.Some [Array u8 2] value = (array [u8] 1 9))",
        ),
    ] {
        same(numbers, expr, want);
    }
    // the old list is unchanged
    let r = run_main(
        numbers,
        "(do (let changed = (set numbers 0 9)) (print (to_string (== numbers (list 1 2 3)))))",
    );
    assert_eq!(r.ok(), "true\n");
    // generic code can replace an item of either
    let first = "(define with_first = {fn [forall C T with [SetItem C T]] |c : C x : T -> [Option C]| (set c 0 x)})";
    same(
        first,
        "(with_first (list 1 2) 9)",
        "(Option.Some [List i32] value = (list 9 2))",
    );
    same(
        first,
        "(with_first (array 1 2) 9)",
        "(Option.Some [Array i32 2] value = (array 9 2))",
    );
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
                 (impl [PartialEq Point]\n\
                     == = {fn |a : Point b : Point -> bool| (== a.x b.x)})\n\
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
fn containers_of_never_compare() {
    // #equality, #ordered_types: Never implements both traits, so a type
    // that holds it does
    compares(
        "",
        &[
            ("(== (list [Never]) (list [Never]))", true),
            ("(< (list [Never]) (list [Never]))", false),
            ("(<= (list [Never]) (list [Never]))", true),
            ("(== (Option.None [Never]) (Option.None [Never]))", true),
            ("(< (Option.None [Never]) (Option.None [Never]))", false),
            ("(== (array [Never]) (array [Never]))", true),
            (
                "(== (Pair (list [Never]) 1) (Pair (list [Never]) 2))",
                false,
            ),
            (
                "(== (Result.Ok [i32] [Never] value = 1) (Result.Ok [i32] [Never] value = 1))",
                true,
            ),
        ],
    );
    // #checked_once: a copy at Never compiles as any other does
    compares(
        "(define eq = {fn [forall T with [PartialEq T]] |a : [List T] b : [List T] -> bool|
            (== a b)})",
        &[("(eq [Never] (list [Never]) (list [Never]))", true)],
    );
    assert_eq!(shown("", "(len (list [Never]))"), "0");
    assert_eq!(
        shown(
            "",
            "(len (map (list [i32]) {fn |x : i32 -> Never| (panic \"no\")}))"
        ),
        "0"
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

#[test]
fn len_push_filter() {
    // #len, #push, #filter, #len_push_filter_traits
    let items = "(define numbers : [List i32] = (list 1 2 3))\n\
                 (define four = (push numbers 4))\n\
                 (define five = (push numbers 5))\n\
                 (define evens = {fn |n : u32 -> [List u32]|\n\
                     (loop |i : u32 = 0 out : [List u32] = (list [u32]) -> [List u32]|\n\
                         (if (< i n) (recur i = (+ i 2_u32) out = (push out i)) out))})\n\
                 (define is_empty = {fn [forall C with [Len C]] |c : C -> bool| (== (len c) 0_usize)})\n\
                 (define nan = (/ 0.0 0.0))\n\
                 (define small = {fn |n : i32 -> bool| (< n 2)})";
    compares(
        items,
        &[
            ("(== (len numbers) 3_usize)", true),
            ("(== (len (list [u8])) 0_usize)", true),
            ("(== (len (array 4 5)) 2_usize)", true),
            ("(== (len (array [u8])) 0_usize)", true),
            ("(is_empty (list [u8]))", true),
            ("(is_empty (array 1))", false),
            // two pushes to one list share nothing a program can see
            ("(== four (list 1 2 3 4))", true),
            ("(== five (list 1 2 3 5))", true),
            ("(== numbers (list 1 2 3))", true),
            ("(== (push four 5) (list 1 2 3 4 5))", true),
            ("(== four five)", false),
            ("(== (push (list [string]) \"a\") (list \"a\"))", true),
            ("(== (evens 7) (list [u32] 0 2 4 6))", true),
            // set on a list with room to grow, then a push to the old list
            (
                "(== (set four 3 9) (Option.Some [List i32] value = (list 1 2 3 9)))",
                true,
            ),
            ("(== (push four 6) (list 1 2 3 4 6))", true),
            (
                "(== (filter numbers {fn |n : i32 -> bool| (!= n 2)}) (list 1 3))",
                true,
            ),
            ("(== (filter (list 5 6) small) (list [i32]))", true),
            ("(== (filter (list 1 0) small) (list 1 0))", true),
            ("(== (filter (list [i32]) small) (list [i32]))", true),
            (
                "(== (filter (list 1.0 nan 2.0) {fn |x : f64 -> bool| (== x x)}) (list 1.0 2.0))",
                true,
            ),
        ],
    );
}

#[test]
fn a_push_does_not_change_the_array_a_list_came_from() {
    // #to_list, #push, #array_length_in_type
    let r = run_main(
        "(define a = (array 1 2))",
        "(do (let l = (push (to_list a) 3))\n\
             (debug a)\n\
             (debug l)\n\
             (debug (len a)))",
    );
    r.ok();
    assert_eq!(r.err, "(array 1 2)\n(list 1 2 3)\n2\n");
}

#[test]
fn an_item_may_hold_the_list_it_is_pushed_to() {
    // #acyclic_values: the item holds the list as it was
    let r = run_main(
        "(struct Tree |kids : [List Tree]|)\n\
         (define leaf = (Tree kids = (list [Tree])))",
        "(do (let one = (push (list [Tree]) leaf))\n\
             (let two = (push one (Tree kids = one)))\n\
             (debug (len two))\n\
             (debug two.1))",
    );
    r.ok();
    assert_eq!(
        r.err,
        "2\n(main::Tree\n    kids = (list\n        (main::Tree\n            kids = (list [main::Tree]))))\n"
    );
}

#[test]
fn map_fold_zip_on_lists() {
    // #map_items, #fold, #zip
    let items = "(define both = {fn |a : i32 b : i32 -> i32| (+ (* a 100) b)})";
    compares(
        items,
        &[
            (
                "(== (map (list 1 2) to_string [i32]) (list \"1\" \"2\"))",
                true,
            ),
            (
                "(== (map (list [i32]) to_string [i32]) (list [string]))",
                true,
            ),
            // the order shows in the text
            (
                "(== (fold (list \"a\" \"bc\" \"d\") \"-\" + [string]) \"-abcd\")",
                true,
            ),
            ("(== (fold (list [i32]) 7 + [i32]) 7)", true),
            // as long as the shorter list
            (
                "(== (zip (list 1 2 3) (list 10 20) both) (list 110 220))",
                true,
            ),
            (
                "(== (zip (list 1 2) (list 10 20 30) both) (list 110 220))",
                true,
            ),
            ("(== (zip (list 1) (list [i32]) both) (list [i32]))", true),
            ("(== (zip (list [i32]) (list 1) both) (list [i32]))", true),
            (
                "(== (zip (list 1 2) (list \"a\" \"b\") Pair [i32] [string]) (list (Pair 1 \"a\") (Pair 2 \"b\")))",
                true,
            ),
        ],
    );
}

#[test]
fn list_operations_call_their_function_once_for_each_item_in_order() {
    // #filter, #map_items, #fold, #zip
    let items = "(define seen = {fn |n : i32 -> i32| (do (print (to_string n)) n)})";
    for (expr, calls) in [
        (
            "(filter (list 1 2 3) {fn |n : i32 -> bool| (> (seen n) 1)})",
            "1\n2\n3\n",
        ),
        ("(map (list 1 2 3) seen)", "1\n2\n3\n"),
        (
            "(fold (list 1 2 3) 0 {fn |sum : i32 n : i32 -> i32| (+ sum (seen n))})",
            "1\n2\n3\n",
        ),
        // never past the shorter list
        (
            "(zip (list 1 2 3) (list 4 5) {fn |a : i32 b : i32 -> i32| (seen (+ (* a 10) b))})",
            "14\n25\n",
        ),
    ] {
        let r = run_main(items, &format!("(do (let x = {expr}) ())"));
        assert_eq!(r.ok(), calls, "{expr}");
    }
}

#[test]
fn a_panic_in_a_list_operations_function_keeps_its_line() {
    // #exit_codes: the program's line, not the prelude's
    let items = "(define bad = {fn |n : u8 -> u8|\n(+ n 200_u8)})";
    for expr in [
        "(filter (list 1_u8 100_u8) {fn |n : u8 -> bool| (== (bad n) 0_u8)})",
        "(map (list 1_u8 100_u8) bad)",
        "(fold (list 1_u8 100_u8) 0_u8 {fn |_ : u8 n : u8 -> u8| (bad n)})",
        "(zip (list 1_u8 100_u8) (list 1 2) {fn |n : u8 _ : i32 -> u8| (bad n)})",
    ] {
        let r = run_main(items, &format!("(do (let x = {expr}) ())"));
        assert_eq!(
            r.failure.as_deref(),
            Some("src/main.tsc:2: panic (overflow): the result of + does not fit in a u8"),
            "{expr}"
        );
    }
}

#[test]
fn long_lists_grow_in_linear_time_and_no_stack() {
    // #tail_recur_is_jump: each body is a loop. Copying the list at each
    // push would take minutes here.
    let items = "(define pushed = {fn |n : usize -> [List usize]|\n\
                     (loop |i : usize = 0 out : [List usize] = (list [usize]) -> [List usize]|\n\
                         (if (< i n) (recur i = (+ i 1_usize) out = (push out i)) out))})\n\
                 (define long = (pushed 200000))\n\
                 (define again = (fold long (list [usize]) push [[List usize]]))\n\
                 (define even = {fn |n : usize -> bool| (== (% n 2_usize) 0_usize)})\n\
                 (define one_more = {fn |n : usize -> usize| (+ n 1_usize)})\n\
                 (define first_changed = {fn |c : [Option [List usize]] -> usize|\n\
                     (match c (Option.Some xs) => (+ (len xs) xs.0) _ => 0_usize)})";
    compares(
        items,
        &[
            ("(== (len long) 200000_usize)", true),
            ("(== again long)", true),
            ("(== (len (filter long even)) 100000_usize)", true),
            (
                "(== (get (map long one_more) 199999) (Option.Some value = 200000_usize))",
                true,
            ),
            ("(== (len (zip long again + [usize])) 200000_usize)", true),
            ("(== (fold long 0_usize max [usize]) 199999_usize)", true),
            (
                "(== (first_changed (set long 0 5_usize)) 200005_usize)",
                true,
            ),
        ],
    );
}

#[test]
fn strings_are_read_by_byte() {
    // #string_bytes, #utf8_strings
    let past = format!("(== (get \"ab\" {LARGEST}) (Option.None [u8]))");
    // a char past ASCII is bytes of 128 and up, so none is whitespace
    let items = "(define space = {fn |b : u8 -> bool| (or (== b 32_u8) (== b 9_u8))})\n\
                 (struct Words |count : u32 inside : bool|)\n\
                 (define words = {fn |s : string -> u32|\n\
                     (Words.count (fold s (Words count = 0 inside = false) {fn |w : Words b : u8 -> Words|\n\
                         (if (space b)\n\
                             (Words ..w inside = false)\n\
                             (Words count = (if w.inside w.count (+ w.count 1_u32)) inside = true))}))})\n\
                 (define bytes = {fn |s : string -> [List u8]| (fold s (list [u8]) push [[List u8]])})\n\
                 (define is_empty = {fn [forall C with [Len C]] |c : C -> bool| (== (len c) 0_usize)})";
    compares(
        items,
        &[
            ("(== (len \"日本\") 6_usize)", true),
            ("(== (len \"\") 0_usize)", true),
            ("(is_empty \"\")", true),
            ("(is_empty \"a\")", false),
            (
                "(== (get \"héllo\" 1) (Option.Some [u8] value = 195))",
                true,
            ),
            (
                "(== (get \"héllo\" 5) (Option.Some [u8] value = 111))",
                true,
            ),
            ("(== (get \"héllo\" 6) (Option.None [u8]))", true),
            ("(== (get \"\" 0) (Option.None [u8]))", true),
            (&past, true),
            ("(== (bytes \"hé\") (list [u8] 104 195 169))", true),
            ("(== (bytes \"\") (list [u8]))", true),
            ("(== (words \"日本 語\\tabc\") 3_u32)", true),
            ("(== (words \"  a  b \") 2_u32)", true),
            ("(== (words \"\") 0_u32)", true),
        ],
    );
}
