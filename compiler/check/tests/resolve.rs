//! Name resolution: the spec's examples under `#bindings_and_scope`,
//! `#patterns`, `#mod`, `#module_visibility` and `#export`, each test
//! naming the ids it checks.

mod common;

use check::resolve::{LocalKind, Res};
use common::{MAIN, check, check_main, reports_of_each, typed_files};
use syntax::ast::{ExprKind, ItemKind};

fn assert_reports(got: &[String], want: &[&str]) {
    assert_eq!(got, want, "\ngot:\n{}", got.join("\n"));
}

#[test]
fn global_scope_is_order_independent() {
    // #global_scope, #no_hidden_cycles
    let c = check_main(&format!(
        "(define is_even = {{fn |n : u32 -> bool| (if (== n 0_u32) true (is_odd (- n 1_u32)))}})\n\
         (define is_odd = {{fn |n : u32 -> bool| (if (== n 0_u32) false (is_even (- n 1_u32)))}})\n{MAIN}"
    ));
    assert_reports(&c.reports, &[]);
}

#[test]
fn let_is_visible_only_after_it_in_its_do() {
    // #let_scope, #end_of_scope, #shadowing_allowed
    let c = check_main(&format!(
        "(define t1 = (do (let a : u32 = 1) (let b : u32 = (+ a 1_u32)) b))\n\
         (define t2 = (do (let b : u32 = (+ a 1_u32)) (let a : u32 = 1) b))\n\
         (define t3 = (do (if true (let y : u32 = 1) ()) y))\n\
         (define t4 = (do (do (let inner : u32 = 1)) inner))\n\
         (define t5 = (do (let n : u32 = 5) (let n = (+ n 1_u32)) n))\n{MAIN}"
    ));
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:2: error (name): a is not bound",
            "src/main.tsc:3: error (name): y is not bound",
            "src/main.tsc:4: error (name): inner is not bound",
        ],
    );
}

#[test]
fn the_right_side_of_a_let_sees_the_old_binding() {
    // #shadowing_allowed, #let_scope
    let c = check_main(&format!(
        "(define t = (do (let n : u32 = 5) (let n = (+ n 1_u32)) n))\n{MAIN}"
    ));
    assert_reports(&c.reports, &[]);
    let ItemKind::Define { value, .. } = &c.project.modules[0].items[0].kind else {
        panic!()
    };
    let ExprKind::Do(items) = &value.kind else {
        panic!()
    };
    // the n inside the second let's value is the first let's n
    let ExprKind::Let { value: v2, .. } = &items[1].kind else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &v2.kind else {
        panic!()
    };
    let syntax::ast::Arg::Positional(arg) = &args[0] else {
        panic!()
    };
    let ExprKind::Name { name, .. } = &arg.kind else {
        panic!()
    };
    let Res::Local(id) = c.res.name(name).unwrap().res else {
        panic!()
    };
    let ExprKind::Let {
        binder: syntax::ast::Binder::Name(first),
        ..
    } = &items[0].kind
    else {
        panic!()
    };
    assert_eq!(c.res.local(id).span, first.span);
}

#[test]
fn defaults_see_only_earlier_parameters() {
    // #defaults_see_earlier_parameters
    let c = check_main(&format!(
        "(define span = {{fn |start : u32 stop : u32 = (+ start 10_u32) -> u32| (- stop start)}})\n\
         (define bad1 = {{fn |x : u32 = y y : u32 = 1 -> u32| x}})\n\
         (define bad2 = {{fn |x : u32 = x -> u32| x}})\n{MAIN}"
    ));
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:2: error (name): y is not bound",
            "src/main.tsc:3: error (name): x is not bound",
        ],
    );
}

#[test]
fn top_level_names_are_unique() {
    // #unique_top_level_names, #reserved_names, #method_is_top_level
    let c = check_main(&format!(
        "(define MAX_SIZE : u32 = 10)\n\
         (define MAX_SIZE : u32 = 20)\n\
         (struct MAX_SIZE |n : u32|)\n\
         (define list = 1)\n\
         (define debug = 1)\n\
         (trait [Shape T] area : [T -> f64])\n\
         (define area = {{fn |r : f64 -> f64| r}})\n\
         (struct Pair |a : u32|)\n{MAIN}"
    ));
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:2: error (name): MAX_SIZE is already bound",
            "src/main.tsc:3: error (name): MAX_SIZE is already bound",
            "src/main.tsc:4: error (name): list is a built-in name (a built-in function)",
            "src/main.tsc:5: error (name): debug is a special form",
            "src/main.tsc:7: error (name): area is already bound, as Shape's method",
            "src/main.tsc:8: error (name): Pair is a built-in name (a built-in type)",
        ],
    );
}

#[test]
fn no_binding_takes_a_special_forms_name() {
    // #reserved_names, #builtin_special_forms
    let c = check_main(&format!(
        "(define t1 = (do (let print = \"hi\") ()))\n\
         (define t2 = (match 1 print => 1 _ => 2))\n\
         (define shout = {{fn |s : string -> Unit| (print s)}})\n{MAIN}"
    ));
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:1: error (name): print is a special form, and no binding may take its name",
            "src/main.tsc:2: error (name): print is a special form, and no binding may take its name",
        ],
    );
}

