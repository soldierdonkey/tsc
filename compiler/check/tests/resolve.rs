//! Name resolution: the spec's examples under `#bindings_and_scope`,
//! `#patterns`, `#mod`, `#module_visibility` and `#export`, each test
//! naming the ids it checks.

mod common;

use check::resolve::{LocalKind, Res};
use common::{MAIN, check, check_main};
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
