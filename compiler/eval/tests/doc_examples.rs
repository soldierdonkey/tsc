//! Doc examples (`#doc_examples`): every doc example of the five example
//! programs passes, and the spec's examples under `#doc_examples` pass or
//! fail as the spec states.

mod common;

use std::path::{Path, PathBuf};

use eval::TestReport;
use syntax::ast::ItemKind;
use syntax::examples::{OutcomeKind, read_examples};
use syntax::{Project, load_project};

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// Runs every doc example of a project; debug's output is dropped.
fn test(project: &Project) -> TestReport {
    eval::with_stack(|| eval::test_project(project, false, &mut std::io::sink()))
}

/// Runs the doc examples of one module held in memory.
fn test_text(text: &str) -> TestReport {
    test(&common::project(&[("main", text)]))
}

#[test]
fn the_preludes_examples_pass() {
    // #prelude_module: the prelude's own doc examples
    let project = common::project(&[("main", "(define main = {fn |-> Unit| ()})\n")]);
    let report = eval::with_stack(|| eval::test_project(&project, true, &mut std::io::sink()));
    assert_eq!(report.failed(), 0, "{}", report.render());
    assert_eq!(report.passed(), 167, "{}", report.render());
}

#[test]
fn every_prelude_trait_has_an_example() {
    // in the trait's own doc or a method's
    let project = common::project(&[("main", "(define main = {fn |-> Unit| ()})\n")]);
    let prelude = project
        .modules
        .iter()
        .find(|m| syntax::prelude::is_prelude(&m.path))
        .expect("the prelude");
    let examples = read_examples(prelude, &project.sources.file(prelude.file).text);
    // an example that states no result passes whatever the prelude does
    for ex in &examples {
        let checked = ex.outcomes.iter().any(|o| {
            matches!(
                o.kind,
                OutcomeKind::Returns(_) | OutcomeKind::Prints(_) | OutcomeKind::Panics(_)
            )
        });
        assert!(checked, "line {}: no outcome", ex.lines.start + 1);
    }
    let mut traits = 0;
    for item in &prelude.items {
        let ItemKind::Trait {
            header, entries, ..
        } = &item.kind
        else {
            continue;
        };
        traits += 1;
        let documented = std::iter::once(&item.docs)
            .chain(entries.iter().map(|e| &e.docs))
            .flat_map(|d| &d.doc)
            .any(|c| examples.iter().any(|ex| ex.entry == c.span));
        assert!(documented, "{} has no doc example", header.name.name);
    }
    assert!(traits > 0, "the prelude has no trait");
}

#[test]
fn the_example_programs_pass() {
    for (name, count) in [
        ("fizzbuzz", 3),
        ("summing_a_list", 2),
        ("shapes", 4),
        ("parsing_with_result", 4),
        ("functions_as_values", 4),
    ] {
        let project = load_project(&examples_dir().join(name)).expect(name);
        assert!(!project.has_errors(), "{name}");
        let report = test(&project);
        assert_eq!(report.failed(), 0, "{name}:\n{}", report.render());
        assert_eq!(report.passed(), count, "{name}:\n{}", report.render());
    }
}

/// The spec's examples under `#doc_examples` and `#function_docs`, whose
/// docs the interpreter can read.
const SPEC_DOCS: &str = r#";: The first few primes.
;: example main:
;:   (get FIRST_PRIMES 0)  ; returns: (Option.Some [i32] value = 2)
(define FIRST_PRIMES = (list 2 3 5))
;: Returns the first item of a list, or a fallback when the list is empty.
;: type T: the type of the items
;: param xs: the list to read
;: param fallback: what to return when xs is empty
;: returns: the item at index 0, or fallback
;: example main:
;:   (head_or [i32] (list 4 5 6) 0)  ; returns: 4
;: example main:
;:   (head_or [i32] (list [i32]) 0)  ; returns: 0
(define head_or = {fn [forall T] |xs : [List T] fallback : T -> T|
    (match (get xs 0)
        (Option.Some value = first) => first
        (Option.None)               => fallback)})
;: Adds two u32s.
;: param 1: the first number
;: param 2: the second number
;: returns: their sum
;: example main:
;:   (sum_u32 2 3)  ; returns: 5
(define sum_u32 = + [u32])
;: Returns n factorial.
;: param n: the number to take the factorial of
;: returns: the product of 1 to n, or 1 when n is 0
;: example main:
;:   (factorial 5)  ; returns: 120
(define factorial = {fn fact |n : u64 -> u64|
    (if (== n 0_u64) 1 (* n (fact (- n 1_u64))))})