#[test]
fn a_traits_name_cannot_be_hidden() {
    // #shadowing, #trait_names
    let c = check_main(&format!(
        "(trait [Shape T] area : [T -> f64])\n\
         (define t1 = (do (let area = 2.0) area))\n\
         (define t2 = (do (let Shape = 2.0) Shape))\n{MAIN}"
    ));
    assert_reports(
        &c.reports,
        &["src/main.tsc:3: error (name): Shape is a trait, and a trait's name cannot be hidden"],
    );
}

/// What the items of the next two tests use.
const SHAPE: &str = "(trait [Shape T] area : [T -> u8])
(trait [Tt T] foo : [T -> T])
(struct P |n : u8 m : u8|)
";

/// The names that nothing may hide (`#shadowing`), each with why.
const NOT_HIDDEN: [(&str, &str); 4] = [
    ("Shape", "a trait, and a trait's name cannot be hidden"),
    ("Num", "a trait, and a trait's name cannot be hidden"),
    ("Lt", "a built-in bound, and its name cannot be hidden"),
    ("Le", "a built-in bound, and its name cannot be hidden"),
];

/// Checks items with each of these names in place of `XX`: how often each item
/// says that the name cannot be hidden, and its other reports.
fn assert_not_hidden(names: &[(&str, &str)], table: &[(&str, usize, &[&str])]) {
    for (name, why) in names {
        let put = |s: &&str| s.replace("XX", name);
        let items: Vec<String> = table.iter().map(|(item, ..)| put(item)).collect();
        for ((item, times, others), got) in table.iter().zip(reports_of_each(SHAPE, &items)) {
            let hidden = format!("(name): {name} is {why}");
            let (hides, rest): (Vec<_>, Vec<_>) = got.into_iter().partition(|r| *r == hidden);
            assert_eq!(hides.len(), *times, "{name}: {item}\n{}", rest.join("\n"));
            let others: Vec<String> = others.iter().map(put).collect();
            assert_eq!(rest, others, "{name}: {item}");
        }
    }
}

