//! Generic fns that call themselves at ever bigger types
//! (`#no_growing_recursion`). Each test names the ids it checks.
//!
//! Most of these programs would need infinitely many copies, so if the
//! check of them broke, compiling would not end. [`reports`] stops the whole
//! run then.

mod common;

use std::io::Write;
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::Duration;

use common::typed;

/// How long one program may take. Each needs well under a second.
const LIMIT: Duration = Duration::from_secs(10);

/// The reports of a program that may never finish compiling. Past the time
/// limit the whole test run fails: a panic would leave the thread running,
/// and taking memory. One program is checked at a time, so that no more than
/// one ever takes it.
fn reports(text: &str) -> Vec<String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let (send, receive) = mpsc::channel();
    let program = text.to_string();
    // the typed program holds `Rc`s, so only the reports leave the thread
    thread::spawn(move || send.send(typed(&program).reports));
    match receive.recv_timeout(LIMIT) {
        Ok(reports) => reports,
        Err(e) => {
            // not eprintln!, whose text the test harness would hold back and
            // lose at the exit
            let _ = writeln!(
                std::io::stderr(),
                "no answer ({e}) for this program:\n{text}"
            );
            std::process::exit(1);
        }
    }
}

/// One report of a fn that grows: its line, the fn, the parameter and what
/// the parameter becomes.
type Growth = (u32, &'static str, &'static str, &'static str);

fn assert_grows(text: &str, want: &[Growth]) {
    let want: Vec<String> = want
        .iter()
        .map(|(line, name, param, arg)| {
            format!(
                "src/main.tsc:{line}: error (type): {name} calls itself at ever bigger types, \
                 which would need infinitely many copies: {param} becomes {arg} here"
            )
        })
        .collect();
    assert_eq!(reports(text), want, "\n{text}");
}

#[test]
fn a_value_argument_that_grows() {
    // #no_growing_recursion, #recursive_groups: a value parameter inside an
    // expression is nested
    assert_grows(
        "(define g = {fn [forall (I : usize)] |-> Unit| (g [(+ I 1)])})
         (define main = {fn |-> Unit| (g [1])})",
        &[(1, "g", "I", "(+ 1 I)")],
    );
    // through generic lets inside each other
    assert_grows(
        "(define g = {fn [forall T (N : usize)] |x : T n : u32 -> u32| (do
             (let h = {fn [forall U] |u : U -> u32| (do
                 (let k = {fn [forall V] |v : V -> u32| (g [T] [(+ N 1)] x n)})
                 (k [U] u))})
             (if (== n 0_u32) 0 (h [T] x)))})
         (define main = {fn |-> Unit| (print (to_string (g [u8] [1] 1_u8 0_u32)))})",
        &[(3, "g", "N", "(+ 1 N)")],
    );
    assert_grows(
        "(define up = {fn [forall T (N : usize)] |x : T k : u8 -> u8| (do
             (let a = {fn [forall V] |v : V -> u8| (do
                 (let b = {fn [forall W] |w : W -> u8| (up [T] [(+ N N)] x 0_u8)})
                 (b [V] v))})
             (if (== k 0_u8) 0_u8 (a [T] x)))})
         (define main = {fn |-> Unit| (debug (up [u8] [1] 0 0))})",
        &[(3, "up", "N", "(+ N N)")],
    );
}