;: Prints a greeting.
;: returns: ()
;: example main:
;:   (main)  ; prints: hello
(define main = {fn |-> Unit| (print "hello")})
;: Applies a function to a number twice.
;: param f: given a number, returns the next one
;: param n: the starting number
;: returns: f applied to f applied to n
;: example main:
;:   (apply_twice {fn |x : u32 -> u32| (+ x 1_u32)} 0)  ; returns: 2
(define apply_twice = {fn |f : [u32 -> u32] n : u32 -> u32| (f (f n))})
;: Returns the larger of two numbers.
;: param a: one number
;: param b: the other number
;: returns: whichever of a and b is larger, or a when they are equal
;: example main:
;:   (larger 2 7)  ; returns: 7
;: example main:
;:   (larger 2 "7")  ; error: type_mismatch, b is an i32, not a string
(define larger = {fn |a : i32 b : i32 -> i32| (if (>= a b) a b)})
;: Prints the numbers from n down to 1, one per line.
;: param n: the number to start from
;: returns: ()
;: example main:
;:   (countdown 3)  ; prints: 3
;:                  ;       : 2
;:                  ;       : 1
;: example main:
;:   (let start : u32 = 2)
;:
;:   (countdown start)  ; prints: 2
;:                      ;       : 1
;:   (countdown 0)  ; returns: ()
;: example:
;:   (define again = {fn |n : u32 -> Unit| (do (countdown n) (countdown n))})
;:   (define main = {fn |-> Unit| (again 1)})  ; prints: 1
;:                                             ;       : 1
(define countdown = {fn |n : u32 -> Unit|
    (for |i : u32 = n| (> i 0_u32) (recur i = (- i 1_u32))
        (print (to_string i)))})
;: Returns the first item of a list.
;: type T: the type of the items
;: param xs: the list to read
;: returns: the first item of xs
;: panics: when xs is empty
;: example main:
;:   (front [i32] (list 7 8))  ; returns: 7
;: example main:
;:   (front [i32] (list [i32]))  ; panics: explicit, the list is empty
(define front = {fn [forall T] |xs : [List T] -> T|
    (match (get xs 0)
        (Option.Some value = x) => x
        (Option.None)           => (panic "the list is empty"))})
;: Returns n plus one.
;: param n: the number
;: returns: one more than n
;: example main:
;:   (inc 1)  ; returns: 2
;: example main:
;:   (let a : u32 = (inc "one"))  ; error: type_mismatch, "one" is a string
;:   (inc (inc a 2))              ; error: arity, inc takes one argument
(define inc = {fn |n : u32 -> u32| (+ n 1_u32)})
;: Returns n plus two.
;: param n: the number
;: returns: two more than n
;: example main:
;:   (inc_twice "one")
(define inc_twice = {fn |n : u32 -> u32| (+ n 2_u32)})
;: Doubles a number.
;: param n: the number to double
;: returns: n times 2
;: example main:
;:   (double 4)  ; returns: 9
(define double = {fn |n : u32 -> u32| (* n 2_u32)})
;: Halves a number, rounding down.
;: param n: the number to halve
;: returns: n divided by 2
;: example main:
;:   (halve 4)  ; returns: 2
;:   (halve 5)  ; returns: 2
(define halve = {fn |n : u32 -> u32| (/ n 2_u32)})
;: Squares a number.
;: param n: the number to square
;: returns: n times n
;: example main:
;:   ; a square of side 4
;:   (squared 4)
;:   ; returns: 16
(define squared = {fn |n : u32 -> u32| (* n n)})
;: Prints the start-up banner.
;: returns: ()
;: example main compile:
;:   (show_banner)  ; type: Unit
(define show_banner = {fn |-> Unit| (print "welcome")})
;: Prints the closing banner.
;: returns: ()
;: example main compile:
;:   (hide_banner)  ; prints: goodbye
(define hide_banner = {fn |-> Unit| (print "goodbye")})
"#;

/// The line of the first line of `text` that contains `what`, 1-based.
fn line_of(what: &str) -> usize {
    SPEC_DOCS
        .lines()
        .position(|l| l.contains(what))
        .expect(what)
        + 1
}

#[test]
fn the_spec_examples_pass_or_fail_as_stated() {
    // #doc_examples, #example_kinds, #outcome_words, #outcome_placement,
    // #errors_stated, #example_checking, #prints_check, #type_outcomes
    let report = test_text(SPEC_DOCS);
    let failing: Vec<usize> = report
        .examples
        .iter()
        .filter(|e| !e.passed())
        .map(|e| e.failures.len())
        .collect();
    assert_eq!(report.passed(), 17, "{}", report.render());
    assert_eq!(failing.len(), 5, "{}", report.render());
    let text = report.render();
    // inc_twice: an error no error: states (#errors_stated)
    assert!(
        text.contains(&format!(
            "src/main.tsc:{}: error (type_mismatch)",
            line_of("(inc_twice \"one\")")
        )),
        "{text}"
    );
    // double: builds, but returns 8, not 9 (#failed_example_report)
    assert!(
        text.contains(&format!(
            "src/main.tsc:{}: returns:\n--- left\n+++ right\n-9\n+8\n",
            line_of("(double 4)")
        )),
        "{text}"
    );
    // halve: returns: on an item that is not the last (#outcome_placement)
    assert!(
        text.contains(&format!(
            "src/main.tsc:{}: error (doc): returns: may only be on the last item",
            line_of("(halve 4)")
        )),
        "{text}"
    );
    // squared: an outcome on a line of its own (#outcome_words)
    assert!(
        text.contains(&format!(
            "src/main.tsc:{}: error (doc): returns: states nothing on a line of its own",
            line_of("; returns: 16")
        )),
        "{text}"
    );
    // hide_banner: an example that never runs cannot check prints:
    assert!(
        text.contains(&format!(
            "src/main.tsc:{}: error (doc): prints: cannot be checked",
            line_of("(hide_banner)")
        )),
        "{text}"
    );
    assert!(text.ends_with("17 passed, 5 failed\n"), "{text}");
}

/// The report of the doc examples of one module held in memory.
fn report(text: &str) -> String {
    test_text(text).render()
}

const ONE: &str = "(define uno = {fn |-> u32| 1})\n(define main = {fn |-> Unit| ()})\n";