#[test]
fn no_binding_hides_a_trait_or_a_built_in_bound() {
    // #shadowing, #trait_names, #type_parameter_not_a_trait, #lt_le_built_in:
    // one report for the name, and none for its uses
    let one = [
        // let
        "(define a~ = (do (let XX = 1_u8) (+ XX XX)))",
        "(define a~ = (do (let XX : u8 = 1) 2))",
        "(define a~ = {fn |-> Unit| (if true (let XX : u8 = 1) ())})",
        "(define a~ = (do (let XX = {fn |x : u8 -> u8| x}) (XX 1)))",
        "(define a~ = (do (let XX = {fn [forall T] |x : T -> T| x}) (XX [u8] 1)))",
        "(define a~ = (do (let XX = 1_u8) (let g = {fn |y : u8 -> u8| (+ XX y)}) (g XX)))",
        // the parameters of a fn, a loop and a for, and a fn's own name
        "(define a~ = {fn |XX : u8 -> u8| XX}) (define b~ = (a~ XX = 1))",
        "(define a~ = {fn |XX : u8 = 1 y : u8 = XX -> u8| (+ XX y)})",
        "(define a~ = {fn |XX : [u8 -> u8] -> u8| (XX 1)})",
        "(define a~ = {fn |XX : P -> u8| XX.n})",
        "(define a~ = {fn |XX : P -> P| (P ..XX n = 1)})",
        "(define a~ = {fn |XX : u8 -> u8| (match 1_u8 ^XX => 1 _ => 2)})",
        "(define a~ = {fn XX |n : u8 -> u8| (if (== n 0_u8) n (XX 0))})",
        "(define a~ = (loop |XX : u8 = 1 -> u8| (if (== XX 3_u8) XX (recur XX = 3))))",
        "(define a~ = {fn |-> Unit| (for |XX : u8 = 1| (< XX 3_u8) (recur (+ XX 1_u8)) ())})",
        "(trait [Aa~ T] aa~ = {fn |XX : T -> T| XX})",
        "(impl [Tt P] foo = {fn |XX : P -> P| XX})",
        // the name before @
        "(define a~ = (match 1_u8 XX @ _ => XX))",
        "(define a~ = (match 1_u8 XX @ _ if (== XX 1_u8) => XX _ => 2_u8))",
        "(define a~ = (match (list 1 2) (list XX @ 1 _) => XX _ => 2))",
        "(define a~ = (match (Option.Some 1_u8) XX @ (Option.Some n) => n _ => 2_u8))",
        // type parameters
        "(define a~ = {fn [forall XX] |x : XX -> XX| x}) (define b~ = (a~ [u8] 1))",
        "(define a~ = {fn |f : [[forall XX] XX -> XX] -> u8| (f 1_u8)})",
        "(struct [S~ XX] |x : XX|) (define a~ = (S~ x = 1_u8)) (define b~ : u8 = a~.x)",
        "(enum [E~ XX] A |x : XX| B) (define a~ = (E~.A x = 1_u8))",
        "(type [L~ XX] = [List XX]) (define a~ : [L~ u8] = (list 1_u8))",
        "(trait [Aa~ XX] aa~ : [XX -> u8]) (impl [Aa~ u8] aa~ = {fn |x : u8 -> u8| x})",
        "(trait [Aa~ XX O] given XX aa~ : [XX -> O])",
        "(impl [forall XX] [Tt [List XX]] foo = {fn |x : [List XX] -> [List XX]| x})",
        // value parameters
        "(define a~ = {fn [forall (XX : usize)] |x : [Array u8 XX] -> usize| (value_of [XX])})",
        "(define a~ = {fn |f : [[forall (XX : usize)] [Array u8 XX] -> u8] -> u8| 1})",
        "(struct [S~ (XX : usize)] |x : [Array u8 XX]|)",
        "(enum [E~ (XX : usize)] A |x : [Array u8 XX]| B)",
        "(type [L~ (XX : usize)] = [Array u8 XX]) (define a~ : [L~ 1] = (array 1_u8))",
        "(trait [Aa~ T (XX : usize)] aa~ : [T -> [Array u8 XX]])",
        "(impl [forall (XX : usize)] [Tt [Array u8 XX]] foo = {fn |x : [Array u8 XX] -> [Array u8 XX]| x})",
        // a field, which is a parameter of the constructor and of the defaults
        // after it (#struct_constructor)
        "(struct S~ |XX : u8 y : u8 = XX|) (define a~ = (S~.XX (S~ XX = 1)))",
        "(enum E~ A |XX : u8| B) (define a~ = (E~.A XX = 1))",
    ];
    assert_not_hidden(&NOT_HIDDEN, &one.map(|item| (item, 1, &[][..])));
    let table: [(&str, usize, &[&str]); 6] = [
        // a variant is not top-level
        (
            "(enum E~ XX B) (define a~ = (match (E~.XX) (E~.XX) => 1 _ => 2))",
            0,
            &[],
        ),
        // one for each place that takes the name
        (
            "(define a~ = (do (let XX = 1_u8) (let XX = 2_u8) XX))",
            2,
            &[],
        ),
        (
            "(enum E~ A |XX : u8| B |XX : u8|) (define a~ = (E~.A XX = 1)) (define b~ = a~.XX)",
            2,
            &[],
        ),
        (
            "(define a~ = {fn [forall XX XX] |x : XX -> XX| x})",
            2,
            &["(type): XX is already a type parameter here"],
        ),
        // another mistake keeps its report
        (
            "(define a~ = {fn |XX : u8 -> u8| nope})",
            1,
            &["(name): nope is not bound"],
        ),
        (
            "(define a~ = {fn [forall XX] |x : XX -> u8| x})",
            1,
            &["(type_mismatch): expected a u8 for the fn's output, found a XX"],
        ),
    ];
    assert_not_hidden(&NOT_HIDDEN, &table);
    // a name is a trait's only where the trait is in scope; Lt is so everywhere
    let geo = "(export Shape S)\n(trait [Shape T] area : [T -> u8])\n(struct S |Lt : u8|)\n";
    let main = "(mod lib::geo)\n(define a = {fn |Shape : geo::S -> u8| Shape.Lt})\n";
    let t = typed_files(&[("main", &format!("{main}{MAIN}")), ("lib::geo", geo)]);
    let lt = NOT_HIDDEN[2].1;
    assert_eq!(
        t.reports,
        [format!("src/lib/geo.tsc:3: error (name): Lt is {lt}")]
    );
}

