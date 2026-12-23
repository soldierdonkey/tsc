//! The prelude, `std::prelude` (`#prelude`): its names in every module,
//! intrinsic entries, and the impls of its traits for the built-in types.
//! Each test names the ids it checks.

mod common;

use check::builtins::{BUILTINS, BuiltinKind, intrinsic, lookup};
use common::{check_main, typed};

/// The rendered reports of a program, which must be exactly these.
#[track_caller]
fn reports(text: &str, want: &[&str]) {
    let t = typed(text);
    assert_eq!(t.reports, want);
}

#[test]
fn the_prelude_checks_with_no_diagnostic() {
    // #prelude_module, #prelude_impls_written_out
    reports("", &[]);
}

#[test]
fn prelude_names_are_in_every_module() {
    // #prelude_module: unqualified, or qualified with no mod form
    reports(
        "(define a = (+ 2 3))\n\
         (define b = (std::prelude::+ 2 3))\n\
         (define c = {fn [forall T with [std::prelude::Num T]] |x : T -> T| x})",
        &[],
    );
}

#[test]
fn a_prelude_name_cannot_be_taken() {
    // #unique_top_level_names, #method_not_builtin_name, #trait_names
    let c = check_main(
        "(define scale = 2.0)\n\
         (struct Add |n : u8|)\n\
         (trait [VecAdd T] + : [T T -> T])\n\
         (define f = {fn |-> u8| (do (let Num = 1_u8) Num)})\n\
         (define main = {fn |-> Unit| ()})\n",
    );
    assert_eq!(
        c.reports,
        [
            "src/main.tsc:1: error (name): scale is already bound, as Scale's method in the prelude",
            "src/main.tsc:2: error (name): Add is already bound, in the prelude",
            "src/main.tsc:3: error (name): + is already bound, as Add's method in the prelude",
            "src/main.tsc:4: error (name): Num is a trait, and a trait's name cannot be hidden",
        ]
    );
}

#[test]
fn intrinsic_is_only_for_the_prelude() {
    // #intrinsic
    reports(
        "(struct Meters |n : f64|)\n(impl [Add Meters]\n    + = intrinsic)",
        &["src/main.tsc:3: error (impl): intrinsic is only allowed in the prelude"],
    );
    reports(
        "(define x = intrinsic)",
        &["src/main.tsc:1: error (syntax): intrinsic is a keyword, not a value"],
    );
}

#[test]
fn panic_kind_is_only_for_the_prelude() {
    // #panic_kind
    reports(
        "(define main = {fn |-> Unit| (panic \"x\" kind = bad_bounds)})",
        &["src/main.tsc:1: error (name): panic's kind is only allowed in the prelude"],
    );
}

#[test]
fn the_built_in_types_have_the_spec_impls() {
    // #arithmetic_traits, #abs_unsigned, #num_bundle, #string_plus,
    // #ordered_types, #comparison_traits, #bitwise_types,
    // #no_widening_to_floats, #try_as, #wrap
    reports(
        "(define a = (abs 5_u32))\n\
         (define b = (< \"a\" \"b\"))\n\
         (define c = (< (Pair 1 'a') (Pair 1 'b')))\n\
         (define d = (try_as [f64] 7))\n\
         (define e = (as [i64] 'A'))\n\
         (define f = (bit_and 6_usize 3_usize))\n\
         (define g = (!= 1 2))",
        &[],
    );
    reports(
        "(define a = (neg 5_u32))\n\
         (define b = (as [f64] 7))\n\
         (define c = (wrap [u8] 2.5))\n\
         (define d = (bit_and 1.0 3.0))\n\
         (define e = (powf 2 3))\n\
         (define f = (< (Result.Ok [i32] [string] value = 1) (Result.Ok [i32] [string] value = 2)))",
        &[
            "src/main.tsc:1: error (impl): u32 has no Neg impl",
            "src/main.tsc:2: error (impl): no Widen impl takes f64 and i32",
            "src/main.tsc:3: error (impl): no Wrap impl takes u8 and f64",
            "src/main.tsc:4: error (impl): f64 has no BitAnd impl",
            "src/main.tsc:5: error (impl): i32 has no PowFloat impl",
            "src/main.tsc:6: error (impl): [Result i32 string] has no PartialOrd impl",
        ],
    );
}

#[test]
fn bounds_on_the_bundles() {
    // #num_bundle, #comparison_traits: floats are not Ord, strings not Num
    reports(
        "(define mean = {fn [forall T with [Num T]] |a : T b : T -> T|\n\
             (/ (+ a b) (+ (one [T]) (one [T])))})\n\
         (define sort_key = {fn [forall T with [Ord T]] |x : T -> T| x})\n\
         (define a = (mean 3.0 4.0))\n\
         (define b = (mean \"a\" \"b\"))\n\
         (define c = (sort_key 2.5))\n\
         (define d = (sort_key \"x\"))",
        &[
            "src/main.tsc:5: error (impl): string has no Num impl",
            "src/main.tsc:6: error (impl): f64 has no Ord impl",
        ],
    );
}