#[test]
fn outputs_values_and_panics_are_checked() {
    // #prints_check: every line, in order
    let r = report(&format!(
        ";: Prints.\n;: example main:\n;:   (print \"a\")  ; prints: b\n{ONE}"
    ));
    assert_eq!(
        r,
        "src/main.tsc:3: prints:\n--- left\n+++ right\n-b\n+a\n0 passed, 1 failed\n"
    );
    // a panic that no panics: states, at the line of the item
    let r = report(&format!(
        ";: Panics.\n;: example main:\n;:   (uno)\n;:   (panic \"no\")\n{ONE}"
    ));
    assert!(
        r.starts_with(
            "src/main.tsc:4: the example stopped with a panic no panics: states\n\
             src/main.tsc:4: panic (explicit): no\n"
        ),
        "{r}"
    );
    // panics: of the wrong kind, and one that never comes
    let r = report(&format!(
        ";: Panics.\n;: example main:\n;:   (/ 1 0)  ; panics: explicit\n\
         ;: example main:\n;:   (uno)  ; panics: explicit\n{ONE}"
    ));
    assert!(r.contains("src/main.tsc:3: panics: explicit, but\nsrc/main.tsc:3: panic (division_by_zero): division by zero\n"), "{r}");
    assert!(
        r.contains("src/main.tsc:5: panics: explicit, but the example ended without a panic\n"),
        "{r}"
    );
    assert!(r.ends_with("0 passed, 2 failed\n"), "{r}");
    // returns: compares tokens, so spaces do not count
    let r = report(&format!(
        ";: Lists.\n;: example main:\n;:   (list (uno) 2_u32)  ; returns: (list  1 2 )\n{ONE}"
    ));
    assert_eq!(r, "1 passed, 0 failed\n");
    // #example_fn_path: a closure in an example's main
    let r = report(&format!(
        ";: Closes.\n;: example main:\n;:   {{fn |n : u8 -> u8| n}}  ; returns: <fn main::main::fn.0 [u8 -> u8]>\n{ONE}"
    ));
    assert_eq!(r, "1 passed, 0 failed\n");
    // #generic_fn_text: one that captured a generic fn
    let r = report(&format!(
        ";: Closes.\n;: example main:\n;:   (let id = {{fn [forall T] |x : T -> T| x}})\n;:   {{fn |n : u8 -> u8| (id [u8] n)}}  ; returns: <fn main::main::fn.1 [u8 -> u8] |id = <fn main::main::fn.0 [[forall T] T -> T]>|>\n{ONE}"
    ));
    assert_eq!(r, "1 passed, 0 failed\n");
}

#[test]
fn an_outcome_on_a_line_of_its_own_fails_the_example() {
    // #outcome_words: whether or not the outcome is right, and whether or
    // not the example runs
    for (entry, code, outcome) in [
        ("example main:", "(uno)", "returns: 5"),
        ("example main:", "(uno)", "returns: 1"),
        ("example main:", "(uno)", "type: u32"),
        ("example main:", "(print \"a\")", "prints: b"),
        ("example main:", "(uno)", "error: arity"),
        ("example main:", "(uno)", "warning: debug_use"),
        ("example main:", "(uno)", "panics: explicit"),
        ("example main compile:", "(uno)", "type: string"),
        (
            "example:",
            "(define main = {fn |-> Unit| (print \"a\")})",
            "prints: b",
        ),
        ("example compile:", "(define dos = (uno))", "type: string"),
    ] {
        // however many semicolons start the comment (#comment_levels)
        for semis in [";", ";;"] {
            let r = report(&format!(
                ";: Ones.\n;: {entry}\n;:   {code}\n;:   {semis} {outcome}\n{ONE}"
            ));
            let word = outcome.split(' ').next().unwrap();
            assert_eq!(
                r,
                format!(
                    "src/main.tsc:4: error (doc): {word} states nothing on a line of its own; \
                     put it at the end of the item's line\n0 passed, 1 failed\n"
                )
            );
        }
    }
    // an ordinary comment does not, even one that looks like name : T
    let r = report(&format!(
        ";: Ones.\n;: example main:\n;:   ; note : see below\n;:   (uno)  ; returns: 1\n{ONE}"
    ));
    assert_eq!(r, "1 passed, 0 failed\n");
}

#[test]
fn an_outcome_after_several_semicolons_is_checked() {
    // #comment_levels: as after one semicolon
    for semis in [";", ";;", ";;;"] {
        let r = report(&format!(
            ";: Ones.\n;: example main:\n;:   (uno)  {semis} returns: 5\n\
             ;: example main:\n;:   (uno)  {semis} returns: 1\n{ONE}"
        ));
        assert_eq!(
            r,
            "src/main.tsc:3: returns:\n--- left\n+++ right\n-5\n+1\n1 passed, 1 failed\n"
        );
    }
}