#[test]
fn a_bound_means_the_trait_that_a_parameter_would_hide() {
    // #shadowing, #type_parameter_not_a_trait, #bounds, #supertraits, #impls: the
    // parameter has the one report, and the bound still holds
    let (traits, bounds) = NOT_HIDDEN.split_at(2);
    let of_a_trait = [
        "(define a~ = {fn [forall XX with [XX XX]] |x : XX -> XX| x})",
        "(define a~ = {fn [forall T XX with [XX T]] |x : T y : XX -> T| x})",
        "(define a~ = {fn [forall XX] |x : XX -> XX| (do (let g = {fn [forall T with [XX T]] |y : T -> T| y}) x)})",
        "(define a~ = {fn |f : [[forall XX with [XX XX]] XX -> XX] -> u8| 1})",
        "(type [L~ XX] = [[forall T with [XX T]] T XX -> u8])",
        "(trait [Aa~ XX] with [XX XX] aa~ : [XX -> u8])",
        "(impl [forall XX with [XX XX]] [Tt [List XX]] foo = {fn |x : [List XX] -> [List XX]| x})",
    ];
    assert_not_hidden(traits, &of_a_trait.map(|item| (item, 1, &[][..])));
    let of_shape = [
        "(define a~ = {fn [forall XX with [XX XX]] |x : XX -> u8| (area x)})",
        "(impl [forall XX] [XX [List XX]] area = {fn |x : [List XX] -> u8| 1})",
    ];
    assert_not_hidden(&traits[..1], &of_shape.map(|item| (item, 1, &[][..])));
    let of_num = ["(define a~ = {fn [forall XX with [XX XX]] |x : XX -> XX| (+ x x)})"];
    assert_not_hidden(&traits[1..], &of_num.map(|item| (item, 1, &[][..])));
    let of_a_bound = [
        "(define a~ = {fn [forall XX (N : usize) with [XX 1 N]] |x : [Array XX N] -> usize| (value_of [(- N 1)])})",
        "(define a~ = {fn [forall (XX : usize) with [XX 1 XX]] |x : [Array u8 XX] -> usize| (value_of [(- XX 1)])})",
        "(define a~ = {fn [forall (XX : usize) with [Lt 0 XX]] |x : [Array u8 XX] -> usize| (value_of [(- XX 1)])})",
        "(define a~ = {fn [forall XX] |x : XX -> XX| (do (let g = {fn [forall (M : usize) with [XX 1 M]] |y : [Array u8 M] -> usize| (value_of [(- M 1)])}) x)})",
        "(define a~ = {fn |f : [[forall (XX : usize) with [XX 1 XX]] [Array u8 XX] -> [Array u8 (- XX 1)]] -> u8| 1})",
        "(type [L~ (XX : usize)] = [[forall (M : usize) with [XX M XX]] [Array u8 M] -> u8])",
        "(trait [Aa~ T (XX : usize)] with [XX 1 XX] aa~ : [T -> [Array u8 XX]])",
        "(impl [forall (XX : usize) with [XX 1 XX]] [Tt [Array u8 XX]] foo = {fn |x : [Array u8 XX] -> [Array u8 XX]| x})",
    ];
    assert_not_hidden(bounds, &of_a_bound.map(|item| (item, 1, &[][..])));

    // another mistake keeps its report
    let table: [(&str, usize, &[&str]); 4] = [
        (
            "(define a~ = {fn [forall XX with [XX XX]] |x : XX -> XX| x})",
            1,
            &["(type): XX takes two type arguments"],
        ),
        (
            "(impl [forall XX] [XX [List XX]])",
            1,
            &["(impl): XX is built in; a program writes no impl of it"],
        ),
        (
            "(define a~ = {fn [forall (XX : usize) with [XX 4 XX]] |x : [Array u8 XX] -> u8| 1}) (define b~ = (a~ (array 1_u8)))",
            1,
            &["(impl): [XX 4 1] does not hold"],
        ),
        (
            "(define a~ = (match 1_u8 XX @ ^XX => 1 _ => 2))",
            1,
            &["(type): XX is a built-in bound, not a value"],
        ),
    ];
    assert_not_hidden(bounds, &table);
    let table: [(&str, usize, &[&str]); 2] = [
        (
            "(define a~ = {fn [forall XX with [Nope XX]] |x : XX -> XX| x})",
            1,
            &["(name): Nope is not bound"],
        ),
        // a parameter with any other name is no trait
        (
            "(define a~ = {fn [forall T U with [U T]] |x : T y : U -> T| x})",
            0,
            &["(type): U is not a trait"],
        ),
    ];
    assert_not_hidden(&NOT_HIDDEN, &table);
}

#[test]
fn patterns_bind_compare_and_pin() {
    // #identifier_binds, #unpinned_name, #unique_pattern_names,
    // #pin_needs_binding, #pin_compares
    let c = check_main(&format!(
        "(define LUCKY : i32 = 7)\n\
         (define t1 = (match 7 LUCKY => \"lucky\" _ => \"plain\"))\n\
         (define t2 = (do (let target : i32 = 3) (match 5 target => \"hit\" _ => \"miss\")))\n\
         (define t3 = (match (list 1 1) (list x x) => \"same\" _ => \"different\"))\n\
         (define t4 = (match 5 ^missing => 1 _ => 0))\n\
         (define t5 = (do (let limit : i32 = 3) (match (Option.Some [i32] value = 3) (Option.Some value = ^limit) => 1 _ => 0)))\n{MAIN}"
    ));
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:4: error (name): x is bound twice in one pattern",
            "src/main.tsc:5: error (name): missing is not bound",
        ],
    );
    // LUCKY compares, so it is a mention; target binds a new name.
    let lucky = c.res.define(check::ModuleId(0), "LUCKY").unwrap();
    let t1 = c.res.define(check::ModuleId(0), "t1").unwrap();
    assert_eq!(
        c.res.mentions[&check::resolve::Owner::Item(t1)],
        vec![lucky]
    );
    assert!(
        c.res
            .locals
            .iter()
            .filter(|l| l.name == "target")
            .map(|l| l.kind)
            .eq([LocalKind::Let, LocalKind::Pattern])
    );
}

