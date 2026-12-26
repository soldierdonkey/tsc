//! A program's own traits and impls (`#traits`, `#impls`, `#impl_lookup`),
//! and monomorphization (`#monomorphization`, `#method_dependencies`). Each
//! test names the ids it checks.

mod common;

use common::{follows, typed, typed_files};

fn assert_errors(t: &common::Typed, want: &[&str]) {
    assert_eq!(t.errors, want, "\n{}", t.reports.join("\n"));
}

const SHAPES: &str = "(struct Circle |r : f64|)
(struct Square |side : f64|)
(trait [Shape T]
    area : [T -> f64]
    double_area = {fn |s : T -> f64| (* (area s) 2.0)})
(impl [Shape Circle]
    area = {fn |c : Circle -> f64| (* 3.14 (* c.r c.r))})
(impl [Shape Square]
    area = {fn |s : Square -> f64| (* s.side s.side)}
    double_area = {fn |s : Square -> f64| (* 2.0 (* s.side s.side))})
";

#[test]
fn a_call_uses_the_impl_for_its_types() {
    // #impl_header, #impl_completeness, #method_is_generic,
    // #bounds_proved_at_call
    let t = typed(&format!(
        "{SHAPES}(define a = (area (Circle r = 1.0)))\n\
         (define b = (double_area (Square side = 2.0)))\n\
         (define c = (area 5.0))\n\
         (define m = area)"
    ));
    // a method bound to a name needs its type argument
    // (#unsettled_type_parameter)
    assert_errors(&t, &["13 impl", "14 type"]);
    assert_eq!(
        t.reports[0],
        "src/main.tsc:13: error (impl): f64 has no Shape impl"
    );
    assert_eq!(t.ty("a"), "f64");
}

#[test]
fn an_impl_gives_every_required_method_at_its_type() {
    // #impl_completeness, #impl_method_types, #impl_parameters_in_header,
    // #optional_parameters
    let t = typed(&format!(
        "{SHAPES}(struct Dot |x : f64|)\n\
         (impl [Shape Dot])\n\
         (trait [Show T] show : [T -> string])\n\
         (impl [Show Square] show = {{fn |s : Square n : u32 -> string| \"square\"}})\n\
         (trait [Grow T] grow : [T f64 = _ -> T])\n\
         (impl [Grow Circle] grow = {{fn |c : Circle by : f64 = 1.0 -> Circle| (Circle r = (+ c.r by))}})\n\
         (impl [Grow Square] grow = {{fn |s : Square by : f64 -> Square| (Square side = (+ s.side by))}})\n\
         (define a = (grow (Circle r = 1.0)))\n\
         (define b = (grow (Circle r = 1.0) 0.5))"
    ));
    assert_errors(&t, &["12 impl", "14 impl", "17 impl"]);
    assert_eq!(t.ty("a"), "Circle");
}

#[test]
fn an_impl_whose_header_fails_is_reported_once() {
    // #lt_le_built_in, #generic_type_use, #no_reused_type_parameters: also
    // where its forall list has an error of its own. One of Lt or Le is wrong
    // whatever its arguments are
    let t = typed(
        "(struct [V (N : usize)] |n : usize|)
(trait [Leng T (N : usize)] given T)
(impl [Lt 5 3])
(impl [forall (N : usize)] [Leng [V N]])
(impl [forall T T] [Leng [List T]])
(impl [Leng u8 5])
(impl [Lt 1])
(impl [Le 1 2 3])
(impl [Lt true 3])
(impl [forall T] [Le T 3])
(impl [forall T T] [Lt 1 2])
(impl [Lt nope 3])
(impl [Lt (- 1 2) 3])",
    );
    let built_in = |line: usize, name: &str| {
        format!(
            "src/main.tsc:{line}: error (impl): {name} is built in; a program writes no impl of it"
        )
    };
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:12: error (name): nope is not bound",
            &built_in(3, "Lt"),
            "src/main.tsc:4: error (type): Leng takes two type arguments",
            "src/main.tsc:5: error (type): T is already a type parameter here",
            "src/main.tsc:5: error (type): Leng takes two type arguments",
            &built_in(7, "Lt"),
            &built_in(8, "Le"),
            &built_in(9, "Lt"),
            &built_in(10, "Le"),
            "src/main.tsc:11: error (type): T is already a type parameter here",
            &built_in(11, "Lt"),
            &built_in(12, "Lt"),
            &built_in(13, "Lt"),
        ]
    );
}

#[test]
fn each_wrong_name_after_given_is_reported_once() {
    // #given_list, #no_reused_type_parameters
    let no = |n: &str| format!("name: {n} is not a parameter of Pad");
    let twice = |n: &str| format!("type: {n} is named twice after given");
    let reused = || "type: T is already a type parameter here".to_string();
    let every = || "type: given names every parameter".to_string();
    let order =
        || "type: the inputs come first in the header, and the outputs after them".to_string();
    let bare = || "syntax: a trait's header is written [Name T...]".to_string();
    let empty = || "syntax: a header in [ ] declares one or more parameters".to_string();
    let pad = "[Pad T (M : usize)]";
    let table = [
        (pad, "T", vec![]),
        (pad, "U T", vec![no("U")]),
        (pad, "T U", vec![no("U")]),
        (pad, "M U", vec![no("U")]),
        (pad, "U", vec![no("U")]),
        (pad, "U V", vec![no("U"), no("V")]),
        (pad, "U V W", vec![no("U"), no("V"), no("W")]),
        (pad, "T U U", vec![no("U"), no("U")]),
        (pad, "T U M", vec![no("U"), every()]),
        (pad, "T M U", vec![no("U"), every()]),
        (pad, "U T M", vec![no("U"), every()]),
        (pad, "T u8", vec![no("u8")]),
        (pad, "T Pad", vec![no("Pad")]),
        (pad, "T T", vec![twice("T")]),
        (pad, "T T T", vec![twice("T"), twice("T")]),
        (pad, "T M T", vec![twice("T"), every()]),
        (pad, "M M", vec![twice("M"), order()]),
        (pad, "T M", vec![every()]),
        (pad, "M T", vec![every()]),
        (pad, "M", vec![order()]),
        (pad, "T T U", vec![no("U"), twice("T")]),
        ("[Pad T]", "T", vec![every()]),
        ("[Pad T T]", "T", vec![reused()]),
        ("[Pad T T]", "T T", vec![reused(), twice("T")]),
        ("[Pad T T (M : usize)]", "T", vec![reused()]),
        ("[Pad T T (M : usize)]", "T M", vec![reused()]),
        ("[Pad A B C]", "A B", vec![]),
        ("[Pad A B C]", "B A", vec![]),
        ("[Pad A B C]", "A C", vec![order()]),
        ("[Pad A B C]", "U B", vec![no("U")]),
        // the parameters are what is missing
        ("[Pad]", "T", vec![empty()]),
        ("[Pad]", "T T", vec![empty()]),
        ("Pad", "T", vec![bare()]),
        ("Pad", "T U", vec![bare()]),
    ];
    for (header, given, want) in table {
        let output = match header.contains("M :") {
            true => "[Array u8 M]",
            false => "u8",
        };
        let t = typed(&format!(
            "(trait {header} given {given} pad : [u8 -> {output}])"
        ));
        let want: Vec<String> = want
            .iter()
            .map(|w| {
                let (category, message) = w.split_once(": ").unwrap();
                format!("src/main.tsc:1: error ({category}): {message}")
            })
            .collect();
        assert_eq!(t.reports, want, "{header} given {given}");
    }
}

#[test]
fn a_wrong_given_leaves_its_uses_quiet() {
    // #given_list: which parameters are inputs is not known, so no goal of the
    // trait has a report of its own
    let uses = "
(impl [Pad u8 2] pad = {fn |x : u8 -> [Array u8 2]| (array x x)})
(define a = (pad 1_u8))
(define b : u8 = (at [0] (pad 1_u8)))
(define c = {fn [forall T (M : usize) with [Pad T M]] |x : T -> [Array u8 M]| (pad x)})
(define d = (c 1_u8))
(define e = (pad true))";
    let with = |header: &str, given: &str, uses: &str| {
        typed(&format!(
            "(trait {header} given {given} pad : [T -> [Array u8 M]]){uses}"
        ))
    };
    let pad = "[Pad T (M : usize)]";
    let unknown = "src/main.tsc:1: error (name): U is not a parameter of Pad";
    let every = "src/main.tsc:1: error (type): given names every parameter";
    let order = "src/main.tsc:1: error (type): the inputs come first in the header, and the outputs after them";
    let no_impl = "src/main.tsc:7: error (impl): bool has no Pad impl";
    for (given, want) in [
        ("T U", vec![unknown]),
        ("U", vec![unknown]),
        ("T M", vec![every]),
        ("M", vec![order]),
        ("T U M", vec![unknown, every]),
        // a repeat leaves no doubt
        (
            "T T",
            vec![
                "src/main.tsc:1: error (type): T is named twice after given",
                no_impl,
            ],
        ),
        ("T", vec![no_impl]),
    ] {
        assert_eq!(with(pad, given, uses).reports, want, "given {given}");
    }
    // so has a trait whose header lacks its parameters
    let t = with("Pad", "T", uses);
    assert_eq!(
        t.reports,
        ["src/main.tsc:1: error (syntax): a trait's header is written [Name T...]"]
    );

    // a wrong output is no reason for an entry's error
    let t = with(
        pad,
        "T U",
        "\n(impl [Pad u8 2] pad = {fn |x : u8 -> u8| x})",
    );
    assert_errors(&t, &["1 name", "2 impl"]);

    // inputs that come last
    let t = typed(
        "(trait [Blend Out L R] given L R blend : [L R -> Out])
(impl [Blend f64 u8 u8] blend = {fn |a : u8 b : u8 -> f64| 1.0})
(impl [Blend f64 u8 bool] blend = {fn |a : u8 b : bool -> f64| 1.0})
(define a = (blend 1_u8 true))
(define b = {fn [forall O L R with [Blend O L R]] |x : L y : R -> O| (blend x y)})
(define c = (b 1_u8 2_u8))",
    );
    assert_eq!(t.reports, [order]);
}

#[test]
fn a_bound_on_a_trait_with_a_wrong_given_is_quiet() {
    // #given_list, #lookup_by_inputs, #supertraits_implied: an impl whose
    // bound has such a trait, a supertrait, and a use with no call
    let with = |given: &str| {
        typed(&format!(
            "(trait [Pad T (M : usize)] given {given} pad : [T -> [Array u8 M]])
(impl [Pad u8 2] pad = {{fn |x : u8 -> [Array u8 2]| (array x x)}})
(trait [Sh T] sh : [T -> usize])
(impl [Sh u8] sh = {{fn |x : u8 -> usize| 1}})
(impl [forall T with [Pad T 2]] [Sh [List T]]
    sh = {{fn |x : [List T] -> usize| (len x)}})
(define a = (sh (list 1_u8)))
(define b = (sh 1_u8))
(trait [Sub T (M : usize)] given T with [Pad T M] sub : [T -> [Array u8 M]])
(impl [Sub u8 2] sub = {{fn |x : u8 -> [Array u8 2]| (pad x)}})
(define c = (sub 1_u8))
(define d = {{fn [forall T (M : usize) with [Sub T M]] |x : T -> [Array u8 M]| (pad x)}})
(define e = (d 1_u8))
(define f = {{do (let f = pad [u8] [2]) f}})
(define g : u8 = (at [0] (f 1)))"
        ))
    };
    assert_errors(&with("T"), &[]);
    assert_eq!(
        with("T U").reports,
        ["src/main.tsc:1: error (name): U is not a parameter of Pad"]
    );
}

#[test]
fn what_a_wrong_bound_may_prove_is_quiet() {
    // #bounds_prove_in_body, #supertraits_implied, #facts_in_scope: what a
    // bound with an error asks for is not known, so a goal on a parameter that
    // it may be about has no report
    let at = |line: usize, message: &str| format!("src/main.tsc:{line}: error {message}");
    let name = |line: usize, n: &str| at(line, &format!("(name): {n} is not bound"));
    let shw = "(trait [Shw T] shw : [T -> string])
(impl [Shw u8] shw = {fn |x : u8 -> string| \"a\"})
(impl [forall T with [Shw T]] [Shw [List T]] shw = {fn |x : [List T] -> string| \"b\"})
(trait [Cut T Out] given T cut : [T -> Out])
(trait [Leng T (N : usize)] given T leng : [T -> [Array u8 N]])
";
    let empty = "(syntax): a header in [ ] declares one or more parameters";
    let bare = "(syntax): a trait's header is written [Name T...]";
    for (text, want) in [
        // a trait whose header lacks its parameters, in a bound
        (
            "(trait [Key] with [PartialEq T] key : [T -> u8])
(define same = {fn [forall T with [Key T]] |a : T b : T -> bool| (== a b)})
(define z = (same 1_u8 2_u8))",
            vec![at(6, empty)],
        ),
        (
            "(trait Key with [PartialEq T] key : [T -> u8])
(define same = {fn [forall T with [Key T]] |a : T b : T -> bool| (== a b)})",
            vec![at(6, bare)],
        ),
        // of an impl
        (
            "(trait [Key] with [Shw T] key : [T -> u8])
(struct [P T] |t : T|)
(impl [forall T with [Key T]] [Shw [P T]] shw = {fn |p : [P T] -> string| (shw p.t)})",
            vec![at(6, empty)],
        ),
        // as a supertrait: in the trait's own bodies, and through a bound
        (
            "(trait [Key] with [Shw T] key : [T -> u8])
(trait [Sub T] with [Key T] sub : [T -> u8]
    go = {fn |x : T -> string| (shw x)})
(trait [Low U] with [Sub U] low : [U -> u8])
(define a = {fn [forall T with [Low T]] |x : T -> string| (shw x)})
(define b = {fn [forall T with [Sub [Option T]]] |x : T -> string| (shw x)})",
            vec![at(6, empty)],
        ),
        // a bound that is wrong in some other way
        (
            "(define a = {fn [forall T with [Shww T]] |x : T -> string| (shw x)})
(define b = (a 1_u8))",
            vec![name(6, "Shww")],
        ),
        (
            "(define a = {fn [forall T with [Shw T T]] |x : T -> string| (shw x)})",
            vec![at(6, "(type): Shw takes one type argument")],
        ),
        (
            "(define a = {fn [forall T with [shw T]] |x : T -> string| (shw x)})",
            vec![at(6, "(type): shw is not a trait")],
        ),
        // the parameter is what is wrong
        (
            "(define a = {fn [forall T with [Shw Tt]] |x : T -> string| (shw x)})",
            vec![name(6, "Tt")],
        ),
        (
            "(trait [Sub T] with [Shw Tt] go = {fn |x : T -> string| (shw x)})
(define a = {fn [forall T with [Sub T]] |x : T -> string| (shw x)})",
            vec![name(6, "Tt")],
        ),
        // an impl may need what it proves, and its output is not known
        (
            "(define a = {fn [forall T with [Shww T]] |x : T -> string| (shw (list x))})
(define b = {fn [forall T with [Cutt T]] |x : T -> u8| (cut x)})
(define c = {fn [forall T with [Cut u8 T] [Shww T]] |x : u8 -> string| (shw (cut x))})",
            vec![name(6, "Shww"), name(7, "Cutt"), name(8, "Shww")],
        ),
        // a bound of a fn inside may be about a parameter of the one around it
        (
            "(define a = {fn [forall T] |x : T -> string| (do
    (let g = {fn [forall U with [Shww T U]] |u : U -> string| (shw x)})
    (g 1_u8))})",
            vec![name(7, "Shww")],
        ),
        // Lt and Le
        (
            "(define a = {fn [forall (N : usize) with [Ltt 0 N]] |xs : [Array u8 N] -> u8| (at [0] xs)})
(define b = {fn [forall (N : usize) with [Ltt 0 N]] |xs : [Array u8 N] -> usize| (value_of [(- N 1)])})
(define c = {fn [forall (N : usize) with [Lt 0 M]] |xs : [Array u8 N] -> [Array u8 (- N 1)]| (panic \"\")})
(define d = {fn [forall (N : usize) with [Ltt 0 N]] |xs : [Array u8 N] -> u8| (match xs (array a ..) => a)})
(type R = [[forall (N : usize) with [Ltt 0 N]] [Array u8 N] -> [Array u8 (- N 1)]])
(define e = {fn |r : R -> u8| 1})",
            vec![
                name(6, "Ltt"),
                name(7, "Ltt"),
                name(8, "M"),
                name(9, "Ltt"),
                name(10, "Ltt"),
            ],
        ),
    ] {
        let t = typed(&format!("{shw}{text}"));
        assert_eq!(t.reports, want, "{text}");
    }

    // what it can't be about has its report: a parameter of a list inside, or
    // no parameter. So has a type that differs
    let t = typed(&format!(
        "{shw}(define a = {{fn [forall T with [Shww T]] |x : T -> string| (do
    (let g = {{fn [forall U] |u : U -> string| (shw u)}})
    (g x))}})
(define b = {{fn [forall T with [Shww T]] |x : T -> string| (shw true)}})
(define c = {{fn [forall T with [Shww T]] |x : T -> u8| x}})
(define d = {{fn [forall T] |x : T -> string| (shw x)}})"
    ));
    assert_eq!(
        t.reports,
        [
            name(6, "Shww"),
            name(9, "Shww"),
            name(10, "Shww"),
            at(7, "(impl): no [Shw U] bound"),
            at(9, "(impl): bool has no Shw impl"),
            at(
                10,
                "(type_mismatch): expected a u8 for the fn's output, found a T"
            ),
            at(11, "(impl): no [Shw T] bound"),
        ]
    );
}