#[test]
fn growth_at_two_types() {
    // #no_growing_recursion: each copy asks for a type twice as big, or for
    // two more copies
    assert_grows(
        "(trait [Grow A] grow : [[forall U] A U -> Unit])
         (impl [Grow u8]
             grow = {fn [forall U] |a : u8 u : U -> Unit|
                 (if false (grow a {fn |x : U -> U| x}) ())})
         (define main = {fn |-> Unit| (grow 1_u8 2)})",
        &[(4, "grow", "U", "[U -> U]")],
    );
    assert_grows(
        "(define g = {fn [forall T] |x : T n : u32 -> u32| (if (== n 0_u32) 0
             (+ (g (list x) (- n 1_u32)) (g (box x) (- n 1_u32))))})
         (define main = {fn |-> Unit| (print (to_string (g [u8] 1 0_u32)))})",
        &[(2, "g", "T", "[List T]")],
    );
    assert_grows(
        "(define g = {fn [forall T] |x : T n : u32 -> u32| (do
             (let h = {fn [forall U] |u : U -> u32| (if (== n 0_u32) 0
                 (+ (g (list u) (- n 1_u32)) (g (box u) (- n 1_u32))))})
             (h [T] x))})
         (define main = {fn |-> Unit| (print (to_string (g [u8] 1 0_u32)))})",
        &[(3, "g", "T", "[List U]")],
    );
    for body in [
        "(do (let k = {fn [forall V] |v : V -> u32| (if (== n 0_u32) 0
             (+ (g (list v) (- n 1_u32)) (g (box v) (- n 1_u32))))}) (k [U] u))",
        "(do (let k = {fn [forall V] |v : V -> u32|
             (+ (g (list v) n) (g (box v) n))}) (if (== n 0_u32) 0 (k [U] u)))",
    ] {
        assert_grows(
            &format!(
                "(define g = {{fn [forall T] |x : T n : u32 -> u32| (do
                     (let h = {{fn [forall U] |u : U -> u32| {body}}})
                     (h [T] x))}})
                 (define main = {{fn |-> Unit| (print (to_string (g [u8] 1 0_u32)))}})"
            ),
            &[(3, "g", "T", "[List V]")],
        );
    }
}

#[test]
fn growth_is_an_error_where_it_is_written() {
    // #no_growing_recursion, #checked_once: main calls none of these
    assert_grows(
        "(define depth = {fn [forall T] |x : T n : u32 -> u32|
             (if (== n 0_u32) 0_u32 (depth (list x) (- n 1_u32)))})",
        &[(2, "depth", "T", "[List T]")],
    );
    assert_grows(
        "(trait [Grow A] grow : [A -> Unit])
         (impl [forall T] [Grow [List T]] grow = {fn |a : [List T] -> Unit| (grow (list a))})",
        &[(2, "grow", "T", "[List T]")],
    );
    // a trait's own body, whose parameters are the trait's
    assert_grows(
        "(trait [Nest A] base : [A -> u8]
             nest = {fn |a : A -> u8| (nest (list a))})
         (impl [forall T] [Nest [List T]] base = {fn |a : [List T] -> u8| 1})",
        &[(2, "nest", "A", "[List A]")],
    );
    // two groups, and a function used as a value
    assert_grows(
        "(define g = {fn [forall (I : usize)] |-> Unit| (g [(+ I 1)])})
         (define h = {fn [forall T] |x : T -> Unit| (do (let k = h [[List T]]) ())})",
        &[(1, "g", "I", "(+ 1 I)"), (2, "h", "T", "[List T]")],
    );
}