#[test]
fn no_name_in_a_pattern_is_one_the_pattern_binds() {
    // #arm_bindings, #pin_needs_binding: before the binding or after it, at
    // any depth, pinned, with a field or an index, or as a constructor's name
    let some = "(Option.Some (list 1 2))";
    for (subject, pattern) in [
        ("1", "z @ ^z"),
        ("1", "z @ y @ ^z"),
        ("1", "z @ z.x"),
        ("(list 1 2)", "(list z ^z)"),
        ("(list 1 2)", "(list ^z z)"),
        ("(list 1 2)", "(list z .. ^z)"),
        ("(list 1 2)", "z @ (list ^z.0 _)"),
        ("(list 1 2)", "z @ (list 1 z.0)"),
        ("(list 1 2)", "(list z (z 1))"),
        ("(array 1 2)", "(array z ^z)"),
        ("(box 1)", "(box z @ ^z)"),
        ("(box 1)", "z @ (box ^z)"),
        (some, "(Option.Some z @ (list _ ^z))"),
        (some, "(Option.Some value = (list z ^z))"),
        ("(Pair 1 2)", "(Pair z ^z)"),
    ] {
        let c = check_main(&format!(
            "(define t = (match {subject} {pattern} => 1 _ => 2))\n{MAIN}"
        ));
        assert_reports(
            &c.reports,
            &["src/main.tsc:1: error (name): z is not bound"],
        );
        // an outer z is the one named, and the guard and the value still see
        // the pattern's own
        let c = check_main(&format!(
            "(define t = (do (let z = 1) (match {subject} {pattern} if (f z) => z _ => 2)))\n\
             (define f = {{fn |_ : i32 -> bool| true}})\n{MAIN}"
        ));
        assert_reports(&c.reports, &[]);
        let uses = |kind: LocalKind| {
            c.res
                .names
                .values()
                .filter_map(|n| match n.res {
                    Res::Local(l) => Some(c.res.local(l)),
                    _ => None,
                })
                .filter(|l| l.name == "z" && l.kind == kind)
                .count()
        };
        assert_eq!(
            (uses(LocalKind::Let), uses(LocalKind::Pattern)),
            (1, 2),
            "{pattern}"
        );
    }
    // the arms do not see each other's names, and a name bound twice has the
    // report that it had
    let c = check_main(&format!(
        "(define t1 = (match 1 z if (== z 2) => z ^z => 1 _ => 2))\n\
         (define t2 = (match (list 1 2) (list z z) => 1 z @ (list z ..) => 2 _ => 3))\n{MAIN}"
    ));
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:1: error (name): z is not bound",
            "src/main.tsc:2: error (name): z is bound twice in one pattern",
            "src/main.tsc:2: error (name): z is bound twice in one pattern",
        ],
    );
    // a top-level z is outside the pattern too, so t needs it
    let c = check_main(&format!(
        "(define t = (match 1 z @ ^z => 1 _ => 2))\n(define z = 5)\n{MAIN}"
    ));
    assert_reports(&c.reports, &[]);
    let [t, z] = ["t", "z"].map(|n| c.res.define(check::ModuleId(0), n).unwrap());
    assert_eq!(c.res.mentions[&check::resolve::Owner::Item(t)], vec![z]);
}

#[test]
fn variants_and_type_parameters() {
    // #enum_construction, #option_result_variants, #generic_types,
    // #forall_list
    let c = check_main(&format!(
        "(enum Shape Round Oval |stretch : f64|)\n\
         (define r = (Shape.Round))\n\
         (define s = (Shape.Square))\n\
         (define n = (Option.Nothing [i32]))\n\
         (struct [Box2 T] |item : T|)\n\
         (define id = {{fn [forall T] |x : T -> T| x}})\n\
         (define bad : U = 1)\n{MAIN}"
    ));
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:3: error (name): Shape has no variant Square",
            "src/main.tsc:4: error (name): Option has no variant Nothing",
            "src/main.tsc:7: error (name): U is not bound",
        ],
    );
}