/// Items for the tests of wrong bounds below, on lines 1 to 5.
const SHW: &str = "(trait [Shw T] shw : [T -> string])
(impl [Shw u8] shw = {fn |x : u8 -> string| \"a\"})
(impl [forall (N : usize) with [Lt 5 N]] [Shw [Array u8 N]] shw = {fn |x : [Array u8 N] -> string| \"b\"})
(trait [Leng T (N : usize)] given T leng : [T -> [Array u8 N]])
(struct [Two T U] |t : T u : U|)
";

#[test]
fn a_bound_with_only_its_trait_wrong_is_about_what_it_names() {
    // #bounds_prove_in_body, #facts_in_scope: whatever the trait was meant to
    // be, the bound proves nothing of a parameter that it does not name
    let at = |line: usize, message: &str| format!("src/main.tsc:{line}: error {message}");
    let name = |line: usize, n: &str| at(line, &format!("(name): {n} is not bound"));
    let no_shw = |line: usize, p: &str| at(line, &format!("(impl): no [Shw {p}] bound"));
    let unproved = |line: usize, g: &str| at(line, &format!("(impl): {g} is not proved"));
    let a = |forall: &str, sig: &str, body: &str| {
        format!("(define a = {{fn [forall {forall}] |{sig}| {body}}})")
    };
    // a fn that needs [Shw T] and [Shw U]
    let both = |bound: &str| {
        let forall = format!("T U with {bound}");
        a(&forall, "x : T y : U -> string", "(+ (shw x) (shw y))")
    };
    for (text, want) in [
        // the size beside a type parameter
        (
            a(
                "T (N : usize) with [Shww T]",
                "xs : [Array T N] -> string",
                "(shw (at [5] xs))",
            ),
            vec![name(6, "Shww"), unproved(6, "[Lt 5 N]")],
        ),
        (
            a(
                "T (N : usize) with [Shww T]",
                "xs : [Array T N] -> [Array T (- N 1)]",
                "(panic \"\")",
            ),
            vec![
                name(6, "Shww"),
                at(6, "(type): (- N 1) may underflow; add [Lt 0 N]"),
            ],
        ),
        // not bound, not a trait, and a header with no parameters
        (both("[Shww T]"), vec![name(6, "Shww"), no_shw(6, "U")]),
        (
            both("[Shww [List [T -> u8]]]"),
            vec![name(6, "Shww"), no_shw(6, "U")],
        ),
        (
            both("[shw T]"),
            vec![at(6, "(type): shw is not a trait"), no_shw(6, "U")],
        ),
        // the trait's name is left out, or comes last
        (
            both("[T]"),
            vec![at(6, "(type): T is not a trait"), no_shw(6, "U")],
        ),
        (
            both("[T Shw]"),
            vec![at(6, "(type): T is not a trait"), no_shw(6, "U")],
        ),
        (
            "(define a = {fn [forall T (N : usize) with [T N]] |x : T -> [Array u8 N]| (leng x)})"
                .into(),
            vec![at(6, "(type): T is not a trait")],
        ),
        (
            format!("(trait [Key] key : [T -> u8])\n{}", both("[Key T]")),
            vec![
                at(
                    6,
                    "(syntax): a header in [ ] declares one or more parameters",
                ),
                no_shw(7, "U"),
            ],
        ),
        // a supertrait, in the trait's own bodies and through a bound
        (
            format!(
                "(trait [Sub T U] with [Shww T] sub : [T U -> u8]
    go = {{fn |x : T y : U -> string| (+ (shw x) (shw y))}})\n{}",
                both("[Sub [List T] U]")
            ),
            vec![name(6, "Shww"), no_shw(7, "U"), no_shw(8, "U")],
        ),
        // an alias shows whether the bound names its parameter
        (
            "(type [A T] = [[forall U with [Nope U]] U -> u8])
(type [B T] = [[forall U with [Nope T U]] U -> u8])
(type [C T] = [[forall U with [Shw Tt]] U -> u8])"
                .into(),
            vec![
                name(6, "Nope"),
                name(7, "Nope"),
                name(8, "Tt"),
                at(6, "(type): T is not used in the expansion of A"),
            ],
        ),
        // an argument or their count is wrong, so it may be about any of them
        (both("[Shw Tt]"), vec![name(6, "Tt")]),
        (both("[Shw [List Tt]]"), vec![name(6, "Tt")]),
        (
            both("[Shww [Lst T]]"),
            vec![name(6, "Shww"), name(6, "Lst")],
        ),
        (
            both("[Shw T T]"),
            vec![at(6, "(type): Shw takes one type argument")],
        ),
        (both("[Shww]"), vec![name(6, "Shww")]),
        (both("[Shww u8]"), vec![name(6, "Shww")]),
        // it may settle one that it does not name
        (
            "(define a = {fn [forall T (M : usize) with [Lengg T]] |x : T -> [Array u8 M]| (leng x)})
(define b = (a 1_u8))"
                .into(),
            vec![name(6, "Lengg")],
        ),
    ] {
        let t = typed(&format!("{SHW}{text}"));
        assert_eq!(t.reports, want, "{text}");
    }

    // the facts in scope carry what it may say of M on to N, one way only
    let sizes = |bounds: &str, output: &str, body: &str| {
        let forall = format!("(M : usize) (N : usize) (K : usize) with {bounds}");
        let sig = format!("m : [Array u8 M] n : [Array u8 N] k : [Array u8 K] -> {output}");
        let t = typed(&format!("{SHW}{}", a(&forall, &sig, body)));
        assert_eq!(t.reports[0], name(6, "Ltt"), "{bounds}");
        t.reports[1..].to_vec()
    };
    for (bounds, output, body, goal) in [
        ("[Ltt 5 M] [Le M N]", "u8", "(at [5] n)", None),
        ("[Ltt 5 M] [Le M K] [Lt K N]", "u8", "(at [5] n)", None),
        ("[Ltt 5 M] [Le M N]", "string", "(shw n)", None),
        (
            "[Ltt M 5] [Le N M]",
            "u8",
            "(at [N] (array 1_u8 1_u8 1_u8 1_u8 1_u8))",
            None,
        ),
        (
            "[Ltt 5 M] [Le M N]",
            "[Array u8 (- N 1)]",
            "(panic \"\")",
            None,
        ),
        // N is at most what M is, and K has nothing to do with it
        (
            "[Ltt 5 M] [Le N M]",
            "u8",
            "(at [5] n)",
            Some("[Lt 5 N] is not proved"),
        ),
        (
            "[Ltt M 5] [Le M N]",
            "u8",
            "(at [N] (array 1_u8 1_u8 1_u8 1_u8 1_u8))",
            Some("[Lt N 5] is not proved"),
        ),
        (
            "[Ltt 5 M] [Le M N]",
            "u8",
            "(at [5] k)",
            Some("[Lt 5 K] is not proved"),
        ),
    ] {
        let want: Vec<String> = goal
            .iter()
            .map(|g| at(6, &format!("(impl): {g}")))
            .collect();
        assert_eq!(sizes(bounds, output, body), want, "{bounds} {body}");
    }
    // a - asks the opposite of what it takes away
    let less = |bounds: &str| {
        let bounds = format!("[Le N 3] [Le 3 K] {bounds}");
        sizes(
            &bounds,
            "[[Array u8 (- K N)] -> u8]",
            "{fn |x : [Array u8 (- K N)] -> u8| (at [1] x)}",
        )
    };
    assert_eq!(less("[Ltt M 5] [Le N M]"), Vec::<String>::new());
    assert_eq!(
        less("[Ltt 5 M] [Le M N]"),
        [at(6, "(impl): [Lt 1 (- K N)] is not proved")]
    );
}

#[test]
fn what_a_refused_bound_may_prove_is_quiet() {
    // #bound_value_arguments, #bound_names: a bound that holds an expression is
    // about the parameters in it, and one that names none was meant to
    let at = |line: usize, message: &str| format!("src/main.tsc:{line}: error {message}");
    let holds = |line: usize| at(line, "(type): a bound holds no expression");
    let names_none = |line: usize, b: &str| {
        at(
            line,
            &format!("(impl): the bound {b} names no type parameter"),
        )
    };
    for (text, want) in [
        (
            "(define a = {fn [forall (N : usize) (M : usize) with [Lt (+ M 1) N]] |n : [Array u8 N] m : [Array u8 M] -> [Array u8 (- N 1)]| (panic \"\")})
(define b = {fn [forall (N : usize) with [Lt 0 (- N 1)]] |n : [Array u8 N] -> u8| (at [0] n)})
(define c = {fn [forall (N : usize) (M : usize) with [Lt (+ M 1) 9] [Le M N]] |n : [Array u8 N] m : [Array u8 M] -> u8| (at [0] n)})
(define d = {fn [forall (N : usize) (M : usize) with [Lt 0 (- N 1)]] |n : [Array u8 N] m : [Array u8 M] -> u8| (at [0] m)})",
            vec![
                holds(6),
                holds(7),
                holds(8),
                holds(9),
                at(9, "(impl): [Lt 0 M] is not proved"),
            ],
        ),
        // in a type
        (
            "(define a = {fn [forall T (N : usize) with [Shw [Array T (+ N 1)]]] |n : [Array T N] -> string| (shw n)})",
            vec![at(
                6,
                "(type): a bound holds no expression, and [Array T (+ 1 N)] holds (+ 1 N)",
            )],
        ),
        // of an impl, and as a supertrait
        (
            "(struct [P (N : usize)] |n : [Array u8 N]|)
(impl [forall (N : usize) with [Lt 0 (- N 1)]] [Shw [P N]] shw = {fn |p : [P N] -> string| (to_string (at [0] p.n))})",
            vec![holds(7)],
        ),
        (
            "(trait [Big (N : usize)] with [Lt 0 (- N 1)] big : [[Array u8 N] -> u8]
    go = {fn |n : [Array u8 N] -> u8| (at [0] n)})
(define a = {fn [forall (N : usize) (M : usize) with [Big N]] |n : [Array u8 N] m : [Array u8 M] -> u8| (+ (at [0] n) (at [0] m))})",
            vec![holds(6), at(8, "(impl): [Lt 0 M] is not proved")],
        ),
        // no parameter
        (
            "(define a = {fn [forall T with [Shw u8]] |x : T -> string| (shw x)})
(define b = {fn [forall (N : usize) with [Lt 0 2]] |n : [Array u8 N] -> u8| (at [0] n)})",
            vec![names_none(6, "[Shw u8]"), names_none(7, "[Lt 0 2]")],
        ),
        // nor does a use of what has the bound say more
        (
            "(define a = {fn [forall T (N : usize) with [Leng u8 2] [Shw bool]] |x : T -> [Array u8 N]| (leng x)})
(define b = (a true))
(impl [forall T with [Shw bool]] [Shw [Two T u8]] shw = {fn |x : [Two T u8] -> string| (shw x.t)})
(define c = (shw (Two t = true u = 1_u8)))",
            vec![
                names_none(6, "[Leng u8 2]"),
                names_none(6, "[Shw bool]"),
                names_none(8, "[Shw bool]"),
            ],
        ),
    ] {
        let mut t = typed(&format!("{SHW}{text}"));
        t.reports.sort();
        let mut want = want;
        want.sort();
        assert_eq!(t.reports, want, "{text}");
    }
}

#[test]
fn an_entry_may_list_the_bounds_in_another_order() {
    // #impl_method_types, #forall_bounds
    let entry = |bounds: &str| {
        typed(&format!(
            "(trait [Aa T] aa : [T -> u8])
             (trait [Bb T] bb : [T -> u8])
             (trait [M T] m : [[forall U with [Aa U] [Bb U]] T U -> u8])
             (impl [M u8] m = {{fn [forall U with {bounds}] |t : u8 u : U -> u8| (aa u)}})"
        ))
        .reports
    };
    let must =
        "src/main.tsc:4: error (impl): m must be a [[forall U with [Aa U] [Bb U]] u8 U -> u8]";
    for (bounds, want) in [
        ("[Aa U] [Bb U]", &[] as &[&str]),
        ("[Bb U] [Aa U]", &[]),
        ("[Bb U] [Aa U] [Bb U]", &[]),
        ("[Aa U]", &[must]),
        ("[Aa U] [Aa U]", &[must]),
        ("[Bb U] [M U] [Aa U]", &[must]),
    ] {
        assert_eq!(entry(bounds), want, "{bounds}");
    }
}

#[test]
fn an_entry_may_list_what_its_bounds_imply() {
    // #impl_method_types, #forall_bounds, #supertraits_implied
    let entry = |method: &str, bounds: &str| {
        typed(&format!(
            "(trait [Aa T] aa : [T -> u8])
             (trait [Bb T] bb : [T -> u8])
             (trait [Sub T] with [Aa T])
             (trait [M T] m : [[forall U with {method}] T U -> u8])
             (impl [M u8] m = {{fn [forall U with {bounds}] |t : u8 u : U -> u8| (aa u)}})"
        ))
        .reports
    };
    for (method, bounds, fits) in [
        ("[Sub U]", "[Sub U] [Aa U]", true),
        ("[Sub U]", "[Aa U] [Sub U]", true),
        ("[Aa U] [Sub U]", "[Sub U]", true),
        ("[Sub U]", "[Sub U] [Aa U] [Bb U]", false),
        ("[Sub U]", "[Aa U]", false),
        ("[Aa U]", "[Sub U]", false),
    ] {
        let want: &[String] = match fits {
            true => &[],
            false => &[format!(
                "src/main.tsc:5: error (impl): m must be a [[forall U with {method}] u8 U -> u8]"
            )],
        };
        assert_eq!(entry(method, bounds), want, "{method} {bounds}");
    }
}

#[test]
fn lookup_counts_no_implied_bound() {
    // #lookup_by_inputs, #forall_bounds: a header that has T twice, and one goal
    // at each name of the type
    let t = typed(
        "(trait [Aa T] aa : [T -> u8])
(trait [Sub T] with [Aa T])
(define k = {fn |g : [[forall T with [Sub T]] T -> u8] -> u8| 1})
(define m = {fn |g : [[forall U with [Aa U] [Sub U]] U -> u8] -> u8| 2})
(trait [Same A B] same : [A B -> u8])
(impl [forall T] [Same T T] same = {fn |a : T b : T -> u8| 1})
(trait [Who T] who : [T -> u8])
(impl [Who [[[forall T with [Sub T] [Aa T]] T -> u8] -> u8]] who = {fn |x : [[[forall T with [Sub T]] T -> u8] -> u8] -> u8| 1})
(define a = {fn |-> u8| (+ (same k m) (+ (who k) (who m)))})
(define b = {fn |-> u8| (same k 1_u8)})",
    );
    assert_errors(&t, &["10 impl"]);
}

#[test]
fn supertraits_are_known_wherever_bounds_are_compared() {
    // #forall_bounds, #supertraits_implied: in any order of the items, and far
    // up
    assert_in_every_order(
        &[
            "(trait [Top T] with [Sub T])",
            "(trait [Sub T] with [Aa T])",
            "(trait [Aa T] aa : [T -> u8])",
            "(define f : [[forall T with [Top T]] T -> u8] = {fn [forall T with [Top T] [Aa T]] |x : T -> u8| (aa x)})",
        ],
        &[],
    );
    // through an alias that a trait's supertrait names, before all are read
    assert_in_every_order(
        &[
            "(type F = [[[forall T with [Sub T]] T -> u8] -> u8])",
            "(trait [Sub T] with [Aa T])",
            "(trait [Aa T] aa : [T -> u8])",
            "(define f : F = {fn |g : [[forall T with [Aa T] [Sub T]] T -> u8] -> u8| 1})",
        ],
        &[],
    );
    let mut chain = String::from("(trait [S0 T] s : [T -> u8])\n");
    for k in 1..=70 {
        chain += &format!("(trait [S{k} T] with [S{} T])\n", k - 1);
    }
    let t = typed(&format!(
        "{chain}(define f : [[forall T with [S70 T]] T -> u8] = {{fn [forall T with [S70 T] [S0 T]] |x : T -> u8| (s x)}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
    // #supertrait_cycles: what the two imply is not known, so they may be the
    // same
    let t = typed(
        "(trait [Up T] with [Dn T] up : [T -> u8])
(trait [Dn T] with [Up T] dn : [T -> u8])
(define f : [[forall T with [Up T]] T -> u8] = {fn [forall T with [Dn T]] |x : T -> u8| (up x)})",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:1: error (cycle): supertrait cycle Up -> Dn -> Up"]
    );
}

/// Two names of one type, whose bounds are in another order (`#forall_bounds`),
/// and a function of each.
const TURNED: &str = "(trait [Aa T] aa : [T -> u8])
(trait [Bb T] bb : [T -> u8])
(type Ab = [[[forall T with [Aa T] [Bb T]] T -> u8] -> u8])
(type Ba = [[[forall U with [Bb U] [Aa U] [Bb U]] U -> u8] -> u8])
(define ab = {fn |g : [[forall T with [Aa T] [Bb T]] T -> u8] -> u8| 1})
(define ba = {fn |g : [[forall T with [Bb T] [Aa T] [Bb T]] T -> u8] -> u8| 2})
(struct [W T] |x : T|)
";

#[test]
fn lookup_compares_bounds_as_sets() {
    // #lookup_by_inputs, #forall_bounds: a header that has T twice
    let t = typed(&format!(
        "{TURNED}(trait [Same A B] same : [A B -> u8])
(impl [forall T] [Same T T] same = {{fn |a : T b : T -> u8| 1}})
(define a = {{fn |-> u8| (same ab ba)}})
(define b = {{fn |-> u8| (same (W x = ba) (W x = ab))}})
(define c = {{fn |-> u8| (same ab 1_u8)}})"
    ));
    assert_errors(&t, &["12 impl"]);

    // #goal_stack: with the two types turned round, it is the same goal again
    let t = typed(&format!(
        "{TURNED}(trait [Needs T U] needs : [T U -> u8])
(impl [forall T U with [Needs [W U] [W T]]] [Needs [W T] [W U]]
    needs = {{fn |t : [W T] u : [W U] -> u8| 1}})
(define a = {{fn |-> u8| (needs (W x = ab) (W x = ba))}})"
    ));
    assert_errors(&t, &["11 impl"]);
    assert!(t.reports[0].ends_with("repeats: it depends on itself"));

    // #supertraits_required: one supertrait is missing, not two
    let t = typed(&format!(
        "{TURNED}(trait [Who T] who : [T -> u8])
(trait [Sub T U] with [Who T] [Who U])
(impl [Sub Ab Ba])"
    ));
    assert_errors(&t, &["10 impl"]);
}

#[test]
fn an_impl_that_two_supertraits_need_is_missed_once() {
    // #supertraits_required, #forall_bounds: P1 and P2 both need [Who [W Ab]],
    // in either order of its bounds
    let top = |args: &str| {
        typed(&format!(
            "{TURNED}(struct [V T] |x : T|)
(trait [Who T] who : [T -> u8])
(trait [P1 T] p1 : [T -> u8])
(trait [P2 T] p2 : [T -> u8])
(impl [forall T with [Who [W T]]] [P1 [V T]] p1 = {{fn |x : [V T] -> u8| 1}})
(impl [forall T with [Who [W T]]] [P2 [V T]] p2 = {{fn |x : [V T] -> u8| 1}})
(trait [Top T U] with [P1 T] [P2 U])
(impl [Top {args}])"
        ))
        .reports
    };
    for (args, ty) in [
        (
            "[V Ab] [V Ba]",
            "[[[forall T with [Aa T] [Bb T]] T -> u8] -> u8]",
        ),
        (
            "[V Ba] [V Ab]",
            "[[[forall U with [Bb U] [Aa U] [Bb U]] U -> u8] -> u8]",
        ),
        (
            "[V Ab] [V Ab]",
            "[[[forall T with [Aa T] [Bb T]] T -> u8] -> u8]",
        ),
    ] {
        let want = format!(
            "src/main.tsc:15: error (impl): Top needs [P1 [V {ty}]], and [W {ty}] has no Who impl"
        );
        assert_eq!(top(args), [want], "{args}");
    }
    // two types that differ are two impls that are missing
    assert_eq!(top("[V Ab] [V u8]").len(), 2);
}

#[test]
fn a_bound_brings_every_supertrait_into_scope() {
    // #supertraits_implied, #bounds_permit_calls, #facts_in_scope: 70 traits
    // up, in a fn, in an impl, in a let and in a method
    let mut chain =
        String::from("(trait [S0 T (N : usize)] given T with [Lt 0 N] s : [T -> [Array u8 N]])\n");
    for k in 1..=70 {
        chain += &format!(
            "(trait [S{k} T (N : usize)] given T with [S{} T N])\n",
            k - 1
        );
    }
    let less = "[T -> [Array u8 (- N 1)]]";
    let t = typed(&format!(
        "{chain}(define f = {{fn [forall T (N : usize) with [S70 T N]] |x : T g : {less} -> [Array u8 N]| (s x)}})
(trait [Run T] run : [T -> u8])
(impl [forall T (N : usize) with [S70 T N]] [Run [Pair T [Array u8 N]]]
    run = {{fn |p : [Pair T [Array u8 N]] -> u8| (do (let g : {less} = {{fn |x : T -> [Array u8 (- N 1)]| (panic \"\")}}) (let a = (s p.first)) 1)}})
(define h = {{fn |-> u8| (do (let k = {{fn [forall T (N : usize) with [S70 T N]] |x : T g : {less} -> [Array u8 N]| (s x)}}) 1)}})
(trait [Top T (N : usize)] given T with [S70 T N]
    top = {{fn |x : T g : {less} -> [Array u8 N]| (s x)}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);

    // at two types that are the same, and Z after both
    let mut chain = String::from("(trait [C0 T])\n");
    for k in 1..40 {
        chain += &format!("(trait [C{k} T] with [C{} T])\n", k - 1);
    }
    for args in ["[W Ab] [W Ba]", "[W Ba] [W Ab]"] {
        let t = typed(&format!(
            "{TURNED}(trait [Z T] z : [T -> u8])
{chain}(trait [Top T A B] with [Z T] [C39 A] [C39 B])
(define f = {{fn [forall T with [Top T {args}]] |x : T -> u8| (z x)}})"
        ));
        assert_eq!(t.reports, [] as [&str; 0], "{args}");
    }

    // four parameters in every order, at the last of 13 traits
    let mut chain = String::from("(trait [L0 A B C D] low : [A B C D -> u8])\n");
    for k in 1..=12 {
        let below = k - 1;
        chain += &format!(
            "(trait [L{k} A B C D] with [L{below} A B C D] [L{below} B A C D] [L{below} B C D A])\n"
        );
    }
    let calls = ["a b c d", "d c b a", "b a d c", "c a d b"].map(|args| format!("(low {args})"));
    let t = typed(&format!(
        "{chain}(define f = {{fn [forall A B C D with [L12 A B C D]] |a : A b : B c : C d : D -> [List u8]| (list {})}})",
        calls.join(" ")
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
}

#[test]
fn a_function_type_with_a_wrong_bound_is_not_compared() {
    // #impl_method_types, #lookup_by_inputs, #generic_function_type: what the
    // bound was meant to be is not known, so neither is whether two types that
    // differ there are the same
    let nope = |line: usize| format!("src/main.tsc:{line}: error (name): Nope is not bound");
    let tw = |method: &str, entry: &str| {
        typed(&format!(
            "(trait [Key] key : [u8 -> u8])
(trait [Tw T] tw : [[forall U{method}] T U -> U])
(impl [Tw i32] tw = {{fn [forall U{entry}] |x : i32 y : U -> U| y}})"
        ))
    };
    let empty = "src/main.tsc:1: error (syntax): a header in [ ] declares one or more parameters";
    let must =
        "src/main.tsc:3: error (impl): tw must be a [[forall U with [PartialEq U]] i32 U -> U]";
    let (eq, wrong, key) = (" with [PartialEq U]", " with [Nope U]", " with [Key U]");
    for (method, entry, more) in [
        (wrong, "", Some(nope(2))),
        (wrong, eq, Some(nope(2))),
        ("", wrong, Some(nope(3))),
        (eq, wrong, Some(nope(3))),
        (key, "", None),
        (key, eq, None),
        (eq, key, None),
        // with no error the bounds count
        (eq, eq, None),
        (eq, "", Some(must.into())),
    ] {
        let want: Vec<String> = [Some(empty.into()), more].into_iter().flatten().collect();
        assert_eq!(tw(method, entry).reports, want, "{method} {entry}");
    }

    // in the input of a goal, and as the type of an item, where the next item
    // says more
    let t = typed(
        "(trait [Q T] q : [T -> u8])
(define a = {fn |f : [Option [[forall U with [Nope U]] U -> u8]] -> u8| (q f)})
(define b = {fn |f : [Option [[forall U with [Nope U]] U -> u8]] g : [Option [[forall U with [Q U]] U -> u8]] -> u8| (do
    (let c : u8 = (list f g))
    1)})
(define d : u8 = {fn [forall U with [Nope U]] |u : U -> u8| 1})",
    );
    assert_eq!(
        t.reports,
        [
            nope(2),
            nope(3),
            nope(6),
            "src/main.tsc:4: error (type_mismatch): expected a u8 for the let's annotation, found a [List [Option [[forall U with [Q U]] U -> u8]]]".into(),
            "src/main.tsc:6: error (type_mismatch): expected a u8 for the define's annotation, found a [[forall U with ?] U -> u8]".into(),
        ]
    );
}

#[test]
fn a_function_type_with_a_wrong_bound_needs_no_type_argument() {
    // #unsettled_type_parameter, #bounds_settle_outputs: the bound may have
    // been meant to settle any parameter of its list, so a use as a value has
    // no report beside the bound's
    let uses = |bound: &str| {
        let ty = format!("[[forall T U with {bound}] u8 -> U]");
        typed(&format!(
            "(trait [Open T Out] given T open : [T -> Out])
(struct S |f : {ty}|)
(define a = {{fn |g : {ty} -> Unit| (do (let d = g) ())}})
(define b = {{fn |s : S -> Unit| (do (let d = s.f) (list s.f) ())}})
(define c = {{fn |mk : [-> {ty}] -> Unit| (do (let d = {{mk}}) ())}})"
        ))
        .reports
    };
    let at = |line: usize, message: &str| format!("src/main.tsc:{line}: error {message}");
    let wrong = |message: &str| [2, 3, 5].map(|l| at(l, message)).to_vec();
    assert_eq!(uses("[Opn u8 U]"), wrong("(name): Opn is not bound"));
    assert_eq!(uses("[Open u8 Strin]"), wrong("(name): Strin is not bound"));
    assert_eq!(uses("[Open Strin U]"), wrong("(name): Strin is not bound"));
    // of a right one, it settles U, so only T is named
    let open = |then: &str| format!("(type): nothing settles T; {then}");
    let called = |name: &str| format!("{name} takes no type arguments, so it can only be called");
    assert_eq!(
        uses("[Open u8 U]"),
        [
            at(3, &open(&called("g"))),
            at(4, &open(&called("s.f"))),
            at(4, &open(&called("s.f"))),
            at(5, &open("give type arguments where the function is named")),
        ]
    );
}

#[test]
fn what_a_wrong_impl_header_may_prove_is_quiet() {
    // #impl_header, #impl_lookup: an impl whose header has a report may be the
    // one that was meant to prove a goal
    let program = "(struct Rod |long : f64|)
(struct [Crate T] |item : T|)
(struct [Pr A] |a : A|)
(trait [Shape T])
(define need = {fn [forall T with [Shape T]] |x : T -> Unit| ()})
(define rod = (Rod long = 1.0))
(trait [Conv T Out] given T conv = {fn |x : T -> Out| (panic \"\")})";
    let not_bound = |n: &str| format!("name: {n} is not bound");
    let one = || "type: Shape takes one type argument".to_string();
    let no = |t: &str| format!("impl: {t} has no Shape impl");
    let rods = "(need rod)";
    let crates = "(need (Crate item = true))";
    let table = [
        ("[Shape Rodd]", rods, vec![not_bound("Rodd")]),
        ("[Shpe Rod]", rods, vec![not_bound("Shpe")]),
        ("[Shape Rod Rod]", rods, vec![one()]),
        ("[Shape]", rods, vec![one()]),
        ("[Shape [Array u8 zz]]", rods, vec![not_bound("zz")]),
        (
            "[forall T] [Shpe [Crate T]]",
            crates,
            vec![not_bound("Shpe")],
        ),
        ("[forall T] [Shape [Crate T] T]", crates, vec![one()]),
        ("[Shape [Crate boool]]", crates, vec![not_bound("boool")]),
        // an output of it is not known
        (
            "[Conw Rod f64]",
            "(let x : string = (conv rod))",
            vec![not_bound("Conw")],
        ),
        (
            "[Conv Rodd f64]",
            "(let x : string = (conv rod))",
            vec![not_bound("Rodd")],
        ),
        (
            "[Conv Rod]",
            "(conv rod)",
            vec!["type: Conv takes two type arguments".into()],
        ),
        // what its arguments write has no report that a right header would not
        // give
        (
            "[forall (N : usize)] [Shpe [Array u8 (- N 1)]]",
            "(need (array [u8]))",
            vec![not_bound("Shpe")],
        ),
        ("[Shpe 3]", rods, vec![not_bound("Shpe")]),
        // what is bound, but is no trait
        ("[Rod Shape]", rods, vec!["type: Rod is not a trait".into()]),
        ("[Pr Rod]", rods, vec!["type: Pr is not a trait".into()]),
        (
            "[Pr Rod]",
            "(need 1.0)",
            vec!["type: Pr is not a trait".into(), no("f64")],
        ),
        (
            "[Option Rod]",
            rods,
            vec!["type: Option is not a trait".into()],
        ),
        // it is about none of these
        (
            "[Shpe Rod]",
            "(need 1.0)",
            vec![not_bound("Shpe"), no("f64")],
        ),
        ("[Shpe Rod f64]", rods, vec![not_bound("Shpe"), no("Rod")]),
        (
            "[Shape [Pr Rodd]]",
            rods,
            vec![not_bound("Rodd"), no("Rod")],
        ),
        (
            "[forall T] [Shpe [Pr T]]",
            crates,
            vec![not_bound("Shpe"), no("[Crate bool]")],
        ),
    ];
    for (header, uses, want) in table {
        let imp = format!("(impl {header})");
        let body = format!("(define use = {{fn |-> Unit| (do {uses} ())}})");
        // whichever comes first
        for (items, at) in [([&imp, &body], [8, 9]), ([&body, &imp], [9, 8])] {
            let t = typed(&format!("{program}\n{}\n{}", items[0], items[1]));
            let lines = want.iter().zip(at).map(|(w, line)| {
                let (category, message) = w.split_once(": ").unwrap();
                format!("src/main.tsc:{line}: error ({category}): {message}")
            });
            assert_eq!(t.reports, Vec::from_iter(lines), "{header} {uses}");
        }
    }
    // one that is right is taken, whichever comes first
    let right = "(impl [Conv Rod f64])";
    for wrong in [
        "(impl [Conv Rodd bool])",
        "(impl [Conw Rod bool])",
        "(impl [Conv Rod])",
    ] {
        for impls in [[right, wrong], [wrong, right]] {
            let t = typed(&format!(
                "{program}\n{}\n(define a = (conv rod))",
                impls.concat()
            ));
            assert_eq!(t.errors.len(), 1, "{}", t.reports.join("\n"));
            assert_eq!(t.ty("a"), "f64");
        }
    }
}

/// Types and traits with supertraits, on nine lines.
const SUPERTRAITS: &str = "(struct Rod |long : f64|)
(struct [Crate T] |item : T|)
(struct [Bx T (N : usize)] |xs : [Array T N]|)
(trait [Shape T])
(trait [Solid T] with [Shape T])
(trait [Conv T Out] given T)
(trait [Sub T Out] given T with [Conv T Out])
(trait [Items T (N : usize)] given T with [Lt 0 N])
(define shape = {fn [forall T with [Shape T]] |x : T -> Unit| ()})
";

/// Checks `items`, one to a line after [`SUPERTRAITS`], in this order and the
/// other way round. Each report in `want` has the index of its item.
fn assert_supertraits(items: &[&str], want: &[(usize, &str)]) {
    let n = items.len();
    for turned in [false, true] {
        let line = |i: usize| 10 + if turned { n - 1 - i } else { i };
        let mut lines = items.to_vec();
        let mut want: Vec<_> = want.iter().map(|(i, w)| (line(*i), *w)).collect();
        if turned {
            lines.reverse();
        }
        want.sort_by_key(|(line, _)| *line);
        let t = typed(&format!("{SUPERTRAITS}{}", lines.join("\n")));
        let want = want.iter().map(|(line, w)| {
            let (category, message) = w.split_once(": ").unwrap();
            format!("src/main.tsc:{line}: error ({category}): {message}")
        });
        let mut got = t.reports.clone();
        got.sort_by_key(|r| r.split(':').nth(1).unwrap().parse::<usize>().unwrap());
        assert_eq!(got, Vec::from_iter(want), "{}", lines.join("\n"));
    }
}

#[test]
fn an_impl_needs_the_supertraits_of_its_trait() {
    // #supertraits_required
    let shape = "(impl [Shape Rod])";
    let solid = "(impl [Solid Rod])";
    let crates = "(impl [forall T with [Shape T]] [Shape [Crate T]])";
    let no_rod = "impl: Solid needs [Shape Rod], and Rod has no Shape impl";
    assert_supertraits(&[solid], &[(0, no_rod)]);
    assert_supertraits(&[shape, solid], &[]);
    // what the impl of the supertrait needs
    assert_supertraits(
        &[crates, "(impl [Solid [Crate Rod]])"],
        &[(
            1,
            "impl: Solid needs [Shape [Crate Rod]], and Rod has no Shape impl",
        )],
    );
    assert_supertraits(&[crates, shape, "(impl [Solid [Crate Rod]])"], &[]);
    // from the impl's own bounds, and what they imply (#supertraits_implied)
    assert_supertraits(
        &[crates, "(impl [forall T] [Solid [Crate T]])"],
        &[(
            1,
            "impl: Solid needs [Shape [Crate T]], and there is no [Shape T] bound",
        )],
    );
    for bound in ["[Shape T]", "[Solid T]", "[Shape [Crate T]]"] {
        let imp = format!("(impl [forall T with {bound}] [Solid [Crate T]])");
        assert_supertraits(&[crates, &imp], &[]);
    }
    // its own header is no such bound
    assert_supertraits(
        &["(impl [forall T] [Solid T])"],
        &[(
            0,
            "impl: Solid needs [Shape T], and there is no [Shape T] bound",
        )],
    );
    // #goal_stack
    assert_supertraits(
        &["(impl [forall T with [Shape T]] [Shape T])", solid],
        &[(
            1,
            "impl: Solid needs [Shape Rod], and the goal [Shape Rod] repeats: it depends on itself",
        )],
    );
    // each that is missing has a report, but once
    assert_supertraits(
        &[
            "(trait [Two T] with [Shape T] [PartialEq T] [Shape T])",
            "(impl [Two Rod])",
        ],
        &[
            (1, "impl: Two needs [Shape Rod], and Rod has no Shape impl"),
            (
                1,
                "impl: Two needs [PartialEq Rod], and Rod has no PartialEq impl",
            ),
        ],
    );
    // and two that need the same impl have one
    assert_supertraits(
        &[
            "(trait [Flat T])",
            "(impl [forall T with [Flat T]] [Shape [Crate T]])",
            "(impl [forall T with [Flat T]] [PartialEq [Crate T]] == = {fn |a : [Crate T] b : [Crate T] -> bool| true})",
            "(trait [Two T] with [PartialEq T] [Shape T])",
            "(impl [Two [Crate Rod]])",
        ],
        &[(
            4,
            "impl: Two needs [PartialEq [Crate Rod]], and Rod has no Flat impl",
        )],
    );
    // #functions_not_comparable
    assert_supertraits(
        &["(impl [Eq [u8 -> u8]])"],
        &[(
            0,
            "impl: Eq needs [PartialEq [u8 -> u8]], and functions cannot be compared",
        )],
    );
    // the impls of supertraits may count on this one (#goal_stack)
    assert_supertraits(
        &[
            "(impl [forall T with [Solid [Crate T]]] [Shape [Crate T]])",
            "(impl [forall T] [Solid [Crate T]])",
        ],
        &[],
    );
}

#[test]
fn a_supertrait_at_an_impl_has_the_output_that_lookup_finds() {
    // #supertraits_required, #lookup_by_inputs
    let conv = "(impl [Conv u8 u32])";
    assert_supertraits(&[conv, "(impl [Sub u8 u32])"], &[]);
    assert_supertraits(
        &[conv, "(impl [Sub u8 string])"],
        &[(
            1,
            "type_mismatch: Sub needs [Conv u8 string], but the impl [Conv u8 u32] gives u32",
        )],
    );
    assert_supertraits(
        &["(impl [forall T with [Conv T u8]] [Sub T bool])"],
        &[(
            0,
            "type_mismatch: Sub needs [Conv T bool], but the bound [Conv T u8] in scope gives u8",
        )],
    );
    assert_supertraits(
        &["(impl [forall T Out with [Conv T Out]] [Sub T Out])"],
        &[],
    );
    // of more than one input
    assert_supertraits(
        &[
            "(trait [Mix2 A B Out] given A B)",
            "(trait [Blend A B Out] given A B with [Mix2 B A Out])",
            "(impl [Mix2 u8 bool u32])",
            "(impl [Blend bool u8 u32])",
            "(impl [Blend u8 bool u32])",
        ],
        &[(
            4,
            "impl: Blend needs [Mix2 bool u8 u32], and no Mix2 impl takes bool and u8",
        )],
    );
}

#[test]
fn an_expression_is_at_most_itself_in_an_impl() {
    // #lt_le_supertraits, #facts_in_scope: a supertrait of an impl
    let fit = |outputs: &str| {
        typed(&format!(
            "(struct [Two (N : usize) (M : usize)] |a : [Array u8 N] b : [Array u8 M]|)
(trait [Fit T (A : usize) (B : usize)] given T with [Le A B])
(impl [forall (N : usize) (M : usize)] [Fit [Two N M] {outputs}])"
        ))
        .reports
    };
    assert_eq!(fit("(+ N M) (+ M N)"), [] as [&str; 0]);
    assert_eq!(fit("(+ N M) (+ N M 1)"), [] as [&str; 0]);
    assert_eq!(
        fit("(+ N M 1) (+ N M)"),
        ["src/main.tsc:3: error (impl): [Le (+ 1 M N) (+ M N)] is not proved"]
    );

    // #bounds_prove_in_body: a bound of an impl, at a call
    let pre = |b: &str| {
        typed(&format!(
            "(trait [Pre T U] pre : [T U -> usize])
(impl [forall (A : usize) (B : usize) with [Le A B]] [Pre [Array u8 A] [Array u8 B]]
    pre = {{fn |a : [Array u8 A] b : [Array u8 B] -> usize| (value_of [(- B A)])}})
(define f = {{fn [forall (N : usize) (M : usize)]
    |a : [Array u8 (+ N M)] b : [Array u8 {b}] -> usize| (pre a b)}})"
        ))
        .reports
    };
    assert_eq!(pre("(+ M N)"), [] as [&str; 0]);
    assert_eq!(
        pre("(+ N N)"),
        ["src/main.tsc:5: error (impl): [Le (+ M N) (+ N N)] is not proved"]
    );
}

#[test]
fn an_impl_proves_the_lt_and_le_of_its_trait() {
    // #lt_le_supertraits, #facts_in_scope
    assert_supertraits(
        &["(impl [Items bool 0])"],
        &[(0, "impl: [Lt 0 0] does not hold")],
    );
    assert_supertraits(&["(impl [Items bool 1])"], &[]);
    assert_supertraits(
        &["(impl [forall T (N : usize)] [Items [Bx T N] N])"],
        &[(0, "impl: [Lt 0 N] is not proved")],
    );
    for bound in ["[Lt 0 N]", "[Lt 3 N]", "[Items T N]"] {
        let imp = format!("(impl [forall T (N : usize) with {bound}] [Items [Bx T N] N])");
        assert_supertraits(&[&imp], &[]);
    }
    assert_supertraits(
        &["(impl [forall T (N : usize)] [Items [Bx T N] (+ N 1)])"],
        &[],
    );
    // one that the impl of a supertrait needs
    assert_supertraits(
        &[
            "(impl [forall T (N : usize) with [Lt 0 N]] [Shape [Bx T N]])",
            "(impl [Solid [Bx u8 0]])",
        ],
        &[(
            1,
            "impl: Solid needs [Shape [Bx u8 0]], and [Lt 0 0] does not hold",
        )],
    );
}

#[test]
fn a_mistake_at_a_supertrait_is_reported_once() {
    // #supertraits_required: what has a report where it is has none at an impl
    let rod = "(impl [Shape Rod])";
    for (items, want) in [
        // the impl's header
        (
            vec!["(impl [Solid Rodd])"],
            vec![(0, "name: Rodd is not bound")],
        ),
        (
            vec!["(impl [Solidd Rod])"],
            vec![(0, "name: Solidd is not bound")],
        ),
        (
            vec!["(impl [Items bool nn])"],
            vec![(0, "name: nn is not bound")],
        ),
        (
            vec!["(impl [Conv u8 u32])", "(impl [Sub u8 strin])"],
            vec![(1, "name: strin is not bound")],
        ),
        (
            vec!["(impl [forall T (N : usize)] [Items [Bx T (+ N 1)] N])"],
            vec![(
                0,
                "type: an impl's input holds no expression, and [Bx T (+ 1 N)] holds (+ 1 N)",
            )],
        ),
        (
            vec!["(impl [forall T with [Shape T]] [Solid Rod])"],
            vec![(0, "impl: T does not appear in [Solid Rod]")],
        ),
        // its bound
        (
            vec!["(impl [forall T with [Shap T]] [Solid T])"],
            vec![(0, "name: Shap is not bound")],
        ),
        (
            vec!["(impl [forall T (N : usize) with [Lt 0 (+ N 1)]] [Items [Bx T N] N])"],
            vec![(0, "type: a bound holds no expression")],
        ),
        // the supertrait
        (
            vec!["(trait [Big T] with [Shap T])", "(impl [Big Rod])"],
            vec![(0, "name: Shap is not bound")],
        ),
        (
            vec!["(trait [Big T] with [Conv T Rodd])", "(impl [Big Rod])"],
            vec![(0, "name: Rodd is not bound")],
        ),
        (
            vec![
                "(trait [Big T (N : usize)] with [Lt 1 (+ N 1)])",
                "(impl [Big Rod 0])",
            ],
            vec![(0, "type: a bound holds no expression")],
        ),
        (
            vec!["(trait [Big T T] with [Shape T])", "(impl [Big u8 bool])"],
            vec![(0, "type: T is already a type parameter here")],
        ),
        // a trait whose inputs are not known (#given_list)
        (
            vec![
                "(trait [Pad T Out] given U)",
                "(trait [Big T] with [Pad T T])",
                "(impl [Big Rod])",
            ],
            vec![(0, "name: U is not a parameter of Pad")],
        ),
        // the header of the supertrait's impl
        (
            vec!["(impl [Shape Rodd])", "(impl [Solid Rod])"],
            vec![(0, "name: Rodd is not bound")],
        ),
        (
            vec!["(impl [Shap Rod])", "(impl [Solid Rod])"],
            vec![(0, "name: Shap is not bound")],
        ),
        (
            vec!["(impl [Shape Rod Rod])", "(impl [Solid Rod])"],
            vec![(0, "type: Shape takes one type argument")],
        ),
        // two mistakes
        (
            vec![
                rod,
                "(impl [Shape [Bx Rodd 1]])",
                "(impl [Solid [Bx Rod 2]])",
            ],
            vec![
                (1, "name: Rodd is not bound"),
                (
                    2,
                    "impl: Solid needs [Shape [Bx Rod 2]], and [Bx Rod 2] has no Shape impl",
                ),
            ],
        ),
    ] {
        assert_supertraits(&items, &want);
    }
    // uses of such an impl have none, and an entry has its own
    assert_supertraits(
        &[
            "(trait [Tall T] with [Shape T] tall : [T -> f64])",
            "(impl [Tall Rod] tall = {fn |r : Rod -> bool| true})",
            "(define a = {fn |r : Rod -> string| (tall r)})",
        ],
        &[
            (1, "impl: Tall needs [Shape Rod], and Rod has no Shape impl"),
            (1, "impl: tall must be a [Rod -> f64]"),
            (
                2,
                "type_mismatch: expected a string for the fn's output, found an f64",
            ),
        ],
    );
}

#[test]
fn what_follows_from_a_broken_lt_is_not_reported() {
    // #lt_le_supertraits: a type that counts on the bound holds a value that
    // does not fit, at an entry and at each use
    let zero = "impl: [Lt 0 0] does not hold";
    let more = "(trait [More T (N : usize)] given T with [Lt 0 N]
others = {fn |t : T -> [Array u8 (- N 1)]| (panic \"\")})"
        .replace('\n', " ");
    let bound = "(define f = {fn [forall T (N : usize) with [More T N]] |t : T -> [Array u8 (- N 1)]| (others t)})";
    let entry = "(impl [More bool 0] others = {fn |b : bool -> [Array u8 0]| (array [u8])})";
    let uses = "(define g = {fn |-> Unit| (do (let a = (others true)) (let b = (f true)) (let c = others [bool]) (let d = f [bool]) ())})";
    assert_supertraits(&[&more, bound, entry, uses], &[(2, zero)]);
    // with the number as an input
    let typed_in = more.replace("given T ", "");
    let bound = bound.replace("(others t)", "(others [T] [N] t)");
    let given = "(define g = {fn |-> Unit| (do (let a = (others [bool] [0] true)) (let b = (f [bool] [0] true)) (let c = others [bool] [0]) (let d = f [bool] [0]) ())})";
    assert_supertraits(&[&typed_in, &bound, entry, given], &[(2, zero)]);
    // nor at each - of the impl, but one that needs another bound is
    let generic = "(impl [forall T (N : usize)] [More [Bx T N] N] others = {fn |b : [Bx T N] -> [Array u8 (- N 1)]| (fill [(- N 1)] 0_u8)})";
    assert_supertraits(&[&more, generic], &[(1, "impl: [Lt 0 N] is not proved")]);
    let other = "(impl [forall (M : usize) (N : usize)] [More [Pair [Bx u8 M] [Bx u8 N]] N] others = {fn |b : [Pair [Bx u8 M] [Bx u8 N]] -> [Array u8 (- N 1)]| (do (let m = (value_of [(- M 1)])) (fill [(- N 1)] 0_u8))})";
    assert_supertraits(
        &[&more, other],
        &[
            (1, "impl: [Lt 0 N] is not proved"),
            (1, "type: (- M 1) may underflow; add [Lt 0 M]"),
        ],
    );
    // an impl that counts on such a one, however far down
    let most = "(trait [Most T (N : usize)] given T with [More T N] rests = {fn |t : T -> [Array u8 (- N 1)]| (others t)})";
    let top = "(trait [Top T (N : usize)] given T with [Most T N] tops = {fn |t : T -> [Array u8 (- N 1)]| (others t)})";
    let uses = "(define g = {fn |-> Unit| (do (let a = (rests true)) (let b = (tops true)) ())})";
    assert_supertraits(
        &[
            &more,
            most,
            top,
            "(impl [More bool 0])",
            "(impl [Most bool 0])",
            "(impl [Top bool 0] tops = {fn |b : bool -> [Array u8 0]| (array [u8])})",
            uses,
        ],
        &[(3, zero)],
    );
    // or that has none to count on
    assert_supertraits(
        &[
            &more,
            most,
            "(impl [Most bool 0] rests = {fn |b : bool -> [Array u8 0]| (array [u8])})",
            "(define g = (rests true))",
        ],
        &[(
            2,
            "impl: Most needs [More bool 0], and bool has no More impl",
        )],
    );
    // another mistake about the same types is reported
    assert_supertraits(
        &[
            "(trait [Tall T Out] given T with [Shape T] tall : [T -> Out])",
            "(impl [forall T with [Items T 0]] [Shape [Crate T]])",
            "(impl [Items Rod 0])",
            "(impl [Tall [Crate Rod] f64] tall = {fn |c : [Crate Rod] -> f64| c.item.long})",
            "(define a : string = (tall (Crate item = (Rod long = 1.0))))",
        ],
        &[
            (2, zero),
            (
                4,
                "type_mismatch: expected a string for the define's annotation, found an f64",
            ),
        ],
    );
}

/// Types and a chain of traits, on one line. Sub needs Top only through Sup.
const CHAIN: &str = "(struct Rod |x : u8|) (struct [Crate T] |item : T|) \
(struct [Lid T] |item : T|) (trait [Top T]) (trait [Sup T] with [Top T]) \
(trait [Sub T] with [Sup T])";

#[test]
fn an_impl_proves_every_supertrait() {
    // #supertraits_required, #supertraits_implied, #goal_stack: impls that count
    // on each other, so that every direct supertrait has an impl
    let sup = "(impl [forall T with [Sub [Crate T]]] [Sup [Crate T]])";
    let sub = "(impl [forall T] [Sub [Crate T]])";
    let more = "(trait [More T] with [Sub T])";
    let has = "(trait [Has T])";
    let conv = "(struct [Crate T] |item : T|) (trait [Top T U] given T) \
        (trait [Sup T U] given T with [Top T U]) (trait [Sub T U] given T with [Sup T U])";
    let items = "(struct [Bx T (N : usize)] |xs : [Array T N]|) \
        (trait [Sup T (N : usize)] given T with [Lt 0 N]) \
        (trait [Sub T (N : usize)] given T with [Sup T N])";
    // the items, the one report, and what makes them right: an item more, or
    // another one in the place of the last
    let add = |item: &'static str| (item, false);
    let turn = |item: &'static str| (item, true);
    for (items, want, (right, instead)) in [
        (
            vec![CHAIN, sup, sub],
            "2 error (impl): Sub needs [Top [Crate T]], and there is no [Top [Crate T]] bound",
            add("(impl [forall T] [Top [Crate T]])"),
        ),
        // at one type
        (
            vec![
                CHAIN,
                "(impl [forall T with [Sub T]] [Sup T])",
                "(impl [Sub Rod])",
            ],
            "2 error (impl): Sub needs [Top Rod], and Rod has no Top impl",
            add("(impl [Top Rod])"),
        ),
        // a longer loop
        (
            vec![
                CHAIN,
                more,
                "(impl [forall T with [More [Crate T]]] [Sub [Crate T]])",
                sup,
                "(impl [forall T] [More [Crate T]])",
            ],
            "4 error (impl): More needs [Top [Crate T]], and there is no [Top [Crate T]] bound",
            add("(impl [forall T] [Top [Crate T]])"),
        ),
        // through another type
        (
            vec![
                CHAIN,
                has,
                "(impl [forall T with [Sub [Lid T]]] [Has [Crate T]])",
                "(impl [forall T with [Has [Crate T]] [Sub [Lid T]]] [Sup [Lid T]])",
                "(impl [forall T] [Sub [Lid T]])",
            ],
            "4 error (impl): Sub needs [Top [Lid T]], and there is no [Top [Lid T]] bound",
            add("(impl [forall T] [Top [Lid T]])"),
        ),
        // with another output (#lookup_by_inputs)
        (
            vec![
                conv,
                "(impl [forall T with [Sub [Crate T] string]] [Sup [Crate T] string])",
                "(impl [forall T] [Sub [Crate T] string])",
                "(impl [forall T] [Top [Crate T] u8])",
            ],
            "2 error (type_mismatch): Sub needs [Top [Crate T] string], but the impl [Top [Crate T] u8] gives u8",
            turn("(impl [forall T] [Top [Crate T] string])"),
        ),
        // #lt_le_supertraits
        (
            vec![
                items,
                "(impl [forall T (N : usize) with [Sub [Bx T N] N]] [Sup [Bx T N] N])",
                "(impl [forall T (N : usize)] [Sub [Bx T N] N])",
            ],
            "2 error (impl): [Lt 0 N] is not proved",
            turn("(impl [forall T (N : usize) with [Lt 0 N]] [Sub [Bx T N] N])"),
        ),
    ] {
        assert_in_every_order(&items, &[want]);
        let mut items = items;
        if instead {
            items.pop();
        }
        items.push(right);
        assert_in_every_order(&items, &[]);
    }
}

#[test]
fn a_supertrait_further_up_is_missed_once() {
    // #supertraits_required: what an impl lacks has no second report at one that
    // counts on it
    let sup = "(impl [forall T with [Sub [Crate T]]] [Sup [Crate T]])";
    let sub = "(impl [forall T] [Sub [Crate T]])";
    let no_top = "error (impl): Sub needs [Top [Crate T]], and there is no [Top [Crate T]] bound";
    // More needs Sub, whose impl lacks it, with a bound or none
    let more = "(trait [Q T]) (trait [More T] with [Sub T])";
    let all = "(impl [forall U with [Q U]] [More [Crate U]])";
    assert_in_every_order(&[CHAIN, more, all, sup, sub], &[&format!("4 {no_top}")]);
    let sub_q = "(impl [forall T with [Q T]] [Sub [Crate T]])";
    let sup_q = "(impl [forall T with [Q T] [Sub [Crate T]]] [Sup [Crate T]])";
    assert_in_every_order(&[CHAIN, more, all, sup_q, sub_q], &[&format!("4 {no_top}")]);
    // what Sup lacks itself
    let own = "(impl [forall T with [Q T]] [Sup [Crate T]])";
    assert_in_every_order(
        &[
            CHAIN,
            "(trait [Q T]) (impl [Q Rod])",
            own,
            "(impl [Sub [Crate Rod]])",
        ],
        &["2 error (impl): Sup needs [Top [Crate T]], and there is no [Top [Crate T]] bound"],
    );
    // Oth reaches it through a supertrait of its own, which counts on Sub
    let oth = "(trait [Q T]) (trait [Oth T] with [Sup T])";
    assert_in_every_order(
        &[CHAIN, oth, sup, sub, "(impl [forall T] [Oth [Crate T]])"],
        &[&format!("3 {no_top}")],
    );
    // a direct one that is missing hides nothing
    let two = "(struct Rod |x : u8|) (trait [Top T]) (trait [Oth T]) \
        (trait [Sup T] with [Top T]) (trait [Sub T] with [Sup T] [Oth T])";
    assert_in_every_order(
        &[
            two,
            "(impl [forall T with [Sub T]] [Sup T])",
            "(impl [Sub Rod])",
        ],
        &[
            "2 error (impl): Sub needs [Oth Rod], and Rod has no Oth impl",
            "2 error (impl): Sub needs [Top Rod], and Rod has no Top impl",
        ],
    );
}

#[test]
fn impls_that_hide_a_missing_supertrait_from_each_other_are_reported() {
    // #supertraits_required: P and R count on each other, and M on both
    let traits = "(struct Rod |x : u8|) (trait [Top T]) (trait [Oth T]) \
        (trait [Q T] with [Top T]) (trait [S T] with [Top T]) \
        (trait [P T] with [Q T]) (trait [R T] with [S T]) (trait [M T] with [Q T])";
    let sups = "(impl [forall T with [R T]] [Q T]) (impl [forall T with [P T]] [S T])";
    let p = "1 error (impl): P needs [Top Rod], and Rod has no Top impl";
    let r = "2 error (impl): R needs [Top Rod], and Rod has no Top impl";
    let impls = ["(impl [P Rod])", "(impl [R Rod])"];
    assert_in_every_order(&[traits, impls[0], impls[1], sups], &[p, r]);
    assert_in_every_order(
        &[traits, impls[0], impls[1], sups, "(impl [M Rod])"],
        &[p, r],
    );
    assert_in_every_order(&[traits, impls[0], impls[1], sups, "(impl [Top Rod])"], &[]);
    // another trait that P lacks does not explain what R lacks
    let more = traits.replace("[P T] with [Q T]", "[P T] with [Q T] [Oth T]");
    assert_in_every_order(
        &[&more, impls[0], impls[1], sups],
        &[
            "1 error (impl): P needs [Oth Rod], and Rod has no Oth impl",
            p,
            r,
        ],
    );
}

#[test]
fn what_follows_from_a_wrong_header_is_not_reported() {
    // #lt_le_supertraits: Sub counts on an impl whose header is wrong, so what
    // its values break has no report, whatever else is wrong
    let traits = "(trait [Items T (N : usize)] given T with [Lt 0 N] fewer = {fn |t : T -> [Array u8 (- N 1)]| (panic \"\")}) \
        (trait [Sub T (N : usize)] given T with [Items T N] subs = {fn |t : T -> [Array u8 (- N 1)]| (fewer t)})";
    let wrong = "(impl [Itemz bool 0])";
    let sub = "(impl [Sub bool 0])";
    let uses = "(define u = (subs true))";
    let name = "1 error (name): Itemz is not bound";
    assert_in_every_order(&[traits, wrong, sub, uses], &[name]);
    assert_in_every_order(
        &[traits, wrong, sub, uses, "(impl [Items string 0])"],
        &[name, "4 error (impl): [Lt 0 0] does not hold"],
    );
}

#[test]
fn an_impl_entry_has_the_kinds_of_the_method() {
    // #impl_method_types, #generic_function_type
    let t = typed(
        "(trait [Tr A]
            go : [[forall U] A u8 -> u8]
            og : [[forall (N : usize)] A u8 -> u8])
         (impl [Tr u8]
            go = {fn [forall (N : usize)] |a : u8 x : u8 -> u8| x}
            og = {fn [forall (B : bool)] |a : u8 x : u8 -> u8| x})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:5: error (impl): go must be a [[forall U] u8 u8 -> u8]",
            "src/main.tsc:6: error (impl): og must be a [[forall (N : usize)] u8 u8 -> u8]",
        ]
    );
}

#[test]
fn the_reports_on_an_impl_are_in_the_order_of_its_entries() {
    // the trait has its methods the other way round
    let methods: Vec<String> = (0..10).map(|i| format!("m{i} : [A -> u8]")).collect();
    let entries: Vec<String> = (0..10)
        .rev()
        .map(|i| format!("m{i} = {{fn |x : u8 -> bool| true}}"))
        .collect();
    let t = typed(&format!(
        "(trait [Tr A] {})\n(impl [Tr u8]\n{})",
        methods.join(" "),
        entries.join("\n")
    ));
    let want: Vec<String> = (0..10)
        .rev()
        .zip(3..)
        .map(|(i, line)| format!("src/main.tsc:{line}: error (impl): m{i} must be a [u8 -> u8]"))
        .collect();
    assert_eq!(t.reports, want);
}

#[test]
fn an_impl_entry_with_a_copied_forall_list_is_compared() {
    // #impl_method_types, #generic_function_type: both lists of [P [P u8]] are
    // copies of one, in the entry or in the trait
    let t = typed(
        "(type [P X] = [[forall T] T X -> u8])
         (trait [Tr A] go : [A [[forall A2] A2 [[forall B] A2 u8 -> u8] -> u8] -> u8])
         (impl [Tr u8] go = {fn |a : u8 g : [P [P u8]] -> u8| a})
         (trait [Rt A] og : [A [P [P u8]] -> u8])
         (impl [Rt u8]
             og = {fn |a : u8 g : [[forall A] A [[forall B] A u8 -> u8] -> u8] -> u8| a})
         (impl [Rt bool]
             og = {fn |a : bool g : [[forall A] A [[forall B] B u8 -> u8] -> u8] -> u8| 1})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:3: error (impl): go must be a [u8 [[forall A2] A2 [[forall B] A2 u8 -> u8] -> u8] -> u8]",
            "src/main.tsc:6: error (impl): og must be a [u8 [[forall T] T [[forall T] T u8 -> u8] -> u8] -> u8]",
        ]
    );
}

#[test]
fn a_generic_body_calls_methods_its_bounds_cover() {
    // #bounds_permit_calls, #bounds_prove_in_body, #forall_bounds,
    // #type_argument_conflicts
    let t = typed(&format!(
        "{SHAPES}(define total_area = {{fn [forall T with [Shape T]] |a : T b : T -> f64| (+ (area a) (area b))}})\n\
         (define a = (total_area (Circle r = 1.0) (Circle r = 2.0)))\n\
         (define b = (total_area 1.0 2.0))\n\
         (define c = (total_area (Circle r = 1.0) (Square side = 1.0)))\n\
         (define d = {{fn [forall T] |x : T -> f64| (area x)}})\n\
         (define e = {{fn [forall T with [Shape T]] |x : T -> f64| (total_area x x)}})"
    ));
    assert_errors(&t, &["13 impl", "14 type_mismatch", "15 impl"]);
    assert_eq!(t.ty("total_area"), "[[forall T with [Shape T]] T T -> f64]");
}

#[test]
fn lookup_settles_outputs_from_inputs() {
    // #trait_inputs, #lookup_by_inputs, #type_argument_conflicts,
    // #unmentioned_trait_parameters, #trait_parameter_order
    let t = typed(&format!(
        "{SHAPES}(trait [Mix L R Out] given L R mix : [L R -> Out])\n\
         (impl [Mix Circle Square Circle] mix = {{fn |c : Circle s : Square -> Circle| (Circle r = (+ c.r s.side))}})\n\
         (define a = (mix (Circle r = 1.0) (Square side = 2.0)))\n\
         (define b = (mix [Circle] [Square] [Circle] (Circle r = 1.0) (Square side = 2.0)))\n\
         (define c = (mix [Circle] [Square] [Square] (Circle r = 1.0) (Square side = 2.0)))\n\
         (trait [Named T] type_name : [-> string])\n\
         (impl [Named Circle] type_name = {{fn |-> string| \"Circle\"}})\n\
         (define d = (type_name [Circle]))\n\
         (define e = (type_name))\n\
         (trait [Convert To From] convert : [From -> To])\n\
         (impl [Convert f64 Circle] convert = {{fn |c : Circle -> f64| c.r}})\n\
         (define f = (convert [f64] (Circle r = 2.0)))\n\
         (define g = (convert (Circle r = 2.0)))\n\
         (define h = {{fn [forall T U with [Mix T T U]] |a : T b : T -> U| (mix a b)}})"
    ));
    assert_errors(&t, &["15 type_mismatch", "19 type", "23 type"]);
    assert_eq!(t.ty("a"), "Circle");
    assert_eq!(t.ty("d"), "string");
    assert_eq!(t.ty("f"), "f64");
}

#[test]
fn a_generic_impl_proves_its_bounds() {
    // #impl_forall, #supertraits_implied, #goal_stack
    let t = typed(&format!(
        "{SHAPES}(trait [Show T] show : [T -> string])\n\
         (impl [Show Circle] show = {{fn |c : Circle -> string| \"circle\"}})\n\
         (impl [forall T with [Show T]] [Show [List T]]\n\
             show = {{fn |xs : [List T] -> string|\n\
                 (match (get xs 0) (Option.Some value = x) => (show x) (Option.None) => \"\")}})\n\
         (define a = (show (list (Circle r = 1.0))))\n\
         (define b = (show (list (Square side = 1.0))))\n\
         (trait [Solid T] with [Shape T] height : [T -> f64])\n\
         (define bulk = {{fn [forall T with [Solid T]] |x : T -> f64| (+ (area x) (height x))}})\n\
         (struct [Crate T] |item : T|)\n\
         (trait [Ping T] ping : [T -> string])\n\
         (trait [Pong T] pong : [T -> string])\n\
         (impl [forall T with [Pong [Crate T]]] [Ping [Crate T]] ping = {{fn |c : [Crate T] -> string| \"\"}})\n\
         (impl [forall T with [Ping [Crate T]]] [Pong [Crate T]] pong = {{fn |c : [Crate T] -> string| \"\"}})\n\
         (define c = (ping (Crate [u8] item = 1)))"
    ));
    assert_errors(&t, &["17 impl", "25 impl"]);
    assert_eq!(t.ty("a"), "string");
    assert!(t.reports[1].contains("repeats"), "{}", t.reports[1]);
}

#[test]
fn lookup_takes_the_impl_whose_bounds_hold() {
    // #several_headers_match, #no_overlap, #lookup_by_inputs: both headers
    // match a [W Size], which has no Canonical impl
    let generic = "(impl [forall T with [Canonical T]] [Open [W T] string]
        open = {fn |w : [W T] -> string| (canonical w.inner)})\n";
    let own = "(impl [Open [W Size] i32] open = {fn |w : [W Size] -> i32| w.inner.n})\n";
    for impls in [[generic, own], [own, generic]] {
        let t = typed(&format!(
            "(struct Size |n : i32|)
             (struct [W T] |inner : T|)
             (trait [Open T Out] given T open : [T -> Out])
             {}
             (define a = (open (W inner = (Size n = 4))))
             (define b = (open (W inner = 4)))",
            impls.concat()
        ));
        assert_errors(&t, &[]);
        assert_eq!(t.ty("a"), "i32");
        assert_eq!(t.ty("b"), "string");
    }
}

#[test]
fn a_goal_no_impl_proves_is_an_error() {
    // #several_headers_match, #bounds_proved_at_call: the report is on the
    // first impl whose header matches
    let generic = "(impl [forall T with [Canonical T]] [Canonical [W T]]
        canonical = {fn |w : [W T] -> string| \"generic\"})\n";
    let own = "(impl [Canonical [W Size]] canonical = {fn |w : [W Size] -> string| \"own\"})\n";
    let types = "(struct Size |n : i32|) (struct Other |n : i32|) (struct [W T] |inner : T|)\n";
    for impls in [[generic, own], [own, generic]] {
        let t = typed(&format!(
            "{types}{}(define a = (canonical (W inner = (Other n = 1))))\n\
             (define b = {{fn [forall T] |w : [W T] -> string| (canonical w)}})",
            impls.concat()
        ));
        assert_eq!(
            t.reports,
            [
                "src/main.tsc:5: error (impl): Other has no Canonical impl",
                "src/main.tsc:6: error (impl): no [Canonical T] bound"
            ]
        );
    }
    let t = typed(
        "(struct [W T] |inner : T|)
(trait [A T] a : [T -> string])
(trait [B T] b : [T -> string])
(trait [Say T] say : [T -> string])
(impl [forall T with [A T]] [Say [W T]] say = {fn |w : [W T] -> string| \"a\"})
(impl [forall T with [B T]] [Say [W T]] say = {fn |w : [W T] -> string| \"b\"})
(define tell = {fn [forall T] |x : T -> string| (say (W inner = x))})
(define c = (say (W inner = 1)))",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:7: error (impl): no [A T] bound",
            "src/main.tsc:8: error (impl): i32 has no A impl"
        ]
    );
    // #bounds_separate_impls: with no fact about N, neither bound is proved
    let t = typed(
        "(struct [Dial (Max : usize)] |reading : usize|)
(trait [Fits T] fits : [T -> string])
(impl [forall (N : usize) with [Le N 7]] [Fits [Dial N]] fits = {fn |d : [Dial N] -> string| \"low\"})
(impl [forall (N : usize) with [Lt 7 N]] [Fits [Dial N]] fits = {fn |d : [Dial N] -> string| \"high\"})
(define any = {fn [forall (N : usize)] |d : [Dial N] -> string| (fits d)})",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:5: error (impl): [Le N 7] is not proved"]
    );
}

#[test]
fn an_output_no_impl_gives_is_a_missing_impl() {
    // #bounds_proved_at_call, #bounds_settle_outputs: no type argument can
    // help, so the report is on the bound that fails, once for each
    let t = typed(
        "(trait [Open T Out] given T open : [T -> Out])
(trait [Shut T Out] given T shut : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})
(impl [forall T U with [Open T U]] [Open [List T] U] open = {fn |xs : [List T] -> U| (panic \"\")})
(impl [Shut string bool] shut = {fn |x : string -> bool| true})
(define chain = {fn [forall T U V with [Open T U] [Shut U V]] |x : T -> V| (shut (open x))})
(define both = {fn [forall T U V with [Open T U] [Shut T V]] |x : T -> Unit| ()})
(define a = (open 5))
(define b = (open (list 5)))
(define c = open [i32])
(define d = (chain 5))
(define e = (both 5))
(define f = (chain 5_u8))
(define g = (open [[List i32]] [string] (list 5)))
(define h = {fn |-> i32| (+ (open 5) 1)})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:8: error (impl): i32 has no Open impl",
            "src/main.tsc:9: error (impl): i32 has no Open impl",
            "src/main.tsc:10: error (impl): i32 has no Open impl",
            "src/main.tsc:11: error (impl): i32 has no Open impl",
            "src/main.tsc:12: error (impl): i32 has no Open impl",
            "src/main.tsc:12: error (impl): i32 has no Shut impl",
            "src/main.tsc:14: error (impl): i32 has no Open impl",
            "src/main.tsc:15: error (impl): i32 has no Open impl"
        ]
    );
    assert_eq!(t.ty("f"), "bool");
}

#[test]
fn an_output_says_why_its_bound_fails() {
    // #lookup_by_inputs, #goal_stack, #bound_facts
    let t = typed(
        "(struct [Dial (N : usize)] |n : usize|)
(struct [Crate T] |item : T|)
(trait [Open T Out] given T open : [T -> Out])
(trait [Shut T Out] given T shut : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})
(impl [forall (N : usize) with [Le N 7]] [Open [Dial N] string] open = {fn |d : [Dial N] -> string| \"low\"})
(impl [forall T U with [Shut [Crate T] U]] [Open [Crate T] U] open = {fn |c : [Crate T] -> U| (shut c)})
(impl [forall T U with [Open [Crate T] U]] [Shut [Crate T] U] shut = {fn |c : [Crate T] -> U| (open c)})
(define part = {fn [forall T U with [Open T [List U]]] |x : T -> Unit| ()})
(define a = (open (Dial [9] n = 1)))
(define b = {fn [forall (N : usize)] |d : [Dial N] -> Unit| (do (open d) ())})
(define c = (open (Crate item = 1)))
(define d = (part 5_u8))
(define e = part [u8])",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:10: error (impl): [Le 9 7] does not hold",
            "src/main.tsc:11: error (impl): [Le N 7] is not proved",
            "src/main.tsc:12: error (impl): the goal [Open [Crate i32] _] repeats: it depends on itself",
            "src/main.tsc:13: error (type_mismatch): Out is [List U] in the bound [Open u8 [List U]], but the impl [Open u8 string] gives string",
            "src/main.tsc:14: error (type_mismatch): Out is [List U] in the bound [Open u8 [List U]], but the impl [Open u8 string] gives string"
        ]
    );
}

#[test]
fn a_missing_bound_leaves_an_open_output_blank() {
    // #bounds_permit_calls, #lookup_by_inputs: an output that nothing gives
    // is `_`, also when the function calls itself; one that is written is
    // shown, in a field's default too
    let t = typed(
        "(trait [Mix L R Out] given L R mix : [L R -> Out])
(define a = {fn [forall T U] |x : T y : U -> Unit| (do (mix x y) ())})
(define b = {fn [forall T] |x : T -> Unit| (do (mix (list x) 1) ())})
(define c = {fn [forall T U] |x : T y : U -> i32| (mix [T] [U] [i32] x y)})
(define d = {fn [forall T] |x : T -> Unit| (do (map x to_string [u8]) ())})
(define e = {fn [forall S T U with [Mix S T U]] |x : S y : T -> Unit| (e y x)})
(struct [P T U] |x : T y : U z : T = (mix [T] [U] [T] x y)|)",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (impl): no [Mix T U _] bound",
            "src/main.tsc:3: error (impl): no [Mix [List T] i32 _] bound",
            "src/main.tsc:4: error (impl): no [Mix T U i32] bound",
            "src/main.tsc:5: error (impl): no [MapItems T [u8 -> string] _] bound",
            "src/main.tsc:6: error (impl): no [Mix T S _] bound",
            "src/main.tsc:7: error (impl): no [Mix T U T] bound"
        ]
    );
}

#[test]
fn what_only_a_type_argument_settles_is_still_asked_for() {
    // #unsettled_type_parameter: only what a type argument can settle, and a
    // bound that fails is reported next to it
    let t = typed(
        "(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"\"})
(define names = {fn [forall T U X with [Open T U]] |x : T -> Unit| ()})
(define late = {fn [forall T X U with [Open T U]] |x : T -> Unit| ()})
(define within = {fn [forall T U (M : usize) with [Open T U] [Lt M 4]] |x : T -> Unit| ()})
(define a = (names 5_u8))
(define b = (names 5))
(define c = (late 5))
(define d = names [i32])
(define e = open)
(define f = (within 5_u8))",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:6: error (type): nothing settles X; write names [u8] [string] [X]",
            "src/main.tsc:7: error (type): nothing settles X; write names [i32] [U] [X]",
            "src/main.tsc:7: error (impl): i32 has no Open impl",
            "src/main.tsc:8: error (type): nothing settles X; write late [i32] [X]",
            "src/main.tsc:8: error (impl): i32 has no Open impl",
            "src/main.tsc:9: error (impl): i32 has no Open impl",
            "src/main.tsc:10: error (type): nothing settles T; write open [T]",
            "src/main.tsc:11: error (type): nothing settles M; write within [u8] [string] [M]"
        ]
    );
}

#[test]
fn advice_leaves_out_what_a_bound_settles() {
    // #unsettled_type_parameter, #bounds_settle_outputs: with T given,
    // [Open T Out] settles Out, so only T is asked for. #omitted_type_arguments:
    // one before the last that is asked for can't be left out
    let items = "(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})
(impl [Open string bool] open = {fn |x : string -> bool| true})
(trait [Conv L R Out] given L R conv : [L -> Out])
(impl [Conv u8 bool string] conv = {fn |x : u8 -> string| \"c\"})
(trait [Leng T (N : usize)] given T)
(impl [Leng u8 3])";
    let fns = [
        ("first", "U T with [Open T U]", "u8"),
        ("mid", "T U X with [Open T U]", "u8"),
        ("chain", "T U V with [Open T U] [Open U V]", "u8"),
        ("two", "A B U V with [Open A U] [Open B V]", "u8"),
        ("leng", "T (N : usize) with [Leng T N] [Lt N 5]", "u8"),
        ("same", "T U with [Canonical T]", "u8"),
    ]
    .map(|(name, params, x)| format!("{name} = {{fn [forall {params}] |x : {x} -> Unit| ()}}"));
    let table = [
        (
            "first",
            "U or T; write first [U] [T]",
            "first [string] [u8]",
        ),
        (
            "(first 1)",
            "U or T; write first [U] [T]",
            "(first [string] [u8] 1)",
        ),
        (
            "mid",
            "T or U or X; write mid [T] [U] [X]",
            "mid [u8] [string] [i32]",
        ),
        (
            "mid [u8]",
            "X; write mid [u8] [string] [X]",
            "mid [u8] [string] [i32]",
        ),
        ("chain", "T; write chain [T]", "chain [u8]"),
        ("(chain 1)", "T; write chain [T]", "(chain [u8] 1)"),
        ("two", "A or B; write two [A] [B]", "two [u8] [string]"),
        ("two [u8]", "B; write two [u8] [B]", "two [u8] [string]"),
        ("leng", "T; write leng [T]", "leng [u8]"),
        // a bound with no output settles nothing
        ("same", "T or U; write same [T] [U]", "same [u8] [i32]"),
        ("open", "T; write open [T]", "open [u8]"),
        ("conv [u8]", "R; write conv [u8] [R]", "conv [u8] [bool]"),
        (
            "(conv 1_u8)",
            "R; write conv [u8] [R]",
            "(conv [u8] [bool] 1)",
        ),
        ("get", "C; write get [C]", "get [List u8]"),
        (
            "map",
            "C or F; write map [C] [F]",
            "map [List u8] [u8 -> u8]",
        ),
        (
            "zip",
            "A or B or F; write zip [A] [B] [F]",
            "zip [List u8] [List u8] [u8 u8 -> u8]",
        ),
    ];
    let defines = fns
        .iter()
        .map(|f| format!("\n(define {f})"))
        .collect::<String>();
    follows(
        &format!("{items}{defines}"),
        |used| format!("(define a = {used})"),
        &table,
    );
    // a let-bound fn says the same
    let lets = fns
        .iter()
        .map(|f| format!("(let {f}) "))
        .collect::<String>();
    follows(
        items,
        |used| format!("(define a = {{fn |-> Unit| (do {lets}(let b = {used}) ())}})"),
        &table,
    );
    // nor does a literal's name what a bound settles
    let t = typed(&format!(
        "{items}\n(define a = {{fn |-> Unit| (do (let b = {{do {{fn [forall T U with [Open T U]] |x : u8 -> Unit| ()}}}}) ())}})"
    ));
    assert_eq!(
        t.reports,
        ["src/main.tsc:8: error (type): nothing settles T; \
             type arguments follow a name, so bind the fn first"]
    );
}

#[test]
fn advice_reads_the_bounds_in_order() {
    // #bounds_settle_outputs: [Open B C] settles C, but only after [Conv C D A]
    // is read, so with D alone given nothing settles A. An argument for x
    // settles C before any bound is read. A bound may use C before one that has
    // it as an output, since the type of x names it
    let items = "(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})
(trait [Conv L R Out] given L R conv : [L R -> Out])
(impl [Conv string bool u8] conv = {fn |x : string y : bool -> u8| 1})";
    let f = "f = {fn [forall B D C A with [Conv C D A] [Open B C]] |x : C b : B d : D -> A| (conv x d)}";
    let table = [
        (
            "f",
            "B or D or C; write f [B] [D] [C]",
            "f [u8] [bool] [string]",
        ),
        (
            "f [u8]",
            "D or A; write f [u8] [D] [string] [A]",
            "f [u8] [bool] [string] [u8]",
        ),
        (
            "f [u8] [bool]",
            "A; write f [u8] [bool] [string] [A]",
            "f [u8] [bool] [string] [u8]",
        ),
        (
            "(f [u8] (panic) 1 (panic))",
            "D or A; write f [u8] [D] [string] [A]",
            "(f [u8] [bool] [string] [u8] (panic) 1 (panic))",
        ),
        (
            "(f \"s\" 1_u8 (panic))",
            "D; write f [u8] [D]",
            "(f [u8] [bool] \"s\" 1_u8 (panic))",
        ),
    ];
    follows(
        &format!("{items}\n(define {f})"),
        |used| format!("(define a = {used})"),
        &table,
    );
    // a let-bound fn says the same
    follows(
        items,
        |used| format!("(define a = {{fn |-> Unit| (do (let {f}) (let b = {used}) ())}})"),
        &table,
    );
}

/// Sub implies Open, whose output it takes as an input.
const IMPLIED_OPEN: &str = "(trait [Open T Out] given T open : [T -> Out])
(trait [Sub T U] with [Open T U] sub : [T -> u8])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"o\"})
(impl [Sub u8 string] sub = {fn |x : u8 -> u8| x})
";

#[test]
fn a_bound_settles_what_it_implies() {
    // #bounds_settle_outputs, #supertraits_implied
    for uses in [
        "(define f = {fn [forall T U with [Sub T U]] |x : T -> U| (open x)})
         (define a : string = (f 3_u8))
         (define b : [u8 -> string] = f [u8])",
        // by the bound itself too, before and after
        "(define f = {fn [forall T U with [Sub T U] [Open T U]] |x : T -> U| (open x)})
         (define a : string = (f 3_u8))",
        "(define f = {fn [forall T U with [Open T U] [Sub T U]] |x : T -> U| (open x)})
         (define a : string = (f 3_u8))",
        // a method, in a body as well, where the bound in scope proves it
        "(define a : u8 = (sub 3_u8))",
        "(define f = {fn [forall T U with [Sub T U]] |x : T -> U| (do (sub x) (open x))})
         (define g = {fn [forall A B with [Sub A B]] |x : A -> B| (f x)})
         (define a : string = (g 3_u8))",
        // a let-bound fn, and a parameter with a generic type
        "(define a = {fn |-> string| (do
             (let f = {fn [forall T U with [Sub T U]] |x : T -> U| (open x)})
             (f 3_u8))})",
        "(define a = {fn |k : [[forall T U with [Sub T U]] T -> U] -> string| (k 3_u8)})",
        // a later bound may use it, and so may an input of the bound itself
        "(impl [Open string bool] open = {fn |x : string -> bool| true})
         (define f = {fn [forall T U V with [Sub T U] [Open U V]] |x : T -> V| (open (open x))})
         (define a : bool = (f 3_u8))",
        "(trait [Conv T U V] given T U with [Open T U] conv : [T U -> V])
         (impl [Conv u8 string bool] conv = {fn |x : u8 y : string -> bool| true})
         (define f = {fn [forall T U V with [Conv T U V]] |x : T -> V| (conv x (open x))})
         (define a : bool = (f 3_u8))",
        // two levels up
        "(trait [Deep T U] with [Sub T U])
         (impl [Deep u8 string])
         (define f = {fn [forall T U with [Deep T U]] |x : T -> U| (open x)})
         (define a : string = (f 3_u8))",
    ] {
        let t = typed(&format!("{IMPLIED_OPEN}{uses}"));
        assert_eq!(t.reports, [] as [&str; 0], "{uses}");
    }
    // an earlier bound may not
    let t = typed(&format!(
        "{IMPLIED_OPEN}(impl [Open string bool] open = {{fn |x : string -> bool| true}})
(define f = {{fn [forall T U V with [Open U V] [Sub T U]] |x : T -> V| (open (open x))}})
(define a = (f 3_u8))"
    ));
    assert_eq!(
        t.reports,
        ["src/main.tsc:7: error (type): nothing settles V; write f [u8] [string] [V]"]
    );
}

#[test]
fn the_order_of_supertraits_settles_nothing() {
    // #bounds_settle_outputs: [Open U V] uses what [Open T U] settles
    for sups in ["[Open U V] [Open T U]", "[Open T U] [Open U V]"] {
        for body in ["(open (open x))", "(open [U] (open x))"] {
            let t = typed(&format!(
                "(trait [Open T Out] given T open : [T -> Out])
(trait [Both T U V] with {sups})
(impl [Open u8 string] open = {{fn |x : u8 -> string| \"o\"}})
(impl [Open string u16] open = {{fn |x : string -> u16| 7}})
(impl [Both u8 string u16])
(define f = {{fn [forall T U V with [Both T U V]] |x : T -> V| {body}}})
(define a : u16 = (f 3_u8))"
            ));
            assert_eq!(t.reports, [] as [&str; 0], "{sups} {body}");
        }
    }
}

#[test]
fn an_implied_bound_that_fails_is_reported_once() {
    // #bounds_proved_at_call, #bounds_settle_outputs: as where the list has
    // [Open T U] too. If Open holds, Sub is what is missing
    let f = "f = {fn [forall T U with BOUNDS] |x : T -> U| (open x)}";
    let open = "(trait [Open T Out] given T open : [T -> Out])
(trait [Sub T U] with [Open T U])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"o\"})";
    for bounds in ["[Sub T U]", "[Open T U] [Sub T U]"] {
        let f = f.replace("BOUNDS", bounds);
        let t = typed(&format!(
            "{open}
(define {f})
(define a = (f 1_u16))
(define b = f [u16])
(define c = (f 1_u8))
(define d = {{fn |-> Unit| (do (let {f}) (f 1_u16) ())}})"
        ));
        assert_eq!(
            t.reports,
            [
                "src/main.tsc:5: error (impl): u16 has no Open impl",
                "src/main.tsc:6: error (impl): u16 has no Open impl",
                "src/main.tsc:7: error (impl): no Sub impl takes u8 and string",
                "src/main.tsc:8: error (impl): u16 has no Open impl",
            ],
            "{bounds}"
        );
    }
}

#[test]
fn an_impl_that_two_bounds_need_is_missing_once() {
    // #bounds_proved_at_call: it is one mistake at a use, though not at two
    let traits = "(trait [Who T]) (trait [Hey T]) (trait [Op T U] given T)
(struct [W T] |x : T|) (impl [forall T with [Who T]] [Who [W T]])";
    let cases = [
        // (bounds of T, U and V, impls that make it right, the reports)
        (
            "[Who T] [Who U]",
            "(impl [Who i32])",
            &["i32 has no Who impl"][..],
        ),
        (
            "[Who [W T]] [Who [W U]]",
            "(impl [Who i32])",
            &["i32 has no Who impl"],
        ),
        (
            "[Who T] [Who [W T]]",
            "(impl [Who i32])",
            &["i32 has no Who impl"],
        ),
        // two outputs that are open
        (
            "[Op T V] [Op U V] [Op U V]",
            "(impl [Op i32 u8])",
            &["i32 has no Op impl"],
        ),
        // two traits, or two types
        (
            "[Who T] [Hey U]",
            "(impl [Who i32]) (impl [Hey i32])",
            &["i32 has no Who impl", "i32 has no Hey impl"],
        ),
        (
            "[Who T] [Who (LIST U)]",
            "(impl [Who i32]) (impl [Who [List i32]])",
            &["i32 has no Who impl", "[List i32] has no Who impl"],
        ),
    ];
    for (bounds, impls, says) in cases {
        let bounds = bounds.replace("(LIST U)", "[List U]");
        let settle = match bounds.contains('V') {
            true => "",
            false => " [Op bool V]",
        };
        let program = |impls: &str| {
            typed(&format!(
                "{traits} (impl [Op bool bool]) {impls}
(define g = {{fn [forall T U V with {bounds}{settle}] |x : T y : U -> u8| 1}})
(define a = (g 1 2))
(define b = g [i32] [i32])
(define c = {{fn |-> Unit| (do (let f = {{fn [forall T U V with {bounds}{settle}] |x : T y : U -> u8| 1}}) (f 1 2) ())}})"
            ))
        };
        assert_eq!(program(impls).reports, [] as [&str; 0], "{bounds}");
        let want: Vec<String> = [4, 5, 6]
            .iter()
            .flat_map(|line| {
                says.iter()
                    .map(move |s| format!("src/main.tsc:{line}: error (impl): {s}"))
            })
            .collect();
        assert_eq!(program("").reports, want, "{bounds}");
    }
    // Lt and Le have no impl. A goal that repeats is no more proved the second
    // time
    let t = typed(
        "(define g = {fn [forall (N : usize) (M : usize) with [Lt 3 N] [Lt 3 M]] |x : [Array u8 N] y : [Array u8 M] -> u8| 1})
(define a = {fn |x : [Array u8 2] y : [Array u8 2] z : [Array u8 1] -> u8| (do (g x y) (g x z))})
(define b = {fn [forall (K : usize)] |x : [Array u8 K] -> u8| (g x x)})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:2: error (impl): [Lt 3 2] does not hold",
            "src/main.tsc:2: error (impl): [Lt 3 2] does not hold",
            "src/main.tsc:2: error (impl): [Lt 3 1] does not hold",
            "src/main.tsc:3: error (impl): [Lt 3 K] is not proved",
        ]
    );
    // an output that is written shows in the words, and each needs its own bound
    let t = typed(
        "(trait [Op T U] given T)
(define g = {fn [forall T U V with [Op T U] [Op T V]] |x : T -> u8| 1})
(define f = {fn [forall T] |x : T -> u8| (g [T] [u8] [string] x)})
(define h = {fn [forall T] |x : T -> u8| (g x)})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:3: error (impl): no [Op T u8] bound",
            "src/main.tsc:3: error (impl): no [Op T string] bound",
            "src/main.tsc:4: error (impl): no [Op T _] bound",
        ]
    );
}

#[test]
fn two_types_with_one_name_lack_an_impl_each() {
    // #bounds_proved_at_call: messages show a type's name without its module
    let t = typed_files(&[
        (
            "main",
            "(mod geo::a) (mod geo::b) (trait [Who T])
(define g = {fn [forall T U with [Who T] [Who U]] |x : T y : U -> u8| 1})
(define c = (g (a::Rod n = 1) (b::Rod n = 1)))
(define main = {fn |-> Unit| ()})",
        ),
        ("geo::a", "(struct Rod |n : i32|)\n(export Rod)\n"),
        ("geo::b", "(struct Rod |n : i32|)\n(export Rod)\n"),
    ]);
    let want = "src/main.tsc:3: error (impl): Rod has no Who impl";
    assert_eq!(t.reports, [want, want]);
}

#[test]
fn advice_leaves_out_what_an_implied_bound_settles() {
    // #unsettled_type_parameter, #bounds_settle_outputs
    follows(
        &format!(
            "{IMPLIED_OPEN}(define f = {{fn [forall T U X with [Sub T U]] |x : T -> Unit| ()}})
(define g = {{fn [forall U T with [Sub T U]] |x : u8 -> Unit| ()}})"
        ),
        |used| format!("(define a = {used})"),
        &[
            (
                "(f 3_u8)",
                "X; write f [u8] [string] [X]",
                "(f [u8] [string] [bool] 3_u8)",
            ),
            (
                "f [u8]",
                "X; write f [u8] [string] [X]",
                "f [u8] [string] [bool]",
            ),
            ("sub", "T; write sub [T]", "sub [u8]"),
            ("g", "U or T; write g [U] [T]", "g [string] [u8]"),
        ],
    );
}

#[test]
fn a_supertrait_with_an_error_may_settle_what_the_bound_names() {
    // #unsettled_type_parameter: the report on the trait is the only one. X is
    // no concern of the bound's
    for (traits, line, says) in [
        (
            "(trait [Sub T U] with [Opn T U])",
            1,
            "error (name): Opn is not bound",
        ),
        (
            "(trait [Open T U] given Q open : [T -> U]) (trait [Sub T U] with [Open T U])",
            1,
            "error (name): Q is not a parameter of Open",
        ),
        (
            "(trait [Open T U] given T open : [T -> U]) (trait [Sub T U] with [Open T [Array U]])",
            1,
            "error (type): Array takes two type arguments",
        ),
    ] {
        let t = typed(&format!(
            "{traits}
(define f = {{fn [forall T U with [Sub T U]] |x : T -> Unit| ()}})
(define g = {{fn [forall T U X with [Sub T U]] |x : T -> Unit| ()}})
(define a = (f 1_u8))
(define b = f [u8])
(define c = (g 1_u8))"
        ));
        assert_eq!(
            t.reports,
            [
                format!("src/main.tsc:{line}: {says}"),
                "src/main.tsc:6: error (type): nothing settles X; write g [u8] [U] [X]".into(),
            ],
            "{traits}"
        );
    }
}

#[test]
fn a_refused_bound_is_reported_once_where_it_is() {
    // #bound_value_arguments: at the bound, not again where tag is used,
    // though nothing settles N or P there
    let t = typed(
        "(struct [Tag (N : usize) P] |p : P|)
(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"\"})
(define tag = {fn [forall T (N : usize) P with [Open T [Tag (+ N 1) P]]] |x : T -> Unit| ()})
(define a = tag [u8])
(define b = (tag 5_u8))",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:4: error (type): a bound holds no expression, and [Tag (+ 1 N) P] holds (+ 1 N)"
        ]
    );
}

#[test]
fn a_wrong_value_in_a_bound_or_header_is_reported_once() {
    // #value_argument_fits_kind, #parameter_kind_errors: the rest of the bound
    // or header still says what it says, so a use has no report of its own
    let size = "(define size = {fn [forall T (N : usize) with [Leng T N]] |x : T -> usize| (value_of [N])})";
    let meth = "(trait [Meth T (N : usize)] given T cnt : [T -> [Array u8 N]])";
    let cases = [
        // an impl's output
        (8, format!("{size}\n(impl [Leng bool WRONG])\n(define a = (size true))")),
        (
            8,
            format!("{meth}\n(impl [Meth bool WRONG] cnt = {{fn |x : bool -> [Array u8 3]| (array 1_u8 2_u8 3_u8)}})\n(define a : [Array u8 3] = (cnt true))"),
        ),
        // a bound of a function, in its body and at a use
        (
            8,
            format!("{size}\n(define h = {{fn [forall T with [Leng T WRONG]] |x : T -> usize| (size x)}})\n(define a = (h 1_u8))"),
        ),
        (
            7,
            "(define h = {fn [forall (N : usize) with [Le N WRONG]] |x : [V N] -> usize| x.n})\n(define a = (h (V [2] n = 1)))".into(),
        ),
        // a supertrait, and what a bound on the trait says of its own
        (
            8,
            format!("{size}\n(trait [Sup T] with [Leng T WRONG] sup : [T -> u8])\n(define h = {{fn [forall T with [Sup T]] |x : T -> usize| (size x)}})"),
        ),
        (
            10,
            format!("{meth}\n(trait [Sup T (N : usize)] given T with [Meth T N] sup : [T -> u8])\n(define two = {{fn |xs : [Array u8 2] -> u8| 1}})\n(define h = {{fn [forall T with [Sup T WRONG]] |x : T -> u8| (two (cnt x))}})"),
        ),
    ];
    let wrong = [
        ("(- 2 5)", "(- 2 5) underflows"),
        ("true", "expects a usize value, found a bool"),
    ];
    for (value, says) in wrong {
        for (line, items) in &cases {
            let items = items.replace("WRONG", value);
            let reports = after_lengths(&items);
            let [one] = &reports[..] else {
                panic!("{items}\n{reports:?}");
            };
            assert!(
                one.starts_with(&format!("src/main.tsc:{line}: error (type): ")),
                "{one}"
            );
            assert!(one.ends_with(says), "{one}");
        }
    }
    // a mistake beside it still has its report
    assert_eq!(
        after_lengths(&format!(
            "{size}\n(impl [Leng bool (- 2 5)])\n(define a = (size \"s\"))\n(impl [Tr u8] tr = {{fn |x : bool -> u8| 1}})"
        )),
        [
            "src/main.tsc:8: error (type): (- 2 5) underflows",
            "src/main.tsc:9: error (impl): string has no Leng impl",
            "src/main.tsc:10: error (impl): tr must be a [u8 -> u8]",
        ]
    );
}

#[test]
fn an_output_that_nobody_gave_is_not_as_given() {
    // #bounds_proved_at_call: U is i32 by the first place it stands in, so V
    // stays open. The bound names it, not a type argument, also where another
    // parameter is missing
    let t = typed(
        "(struct [P3 A B C] |a : A b : B c : C|)
(struct [P4 A B C (N : usize)] |a : A b : B c : C|)
(trait [Tri T Out] given T)
(trait [Quad T Out] given T)
(impl [Tri u8 [P3 i32 string bool]])
(impl [Quad u8 [P4 i32 string bool 3]])
(define tri = {fn [forall T U V with [Tri T [P3 U U V]]] |x : T -> Unit| ()})
(define quad = {fn [forall T U V (N : usize) with [Quad T [P4 U U V 3]]] |x : T -> Unit| ()})
(define a = (tri 1_u8))
(define b = tri [u8])
(define c = quad [u8])
(define d = tri [u8] [i32] [bool])",
    );
    let tri = "but the impl [Tri u8 [P3 i32 string bool]] gives [P3 i32 string bool]";
    let in_bound = format!("Out is [P3 i32 i32 V] in the bound [Tri u8 [P3 i32 i32 V]], {tri}");
    assert_eq!(
        t.reports,
        [
            format!("src/main.tsc:9: error (type_mismatch): {in_bound}"),
            format!("src/main.tsc:10: error (type_mismatch): {in_bound}"),
            "src/main.tsc:11: error (type_mismatch): Out is [P4 i32 i32 V 3] in the bound [Quad u8 [P4 i32 i32 V 3]], but the impl [Quad u8 [P4 i32 string bool 3]] gives [P4 i32 string bool 3]".to_string(),
            format!("src/main.tsc:12: error (type_mismatch): Out is [P3 i32 i32 bool] in the bound [Tri u8 [P3 i32 i32 bool]], {tri}"),
        ]
    );
}

/// Traits whose outputs lookup finds, and functions with bounds on them. An
/// item that follows is on line 12.
const OUTPUTS: &str = "(trait [Open T Out] given T)
(impl [Open u8 string])
(impl [Open bool i32])
(trait [Leng T (N : usize)] given T)
(impl [Leng u8 3])
(trait [Tw T A B] given T)
(impl [Tw u8 string bool])
(define ou = {fn [forall T U with [Open T U]] |x : T y : U -> Unit| ()})
(define same = {fn [forall T with [Tw T string string]] |x : T -> Unit| ()})
(define two = {fn [forall A B U with [Open A U] [Open B U]] |x : A y : B -> Unit| ()})
(define ln = {fn [forall T (N : usize) with [Leng T N]] |x : T y : [Array i32 N] -> Unit| ()})
";

/// Checks that each item has one report, a type mismatch that starts with what
/// stands beside it. The report goes on with what lookup finds.
fn assert_sources(cases: &[(&str, &str)]) {
    for (item, says) in cases {
        let t = typed(&format!("{OUTPUTS}{item}"));
        let start = format!("error (type_mismatch): {says}, but the ");
        assert!(
            t.reports.len() == 1 && t.reports[0].contains(&start),
            "{item}\n{:#?}",
            t.reports
        );
    }
}

#[test]
fn an_output_is_said_to_come_from_what_settled_it() {
    // #bounds_proved_at_call, #type_argument_conflicts: as given only if a type
    // argument gave it
    assert_sources(&[
        ("(define a = (ou [u8] [i32] 1 5))", "Out is i32 as given"),
        ("(define a = ou [u8] [i32])", "Out is i32 as given"),
        ("(define a = ln [u8] [2])", "N is 2 as given"),
        ("(define a = (ou 1_u8 5))", "Out is i32 from 5"),
        ("(define a = (ou [u8] 1 5))", "Out is i32 from 5"),
        (
            "(define a = (ou y = (+ 1 2) x = 1_u8))",
            "Out is i32 from (+ 1 2)",
        ),
        (
            "(define a = (ln 1_u8 (array 1 2)))",
            "N is 2 from (array 1 2)",
        ),
        // an earlier bound settles U
        (
            "(define a = (two 1_u8 true))",
            "Out is string in the bound [Open bool string]",
        ),
        (
            "(define a = two [u8] [bool])",
            "Out is string in the bound [Open bool string]",
        ),
        // the bound names the output, or a type around it
        (
            "(define a = (same 1_u8))",
            "B is string in the bound [Tw u8 string string]",
        ),
        (
            "(define a = same [u8])",
            "B is string in the bound [Tw u8 string string]",
        ),
        (
            "(define a = ({fn [forall T with [Leng T 4]] |x : T -> Unit| ()} 1_u8))",
            "N is 4 in the bound [Leng u8 4]",
        ),
        (
            "(define pr = {fn [forall T U with [Open T [Pair U U]]] |x : T -> Unit| ()})
(define a = (pr [u8] [i32] 1))",
            "Out is [Pair i32 i32] in the bound [Open u8 [Pair i32 i32]]",
        ),
        (
            "(define pr = {fn [forall T U with [Open T [Pair U U]]] |x : T y : U -> Unit| ()})
(define a = (pr 1_u8 5))",
            "Out is [Pair i32 i32] in the bound [Open u8 [Pair i32 i32]]",
        ),
        // an alias is what it stands for
        (
            "(type [Id X] = X)
(define al = {fn [forall T U with [Open T [Id U]]] |x : T y : U -> Unit| ()})
(define a = (al 1_u8 5))",
            "Out is i32 from 5",
        ),
        // each output has its own source
        (
            "(define ab = {fn [forall T A B with [Tw T A B]] |x : T a : A b : B -> Unit| ()})
(define a = (ab [u8] [i32] 1 5 6))",
            "A is i32 as given",
        ),
        (
            "(define ab = {fn [forall T A B with [Tw T A B]] |x : T a : A b : B -> Unit| ()})
(define a = (ab [u8] [string] 1 \"s\" 6))",
            "B is i32 from 6",
        ),
        // the first of two that agree
        (
            "(define z = {fn [forall T U with [Open T U]] |x : T y : U z : U -> Unit| ()})
(define a = (z 1_u8 5 6))",
            "Out is i32 from 5",
        ),
    ]);
}

#[test]
fn an_output_has_its_source_however_the_function_is_reached() {
    // #bounds_proved_at_call, #type_parameters_per_call
    let run = |body: &str| format!("(define f = {{fn |-> Unit| {body}}})");
    let let_bound = |body: &str| {
        run(&format!(
            "(do (let g = {{fn [forall T U with [Open T U]] |x : T y : U -> Unit| ()}}) {body} ())"
        ))
    };
    let within = |bound: &str| {
        format!(
            "(define f = {{fn [forall V] |v : V -> Unit| (do
    (let g = {{fn [forall T with [Open T {bound}]] |x : T -> Unit| ()}})
    (g 1_u8))}})"
        )
    };
    let cases = [
        // a let-bound fn, a literal, and a parameter with a generic type
        (let_bound("(g 1_u8 5)"), "Out is i32 from 5"),
        (let_bound("(g [u8] [i32] 1 5)"), "Out is i32 as given"),
        (let_bound("(let h = g [u8] [i32])"), "Out is i32 as given"),
        (
            run("({fn [forall T U with [Open T U]] |x : T y : U -> Unit| ()} 1_u8 5)"),
            "Out is i32 from 5",
        ),
        (
            "(define f = {fn |g : [[forall T U with [Open T U]] T U -> Unit] -> Unit| (g 1_u8 5)})"
                .into(),
            "Out is i32 from 5",
        ),
        (
            "(define f = {fn |g : [[forall T with [Open T bool]] T -> Unit] -> Unit| (g 1_u8)})"
                .into(),
            "Out is bool in the bound [Open u8 bool]",
        ),
        // its own name, where U is also the parameter of the code around
        (
            "(define f = {fn go [forall T U with [Open T U]] |x : T y : U -> Unit| (go 1_u8 y)})"
                .into(),
            "Out is U from y",
        ),
        // a method
        (
            "(define a = (push (list [u8] 1) 5))".into(),
            "T is i32 from 5",
        ),
        // a parameter of the fn around: written, an argument's, or the bound's
        (
            "(define f = {fn [forall V] |v : V -> Unit| (ou [u8] [V] 1 v)})".into(),
            "Out is V as given",
        ),
        (
            "(define f = {fn [forall V] |v : V -> Unit| (ou 1_u8 v)})".into(),
            "Out is V from v",
        ),
        (within("V"), "Out is V in the bound [Open u8 V]"),
        (
            within("[List V]"),
            "Out is [List V] in the bound [Open u8 [List V]]",
        ),
        // a bound in scope gives another
        (
            "(define s = {fn [forall T with [Open T bool]] |x : T -> Unit| ()})
(define f = {fn [forall T with [Open T string]] |x : T -> Unit| (s x)})"
                .into(),
            "Out is bool in the bound [Open T bool]",
        ),
        (
            "(define f = {fn [forall T with [Open T string]] |x : T -> Unit| (ou x 5)})".into(),
            "Out is i32 from 5",
        ),
    ];
    let cases: Vec<(&str, &str)> = cases.iter().map(|(i, s)| (&i[..], *s)).collect();
    assert_sources(&cases);
}

#[test]
fn the_source_of_an_output_is_in_the_file_of_the_call() {
    // #bounds_proved_at_call: the function and its bound are in another module
    let t = typed_files(&[
        (
            "main",
            "(mod lib::geo)
(define a = (geo::ou 1_u8 55))
(define b = (geo::so 1_u8))
(define main = {fn |-> Unit| ()})",
        ),
        (
            "lib::geo",
            "(trait [Open T Out] given T)
(impl [Open u8 string])
(define ou = {fn [forall T U with [Open T U]] |x : T y : U -> Unit| ()})
(define so = {fn [forall T with [Open T bool]] |x : T -> Unit| ()})
(export ou so)",
        ),
    ]);
    let gives = "but the impl [Open u8 string] gives string";
    assert_eq!(
        t.reports,
        [
            format!("src/main.tsc:2: error (type_mismatch): Out is i32 from 55, {gives}"),
            format!(
                "src/main.tsc:3: error (type_mismatch): Out is bool in the bound [Open u8 bool], {gives}"
            ),
        ]
    );
}

/// What the tests on expressions in a bound share. An item that follows is on
/// line 7.
const LENGTHS: &str = "(struct [V (N : usize)] |n : usize|)
(struct [W T] |inner : T|)
(trait [Leng T (N : usize)] given T)
(trait [Tr T] tr : [T -> u8])
(impl [Leng u8 5])
(type [Up (N : usize)] = [Array u8 (+ N 1)])
";

/// The reports of `items`, which start on line 7.
fn after_lengths(items: &str) -> Vec<String> {
    typed(&format!("{LENGTHS}{items}")).reports
}

#[test]
fn a_bound_holds_no_expression() {
    // #bound_value_arguments, #where_expressions_appear,
    // #structure_checks_expand: in each list of bounds, in an input and an
    // output, and inside a type
    let up = ", and [Array u8 (+ 1 N)] holds (+ 1 N)";
    let cases = [
        (
            "(define f = {fn [forall T (N : usize) with [Leng T (+ N 1)]] |x : T y : [V N] -> Unit| ()})",
            "",
        ),
        (
            "(define f = {fn [forall T (N : usize) with [Tr [Array u8 (+ N 1)]]] |x : T y : [V N] -> Unit| ()})",
            up,
        ),
        (
            "(define f = {fn [forall T (N : usize) with [Tr [Up N]]] |x : T y : [V N] -> Unit| ()})",
            up,
        ),
        (
            "(define f = {fn [forall (N : usize) with [Tr [[Up N] -> u8]]] |y : [V N] -> Unit| ()})",
            ", and [[Array u8 (+ 1 N)] -> u8] holds (+ 1 N)",
        ),
        (
            "(define f = {fn [forall (N : usize) with [Le (+ N 1) 64]] |y : [V N] -> Unit| ()})",
            "",
        ),
        (
            "(impl [forall T (N : usize) with [Leng T (+ N 1)]] [Leng [W T] N])",
            "",
        ),
        (
            "(trait [Sup T (N : usize)] given T with [Leng T (+ N 1)])",
            "",
        ),
        (
            "(trait [Me T] me : [[forall U (N : usize) with [Leng U (+ N 1)]] T U [V N] -> u8])",
            "",
        ),
        (
            "(trait [Au T] au = {fn [forall U (N : usize) with [Leng U (+ N 1)]] |t : T u : U v : [V N] -> u8| 1})",
            "",
        ),
        (
            "(define f = {fn [forall (N : usize)] |v : [V N] g : [[forall U with [Leng U (+ N 1)]] U -> u8] -> Unit| ()})",
            "",
        ),
        (
            "(trait [Flag T (B : bool)] given T) (define f = {fn [forall T (B : bool) with [Flag T (not B)]] |x : T -> Unit| ()})",
            "",
        ),
    ];
    for (item, holds) in cases {
        let want = format!("src/main.tsc:7: error (type): a bound holds no expression{holds}");
        assert_eq!(after_lengths(item), [want], "{item}");
    }
}

#[test]
fn an_impls_input_holds_no_expression() {
    // #impl_value_arguments, #where_expressions_appear, #input_positions
    let refused = "src/main.tsc:7: error (type): an impl's input holds no expression";
    let up = ", and [Array u8 (+ 1 N)] holds (+ 1 N)";
    let cases = [
        (
            "(impl [forall (N : usize)] [Tr [Array u8 (+ N 1)]] tr = {fn |b : [Array u8 (+ N 1)] -> u8| 1})",
            up,
        ),
        (
            "(impl [forall (N : usize)] [Tr [Up N]] tr = {fn |b : [Up N] -> u8| 1})",
            up,
        ),
        // with no given, both are inputs
        (
            "(trait [Sz T (N : usize)]) (impl [forall (N : usize)] [Sz [V N] (+ N 1)])",
            "",
        ),
    ];
    for (item, holds) in cases {
        assert_eq!(after_lengths(item), [format!("{refused}{holds}")], "{item}");
    }
    // a header of Lt has one error, whatever it holds (#lt_le_built_in)
    assert_eq!(
        after_lengths("(impl [forall (N : usize)] [Lt (+ N 2) 3])"),
        ["src/main.tsc:7: error (impl): Lt is built in; a program writes no impl of it"]
    );
    // an output may hold one, alone or inside a type
    for item in [
        "(impl [forall (N : usize)] [Leng [V N] (+ N 1)])",
        "(trait [Kin T Out] given T) (impl [forall (N : usize)] [Kin [V N] [Array u8 (+ N 1)]])",
    ] {
        assert_eq!(after_lengths(item), [""; 0], "{item}");
    }
}

#[test]
fn an_alias_puts_no_expression_in_a_bound() {
    // #alias_is_expansion, #bound_value_arguments: at the use that does, and
    // once
    let q = "(type [Q (N : usize)] = [[forall U with [Leng U N]] U -> u8])";
    let t = after_lengths(&format!(
        "{q}
(define f = {{fn [forall (M : usize)] |a : [V M] g : [Q (+ M 1)] -> u8| (g 1_u8)}})
(define h = {{fn [forall (M : usize)] |a : [V M] g : [Q M] -> u8| 1}})
(define k = {{fn |g : [Q (+ 2 3)] -> u8| (g 1_u8)}})"
    ));
    assert_eq!(
        t,
        [
            "src/main.tsc:8: error (type): a bound holds no expression, and [[forall U with [Leng U (+ 1 M)]] U -> u8] holds (+ 1 M)"
        ]
    );
    // a type argument that is a type, with the expression inside it
    let t = after_lengths(
        "(trait [Kin T Out] given T) (type [K X] = [[forall U with [Kin U X]] U -> u8])
(define f = {fn [forall (M : usize)] |a : [V M] g : [K [Up M]] -> u8| 1})",
    );
    assert_eq!(
        t,
        [
            "src/main.tsc:8: error (type): a bound holds no expression, and [[forall U with [Kin U [Array u8 (+ 1 M)]]] U -> u8] holds (+ 1 M)"
        ]
    );
    // in the alias itself: at the alias, not at a use
    let t = after_lengths(
        "(type [Q (N : usize)] = [[forall U with [Leng U (+ N 1)]] U -> u8])
(define f = {fn |g : [Q 4] -> u8| (g 1_u8)})
(define h = {fn [forall (M : usize)] |a : [V M] g : [Q (+ M 1)] -> u8| (g 1_u8)})",
    );
    assert_eq!(
        t,
        ["src/main.tsc:7: error (type): a bound holds no expression"]
    );
}

#[test]
fn what_folds_to_a_literal_or_a_name_is_no_expression() {
    // #where_expressions_appear, #normal_form
    let t = typed(&format!(
        "{LENGTHS}(impl [Tr [Up 3]] tr = {{fn |b : [Array u8 4] -> u8| 1}})
(define a : u8 = (tr (array [u8] 1 2 3 4)))
(define f = {{fn [forall (N : usize) with [Tr [Array u8 (+ N 0)]] [Le N (+ 2 3)]] |x : [Array u8 N] -> u8| (tr x)}})
(define b : u8 = (f (array [u8] 1 2 3 4)))
(struct [Bx (N : usize)] |xs : [Up N]|)
(define g = {{fn [forall (N : usize) with [Tr [Bx N]]] |x : [Bx N] -> u8| (tr x)}})"
    ));
    assert_errors(&t, &[]);
    // #goals_at_call: what fills in a bound may be an expression, since
    // nothing is written there
    let t = typed(&format!(
        "{LENGTHS}(struct [H (N : usize)] |g : [[forall U with [Leng U N]] U -> u8]|)
(define f = {{fn [forall T (M : usize) with [Leng T M]] |h : [H M] x : T -> u8| (h.g x)}})
(define k = {{fn [forall (M : usize)] |a : [V M] h : [H (+ M 1)] -> [H (+ M 1)]| h}})
(define p = {{fn [forall (M : usize)] |a : [V M] h : [H (+ M 1)] -> [H (+ M 1)]| (match h (H g = q) => h)}})
(define size = {{fn [forall T (N : usize) with [Leng T N]] |x : T -> usize| (value_of [N])}})
(impl [forall T (N : usize) with [Leng T N]] [Leng [W T] (+ N 1)])
(define s = {{fn [forall T (M : usize) with [Leng T M]] |x : T -> usize| (size (W inner = x))}})"
    ));
    assert_errors(&t, &[]);
}

#[test]
fn a_refused_bound_or_impl_gives_one_report() {
    // #bound_value_arguments, #impl_value_arguments: what follows from it is
    // not reported, in a body, at a use or at an impl's entry
    let bound = |n: u32| format!("src/main.tsc:{n}: error (type): a bound holds no expression");
    let input =
        |n: u32| format!("src/main.tsc:{n}: error (type): an impl's input holds no expression");
    let holds = ", and [Array u8 (+ 1 N)] holds (+ 1 N)";

    // a body that needs the bound
    assert_eq!(
        after_lengths(
            "(define f = {fn [forall T (N : usize) with [Leng T (+ N 1)]] |x : T y : [V N] -> [Array u8 (+ N 1)]| (zeros x)})
(define zeros = {fn [forall T (N : usize) with [Leng T N]] |x : T -> [Array u8 N]| (fill [N] 0_u8)})
(define small = {fn [forall (K : usize) with [Le K 64]] |k : [V K] -> Unit| ()})
(define g = {fn [forall (N : usize) (M : usize) with [Le (+ N M) 64]] |a : [V (+ N M)] b : [V M] c : [V N] -> Unit| (small a)})
(define h = {fn [forall (N : usize) with [Tr [Up N]]] |b : [Up N] v : [V N] -> u8| (tr b)})"
        ),
        [bound(7), bound(10), format!("{}{holds}", bound(11))]
    );
    // a use of it. N is only in the bound, and a later bound needs it
    assert_eq!(
        after_lengths(
            "(define g = {fn [forall T (N : usize) with [Leng T (+ N 1)]] |x : T -> Unit| ()})
(trait [At (N : usize) Out] given N)
(define k = {fn [forall T (N : usize) U with [Leng T (+ N 1)] [At N U]] |x : T -> Unit| ()})
(define h = {fn |-> Unit| (do (g 1_u8) (k 1_u8))})
(define q = g [u8])
(define r = {fn [forall (N : usize) with [Le (+ N 1) 3]] |v : [V N] -> Unit| ()})
(define s = {fn |-> Unit| (r (V [9] n = 1))})"
        ),
        [bound(7), bound(9), bound(12)]
    );
    // any error in a bound's output hides so; one in a type argument does not
    assert_eq!(
        after_lengths(
            "(trait [Kin T Out] given T)
(define l = {fn [forall T U with [Kin T Nope]] |x : T -> Unit| ()})
(define m = {fn [forall T U X with [Kin T U]] |x : T -> Unit| ()})
(impl [Kin u8 bool])
(define h = {fn |-> Unit| (do (l 1_u8) (m [u8] [Nope] 1))})"
        ),
        [
            "src/main.tsc:8: error (name): Nope is not bound",
            "src/main.tsc:11: error (name): Nope is not bound",
            "src/main.tsc:11: error (type): nothing settles X; write m [u8] [?] [X]",
        ]
    );
    // a use that only the refused impl fits, and one that it does not
    let up = "(impl [forall (N : usize)] [Tr [Up N]] tr = {fn |b : [Up N] -> u8| 1})";
    assert_eq!(
        after_lengths(&format!(
            "{up}
(define f = {{fn |b : [Array u8 4] -> u8| (tr b)}})
(define g = {{fn |-> u8| (tr true)}})"
        )),
        [
            format!("{}{holds}", input(7)),
            "src/main.tsc:9: error (impl): bool has no Tr impl".into()
        ]
    );
    // an impl refused for its bound
    assert_eq!(
        after_lengths(
            "(trait [Both T Out] given T both : [T -> Out])
(impl [forall T (N : usize) with [Leng T (+ N 1)]] [Both [W T] [V N]] both = {fn |w : [W T] -> [V N]| (V [N] n = 0)})
(define a = (both (W inner = 1_u8)))
(define b : [V 4] = (both (W inner = 1_u8)))"
        ),
        [bound(8)]
    );
    // an input that is a value
    assert_eq!(
        after_lengths(
            "(trait [Sz T (N : usize)] sz : [T -> [Array u8 N]])
(impl [forall (N : usize)] [Sz [V N] (+ N 1)] sz = {fn |v : [V N] -> [Array u8 (+ N 1)]| (fill [(+ N 1)] 0_u8)})
(define a : [Array u8 3] = (sz [[V 2]] [3] (V [2] n = 0)))"
        ),
        [input(8)]
    );
}

#[test]
fn a_refused_impl_gives_way_to_one_that_holds() {
    // #several_headers_match: whichever comes first
    let refused =
        "(impl [forall (N : usize)] [Open [Up N] bool] open = {fn |b : [Up N] -> bool| true})\n";
    let holds = "(impl [Open [Array u8 4] string] open = {fn |b : [Array u8 4] -> string| \"\"})\n";
    for (line, impls) in [(8, [refused, holds]), (9, [holds, refused])] {
        let t = typed(&format!(
            "{LENGTHS}(trait [Open T Out] given T open : [T -> Out])\n{}\
             (define a = (open (array [u8] 1 2 3 4)))",
            impls.concat()
        ));
        assert_eq!(
            t.reports,
            [format!(
                "src/main.tsc:{line}: error (type): an impl's input holds no expression, and [Array u8 (+ 1 N)] holds (+ 1 N)"
            )]
        );
        assert_eq!(t.ty("a"), "string");
    }
}

/// Checks `(define a = CALL)` with the two impls in either order. The only
/// report is `error`, on the impl `refused`, which follows them, and `a` has
/// the type `ty`.
fn assert_gives_way(
    items: &str,
    impls: [&str; 2],
    refused: &str,
    call: &str,
    error: &str,
    ty: &str,
) {
    for impls in [impls, [impls[1], impls[0]]] {
        let before = format!("{LENGTHS}{items}\n{}\n{}\n", impls[0], impls[1]);
        let line = before.lines().count() + 1;
        let t = typed(&format!("{before}{refused}\n(define a = {call})"));
        let want = format!("src/main.tsc:{line}: error (type): {error}");
        assert_eq!(t.reports, [want], "{before}{refused}");
        assert_eq!(t.ty("a"), ty, "{before}{refused}");
    }
}

/// An impl with an expression in its input, which has a report.
const NO_TR: &str = "(impl [forall (N : usize)] [Tr [Up N]] tr = {fn |b : [Up N] -> u8| 1})";
const NO_TR_ERROR: &str =
    "an impl's input holds no expression, and [Array u8 (+ 1 N)] holds (+ 1 N)";

#[test]
fn an_impl_that_needs_a_refused_one_gives_way_too() {
    // #several_headers_match: such an impl may only be the one that was
    // meant, however far down the refused one is, so it does not hide one
    // that holds, whichever comes first
    let open = "(trait [Open T Out] given T open : [T -> Out])";
    let array = "(impl [Open [Array u8 3] string] open = {fn |x : [Array u8 3] -> string| \"\"})";
    let on = |bounds: &str| {
        format!("(impl [forall T with {bounds}] [Open T bool] open = {{fn |x : T -> bool| true}})")
    };
    let call = "(open (array [u8] 1 2 3))";
    let gives_way = |items: &str, bounds: &str| {
        let items = format!("{open} {items}");
        assert_gives_way(
            &items,
            [&on(bounds), array],
            NO_TR,
            call,
            NO_TR_ERROR,
            "string",
        );
    };
    gives_way("", "[Tr T]");
    // a second bound that holds, before it or after it
    gives_way(
        "(trait [Any T]) (impl [forall T] [Any T])",
        "[Any T] [Tr T]",
    );
    gives_way(
        "(trait [Any T]) (impl [forall T] [Any T])",
        "[Tr T] [Any T]",
    );
    // two and three levels down
    gives_way("(trait [B T]) (impl [forall T with [Tr T]] [B T])", "[B T]");
    gives_way(
        "(trait [B T]) (impl [forall T with [C T]] [B T])
(trait [C T]) (impl [forall T with [Tr T]] [C T])",
        "[B T]",
    );
    // #goal_stack: B repeats through C, so only its other impl is left
    let repeats = "(impl [forall T with [C T]] [B T])";
    let needs = "(impl [forall T with [Tr T]] [B T])";
    for (first, second) in [(repeats, needs), (needs, repeats)] {
        gives_way(
            &format!(
                "(trait [B T]) {first} {second}
(trait [C T]) (impl [forall T with [B T]] [C T])"
            ),
            "[B T]",
        );
    }
    // a trait with a supertrait
    gives_way(
        "(trait [Sup T]) (trait [Sub T] with [Sup T])
(impl [forall T with [Tr T]] [Sup T]) (impl [forall T with [Tr T]] [Sub T])",
        "[Sub T]",
    );
    // one level down, another impl holds: that one is taken
    assert_gives_way(
        &format!("{open} (trait [B T Out] given T) {}", on("[B T u8]")),
        [
            "(impl [forall T with [Tr T]] [B T i32])",
            "(impl [B [Array u8 3] u8])",
        ],
        NO_TR,
        call,
        NO_TR_ERROR,
        "bool",
    );
    // refused for its bound
    assert_gives_way(
        open,
        [
            &on("[Tr T]"),
            "(impl [Open [V 3] string] open = {fn |x : [V 3] -> string| \"\"})",
        ],
        "(impl [forall (N : usize) with [Leng u8 (+ N 1)]] [Tr [V N]] tr = {fn |b : [V N] -> u8| 1})",
        "(open (V [3] n = 0))",
        "a bound holds no expression",
        "string",
    );
}

#[test]
fn a_supertrait_in_scope_proves_what_a_refused_impl_may_not() {
    // #supertraits_implied, #bounds_prove_in_body: [Sub T] stands for [Tr T]
    // too, so the first impl holds in g. Where g is used, [Sub T] needs the
    // refused impl
    let t = typed(&format!(
        "{LENGTHS}{NO_TR}
(trait [Sub T] with [Tr T])
(trait [Open T Out] given T open : [T -> Out])
(impl [forall T with [Tr T]] [Open T bool] open = {{fn |x : T -> bool| true}})
(impl [forall T with [Tr T]] [Sub [W T]])
(impl [forall T with [Tr T]] [Tr [W T]] tr = {{fn |x : [W T] -> u8| (tr x.inner)}})
(define g = {{fn [forall T with [Sub T]] |x : T -> bool| (open x)}})
(define a = (g (W inner = (array [u8] 1 2 3))))
(define s = {{fn [forall T with [Sub T]] |x : T -> string| (open x)}})"
    ));
    assert_eq!(
        t.reports,
        [
            format!("src/main.tsc:7: error (type): {NO_TR_ERROR}"),
            "src/main.tsc:15: error (type_mismatch): expected a string for the fn's output, found a bool".into(),
        ]
    );
}

#[test]
fn a_goal_that_only_a_refused_impl_may_prove_has_no_report() {
    // #several_headers_match: no other impl holds, so the outputs are not
    // known, and what follows from them is not reported
    let items = format!(
        "{NO_TR}
(trait [Open T Out] given T open : [T -> Out])
(trait [Any T] any : [T -> u8])
(impl [forall T with [Tr T]] [Open T bool] open = {{fn |x : T -> bool| true}})
(impl [forall T with [Tr T]] [Leng [W T] 7])
(trait [Both T Out] given T both : [T -> Out])
(impl [forall T U with [Open T U] [Any U]] [Both [W T] U] both = {{fn |x : [W T] -> U| (open x.inner)}})
(impl [forall T (N : usize) with [Leng T N] [Any [V N]]] [Leng [List T] N])
(define leng = {{fn [forall T (N : usize) with [Leng T N]] |x : T -> Unit| ()}})
(define a : string = (open (array [u8] 1 2 3)))
(define b = (both (W inner = (array [u8] 1 2 3))))
(define c = (leng (list (W inner = (array [u8] 1 2 3)))))"
    );
    let report = format!("src/main.tsc:7: error (type): {NO_TR_ERROR}");
    assert_eq!(after_lengths(&items), [report.clone()]);
    // another bound that fails is no matter of the refused impl
    let items = format!(
        "{NO_TR}
(trait [Any T] any : [T -> u8])
(trait [No T])
(impl [forall T with [Tr T] [No T]] [Any T] any = {{fn |x : T -> u8| 1}})
(define a = (any (array [u8] 1 2 3)))"
    );
    let no = "src/main.tsc:11: error (impl): [Array u8 3] has no No impl";
    assert_eq!(after_lengths(&items), [report, no.into()]);
}

#[test]
fn a_concrete_goal_is_computed_whatever_is_in_scope() {
    // #goals_at_call: [Sm T 5] puts [Lt 5 3] in scope
    let t = typed(
        "(trait [Sm T (N : usize)] given T with [Lt N 3])
(struct [V (N : usize)] |n : usize|)
(define need = {fn [forall (A : usize) with [Lt A 3]] |v : [V A] -> Unit| ()})
(define f = {fn [forall T with [Sm T 5]] |x : T v : [V 5] -> Unit| (need v)})",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:4: error (impl): [Lt 5 3] does not hold"]
    );
}

/// Types whose use gives a value argument that cannot be one expression
/// (`#nested_expressions_flatten`), and a function with an output to settle.
const NESTED: &str = "(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 bool] open = {fn |x : u8 -> bool| true})
(struct [Bx (N : usize)] |xs : [Array u8 (+ N 1)]|)
(define app = {fn [forall (N : usize) (M : usize)] |a : [Array u8 N] b : [Array u8 M] -> [Array u8 (+ N M)]| (append a b)})
(define opened = {fn [forall F U with [Open F U]] |f : F -> Unit| ()})
";

#[test]
fn a_nested_argument_is_reported_where_it_is_made() {
    // #nested_expressions_flatten: and the bounds that it cannot meet are not
    // reported too. Also if nothing calls f, where no copy is made
    let cases = [
        "|b : [Bx (max M 3)] -> Unit| (do (open b.xs) ())",
        "|b : [Bx (max M 3)] -> Unit| (do (let q = (open b.xs)) (+ q \"a\") ())",
        "|b : [Bx (max M 3)] -> Unit| (match b (Bx xs = q) => (do (open q) ()))",
        "|b : [Bx (max M 3)] -> Unit| (opened app [(max M 3)] [1])",
        "|b : [Bx (max M 3)] -> Unit| (do (zip b.xs (list 1) + [i32]) ())",
    ];
    let call = "(define main = {fn |-> Unit|
    (f [2] (Bx [3] xs = (array 1_u8 2_u8 3_u8 4_u8)))})";
    for body in cases {
        for main in ["", call] {
            let t = typed(&format!(
                "{NESTED}(define f = {{fn [forall (M : usize)] {body}}})\n{main}"
            ));
            let want = "src/main.tsc:6: error (type): (+ 1 (max 3 M)) cannot be one expression";
            assert_eq!(t.reports, [want], "{body} {main}");
        }
    }
}

#[test]
fn a_result_that_is_reported_is_not_reported_again() {
    // #nested_expressions_flatten: one error for a value, not one for each
    // use of it
    let t = typed(&format!(
        "{NESTED}(define f = {{fn [forall (N : usize) (M : usize)] |a : [Array u8 (max N 3)] b : [Array u8 M] -> bool| (do
    (let z = (append a b))
    (let y = (open z))
    (opened z)
    (+ y 1)
    z)}})"
    ));
    assert_eq!(
        t.reports,
        ["src/main.tsc:7: error (type): (+ M (max 3 N)) cannot be one expression"]
    );
}

#[test]
fn an_output_that_no_bound_reports_is_reported() {
    // #unsettled_type_parameter: P is open when [Shut P V] is read, and known
    // after it. What keeps V open is hidden by N, which is missing. By
    // #no_generic_function_bounds the first bound is an error itself, which is
    // not checked yet
    let q = "{fn [forall T X P (N : usize) V with [Quad T [P4 X X P [[forall A] A -> [Tag N]]]] [Shut P V] [Open T P]] |x : T -> Unit| ()}";
    let t = typed(&format!(
        "(struct [Tag (N : usize)] |t : u8|)
(struct [P4 A B C D] |a : A b : B c : C|)
(trait [Quad T Out] given T)
(trait [Open T Out] given T)
(trait [Shut T Out] given T)
(impl [Quad u8 [P4 i32 string bool u8]])
(impl [Open u8 bool])
(impl [Shut bool i64])
(define q = {q})
(define a = q [u8])
(define b = (q 5_u8))
(define c = {{fn |-> Unit| (do
    (let q = {q})
    (let d = q [u8])
    ())}})"
    ));
    let v = "error (type): nothing settles V; write q [u8] [i32] [bool] [N] [V]";
    assert_eq!(
        t.reports,
        [
            format!("src/main.tsc:10: {v}"),
            "src/main.tsc:11: error (type): nothing settles N; write q [u8] [i32] [bool] [N]"
                .to_string(),
            format!("src/main.tsc:11: {v}"),
            format!("src/main.tsc:14: {v}"),
        ]
    );
}

#[test]
fn a_value_that_a_bound_settles_does_not_hide_a_failing_bound() {
    // #bounds_proved_at_call: N is (max 3 (+ 1 M)) here, which is an error of
    // its own (#nested_expressions_flatten)
    let t = typed(
        "(struct [W T] |inner : T|)
(struct [V T] |inner : T|)
(trait [Leng T (N : usize)] given T)
(trait [Show T] show : [T -> string])
(trait [Open T Out] given T open : [T -> Out])
(impl [forall T (N : usize) with [Leng T N]] [Leng [W T] (+ N 1)])
(impl [forall T (N : usize) with [Leng T N]] [Leng [V T] (max N 3)])
(define shown = {fn [forall T (N : usize) with [Leng T N] [Show T]] |x : T -> Unit| ()})
(define opened = {fn [forall T (N : usize) U with [Leng T N] [Open T U]] |x : T -> Unit| ()})
(define a = {fn [forall T (M : usize) with [Leng T M]] |x : [V [W T]] -> Unit| (shown x)})
(define b = {fn [forall T (M : usize) with [Leng T M]] |x : [V [W T]] -> Unit| (opened x)})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:10: error (type): the impl [Leng [V T] (max 3 N)] gives (max 3 (+ 1 M)), which cannot be one expression",
            "src/main.tsc:10: error (impl): no [Show [V [W T]]] bound",
            "src/main.tsc:11: error (type): the impl [Leng [V T] (max 3 N)] gives (max 3 (+ 1 M)), which cannot be one expression",
            "src/main.tsc:11: error (impl): no [Open [V [W T]] _] bound",
        ]
    );
}

/// Numbers that impls give: a W adds 1, a V is at least 3, and a Z takes 1 off.
const LENG: &str = "(struct [W T] |inner : T|)
(struct [V T] |inner : T|)
(struct [Z T] |inner : T|)
(trait [Leng T (N : usize)] given T)
(impl [Leng u8 5])
(impl [forall T (N : usize) with [Leng T N]] [Leng [W T] (+ N 1)])
(impl [forall T (N : usize) with [Leng T N]] [Leng [V T] (max N 3)])
(impl [forall T (N : usize) with [Leng T N] [Lt 0 N]] [Leng [Z T] (- N 1)])
(define size = {fn [forall T (N : usize) with [Leng T N]] |x : T -> usize| (value_of [N])})
(define zeros = {fn [forall T (N : usize) with [Leng T N]] |x : T -> [Array u8 N]| (fill [N] 0_u8)})
";

#[test]
fn an_impls_output_that_nests_is_reported_where_it_is_read() {
    // #nested_expressions_flatten, #impl_value_arguments: at a call, also if
    // no part of its type holds the output, and where a function is used as a
    // value. One that only another impl's bound reads counts too: in the
    // second case, the Z would take the 1 off again
    let max = "the impl [Leng [V T] (max 3 N)] gives (max 3 (+ 1 M))";
    let cases = [
        ("(size (V inner = (W inner = x)))", max),
        (
            "(size (Z inner = (W inner = (V inner = x))))",
            "the impl [Leng [W T] (+ 1 N)] gives (+ 1 (max 3 M))",
        ),
        ("(let q = size [[V [W T]]])", max),
        (
            "(let k = {fn [forall U (N : usize) with [Leng U N]] |u : U -> usize| 0}) (let q = k [[V [W T]]])",
            max,
        ),
        (
            "(let q : [Array u8 5] = (zeros (V inner = (W inner = x))))",
            max,
        ),
    ];
    for (items, gives) in cases {
        let t = typed(&format!(
            "{LENG}(define f = {{fn [forall T (M : usize) with [Leng T M]] |x : T -> Unit| (do {items} ())}})"
        ));
        let want =
            format!("src/main.tsc:11: error (type): {gives}, which cannot be one expression");
        assert_eq!(t.reports, [want], "{items}");
    }
    // an output that is a type, given or not
    for items in ["(kin_of b)", "(kin_of [[Bx (max M 3)]] [u8] b)"] {
        let t = typed(&format!(
            "(struct [Bx (N : usize)] |xs : [Array u8 (+ N 1)]|)
(trait [Kin T Out] given T)
(impl [forall (N : usize)] [Kin [Bx N] [Array u8 (+ N 1)]])
(define kin_of = {{fn [forall T U with [Kin T U]] |x : T -> Unit| ()}})
(define f = {{fn [forall (M : usize)] |b : [Bx (max M 3)] -> Unit| {items}}})"
        ));
        let want = "src/main.tsc:5: error (type): the impl [Kin [Bx N] [Array u8 (+ 1 N)]] gives [Array u8 (+ 1 (max 3 M))], and (+ 1 (max 3 M)) cannot be one expression";
        assert_eq!(t.reports, [want], "{items}");
    }
    // each of these is one expression
    let t = typed(&format!(
        "{LENG}(define s = size [[V [W u8]]])
(define f = {{fn [forall T (M : usize) with [Leng T M]] |x : T -> Unit| (do
    (let a : [Array u8 (+ M 2)] = (zeros (W inner = (W inner = x))))
    (let b : [Array u8 (max M 3)] = (zeros (V inner = (V inner = x))))
    ())}})"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
}

#[test]
fn an_impls_output_that_does_not_fit_is_reported_where_it_is_read() {
    // #value_argument_fits_kind, #impl_value_arguments: at a call, where a
    // function is used as a value, or where another impl's bound reads it. An
    // output that nothing reads is no error
    let impls = "(impl [Leng u8 4294967295])
(impl [forall T (N : usize) with [Leng T N]] [Leng [W T] (+ N 1)])
(impl [forall T with [Leng [W T] 3]] [Leng [Option T] 1])
(impl [forall (N : usize)] [Kin [V N] [Array u8 (+ N 1)]])
(define size = {fn [forall T (N : usize) with [Leng T N]] |x : T -> usize| (value_of [N])})
(define kin = {fn [forall T U with [Kin T U]] |x : T -> Unit| ()})
(define w : [W u8] = (W inner = 1_u8))
";
    let head = "(struct [W T] |inner : T|)
(struct [V (N : usize)] |n : usize|)
(trait [Leng T (N : usize)] given T)
(trait [Kin T Out] given T)
";
    let leng = "the impl [Leng [W T] (+ 1 N)] gives (+ 1 4294967295), which overflows";
    let kin = "the impl [Kin [V N] [Array u8 (+ 1 N)]] gives [Array u8 (+ 1 4294967295)], and (+ 1 4294967295) overflows";
    let cases = [
        ("(size w)", leng),
        ("size [[W u8]]", leng),
        ("(size (Option.None [u8]))", leng),
        ("(kin (V [4294967295] n = 1))", kin),
        ("kin [[V 4294967295]]", kin),
    ];
    for (value, says) in cases {
        let t = typed(&format!("{head}{impls}(define a = {value})"));
        let want = format!("src/main.tsc:12: error (type): {says}");
        assert_eq!(t.reports, [want], "{value}");
    }
    let t = typed(&format!(
        "{head}{impls}(define a = (kin (V [4294967294] n = 1)))"
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
}

#[test]
fn an_impls_entry_whose_type_does_not_fit_is_reported_there() {
    // #value_argument_fits_kind, #impl_method_types: as for one that nests.
    // The call has its own report
    let over = "error (type): (+ 1 4294967295) overflows";
    let t = typed(
        "(trait [Grow T (N : usize)] given T grow : [T -> [Array u8 (+ N 1)]])
(impl [Grow u8 4294967295] grow = {fn |x : u8 -> [Array u8 3]| (panic \"\")})
(define a = (grow 1_u8))",
    );
    assert_eq!(
        t.reports,
        [
            format!("src/main.tsc:2: {over}"),
            format!("src/main.tsc:3: {over}")
        ]
    );
}

#[test]
fn an_output_that_fails_gives_one_report() {
    // #nested_expressions_flatten, #bounds_proved_at_call: a value parameter
    // that no lookup settles is not compared with anything
    let t = typed(&format!(
        "{LENG}(define same = {{fn [forall T (N : usize) with [Leng T N]] |x : T a : [Array u8 (+ N 1)] -> [Array u8 (+ N 1)]| a}})
(define f = {{fn [forall T] |x : T -> [Array u8 5]| (zeros x)}})
(define g = {{fn [forall T] |x : T -> [Array u8 5]| (same x (array 1_u8))}})"
    ));
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:12: error (impl): no [Leng T _] bound",
            "src/main.tsc:13: error (impl): no [Leng T _] bound",
        ]
    );
}

#[test]
fn a_subtraction_in_an_impl_or_a_trait() {
    // #subtraction_needs_bound: the facts are the impl's bounds, or the
    // trait's supertraits (#supertraits_implied, #method_is_generic)
    let may = |line: u32, shown: &str, bound: &str| {
        vec![format!(
            "src/main.tsc:{line}: error (type): {shown} may underflow; add {bound}"
        )]
    };
    let head = "(struct [W T] |inner : T|)
(trait [Leng T (N : usize)] given T)
(trait [Cut A B C] given A B cut : [A B -> C])
(trait [Show T] show : [T -> string])
(type [Up (K : usize) (J : usize)] = [Array u8 (+ K J)])
(type [Q (A : usize)] = [Up (- A 1) 1])
";
    let cut = "(impl [forall (N : usize) (M : usize)BOUND] [Cut [Array u8 N] [Array u8 M] [Array u8 (- N M)]]
    cut = {fn |a : [Array u8 N] b : [Array u8 M] -> [Array u8 (- N M)]| (panic \"\")})";
    let cases = [
        // an output, with what the entry writes, or alone
        (
            cut,
            [may(7, "(- N M)", "[Le M N]"), may(8, "(- N M)", "[Le M N]")].concat(),
            "[Le M N]",
        ),
        (
            "(impl [forall T (N : usize) with [Leng T N]MORE] [Leng [W T] (- N 1)])",
            may(7, "(- N 1)", "[Lt 0 N]"),
            "[Lt 0 N]",
        ),
        // an input, where an alias hides it
        (
            "(impl [forall (N : usize)BOUND] [Show [Q N]] show = {fn |x : [Array u8 N] -> string| \"\"})",
            may(7, "(- N 1)", "[Lt 0 N]"),
            "[Lt 0 N]",
        ),
        // a required method and an auto-implemented one, whose signature is read
        // once
        (
            "(trait [Items T (N : usize)] given TBOUND others : [T -> [Array u8 (- N 1)]])",
            may(7, "(- N 1)", "[Lt 0 N]"),
            "[Lt 0 N]",
        ),
        (
            "(trait [Items T (N : usize)] given TBOUND others = {fn |x : T -> [Array u8 (- N 1)]| (panic \"\")})",
            may(7, "(- N 1)", "[Lt 0 N]"),
            "[Lt 0 N]",
        ),
        (
            "(trait [Items T (N : usize)] given TBOUND n = {fn |x : T -> usize| (value_of [(- N 1)])})",
            may(7, "(- N 1)", "[Lt 0 N]"),
            "[Lt 0 N]",
        ),
    ];
    for (item, want, bound) in cases {
        let with = |bound: &str| {
            let list = match bound {
                "" => String::new(),
                _ => format!(" with {bound}"),
            };
            let item = item.replace("BOUND", &list).replace("MORE", bound);
            typed(&format!("{head}{item}")).reports
        };
        assert_eq!(with(""), want, "{item}");
        assert_eq!(with(bound), [] as [&str; 0], "{item}");
    }
    // an input that shows it has one report
    let t = typed(&format!(
        "{head}(impl [forall (N : usize)] [Leng [Array u8 (- N 1)] 3])"
    ));
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:7: error (type): an impl's input holds no expression, and [Array u8 (- N 1)] holds (- N 1)"
        ]
    );
}

#[test]
fn traits_that_name_each_other_know_their_supertraits() {
    // #supertraits_implied: the method of B counts on the supertrait of A,
    // which names B
    let a = "(trait [A T (N : usize)] given T with [Lt 0 N]
    a : [[forall U with [B U N]] T U -> u8])";
    let b = "(trait [B T (N : usize)] given T
    b : [[forall U with [A U N]] T U -> [Array u8 (- N 1)]])";
    for text in [format!("{a}\n{b}"), format!("{b}\n{a}")] {
        assert_eq!(typed(&text).reports, [] as [&str; 0]);
    }
}

/// Checks items, one on each line, in every order: each order is a module of its
/// own in one project. `check` gets the order, and its reports as text, each
/// after the index of the item it is in, sorted.
fn in_every_order(items: &[&str], check: impl Fn(&[usize], Vec<String>)) {
    fn orders(left: &[usize]) -> Vec<Vec<usize>> {
        if left.is_empty() {
            return vec![Vec::new()];
        }
        let mut out = Vec::new();
        for i in left {
            let rest: Vec<usize> = left.iter().copied().filter(|j| j != i).collect();
            out.extend(orders(&rest).into_iter().map(|o| [vec![*i], o].concat()));
        }
        out
    }
    let orders = orders(&Vec::from_iter(0..items.len()));
    let mut files = vec![("main".to_string(), common::MAIN.to_string())];
    for (k, order) in orders.iter().enumerate() {
        let lines: Vec<&str> = order.iter().map(|&i| items[i]).collect();
        files.push((format!("m{k}"), lines.join("\n")));
    }
    let files = Vec::from_iter(files.iter().map(|(name, text)| (&name[..], &text[..])));
    let project = common::project(&files);
    let mut got = vec![Vec::new(); orders.len()];
    for d in &check::check(&project).diagnostics {
        let report = d.render(&project.sources);
        let (place, message) = report.split_once(": ").unwrap();
        let place = place.strip_prefix("src/m").unwrap();
        let (module, line) = place.split_once(".tsc:").unwrap();
        let k: usize = module.parse().unwrap();
        let line: usize = line.parse().unwrap();
        got[k].push(format!("{} {message}", orders[k][line - 1]));
    }
    for (order, mut got) in orders.iter().zip(got) {
        got.sort();
        check(order, got);
    }
}

fn assert_in_every_order(items: &[&str], want: &[&str]) {
    in_every_order(items, |order, got| {
        assert_eq!(got, want, "{order:?} of {items:?}")
    });
}

#[test]
fn an_alias_does_not_reach_itself_through_a_trait() {
    // #recursive_alias: a bound in the expansion names a trait, whose methods
    // and supertraits are no part of it
    let ty = "(type [Ty T] = [[forall V with [Aa V]] V T -> u8])";
    let cases: &[&[&str]] = &[
        &[
            "(type [Ty T (N : usize)] = [[forall V with [Aa V N]] V T -> [Array u8 N]])",
            "(trait [Aa T (N : usize)] given T aa : [T [Ty T N] -> u8])",
        ],
        // an auto-implemented method
        &[ty, "(trait [Aa T] aa = {fn |x : T f : [Ty T] -> u8| 1})"],
        // a method of a supertrait, and of the trait of a method's bound
        &[
            ty,
            "(trait [Aa T] with [Bb T])",
            "(trait [Bb T] bb : [T [Ty T] -> u8])",
        ],
        &[
            ty,
            "(trait [Aa T] aa : [[forall U with [Cc U]] T U -> u8])",
            "(trait [Cc T] cc : [T [Ty T] -> u8])",
        ],
        // two traits, of which the alias names one
        &[
            ty,
            "(trait [Aa T] aa : [T [Ty T] -> u8])",
            "(trait [Cc T] cc : [T [Ty T] -> u8])",
        ],
        // through another alias, and another trait
        &[
            ty,
            "(type [Tz T] = [List [Ty T]])",
            "(trait [Aa T] aa : [T [Tz T] -> u8])",
        ],
        &[
            ty,
            "(type [Tz T] = [[forall V with [Bb V]] V T -> u8])",
            "(trait [Aa T] aa : [T [Tz T] -> u8])",
            "(trait [Bb T] bb : [T [Ty T] -> u8])",
        ],
        // first met in a struct or an enum
        &[
            "(type [Ty T] = [[forall V with [Aa V]] V [S T] -> u8])",
            "(struct [S T] |a : T b : [Ty T]|)",
            "(trait [Aa T] aa : [T [Ty T] -> u8])",
        ],
        &[
            "(type [Ty T] = [[forall V with [Aa V]] V [S T] -> u8])",
            "(enum [S T] No Yes |b : [Ty T]|)",
            "(trait [Aa T] aa : [T [Ty T] -> u8])",
        ],
        // what the trait implies proves the - of the alias, far up too
        &[
            "(type [Ty U (N : usize)] = [[forall V with [Aa V N]] V U -> [Array u8 (- N 1)]])",
            "(trait [Aa T (N : usize)] given T with [Bb T N] aa : [[Ty T N] -> [Array u8 N]])",
            "(trait [Bb T (N : usize)] given T with [Lt 0 N] bb : [[Ty T N] -> [Array u8 (- N 1)]])",
            "(define f = {fn [forall (N : usize)] |x : [Ty u8 N] -> Unit| ()})",
        ],
        &[
            "(type [Ty U] = [[forall V (N : usize) with [Aa V N]] V U -> [Array u8 (- N 1)]])",
            "(trait [Aa T (N : usize)] given T with [Lt 0 N] aa : [T [Ty T] -> u8])",
        ],
        // an impl may be read before its trait
        &[
            "(type [Ty U (N : usize)] = [[forall V with [Aa V N]] V U -> [Array u8 (- N 1)]])",
            "(trait [Aa T (N : usize)] given T with [Lt 0 N] aa : [T -> [Ty T N]])",
            "(impl [Aa u8 3] aa = {fn |x : u8 -> [Ty u8 3]| (panic \"\")})",
        ],
        // an alias in a supertrait
        &[
            "(type [Id T] = T)",
            "(trait [Aa T (N : usize)] given T with [Bb [Id T] N] aa : [T -> [Array u8 (- N 1)]])",
            "(trait [Bb T (N : usize)] given T with [Lt 0 N] bb : [T -> [Array u8 (- N 1)]])",
        ],
    ];
    for items in cases {
        assert_in_every_order(items, &[]);
    }
}

#[test]
fn an_alias_that_reaches_itself_has_one_report() {
    // #recursive_alias: an argument of a bound is part of the expansion
    let itself = |i: usize, name: &str| {
        vec![format!(
            "{i} error (cycle): the alias reaches itself: {name} -> {name}"
        )]
    };
    let through = "(type [Ty T] = [[forall V with [Aa V [Ty T]]] V T -> u8])";
    for (items, i, name) in [
        (vec!["(type Ring = [List Ring])"], 0, "Ring"),
        (vec!["(type A = [List B])", "(type B = [List B])"], 1, "B"),
        (vec![through, "(trait [Aa T U] aa : [T U -> u8])"], 0, "Ty"),
        // also where a method leads back to it too
        (
            vec![through, "(trait [Aa T U] aa : [T [Ty U] -> u8])"],
            0,
            "Ty",
        ),
        (
            vec![
                "(type [Ty T] = [[forall V with [Aa V]] V [Ty T] -> u8])",
                "(trait [Aa T] with [Bb [Ty T]] aa : [T [Ty T] -> u8])",
                "(trait [Bb T])",
            ],
            0,
            "Ty",
        ),
    ] {
        in_every_order(&items, |order, got| {
            assert_eq!(got, itself(i, name), "{order:?} of {items:?}")
        });
    }
    // the first that is reached comes first: a supertrait is read before any
    // other signature
    for (trait_, first) in [
        ("(trait [Aa T] aa : [T Ping -> u8])", None),
        ("(trait [Aa T] with [Bb Ping])", Some(0)),
    ] {
        let items = [
            "(type Ping = [Option Pong])",
            "(type Pong = [Box Ping])",
            trait_,
            "(trait [Bb T])",
            "(struct S |a : Pong|)",
        ];
        in_every_order(&items, |order, got| {
            // the trait names Ping, and the struct Pong
            let met = order.iter().find(|i| **i != 3).unwrap();
            let start = first.unwrap_or([0, 1, 0, 0, 1][*met]);
            let (a, b) = [("Ping", "Pong"), ("Pong", "Ping")][start];
            let want =
                format!("{start} error (cycle): the alias reaches itself: {a} -> {b} -> {a}");
            assert_eq!(got, [want], "{order:?} of {items:?}");
        });
    }
}

#[test]
fn what_is_wrong_in_a_trait_is_reported_once() {
    // its supertraits are read twice, but only the second time with reports
    let cases: &[(&[&str], &[&str])] = &[
        // a supertrait and a method, with an alias that names the trait
        (
            &[
                "(type [Ty T] = [[forall V with [Aa V]] V T -> u8])",
                "(trait [Aa T] with [Nope T] aa : [T [Ty T] Nada -> u8])",
            ],
            &[
                "1 error (name): Nada is not bound",
                "1 error (name): Nope is not bound",
            ],
        ),
        // the headers of a trait, an alias and a struct that supertraits name,
        // which may be the first to do so
        (
            &[
                "(trait [Aa T T])",
                "(trait [Bb T] with [Aa T T] [Cc [Tw T T]] [Cc [St T T]])",
                "(trait [Cc T])",
                "(type [Tw T T] = [List T])",
                "(struct [St T T] |x : T|)",
            ],
            &[
                "0 error (type): T is already a type parameter here",
                "1 error (type): a supertrait bound names the trait's parameters bare, and [List T] is not one",
                "1 error (type): a supertrait bound names the trait's parameters bare, and [St T T] is not one",
                "3 error (type): T is already a type parameter here",
                "3 error (type): T is not used in the expansion of Tw",
                "4 error (type): T is already a type parameter here",
            ],
        ),
        // the names after given, and values in a supertrait
        (
            &[
                "(trait [Aa T (N : usize)] given T T with [Bb T] [Bb N T] [Bb T (+ N 1)] [Bb T 5_u8] [u8 T])",
                "(trait [Bb T (N : usize)] given N)",
            ],
            &[
                "0 error (type): Bb takes two type arguments",
                "0 error (type): N expects a usize value, found the type T",
                "0 error (type): T expects a type, found a value parameter",
                "0 error (type): T is named twice after given",
                "0 error (type): a bound holds no expression",
                "0 error (type): a value argument's literal takes no suffix",
                "0 error (type): u8 is not a trait",
                "1 error (type): the inputs come first in the header, and the outputs after them",
            ],
        ),
        // types in a supertrait
        (
            &[
                "(trait [Aa T] with [Bb [List]] [Bb [Less 1]] [Bb Show])",
                "(trait [Bb T])",
                "(trait [Show T])",
                "(type [Less (N : usize)] = [Array u8 (- N 2)])",
            ],
            &[
                "0 error (type): (- 1 2) underflows",
                "0 error (type): List takes one type argument",
                "0 error (type): Show is a trait, not a type",
            ],
        ),
        // a - that nothing proves: in a use, and in the alias itself, whose
        // trait leads back to it
        (
            &[
                "(type [Ty U (N : usize)] = [[forall V with [Aa V N]] V U -> [Array u8 (- N 1)]])",
                "(trait [Aa T (N : usize)] given T aa : [T -> [Array u8 N]])",
                "(define f = {fn [forall (N : usize)] |x : [Ty u8 N] -> Unit| ()})",
            ],
            &["2 error (type): (- N 1) may underflow; add [Lt 0 N]"],
        ),
        (
            &[
                "(type [Ty U] = [[forall V (N : usize) with [Aa V N]] V U -> [Array u8 (- N 1)]])",
                "(trait [Aa T (N : usize)] given T aa : [T [Ty T] -> u8])",
            ],
            &["0 error (type): (- N 1) may underflow; add [Lt 0 N]"],
        ),
        // the same where a supertrait leads back to it: the first look at that
        // must not make the second one quiet
        (
            &[
                "(type [Ty U] = [[forall V (N : usize) with [Aa V N]] V U -> [Array u8 (- N 1)]])",
                "(trait [Aa T (N : usize)] given T with [Bb [Ty T]])",
                "(trait [Bb T])",
            ],
            &["0 error (type): (- N 1) may underflow; add [Lt 0 N]"],
        ),
        (
            &[
                "(type [Up (K : usize) (J : usize)] = [Array u8 (+ K J)])",
                "(type [Ty (N : usize)] = [[forall V with [Aa V N]] V -> [Up (- N 1) 1]])",
                "(trait [Aa T (N : usize)] given T with [Cc T N])",
                "(trait [Cc T (N : usize)] given T with [Aa [Ty N] N])",
            ],
            &[
                "3 error (type): a supertrait bound names the trait's parameters bare, and [[forall V with [Aa V N]] V -> [Array u8 N]] is not one",
            ],
        ),
    ];
    for (items, want) in cases {
        assert_in_every_order(items, want);
    }
    // Qq may have been meant to prove the - of Ty, so only what is wrong in it
    // is reported, also where Pp reads Ty first
    for (wrong, report) in [
        ("[Bb [List Nope]]", "error (name): Nope is not bound"),
        ("[Bb List]", "error (type): List takes one type argument"),
        ("[Bb Bb]", "error (type): Bb is a trait, not a type"),
        (
            "[Bb [Array u8 (+ N 1)]]",
            "error (type): a bound holds no expression, and [Array u8 (+ 1 N)] holds (+ 1 N)",
        ),
    ] {
        let qq = format!("(trait [Qq T (N : usize)] given T with {wrong})");
        assert_in_every_order(
            &[
                "(type [Ty (N : usize)] = [[forall V with [Qq V N]] V -> [Array u8 (- N 1)]])",
                "(trait [Pp T] with [Bb [Ty 3]])",
                &qq,
                "(trait [Bb T])",
                "(define f = {fn [forall (N : usize)] |x : [Ty N] -> Unit| ()})",
            ],
            &[
                "1 error (type): a supertrait bound names the trait's parameters bare, and [[forall V with [Qq V 3]] V -> [Array u8 2]] is not one",
                &format!("2 {report}"),
            ],
        );
    }
}

#[test]
fn an_alias_in_a_supertrait_that_is_not_bare_knows_every_fact() {
    // #supertrait_bare_parameters, #supertraits_implied,
    // #subtraction_needs_bound: Pp reads Ty, which needs what Qq implies,
    // whichever comes first. So no - has a report beside that of Pp
    let not_bare = |i: usize, ty: &str| {
        format!(
            "{i} error (type): a supertrait bound names the trait's parameters bare, and {ty} is not one"
        )
    };
    let qq = "(trait [Qq T (N : usize)] given T with [Lt 0 N])";
    let bb = "(trait [Bb T])";
    let f = "(define f = {fn [forall (N : usize)] |x : [Ty N] -> Unit| ()})";
    assert_in_every_order(
        &[
            "(type [Ty (N : usize)] = [[forall V with [Qq V N]] V -> [Array u8 (- N 1)]])",
            "(trait [Pp T] with [Bb [Ty 3]])",
            qq,
            bb,
            f,
        ],
        &[&not_bare(1, "[[forall V with [Qq V 3]] V -> [Array u8 2]]")],
    );
    let ty = "(type [Ty (N : usize)] = [[forall V with [Qq V N]] V -> [Up (- N 1) 1]])";
    let pp = "(trait [Pp T (N : usize)] given T with [Bb [Ty N]])";
    let up = "(type [Up (K : usize) (J : usize)] = [Array u8 (+ K J)])";
    assert_in_every_order(
        &[up, ty, pp, qq, f, bb],
        &[&not_bare(2, "[[forall V with [Qq V N]] V -> [Array u8 N]]")],
    );
    // the trait whose supertrait it is, where a method then uses Ty
    let qq = "(trait [Qq T (N : usize)] given T with [Bb [Ty 3]] [Lt 0 N] q : [T [Ty N] -> u8])";
    assert_in_every_order(
        &[up, ty, qq, bb],
        &[&not_bare(2, "[[forall V with [Qq V 3]] V -> [Array u8 3]]")],
    );
}

#[test]
fn a_supertrait_names_the_traits_parameters_bare() {
    // #supertrait_bare_parameters, #structure_checks_expand,
    // #lt_le_supertraits: one report for each argument that is not bare
    let not_bare = |i: usize, shown: &str| {
        format!(
            "{i} error (type): a supertrait bound names the trait's parameters bare, and {shown} is not one"
        )
    };
    let bb = "(trait [Bb T])";
    let leng = "(trait [Leng T (N : usize)] given T)";
    let flag = "(trait [Flag T (B : bool)] given T)";
    let mix = "(trait [Mix2 L R Out] given L R)";
    let refused: &[(&[&str], &[&str])] = &[
        (&["(trait [Aa T] with [Bb [List T]])", bb], &["[List T]"]),
        (&["(trait [Aa T] with [Bb u8])", bb], &["u8"]),
        (&["(trait [Aa T] with [Bb [T -> u8]])", bb], &["[T -> u8]"]),
        (
            &[
                "(trait [Aa T] with [Bb [[forall U with [Aa U]] U T -> u8]])",
                bb,
            ],
            &["[[forall U with [Aa U]] U T -> u8]"],
        ),
        (
            &[
                "(trait [Aa T] with [Bb [Many T]])",
                bb,
                "(type [Many T] = [List T])",
            ],
            &["[List T]"],
        ),
        (&["(trait [Aa T] with [Leng T 3])", leng], &["3"]),
        (&["(trait [Aa T] with [Flag T true])", flag], &["true"]),
        // a - that no bound proves has no report of its own
        (
            &[
                "(trait [Aa T (N : usize)] given T with [Bb [Less N]])",
                bb,
                "(type [Less (N : usize)] = [Up (- N 1) 1])",
                "(type [Up (K : usize) (J : usize)] = [Array u8 (+ K J)])",
            ],
            &["[Array u8 N]"],
        ),
        (
            &["(trait [Aa T] with [Mix2 [List T] T u8])", mix],
            &["[List T]", "u8"],
        ),
        (
            &["(trait [Aa T] with [Bb [List T]] [Leng T 4])", bb, leng],
            &["4", "[List T]"],
        ),
    ];
    for (items, shown) in refused {
        let want: Vec<String> = shown.iter().map(|s| not_bare(0, s)).collect();
        assert_in_every_order(items, &Vec::from_iter(want.iter().map(|w| &w[..])));
    }
    let fine: &[&[&str]] = &[
        &["(trait [Aa T] with [Bb [Id T]])", bb, "(type [Id T] = T)"],
        &[
            "(trait [Aa T (N : usize)] given T with [Leng T (+ N 0)])",
            leng,
        ],
        &["(trait [Aa T (N : usize)] given T with [Lt 0 N] [Le N 9] [Le (- N N) N])"],
        &["(trait [Aa A B Out] with [Mix2 B A Out])", mix],
        // a parameter may come twice
        &["(trait [Aa T] with [Mix2 T T T])", mix],
    ];
    for items in fine {
        assert_in_every_order(items, &[]);
    }
    // what has a report already has no second one
    for (item, report) in [
        ("(trait [Aa T] with [Bb U])", "name): U is not bound"),
        ("(trait [Aa T] with [Bb [List U]])", "name): U is not bound"),
        (
            "(trait [Aa T (N : usize)] given T with [Leng T (+ N 1)])",
            "type): a bound holds no expression",
        ),
        (
            "(trait [Aa T (N : usize)] given T with [Bb [Array T (+ N 1)]])",
            "type): a bound holds no expression, and [Array T (+ 1 N)] holds (+ 1 N)",
        ),
    ] {
        assert_in_every_order(&[item, bb, leng], &[&format!("0 error ({report}")]);
    }
}

/// The report on a supertrait of item `i` that names no parameter.
fn names_none(i: usize, bound: &str) -> String {
    format!("{i} error (impl): the bound {bound} names no type parameter")
}

#[test]
fn a_supertrait_names_a_parameter() {
    // #supertrait_bare_parameters, #bound_names
    for (bounds, shown) in [
        ("[Lt 0 3]", &["[Lt 0 3]"][..]),
        ("[Le 3 3]", &["[Le 3 3]"]),
        ("[Lt 3 0]", &["[Lt 3 0]"]),
        // each is a mistake of its own
        ("[Le 1 2] [Lt 0 3]", &["[Le 1 2]", "[Lt 0 3]"]),
        ("[Lt 0 3] [Lt 0 3]", &["[Lt 0 3]", "[Lt 0 3]"]),
        // the normal form counts
        ("[Lt (+ 0 1) (- 4 1)]", &["[Lt 1 3]"]),
        ("[Lt 0 (- N N)]", &["[Lt 0 0]"]),
        ("[Le (- N N) 3]", &["[Le 0 3]"]),
        ("[Lt 0 N] [Lt 0 3] [Le N 9]", &["[Lt 0 3]"]),
    ] {
        let item = format!("(trait [Aa T (N : usize)] given T with {bounds})");
        let want: Vec<String> = shown.iter().map(|b| names_none(0, b)).collect();
        assert_in_every_order(&[&item], &Vec::from_iter(want.iter().map(|w| &w[..])));
    }
    // what has a report already has no second one
    for (bound, report) in [
        ("[Lt 0 (- 1 2)]", "type): (- 1 2) underflows"),
        ("[Lt 0 M]", "name): M is not bound"),
        ("[Nope 0 3]", "name): Nope is not bound"),
        ("[Lt 0 (+ N 1)]", "type): a bound holds no expression"),
        ("[Lt 3]", "type): Lt takes two type arguments"),
        (
            "[Lt 3 T]",
            "type): B expects a usize value, found the type T",
        ),
    ] {
        let item = format!("(trait [Aa T (N : usize)] given T with {bound})");
        assert_in_every_order(&[&item], &[&format!("0 error ({report}")]);
        // and another supertrait that names none keeps its own
        let both = item.replace(" with ", " with [Lt 0 3] ");
        let mut want = [names_none(0, "[Lt 0 3]"), format!("0 error ({report}")];
        want.sort();
        assert_in_every_order(&[&both], &[&want[0], &want[1]]);
    }
    let bb = "(trait [Bb T])";
    assert_in_every_order(
        &["(trait [Aa T] with [Bb u8] [Lt 0 3])", bb],
        &[
            &names_none(0, "[Lt 0 3]"),
            "0 error (type): a supertrait bound names the trait's parameters bare, and u8 is not one",
        ],
    );
    assert_in_every_order(
        &["(trait Aa with [Lt 0 3])"],
        &[
            &names_none(0, "[Lt 0 3]"),
            "0 error (syntax): a trait's header is written [Name T...]",
        ],
    );
    assert_cycles(
        &[
            "(trait [Aa T] with [Bb T] [Lt 0 3])",
            "(trait [Bb T] with [Aa T])",
        ],
        &[&[(0, "Aa -> Bb -> Aa"), (1, "Bb -> Aa -> Bb")]],
        &[&names_none(0, "[Lt 0 3]")],
    );
}

#[test]
fn what_follows_from_a_supertrait_that_names_no_parameter_is_not_reported() {
    // #supertrait_bare_parameters, #supertraits_required,
    // #bounds_prove_in_body, #subtraction_needs_bound, #forall_bounds: it may
    // be about any parameter of the trait
    let bb = "(trait [Bb T] bb : [T -> u8])";
    for bound in ["[Lt 0 3]", "[Lt 3 0]"] {
        let none = names_none(0, bound);
        let aa = format!("(trait [Aa T (N : usize)] given T with {bound})");
        // impls, also of a trait further down
        assert_in_every_order(
            &[
                &aa,
                "(trait [Cc T (N : usize)] given T with [Aa T N])",
                "(impl [Aa u8 1])",
                "(impl [Cc u8 1])",
                "(impl [Aa string 0])",
            ],
            &[&none],
        );
        // a method's body, a body, and a -, also in an alias
        let own = aa.replace(bound, &format!("{bound} aa = {{fn |x : T -> u8| (bb x)}}"));
        assert_in_every_order(
            &[
                &own,
                bb,
                "(define f = {fn [forall T (N : usize) with [Aa T N]] |x : T -> u8| (bb x)})",
                "(define g = {fn [forall T (N : usize) with [Aa T N]] |x : T y : [Array u8 N] -> [Array u8 (- N 1)]| (panic \"\")})",
                "(type [Ty (N : usize)] = [[forall V with [Aa V N]] V -> [Array u8 (- N 1)]])",
            ],
            &[&none],
        );
        // a call, and two types that differ by the supertrait
        assert_in_every_order(
            &[
                &aa,
                bb,
                "(impl [Aa u8 1])",
                "(define f = {fn [forall T with [Aa T 1]] |x : T -> T| x})",
                "(define g = (f 1_u8))",
                "(define h : [[forall T with [Aa T 1]] T -> u8] = {fn [forall T with [Aa T 1] [Bb T]] |x : T -> u8| 1})",
            ],
            &[&none],
        );
        // what it can't be about is still reported: another supertrait that an
        // impl lacks or that does not hold, a missing impl, and a parameter that
        // the trait does not take
        let aa = format!("(trait [Aa T (N : usize)] given T with {bound} [Bb T] [Lt 0 N])");
        assert_in_every_order(
            &[
                &aa,
                bb,
                "(impl [Aa u8 1])",
                "(impl [Aa u16 0])",
                "(impl [Bb u16] bb = {fn |x : u16 -> u8| 1})",
            ],
            &[
                &none,
                "2 error (impl): Aa needs [Bb u8], and u8 has no Bb impl",
                "3 error (impl): [Lt 0 0] does not hold",
            ],
        );
        let aa = format!("(trait [Aa T] with {bound})");
        assert_in_every_order(
            &[
                &aa,
                "(define f = {fn [forall T with [Aa T]] |x : T -> T| x})",
                "(define g = (f 1_u8))",
                "(define h = {fn [forall T (N : usize) with [Aa T]] |x : T y : [Array u8 N] -> [Array u8 (- N 1)]| (panic \"\")})",
            ],
            &[
                &none,
                "2 error (impl): u8 has no Aa impl",
                "3 error (type): (- N 1) may underflow; add [Lt 0 N]",
            ],
        );
    }
}

#[test]
fn what_follows_from_a_supertrait_that_is_not_bare_is_not_reported() {
    // #supertrait_bare_parameters, #supertraits_required,
    // #bounds_prove_in_body, #bounds_settle_outputs, #forall_bounds
    let shape = "(trait [Shape T] area : [T -> u8])";
    let open = "(trait [Open T U] given T open : [T -> U])";
    let not_bare = |shown: &str| {
        format!(
            "0 error (type): a supertrait bound names the trait's parameters bare, and {shown} is not one"
        )
    };
    // an impl, a body, and two types that differ by the supertrait
    assert_in_every_order(
        &[
            "(trait [Stack T] with [Shape [List T]])",
            shape,
            "(impl [Stack u8])",
            "(define f = {fn [forall T with [Stack T]] |x : T -> u8| (area x)})",
            "(define g : [[forall T with [Stack T]] T -> u8] = {fn [forall T with [Stack T] [Shape T]] |x : T -> u8| 1})",
        ],
        &[&not_bare("[List T]")],
    );
    // it names no parameter, so it may be about any
    assert_in_every_order(
        &[
            "(trait [Stack T] with [Shape u8])",
            shape,
            "(impl [Stack string])",
            "(define f = {fn [forall T with [Stack T]] |x : T -> u8| (area x)})",
        ],
        &[&not_bare("u8")],
    );
    // a call that would settle an output through it
    assert_in_every_order(
        &[
            "(trait [Sub T] with [Open T u8])",
            open,
            "(impl [Sub bool])",
            "(define f = {fn [forall T with [Sub T]] |x : T -> u8| (open x)})",
        ],
        &[&not_bare("u8")],
    );
    // what it can't be about is still reported
    assert_in_every_order(
        &[
            "(trait [Stack T U] with [Shape [List T]])",
            shape,
            "(define f = {fn [forall T U with [Stack T U]] |x : U -> u8| (area x)})",
        ],
        &[&not_bare("[List T]"), "2 error (impl): no [Shape U] bound"],
    );
}

#[test]
fn a_supertrait_that_grows_ends() {
    // #supertrait_bare_parameters: each program needs an end, and one report
    let pair = "(struct [Pr A B] |a : A b : B|)";
    let not_bare = |i: usize, shown: &str| {
        format!(
            "{i} error (type): a supertrait bound names the trait's parameters bare, and {shown} is not one"
        )
    };
    let f = "(define f = {fn [forall T with [Aa T]] |x : T -> T| x})";
    assert_in_every_order(
        &["(trait [Aa T] with [Aa [Pr T T]])", pair, f],
        &[&not_bare(0, "[Pr T T]")],
    );
    assert_in_every_order(
        &[
            "(trait [Aa T] with [Bb [Pr T T]])",
            "(trait [Bb T] with [Aa T])",
            pair,
            f,
        ],
        &[&not_bare(0, "[Pr T T]")],
    );
    assert_in_every_order(
        &["(trait [Aa T] with [Aa [Pr T [Pr T Nope]]])", pair, f],
        &["0 error (name): Nope is not bound"],
    );
    // [Aa [List T]] is proved by an impl with a bound, and so on
    assert_in_every_order(
        &[
            "(trait [Aa T] with [Aa [List T]])",
            "(trait [Zed T])",
            "(impl [forall T with [Zed T]] [Aa T])",
            "(impl [forall T] [Zed T])",
        ],
        &[&not_bare(0, "[List T]")],
    );
}

/// Checks items in every order, where each of the `groups` is a group of traits
/// that reach each other: for each of its items, the cycle from it.
fn assert_cycles(items: &[&str], groups: &[&[(usize, &str)]], rest: &[&str]) {
    in_every_order(items, |order, got| {
        let first = |group: &&[(usize, &str)]| {
            let place = |i: usize| order.iter().position(|j| *j == i);
            let (i, cycle) = group.iter().min_by_key(|(i, _)| place(*i)).unwrap();
            format!("{i} error (cycle): supertrait cycle {cycle}")
        };
        let mut want: Vec<String> = groups.iter().map(first).collect();
        want.extend(rest.iter().map(|r| r.to_string()));
        want.sort();
        assert_eq!(got, want, "{order:?} of {items:?}");
    });
}

#[test]
fn a_supertrait_cycle_is_reported_once() {
    // #supertrait_cycles: at the first trait of each group, with the shortest
    // cycle from it
    assert_cycles(&["(trait [Aa T] with [Aa T])"], &[&[(0, "Aa -> Aa")]], &[]);
    assert_cycles(
        &["(trait [Sw A B] with [Sw B A] sw : [A B -> u8])"],
        &[&[(0, "Sw -> Sw")]],
        &[],
    );
    let two = ["(trait [Aa T] with [Bb T])", "(trait [Bb T] with [Aa T])"];
    let of_two: &[_] = &[(0, "Aa -> Bb -> Aa"), (1, "Bb -> Aa -> Bb")];
    assert_cycles(&two, &[of_two], &[]);
    assert_cycles(
        &[
            "(trait [Aa T] with [Bb T])",
            "(trait [Bb T] with [Cc T])",
            "(trait [Cc T] with [Aa T])",
        ],
        &[&[
            (0, "Aa -> Bb -> Cc -> Aa"),
            (1, "Bb -> Cc -> Aa -> Bb"),
            (2, "Cc -> Aa -> Bb -> Cc"),
        ]],
        &[],
    );
    // a trait that leads to one, and a trait that one leads to
    assert_cycles(
        &[
            two[0],
            "(trait [Bb T] with [Zz T] [Aa T])",
            "(trait [Out T] with [Zz T] [Bb T])",
            "(trait [Zz T])",
        ],
        &[of_two],
        &[],
    );
    // two, also where the first leads to the second
    for second in [
        "(trait [Bb T] with [Aa T])",
        "(trait [Bb T] with [Aa T] [Cc T])",
    ] {
        assert_cycles(
            &[
                two[0],
                second,
                "(trait [Cc T] with [Dd T])",
                "(trait [Dd T] with [Cc T])",
            ],
            &[of_two, &[(2, "Cc -> Dd -> Cc"), (3, "Dd -> Cc -> Dd")]],
            &[],
        );
    }
    // one supertrait closes two cycles
    assert_cycles(
        &[
            "(trait [Aa T] with [Bb T] [Cc T])",
            "(trait [Bb T] with [Dd T])",
            "(trait [Cc T] with [Dd T])",
            "(trait [Dd T] with [Aa T])",
        ],
        &[&[
            (0, "Aa -> Bb -> Dd -> Aa"),
            (1, "Bb -> Dd -> Aa -> Bb"),
            (2, "Cc -> Dd -> Aa -> Cc"),
            (3, "Dd -> Aa -> Bb -> Dd"),
        ]],
        &[],
    );
    // a supertrait with a report of its own leads nowhere
    assert_in_every_order(
        &["(trait [Aa T] with [Bb T T])", two[1]],
        &["0 error (type): Bb takes one type argument"],
    );
}

#[test]
fn what_follows_from_a_supertrait_cycle_is_not_reported() {
    // #supertrait_cycles, #supertraits_required, #bounds_prove_in_body,
    // #forall_bounds
    let two = [
        "(trait [Aa T] with [Bb T] aa : [T -> u8])",
        "(trait [Bb T] with [Aa T] bb : [T -> u8])",
    ];
    let of_two: &[_] = &[(0, "Aa -> Bb -> Aa"), (1, "Bb -> Aa -> Bb")];
    assert_cycles(
        &[
            two[0],
            two[1],
            "(impl [Aa u8] aa = {fn |x : u8 -> u8| x})",
            "(define f = {fn [forall T with [Aa T]] |x : T -> u8| (+ (aa x) (bb x))})",
            "(define g : [[forall T with [Aa T]] T -> u8] = {fn [forall T with [Bb T]] |x : T -> u8| 1})",
        ],
        &[of_two],
        &[],
    );
    // what the cycle is not about still has its report
    assert_cycles(
        &[
            "(trait [Aa T] with [Bb T])",
            "(trait [Bb T] with [Aa T] [Zz T])",
            "(trait [Zz T] zz : [T -> u8])",
            "(impl [Aa u8])",
            "(impl [Bb u8])",
        ],
        &[of_two],
        &["4 error (impl): Bb needs [Zz u8], and u8 has no Zz impl"],
    );
    assert_cycles(
        &[
            two[0],
            two[1],
            "(define f = {fn [forall T U with [Aa T]] |x : U -> u8| (bb x)})",
        ],
        &[of_two],
        &["2 error (impl): no [Bb U] bound"],
    );
}

#[test]
fn an_impl_that_nests_is_passed_over() {
    // #several_headers_match: what the first impl's bound reads is nested, but
    // the second impl holds. With no other impl, the nested output is named,
    // not the bound that fails
    let impls = "(trait [Low T] low : [T -> u8])
(trait [Say T (N : usize)] given T)
(impl [forall T (N : usize) with [Leng [V T] N] [Low T]] [Say [Z T] N])
(impl [forall T with [Canonical T]] [Say [Z T] 0])
(define said = {fn [forall T (N : usize) with [Say T N]] |x : T -> [Array u8 N]| (fill [N] 0_u8)})
";
    let body = "(define f = {fn [forall T (M : usize) with [Leng T M] BOUND] |x : [Z [W T]] -> [Array u8 0]| (said x)})";
    let t = typed(&format!(
        "{LENG}{impls}{}",
        body.replace("BOUND", "[Canonical [W T]]")
    ));
    assert_eq!(t.reports, [] as [&str; 0]);
    let t = typed(&format!("{LENG}{impls}{}", body.replace("BOUND", "")));
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:16: error (type): the impl [Leng [V T] (max 3 N)] gives (max 3 (+ 1 M)), which cannot be one expression"
        ]
    );
}

#[test]
fn an_impls_entry_whose_type_nests_is_reported_there() {
    // #nested_expressions_flatten, #impl_method_types: the header fills in
    // the method's type, which no entry can have then. A type written in the
    // entry that has an error is not compared
    let t = typed(
        "(struct [Bx (N : usize)] |xs : [Array u8 (+ N 1)]|)
(trait [Grow T (N : usize)] given T
    grow : [T -> [Array u8 (+ N 1)]])
(impl [forall (M : usize)] [Grow [Bx M] (max M 3)]
    grow = {fn |b : [Bx M] -> [Array u8 M]| (fill [M] 0_u8)})
(impl [forall (M : usize)] [Grow [List [Bx M]] (+ M 1)]
    grow = {fn |b : [List [Bx M]] -> [Array u8 (+ M 2)]| (fill [(+ M 2)] 0_u8)})
(impl [Grow u8 3]
    grow = {fn |b : u8 -> [Array u8]| (panic \"\")})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:5: error (type): (+ 1 (max 3 M)) cannot be one expression",
            "src/main.tsc:9: error (type): Array takes two type arguments",
        ]
    );
}

#[test]
fn a_bound_that_names_another_output_does_not_hold() {
    // #several_headers_match, #lookup_by_inputs: the output keeps the impls
    // apart, whichever comes first
    let types = "(struct [W T] |inner : T|)
(trait [Open T Out] given T open : [T -> Out])
(trait [Shut T Out] given T shut : [T -> Out])
(trait [Both T Out] given T both : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"\"})
(impl [Open i32 i32] open = {fn |x : i32 -> i32| x})
(impl [Shut u8 i32] shut = {fn |x : u8 -> i32| 5})
(impl [Shut i32 i32] shut = {fn |x : i32 -> i32| 7})\n";
    let number = "(impl [forall T with [Open T i32]] [Both [W T] bool]
        both = {fn |w : [W T] -> bool| (== 1 (open w.inner))})\n";
    let text = "(impl [forall T with [Open T string]] [Both [W T] string]
        both = {fn |w : [W T] -> string| (open w.inner)})\n";
    for impls in [[number, text], [text, number]] {
        let t = typed(&format!(
            "{types}{}(define a = (both (W inner = 1)))
             (define b = (both (W inner = 1_u8)))
             (define c = {{fn [forall T with [Open T string]] |x : T -> string|
                 (both (W inner = x))}})",
            impls.concat()
        ));
        assert_errors(&t, &[]);
        assert_eq!(t.ty("a"), "bool");
        assert_eq!(t.ty("b"), "string");
    }
    // with no other impl it is an error, by an impl and by a bound in scope
    let t = typed(&format!(
        "{types}(trait [Say T] say : [T -> string])
(impl [forall T with [Open T i32]] [Say [W T]] say = {{fn |w : [W T] -> string| \"\"}})
(define a = (say (W inner = 1)))
(define b = (say (W inner = 1_u8)))
(define c = {{fn [forall T U with [Open T U]] |x : T u : U -> string| (say (W inner = x))}})"
    ));
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:12: error (impl): Out is i32 in the bound [Open u8 i32], but the impl [Open u8 string] gives string",
            "src/main.tsc:13: error (impl): Out is i32 in the bound [Open T i32], but the bound [Open T U] in scope gives U"
        ]
    );
    // two bounds that give one parameter different outputs
    let t = typed(&format!(
        "{types}(impl [forall T U with [Open T U] [Shut T U]] [Both [W T] U]
    both = {{fn |w : [W T] -> U| (shut w.inner)}})
(define a = (both (W inner = 1)))
(define b = (both [W u8] [i32] (W inner = 1_u8)))
(define c = (both (W inner = 1_u8)))"
    ));
    assert_eq!(t.ty("a"), "i32");
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:12: error (impl): Out is string in the bound [Shut u8 string], but the impl [Shut u8 i32] gives i32",
            "src/main.tsc:13: error (impl): Out is string in the bound [Shut u8 string], but the impl [Shut u8 i32] gives i32"
        ]
    );
}

#[test]
fn an_output_that_is_an_error_type_is_not_compared() {
    // an error in a bound is reported where it is, and not again at a call:
    // by an input that is an error, and by the output of a bound in scope
    let t = typed(
        "(trait [Conv L R Out] given L R conv : [L R -> Out])
(trait [Open T Out] given T open : [T -> Out])
(define f = {fn [forall T with [Conv T Missing i32]] |x : T -> i32| 1})
(define a = (f 1))
(define g = {fn [forall T with [Open T i32]] |x : T -> i32| 1})
(define h = {fn [forall T with [Open T Absent]] |x : T -> i32| (g x)})
(define i = {fn [forall T U with [Open T [List U]]] |x : T -> i32| 1})
(define j = {fn [forall T with [Open T Absent]] |x : T -> i32| (i x)})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:3: error (name): Missing is not bound",
            "src/main.tsc:6: error (name): Absent is not bound",
            "src/main.tsc:8: error (name): Absent is not bound"
        ]
    );
}

#[test]
fn a_bound_compares_never_and_value_outputs() {
    // #lookup_by_inputs, #normal_form: Never is a type like any other here,
    // and a value argument is compared in its normal form
    let t = typed(
        "(struct [W T] |inner : T|)
(struct Size |n : i32|)
(struct [V (N : usize)] |n : usize|)
(trait [Open T Out] given T open : [T -> Out])
(trait [Shut T Out] given T shut : [T -> Out])
(trait [Both T Out] given T both : [T -> Out])
(trait [Next T (N : usize)] given T)
(trait [Step T (N : usize)] given T)
(impl [Open Size Never] open = {fn |x : Size -> Never| (panic \"\")})
(impl [Shut Size i32] shut = {fn |x : Size -> i32| 5})
(impl [forall T U with [Open T U]] [Both [W T] U] both = {fn |w : [W T] -> U| (open w.inner)})
(impl [forall T U with [Open T U] [Shut T U]] [Both [Box T] U] both = {fn |b : [Box T] -> U| (panic \"\")})
(impl [forall (N : usize)] [Next [V N] (+ N 1)])
(impl [forall (N : usize)] [Step [V N] (+ 1 N)])
(impl [forall T (K : usize) with [Next T K] [Step T K]] [Next [W T] K])
(impl [forall T with [Next T 4]] [Step [W T] 0])
(define next = {fn [forall T (N : usize) with [Next T N]] |x : T -> Unit| ()})
(define step = {fn [forall T (N : usize) with [Step T N]] |x : T -> Unit| ()})
(define a = {fn |w : [W Size] -> Never| (both [W Size] [Never] w)})
(define b = {fn |b : [Box Size] -> i32| (both [[Box Size]] [i32] b)})
(define c = {fn [forall (N : usize)] |v : [V N] -> Unit| (next (W inner = v))})
(define d = {fn |v : [V 3] -> Unit| (step (W inner = v))})
(define e = {fn |v : [V 4] -> Unit| (step [[W [V 4]]] [0] (W inner = v))})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:20: error (impl): Out is Never in the bound [Shut Size Never], but the impl [Shut Size i32] gives i32",
            "src/main.tsc:23: error (impl): N is 4 in the bound [Next [V 4] 4], but the impl [Next [V N] (+ 1 N)] gives 5"
        ]
    );
}

#[test]
fn a_header_matches_never() {
    // #lookup_by_inputs: Never is a type like any other in a goal's inputs,
    // so a bound that fails is named, not the type that holds the Never
    let t = typed(
        "(trait [Tag T] tag : [T -> string])
(impl [forall T] [Tag T] tag = {fn |x : T -> string| \"tagged\"})
(struct [W T] |items : [List T]|)
(trait [TagW T] tagw : [T -> string])
(impl [forall T with [Tag T]] [TagW [W T]] tagw = {fn |x : [W T] -> string| \"w\"})
(define a = {fn |w : [W Never] -> string| (tagw w)})
(define b = (canonical (list [Never])))
(trait [Twin T] twin : [T -> string])
(impl [forall T] [Twin [Pair T T]] twin = {fn |x : [Pair T T] -> string| \"twin\"})
(define c = {fn |p : [Pair Never Never] -> string| (twin p)})
(define d = {fn |p : [Pair Never i32] -> string| (twin p)})
(define e = {fn |p : [Pair i32 Never] -> string| (twin p)})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:7: error (impl): Never has no Canonical impl",
            "src/main.tsc:11: error (impl): [Pair Never i32] has no Twin impl",
            "src/main.tsc:12: error (impl): [Pair i32 Never] has no Twin impl"
        ]
    );
}

#[test]
fn an_output_may_be_never() {
    // #lookup_by_inputs, #bounds_settle_outputs: it settles the parameter
    let t = typed(
        "(struct Size |n : i32|)
(struct [W T] |inner : T|)
(trait [Open T Out] given T open : [T -> Out])
(impl [Open Size Never] open = {fn |x : Size -> Never| (panic \"opened\")})
(impl [Open i32 [List Never]] open = {fn |x : i32 -> [List Never]| (list [Never])})
(impl [forall T U with [Open T U]] [Open [W T] U] open = {fn |w : [W T] -> U| (open w.inner)})
(define a = {fn |-> i32| (open (Size n = 1))})
(define b = {fn |-> i32| (open (W inner = (Size n = 1)))})
(define c = (open 1))",
    );
    assert_errors(&t, &[]);
    assert_eq!(t.ty("c"), "[List Never]");
}

#[test]
fn a_goal_that_repeats_fails_only_the_impl_that_needs_it() {
    // #goal_stack, #several_headers_match: Size has no Canonical impl, so
    // the impl on the cycle does not hold, and the order does not matter
    let own = "(impl [Ping [Crate Size]] ping = {fn |c : [Crate Size] -> string| \"its own\"})\n";
    let cycle = "(impl [forall T with [Pong [Crate T]]] [Ping [Crate T]] ping = {fn |c : [Crate T] -> string| \"\"})\n";
    let itself = "(impl [forall T with [Ping [Crate T]] [Canonical T]] [Ping [Crate T]] ping = {fn |c : [Crate T] -> string| \"\"})\n";
    for impls in [[cycle, own], [own, cycle], [itself, own], [own, itself]] {
        let t = typed(&format!(
            "(struct [Crate T] |item : T|)
(struct Size |n : i32|)
(trait [Ping T] ping : [T -> string])
(trait [Pong T] pong : [T -> string])
{}(impl [forall T with [Ping [Crate T]] [Canonical T]] [Pong [Crate T]] pong = {{fn |c : [Crate T] -> string| \"\"}})
(define a = (ping (Crate item = (Size n = 1))))",
            impls.concat()
        ));
        assert_errors(&t, &[]);
        assert_eq!(t.ty("a"), "string");
    }
    // the output is the one of the impl that holds
    let own = "(impl [Ping [Crate Size] i32] ping = {fn |c : [Crate Size] -> i32| c.item.n})\n";
    let cycle = "(impl [forall T with [Pong [Crate T] string]] [Ping [Crate T] string] ping = {fn |c : [Crate T] -> string| (pong c)})\n";
    for impls in [[cycle, own], [own, cycle]] {
        let t = typed(&format!(
            "(struct [Crate T] |item : T|)
(struct Size |n : i32|)
(trait [Ping T Out] given T ping : [T -> Out])
(trait [Pong T Out] given T pong : [T -> Out])
{}(impl [forall T with [Ping [Crate T] string] [Canonical T]] [Pong [Crate T] string] pong = {{fn |c : [Crate T] -> string| (ping c)}})
(define a = (ping (Crate item = (Size n = 1))))",
            impls.concat()
        ));
        assert_errors(&t, &[]);
        assert_eq!(t.ty("a"), "i32");
    }
}

#[test]
fn a_goal_that_repeats_with_no_impl_left_is_an_error() {
    // #goal_stack, #several_headers_match, #bounds_proved_at_call: the
    // report is on the first impl whose header matches
    let own = "(impl [Ping [Crate Size]] ping = {fn |c : [Crate Size] -> string| \"its own\"})\n";
    let cycle = "(impl [forall T with [Pong [Crate T]]] [Ping [Crate T]] ping = {fn |c : [Crate T] -> string| \"\"})\n";
    for impls in [[cycle, own], [own, cycle]] {
        let t = typed(&format!(
            "(struct [Crate T] |item : T|)
(struct Size |n : i32|)
(trait [Ping T] ping : [T -> string])
(trait [Pong T] pong : [T -> string])
{}(impl [forall T with [Ping [Crate T]] [Canonical T]] [Pong [Crate T]] pong = {{fn |c : [Crate T] -> string| \"\"}})
(define a = (ping (Crate item = 1)))",
            impls.concat()
        ));
        assert_eq!(
            t.reports,
            [
                "src/main.tsc:8: error (impl): the goal [Ping [Crate i32]] repeats: it depends on itself"
            ]
        );
    }
    // the other impl may lack a bound of its own
    let cycle = "(impl [forall T with [Ping [Crate T]]] [Label [Crate T]] label = {fn |c : [Crate T] -> string| \"\"})\n";
    let plain = "(impl [forall T with [Canonical T]] [Label [Crate T]] label = {fn |c : [Crate T] -> string| \"\"})\n";
    for (impls, why) in [
        (
            [cycle, plain],
            "the goal [Ping [Crate Size]] repeats: it depends on itself",
        ),
        ([plain, cycle], "Size has no Canonical impl"),
    ] {
        let t = typed(&format!(
            "(struct [Crate T] |item : T|)
(struct Size |n : i32|)
(trait [Ping T] ping : [T -> string])
(trait [Pong T] pong : [T -> string])
(trait [Label T] label : [T -> string])
(impl [forall T with [Pong [Crate T]]] [Ping [Crate T]] ping = {{fn |c : [Crate T] -> string| \"\"}})
(impl [forall T with [Ping [Crate T]]] [Pong [Crate T]] pong = {{fn |c : [Crate T] -> string| \"\"}})
{}(define a = (label (Crate item = 1)))
(define b = {{fn [forall T with [Canonical T]] |c : [Crate T] -> string| (label c)}})
(define c = (label (Crate item = (Size n = 1))))",
            impls.concat()
        ));
        assert_eq!(t.reports, [format!("src/main.tsc:12: error (impl): {why}")]);
    }
}

#[test]
fn each_instance_runs_its_own_code() {
    // #monomorphization, #checked_once
    let t = typed(
        "(define fold_list = {fn [forall T U] |xs : [List T] init : U step : [U T -> U] -> U|
            (loop |i : usize = 0 acc : U = init -> U|
                (match (get xs i)
                    (Option.Some value = x) => (recur i = (+ i 1_usize) acc = (step acc x))
                    (Option.None)           => acc))})
         (define main = {fn |-> Unit| (do
             (print (to_string (fold_list [i32] [i32] (list 1 2) 0 + [i32])))
             (print (fold_list [string] [string] (list \"a\") \"\" + [string]))
             (print (to_string (fold_list [i32] [i32] (list 3) 1 * [i32]))))})",
    );
    assert_errors(&t, &[]);
    let p = t.c.program.as_ref().unwrap();
    let mut paths: Vec<String> = p
        .instances
        .iter()
        .map(|i| {
            let args: Vec<String> = i.targs.iter().flatten().map(|a| format!("{a:?}")).collect();
            format!("{} {}", i.def.path, args.len())
        })
        .collect();
    paths.sort();
    assert_eq!(
        paths,
        ["main::fold_list 2", "main::fold_list 2", "main::main 0"]
    );
}

#[test]
fn a_method_call_is_followed_into_the_impl_it_runs() {
    // #method_dependencies: SHIFTED's grow is V's, which reads SHIFTED
    let t = typed(
        "(trait [Grow T] grow : [T -> T])\n\
         (struct V |x : f64|)\n\
         (define ORIGIN : V = (V x = 0.0))\n\
         (define SHIFTED : V = (grow ORIGIN))\n\
         (impl [Grow V] grow = {fn |v : V -> V| SHIFTED})",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:4: error (cycle): cycle SHIFTED -> grow -> SHIFTED"]
    );
}

#[test]
fn a_container_comparison_is_followed_into_its_items_impl() {
    // #method_dependencies: A compares two lists, whose == is the prelude's
    // and runs P's
    let t = typed(
        "(struct P |x : i32|)\n\
         (define A : bool = (== (list (P x = 1)) (list (P x = 1))))\n\
         (impl [PartialEq P] == = {fn |a : P b : P -> bool| A})",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:2: error (cycle): cycle A -> == -> A"]
    );
    // no cycle: the define that P's == reads comes first
    let t = typed(
        "(struct P |x : i32|)\n\
         (define A : bool = (== (list (P x = 1)) (list (P x = 1))))\n\
         (define B : bool = true)\n\
         (impl [PartialEq P] == = {fn |a : P b : P -> bool| B})",
    );
    assert_errors(&t, &[]);
    assert_eq!(order(&t), ["B", "A", "main"]);
}

#[test]
fn each_instance_follows_its_own_impl() {
    // #method_dependencies: g at f64 never runs V's grow, which reads A
    let t = typed(
        "(trait [Grow T] grow : [T -> T])\n\
         (struct V |x : f64|)\n\
         (define g = {fn [forall T with [Grow T]] |t : T -> T| (grow t)})\n\
         (define A : f64 = (g 1.0))\n\
         (impl [Grow V] grow = {fn |v : V -> V| (V x = A)})\n\
         (impl [Grow f64] grow = {fn |v : f64 -> f64| v})\n\
         (define B : V = (g (V x = 1.0)))",
    );
    assert_errors(&t, &[]);
    assert_eq!(order(&t), ["g", "A", "B", "main"]);
}

#[test]
fn a_mention_does_not_hide_an_instance() {
    // #method_dependencies: B mentions g, and uses g at V, whose grow is
    // V's, which reads B
    let t = typed(
        "(trait [Grow T] grow : [T -> T])\n\
         (struct V |x : f64|)\n\
         (define g = {fn [forall T with [Grow T]] |t : T -> T| (grow t)})\n\
         (impl [Grow V] grow = {fn |v : V -> V| B})\n\
         (define B : V = (g (V x = 1.0)))",
    );
    assert_eq!(
        t.reports,
        ["src/main.tsc:5: error (cycle): cycle B -> g -> grow -> B"]
    );
}

#[test]
fn every_instance_of_one_function_is_followed() {
    // #method_dependencies, #define_order_walk: A uses g at f64 and at V,
    // and V's grow reads C
    let t = typed(
        "(trait [Grow T] grow : [T -> T])\n\
         (struct V |x : f64|)\n\
         (define g = {fn [forall T with [Grow T]] |t : T -> T| (grow t)})\n\
         (impl [Grow f64] grow = {fn |v : f64 -> f64| v})\n\
         (impl [Grow V] grow = {fn |v : V -> V| (V x = C)})\n\
         (define A : V = (do (let n = (g 1.0)) (g (V x = n))))\n\
         (define C : f64 = (+ 1.0 1.0))",
    );
    assert_errors(&t, &[]);
    assert_eq!(order(&t), ["g", "C", "A", "main"]);
    // the same for the method of one generic impl
    let t = typed(
        "(trait [Grow T] grow : [T -> T])\n\
         (struct [Crate T] |item : T|)\n\
         (struct V |x : f64|)\n\
         (impl [Grow f64] grow = {fn |v : f64 -> f64| v})\n\
         (impl [Grow V] grow = {fn |v : V -> V| (V x = C)})\n\
         (impl [forall T with [Grow T]] [Grow [Crate T]]\n\
             grow = {fn |c : [Crate T] -> [Crate T]| (Crate [T] item = (grow c.item))})\n\
         (define A : f64 = (do\n\
             (let n = (grow (Crate [f64] item = 1.0)))\n\
             (let v = (grow (Crate [V] item = (V x = n.item))))\n\
             v.item.x))\n\
         (define C : f64 = (+ 1.0 1.0))",
    );
    assert_errors(&t, &[]);
    assert_eq!(order(&t), ["C", "A", "main"]);
}

#[test]
fn a_method_in_a_default_counts_where_the_default_is_filled_in() {
    // #method_dependencies, #field_defaults: grow reads D
    let program = |call: &str| {
        typed(&format!(
            "(trait [Grow T] grow : [T -> u8])\n\
             (impl [Grow u8] grow = {{fn |x : u8 -> u8| D}})\n\
             (struct S |a : u8 b : u8 = (grow 1_u8)|)\n\
             (define D : u8 = (do (let s = {call}) s.a))\n\
             (define made = {{fn |-> S| (S a = 1)}})"
        ))
    };
    // only the S that made builds takes the default
    assert_errors(&program("(S a = 1 b = 2)"), &[]);
    assert_eq!(
        program("(S a = 1)").reports,
        ["src/main.tsc:4: error (cycle): cycle D -> S -> grow -> D"]
    );
    // #define_order_walk: A fills in a default, whose method reads B
    let t = typed(
        "(trait [Grow T] grow : [T -> u8])\n\
         (impl [Grow u8] grow = {fn |x : u8 -> u8| B})\n\
         (struct S |a : u8 b : u8 = (grow a)|)\n\
         (define A : u8 = (do (let s = (S a = 1)) s.b))\n\
         (define B : u8 = 2)",
    );
    assert_errors(&t, &[]);
    assert_eq!(order(&t), ["B", "A", "main"]);
}

/// The names of a checked program's defines, in the order they are
/// evaluated.
fn order(t: &common::Typed) -> Vec<&str> {
    t.c.order
        .iter()
        .map(|d| t.c.res.item(*d).name.as_str())
        .collect()
}

/// A Metre whose impl reads UNIT, and a define UNIT with the given value.
fn metre(unit: &str) -> common::Typed {
    typed(&format!(
        "(struct Metre |n : f64|)\n\
         (define UNIT : string = {unit})\n\
         (impl [Canonical Metre] canonical = {{fn |m : Metre -> string| UNIT}})\n\
         (define show = {{fn [forall T] |x : T -> Unit| (debug (list x))}})\n\
         (define closed = {{fn |m : Metre -> [-> f64]| {{fn |-> f64| m.n}}}})"
    ))
}

#[test]
fn canonical_text_uses_the_impls_that_write_it() {
    // #text_dependencies: of the value, of a part (the spec's example), in
    // a generic function, and of what a function captured
    let cycle = ["src/main.tsc:2: error (cycle): cycle UNIT -> canonical -> UNIT"];
    for body in [
        "(debug (Metre n = 1.0))",
        "(debug (list (Metre n = 1.0)))",
        "(assert_eq (Metre n = 1.0) (Metre n = 1.0))",
        "(debug {closed (Metre n = 1.0)})",
    ] {
        let t = metre(&format!("(do {body} \"m\")"));
        assert_eq!(t.reports, cycle, "{body}");
    }
    let t = metre("(do (show (Metre n = 1.0)) \"m\")");
    assert_eq!(
        t.reports,
        ["src/main.tsc:2: error (cycle): cycle UNIT -> show -> canonical -> UNIT"]
    );
    let t = metre("(canonical_of (list (Metre n = 1.0)))");
    assert_eq!(t.reports, cycle);
    // no cycle: canonical_of ignores the value's own impl
    // (#canonical_of_magic), and a function never turned into text runs no
    // impl of its captures
    for unit in [
        "(canonical_of (Metre n = 1.0))",
        "(do (let f = {closed (Metre n = 1.0)}) \"m\")",
        "(do (show 1.0) \"m\")",
    ] {
        assert_errors(&metre(unit), &[]);
    }
}

#[test]
fn an_impls_defines_come_before_the_text_it_writes() {
    // #text_dependencies, #define_order_walk: A's text needs Inner's impl,
    // which only Outer's impl reaches, and that reads LATER
    let t = typed(
        "(struct Inner |n : i32|)\n\
         (struct Outer |n : i32|)\n\
         (define A : Unit = (debug (box (Outer n = 1))))\n\
         (define LATER : string = (+ \"in\" \"ner\"))\n\
         (impl [Canonical Inner] canonical = {fn |i : Inner -> string| LATER})\n\
         (impl [Canonical Outer] canonical = {fn |o : Outer -> string|\n\
             (canonical_of (list (Inner n = o.n)))})",
    );
    assert_errors(&t, &[]);
    assert_eq!(order(&t), ["LATER", "A", "main"]);
}

#[test]
fn a_method_that_grows_is_an_error() {
    // #no_growing_recursion: through the trait's parameter, and through the
    // method's own (#method_forall)
    for (code, becomes) in [
        (
            "(trait [Grow A] grow : [A -> Unit])\n\
             (impl [forall T] [Grow [List T]] grow = {fn |a : [List T] -> Unit| (grow (list a))})\n\
             (define main = {fn |-> Unit| (grow (list 1))})",
            "T becomes [List T]",
        ),
        (
            "(trait [Grow A] grow : [[forall U] A U -> Unit])\n\
             (impl [Grow u8] grow = {fn [forall U] |a : u8 u : U -> Unit| (grow a (list u))})\n\
             (define main = {fn |-> Unit| (grow 1_u8 2)})",
            "U becomes [List U]",
        ),
    ] {
        let t = typed(code);
        assert_eq!(
            t.reports,
            [format!(
                "src/main.tsc:2: error (type): grow calls itself at ever bigger types, \
                 which would need infinitely many copies: {becomes} here"
            )]
        );
    }
}

#[test]
fn growth_through_nested_generic_lets_is_an_error() {
    // #no_growing_recursion: grow calls itself from a generic let inside
    // another, whose copies are made like any other
    let t = typed(
        "(define grow = {fn [forall T] |x : T n : u32 -> u32| (do
            (let outer = {fn [forall U] |u : U -> u32| (do
                (let inner = {fn [forall V] |v : V -> u32| (grow (list v) n)})
                (inner [U] u))})
            (if (== n 0_u32) 0 (outer [T] x)))})
         (define main = {fn |-> Unit| (print (to_string (grow [u8] 1 0_u32)))})",
    );
    assert_eq!(
        t.reports,
        [
            "src/main.tsc:3: error (type): grow calls itself at ever bigger types, \
          which would need infinitely many copies: T becomes [List V] here"
        ]
    );
}

#[test]
fn a_type_that_grows_has_no_text() {
    // #recursive_groups is checked only where text needs the parts of a type
    // (compiler/README.md)
    let grows = "holds itself at ever bigger types, which would need infinitely many copies";
    let t = typed(
        "(enum [Nest T] More |a : [Box [Nest [Pair T T]]] b : [Box [Nest [Pair T T]]]| End)\n\
         (enum [Deep T] More |a : [Box [Deep [List T]]]| End)\n\
         (define a : Unit = (debug (Nest.End [i32])))\n\
         (define b : Unit = (debug (list (Deep.End [i32]))))\n\
         (define c : Unit = (debug (Deep.End [u8])))",
    );
    assert_eq!(
        t.reports,
        [
            format!("src/main.tsc:3: error (type): Nest {grows}"),
            format!("src/main.tsc:4: error (type): Deep {grows}"),
        ]
    );
    // through another type, in a value argument, and where each part's text
    // is an impl's
    let t = typed(
        "(enum [Ping T] More |next : [Box [Pong [List T]]]| End)\n\
         (enum [Pong T] More |next : [Box [Ping T]]| End)\n\
         (enum [Links (N : usize)] More |next : [Box [Links (+ N 1)]]| End)\n\
         (enum [Own T] More |next : [Box [Own [List T]]]| End)\n\
         (impl [forall T with [Canonical T]] [Canonical [Own T]]\n\
             canonical = {fn |o : [Own T] -> string| (canonical_of o)})\n\
         (define a : Unit = (debug (Ping.End [i32])))\n\
         (define b : Unit = (debug (Links.End [0])))\n\
         (define c : Unit = (debug (Own.End [u8])))\n\
         (define d : Unit = (debug (Own.End [i32])))",
    );
    let mut reports = t.reports.clone();
    reports.sort();
    assert_eq!(
        reports,
        [
            format!("src/main.tsc:6: error (type): Own {grows}"),
            format!("src/main.tsc:7: error (type): Ping {grows}"),
            format!("src/main.tsc:8: error (type): Links {grows}"),
        ]
    );
}

#[test]
fn a_type_that_does_not_grow_has_text() {
    // #recursive_groups: Flip holds itself at other types and Mixed at a
    // written one, but neither at ever bigger types. W does not hold itself,
    // however deep a field nests it: beside a shallow W, or inside one
    let deep = format!("{}u8{}", "[W ".repeat(60), "]".repeat(60));
    let t = typed(&format!(
        "(enum [Flip A B] More |a : A next : [Box [Flip B A]]| End)\n\
         (enum [Mixed A B] More |next : [Box [Mixed [List u8] A]]| End)\n\
         (struct [W T] |inner : T|)\n\
         (struct Beside |deep : [Option {deep}] shallow : [W u8]|)\n\
         (struct Inside |deep : [Option {deep}]|)\n\
         (define a : Unit = (debug (Flip.End [i32] [u8])))\n\
         (define b : Unit = (debug (Mixed.End [i32] [u8])))\n\
         (define c : Unit = (debug (list [Beside])))\n\
         (define d : Unit = (debug (list [[W Inside]])))"
    ));
    assert_errors(&t, &[]);
}

#[test]
fn a_closure_knows_its_path_and_its_captures() {
    // #function_path, #define_fn_path, #same_name_positions,
    // #default_fn_path, #capture_text
    let t = typed(
        "(define make = {fn |x : u32 y : u8 -> [u32 -> u32]|
            {do (let k = {fn |a : u32 -> u32| a}) {fn |z : u32 -> u32| (+ (k x) (+ z (as [u32] y)))}}})
         (define pick = {fn |c : bool -> [-> u8]| {if c {fn a |-> u8| 1} {fn a |-> u8| 2}}})
         (struct S |run : [-> u8] = {fn |-> u8| 0}|)
         (define s = (S))",
    );
    assert_errors(&t, &[]);
    let p = t.c.program.as_ref().unwrap();
    let mut found: Vec<String> = Vec::new();
    fn walk(e: &check::ir::Expr, out: &mut Vec<String>) {
        use check::ir::ExprKind as E;
        match &e.kind {
            E::Closure(d) => {
                let caps: Vec<&str> = d.captures.iter().map(|c| c.name.as_str()).collect();
                out.push(format!("{} |{}|", d.path, caps.join(" ")));
                walk(&d.body, out);
            }
            E::Do(xs) => xs.iter().for_each(|x| walk(x, out)),
            E::Let { value, .. } => walk(value, out),
            E::If { then, els, .. } => {
                walk(then, out);
                walk(els, out);
            }
            _ => {}
        }
    }
    for i in &p.instances {
        walk(&i.def.body, &mut found);
    }
    for g in p.globals.values() {
        walk(g, &mut found);
    }
    found.sort();
    assert_eq!(
        found,
        [
            "main::S::run::=fn.0 ||",
            "main::make::fn.0 ||",
            "main::make::fn.1 |k x y|",
            "main::pick::a.0 ||",
            "main::pick::a.1 ||",
        ]
    );
}