#[test]
fn growth_through_a_fns_own_name() {
    // #no_growing_recursion, #fn_name_per_call
    assert_grows(
        "(define f = {fn go [forall T] |x : T n : u32 -> u32|
             (if (== n 0_u32) 0 (go (list x) (- n 1_u32)))})
         (define main = {fn |-> Unit| (print (to_string (f [u8] 1 3_u32)))})",
        &[(2, "f", "T", "[List T]")],
    );
    assert_grows(
        "(trait [Grow A] grow : [[forall U] A U u32 -> Unit])
         (impl [Grow u8] grow = {fn go [forall U] |a : u8 u : U n : u32 -> Unit|
             (if (== n 0_u32) () (go a (list u) (- n 1_u32)))})
         (define main = {fn |-> Unit| (grow 1_u8 2 1_u32)})",
        &[(3, "grow", "U", "[List U]")],
    );
    assert_grows(
        "(define main = {fn |-> Unit| (do
             (let f = {fn go [forall T] |x : T n : u32 -> u32|
                 (if (== n 0_u32) 0 (go (list x) (- n 1_u32)))})
             (print (to_string (f [u8] 1 3_u32))))})",
        &[(3, "f", "T", "[List T]")],
    );
    // from a closure that another generic let calls
    assert_grows(
        "(define main = {fn |-> Unit| (do
             (let f = {fn [forall T] |x : T k : [u32 -> u32] -> u32| (k 1_u32)})
             (let g = {fn go [forall T] |x : T n : u32 -> u32| (if (== n 0_u32) 7
                 (f [T] x {fn |m : u32 -> u32| (go (list x) (- n m))}))})
             (print (to_string (g [u8] 1 3_u32))))})",
        &[(4, "g", "T", "[List T]")],
    );
    // an impl's output settles the argument (#bounds_settle_outputs)
    assert_grows(
        "(trait [Next A B] given A next : [A -> B])
         (impl [forall T] [Next [List T] [List [List T]]]
             next = {fn |a : [List T] -> [List [List T]]| (list a)})
         (define f = {fn go [forall A B with [Next A B]] |a : A n : u32 -> u32|
             (if (== n 0_u32) 0 (go (list a) (- n 1_u32)))})",
        &[(5, "f", "A", "[List A]")],
    );
    // with its type arguments written, and used as a value
    assert_grows(
        "(define main = {fn |-> Unit| (do
             (let f = {fn go [forall T] |x : T n : u32 -> u32|
                 (if (== n 0_u32) 0 (go [[List T]] (list x) (- n 1_u32)))})
             (print (to_string (f [u8] 1 3_u32))))})",
        &[(3, "f", "T", "[List T]")],
    );
    assert_grows(
        "(define f = {fn go [forall T] |x : T n : u32 -> u32| (if (== n 0_u32) 0 (do
             (let g = go [[List T]])
             (g (list x) (- n 1_u32))))})
         (define main = {fn |-> Unit| (print (to_string (f 1_u8 3_u32)))})",
        &[(2, "f", "T", "[List T]")],
    );
    // two that call each other by their own names are one group
    assert_grows(
        "(define main = {fn |-> Unit| (do
             (let f = {fn go [forall T] |x : T n : u32 -> u32| (do
                 (let g = {fn hop [forall U] |u : U m : u32 -> u32|
                     (if (== m 0_u32) 0 (if (== m 1_u32) (hop (box u) 0_u32) (go (list u) 0_u32)))})
                 (g x n))})
             (print (to_string (f [u8] 1 3_u32))))})",
        &[(4, "g", "U", "[Box U]")],
    );
    // two parameters that trade places do not grow
    for name in ["trade", "go"] {
        assert_grows(
            &format!(
                "(define trade = {{fn go [forall A B] |a : A b : B n : u32 -> u32|
                     (if (== n 0_u32) 0 ({name} b a (- n 1_u32)))}})
                 (define main = {{fn |-> Unit| (print (to_string (trade 1 \"x\" 3_u32)))}})"
            ),
            &[],
        );
    }
}

#[test]
fn growth_through_a_fn_literal_called_where_it_is_written() {
    // #no_growing_recursion: the call gives the literal's parameters their
    // arguments. A literal with no name is reported as the fn around it
    let g = |inner: &str, arg: &str| {
        format!(
            "(define g = {{fn [forall T] |x : T n : u32 -> u32| (if (== n 0_u32) 0
                 ({{fn [forall U] |u : U -> u32|
                     (g {inner} (- n 1_u32))}} {arg}))}})
             (define main = {{fn |-> Unit| (print (to_string (g 1_u8 3_u32)))}})"
        )
    };
    assert_grows(&g("(list u)", "x"), &[(3, "g", "T", "[List U]")]);
    assert_grows(&g("u", "(list x)"), &[(2, "g", "U", "[List T]")]);
    assert_grows(&g("u", "x"), &[]);
    // one that calls itself by its own name
    assert_grows(
        "(define main = {fn |-> Unit| (print (to_string
             ({fn go [forall T] |x : T n : u32 -> u32|
                 (if (== n 0_u32) 0 (go (list x) (- n 1_u32)))} 1_u8 3_u32)))})",
        &[(3, "go", "T", "[List T]")],
    );
    // one inside a generic let is reported as the let
    assert_grows(
        "(define main = {fn |-> Unit| (do
             (let h = {fn go [forall U] |u : U n : u32 -> u32| (if (== n 0_u32) 0
                 ({fn [forall V] |v : V -> u32| (go v (- n 1_u32))} (list u)))})
             (print (to_string (h 1_u8 3_u32))))})",
        &[(3, "h", "V", "[List U]")],
    );
    // one used as a value, whose bound settles its parameter
    assert_grows(
        "(struct [W T] |v : T|)
         (trait [Mk C E] given C mk : [C -> E])
         (impl [forall T] [Mk T [W T]] mk = {fn |x : T -> [W T]| (W v = x)})
         (define g = {fn [forall T] |x : T n : u32 -> u32| (if (== n 0_u32) 0
             ({do {fn [forall E with [Mk T E]] |c : T -> u32|
                 (g (mk c) (- n 1_u32))}} x))})
         (define main = {fn |-> Unit| (print (to_string (g 1_u8 3_u32)))})",
        &[(5, "g", "E", "[W T]")],
    );
    // a let used as a value: E grows at the use, and the let is what is named
    assert_grows(
        "(struct [W T] |v : T|)
         (trait [Mk C E] given C mk : [C -> E])
         (impl [forall T] [Mk T [W T]] mk = {fn |x : T -> [W T]| (W v = x)})
         (define g = {fn [forall T] |x : T n : u32 -> u32| (if (== n 0_u32) 0 (do
             (let h = {fn [forall E with [Mk T E]] |c : T -> u32| (g (mk c) (- n 1_u32))})
             (let k = h)
             (k x)))})
         (define main = {fn |-> Unit| (print (to_string (g 1_u8 3_u32)))})",
        &[(6, "h", "E", "[W T]")],
    );
    // a fn's own name used as a value has the copy that runs
    assert_grows(
        "(trait [Mk C E] given C mk : [C -> E])
         (impl [Mk u8 string] mk = {fn |x : u8 -> string| \"m\"})
         (define g = {fn go [forall E with [Mk u8 E]] |x : u8 -> E| (do
             (let h = go)
             (if (== x 0_u8) (mk x) (h (- x 1_u8))))})
         (define main = {fn |-> Unit| (print (g 1_u8))})",
        &[],
    );
}

#[test]
fn growth_through_other_code() {
    // two defines are one group, so one report, at the first call that grows
    assert_grows(
        "(define f = {fn [forall T] |x : T n : u32 -> u32| (if (== n 0_u32) 0 (h (list x) n))})
         (define h = {fn [forall U] |y : U n : u32 -> u32|
             (+ (f y (- n 1_u32)) (h y (- n 1_u32)))})
         (define main = {fn |-> Unit| (print (to_string (f 1 0_u32)))})",
        &[(1, "h", "U", "[List T]")],
    );
    // the defaults a constructor fills in (#generic_constructors)
    assert_grows(
        "(struct [S T] |x : u8 = (mk [[List T]])|)
         (define mk = {fn [forall T] |-> u8| (do (let s = (S [T])) s.x)})
         (define main = {fn |-> Unit| (if false (print (to_string (mk [u8]))) ())})",
        &[(1, "mk", "T", "[List T]")],
    );
    assert_grows(
        "(struct [S T] |x : [-> Unit] = {fn |-> Unit| (do (S [[List T]]) ())}|)
         (define main = {fn |-> Unit| (if false (do (S [u8]) ()) ())})",
        &[(1, "S", "T", "[List T]")],
    );
    assert_grows(
        "(enum [E T] End
             More |x : [-> Unit] = {fn |-> Unit| (do (E.More [[List T]]) ())}|)",
        &[(2, "E.More", "T", "[List T]")],
    );
    assert_grows(
        "(struct [S T] |x : u8 = (S.x (S [[List T]]))|)",
        &[(1, "S", "T", "[List T]")],
    );
    assert_grows(
        "(struct [S (N : usize)] |x : u8 = (S.x (S [(+ N 1)]))|)",
        &[(1, "S", "N", "(+ 1 N)")],
    );
    assert_grows(
        "(struct [A T] |x : u8 = (B.y (B [[List T]]))|)
         (struct [B T] |y : u8 = (A.x (A [T]))|)",
        &[(1, "B", "T", "[List T]")],
    );
    // two parameters that trade places do not grow
    assert_grows(
        "(struct [P A B] |make : [-> [P B A]] = {fn |-> [P B A]| (P [B] [A])}|)
         (define main = {fn |-> Unit| (do (P [u8] [string]) ())})",
        &[],
    );
    // canonical text runs a program's impl (#text_dependencies)
    assert_grows(
        "(struct [W T] |inner : T|)
         (impl [forall T] [Canonical [W T]] canonical = {fn |w : [W T] -> string|
             (canonical_of (list (W inner = (list w.inner))))})
         (define main = {fn |-> Unit| (if false (debug (W inner = 1_u8)) ())})",
        &[(3, "canonical", "T", "[List T]")],
    );
    // an impl's output settles the argument (#lookup_by_inputs)
    assert_grows(
        "(trait [Next A B] given A next : [A -> B])
         (impl [forall T] [Next [List T] [List [List T]]]
             next = {fn |a : [List T] -> [List [List T]]| (list a)})
         (define go = {fn [forall T] |a : [List T] n : u32 -> Unit|
             (if (== n 0_u32) () (go (next a) (- n 1_u32)))})
         (define main = {fn |-> Unit| (go (list 1) 0_u32)})",
        &[(5, "go", "T", "[List T]")],
    );
    // a pin compares with an impl (#pin_compares)
    assert_grows(
        "(struct [W T] |inner : T|)
         (impl [forall T] [PartialEq [W T]] == = {fn |a : [W T] b : [W T] -> bool|
             (do (let c = (W inner = a)) (match c ^c => true _ => false))})",
        &[(3, "==", "T", "[W T]")],
    );
}