#[test]
fn a_header_with_no_parameters_leaves_its_uses_quiet() {
    // #type_header, #trait_header: which parameters were meant is not known,
    // so a mention of the type or trait has no report, whatever it gives, and
    // nor has a type in its own body that may be one of them
    let header = |line: usize| {
        format!(
            "src/main.tsc:{line}: error (syntax): a header in [ ] declares one or more parameters"
        )
    };
    let quiet = [
        "(struct [S] |a : T b : [Option T] c : [Array u8 (+ N 1)] d : [Array T N] e : usize = (value_of [N])|)
(define s = (S a = 1_u8 b = (Option.None [u8]) c = (array 1) d = (array 1)))
(define q = {fn |xs : [Array u8 2] s : [S u8 2] -> u8| (at [0] xs)})
(define r = (S [u8] a = 1))
(define f = {fn |s : S -> u8| s.a})
(define g = {fn |s : [S] -> u8| (S.a s)})
(define h = {fn |s : [S u8] -> u8| (S.a [u8] s)})
(define i = (+ (f s) (h r)))
(define j = {fn |_ : Unit -> u8| (match s (S a = v) => v)})
(define k = {fn |x : u8 -> u8| (match x S => 1 _ => 2)})",
        "(enum [E] A |v : T| B)
(define a = (E.A v = 1))
(define b : [E u8] = (E.B [u8]))
(define c : E = (E.B))
(define d = {fn |e : [E] -> u8| (match e (E.A v = v) => v E.B => 0)})
(define e = (d a))",
        "(type [L] = [List T])
(define a : [L u8] = (list [u8]))
(define b : L = a)
(define c : [L] = a)",
        "(trait [Pad] with [PartialEq T]
    pad : [T -> u8]
    two = {fn |x : T -> u8| (pad x)}
    size = {fn |x : T -> usize| (value_of [M])})
(impl [Pad u8] pad = {fn |x : u8 -> u8| x})
(impl [Pad] pad = {fn |x : u8 -> u8| x})
(define a = (pad 1_u8))
(define b = (pad [u8] 1))
(define c = {fn [forall T with [Pad T]] |x : T -> u8| (pad x)})
(define d = {fn [forall T with [Pad]] |x : T -> u8| (pad x)})
(define e = (+ (c 1_u8) (d 1_u8)))
(define g = {fn [forall T (M : usize) U with [Pad T M U]] |x : T -> [Array U M]| (pad x)})
(define h = (len (g 1_u8)))
(define i : [u8 -> [Array u8 2]] = g)
(define j = {fn |x : u8 -> u8| (match x pad => 1 _ => 2)})
(trait [Sub T] with [Pad T] sub : [T -> u8])
(impl [Sub u8] sub = {fn |x : u8 -> u8| (pad x)})
(define f = (sub 1_u8))",
    ];
    for text in quiet {
        assert_reports(&common::typed(text).reports, &[&header(1)]);
    }
    // an error of its own stays
    let t = common::typed(
        "(struct [S] |a : [Lst T] b : u8 = zz|)
(define s = (S a = yy))",
    );
    assert_reports(
        &t.reports,
        &[
            &header(1),
            "src/main.tsc:1: error (name): Lst is not bound",
            "src/main.tsc:1: error (name): zz is not bound",
            "src/main.tsc:2: error (name): yy is not bound",
        ],
    );
}

#[test]
fn what_follows_from_an_unbound_name_in_a_type_is_quiet() {
    // #forall_bounds, #unsettled_type_parameter: a bound with an error may
    // settle what the call leaves out
    let t = common::typed(
        "(trait [Two T U] given T two : [T -> U])
(define a = {fn |xs : [Array u8 M] -> usize| (len xs)})
(define b = {fn [forall T (M : usize) with [Nope T M]] |x : T -> usize| (value_of [M])})
(define c = (b 1_u8))
(define d = {fn [forall T U with [Two T]] |x : T y : [Option U] -> [Option U]| y})
(define e = (d 1_u8 (Option.None [u8])))
(define f = {fn [forall T U with [Two T]] |x : T -> [List U]| (list [U])})
(define g = (f 1_u8))
(define h : [u8 -> [List u8]] = f)
(define i = {fn [forall T U with [two T]] |x : T -> [List U]| (list [U])})
(define j = (i 1_u8))
(impl [forall T with [Nope T]] [Two [List T] T] two = {fn |x : [List T] -> T| (panic \"\")})
(define k = (two (list 1_u8)))
(define l : u8 = e)
(define m = {fn |g : [[forall U with [Two U U]] U -> u8] -> u8| 1})
(define n = {fn [forall U with [Nope U]] |u : U -> u8| 1})
(define o = (m n))
(define p = {fn |x : u8 -> usize| (value_of [Mx])})
(define q = {fn |x : u8 -> [-> usize]| value_of [Mx]})",
    );
    assert_reports(
        &t.reports,
        &[
            "src/main.tsc:2: error (name): M is not bound",
            "src/main.tsc:3: error (name): Nope is not bound",
            "src/main.tsc:12: error (name): Nope is not bound",
            "src/main.tsc:16: error (name): Nope is not bound",
            "src/main.tsc:18: error (name): Mx is not bound",
            "src/main.tsc:19: error (name): Mx is not bound",
            "src/main.tsc:5: error (type): Two takes two type arguments",
            "src/main.tsc:7: error (type): Two takes two type arguments",
            "src/main.tsc:10: error (type): two is not a trait",
            "src/main.tsc:14: error (type_mismatch): expected a u8 for the define's annotation, found an [Option u8]",
        ],
    );
}

#[test]
fn impl_entries_name_the_traits_methods() {
    // #impl_entries
    let c = check_main(&format!(
        "(struct Circle |r : f64|)\n\
         (trait [Curved T] bend : [T -> f64])\n\
         (impl [Curved Circle]\n\
             bend = {{fn |c : Circle -> f64| (/ 1.0 c.r)}}\n\
             twist = {{fn |c : Circle -> f64| c.r}})\n{MAIN}"
    ));
    assert_reports(
        &c.reports,
        &["src/main.tsc:5: error (name): twist is not a method of Curved"],
    );
}

#[test]
fn the_entry_module_defines_main() {
    // #main_type, #entry_module
    let c = check(&[
        ("main", "(define x = 1)\n"),
        ("lib::util", "(define main = {fn |-> Unit| ()})\n"),
    ]);
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:1: error (name): the entry module does not define main",
            "src/lib/util.tsc:1: error (name): only the entry module may define main",
        ],
    );
}

#[test]
fn a_top_level_expression_is_an_error() {
    let c = check_main(&format!("(+ 1 2)\n{MAIN}"));
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:1: error (syntax): an expression cannot stand at the top level of a module; use define",
        ],
    );
}

