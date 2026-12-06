//! The dependency pass: the cycles under `#define_dependencies`, the
//! orders of `#define_order_walk` and `#define_evaluation_order`, and the
//! defines a doc example evaluates (`#example_define_order`).

mod common;

use check::resolve::{ItemKind, Owner};
use check::{ItemId, ModuleId};
use common::{MAIN, check, check_main};

/// A report line's file and line, and its cycle as a list of names.
fn cycle_report(report: &str) -> (String, Vec<String>) {
    let (place, message) = report
        .split_once(": error (cycle): cycle ")
        .unwrap_or_else(|| panic!("not a cycle report: {report}"));
    (
        place.to_string(),
        message.split(" -> ").map(str::to_string).collect(),
    )
}

/// Whether two cycles, first name repeated last, are the same up to
/// where they start. Which define a cycle's message starts from is part of
/// a report's wording, which is open (`#open_error_categories`).
fn same_cycle(a: &[String], b: &[&str]) -> bool {
    let a = &a[..a.len() - 1];
    let b = &b[..b.len() - 1];
    a.len() == b.len() && (0..a.len()).any(|k| (0..a.len()).all(|i| a[(i + k) % a.len()] == b[i]))
}

fn assert_one_cycle(reports: &[String], line: &str, cycle: &[&str]) {
    assert_eq!(reports.len(), 1, "{reports:?}");
    let (place, got) = cycle_report(&reports[0]);
    assert_eq!(place, line);
    assert!(same_cycle(&got, cycle), "{got:?} is not {cycle:?}");
}

#[test]
fn a_cycle_of_values_is_an_error() {
    // #define_dependencies: the spec gives P -> Q -> P on Q's line
    let c = check_main(&format!(
        "(define P : u32 = Q)\n(define Q : u32 = P)\n{MAIN}"
    ));
    assert_one_cycle(&c.reports, "src/main.tsc:2", &["P", "Q", "P"]);
}

#[test]
fn a_cycle_through_a_call_is_an_error() {
    // #define_dependencies
    let c = check_main(&format!(
        "(define get_r = {{fn |-> u32| R}})\n\
         (define S : u32 = (get_r))\n\
         (define R : u32 = (+ S 1_u32))\n{MAIN}"
    ));
    assert_eq!(
        c.reports,
        ["src/main.tsc:3: error (cycle): cycle R -> S -> get_r -> R"]
    );
}

#[test]
fn a_branch_that_never_runs_still_counts() {
    // #define_dependencies
    let c = check_main(&format!(
        "(define pick = {{fn |b : bool -> u32| (if b PICKED 0_u32)}})\n\
         (define PICKED : u32 = (pick false))\n{MAIN}"
    ));
    assert_eq!(
        c.reports,
        ["src/main.tsc:2: error (cycle): cycle PICKED -> pick -> PICKED"]
    );
}

#[test]
fn a_define_that_reads_itself_is_a_cycle() {
    // #define_dependencies
    let c = check_main(&format!("(define X : u32 = (+ X 1_u32))\n{MAIN}"));
    assert_eq!(c.reports, ["src/main.tsc:1: error (cycle): cycle X -> X"]);
}

#[test]
fn functions_that_call_each_other_are_no_cycle() {
    // #no_hidden_cycles
    let c = check_main(&format!(
        "(define is_even = {{fn |n : u32 -> bool| (if (== n 0_u32) true (is_odd (- n 1_u32)))}})\n\
         (define is_odd = {{fn |n : u32 -> bool| (if (== n 0_u32) false (is_even (- n 1_u32)))}})\n\
         (define EVEN : bool = (is_even 4_u32))\n{MAIN}"
    ));
    assert_eq!(c.reports, Vec::<String>::new());
    assert_eq!(c.order(), ["is_odd", "is_even", "EVEN", "main"]);
}

#[test]
fn a_field_default_is_followed_through_its_constructor() {
    // #define_dependencies, #field_defaults
    let c = check_main(&format!(
        "(struct Config |size : u32 = DEFAULT|)\n\
         (define DEFAULT : u32 = (do (let c = (Config)) c.size))\n{MAIN}"
    ));
    assert_eq!(
        c.reports,
        ["src/main.tsc:2: error (cycle): cycle DEFAULT -> Config -> DEFAULT"]
    );
}

#[test]
fn every_define_runs_before_main() {
    // #define_evaluation_order, #define_side_effects
    let c = check_main(
        "(define banner : string = (do (print \"starting\") \"hi\"))\n\
         (define unused : u32 = (do (print \"unused\") 1_u32))\n\
         (define main = {fn |-> Unit| (print banner)})\n",
    );
    assert_eq!(c.reports, Vec::<String>::new());
    assert_eq!(c.order(), ["banner", "unused", "main"]);
}