#[test]
fn types_and_errors_are_checked() {
    // #type_outcomes: an alias and its expansion are the same type
    let items = "(type Grid = [List [List u8]])\n(define grid : Grid = (list [[List u8]]))\n";
    let r = report(&format!(
        ";: Grids.\n;: example main:\n;:   grid  ; type: Grid\n\
         ;: example main:\n;:   grid  ; type: [List [List u8]]\n\
         ;: example main:\n;:   (let g = grid)  ; g : Grid\n;:   g  ; type: u8\n\
         {items}{ONE}"
    ));
    assert_eq!(
        r,
        "src/main.tsc:8: error (doc): type: u8: the item is a [List [List u8]]\n2 passed, 1 failed\n"
    );
    // #generic_function_type: what each type parameter takes is compared too
    let r = report(&format!(
        ";: Ones.\n;: example:\n\
         ;:   (define g = {{fn [forall T] |x : u8 -> u8| x}})  ; g : [[forall (N : usize)] u8 -> u8]\n\
         ;: example:\n\
         ;:   (define g = {{fn [forall T] |x : u8 -> u8| x}})  ; g : [[forall U] u8 -> u8]\n\
         {ONE}"
    ));
    assert_eq!(
        r,
        "src/main.tsc:3: error (doc): name : T [[forall (N : usize)] u8 -> u8]: the item is a [[forall T] u8 -> u8]\n1 passed, 1 failed\n"
    );
    // and so is the list that each belongs to, where one is a copy of another
    let r = report(&format!(
        "(type [P X] = [[forall T] T X -> u8])\n;: Ones.\n;: example:\n\
         ;:   (define g = {{fn |k : [P [P u8]] -> u8| 1}})  ; g : [[[forall A] A [[forall B] A u8 -> u8] -> u8] -> u8]\n\
         ;: example:\n\
         ;:   (define g = {{fn |k : [P [P u8]] -> u8| 1}})  ; g : [[[forall A] A [[forall B] B u8 -> u8] -> u8] -> u8]\n\
         {ONE}"
    ));
    assert_eq!(
        r,
        "src/main.tsc:4: error (doc): name : T [[[forall A] A [[forall B] A u8 -> u8] -> u8] -> u8]: the item is a [[[forall T] T [[forall T] T u8 -> u8] -> u8] -> u8]\n1 passed, 1 failed\n"
    );
    // #errors_stated: an error: that does not happen fails
    let r = report(&format!(
        ";: Ones.\n;: example main:\n;:   (uno)  ; error: arity\n{ONE}"
    ));
    assert_eq!(
        r,
        "src/main.tsc:3: error (doc): error: arity does not happen on this line\n0 passed, 1 failed\n"
    );
    // warning: is left unchecked, and the report says so
    let r = report(&format!(
        ";: Ones.\n;: example main:\n;:   (debug (uno))  ; warning: debug_use\n{ONE}"
    ));
    assert_eq!(
        r,
        "src/main.tsc:3: warning: is not checked: the interpreter runs no lints\n1 passed, 0 failed\n"
    );
}

#[test]
fn examples_evaluate_only_the_defines_they_use() {
    // #example_define_order: a define's side effects reach no prints:, and
    // the defines the example does not use are never evaluated
    let text = ";: Two.\n;: example main:\n;:   (print (to_string TWO))  ; prints: 2\n\
        (define TWO = (do (print \"making two\") 2_u32))\n\
        (define BROKEN : u32 = (panic \"never evaluated\"))\n\
        (define main = {fn |-> Unit| ()})\n";
    assert_eq!(report(text), "1 passed, 0 failed\n");
    // a used define that panics fails the example before its first line
    let text = ";: Broken.\n;: example main:\n;:   BROKEN\n\
        (define BROKEN : u32 = (panic \"broken\"))\n\
        (define main = {fn |-> Unit| ()})\n";
    let r = report(text);
    assert!(
        r.starts_with("src/main.tsc:2: a define this example uses failed before its first line\nsrc/main.tsc:4: panic (explicit): broken\n"),
        "{r}"
    );
}

#[test]
fn examples_in_other_modules_and_of_every_kind() {
    // #example_scope, #module_doc_contents, #doc_in_place: an example: may
    // define its own main in a module that is not the entry module, and an
    // example main: does not hide the module's own main
    let shapes = ";:: Shapes.\n\
;:: example main:\n\
;::   (area (Square side = 2.0))  ; returns: 4.0\n\
;: A square.\n\
(struct Square |\n\
    ;: Its side.\n\
    ;: example:\n\
    ;:   (define main = {fn |-> Unit| (print (to_string (area (Square side = 3.0))))})  ; prints: 9.0\n\
    side : f64|)\n\
;: Returns the area.\n\
;: param s: the square\n\
;: returns: its area\n\
;: example compile:\n\
;:   (define helper = {fn |-> f64| (area (Square side = 1.0))})  ; helper : [-> f64]\n\
(define area = {fn |s : Square -> f64| (* s.side s.side)})\n\
(export Square area)\n";
    let main = "(mod geometry::shapes)\n\
        ;: Runs.\n;: returns: ()\n;: example main:\n;:   (main)  ; prints: 1.0\n\
        (define main = {fn |-> Unit| (print (to_string (shapes::area (shapes::Square side = 1.0))))})\n";
    let project = common::project(&[("main", main), ("geometry::shapes", shapes)]);
    assert!(!project.has_errors(), "{:?}", project.diagnostics);
    let report = test(&project);
    assert_eq!(report.render(), "4 passed, 0 failed\n");
    // the same report, with a value that differs, names the module's file
    let wrong = shapes.replace("; returns: 4.0", "; returns: 4.5");
    let project = common::project(&[("main", main), ("geometry::shapes", &wrong)]);
    let r = test(&project).render();
    assert!(
        r.starts_with("src/geometry/shapes.tsc:3: returns:\n--- left\n+++ right\n-4.5\n+4.0\n"),
        "{r}"
    );
}