const CIRCLE: &str = "(struct Circle |r : f64|)\n\
(enum Shape Round Oval |stretch : f64|)\n\
(define area = {fn |c : Circle -> f64| (* 3.14 (* c.r c.r))})\n\
(define helper = {fn |x : f64 -> f64| x})\n\
(export Circle Shape)\n\
(export area)\n\
(export area)\n\
(export total)\n\
(trait [Curved T] bend : [T -> f64])\n\
(impl [Curved Circle] bend = {fn |c : Circle -> f64| (/ 1.0 c.r)})\n\
(export Curved)\n\
(export bend)\n\
(trait [Secret T] reveal : [T -> f64])\n";

#[test]
fn exports_and_prefixes() {
    // #export_anywhere, #export_once, #exportable_names,
    // #export_includes_parts, #private_by_default, #prefix_qualified_access,
    // #default_prefix, #suffix_prefix, #prefix_not_value,
    // #prefix_name_clashes
    let c = check(&[
        (
            "main",
            "(mod geometry::shapes::circle)\n\
             (mod shapes::square = geometry::shapes::square)\n\
             (define main = {fn |-> Unit| (do\n\
                 (circle::area (circle::Circle r = 2.0))\n\
                 (circle::Shape.Round)\n\
                 (circle::bend (circle::Circle r = 2.0))\n\
                 (shapes::square::side 3.0)\n\
                 (circle::helper 1.0)\n\
                 (circle::reveal (circle::Circle r = 2.0))\n\
                 (circle::total)\n\
                 (nowhere::x)\n\
                 ())})\n\
             (define circle = 1.0)\n\
             (define f = circle)\n",
        ),
        ("geometry::shapes::circle", CIRCLE),
        (
            "geometry::shapes::square",
            "(define side = {fn |x : f64 -> f64| x})\n(export side)\n",
        ),
    ]);
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:13: error (name): circle is already a prefix",
            "src/geometry/shapes/circle.tsc:7: error (name): area is already exported",
            "src/geometry/shapes/circle.tsc:8: error (name): total is not defined in this module",
            "src/geometry/shapes/circle.tsc:12: error (name): bend is a method; export its trait, Curved",
            "src/main.tsc:8: error (name): helper is not exported",
            "src/main.tsc:9: error (name): reveal is not exported",
            "src/main.tsc:10: error (name): geometry::shapes::circle has no total",
            "src/main.tsc:11: error (name): nowhere is not a prefix; no mod form binds it",
            "src/main.tsc:14: error (name): circle is a prefix, not a value; write circle::name",
        ],
    );
}

#[test]
fn a_prefix_has_no_built_in_name() {
    // #prefix_name_clashes, #unique_top_level_names, #reserved_names: a name
    // of the prelude too. A longer prefix is another name (#suffix_prefix),
    // and a variant's or a field's name is free. A use of a refused prefix has
    // no report, and the other rules for a mod form still hold for it.
    let main = "(mod geo::Num)
(mod geo::scale)
(mod Shl = geo::Shl)
(mod geo::List)
(mod geo::Option)
(mod geo::head)
(mod geo::list)
(mod geo::Lt)
(mod geo::debug)
(mod ui::scale)
(mod lib::pow = lib::pow)
(mod geo::Le = geo::Le)
(mod geo::Some)
(mod geo::first)
(mod len)
(define main = {fn |-> Unit| ()})
(define uses = (list Num::go scale::go Shl::go List::go Option::go head::go list::go Lt::go
    debug::go lib::pow::go geo::Le::go Some::go first::go))
";
    let lib = "(define go : u8 = 1)\n(export go)\n";
    let mut files = vec![
        ("main", main),
        ("ui::scale", ""),
        ("lib::pow", lib),
        ("len", lib),
    ];
    files.extend(
        [
            "geo::Num",
            "geo::scale",
            "geo::Shl",
            "geo::List",
            "geo::Option",
            "geo::head",
            "geo::list",
            "geo::Lt",
            "geo::debug",
            "geo::Le",
            "geo::Some",
            "geo::first",
        ]
        .map(|path| (path, lib)),
    );
    assert_reports(
        &check(&files).reports,
        &[
            "src/main.tsc:1: error (name): Num is already bound, in the prelude; write (mod geo::Num = geo::Num)",
            "src/main.tsc:2: error (name): scale is already bound, as Scale's method in the prelude; write (mod geo::scale = geo::scale)",
            "src/main.tsc:3: error (name): Shl is already bound, in the prelude; write (mod geo::Shl = geo::Shl)",
            "src/main.tsc:4: error (name): List is a built-in name (a built-in type); write (mod geo::List = geo::List)",
            "src/main.tsc:5: error (name): Option is a built-in name (a built-in type); write (mod geo::Option = geo::Option)",
            "src/main.tsc:6: error (name): head is a built-in name (a built-in function); write (mod geo::head = geo::head)",
            "src/main.tsc:7: error (name): list is a built-in name (a built-in function); write (mod geo::list = geo::list)",
            "src/main.tsc:8: error (name): Lt is a built-in name (a built-in bound); write (mod geo::Lt = geo::Lt)",
            "src/main.tsc:9: error (name): debug is a special form; write (mod geo::debug = geo::debug)",
            "src/main.tsc:10: error (name): scale is already bound, as Scale's method in the prelude; write (mod ui::scale = ui::scale)",
            "src/main.tsc:15: error (name): len is already bound, as Len's method in the prelude",
            "src/main.tsc:15: error (module): len is a sibling at the root; only the entry module may sit there",
        ],
    );
}