#[test]
fn growth_that_shows_only_in_a_copy() {
    // #no_growing_recursion: only a bound proves go's call of step, so the
    // impl that calls go again is known only in a copy. The report is at the
    // call that grew, not at go's
    let grows = "calls itself at ever bigger types, which would need infinitely many copies";
    let bound = "(struct [W T] |inner : T|)
         (struct [V T] |inner : T|)
         (trait [Step A] step : [A u32 -> Unit])
         (define go = {fn [forall T with [Step T]] |x : T n : u32 -> Unit| (step x n)})
         (impl [Step u8] step = {fn |a : u8 n : u32 -> Unit| ()})";
    assert_eq!(
        reports(&format!(
            "{bound}
             (impl [forall T with [Step T]] [Step [W T]]
                 step = {{fn |a : [W T] n : u32 -> Unit|
                     (if (== n 0_u32) () (go (W inner = a) (- n 1_u32)))}})
             (define main = {{fn |-> Unit| (go (W inner = 1_u8) 0_u32)}})"
        )),
        [format!("src/main.tsc:8: error (type): step {grows}")]
    );
    // two ways at each step, which is one report
    let two = reports(&format!(
        "{bound}
         (impl [forall T with [Step T]] [Step [W T]] step = {{fn |a : [W T] n : u32 -> Unit|
             (do (go (W inner = a) n) (go (V inner = a) n))}})
         (impl [forall T with [Step T]] [Step [V T]] step = {{fn |a : [V T] n : u32 -> Unit|
             (do (go (W inner = a) n) (go (V inner = a) n))}})
         (define main = {{fn |-> Unit| (if false (go (W inner = 1_u8) 0_u32) ())}})"
    ));
    assert_eq!(two.len(), 1, "{two:?}");
    assert!(two[0].contains(&format!("step {grows}")), "{two:?}");
    // a type that doubles, and a number that doubles
    assert_eq!(
        reports(
            "(struct [W T] |inner : T|)
             (trait [Step A] step : [A -> Unit])
             (define go = {fn [forall T with [Step T]] |x : T -> Unit| (step x)})
             (impl [Step u8] step = {fn |a : u8 -> Unit| ()})
             (impl [forall A B with [Step A] [Step B]] [Step [Pair A B]] step = {fn |a : [Pair A B] -> Unit| ()})
             (impl [forall T with [Step T]] [Step [W T]] step = {fn |a : [W T] -> Unit|
                 (go (W inner = (Pair first = a second = a)))})
             (define main = {fn |-> Unit| (if false (go (W inner = 1_u8)) ())})"
        ),
        [format!("src/main.tsc:7: error (type): step {grows}")]
    );
    assert_eq!(
        reports(
            "(struct [N (I : usize)] |n : u8|)
             (trait [Step A] step : [A -> Unit])
             (define go = {fn [forall T with [Step T]] |x : T -> Unit| (step x)})
             (impl [forall (I : usize)] [Step [N I]] step = {fn |a : [N I] -> Unit|
                 (go (N [(+ I I)] n = a.n))})
             (define main = {fn |-> Unit| (if false (go (N [1] n = 1)) ())})"
        ),
        [format!("src/main.tsc:5: error (type): step {grows}")]
    );
    // through the default of a field, whose copy never counts as a step
    assert_eq!(
        reports(
            "(struct [W T] |inner : T|)
             (struct [S T] |v : [W T] text : string = (canonical_of {fn |-> [W T]| v})|)
             (impl [forall T] [Canonical [W T]] canonical = {fn |w : [W T] -> string| (do
                 (let s = (S v = (W inner = (list w.inner))))
                 s.text)})
             (define main = {fn |-> Unit| (if false (debug (W inner = 1_u8)) ())})"
        ),
        [format!("src/main.tsc:2: error (type): canonical {grows}")]
    );
    // what a function captured is known only in a copy (#capture_text)
    let text = "(struct [W T] |inner : T|)
         (impl [forall T] [Canonical [W T]] canonical = {fn |w : [W T] -> string| (do
             (let v = (W inner = (list w.inner)))";
    let main = "(define main = {fn |-> Unit| (if false (debug (W inner = 1_u8)) ())})";
    assert_eq!(
        reports(&format!(
            "{text}
             (canonical_of {{fn |-> usize| (len v.inner)}}))}})
         {main}"
        )),
        [format!("src/main.tsc:4: error (type): canonical {grows}")]
    );
    let two = reports(&format!(
        "{text}
             (let u = (W inner = (box w.inner)))
             (canonical_of (list
                 {{fn |-> usize| (len v.inner)}}
                 {{fn |-> usize| (do (unbox u.inner) 1_usize)}})))}})
         {main}"
    ));
    assert_eq!(two.len(), 1, "{two:?}");
    assert!(two[0].contains(&format!("canonical {grows}")), "{two:?}");
    // main takes the text of any function of this type, so each copy of the
    // impl brings the next, though the impl takes no text
    let two = reports(&format!(
        "{text}
             (let u = (W inner = (box w.inner)))
             (let f = {{fn |-> usize| (len v.inner)}})
             (let g = {{fn |-> usize| (do (unbox u.inner) 1_usize)}})
             \"\")}})
         (define main = {{fn |-> Unit| (if false
             (do (debug (W inner = 1_u8)) (debug {{fn |-> usize| 1}})) ())}})"
    ));
    assert_eq!(two.len(), 1, "{two:?}");
    assert!(two[0].contains(&format!("canonical {grows}")), "{two:?}");
}