/// A struct whose Canonical impl reduces it (`#canonical_of`), and main.
const RATIO: &str = "(struct Ratio |num : i32 den : i32|)
(define half = {fn |r : Ratio -> Ratio| (Ratio num = (/ r.num 2) den = (/ r.den 2))})
(impl [Canonical Ratio] canonical = {fn |r : Ratio -> string| (canonical_of (half r))})
(define main = {fn |-> Unit| ()})
";

#[test]
fn returns_uses_the_values_own_impl() {
    // #returns_as_text: the value's impl, or its parts', apart from spaces
    let r = report(&format!(
        ";:: Ratios.\n;:: example main:\n;::   (Ratio num = 2 den = 4)  ; returns: ( main::Ratio num=1 den = 2 )\n\
         ;:: example main:\n;::   (list (Ratio num = 2 den = 4))  ; returns: (list (main::Ratio num = 1 den = 2))\n\
         ;:: example main:\n;::   (Ratio num = 2 den = 4)  ; returns: (main::Ratio num = 2 den = 4)\n{RATIO}"
    ));
    assert_eq!(
        r,
        "src/main.tsc:7: returns:\n--- left\n+++ right\n-(main::Ratio num = 2 den = 4)\n\
         +(main::Ratio num = 1 den = 2)\n2 passed, 1 failed\n"
    );
}