#[test]
fn list_operations_are_prelude_methods() {
    // #set, #len_push_filter_traits: traits' methods, so C is each one's
    // first type argument, and settles T
    reports(
        "(define a = set [Array u8 3])\n\
         (define b = set [List u8] [u8])\n\
         (define c = (set (array 1 2) 0 9))\n\
         (define d = push [List u8])\n\
         (define e = len [Array u8 3])\n\
         (define f = filter [List u8])",
        &[],
    );
    reports(
        "(struct SetItem |n : u8|)\n\
         (define set = 1)\n\
         (define len = 1)\n\
         (struct Filter |n : u8|)\n\
         (trait [Stack C] push : [C -> C])",
        &[
            "src/main.tsc:1: error (name): SetItem is already bound, in the prelude",
            "src/main.tsc:2: error (name): set is already bound, as SetItem's method in the prelude",
            "src/main.tsc:3: error (name): len is already bound, as Len's method in the prelude",
            "src/main.tsc:4: error (name): Filter is already bound, in the prelude",
            "src/main.tsc:5: error (name): push is already bound, as Push's method in the prelude",
        ],
    );
    reports(
        "(define a = (set \"ab\" 0 65_u8))\n\
         (define b = set)\n\
         (define c = (push (array 1 2) 3))\n\
         (define d = (push (list [u8] 1) 5))\n\
         (define e = (filter (array 1 2) {fn |n : i32 -> bool| true}))",
        &[
            "src/main.tsc:1: error (impl): string has no SetItem impl",
            "src/main.tsc:2: error (type): nothing settles C or T; write set [C] [T]",
            "src/main.tsc:3: error (impl): [Array i32 2] has no Push impl",
            "src/main.tsc:4: error (type_mismatch): T is i32 as given, but the impl [Push [List T] T] gives u8",
            "src/main.tsc:5: error (impl): [Array i32 2] has no Filter impl",
        ],
    );
    // #string_bytes: a string is only read
    reports(
        "(define a = (len \"ab\"))\n\
         (define b = len [string])\n\
         (define c = get [string])\n\
         (define d = (push \"ab\" 65_u8))\n\
         (define e = (filter \"ab\" {fn |b : u8 -> bool| true}))",
        &[
            "src/main.tsc:4: error (impl): string has no Push impl",
            "src/main.tsc:5: error (impl): string has no Filter impl",
        ],
    );
    // #string_bytes; and #zip: a list and an array have no impl. The impl is
    // missing, so no type argument for Out is asked for
    reports(
        "(define a = (map \"ab\" to_string [u8]))\n\
         (define b = (zip (list 1) (array 1) + [i32]))\n\
         (define c = (zip (array 1 2 3) (array 4 5) + [i32]))\n\
         (define d = map [string] [[u8 -> string]])\n\
         (define e = (unbox 5))\n\
         (define f = (map \"ab\" to_string))",
        &[
            "src/main.tsc:1: error (impl): no MapItems impl takes string and [u8 -> string]",
            "src/main.tsc:2: error (impl): no Zip impl takes [List i32] and [Array i32 1] and [i32 i32 -> i32]",
            "src/main.tsc:3: error (impl): no Zip impl takes [Array i32 3] and [Array i32 2] and [i32 i32 -> i32]",
            "src/main.tsc:4: error (impl): no MapItems impl takes string and [u8 -> string]",
            "src/main.tsc:5: error (impl): i32 has no Unbox impl",
            "src/main.tsc:6: error (type): nothing settles T; write to_string [T]",
        ],
    );
}

#[test]
fn functions_still_cannot_be_compared() {
    // #functions_not_comparable
    reports(
        "(define f = {fn |-> u8| 1_u8})\n(define a = (== f f))",
        &["src/main.tsc:2: error (impl): functions cannot be compared"],
    );
}

#[test]
fn every_built_in_that_can_be_a_value_has_a_type() {
    // #builtin_function_text, #method_text: its text has its type. value_of
    // has a type for each kind, and panic_kind is never a value
    let t = typed("");
    let types = &t.c.program.as_ref().unwrap().builtin_types;
    for b in BUILTINS {
        let id = match b.kind {
            BuiltinKind::Function if b.name != "value_of" => lookup(b.name),
            BuiltinKind::Intrinsic if b.name != "panic_kind" => intrinsic(b.name),
            _ => continue,
        };
        assert!(types.contains_key(&id.unwrap()), "{} has no type", b.name);
    }
}