#[test]
fn a_use_runs_just_before_its_define() {
    // #define_order_walk: prints b, a, then c
    let c = check_main(
        "(define a : u32 = (do (print \"a\") b))\n\
         (define c : u32 = (do (print \"c\") 0_u32))\n\
         (define b : u32 = (do (print \"b\") 1_u32))\n\
         (define main = {fn |-> Unit| ()})\n",
    );
    assert_eq!(c.reports, Vec::<String>::new());
    assert_eq!(c.order(), ["b", "a", "c", "main"]);
}

#[test]
fn uses_are_taken_in_file_order() {
    // #define_order_walk: prints b, c, then a
    let c = check_main(
        "(define a : u32 = (do (print \"a\") (+ c b)))\n\
         (define b : u32 = (do (print \"b\") 1_u32))\n\
         (define c : u32 = (do (print \"c\") 2_u32))\n\
         (define main = {fn |-> Unit| ()})\n",
    );
    assert_eq!(c.reports, Vec::<String>::new());
    assert_eq!(c.order(), ["b", "c", "a", "main"]);
}

#[test]
fn a_use_through_a_function_body_has_a_place() {
    // #define_order_walk: a calls f, whose body reads c; b is before c
    let c = check_main(
        "(define a : u32 = (+ (f) d))\n\
         (define b : u32 = 1_u32)\n\
         (define c : u32 = 2_u32)\n\
         (define d : u32 = 3_u32)\n\
         (define f = {fn |-> u32| c})\n\
         (define main = {fn |-> Unit| ()})\n",
    );
    assert_eq!(c.reports, Vec::<String>::new());
    assert_eq!(c.order(), ["c", "d", "f", "a", "b", "main"]);
}

#[test]
fn modules_are_taken_after_their_imports() {
    // #define_order_walk: in the order of their mod forms, each after the
    // modules it imports
    let c = check(&[
        (
            "main",
            "(mod app::ui)\n(mod lib::core)\n(define m : u32 = 1_u32)\n(define main = {fn |-> Unit| ()})\n",
        ),
        ("app::ui", "(mod lib::core)\n(define u : u32 = core::k)\n"),
        ("lib::core", "(define k : u32 = 2_u32)\n(export k)\n"),
    ]);
    assert_eq!(c.reports, Vec::<String>::new());
    let order: Vec<String> = c
        .deps
        .module_order
        .iter()
        .map(|m| c.project.modules[m.0 as usize].path.join("::"))
        .collect();
    assert_eq!(order, ["std::prelude", "lib::core", "app::ui", "main"]);
    assert_eq!(c.order(), ["k", "u", "m", "main"]);
}

#[test]
fn an_example_evaluates_only_what_it_uses() {
    // #example_define_order: in the program's order, b before a
    let c = check_main(
        "(define a : u32 = (do (print \"a\") b))\n\
         (define c : u32 = (do (print \"c\") 0_u32))\n\
         (define b : u32 = (do (print \"b\") 1_u32))\n\
         (define main = {fn |-> Unit| ()})\n",
    );
    let a = c.res.define(ModuleId(0), "a").unwrap();
    let names = |ids: Vec<ItemId>| -> Vec<String> {
        ids.into_iter()
            .map(|d| c.res.item(d).name.clone())
            .collect()
    };
    assert_eq!(names(c.deps.order_for(&[Owner::Item(a)])), ["b", "a"]);
    let cc = c.res.define(ModuleId(0), "c").unwrap();
    assert_eq!(names(c.deps.order_for(&[Owner::Item(cc)])), ["c"]);
}

#[test]
fn a_method_call_is_followed_only_once_the_type_pass_adds_it() {
    // #method_dependencies: no edge from name resolution; the type pass
    // adds the entry of the impl lookup found
    let mut c = check_main(&format!(
        "(trait [Grow T] grow : [T -> T])\n\
         (struct V |x : f64|)\n\
         (define ORIGIN : V = (V x = 0.0))\n\
         (define SHIFTED : V = (grow ORIGIN))\n\
         (impl [Grow V] grow = {{fn |v : V -> V| SHIFTED}})\n{MAIN}"
    ));
    assert_eq!(c.reports, Vec::<String>::new());
    let shifted = c.res.define(ModuleId(0), "SHIFTED").unwrap();
    let imp = (0..c.res.items.len())
        .map(|i| ItemId(i as u32))
        .find(|&i| c.res.item(i).kind == ItemKind::Impl && c.res.item(i).module == ModuleId(0))
        .unwrap();
    c.deps
        .add_use(Owner::Item(shifted), Owner::ImplEntry(imp, 0));
    let cycles: Vec<String> = c
        .deps
        .check(&c.res)
        .iter()
        .map(|d| d.render(&c.project.sources))
        .collect();
    assert_eq!(
        cycles,
        ["src/main.tsc:4: error (cycle): cycle SHIFTED -> grow -> SHIFTED"]
    );
}