#[test]
fn a_returns_evaluates_what_its_impl_reads() {
    // #text_dependencies, #example_define_order: only the impl reads NAME,
    // so an example with no returns: does not use it
    let items = "(struct Item |n : i32|)
(define NAME : string = (panic \"no name\"))
(impl [Canonical Item] canonical = {fn |i : Item -> string| NAME})
(define main = {fn |-> Unit| ()})
";
    let r = report(&format!(
        ";:: Items.\n;:: example main:\n;::   (Item n = 1)\n\
         ;:: example main:\n;::   (Item n = 1)  ; returns: x\n{items}"
    ));
    assert_eq!(
        r,
        "src/main.tsc:4: a define this example uses failed before its first line\n\
         src/main.tsc:7: panic (explicit): no name\n1 passed, 1 failed\n"
    );
    let r = report(&format!(
        ";:: Items.\n;:: example main:\n;::   (list (Item n = 1))  ; returns: (list in)\n{}",
        items.replace("(panic \"no name\")", "(+ \"i\" \"n\")")
    ));
    assert_eq!(r, "1 passed, 0 failed\n");
}

#[test]
fn an_impl_may_print_or_panic() {
    // #prints_check: what the impl prints for a returns: is no item's output.
    // #canonical_and_magic: a panic in it fails the example
    let items = "(struct Item |n : i32|)
(impl [Canonical Item] canonical = {fn |i : Item -> string| (do (print \"text\")
    (if (== i.n 0) (panic \"no text\") \"item\"))})
(define show = {fn |i : Item -> Item| (do (print \"shown\") i)})
(define main = {fn |-> Unit| ()})
";
    let r = report(&format!(
        ";:: Items.\n;:: example main:\n;::   (show (Item n = 1))  ; returns: item; prints: shown\n{items}"
    ));
    assert_eq!(r, "1 passed, 0 failed\n");
    let r = report(&format!(
        ";:: Items.\n;:: example main:\n;::   (Item n = 0)  ; returns: item\n\
         ;:: example main:\n;::   (debug (Item n = 0))\n\
         ;:: example main:\n;::   (debug (Item n = 0))  ; panics: explicit\n{items}"
    ));
    assert_eq!(
        r,
        "src/main.tsc:3: returns: the value cannot be written as text\n\
         src/main.tsc:10: panic (explicit): no text\n\
         src/main.tsc:5: the example stopped with a panic no panics: states\n\
         src/main.tsc:10: panic (explicit): no text\n1 passed, 2 failed\n"
    );
}

/// A struct Item whose Canonical impl returns the string literal `text`, on
/// the line after the docs, and main.
fn item(text: &str) -> String {
    format!(
        "(impl [Canonical Item] canonical = {{fn |i : Item -> string| {text}}})
(struct Item |n : i32|)
(define BAD : string = (canonical (Item n = 1)))
(define main = {{fn |-> Unit| ()}})
"
    )
}

/// The report of one `example main:` with the given lines, before
/// [`item`]'s code.
fn example(lines: &[&str], text: &str) -> String {
    let code: String = lines.iter().map(|l| format!(";::   {l}\n")).collect();
    report(&format!(
        ";:: Items.\n;:: example main:\n{code}{}",
        item(text)
    ))
}

#[test]
fn a_canonical_impls_text_is_checked() {
    // #canonical_text_checks: wherever a Canonical impl returns it
    let open = "\"(Couple 1 2\"";
    let error =
        "src/main.tsc:4: error (canonical_text): ( is never closed, in the text \"(Couple 1 2\"\n";
    let made = "src/main.tsc:3: the example made canonical text that fails its check\n";
    for line in [
        "(debug (Item n = 1))",
        "(debug (list (Item n = 1)))",
        "(canonical (Item n = 1))",
        "(canonical_of (list (Item n = 1)))",
        "(assert_eq (Item n = 1) (Item n = 1))",
    ] {
        let r = example(&[line], open);
        assert_eq!(r, format!("{made}{error}0 passed, 1 failed\n"), "{line}");
    }
    // a returns:, even one that states the same text
    for line in [
        "(Item n = 1)  ; returns: (Couple 1 2",
        "(list (Item n = 1))  ; returns: (list 1)",
    ] {
        assert_eq!(
            example(&[line], open),
            format!(
                "src/main.tsc:3: returns: the value cannot be written as text\n{error}0 passed, 1 failed\n"
            )
        );
    }
    // a define the example uses
    assert_eq!(
        example(&["BAD"], open),
        format!(
            "src/main.tsc:2: a define this example uses failed before its first line\n{error}0 passed, 1 failed\n"
        )
    );
    // it is no panic, so no panics: states it
    assert_eq!(
        example(&["(debug (Item n = 1))  ; panics: explicit"], open),
        format!("src/main.tsc:3: panics: explicit, but\n{error}0 passed, 1 failed\n")
    );
}

#[test]
fn a_returns_compares_the_string_canonical_gave() {
    // #canonical_call: the text of a string is one token, whose spaces count
    let text = "\"( a   1 )\"";
    let passed = example(
        &["(canonical (Item n = 1))  ; returns: \"( a   1 )\""],
        text,
    );
    assert_eq!(passed, "1 passed, 0 failed\n");
    let failed = example(&["(canonical (Item n = 1))  ; returns: \"(a 1)\""], text);
    assert!(failed.ends_with("0 passed, 1 failed\n"), "{failed}");
    // the text of an Item is laid out, so its spaces do not
    let passed = example(&["(Item n = 1)  ; returns: (a 1)"], text);
    assert_eq!(passed, "1 passed, 0 failed\n");
}

#[test]
fn each_failure_of_the_check_says_why() {
    // #canonical_text_checks: the text lexes, holds no comment, and closes
    // what it opens
    for (text, why) in [
        ("\"(a]\"", "expected ) to close the (, found ]"),
        ("\"a)\"", ") closes nothing"),
        ("\"<fn m::f [-> u8] |x = 1>\"", "| is never closed"),
        ("\"a ; b\"", "it holds a comment"),
        ("\"a, b\"", ", is not a token"),
    ] {
        let r = example(&["(debug (Item n = 1))"], text);
        assert!(
            r.contains(&format!(
                "src/main.tsc:4: error (canonical_text): {why}, in the text {text}\n"
            )),
            "{r}"
        );
    }
    // nothing else about the text is checked
    for text in ["\"\"", "\"1/2\"", "\"-> = x <fn\"", "\"[a] {b} |c|\""] {
        let r = example(&["(debug (Item n = 1))"], text);
        assert_eq!(r, "1 passed, 0 failed\n", "{text}");
    }
}

#[test]
fn an_examples_main_is_any_function() {
    // #example_kinds, #main_type: the example calls it, whatever its value is
    let with = |code: &str| {
        let r = report(&format!(
            ";: Says hi.\n;: returns: ()\n;: example:\n;:   {code}\n\
             (define hi = {{fn |-> Unit| (print \"hi\")}})\n\
             (define main = {{fn |-> Unit| ()}})\n"
        ));
        r.strip_prefix("src/main.tsc:4: ")
            .map(str::to_string)
            .unwrap_or(r)
    };
    for code in [
        "(define main = hi)  ; prints: hi",
        // #outcome_placement: about all that main does, its value included
        "(define main = {do (print \"a\") hi})  ; prints: a\n\
         ;:                                        ;       : hi",
        "(define main = {do (panic \"no\") hi})  ; panics: explicit",
        "(define main = (panic \"no\"))  ; panics: explicit",
        "(define main = 1)  ; error: type_mismatch",
        "(define main = {fn |x : u8 = 1 -> Unit| ()})  ; error: type_mismatch",
    ] {
        assert_eq!(with(code), "1 passed, 0 failed\n", "{code}");
    }
    let not = "error (type_mismatch): expected a [-> Unit] for main, found";
    for (code, want) in [
        (
            "(define main = hi)  ; prints: wrong",
            "prints:\n--- left\n+++ right\n-wrong\n+hi\n",
        ),
        (
            "(define main = hi)  ; panics: explicit",
            "panics: explicit, but the example ended without a panic\n",
        ),
        ("(define main = 1)", &format!("{not} an i32\n")),
        (
            "(define main = {fn |-> u8| 1})",
            &format!("{not} a [-> u8]\n"),
        ),
        (
            "(define main = {fn |x : u8 = 1 -> Unit| ()})  ; prints: 1",
            &format!("{not} a [u8 -> Unit]\n"),
        ),
    ] {
        assert_eq!(with(code), format!("{want}0 passed, 1 failed\n"), "{code}");
    }
}

#[test]
fn the_main_of_an_example_main_has_any_type() {
    // #example_kinds: its last item may have any type, in every module, and it
    // is not the module's own main
    let util = ";: One.\n;: example main:\n;:   ONE  ; returns: 1\n(define ONE = 1_u8)\n";
    let entry = "(define main = {fn |-> Unit| ()})\n";
    let project = common::project(&[
        ("main", &format!("(mod lib::util)\n{util}{entry}")),
        ("lib::util", &format!("(export ONE)\n{util}")),
    ]);
    assert_eq!(test(&project).render(), "2 passed, 0 failed\n");
    // a main that another module may not have (#entry_module) is an error of
    // the program, and is not what the example runs
    let project = common::project(&[
        ("main", &format!("(mod lib::util)\n{entry}")),
        (
            "lib::util",
            &format!("(export ONE)\n{util}(define main = 1)\n"),
        ),
    ]);
    assert_eq!(
        test(&project).render(),
        "src/lib/util.tsc:6: error (name): only the entry module may define main\n\
         1 passed, 0 failed\n"
    );
    // the entry module's own main is wrong, so is its program
    let r = report(&format!("{util}(define main = 1)\n"));
    assert_eq!(
        r,
        "src/main.tsc:5: error (type_mismatch): expected a [-> Unit] for main, found an i32\n\
         0 passed, 1 failed\n"
    );
}

#[test]
fn a_project_whose_text_is_wrong_fails_its_examples() {
    // #example_checking: an example is compiled with its module, so it fails
    // with an error in the module's text as it does with one in its types. It
    // is not run: this one crashed the interpreter
    let example = ";: example main:\n;:   (inc 1)  ; returns: 2\n";
    let main = "(define main = {fn |-> Unit| ()})\n";
    let wrong = "(define inc = {fn |x : u8 -> u8| (+ x ^two)})\n";
    let want = "error (syntax): expected a value, found ^\n0 passed, 1 failed\n";
    let r = report(&format!("{example}{wrong}{main}"));
    assert_eq!(r, format!("src/main.tsc:3: {want}"));
    // also in another module, as with any error there
    let inc = "(define inc = {fn |x : u8 -> u8| (+ x 1_u8)})\n";
    let project = common::project(&[
        ("main", &format!("(mod lib::util)\n{example}{inc}{main}")),
        ("lib::util", wrong),
    ]);
    assert_eq!(
        test(&project).render(),
        format!("src/lib/util.tsc:1: {want}")
    );
}

/// The report on a project, and whether nothing is wrong.
fn whole(modules: &[(&str, &str)]) -> (String, bool) {
    let r = test(&common::project(modules));
    (r.render(), r.ok())
}

/// A right define with an example, on lines 1 to 4, and a right main.
const UNO: &str =
    ";: One.\n;: example main:\n;:   (uno)  ; returns: 1\n(define uno = {fn |-> i32| 1})\n";
const MAIN: &str = "(define main = {fn |-> Unit| ()})\n";

#[test]
fn the_errors_of_a_project_with_no_examples_are_reported() {
    // #project_errors_tested: in the text, the names, the types and the cycles
    let text = "(define a = {fn |x : u8 -> u8| (+ x ^two)})\n\
                (define b = {fn |-> u8| nope})\n\
                (define c = {fn |-> u8| \"s\"})\n\
                (define d : u8 = e)\n(define e : u8 = d)\n";
    let errors = |file: &str| {
        format!(
            "{file}:1: error (syntax): expected a value, found ^\n\
             {file}:2: error (name): nope is not bound\n\
             {file}:3: error (type_mismatch): expected a u8 for the fn's output, found a string\n\
             {file}:5: error (cycle): cycle e -> d -> e\n\
             0 passed, 0 failed\n"
        )
    };
    let r = whole(&[("main", &format!("{text}{MAIN}"))]);
    assert_eq!(r, (errors("src/main.tsc"), false));
    // in a module that main uses
    let r = whole(&[
        ("main", &format!("(mod lib::util)\n{MAIN}")),
        ("lib::util", text),
    ]);
    assert_eq!(r, (errors("src/lib/util.tsc"), false));
    // a right one, and one with no main (Temporary choices)
    for text in [MAIN, "(define ONE = 1)\n"] {
        let r = whole(&[("main", text)]);
        assert_eq!(r, ("0 passed, 0 failed\n".into(), true));
    }
    assert_eq!(
        whole(&[("main", UNO)]),
        ("1 passed, 0 failed\n".into(), true)
    );
}

#[test]
fn an_error_that_passing_examples_hide_is_reported() {
    // #project_errors_tested. The module's main is not in the program of an
    // example: (#example_scope)
    let items = ";: One.\n;: example:\n\
                 ;:   (define main = {fn |-> Unit| (print \"1\")})  ; prints: 1\n\
                 (define uno = 1)\n";
    let r = whole(&[(
        "main",
        &format!("{items}(define main = {{fn |-> Unit| nope}})\n"),
    )]);
    let want = "src/main.tsc:5: error (name): nope is not bound\n1 passed, 0 failed\n";
    assert_eq!(r, (want.into(), false));
    // growth is looked for only in a program with no other error, and this
    // example states one
    let stated = UNO.replace("(uno)  ; returns: 1", "(uno 2)  ; error: arity");
    let r = whole(&[(
        "main",
        &format!(
            "{stated}(define g = {{fn [forall T] |x : T -> u8| (g (list x))}})\n\
             (define main = {{fn |-> Unit| (do (g 1) ())}})\n"
        ),
    )]);
    let want = "src/main.tsc:5: error (type): g calls itself at ever bigger types, which would \
                need infinitely many copies: T becomes [List T] here\n1 passed, 0 failed\n";
    assert_eq!(r, (want.into(), false));
    // the error that the example states is its own, not the project's
    let r = whole(&[("main", &format!("{stated}{MAIN}"))]);
    assert_eq!(r, ("1 passed, 0 failed\n".into(), true));
}

#[test]
fn an_error_that_an_example_shows_is_not_added_again() {
    // #project_errors_tested
    let bad = "(define bad = {fn |-> u8| nope})\n";
    let dos = UNO.replace("uno", "dos");
    let r = whole(&[("main", &format!("{UNO}{dos}{bad}{MAIN}"))]);
    let error = "src/main.tsc:9: error (name): nope is not bound\n";
    assert_eq!(r, (format!("{error}{error}0 passed, 2 failed\n"), false));
    // two errors with the same words on one line: the example: shows the one
    // that is not in main, so the other is added
    let items = ";: One.\n;: example:\n;:   (define two = 2)\n(define uno = 1)\n";
    let line = format!("{} (define main = {{fn |-> Unit| nope}})\n", bad.trim_end());
    let r = whole(&[("main", &format!("{items}{line}"))]);
    let error = "src/main.tsc:5: error (name): nope is not bound\n";
    assert_eq!(r, (format!("{error}{error}0 passed, 1 failed\n"), false));
}

#[test]
fn an_outcomes_type_has_no_extra_brackets() {
    // #no_bracketed_names, #outcome_words: a stated type is read as any other
    let text = |lines: &str| {
        format!(
            ";: Gives one.\n;: example main:\n{lines}(define uno = {{fn |-> u8| 1}})\n\
             (define dos = {{fn |-> [Array u8 2]| (array [u8] 1 2)}})\n\
             (define main = {{fn |-> Unit| ()}})\n"
        )
    };
    let name = "error (type): u8 takes no type arguments; write u8";
    let value = "error (type): the brackets around 2 add nothing; write 2";
    let array = "error (type): the brackets around [Array u8 2] add nothing; write [Array u8 2]";
    for (line, wrong) in [
        (";:   (uno)  ; type: [u8]\n", name),
        (";:   (uno)  ; type: [[u8]]\n", name),
        (";:   (let a = (uno))  ; a : [u8]\n", name),
        (";:   (let a : [u8] = (uno))  ; a : u8\n", name),
        (";:   (dos)  ; type: [Array u8 [2]]\n", value),
        (";:   (dos)  ; type: [[Array u8 2]]\n", array),
        (";:   (let a = (dos))  ; a : [[[Array u8 2]]]\n", array),
        (
            ";:   (let a : [[Array u8 2]] = (dos))  ; a : [Array u8 2]\n",
            array,
        ),
    ] {
        let report = test_text(&text(line)).render();
        assert_eq!(report.matches("error (").count(), 1, "{line}{report}");
        assert!(report.contains(wrong), "{line}{report}");
        assert!(report.ends_with("0 passed, 1 failed\n"), "{line}{report}");
    }
    for line in [
        ";:   (uno)  ; type: u8\n",
        ";:   (let a : [u8] = (uno))  ; error: type\n",
        ";:   (dos)  ; type: [Array u8 2]\n",
        ";:   (let a : [[Array u8 2]] = (dos))  ; error: type\n",
        ";:   (let a : [Array u8 [2]] = (dos))  ; error: type\n",
    ] {
        let report = test_text(&text(line));
        assert_eq!(
            (report.passed(), report.failed()),
            (1, 0),
            "{line}{}",
            report.render()
        );
    }
}

#[test]
fn an_error_in_an_examples_code_is_its_own() {
    // #errors_stated: an error in its text or in its values has one report,
    // which an error: may state
    let main = "(define main = {fn |-> Unit| ()})\n";
    let no_output = "(loop |i : u8 = 1| i)";
    let passes = "1 passed, 0 failed\n";
    for (code, want) in [
        (
            format!(";: example main:\n;:   {no_output}  ; error: syntax\n"),
            passes,
        ),
        (
            format!(";: example:\n;:   (define bad = {no_output})  ; error: syntax\n"),
            passes,
        ),
        (
            format!(";: example main:\n;:   {no_output}\n"),
            "src/main.tsc:2: error (syntax): the output type is required: write |... -> T|\n\
             0 passed, 1 failed\n",
        ),
        (
            ";: example main:\n;:   (debug Lt)  ; error: type\n".to_string(),
            passes,
        ),
        (
            ";: example main:\n;:   (match 1 ^list => 2 _ => 1)  ; returns: 2\n".to_string(),
            "src/main.tsc:2: error (name): list cannot be passed as a value; wrap it in a fn\n\
             0 passed, 1 failed\n",
        ),
    ] {
        assert_eq!(report(&format!("{code}{main}")), want, "{code}");
    }
}

#[test]
fn a_pin_of_a_name_its_own_pattern_binds_can_be_stated() {
    // #pin_needs_binding, #errors_stated: this one stopped `tsym test`
    let r = report(
        ";: example main:\n;:   (match 1 z @ ^z => 1 _ => 2)  ; error: name\n\
         (define single = 1)\n(define main = {fn |-> Unit| ()})\n",
    );
    assert_eq!(r, "1 passed, 0 failed\n");
}

#[test]
fn a_bare_variant_where_a_value_is_wanted_can_be_stated() {
    // #uncalled_variant, #errors_stated: with its type argument missing or not
    let stated = |variant: &str, category: &str| {
        let r = test_text(&format!(
            ";: example main:\n;:   (let a : [Option i32] = {variant})  ; error: {category}\n\
             (define main = {{fn |-> Unit| ()}})\n"
        ));
        assert_eq!(r.passed() + r.failed(), 1, "{}", r.render());
        r.passed() == 1
    };
    for variant in ["Option.None", "Option.None [i32]"] {
        assert!(stated(variant, "uncalled_variant"), "{variant}");
        assert!(!stated(variant, "type"), "{variant}");
    }
}