#[test]
fn the_advice_for_a_refused_prefix_is_a_free_one() {
    // #prefix_name_clashes, #suffix_prefix: the shortest that no mod form
    // before it binds
    let files = [
        (
            "main",
            "(mod geo::scale = b::geo::scale)
(mod a::geo::scale)
(mod a::geo::len)
(define main = {fn |-> Unit| ()})
",
        ),
        ("a::geo::scale", ""),
        ("b::geo::scale", ""),
        ("a::geo::len", ""),
    ];
    assert_reports(
        &check(&files).reports,
        &[
            "src/main.tsc:2: error (name): scale is already bound, as Scale's method in the prelude; write (mod a::geo::scale = a::geo::scale)",
            "src/main.tsc:3: error (name): len is already bound, as Len's method in the prelude; write (mod geo::len = a::geo::len)",
        ],
    );
}

#[test]
fn no_item_of_a_module_has_the_name_of_its_prefix() {
    // #prefix_name_clashes
    for item in [
        "(define fine = 1)",
        "(struct fine |n : u8|)",
        "(enum fine A B)",
        "(type fine = u8)",
        "(trait [fine T] zed : [T -> u8])",
        "(trait [Zed T] fine : [T -> u8])",
    ] {
        let main = format!("(mod geo::fine)\n{item}\n{MAIN}");
        assert_reports(
            &check(&[("main", &main), ("geo::fine", "")]).reports,
            &["src/main.tsc:2: error (name): fine is already a prefix"],
        );
    }
}

#[test]
fn mod_forms_follow_the_rules_between_modules() {
    // #suffix_prefix, #duplicate_imports, #internal_modules,
    // #nested_internal, #no_sibling_imports, #modules_in_directories
    let c = check(&[
        (
            "main",
            "(mod geometry::shapes)\n\
             (mod round = geometry::shapes)\n\
             (mod geometry::shapes)\n\
             (mod ui::shapes)\n\
             (mod geometry::internal::common)\n\
             (mod config)\n\
             (mod geometry::a::internal::b::internal::c)\n\
             (define main = {fn |-> Unit| ()})\n",
        ),
        (
            "geometry::shapes",
            "(mod geometry::internal::common)\n(mod geometry::vectors)\n",
        ),
        ("ui::shapes", ""),
        ("geometry::internal::common", ""),
        ("config", ""),
        ("geometry::vectors", ""),
        ("geometry::a::internal::b::internal::c", ""),
    ]);
    assert_reports(
        &c.reports,
        &[
            "src/main.tsc:2: error (module): round is not a suffix of the path geometry::shapes",
            "src/main.tsc:3: error (module): geometry::shapes is already imported",
            "src/main.tsc:4: error (module): shapes is already bound, as a prefix",
            "src/main.tsc:5: error (module): geometry::internal::common is internal to geometry/; only modules under it may import it",
            "src/main.tsc:6: error (module): config is a sibling at the root; only the entry module may sit there",
            "src/main.tsc:7: error (module): geometry::a::internal::b::internal::c is internal to geometry/a/; only modules under it may import it",
            "src/geometry/shapes.tsc:2: error (module): vectors is a sibling, in the same directory",
        ],
    );
}

#[test]
fn nested_internal_applies_to_each() {
    // #nested_internal
    let c = check(&[
        ("main", MAIN),
        (
            "geometry::a::internal::x",
            "(mod geometry::a::internal::b::internal::c)\n",
        ),
        ("geometry::a::internal::b::internal::c", ""),
    ]);
    assert_reports(
        &c.reports,
        &[
            "src/geometry/a/internal/x.tsc:1: error (module): geometry::a::internal::b::internal::c is internal to geometry/a/internal/b/; only modules under it may import it",
        ],
    );
}

#[test]
fn an_import_cycle_names_every_module() {
    // #import_cycles
    let c = check(&[
        (
            "main",
            "(mod render::draw)\n(define main = {fn |-> Unit| ()})\n",
        ),
        ("render::draw", "(mod geometry::shapes)\n"),
        ("geometry::shapes", "(mod render::draw)\n"),
    ]);
    assert_reports(
        &c.reports,
        &[
            "src/geometry/shapes.tsc:1: error (module): cycle render::draw -> geometry::shapes -> render::draw",
        ],
    );
}
