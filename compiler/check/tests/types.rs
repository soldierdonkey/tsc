//! The type pass: the spec's `type:` and `error:` examples under
//! `#literal_types` and `#type_arguments`, each test naming the ids it
//! checks. An example's top-level expression or let is written as a
//! define here, and its error is checked by line and category; the wording
//! of a report is open (`#open_error_categories`).

mod common;

use common::typed;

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
