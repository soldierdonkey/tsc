//! Running whole programs (`#main_type`, `#define_evaluation_order`) and
//! the evaluation of each form (`#expressions`), against the spec's
//! examples under each id.

mod common;

use common::{run, run_main, shown};

#[test]
fn main_runs() {
    // #main_type
    assert_eq!(run("(define main = {fn |-> Unit| ()})").ok(), "");
    assert_eq!(
        run("(define main = {fn |-> Unit| (print \"hello world!\")})").ok(),
        "hello world!\n"
    );
}

#[test]
fn every_define_runs_before_main() {
    // #define_evaluation_order, #define_side_effects
    let r = run(
        "(define banner : string = (do (print \"starting\") \"hi\"))\n\
         (define unused : u32 = (do (print \"unused\") 1_u32))\n\
         (define main = {fn |-> Unit| (print banner)})",
    );
    assert_eq!(r.ok(), "starting\nunused\nhi\n");
}

#[test]
fn defines_run_in_the_order_of_the_walk() {
    // #define_order_walk
    let r = run("(define a : u32 = (do (print \"a\") b))\n\
         (define c : u32 = (do (print \"c\") 0_u32))\n\
         (define b : u32 = (do (print \"b\") 1_u32))\n\
         (define main = {fn |-> Unit| ()})");
    assert_eq!(r.ok(), "b\na\nc\n");
    let r = run("(define a : u32 = (do (print \"a\") (+ c b)))\n\
         (define b : u32 = (do (print \"b\") 1_u32))\n\
         (define c : u32 = (do (print \"c\") 2_u32))\n\
         (define main = {fn |-> Unit| ()})");
    assert_eq!(r.ok(), "b\nc\na\n");
}

#[test]
fn a_define_that_panics_stops_the_program() {
    // #define_side_effects, #exit_codes
    let r = run("(define x : u8 = (+ 200_u8 100_u8))\n\
         (define main = {fn |-> Unit| (print \"never\")})");
    r.panics("overflow");
    assert_eq!(r.out, "");
}

#[test]
fn defines_in_other_modules_run_first() {
    // #define_order_walk: an imported module is taken first
    let r = eval::with_stack(|| {
        common::run_project(&common::project(&[
            (
                "main",
                "(mod lib::util)\n\
                 (define greeting : string = (do (print \"main\") util::name))\n\
                 (define main = {fn |-> Unit| (print greeting)})",
            ),
            (
                "lib::util",
                "(export name)\n(define name : string = (do (print \"util\") \"tsc\"))",
            ),
        ]))
    });
    assert_eq!(r.ok(), "util\nmain\ntsc\n");
}

#[test]
fn stack_overflow() {
    // #resource_panics: forever never stops calling itself
    let r = run(
        "(define forever = {fn |n : u32 -> u32| (+ (forever n) 1_u32)})\n\
         (define main = {fn |-> Unit| (print (to_string (forever 0_u32)))})",
    );
    r.panics("stack_overflow");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:1: panic (stack_overflow): out of stack: calls nest too deeply")
    );
}

#[test]
fn a_tail_recur_uses_no_stack() {
    // #tail_recur_is_jump, #resource_limits_vary
    let r = run_main(
        "(define count = {fn |n : u32 acc : u32 = 0 -> u32|
            (if (== n 0_u32) acc (recur n = (- n 1_u32) acc = (+ acc 1_u32)))})",
        "(do
            (print (to_string (count 1000000_u32)))
            (print (to_string (loop |i : u32 = 0 -> u32|
                (if (< i 1000000_u32) (recur i = (+ i 1_u32)) i)))))",
    );
    assert_eq!(r.ok(), "1000000\n1000000\n");
}

#[test]
fn deep_recursion_that_fits_runs() {
    let r = run_main(
        "(define depth = {fn |n : u32 -> u32| (if (== n 0_u32) 0_u32 (+ (depth (- n 1_u32)) 1_u32))})",
        "(print (to_string (depth 10000_u32)))",
    );
    assert_eq!(r.ok(), "10000\n");
}

#[test]
fn a_million_boxes_are_built_and_freed() {
    // #resource_panics: freeing never runs out of stack, however deeply
    // boxes nest
    let r = run_main(
        "(enum Chain Link |rest : [Box Chain]| End)",
        "(do
            (let chain = (loop |i : u32 = 0 acc : [Box Chain] = (box (Chain.End)) -> [Box Chain]|
                (if (< i 1000000_u32)
                    (recur i = (+ i 1_u32) acc = (box (Chain.Link rest = acc)))
                    acc)))
            (print \"built\"))",
    );
    assert_eq!(r.ok(), "built\n");
}

#[test]
fn fancy_strings() {
    // #fancy_string_value, #repeated_fancy_parameter,
    // #fancy_string_without_parameters
    assert_eq!(
        shown("", "(`name: ${name}, number: ${num}` \"jane\" \"22\")"),
        "name: jane, number: 22"
    );
    assert_eq!(shown("", "(`${b} before ${a}` \"1\" \"2\")"), "1 before 2");
    assert_eq!(shown("", "(`${a} and ${a} again` \"x\")"), "x and x again");
    assert_eq!(shown("", "(`count: ${n}` (to_string 5))"), "count: 5");
    assert_eq!(shown("", "(`hello`)"), "hello");
}

#[test]
fn call_evaluation_order() {
    // #call_evaluation_order: the callee, then the arguments as written
    let items = "(define say = {fn |s : string n : u32 -> u32| (do (print s) n)})\n\
                 (define pick = {fn |a : u32 b : u32 -> u32| (+ a b)})\n\
                 (define get_pick = {fn |-> [u32 u32 -> u32]| {do (print \"callee\") pick}})";
    let r = run_main(
        items,
        "(print (to_string ({get_pick} (say \"first\" 1_u32) (say \"second\" 2_u32))))",
    );
    assert_eq!(r.ok(), "callee\nfirst\nsecond\n3\n");
    let r = run_main(
        items,
        "(print (to_string (pick b = (say \"b\" 1_u32) a = (say \"a\" 2_u32))))",
    );
    assert_eq!(r.ok(), "b\na\n3\n");
}

#[test]
fn closures() {
    // #closures, #parameter_shadowing, #lifetime_by_reference
    let adder = "(define make_adder = {fn |x : u32 -> [u32 -> u32]| {fn |y : u32 -> u32| (+ x y)}})\n\
                 (define inner_wins = {fn |x : u32 -> [u32 -> u32]| {fn |x : u32 -> u32| x}})";
    assert_eq!(shown(adder, "({make_adder 10} 5)"), "15");
    assert_eq!(shown(adder, "({inner_wins 10} 5)"), "5");
    assert_eq!(
        shown(
            "",
            "(do (let n : u32 = 1) ({fn |n : u32 -> u32| (* n 2_u32)} 4))"
        ),
        "8"
    );
    let r = run_main(
        "",
        "(do
            (do
                (let big : [List i32] = (list 1 2 3))
                ())
            (let add_ten : [u32 -> u32] = {do
                (let ten : u32 = 10)
                {fn |y : u32 -> u32| (+ y ten)}})
            (print (to_string (add_ten 5))))",
    );
    assert_eq!(r.ok(), "15\n");
}

#[test]
fn defaults() {
    // #parameter_default, #positional_parameters, #function_default,
    // #defaults_see_earlier_parameters, #default_evaluation
    let items = "(define make_adder = {fn |x : u32 -> [u32 -> u32]| {fn |y : u32 -> u32| (+ x y)}})\n\
                 (define stretch = {fn |x : u32 @ by : u32 = 2 -> u32| (* x by)})\n\
                 (define adder_default = {fn |x : u32 y : u32 = 5 -> u32| (+ x y)})\n\
                 (define apply_or_inc = {fn |x : u32  f : [u32 -> u32] = {fn |y : u32 -> u32| (+ y 1_u32)} -> u32| (f x)})\n\
                 (define span = {fn |start : u32 stop : u32 = (+ start 10_u32) -> u32| (- stop start)})\n\
                 (define noisy = {fn |n : u32 = (do (print \"default\") 1_u32) -> u32| n})";
    assert_eq!(shown(items, "(stretch 5)"), "10");
    assert_eq!(shown(items, "(stretch 5 by = 3)"), "15");
    assert_eq!(shown(items, "(adder_default 2)"), "7");
    assert_eq!(shown(items, "(adder_default 2 3)"), "5");
    assert_eq!(shown(items, "(apply_or_inc 1)"), "2");
    assert_eq!(shown(items, "(apply_or_inc 1 {make_adder 10})"), "11");
    assert_eq!(shown(items, "(span 5)"), "10");
    assert_eq!(shown(items, "(span 5 7)"), "2");
    let r = run_main(
        items,
        "(do (print (to_string (noisy))) (print (to_string (noisy))) (print (to_string (noisy 5))))",
    );
    assert_eq!(r.ok(), "default\n1\ndefault\n1\n5\n");
}

#[test]
fn named_fns() {
    // #fn_name_binding, #fn_self_call, #fn_name_shadows, #fn_name_per_call
    assert_eq!(
        shown(
            "",
            "(do
                (let factorial = {fn fact |n : u64 -> u64|
                    (if (== n 0_u64) 1 (* n (fact (- n 1_u64))))})
                (factorial 5))"
        ),
        "120"
    );
    assert_eq!(
        shown(
            "",
            "(do
                (let fact = {fn fact |n : u64 -> u64| (if (== n 0_u64) 1 (* n (fact (- n 1_u64))))})
                (fact 5))"
        ),
        "120"
    );
    let make = "(define make = {fn self |n : u64 -> [-> u64]|
        {fn |-> u64| (if (== n 0_u64) 7_u64 ({self (- n 1_u64)}))}})";
    assert_eq!(shown(make, "({make 3})"), "7");
}

#[test]
fn mutual_recursion() {
    // #no_hidden_cycles
    let items = "(define is_even = {fn |n : u32 -> bool| (if (== n 0_u32) true (is_odd (- n 1_u32)))})\n\
                 (define is_odd = {fn |n : u32 -> bool| (if (== n 0_u32) false (is_even (- n 1_u32)))})";
    assert_eq!(shown(items, "(is_even 10_u32)"), "true");
    assert_eq!(shown(items, "(is_odd 7_u32)"), "true");
}

#[test]
fn generic_lets() {
    // #monomorphization: a let-bound generic fn, used at two types
    let r = run_main(
        "",
        "(do
            (let twice = {fn [forall T] |x : T f : [T -> T] -> T| (f (f x))})
            (print (to_string (twice [u32] 3_u32 {fn |n : u32 -> u32| (* n 2_u32)})))
            (print (twice [string] \"a\" {fn |s : string -> string| (+ s \"b\")})))",
    );
    assert_eq!(r.ok(), "12\nabb\n");
}

/// The fn literal of a fn that takes a and b, and calls itself with them
/// swapped until n is 0, when it debugs a. `call` is that call.
fn swapping(call: &str) -> String {
    format!(
        "{{fn go [forall A B] |a : A b : B n : u32 -> Unit|
            (if (== n 0_u32) (debug a) {call})}}"
    )
}

#[test]
fn a_generic_fn_calls_itself_at_other_types() {
    // #fn_name_per_call, #type_parameters_per_call,
    // #omitted_type_arguments, #names_known_at_call: a define's, a let's, and
    // one called where it is written
    for call in [
        "(go b a (- n 1_u32))",
        "(go [B] [A] b a (- n 1_u32))",
        "(go [B] b a (- n 1_u32))",
        "(go n = (- n 1_u32) b = a a = b)",
        "(go [B] [A] n = (- n 1_u32) b = a a = b)",
    ] {
        let f = swapping(call);
        let r = run_main(&format!("(define f = {f})"), "(f 1_u8 \"x\" 1_u32)");
        r.ok();
        assert_eq!(r.err, "\"x\"\n", "a define, {call}");
        let r = run_main("", &format!("(do (let f = {f}) (f 1_u8 \"x\" 1_u32))"));
        r.ok();
        assert_eq!(r.err, "\"x\"\n", "a let, {call}");
        let r = run_main("", &format!("({f} 1_u8 \"x\" 1_u32)"));
        r.ok();
        assert_eq!(r.err, "\"x\"\n", "called directly, {call}");
    }
    for (items, body, want) in [
        // the wrong copy ran the wrong impl, without a crash
        (
            "(trait [Id A] id_of : [A -> u32])
             (impl [Id u8] id_of = {fn |x : u8 -> u32| 0_u32})
             (impl [Id bool] id_of = {fn |x : bool -> u32| 1_u32})
             (define f = {fn go [forall A B with [Id A] [Id B]] |a : A b : B n : u32 -> Unit|
                 (if (== n 0_u32) (debug (id_of a)) (go b a (- n 1_u32)))})",
            "(f 9_u8 true 1_u32)",
            "1\n",
        ),
        // and had the wrong value argument
        (
            "(define f = {fn go [forall (N : usize) (M : usize)]
                 |a : [Array u8 N] b : [Array u8 M] n : u32 -> Unit|
                 (if (== n 0_u32) (debug (value_of [N])) (go b a (- n 1_u32)))})",
            "(f (fill [3] 1_u8) (fill [4] 1_u8) 1_u32)",
            "4\n",
        ),
        // the spec's example
        (
            "(define flip = {fn go [forall (N : usize) (M : usize)] |n : u32 -> usize|
                 (if (== n 0_u32) (value_of [N]) (go [M] [N] (- n 1_u32)))})",
            "(debug (flip [3] [4] 1_u32))",
            "4\n",
        ),
        // three copies
        (
            "(define f = {fn go [forall A B C] |a : A b : B c : C n : u32 -> Unit| (do
                 (debug a)
                 (if (== n 0_u32) () (go b c a (- n 1_u32))))})",
            "(f 1_u8 \"x\" true 4_u32)",
            "1\n\"x\"\ntrue\n1\n\"x\"\n",
        ),
        // a default left out, and a literal that takes the type given
        (
            "(define f = {fn go [forall A B] |a : A b : B n : u32 = 1 -> Unit|
                 (if (== n 0_u32) (debug a) (go b a n = 0_u32))})",
            "(f 1_u8 \"x\")",
            "\"x\"\n",
        ),
        (
            "(define f = {fn go [forall T] |x : T n : u32 -> Unit|
                 (if (== n 0_u32) (debug x) (go [i64] 5 (- n 1_u32)))})",
            "(f 1_u8 2_u32)",
            "5\n",
        ),
        // each bound is proved at the types of the call
        (
            "(define f = {fn go [forall A B with [Canonical A] [Canonical B]]
                 |a : A b : B n : u32 -> Unit|
                 (if (== n 0_u32) (debug (canonical a)) (go b a (- n 1_u32)))})",
            "(f 1_u8 true 1_u32)",
            "\"true\"\n",
        ),
        // a recur starts the same copy again, also out of tail position
        (
            "(define f = {fn go [forall A B] |a : A b : B n : u32 -> u32|
                 (if (== n 0_u32)
                     (do (debug a) 0_u32)
                     (+ 1_u32 (if (== n 1_u32) (go b a 0_u32) (recur n = (- n 1_u32)))))})",
            "(debug (f 1_u8 \"x\" 3_u32))",
            "\"x\"\n3\n",
        ),
    ] {
        let r = run_main(items, body);
        r.ok();
        assert_eq!(r.err, want, "{items}");
    }
}

#[test]
fn a_generic_lets_own_name_keeps_its_captures() {
    // #fn_name_per_call, #closures, #monomorphization: each copy has the
    // let's captures, wherever it is called
    for (items, body, want) in [
        (
            "",
            "(do
                (let k = 7)
                (let f = {fn go [forall A B] |a : A b : B n : u32 -> Unit|
                    (if (== n 0_u32) (do (debug a) (debug k)) (go b a (- n 1_u32)))})
                (f 1_u8 \"x\" 1_u32))",
            "\"x\"\n7\n",
        ),
        // called where it is written, with no let of its own
        (
            "",
            "(do
                (let k = 7)
                ({fn go [forall A B] |a : A b : B n : u32 -> Unit|
                    (if (== n 0_u32) (do (debug a) (debug k)) (go b a (- n 1_u32)))}
                    1_u8 \"x\" 1_u32))",
            "\"x\"\n7\n",
        ),
        // in a generic fn, whose T the copies share
        (
            "(define outer = {fn [forall T] |t : T -> Unit| (do
                 (let f = {fn go [forall A B] |a : A b : B n : u32 -> Unit|
                     (if (== n 0_u32) (do (debug a) (debug t)) (go b a (- n 1_u32)))})
                 (f 1_u8 \"x\" 1_u32))})",
            "(do (outer true) (outer 'c'))",
            "\"x\"\ntrue\n\"x\"\n'c'\n",
        ),
        // through a closure that captures the name
        (
            "",
            "(do
                (let k = 7)
                (let f = {fn go [forall A B] |a : A b : B n : u32 -> Unit| (do
                    (let next = {fn |-> Unit| (go b a (- n 1_u32))})
                    (if (== n 0_u32) (do (debug a) (debug k)) (next)))})
                (f 1_u8 \"x\" 1_u32))",
            "\"x\"\n7\n",
        ),
        // from another generic let inside it, which calls itself too
        (
            "",
            "(do
                (let k = 7)
                (let f = {fn go [forall A B] |a : A b : B n : u32 -> Unit| (do
                    (let h = {fn hop [forall C D] |c : C d : D m : u32 -> Unit|
                        (if (== m 0_u32)
                            (do (debug (list c)) (debug k))
                            (if (== m 1_u32) (hop d c 0_u32) (go d c (- m 1_u32))))})
                    (h a b n))})
                (f 1_u8 \"x\" 1_u32)
                (f 1_u8 \"x\" 2_u32))",
            "(list \"x\")\n7\n(list 1)\n7\n",
        ),
        // the copy that runs leaves the let's scope: as what another gives,
        // and as a value
        (
            "",
            "(do
                (let g = {do
                    (let k = 7)
                    (let f = {fn go [forall A B] |a : A b : B n : u32 -> [-> Unit]|
                        {if (== n 0_u32)
                            {fn |-> Unit| (do (debug a) (debug k))}
                            {go b a (- n 1_u32)}}})
                    {f 1_u8 \"x\" 1_u32}})
                (g))",
            "\"x\"\n7\n",
        ),
        (
            "",
            "(do
                (let g = {do
                    (let k = 7)
                    (let f = {fn go [forall A B] |a : A b : B n : u32 -> Unit|
                        (if (== n 0_u32) (do (debug a) (debug k)) (go b a (- n 1_u32)))})
                    f [u8] [string]})
                (g 1 \"x\" 1_u32))",
            "\"x\"\n7\n",
        ),
        // a recur out of tail position, in a copy
        (
            "",
            "(do
                (let k = 7_u32)
                (let f = {fn go [forall A B] |a : A b : B n : u32 -> u32|
                    (if (== n 0_u32)
                        (do (debug a) k)
                        (+ 1_u32 (if (== n 1_u32) (go b a 0_u32) (recur n = (- n 1_u32)))))})
                (debug (f 1_u8 \"x\" 3_u32)))",
            "\"x\"\n10\n",
        ),
    ] {
        let r = run_main(items, body);
        r.ok();
        assert_eq!(r.err, want, "{items}\n{body}");
    }
}

#[test]
fn a_methods_own_name() {
    // #fn_name_binding, #fn_name_per_call: the impl's fn itself, at other
    // types for the method's own parameters and the same for the impl's or
    // the trait's
    for (items, body, want) in [
        (
            "(trait [Sw A] swap : [[forall X Y] A X Y u32 -> Unit])
             (impl [Sw u8] swap = {fn go [forall X Y] |s : u8 x : X y : Y n : u32 -> Unit|
                 (if (== n 0_u32) (debug x) (go s y x (- n 1_u32)))})",
            "(swap 1_u8 2 \"x\" 1_u32)",
            "\"x\"\n",
        ),
        // in a generic impl, from a generic let there too
        (
            "(trait [Sw A] swap : [[forall X Y] A X Y u32 -> Unit])
             (impl [forall K T] [Sw [Pair K T]] swap =
                 {fn go [forall X Y] |s : [Pair K T] x : X y : Y n : u32 -> Unit| (do
                     (let next = {fn [forall C] |c : C -> Unit| (go [Y] [X] s y x (- n 1_u32))})
                     (if (== n 0_u32) (do (debug x) (debug s)) (next 'c')))})",
            "(swap (Pair 1_u8 true) 2 \"x\" 1_u32)",
            "\"x\"\n(Pair [u8] [bool] first = 1 second = true)\n",
        ),
        // a trait's own body
        (
            "(trait [Sw A] swap = {fn go [forall X Y] |s : A x : X y : Y n : u32 -> Unit|
                 (if (== n 0_u32) (do (debug x) (debug s)) (go s y x (- n 1_u32)))})
             (impl [Sw u8])",
            "(swap 1_u8 2 \"x\" 1_u32)",
            "\"x\"\n1\n",
        ),
        // with no forall list of its own, it keeps the impl's T, also in a
        // generic fn
        (
            "(trait [Sh A] show : [A u32 -> Unit])
             (impl [forall T] [Sh [List T]] show = {fn go |s : [List T] n : u32 -> Unit|
                 (if (== n 0_u32) (debug s) (go s (- n 1_u32)))})
             (define f = {fn [forall T] |x : T -> Unit| (do
                 (let g = {fn go |y : T n : u32 -> Unit|
                     (if (== n 0_u32) (debug (list y)) (go y (- n 1_u32)))})
                 (g x 2_u32))})",
            "(do (show (list 1_u8) 1_u32) (f \"x\"))",
            "(list 1)\n(list \"x\")\n",
        ),
    ] {
        let r = run_main(items, body);
        r.ok();
        assert_eq!(r.err, want, "{items}");
    }
}

#[test]
fn a_generic_fns_own_name_as_a_value() {
    // #fn_name_per_call, #unsettled_type_parameter: given its type arguments
    let items = "(define run = {fn [forall A B] |g : [A B u32 -> Unit] a : A b : B -> Unit|
        (g a b 0_u32)})";
    for call in [
        "(run go [B] [A] b a)",
        "(do (let k = go [B] [A]) (k b a (- n 1_u32)))",
    ] {
        let f = swapping(call);
        let r = run_main(
            &format!("{items}\n(define f = {f})"),
            "(f 1_u8 \"x\" 1_u32)",
        );
        r.ok();
        assert_eq!(r.err, "\"x\"\n", "a define, {call}");
        let r = run_main(items, &format!("(do (let f = {f}) (f 1_u8 \"x\" 1_u32))"));
        r.ok();
        assert_eq!(r.err, "\"x\"\n", "a let, {call}");
        let r = run_main(items, &format!("({f} 1_u8 \"x\" 1_u32)"));
        r.ok();
        assert_eq!(r.err, "\"x\"\n", "called directly, {call}");
    }
}

#[test]
fn a_generic_fn_calls_itself_with_its_own_output() {
    // #type_parameters_per_call, #settled_by_arguments, #lookup_by_inputs: in
    // the call, T is a type with the caller's U in it, and lookup then gives
    // the U of the call
    let open = "(struct [W T] |inner : T|)
        (trait [Open T Out] given T open : [T -> Out])
        (impl [forall T] [Open [W T] T] open = {fn |w : [W T] -> T| w.inner})";
    let define = |name: &str, call: &str| {
        format!(
            "{open}
            (define g = {{fn {name}[forall T U with [Open T U]] |x : T n : i32 -> Unit|
                (if (== n 0) (debug x) ({call} (W inner = (open x)) (- n 1)))}})"
        )
    };
    let once = "(g (W inner = 1_u8) 3)";
    let one = "(main::W [u8] inner = 1)\n";
    for (items, body, want) in [
        // by the define's name, by the fn's own, and with T given
        (define("", "g"), once, one),
        (define("go ", "go"), once, one),
        (define("", "g [[W U]]"), once, one),
        (define("go ", "go [[W U]]"), once, one),
        // as a value
        (
            format!(
                "{open}
                (define run = {{fn [forall T] |f : [T i32 -> Unit] x : T n : i32 -> Unit| (f x n)}})
                (define g = {{fn [forall T U with [Open T U]] |x : T n : i32 -> Unit|
                    (if (== n 0) (debug x) (run g [[W U]] (W inner = (open x)) (- n 1)))}})"
            ),
            once,
            one,
        ),
        // a let's, called and as a value
        (
            open.into(),
            "(do
                (let g = {fn go [forall T U with [Open T U]] |x : T n : i32 -> U|
                    (if (== n 0) (open x) (do
                        (let h = go [[W U]])
                        (if (== n 1)
                            (h (W inner = (open x)) 0)
                            (go (W inner = (open x)) (- n 1)))))})
                (debug (g (W inner = 1_u8) 3)))",
            "1\n",
        ),
        // two outputs that trade places
        (
            format!(
                "{open}
                (define g = {{fn [forall A B U V with [Open A U] [Open B V]]
                    |a : A b : B n : i32 -> Unit|
                    (if (== n 0)
                        (do (debug a) (debug b))
                        (g (W inner = (open b)) (W inner = (open a)) (- n 1)))}})"
            ),
            "(g (W inner = 'c') (W inner = 1_u8) 3)",
            "(main::W [u8] inner = 1)\n(main::W [char] inner = 'c')\n",
        ),
        // a method that its trait's own body calls: the parameters are the
        // trait's
        (
            "(struct [W T] |inner : T|)
             (trait [Op T Out] given T
                 op : [T -> Out]
                 loops = {fn |x : T n : i32 -> Unit|
                     (if (== n 0) (debug (op x)) (loops (W inner = (op x)) (- n 1)))})
             (impl [forall T] [Op [W T] T] op = {fn |w : [W T] -> T| w.inner})"
                .into(),
            "(loops (W inner = 1_u8) 2)",
            "1\n",
        ),
    ] {
        let r = run_main(&items, body);
        r.ok();
        assert_eq!(r.err, want, "{items}\n{body}");
    }
}

/// A program whose main prints with 12 generic lets, each calling the one
/// before.
fn chain_of_lets() -> String {
    let mut lets = String::from("(let g0 = {fn [forall T] |x : T -> T| x})");
    for i in 1..12 {
        let before = i - 1;
        lets += &format!("\n(let g{i} = {{fn [forall T] |x : T -> T| (g{before} [T] x)}})");
    }
    format!("(do {lets} (print (to_string (g11 [u8] 1))))")
}

#[test]
fn a_generic_let_settles_outputs_by_its_bounds() {
    // #unsettled_type_parameter, #bounds_settle_outputs: with only T given,
    // also in a generic fn, where a bound in scope gives U
    let r = run("(trait [Open T Out] given T open : [T -> Out])
(impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})
(impl [Open i32 bool] open = {fn |x : i32 -> bool| (== x 1)})
(define both = {fn [forall T V with [Open T V]] |x : T -> V| (do
    (let id = {fn [forall S U with [Open S U]] |x : S -> U| (open x)})
    (print (id [u8] 5))
    (id [T] x))})
(define main = {fn |-> Unit| (do
    (let id = {fn [forall T U with [Open T U]] |x : T -> U| (open x)})
    (let b = id [u8])
    (print (b 1))
    (print (id [u8] 5))
    (print (to_string (both 1)))
    (print (both 1_u8)))})");
    assert_eq!(r.ok(), "u\nu\nu\ntrue\nu\nu\n");
}

#[test]
fn a_generic_let_is_called_like_a_define() {
    // #omitted_type_arguments, #names_known_at_call: with some of its type
    // arguments, with named arguments, and with both
    for (body, want) in [
        (
            "(let two = {fn [forall A B] |x : A y : B -> B| y})
             (print (two [i32] 1 \"x\"))",
            "x\n",
        ),
        (
            "(let id = {fn [forall U] |x : U n : u8 = 3 -> U| x})
             (print (to_string (id [u8] x = 1)))",
            "1\n",
        ),
        // the default sees the arguments given, and the captures
        (
            "(let k = 7_u8)
             (let pick = {fn [forall A B] |x : A y : B n : u8 = (+ k 1_u8) -> B| (do
                 (print (to_string n))
                 y)})
             (print (pick [i32] y = \"y\" x = 1))
             (print (pick y = \"z\" n = 2 x = true))",
            "8\ny\n2\nz\n",
        ),
        // called only in another fn, which captures it
        (
            "(let k = 7_u8)
             (let two = {fn [forall A B] |x : A y : B -> B| (do (print (to_string k)) y)})
             (let use = {fn |-> string| ({fn |-> string| (two [i32] 1 \"x\")})})
             (print (use))",
            "7\nx\n",
        ),
    ] {
        let r = run_main("", &format!("(do {body})"));
        assert_eq!(r.ok(), want, "{body}");
    }
}

#[test]
fn a_generic_fn_literal_is_called_where_it_is_written() {
    // #type_parameters_per_call, #settled_by_arguments, #monomorphization: the
    // call's arguments settle T, and the body runs at it
    let id = "(trait [Id A] id_of : [A -> u32])
        (impl [Id u8] id_of = {fn |x : u8 -> u32| 0_u32})
        (impl [Id bool] id_of = {fn |x : bool -> u32| 1_u32})";
    let open = "(trait [Open T Out] given T open : [T -> Out])
        (impl [Open u8 string] open = {fn |x : u8 -> string| \"u\"})";
    for (items, body, want) in [
        (
            "",
            "({fn [forall T] |x : T -> Unit| (debug x)} 1_u8)",
            "1\n",
        ),
        (
            "",
            "({fn [forall T] |x : T -> Unit| (debug (list [T]))} 1_u8)",
            "(list [u8])\n",
        ),
        // a value parameter
        (
            "",
            "(debug ({fn [forall (N : usize)] |xs : [Array u8 N] -> usize| (value_of [N])}
                (array 1_u8 2_u8)))",
            "2\n",
        ),
        // the bound picks the impl, and settles an output
        (
            id,
            "(debug ({fn [forall A with [Id A]] |a : A -> u32| (id_of a)} true))",
            "1\n",
        ),
        (
            open,
            "(debug ({fn [forall T U with [Open T U]] |x : T -> U| (open x)} 1_u8))",
            "\"u\"\n",
        ),
        // in a generic fn, and in another literal called directly: each copy
        // of the outer one has its own
        (
            "(define outer = {fn [forall T] |t : T -> Unit|
                 ({fn [forall U] |u : U -> Unit| (do (debug u) (debug t))} (list t))})",
            "(do (outer 1_u8) (outer \"x\"))",
            "(list 1)\n1\n(list \"x\")\n\"x\"\n",
        ),
        (
            "",
            "({fn [forall T] |x : T -> Unit|
                ({fn [forall U] |u : U -> Unit| (do (debug x) (debug u))} (list x))} 1_u8)",
            "1\n(list 1)\n",
        ),
        // it uses a generic let before it, and holds one
        (
            "",
            "(do
                (let show = {fn [forall U] |u : U -> Unit| (debug u)})
                ({fn [forall T] |x : T -> Unit| (do (show x) (show (list x)))} 1_u8))",
            "1\n(list 1)\n",
        ),
        (
            "",
            "({fn [forall T] |x : T -> Unit| (do
                (let show = {fn [forall U] |u : U -> Unit| (do (debug u) (debug x))})
                (show \"a\")
                (show true))} 1_u8)",
            "\"a\"\n1\ntrue\n1\n",
        ),
        // in a generic let, which calls itself from inside it at another type
        (
            "",
            "(do
                (let f = {fn go [forall T] |x : T n : u32 -> Unit|
                    ({fn [forall U] |u : U -> Unit| (do
                        (debug u)
                        (if (== n 0_u32) () (go \"x\" (- n 1_u32))))} (list x))})
                (f 1_u8 1_u32))",
            "(list 1)\n(list \"x\")\n",
        ),
        // each pass of a loop runs the same copy
        (
            "",
            "(for |i : u32 = 0| (< i 2_u32) (recur (+ i 1_u32))
                ({fn [forall T] |x : T -> Unit| (debug (list x))} i))",
            "(list 0)\n(list 1)\n",
        ),
        // in a field's default, a parameter's and a define's value
        (
            "(struct S |n : [List u8] = ({fn [forall T] |x : T -> [List T]| (do
                 (debug x)
                 (list x))} 7_u8)|)",
            "(debug (S))",
            "7\n(main::S\n    n = (list 7))\n",
        ),
        (
            "(define f = {fn |n : u8 = ({fn [forall T] |x : T -> T| (do (debug x) x)} 7_u8) -> u8|
                 n})",
            "(debug (f))",
            "7\n7\n",
        ),
        (
            "(define k = ({fn [forall T] |x : T -> [List T]| (do
                 (debug x)
                 (list x))} 5_u8))",
            "(debug k)",
            "5\n(list 5)\n",
        ),
    ] {
        let r = run_main(items, body);
        r.ok();
        assert_eq!(r.err, want, "{items}\n{body}");
    }
}

#[test]
fn a_generic_let_is_copied_wherever_it_is() {
    // #monomorphization: each use gets its copy, also one in another copy
    // or in a default
    for (items, body, want) in [
        // in the body of another
        (
            "",
            "(do
                (let outer = {fn [forall T] |x : T -> T| (do
                    (let inner = {fn [forall U] |y : U -> U| y})
                    (inner [T] x))})
                (print (to_string (outer [u8] 1_u8))))",
            "1\n",
        ),
        // used by a later one, which is used by a later one, and so on
        ("", chain_of_lets().as_str(), "1\n"),
        // in the default of a parameter
        (
            "(define f = {fn |x : u8 = (do
                (let id = {fn [forall T] |y : T -> T| y})
                (id [u8] 1)) -> u8| x})",
            "(print (to_string (f)))",
            "1\n",
        ),
        // in the default of a field, used at two types in a generic let
        (
            "(struct [S T] |x : T y : T = (do
                (let same = {fn [forall U] |u : U z : T -> T| z})
                (same [bool] true x))|)",
            "(do
                (let make = {fn [forall T] |x : T -> [S T]| (S [T] x = x)})
                (let s = (make [u8] 1))
                (let r = (make [string] \"a\"))
                (print (to_string s.y))
                (print r.y))",
            "1\na\n",
        ),
    ] {
        let r = run_main(items, body);
        assert_eq!(r.ok(), want, "{body}");
    }
    // the copy takes text of the struct's own type argument
    let r = run_main(
        "(struct [S T] |x : T y : T = (do
            (let same = {fn [forall U] |u : U z : T -> T| (do (debug (list z)) z)})
            (same [bool] true x))|)",
        "(do (let s = (S x = 1)) (print (to_string s.y)))",
    );
    assert_eq!(r.ok(), "1\n");
    assert_eq!(r.err, "(list 1)\n");
    // so does a literal called where it is written, and each of the struct's
    // type arguments has its own copy of the default
    let r = run_main(
        "(struct [S T] |x : T y : T = (do
            (let same = {fn [forall U] |u : U z : T -> T| (do (debug (list z)) z)})
            ({fn [forall V] |v : V -> Unit| (debug (list v))} x)
            (same true x))|)",
        "(do
            (let s = (S x = 1_u8))
            (let t = (S x = \"a\"))
            (let u = (S x = 2_u8))
            (debug (list s.y u.y))
            (debug t.y))",
    );
    r.ok();
    assert_eq!(
        r.err,
        "(list 1)\n(list 1)\n(list \"a\")\n(list \"a\")\n(list 2)\n(list 2)\n\
         (list 1 2)\n\"a\"\n"
    );
}

#[test]
fn each_copy_of_a_generic_let_makes_only_its_own_copies() {
    // #monomorphization: inner is used at [List u8] in one copy of outer
    // and at [List string] in the other. [Pick u8 [List string]] has no
    // impl, so a copy of inner for both would be an error
    let r = run_main(
        "(trait [Pick A B] pick : [A B -> string])
         (impl [Pick u8 [List u8]] pick = {fn |a : u8 b : [List u8] -> string| (to_string a)})
         (impl [Pick string [List string]]
             pick = {fn |a : string b : [List string] -> string| a})",
        "(do
            (let outer = {fn [forall T with [Pick T [List T]]] |x : T -> string| (do
                (let inner = {fn [forall U with [Pick T U]] |y : U -> string| (pick x y)})
                (inner [List T] (list x)))})
            (print (outer [u8] 1))
            (print (outer [string] \"a\")))",
    );
    assert_eq!(r.ok(), "1\na\n");
}

#[test]
fn if_when_unless() {
    // #if_branches, #when, #unless
    assert_eq!(shown("", "(if (== 5 2) 4 3)"), "3");
    assert_eq!(shown("", "(if true \"yes\" \"no\")"), "yes");
    assert_eq!(
        run_main("", "(if (> 3 2) (print \"big\") (print \"small\"))").ok(),
        "big\n"
    );
    let r = run_main(
        "",
        "(do
            (let x : u32 = 5)
            (when (> x 3_u32) (print \"x is big\"))
            (unless (> x 3_u32) (print \"x is small\")))",
    );
    assert_eq!(r.ok(), "x is big\n");
}

#[test]
fn matches() {
    // #first_arm_wins, #ditto_shares_value, #guard_not_if
    assert_eq!(
        shown(
            "",
            "(match 3
                n if (> n 1) => \"more than one\"
                3            => \"three\"
                _            => \"other\")"
        ),
        "more than one"
    );
    assert_eq!(
        shown(
            "",
            "(match 2
                1 => ditto
                2 => ditto
                3 => \"small\"
                _ => \"large\")"
        ),
        "small"
    );
    let weapon = "(enum Weapon Bow |damage : f64| Fist)\n\
                  (define gunbow : Weapon = (Weapon.Bow damage = 5.0))";
    assert_eq!(
        shown(
            weapon,
            "(match gunbow
                (Weapon.Bow damage = d) if (> d 10.0) => ditto
                (Weapon.Bow damage = d)               => (* d 2.0)
                _                                     => 0.0)"
        ),
        "10.0"
    );
    // the guard reads the shared locals in a generic fn's default too
    for guard in [
        "(do
            (let big = {fn [forall T] |x : T k : f64 = d -> bool| (> k 1.0)})
            (big 1_u8))",
        "({fn go [forall T] |x : T n : u32 k : f64 = d -> bool|
            (if (== n 0_u32) (> k 1.0) (go x 0_u32))} 1_u8 1_u32 0.0)",
    ] {
        assert_eq!(
            shown(
                weapon,
                &format!(
                    "(match gunbow
                        (Weapon.Bow damage = d) if {guard} => ditto
                        (Weapon.Bow damage = d) => (* d 2.0)
                        _                       => 0.0)"
                )
            ),
            "10.0",
            "{guard}"
        );
    }
    assert_eq!(
        shown(
            weapon,
            "({match gunbow
                (Weapon.Bow damage = _) => ditto
                (Weapon.Fist)           => {fn |-> string| \"other\"}})"
        ),
        "other"
    );
    // #exhaustive_match: no Result.Error can exist
    assert_eq!(
        shown(
            "(define f = {fn |r : [Result i32 Never] -> i32|
                (match r (Result.Ok value = x) => x)})",
            "(f (Result.Ok [i32] [Never] value = 1))"
        ),
        "1"
    );
}

#[test]
fn list_patterns() {
    // #list_patterns, #rest_pattern, #several_rest_patterns,
    // #whole_value_binding
    let numbers = "(define numbers : [List i32] = (list 1 2 3))";
    assert_eq!(
        shown(
            numbers,
            "(match numbers
                (list 1 2 3)  => true
                (list 1 2 ..) => true
                _             => false)"
        ),
        "true"
    );
    assert_eq!(
        shown(
            "",
            "(match (list 1 2 3 4 5)
                (list 1 .. 3 .. 5)     => true
                (list a b .. e f)      => (> (+ a b) (+ e f))
                _                      => false)"
        ),
        "true"
    );
    assert_eq!(
        shown(
            "",
            "(match (list 1 2 4 5)
                (list 1 .. 3 .. 5)     => 0
                (list a b .. e f)      => (+ a f)
                _                      => 9)"
        ),
        "6"
    );
    assert_eq!(
        shown(
            numbers,
            "(match numbers
                (list)        => \"empty\"
                (list _)      => \"one\"
                (list _ _ ..) => \"two or more\")"
        ),
        "two or more"
    );
    assert_eq!(
        shown(
            numbers,
            "(match numbers
                (list 1 3) => \"one, three\"
                _          => \"other\")"
        ),
        "other"
    );
    assert_eq!(
        shown(
            "",
            "(match (array [u8] 255 0 0)
                (array 255 _ _) => \"red\"
                (array _ ..)    => \"other\")"
        ),
        "red"
    );
    assert_eq!(
        shown(
            "",
            "(match (list 1 2 3 4 5)
                l @ (list 1 .. 5) => l.2
                _                 => 0)"
        ),
        "3"
    );
    let some = |l: &str| {
        shown(
            "",
            &format!(
                "(match {l}
                    (list)         => \"empty\"
                    (list .. _ ..) => \"some\")"
            ),
        )
    };
    assert_eq!(some("(list [i32])"), "empty");
    assert_eq!(some("(list 1)"), "some");
}

#[test]
fn pins() {
    // #pin_compares, #pin_between_rests
    assert_eq!(
        shown(
            "",
            "(do
                (let limit : i32 = 3)
                (match (Option.Some [i32] value = 3)
                    (Option.Some value = ^limit) => \"at the limit\"
                    _                            => \"elsewhere\"))"
        ),
        "at the limit"
    );
    assert_eq!(
        shown(
            "",
            "(do
                (let middle : i32 = 3)
                (match (list 1 2 3 4 5)
                    (list 1 .. ^middle .. 5) => \"has it\"
                    _                        => \"lacks it\"))"
        ),
        "has it"
    );
}

#[test]
fn a_pin_names_what_is_bound_outside_its_pattern() {
    // #pin_needs_binding, #arm_bindings: the pattern binds the same name
    let on = |defs: &str, outer: &str, subject: &str, pattern: &str| {
        shown(
            defs,
            &format!("(do {outer} (match {subject} {pattern} => 1 _ => 2))"),
        )
    };
    let five = "(let z = 5)";
    let two = "(let z = 2)";
    let point = "(struct P |x : i32|)";
    for (defs, outer, subject, pattern, want) in [
        ("", five, "1", "z @ ^z", "2"),
        ("", five, "5", "z @ ^z", "1"),
        ("", five, "1", "z @ y @ ^z", "2"),
        ("", two, "(list 1 2)", "(list z ^z)", "1"),
        ("", two, "(list 1 1)", "(list z ^z)", "2"),
        ("", two, "(list 2 1)", "(list ^z z)", "1"),
        ("", two, "(array 1 2)", "(array z ^z)", "1"),
        ("", two, "(Pair 1 2)", "(Pair z ^z)", "1"),
        ("", two, "(Option.Some 2)", "z @ (Option.Some ^z)", "1"),
        ("", two, "(box 1)", "(box z @ ^z)", "2"),
        (point, "(let z = (P x = 5))", "1", "z @ ^z.x", "2"),
        (point, "(let z = (P x = 5))", "5", "z @ z.x", "1"),
        (
            "",
            "(let z = (list 3 4))",
            "(list 4 3)",
            "z @ (list ^z.1 z.0)",
            "1",
        ),
        ("(define z = 5)", "", "1", "z @ ^z", "2"),
        ("(define z = 5)", "", "5", "z @ ^z", "1"),
    ] {
        assert_eq!(on(defs, outer, subject, pattern), want, "{pattern}");
    }
    // the guard and the value read the pattern's own z
    assert_eq!(
        shown(
            "",
            "(do (let z = 2) (match (list 1 2) (list z ^z) if (== z 1) => (+ z 10) _ => 0))"
        ),
        "11"
    );
    // so does the value that a ditto shares, whichever pattern matches
    for subject in ["(list 1 2)", "(list 1 7)"] {
        assert_eq!(
            shown(
                "",
                &format!(
                    "(do (let z = 2) (match {subject} (list z ^z) => ditto (list z 7) => (+ z 10) _ => 0))"
                )
            ),
            "11",
            "{subject}"
        );
    }
    // a type's name before @ does not hide the constructors in the pattern
    assert_eq!(
        on("", "", "(Option.Some 3)", "Option @ (Option.Some 3)"),
        "1"
    );
}

#[test]
fn box_patterns() {
    // #box_patterns
    assert_eq!(
        shown(
            "",
            "(match (box (Option.Some [u8] value = 4))
                (box (Option.Some value = v)) => v
                (box (Option.None))           => 0_u8)"
        ),
        "4"
    );
}

#[test]
fn loops() {
    // #loop_passes, #loop_value, #loop_parameters
    let r = run_main(
        "",
        "(loop |number : u32 = 1 -> Unit| (do
            (print (`hello ${number}` (to_string number)))
            (if (< number 3_u32)
                (recur number = (+ number 1_u32))
                (print \"loop terminated!\"))))",
    );
    assert_eq!(r.ok(), "hello 1\nhello 2\nhello 3\nloop terminated!\n");
    assert_eq!(
        shown(
            "",
            "(loop |n : u32 = 1 -> u32| (if (< n 9_u32) (recur n = (* n 2_u32)) n))"
        ),
        "16"
    );
    assert_eq!(
        shown(
            "",
            "(loop |i : u32 = 0 total : u32 = 0 -> u32|
                (if (< i 4_u32) (recur i = (+ i 1_u32) total = (+ total i)) total))"
        ),
        "6"
    );
    assert_eq!(
        shown(
            "",
            "(loop |lo : u32 = 2 hi : u32 = (* lo 3_u32) -> u32| hi)"
        ),
        "6"
    );
    assert_eq!(
        shown(
            "",
            "(loop |@ i : u32 = 0 -> u32| (if (< i 3_u32) (recur i = (+ i 1_u32)) i))"
        ),
        "3"
    );
}

#[test]
fn recur() {
    // #recur_arguments, #recur_target, #recur_type, #tail_position
    assert_eq!(
        shown(
            "",
            "(loop |i : u32 = 0 acc : u32 = 1 -> u32|
                (if (< i 5_u32) (recur i = (+ i 1_u32) acc = (* acc 2_u32)) acc))"
        ),
        "32"
    );
    assert_eq!(
        shown(
            "",
            "(loop |i : u32 = 0 limit : u32 = 3 -> u32|
                (if (< i limit) (recur i = (+ i 1_u32)) i))"
        ),
        "3"
    );
    assert_eq!(
        shown(
            "",
            "(loop |i : u32 = 0 acc : u32 = 1 -> u32|
                (if (< i 5_u32) (recur (+ i 1_u32) (* acc 2_u32)) acc))"
        ),
        "32"
    );
    assert_eq!(
        shown(
            "",
            "(loop |i : u32 = 0 @ limit : u32 = 3 -> u32|
                (if (< i limit) (recur (+ i 1_u32)) i))"
        ),
        "3"
    );
    let fact = "(define factorial_2 = {fn |n : u64 acc : u64 = 1 -> u64|
        (if (== n 0_u64) acc (recur n = (- n 1_u64) acc = (* acc n)))})";
    assert_eq!(shown(fact, "(factorial_2 5)"), "120");
    assert_eq!(
        shown(
            "",
            "(loop |i : u32 = 0 -> u32|
                (if (< i 2_u32)
                    (recur i = (+ i 1_u32))
                    (loop |j : u32 = 10 -> u32|
                        (if (< j 12_u32) (recur j = (+ j 1_u32)) (+ i j)))))"
        ),
        "14"
    );
    assert_eq!(
        shown(
            "",
            "(loop |n : u32 = 3 -> u32|
                (if (== n 0_u32) 0 (+ n (recur n = (- n 1_u32)))))"
        ),
        "6"
    );
    assert_eq!(
        shown(
            "",
            "(loop |i : u32 = 0 -> u32|
                (match (> i 2_u32)
                    true  => i
                    false => (recur i = (+ i 1_u32))))"
        ),
        "3"
    );
}

#[test]
fn a_recur_not_in_tail_position_keeps_its_pass() {
    // #loop_value: each pass keeps its own parameters, read after the
    // recur returns
    assert_eq!(
        shown(
            "",
            "(loop |n : u32 = 3 -> u32|
                (if (== n 0_u32) 0 (+ (recur n = (- n 1_u32)) n)))"
        ),
        "6"
    );
    let sum = "(define sum_to = {fn |n : u32 -> u32|
        (if (== n 0_u32) 0 (+ (recur n = (- n 1_u32)) n))})";
    assert_eq!(shown(sum, "(sum_to 4_u32)"), "10");
}

#[test]
fn for_loops() {
    // #for_passes, #for_expansion, #for_parameters
    let r = run_main(
        "",
        "(for |i : u32 = 0| (< i 3_u32) (recur i = (+ i 1_u32)) (print (to_string i)))",
    );
    assert_eq!(r.ok(), "0\n1\n2\n");
    let r = run_main(
        "",
        "(for |i : u32 = 10| (< i 3_u32) (recur i = (+ i 1_u32)) (print \"never\"))",
    );
    assert_eq!(r.ok(), "");
    let r = run_main(
        "",
        "(for |i : u32 = 0 j : u32 = 10| (< i j) (recur (+ i 1_u32) (- j 1_u32))
            (print (`${a}-${b}` (to_string i) (to_string j))))",
    );
    assert_eq!(r.ok(), "0-10\n1-9\n2-8\n3-7\n4-6\n");
}

#[test]
fn structs_and_enums() {
    // #copy_source, #copy_override, #parameter_separator,
    // #shared_field_read, #accessor_functions
    let range = "(struct Range |start : i32 stop : i32 @ step : i32 = 1|)\n\
                 (define r = (Range 0 10))";
    assert_eq!(shown(range, "r.step"), "1");
    let r = run_main(
        range,
        "(do (let s = (Range ..r step = 2)) (print (`${a} ${b} ${c}` (to_string s.start) (to_string s.stop) (to_string s.step))))",
    );
    assert_eq!(r.ok(), "0 10 2\n");
    let span = "(struct Span |start : i32 stop : i32 = (+ start 10)|)";
    assert_eq!(
        shown(span, "(match (Span start = 5) (Span stop = s ..) => s)"),
        "15"
    );
    let ring = "(enum Shape Circle |name : string radius : f64| Square |name : string side : f64|)\n\
                (define ring : Shape = (Shape.Circle name = \"ring\" radius = 1.0))\n\
                (define box_shape : Shape = (Shape.Square name = \"box\" side = 2.0))";
    assert_eq!(shown(ring, "ring.name"), "ring");
    assert_eq!(shown(ring, "box_shape.name"), "box");
    let r = run_main(
        ring,
        "(do (let get_name = Shape.name) (print (get_name box_shape)) (print (get_name ring)))",
    );
    assert_eq!(r.ok(), "box\nring\n");
    let r = run_main(
        range,
        "(do (let get_stop = Range.stop) (print (to_string (get_stop r))))",
    );
    assert_eq!(r.ok(), "10\n");
}

#[test]
fn field_defaults_run_at_each_constructor_call() {
    // #default_evaluation, #call_evaluation_order, #copy_source: after the
    // arguments, in field order, and none for a field that ..source gives
    let r = run("(struct T |
             a : u8 = (do (print \"a\") 1_u8)
             b : u8 = (do (print \"b\") (+ a 1_u8))
             c : u8|)
         (define main = {fn |-> Unit| (do
             (let t = (T c = (do (print \"c\") 3)))
             (let u = (T c = 4 b = (do (print \"given\") 5)))
             (let v = (T ..t a = 9))
             (debug (list t u v)))})");
    assert_eq!(r.ok(), "c\na\nb\ngiven\na\n");
    assert_eq!(
        r.err,
        "(list\n    (main::T a = 1 b = 2 c = 3)\n    (main::T a = 1 b = 5 c = 4)\n    \
         (main::T a = 9 b = 2 c = 3))\n"
    );
    // #output_and_failure: a panic in a default is at its own place
    let r = run("(struct P |
             n : u8 = (panic \"no n\")|)
         (define main = {fn |-> Unit| (do (P) ())})");
    r.panics("explicit");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:2: panic (explicit): no n")
    );
}

#[test]
fn a_default_may_build_its_own_type() {
    // #field_defaults, #monomorphization: it is made once for its type
    // arguments, however often it is filled in
    let node = "(struct Node |n : u8 = 1 make : [-> Node] = {fn |-> Node| (Node n = 2)}|)";
    for (items, body, want) in [
        // the default is a function that nothing calls
        (node, "(do (let m = (Node)) (print (to_string m.n)))", "1\n"),
        (
            node,
            "(do (let m = (Node)) (let k = (m.make)) (print (to_string k.n)))",
            "2\n",
        ),
        // it would never end, but nothing runs it
        (
            "(struct S |x : [Option [Box S]] = (Option.Some (box (S)))|)",
            "(if false (do (S) ()) ())",
            "",
        ),
        // at two sets of type arguments
        (
            "(struct [N T] |v : T make : [-> [N T]] = {fn |-> [N T]| (N v = v)}|)",
            "(do
                (let a = (N v = 1_u8))
                (let b = (N v = \"s\"))
                (let a2 = (a.make))
                (let b2 = (b.make))
                (print (to_string a2.v))
                (print b2.v))",
            "1\ns\n",
        ),
        // two parameters trade places
        (
            "(struct [P A B] |make : [-> [P B A]] = {fn |-> [P B A]| (P [B] [A])} n : u8 = 7|)",
            "(do (let p = (P [u8] [string])) (let q = (p.make)) (print (to_string q.n)))",
            "7\n",
        ),
        // a variant's
        (
            "(enum Tree Leaf
                 Node |n : u8 make : [-> Tree] = {fn |-> Tree| (Tree.Node n = (+ n 1_u8))}|)",
            "(do
                (let t = (Tree.Node n = 1))
                (match t
                    (Tree.Node make = m ..) =>
                        (match (m) (Tree.Node n = n ..) => (print (to_string n)) _ => ())
                    (Tree.Leaf) => ()))",
            "2\n",
        ),
        // the constructor as a value leaves no field out
        // (#constructor_is_function)
        (
            node,
            "(do
                (let f = Node)
                (let m = (f 5 {fn |-> Node| (panic \"x\")}))
                (print (to_string m.n)))",
            "5\n",
        ),
    ] {
        let r = run_main(items, body);
        assert_eq!(r.ok(), want, "{items}\n{body}");
    }
    // two structs whose defaults build each other
    let r = run_main(
        "(struct A |make : [-> B] = {fn |-> B| (B)}|)
         (struct B |make : [-> A] = {fn |-> A| (A)}|)",
        "(do (let a = (A)) (let b = (a.make)) (debug b.make))",
    );
    r.ok();
    assert_eq!(r.err, "<fn main::B::make::=fn.0 [-> main::A]>\n");
    // one that runs itself, and ends (#default_evaluation)
    let field = "(struct Chain |n : u8 next : [Option [Box Chain]]";
    let filled = run_main(
        &format!(
            "{field} = (if (== n 0_u8)
                 (Option.None [[Box Chain]])
                 (Option.Some (box (Chain n = (- n 1_u8)))))|)"
        ),
        "(debug (Chain n = 2))",
    );
    let written = run_main(
        &format!("{field}|)"),
        "(debug (Chain n = 2 next = (Option.Some (box
            (Chain n = 1 next = (Option.Some (box
                (Chain n = 0 next = (Option.None [[Box Chain]])))))))))",
    );
    filled.ok();
    written.ok();
    assert_eq!(filled.err, written.err);
}

#[test]
fn a_default_that_never_ends_runs_out_of_stack() {
    // #resource_panics, #default_evaluation: at the constructor call that ran
    // out
    let r = run("(struct S |x : [Option [Box S]] = (Option.Some (box (S)))|)
         (define main = {fn |-> Unit| (do (S) ())})");
    r.panics("stack_overflow");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:1: panic (stack_overflow): out of stack: calls nest too deeply")
    );
}

#[test]
fn calls_at_other_types_that_do_not_grow() {
    // #no_growing_recursion: two parameters trade places
    let r = run(
        "(define trade = {fn [forall A B] |a : A b : B n : u32 -> u32|
             (if (== n 0_u32) 0_u32 (trade b a (- n 1_u32)))})
         (define main = {fn |-> Unit| (print (to_string (trade 1 \"x\" 3_u32)))})",
    );
    assert_eq!(r.ok(), "0\n");
    // an argument with no parameter in it adds no edge, and (max N 0) is N
    // (#normal_form)
    let r = run(
        "(define shift = {fn [forall A B] |a : A b : B n : u32 -> u32|
             (if (== n 0_u32) 0_u32 (shift (list 1_u8) a (- n 1_u32)))})
         (define pick = {fn [forall T (N : usize)] |x : T n : u32 -> usize|
             (if (== n 0_u32) (value_of [N]) (pick [T] [(max N 0)] x (- n 1_u32)))})
         (define main = {fn |-> Unit| (do
             (print (to_string (shift 1 \"x\" 3_u32)))
             (print (to_string (pick [u8] [7] 1 3_u32))))})",
    );
    assert_eq!(r.ok(), "0\n7\n");
    // each impl's parameter is the bare T, though a body calls the method at
    // a bigger type than its own (#repeat_error_site)
    let r = run("(trait [Show T] show : [T -> string])
         (impl [Show u8] show = {fn |n : u8 -> string| (to_string n)})
         (impl [forall T with [Show T]] [Show [List T]] show = {fn |xs : [List T] -> string|
             (fold xs \"\" {fn |out : string x : T -> string| (+ out (show x))})})
         (struct [Twig T] |value : T kids : [Grove T]|)
         (struct [Grove T] |twigs : [List [Twig T]]|)
         (impl [forall T with [Show T]] [Show [Twig T]]
             show = {fn |t : [Twig T] -> string| (+ (show t.value) (show t.kids))})
         (impl [forall T with [Show T]] [Show [Grove T]]
             show = {fn |g : [Grove T] -> string| (show g.twigs)})
         (define main = {fn |-> Unit| (do
             (let leaf = (Twig value = 2_u8 kids = (Grove twigs = (list [[Twig u8]]))))
             (print (show (Twig value = 1_u8 kids = (Grove twigs = (list leaf leaf))))))})");
    assert_eq!(r.ok(), "122\n");
    // go calls whichever impl its bound finds, and only gets the type that
    // impl has or a part of it (#method_dependencies)
    let r = run("(struct [W T] |inner : T|)
         (trait [Step A] step : [A u32 -> Unit])
         (define go = {fn [forall T with [Step T]] |x : T n : u32 -> Unit| (step x n)})
         (impl [Step u8] step = {fn |a : u8 n : u32 -> Unit| (print \"u8\")})
         (impl [forall T with [Step T]] [Step [W T]]
             step = {fn |a : [W T] n : u32 -> Unit|
                 (if (== n 0_u32) (go a.inner n) (go a (- n 1_u32)))})
         (define main = {fn |-> Unit| (go (W inner = (W inner = 1_u8)) 3_u32)})");
    assert_eq!(r.ok(), "u8\n");
    // the entries of one impl are functions of their own: a calls b at a
    // bigger type, and b calls neither
    let r = run("(trait [E A] a : [A u32 -> u32] b : [A -> u32])
         (impl [forall T] [E [List T]]
             a = {fn |x : [List T] n : u32 -> u32|
                 (if (== n 0_u32) (b (list x)) (a x (- n 1_u32)))}
             b = {fn |x : [List T] -> u32| 3_u32})
         (define main = {fn |-> Unit| (print (to_string (a (list 1_u8) 2_u32)))})");
    assert_eq!(r.ok(), "3\n");
    // so are the defaults of one struct: a's builds an S that fills in only b
    let r = run("(struct [S T] |
             a : [-> u32] = {fn |-> u32| (do
                 (let s = (S [[List T]] a = {fn |-> u32| 1_u32}))
                 (s.b))}
             b : [-> u32] = {fn |-> u32| 2_u32}|)
         (define main = {fn |-> Unit| (do (let s = (S [u8])) (print (to_string (s.a))))})");
    assert_eq!(r.ok(), "2\n");
}

#[test]
fn a_type_may_nest_deeply() {
    // #monomorphization: no limit on how deep the types of a copy are
    let deep = format!("{}u8{}", "[List ".repeat(60), "]".repeat(60));
    let r = run(&format!(
        "(define id = {{fn [forall T] |x : T -> T| x}})
         (define main = {{fn |-> Unit| (print (to_string (len (id (list [{deep}])))))}})"
    ));
    assert_eq!(r.ok(), "0\n");
    // the methods of the impls of lists take such a type apart
    let r = run(&format!(
        "(define main = {{fn |-> Unit|
             (print (to_string (== (list [{deep}]) (list [{deep}]))))}})"
    ));
    assert_eq!(r.ok(), "true\n");
    // so does a program's own impl, which only a bound proves
    let deep = format!("{}1_u8{}", "(W inner = ".repeat(100), ")".repeat(100));
    let r = run(&format!(
        "(struct [W T] |inner : T|)
         (trait [Depth A] depth_of : [A -> u32])
         (impl [Depth u8] depth_of = {{fn |a : u8 -> u32| 0_u32}})
         (impl [forall T with [Depth T]] [Depth [W T]]
             depth_of = {{fn |a : [W T] -> u32| (+ 1_u32 (depth_of a.inner))}})
         (define main = {{fn |-> Unit| (print (to_string (depth_of {deep})))}})"
    ));
    assert_eq!(r.ok(), "100\n");
}

#[test]
fn each_call_runs_the_impl_whose_bounds_hold() {
    // #several_headers_match, #bounds_separate_impls: Le and Lt keep the
    // impls apart
    let r = run("(struct [Dial (Max : usize)] |reading : usize|)
         (trait [Fits T] fits : [T -> string])
         (impl [forall (N : usize) with [Le N 7]] [Fits [Dial N]]
             fits = {fn |d : [Dial N] -> string| \"low\"})
         (impl [forall (N : usize) with [Lt 7 N]] [Fits [Dial N]]
             fits = {fn |d : [Dial N] -> string| \"high\"})
         (define high = {fn [forall (N : usize) with [Lt 9 N]] |d : [Dial N] -> string| (fits d)})
         (define main = {fn |-> Unit| (do
             (print (fits (Dial [5] reading = 1)))
             (print (fits (Dial [9] reading = 1)))
             (print (high (Dial [12] reading = 1))))})");
    assert_eq!(r.ok(), "low\nhigh\nhigh\n");
    // #bounds_prove_in_body: tell has only the bound of the second impl
    let r = run("(struct [W T] |inner : T|)
         (trait [A T] a : [T -> string])
         (trait [B T] b : [T -> string])
         (trait [Say T] say : [T -> string])
         (impl [B u8] b = {fn |x : u8 -> string| \"b\"})
         (impl [A i32] a = {fn |x : i32 -> string| \"a\"})
         (impl [forall T with [A T]] [Say [W T]]
             say = {fn |w : [W T] -> string| (+ \"by \" (a w.inner))})
         (impl [forall T with [B T]] [Say [W T]]
             say = {fn |w : [W T] -> string| (+ \"by \" (b w.inner))})
         (define tell = {fn [forall T with [B T]] |x : T -> string| (say (W inner = x))})
         (define main = {fn |-> Unit| (do
             (print (say (W inner = 1)))
             (print (tell 1_u8)))})");
    assert_eq!(r.ok(), "by a\nby b\n");
    // #lookup_by_inputs: the two impls give different outputs
    let r = run("(struct [W T] |inner : T|)
         (struct Size |n : i32|)
         (trait [Open T Out] given T open : [T -> Out])
         (impl [forall T with [Canonical T]] [Open [W T] string]
             open = {fn |w : [W T] -> string| (canonical w.inner)})
         (impl [Open [W Size] i32] open = {fn |w : [W Size] -> i32| w.inner.n})
         (define main = {fn |-> Unit|
             (print (to_string (+ 1 (open (W inner = (Size n = 4))))))})");
    assert_eq!(r.ok(), "5\n");
}

#[test]
fn an_output_may_keep_two_impls_apart() {
    // #several_headers_match, #lookup_by_inputs
    let types = "(struct [W T] |inner : T|)
         (struct Size |n : i32|)
         (trait [Open T Out] given T open : [T -> Out])
         (trait [Say T] say : [T -> string])
         (impl [Open u8 string] open = {fn |x : u8 -> string| \"opened\"})
         (impl [Open i32 i32] open = {fn |x : i32 -> i32| (+ x 1)})
         (impl [Open Size string] open = {fn |s : Size -> string| \"size\"})";
    let number = "(impl [forall T with [Open T i32]] [Say [W T]]
             say = {fn |w : [W T] -> string| (to_string (+ 1 (open w.inner)))})";
    let text = "(impl [forall T with [Open T string]] [Say [W T]]
             say = {fn |w : [W T] -> string| (+ \"s \" (open w.inner))})";
    for impls in [[number, text], [text, number]] {
        let r = run(&format!(
            "{types}{}
             (define tell = {{fn [forall T with [Open T string]] |x : T -> string|
                 (say (W inner = x))}})
             (define main = {{fn |-> Unit| (do
                 (print (say (W inner = 1)))
                 (print (say (W inner = 1_u8)))
                 (print (tell 1_u8)))}})",
            impls.concat()
        ));
        assert_eq!(r.ok(), "3\ns opened\ns opened\n");
    }
    // Size has no Canonical impl, and opens to a string
    let r = run(&format!(
        "{types}
         (impl [forall T with [Canonical T]] [Say [W T]]
             say = {{fn |w : [W T] -> string| (canonical w.inner)}})
         {number}{text}
         (define main = {{fn |-> Unit| (print (say (W inner = (Size n = 1))))}})"
    ));
    assert_eq!(r.ok(), "s size\n");
}

#[test]
fn a_repeated_goal_leaves_the_other_impls() {
    // #goal_stack, #several_headers_match: each cycle fails only the impl
    // that needs it, in either order of the two impls
    let own = "(impl [Ping [Crate Size]] ping = {fn |c : [Crate Size] -> string| \"its own\"})";
    let cycle = "(impl [forall T with [Pong [Crate T]]] [Ping [Crate T]]
             ping = {fn |c : [Crate T] -> string| \"cycle\"})";
    for impls in [[cycle, own], [own, cycle]] {
        let r = run(&format!(
            "(struct [Crate T] |item : T|)
             (struct Size |n : i32|)
             (trait [Ping T] ping : [T -> string])
             (trait [Pong T] pong : [T -> string])
             {}
             (impl [forall T with [Ping [Crate T]] [Canonical T]] [Pong [Crate T]]
                 pong = {{fn |c : [Crate T] -> string| \"cycle\"}})
             (define main = {{fn |-> Unit| (print (ping (Crate item = (Size n = 1))))}})",
            impls.concat()
        ));
        assert_eq!(r.ok(), "its own\n");
    }
    // [B2 [C Size]] fails while [A [C Size]] is being proved, and holds on
    // its own, so a cache of failed goals must not keep that failure
    let own = "(impl [A [C Size]] a = {fn |c : [C Size] -> string| \"its own\"})";
    let cycle = "(impl [forall T with [B1 [C T]]] [A [C T]]
             a = {fn |c : [C T] -> string| \"cycle\"})";
    for impls in [[cycle, own], [own, cycle]] {
        let r = run(&format!(
            "(struct [C T] |item : T|)
             (struct Size |n : i32|)
             (trait [None T])
             (trait [A T] a : [T -> string])
             (trait [B1 T])
             (trait [B2 T] b2 : [T -> string])
             {}
             (impl [forall T with [B2 [C T]] [None T]] [B1 [C T]])
             (impl [forall T with [A [C T]]] [B2 [C T]]
                 b2 = {{fn |c : [C T] -> string| (+ \"b2 over \" (a c))}})
             (define main = {{fn |-> Unit| (do
                 (print (a (C item = (Size n = 1))))
                 (print (b2 (C item = (Size n = 1)))))}})",
            impls.concat()
        ));
        assert_eq!(r.ok(), "its own\nb2 over its own\n");
    }
    // the spec's example: no impl of Ping or Pong ever holds
    let own = "(impl [Label [Crate u8]] label = {fn |c : [Crate u8] -> string| \"its own\"})";
    let cycle = "(impl [forall T with [Ping [Crate T]]] [Label [Crate T]]
             label = {fn |c : [Crate T] -> string| \"cycle\"})";
    for impls in [[cycle, own], [own, cycle]] {
        let r = run(&format!(
            "(struct [Crate T] |item : T|)
             (trait [Ping T] ping : [T -> string])
             (trait [Pong T] pong : [T -> string])
             (trait [Label T] label : [T -> string])
             (impl [forall T with [Pong [Crate T]]] [Ping [Crate T]]
                 ping = {{fn |c : [Crate T] -> string| \"cycle\"}})
             (impl [forall T with [Ping [Crate T]]] [Pong [Crate T]]
                 pong = {{fn |c : [Crate T] -> string| \"cycle\"}})
             {}
             (define main = {{fn |-> Unit| (print (label (Crate [u8] item = 1)))}})",
            impls.concat()
        ));
        assert_eq!(r.ok(), "its own\n");
    }
}

#[test]
fn a_generic_fn_literal_that_its_bounds_settle_is_a_value() {
    // #unsettled_type_parameter, #bounds_settle_outputs, #monomorphization: it
    // needs no type argument, wherever it stands
    let traits = "(trait [Un C E] given C un : [C -> E])
        (struct [Bx T] |v : T|)
        (impl [Un u8 string] un = {fn |x : u8 -> string| \"u\"})
        (impl [Un string char] un = {fn |x : string -> char| 'c'})
        (impl [forall T] [Un [Bx T] T] un = {fn |b : [Bx T] -> T| b.v})
        (define run = {fn |g : [u8 -> string] -> string| (g 1)})
        (define yes = true)";
    let lit = "{fn [forall E with [Un u8 E]] |c : u8 -> E| (un c)}";
    for (items, body, want) in [
        // an argument, a named one, a list's item, a field and a dropped item
        ("", "(debug (run LIT))", "\"u\"\n"),
        ("", "(debug (run g = LIT))", "\"u\"\n"),
        ("", "(debug (map (list 1_u8) LIT))", "(list \"u\")\n"),
        (
            "",
            "(debug (map (list LIT LIT) run))",
            "(list \"u\" \"u\")\n",
        ),
        (
            "(struct S |f : [u8 -> string]|)",
            "(do (let s = (S f = LIT)) (debug (s.f 1)))",
            "\"u\"\n",
        ),
        ("", "(do LIT (debug 1))", "1\n"),
        // a default: a field's, also in a generic type, a fn's and a loop's
        (
            "(struct [S T] |v : T @ f : [u8 -> string] = LIT|)",
            "(do (let s = (S true)) (debug (s.f 1)) (debug s.f))",
            "\"u\"\n<fn main::S::f::=fn.0 [bool] [string] [u8 -> string]>\n",
        ),
        (
            "(define h = {fn |g : [u8 -> string] = LIT -> string| (g 1)})",
            "(debug (h))",
            "\"u\"\n",
        ),
        (
            "",
            "(debug (loop |g : [u8 -> string] = LIT n : i32 = 0 -> string|
                (if (== n 0) (recur LIT 1) (g 1))))",
            "\"u\"\n",
        ),
        // a result, a define's value and a branch
        (
            "(define make = {fn |-> [u8 -> string]| LIT})",
            "(debug (run {make}))",
            "\"u\"\n",
        ),
        ("(define g = {do LIT})", "(debug (g 1))", "\"u\"\n"),
        ("", "(debug (run {if yes LIT LIT}))", "\"u\"\n"),
        (
            "",
            "(debug (run {match yes true => LIT _ => LIT}))",
            "\"u\"\n",
        ),
        // a block in the callee's place
        ("", "(debug ({do LIT} 1))", "\"u\"\n"),
        ("", "(debug ({if yes LIT LIT} 1))", "\"u\"\n"),
        ("", "(debug ({match yes _ => LIT} 1))", "\"u\"\n"),
        // its text has what settled its parameter (#function_text_form)
        (
            "",
            "(debug LIT)",
            "<fn main::main::fn.0 [string] [u8 -> string]>\n",
        ),
        // one parameter settles the next
        (
            "",
            "(debug ({do {fn [forall A B with [Un u8 A] [Un A B]] |x : u8 -> B|
                (un (un x))}} 1))",
            "'c'\n",
        ),
        // a value parameter
        (
            "(trait [Leng T (N : usize)] given T)
             (impl [Leng u8 5])",
            "(debug ({do {fn [forall (N : usize) with [Leng u8 N]] |-> usize| (value_of [N])}}))",
            "5\n",
        ),
        // in a generic fn, it has a copy in each copy of that fn
        (
            "(define h = {fn [forall T] |x : T -> T|
                 ({do {fn [forall E with [Un [Bx T] E]] |b : [Bx T] -> E| (un b)}} (Bx v = x))})",
            "(do (debug (h 1_u8)) (debug (h true)))",
            "1\ntrue\n",
        ),
        // it calls itself by its own name
        (
            "",
            "(debug ({do {fn go [forall E with [Un u8 E]] |c : u8 -> E|
                (if (== c 0_u8) (un c) (go (- c 1_u8)))}} 3))",
            "\"u\"\n",
        ),
        // it uses a generic let before it, at its own parameter
        (
            "",
            "(do
                (let k = {fn [forall A] |a : A -> A| (do (debug (list [A])) a)})
                (debug (run {fn [forall E with [Un u8 E]] |c : u8 -> E| (k (un c))})))",
            "(list [string])\n\"u\"\n",
        ),
    ] {
        let items = format!("{traits}\n{items}").replace("LIT", lit);
        let r = run_main(&items, &body.replace("LIT", lit));
        r.ok();
        assert_eq!(r.err, want, "{body}");
    }
}

#[test]
fn what_an_implied_bound_settles_runs() {
    // #bounds_settle_outputs, #supertraits_implied, #monomorphization
    let r = run("(trait [Open T Out] given T open : [T -> Out])
         (trait [Sub T U] with [Open T U] sub : [T -> u8])
         (trait [Both T U V] with [Open U V] [Open T U])
         (impl [Open u8 string] open = {fn |x : u8 -> string| \"o\"})
         (impl [Open string u16] open = {fn |x : string -> u16| 7})
         (impl [Sub u8 string] sub = {fn |x : u8 -> u8| x})
         (impl [Both u8 string u16])
         (define f = {fn [forall T U with [Sub T U]] |x : T -> U| (open x)})
         (define g = {fn [forall T U V with [Both T U V]] |x : T -> V| (open (open x))})
         (define main = {fn |-> Unit| (do
             (print (f 3_u8))
             (print (to_string (sub 3_u8)))
             (print (to_string (g 3_u8))))})");
    assert_eq!(r.ok(), "o\n3\n7\n");
}

#[test]
fn a_let_bound_generic_fn_that_its_bounds_settle_is_a_value() {
    // #unsettled_type_parameter, #bounds_settle_outputs, #monomorphization: the
    // let's name needs no type argument, wherever it is used
    let traits = "(trait [Un C E] given C un : [C -> E])
        (struct [Bx T] |v : T|)
        (impl [Un u8 string] un = {fn |x : u8 -> string| \"u\"})
        (impl [Un string char] un = {fn |x : string -> char| 'c'})
        (impl [forall T] [Un [Bx T] T] un = {fn |b : [Bx T] -> T| b.v})
        (define run = {fn |g : [u8 -> string] -> string| (g 1)})
        (define yes = true)";
    // the let around most of the bodies below
    let c = "(let c = {fn [forall E with [Un u8 E]] |x : u8 -> E| (un x)})";
    for (items, body, want) in [
        // an argument, a list's item, a field and a dropped item
        ("", "(do LET (debug (map (list 1_u8) c)))", "(list \"u\")\n"),
        ("", "(do LET (debug (run g = c)))", "\"u\"\n"),
        (
            "",
            "(do LET (debug (map (list c c) run)))",
            "(list \"u\" \"u\")\n",
        ),
        (
            "(struct S |f : [u8 -> string]|)",
            "(do LET (let s = (S f = c)) (debug (s.f 1)))",
            "\"u\"\n",
        ),
        ("", "(do LET c (debug 1))", "1\n"),
        // a let, with and without a type, and the let's own name again
        (
            "",
            "(do LET (let d = c) (let e : [u8 -> string] = c) (let c = c)
                (debug (list (d 1) (e 1) (c 1))))",
            "(list \"u\" \"u\" \"u\")\n",
        ),
        // a branch, the value of a do, and a do in the callee's place
        ("", "(do LET (debug (run {if yes c c})))", "\"u\"\n"),
        (
            "",
            "(do LET (debug (run {match yes true => c _ => c})))",
            "\"u\"\n",
        ),
        ("", "(debug (run {do LET c}))", "\"u\"\n"),
        ("", "(do LET (debug ({do c} 1)))", "\"u\"\n"),
        // a default, a loop, and in a closure
        (
            "",
            "(do LET (let h = {fn |g : [u8 -> string] = c -> string| (g 1)}) (debug (h)))",
            "\"u\"\n",
        ),
        (
            "",
            "(do LET (debug (loop |g : [u8 -> string] = c n : i32 = 0 -> string|
                (if (== n 0) (recur c 1) (g 1)))))",
            "\"u\"\n",
        ),
        (
            "",
            "(do LET (let k = {fn |-> [u8 -> string]| c}) (debug (run {k})))",
            "\"u\"\n",
        ),
        // the guards of a ditto arm and of its target
        (
            "(define f = {fn [forall T] |o : [Option T] n : u8 -> string| (do
                LET
                (match o
                    (Option.Some v) if (do (let d = c) (== (d n) \"z\")) => ditto
                    (Option.Some v) if (== (run c) \"u\") => \"some\"
                    _ => \"none\"))})",
            "(do (debug (f (Option.Some 1) 1)) (debug (f (Option.Some 'c') 1)))",
            "\"some\"\n\"some\"\n",
        ),
        (
            "(define f = {fn [forall T] |o : [Option T] -> bool| (match o
                (Option.Some v) if (do
                    (let c = {fn [forall E with [Un [Bx T] E]] |b : [Bx T] -> E| (un b)})
                    (let d = c)
                    (d (Bx v = v))
                    true) => ditto
                (Option.Some v) => true
                _ => false)})",
            "(do (debug (f (Option.Some 1))) (debug (f (Option.Some 'c'))))",
            "true\ntrue\n",
        ),
        // its text is that of the fn with its type argument
        // (#function_text_form)
        (
            "",
            "(do LET (debug c) (debug c [string]))",
            "<fn main::main::fn.0 [string] [u8 -> string]>\n\
             <fn main::main::fn.0 [string] [u8 -> string]>\n",
        ),
        // one parameter settles the next
        (
            "",
            "(do
                (let k = {fn [forall A B with [Un u8 A] [Un A B]] |x : u8 -> B| (un (un x))})
                (let d = k)
                (debug (d 1)))",
            "'c'\n",
        ),
        // a value parameter
        (
            "(trait [Leng T (N : usize)] given T)
             (impl [Leng u8 5])",
            "(do
                (let k = {fn [forall (N : usize) with [Leng u8 N]] |-> usize| (value_of [N])})
                (let d = k)
                (debug (d)))",
            "5\n",
        ),
        // in a generic fn: by an impl, and by a bound of that fn
        (
            "(define h = {fn [forall T] |x : T -> T| (do
                (let k = {fn [forall E with [Un [Bx T] E]] |b : [Bx T] -> E| (un b)})
                (let d = k)
                (d (Bx v = x)))})",
            "(do (debug (h 1_u8)) (debug (h true)))",
            "1\ntrue\n",
        ),
        (
            "(define h = {fn [forall T V with [Un T V]] |x : T -> [List V]| (do
                (let k = {fn [forall E with [Un T E]] |y : T -> [List E]| (list [E])})
                (let d = k)
                (d x))})",
            "(do (debug (h 1_u8)) (debug (h \"s\")))",
            "(list [string])\n(list [char])\n",
        ),
    ] {
        let fill = |text: &str| text.replace("LET", c);
        let r = run_main(&format!("{traits}\n{}", fill(items)), &fill(body));
        r.ok();
        assert_eq!(r.err, want, "{body}");
    }
}

#[test]
fn a_generic_fns_own_name_that_its_bounds_settle_is_a_value() {
    // #fn_name_per_call, #bounds_prove_in_body: the copy that runs, wherever the
    // fn is
    let traits = "(trait [Un C E] given C un : [C -> E])
        (impl [Un u8 string] un = {fn |x : u8 -> string| \"u\"})";
    let go = "{fn go [forall E with [Un u8 E]] |n : u8 -> E| (do
        (let h = go)
        (if (== n 0_u8) (un n) (h (- n 1_u8))))}";
    for (items, body, want) in [
        ("(define c = GO)", "(debug (c 2))", "\"u\"\n"),
        ("", "(do (let c = GO) (debug (c 2)))", "\"u\"\n"),
        ("", "(do (let c = GO) (let d = c) (debug (d 2)))", "\"u\"\n"),
        ("", "(debug (GO 2))", "\"u\"\n"),
        // in an impl's entry with a forall list of its own
        (
            "(trait [Rr T] rr : [[forall E with [Un u8 E]] T u8 -> E])
             (impl [Rr bool] rr = {fn go [forall E with [Un u8 E]] |t : bool n : u8 -> E| (do
                (let h = go)
                (if (== n 0_u8) (un n) (h t (- n 1_u8))))})",
            "(debug (rr true 2_u8))",
            "\"u\"\n",
        ),
        // in a closure, and in another generic fn, which has more copies
        (
            "",
            "(do
                (let c = {fn go [forall E with [Un u8 E]] |n : u8 -> E| (do
                    (let k = {fn |m : u8 -> E| (do (let h = go) (h m))})
                    (if (== n 0_u8) (un n) (k (- n 1_u8))))})
                (debug (c 2)))",
            "\"u\"\n",
        ),
        (
            "",
            "(do
                (let c = {fn go [forall E with [Un u8 E]] |n : u8 -> E| (do
                    (let k = {fn [forall A] |a : A m : u8 -> E| (do
                        (debug a)
                        (let h = go)
                        (h m))})
                    (if (== n 0_u8) (un n) (k true 0)))})
                (let d = c)
                (debug (d 2)))",
            "true\n\"u\"\n",
        ),
    ] {
        let fill = |text: &str| text.replace("GO", go);
        let r = run_main(&format!("{traits}\n{}", fill(items)), &fill(body));
        r.ok();
        assert_eq!(r.err, want, "{body}");
    }
}

#[test]
fn a_let_bound_generic_fn_as_a_value_uses_the_impl_the_types_chose() {
    // #bounds_settle_outputs: in f, only the second impl holds, so U is u8. In
    // its copy at u8 both do, and the copy keeps to U
    let items = |body: &str| {
        format!(
            "(trait [Pick T Out] given T pick : [T -> Out])
             (trait [Sh T])
             (impl [Sh u8])
             (struct [W T] |v : T|)
             (impl [forall T with [Sh T]] [Pick [W T] string] pick = {{fn |x : [W T] -> string| \"s\"}})
             (impl [forall T] [Pick [W T] u8] pick = {{fn |x : [W T] -> u8| 7}})
             (define g = {{fn [forall T U with [Pick [W T] U]] |y : [W T] -> U| (pick y)}})
             (define f = {{fn [forall T] |x : T -> u8| (do
                (let c = {{fn go [forall U with [Pick [W T] U]] |y : [W T] n : u8 = 0 -> U| (do
                    (let h = go)
                    (if (== n 0_u8) (pick y) (h y 0)))}})
                {body})}})"
        )
    };
    for body in [
        "(c (W v = x))",
        "(let d = c) (d (W v = x) 0)",
        "(let d = c) (d (W v = x) 1)",
        "({do c} (W v = x) 1)",
        "(let d = g [T]) (d (W v = x))",
    ] {
        let r = run_main(&items(body), "(debug (f 1_u8))");
        r.ok();
        assert_eq!(r.err, "7\n", "{body}");
    }
}

#[test]
fn a_generic_fn_that_never_comes_to_exist_is_never_called() {
    // #unsettled_type_parameter: no generic function can be passed, stored or
    // returned, so the code that calls one is made, but what should give it
    // never returns (#never_fits_anywhere)
    let programs = [
        // a parameter
        "(define h = {fn |g : [[forall T] T -> T] -> u8| (g (g 1_u8))})
         (define main = {fn |-> Unit| (debug (h (panic \"x\")))})",
        // one of a generic fn, and of a literal called where it is written
        "(define h = {fn [forall A] |g : [[forall T] T -> T] a : A -> A| (g a)})
         (define main = {fn |-> Unit| (debug (h (panic \"x\") 1_u8))})",
        "(define main = {fn |-> Unit|
             (debug ({fn [forall A] |g : [[forall T] T -> T] a : A -> A| (g a)}
                 (panic \"x\") 1_u8))})",
        // a captured one, also in a generic fn
        "(define h = {fn |g : [[forall T] T -> T] -> [-> u8]| {fn |-> u8| (g 1_u8)}})
         (define main = {fn |-> Unit| (debug ({h (panic \"x\")}))})",
        "(define h = {fn |g : [[forall T] T -> T] -> u8| (do
             (let k = {fn [forall U] |x : U -> U| (g x)})
             (k 1_u8))})
         (define main = {fn |-> Unit| (debug (h (panic \"x\")))})",
        // a parameter's default, a let and a define
        "(define h = {fn |g : [[forall T] T -> T] = (panic \"x\") -> u8| (g 1_u8)})
         (define main = {fn |-> Unit| (debug (h))})",
        "(define main = {fn |-> Unit| (do
             (let g : [[forall T] T -> T] = (panic \"x\"))
             (debug (g 1_u8)))})",
        "(define g : [[forall T] T -> T] = (panic \"x\"))
         (define main = {fn |-> Unit| (debug (g 1_u8))})",
        // a field, read and in a pattern, and its default
        "(struct S |f : [[forall T] T -> T]|)
         (define h = {fn |s : S -> u8| (s.f 1_u8)})
         (define main = {fn |-> Unit| (debug (h (S f = (panic \"x\"))))})",
        "(struct S |f : [[forall T] T -> T]|)
         (define h = {fn |s : S -> u8| (match s (S f = g) => (g 1_u8))})
         (define main = {fn |-> Unit| (debug (h (S f = (panic \"x\"))))})",
        "(struct S |f : [[forall T] T -> T] = (panic \"x\")|)
         (define main = {fn |-> Unit| (do (let s = (S)) (debug (s.f 1_u8)))})",
        // what a fn, a generic fn, a loop and a method give
        "(define make = {fn |-> [[forall T] T -> T]| (panic \"x\")})
         (define main = {fn |-> Unit| (debug ({make} 1_u8))})",
        "(define make = {fn [forall A] |a : A -> [[forall T] T -> T]| (panic \"x\")})
         (define main = {fn |-> Unit| (debug ({make 1_u8} 2_u8))})",
        "(define main = {fn |-> Unit|
             (debug ({loop |n : u8 = 1 -> [[forall T] T -> T]| (panic \"x\")} 1_u8))})",
        "(trait [Mk A] mk : [A -> [[forall T] T -> T]])
         (impl [Mk u8] mk = {fn |a : u8 -> [[forall T] T -> T]| (panic \"x\")})
         (define main = {fn |-> Unit| (debug ({mk 1_u8} 2_u8))})",
    ];
    for p in programs {
        let r = run(p);
        r.panics("explicit");
        assert_eq!(r.err, "", "{p}");
    }
    // one that calls itself forever
    let r = run("(define make = {fn |n : u8 -> [[forall T] T -> T]| (do
             (debug ({make n} 1_u8))
             (panic \"x\"))})
         (define main = {fn |-> Unit| (debug ({make 1} 1_u8))})");
    r.panics("stack_overflow");
}

#[test]
fn a_max_of_zeros_is_zero() {
    // #normal_form, #value_of: in the copy for two empty arrays
    let r = run("(struct [Bx (N : usize)] |xs : [Array u8 (+ N 1)]|)
         (define longer = {fn [forall (N : usize) (M : usize)]
             |a : [Array u8 N] b : [Array u8 M] -> usize| (value_of [(max N M)])})
         (struct [Two (N : usize) (M : usize)] |b : [Bx (max N M)]|)
         (define wide = {fn [forall (N : usize) (M : usize)]
             |t : [Two N M] -> [Bx (max N M)]| t.b})
         (define main = {fn |-> Unit| (do
             (let none : [Array u8 0] = (array [u8]))
             (print (to_string (longer none none)))
             (let b = (wide (Two [0] [0] b = (Bx [0] xs = (array 7_u8)))))
             (print (to_string b.xs.0)))})");
    assert_eq!(r.ok(), "0\n7\n");
}

#[test]
fn a_call_that_leaves_a_nested_parameter_out_runs() {
    // #nested_expressions_flatten, #omitted_arguments, #copy_source: in f, h
    // and k a parameter that the call does not give has a type that is left
    // nested. Every copy has a number there
    let r = run("(define g = {fn [forall (N : usize)]
             |a : [Array u8 N]
              b : [Option [Array u8 (+ N 1)]] = (Option.None [[Array u8 (+ N 1)]])
                 -> usize|
             (value_of [N])})
         (define f = {fn [forall (M : usize)] |x : [Array u8 (max M 3)] -> usize| (g x)})
         (struct [Bn (N : usize)] |n : u8 xs : [Array u8 (+ N 1)]|)
         (define h = {fn [forall (M : usize)] |b : [Bn (max M 3)] -> [Bn (max M 3)]|
             (Bn ..b n = 2)})
         (struct [Dn (N : usize)] |n : u8 xs : [Array u8 (+ N 1)] = (fill [(+ N 1)] 7_u8)|)
         (define k = {fn [forall (M : usize)] |a : [Array u8 M] -> [Dn (max M 3)]|
             (Dn [(max M 3)] n = 1)})
         (define main = {fn |-> Unit| (do
             (print (to_string (f [2] (array [u8] 1 2 3))))
             (let b = (h [2] (Bn [3] n = 7 xs = (array [u8] 4 5 6 9))))
             (print (to_string b.n))
             (print (to_string b.xs.3))
             (let d = (k (array [u8] 1 2 3 4 5)))
             (print (to_string d.xs.5)))})");
    assert_eq!(r.ok(), "3\n2\n9\n7\n");
}

#[test]
fn literal_offsets_combine_in_a_program_that_runs() {
    // #nested_expressions_flatten: (+ (- 8 N) 1) is (- 9 N)
    let r = run("(define f = {fn [forall (N : usize) with [Le N 8]]
             |pad : [Array u8 (- 8 N)] one : [Array u8 1] -> [Array u8 (- 9 N)]|
             (append pad one)})
         (define wide = {fn [forall (N : usize)] |xs : [Array u8 N] -> usize| (value_of [N])})
         (define g = {fn [forall (N : usize) with [Le N 8]]
             |pad : [Array u8 (- 8 N)] one : [Array u8 1] -> usize|
             (wide (append pad one))})
         (define main = {fn |-> Unit| (do
             (let p : [Array u8 5] = (array [u8] 1 2 3 4 5))
             (let all = (f [3] p (array 9_u8)))
             (print (to_string all.5))
             (print (to_string (g [3] p (array 9_u8))))
             (print (to_string (g [8] (array [u8]) (array 9_u8)))))})");
    assert_eq!(r.ok(), "9\n6\n1\n");
}

#[test]
fn padding_to_a_fixed_length_runs() {
    // #nested_expressions_flatten: (+ (- 8 N) N) is 8
    let r = run("(define f = {fn [forall (N : usize) with [Le N 8]]
             |pad : [Array u8 (- 8 N)] xs : [Array u8 N] -> [Array u8 8]|
             (append pad xs)})
         (define wide = {fn [forall (N : usize)] |xs : [Array u8 N] -> usize| (value_of [N])})
         (define main = {fn |-> Unit| (do
             (let three : [Array u8 3] = (array [u8] 7 8 9))
             (let all = (f [3] (array [u8] 0 0 0 0 0) three))
             (print (to_string all.7))
             (print (to_string (wide all)))
             (print (to_string (wide (f [0] all (array [u8]))))))})");
    assert_eq!(r.ok(), "9\n8\n8\n");
}

#[test]
fn a_struct_whose_field_has_no_type_in_generic_code_runs() {
    // #nested_expressions_flatten: in f and g the length of xs is no one
    // expression, but neither reads it. Every copy has a number there
    let r = run("(struct [Bx (N : usize)] |n : u8 xs : [Array u8 (+ N 1)]|)
         (define f = {fn [forall (M : usize)] |b : [Bx (max M 3)] -> u8|
             (match b (Bx n = n xs = _) => n)})
         (define g = {fn [forall (M : usize)] |b : [Bx (max M 3)] -> [Bx (max M 3)]|
             (match b (Bx ..) => b)})
         (define main = {fn |-> Unit| (do
             (let b = (Bx [3] n = 7 xs = (array [u8] 1 2 3 4)))
             (let c = (g [2] b))
             (print (to_string (f [2] b)))
             (print (to_string c.xs.3)))})");
    assert_eq!(r.ok(), "7\n4\n");
}

/// Types and impls for the tests of a sum that overflows in an impl's output:
/// a W of a u8 has no Leng impl, since its length does not fit.
const TOO_LONG: &str = "(struct [W T] |inner : T|)
    (trait [Leng T (N : usize)] given T)
    (impl [Leng u8 4294967295])
    (impl [Leng bool 7])
    (impl [forall T (N : usize) with [Leng T N]] [Leng [W T] (+ N 1)])
    (trait [Who T U (N : usize)] given T who : [T -> U])\n";

/// A Who impl that a too long W leaves out, as the first of two.
const WHO_FIRST: &str = "(impl [forall T (N : usize) with [Leng [W T] N]] [Who [Option T] u8 N]
        who = {fn |x : [Option T] -> u8| 1})\n";

#[test]
fn a_copy_passes_over_an_impl_whose_output_does_not_fit() {
    // #value_argument_fits_kind, #several_headers_match: the type pass takes
    // the second impl, and so does the copy
    let long = "(impl [forall T (N : usize) with [Leng T N] [Le 4294967295 N]]
             [Who [Option T] string N] who = {fn |x : [Option T] -> string| \"second\"})\n";
    let any = "(impl [forall T] [Who [Option T] string 1]
             who = {fn |x : [Option T] -> string| \"second\"})\n";
    let first_of_two = "(impl [forall T (N : usize) with [Leng [W T] N] [Le 1 N]]
             [Who [Option T] u8 N] who = {fn |x : [Option T] -> u8| 1})\n";
    let both = "(define main = {fn |-> Unit| (do
             (print (who (Option.None [u8])))
             (print (to_string (who (Option.None [bool])))))})";
    let one = "(define main = {fn |-> Unit| (print (who (Option.None [u8])))})";
    for (impls, main, out) in [
        ([WHO_FIRST, long], both, "second\n1\n"),
        ([first_of_two, long], both, "second\n1\n"),
        ([WHO_FIRST, any], one, "second\n"),
    ] {
        let r = run(&format!("{TOO_LONG}{}{main}", impls.concat()));
        assert_eq!(r.ok(), out);
    }
    // the goal is proved where a generic fn is called
    let r = run(&format!(
        "{TOO_LONG}{WHO_FIRST}{any}
         (define use = {{fn [forall T (N : usize) with [Who T string N]] |x : T -> Unit|
             (print (who x))}})
         (define main = {{fn |-> Unit| (use (Option.None [u8]))}})"
    ));
    assert_eq!(r.ok(), "second\n");
    // it would be below 0, but the bound that proves the - fails first
    // (#subtraction_needs_bound)
    let r = run("(struct [W T] |inner : T|)
         (trait [Leng T (N : usize)] given T)
         (impl [Leng u8 0])
         (impl [forall T (N : usize) with [Leng T N] [Lt 0 N]] [Leng [W T] (- N 1)])
         (trait [Who T U (N : usize)] given T who : [T -> U])
         (impl [forall T (N : usize) with [Leng [W T] N]] [Who [Option T] u8 N]
             who = {fn |x : [Option T] -> u8| 1})
         (impl [forall T] [Who [Option T] string 1]
             who = {fn |x : [Option T] -> string| \"second\"})
         (define main = {fn |-> Unit| (print (who (Option.None [u8])))})");
    assert_eq!(r.ok(), "second\n");
    // debug asks for a Canonical impl that the type pass never looked for
    let r = run(&format!(
        "{TOO_LONG}(impl [Leng i8 4])
         (impl [forall T with [Leng [W T] 5]] [Canonical [W T]]
             canonical = {{fn |w : [W T] -> string| \"own\"}})
         (define main = {{fn |-> Unit| (do
             (debug (W inner = 1_u8))
             (debug (W inner = 1_i8)))}})"
    ));
    assert_eq!(r.ok(), "");
    assert_eq!(r.err, "(main::W [u8] inner = 1)\nown\n");
}

#[test]
fn a_method_subtracts_by_the_bound_of_its_trait() {
    // #subtraction_needs_bound, #supertraits_implied, #method_is_generic
    let r = run("(trait [Items T (N : usize)] given T with [Lt 0 N]
             items : [T -> [Array u8 N]]
             others : [T -> [Array u8 (- N 1)]]
             last = {fn |x : T -> [Array u8 1]| (take [1] [(- N 1)] (items x))})
         (impl [Items bool 2]
             items = {fn |b : bool -> [Array u8 2]| (array [u8] 1 2)}
             others = {fn |b : bool -> [Array u8 1]| (rest (items b))})
         (define main = {fn |-> Unit| (do
             (print (to_string (at [0] (others true))))
             (print (to_string (at [0] (last true)))))})");
    assert_eq!(r.ok(), "2\n1\n");
}

#[test]
fn an_alias_and_a_trait_that_name_each_other_run() {
    // #recursive_alias: a method of Aa takes a Ty, whose bound names Aa
    let ty = "(type [Ty T (N : usize)] = [[forall V with [Aa V N]] V T -> [Array u8 N]])";
    let aa = "(trait [Aa T (N : usize)] given T aa : [T [Ty T N] -> u8])";
    for items in [[ty, aa], [aa, ty]] {
        let r = run_main(&items.join("\n"), "(print \"hi\")");
        assert_eq!(r.ok(), "hi\n");
    }
}

#[test]
fn an_expression_is_at_most_itself() {
    // #facts_in_scope, #goals_at_call
    let r = run(
        "(define cut = {fn [forall (K : usize) (L : usize) with [Le K L]]
             |xs : [Array u8 L] -> [Array u8 K]| (take [K] [(- L K)] xs)})
         (define f = {fn [forall (N : usize) (M : usize)]
             |a : [Array u8 N] b : [Array u8 M] -> [Array u8 (+ N M)]|
             (cut [(+ N M)] (append a b))})
         (define main = {fn |-> Unit|
             (print (to_string (len (f (array 1_u8) (array 2_u8 3_u8)))))})",
    );
    assert_eq!(r.ok(), "3\n");
    // #lt_le_supertraits: the outputs of an impl, and then an impl's bound
    let r = run(
        "(struct [Two (N : usize) (M : usize)] |a : [Array u8 N] b : [Array u8 M]|)
         (trait [Fit T (A : usize) (B : usize)] given T with [Le A B]
             fit : [T -> usize])
         (impl [forall (N : usize) (M : usize)] [Fit [Two N M] (+ N M) (+ M N)]
             fit = {fn |t : [Two N M] -> usize| (value_of [(+ N M)])})
         (trait [Pre T U] pre : [T U -> usize])
         (impl [forall (A : usize) (B : usize) with [Le A B]]
             [Pre [Array u8 A] [Array u8 B]]
             pre = {fn |a : [Array u8 A] b : [Array u8 B] -> usize|
                 (value_of [(- B A)])})
         (define g = {fn [forall (N : usize) (M : usize)]
             |a : [Array u8 (+ N M)] b : [Array u8 (+ M N)] -> usize| (pre a b)})
         (define main = {fn |-> Unit| (do
             (print (to_string (fit (Two a = (array 1_u8) b = (array 2_u8 3_u8)))))
             (print (to_string
                 (g [1] [2] (array 1_u8 2_u8 3_u8) (array 1_u8 2_u8 3_u8)))))})",
    );
    assert_eq!(r.ok(), "3\n0\n");
}

#[test]
fn a_copy_takes_the_impl_that_its_generic_body_took() {
    // #sum_overflow is not checked in a copy. Until it is, a sum in an impl's
    // output that overflows only there must not lead to another impl than the
    // type pass took for the body: its output has another type
    let long = "(impl [forall T (N : usize) with [Leng T N] [Le 4294967295 N]]
             [Who [Option T] string N] who = {fn |x : [Option T] -> string| \"second\"})\n";
    let r = run(&format!(
        "{TOO_LONG}{WHO_FIRST}{long}
         (define use = {{fn [forall T (N : usize) with [Leng T N]] |x : [Option T] -> u8|
             (who x)}})
         (define by = {{fn [forall T U (N : usize) with [Who T U N]] |x : T -> U| (who x)}})
         (define over = {{fn [forall T (N : usize) with [Leng T N]] |x : [Option T] -> u8|
             (by x)}})
         (define main = {{fn |-> Unit| (do
             (print (who (Option.None [u8])))
             (print (to_string (use (Option.None [u8]))))
             (print (by (Option.None [u8])))
             (print (to_string (over (Option.None [u8])))))}})"
    ));
    assert_eq!(r.ok(), "second\n1\nsecond\n1\n");
    // the same for the goals inside a goal: here one of each kind
    let r = run(&format!(
        "{TOO_LONG}{WHO_FIRST}{long}
         (trait [Two T U (N : usize) (M : usize)] given T two : [T -> U])
         (impl [forall T U (N : usize) (M : usize) with [Who [Option u8] U N] [Leng [W T] M]]
             [Two T [Option U] N M]
             two = {{fn |x : T -> [Option U]| (Option.Some (who (Option.None [u8])))}})
         (define use = {{fn [forall T (N : usize) with [Leng T N]] |x : T -> [Option string]|
             (two x)}})
         (define main = {{fn |-> Unit| (debug (use 1_u8))}})"
    ));
    assert_eq!(r.ok(), "");
    assert_eq!(r.err, "(Option.Some [string] value = \"second\")\n");
    // sums that overflow more than once on the way, and a fact about them
    let r = run(&format!(
        "{TOO_LONG}
         (impl [forall T (N : usize) (M : usize) with [Leng [W T] N] [Leng [W [W T]] M] [Lt N M]]
             [Who [Option T] string (+ N M)] who = {{fn |x : [Option T] -> string| \"both\"}})
         (define use = {{fn [forall T (N : usize) with [Leng T N]] |x : [Option T] -> string|
             (who x)}})
         (define main = {{fn |-> Unit| (print (use (Option.None [u8])))}})"
    ));
    assert_eq!(r.ok(), "both\n");
}

/// Types and impls for the tests of two impls that an output keeps apart: a u8
/// has a string for its Got, and so only the second Who impl.
const GOT: &str = "(struct [W T] |inner : T|)
    (trait [Got T U] given T)
    (impl [Got u8 string])
    (impl [Got bool [Array u8 4]])
    (trait [Leng T (N : usize)] given T)
    (impl [Leng u8 4])
    (impl [Leng bool 4])\n";

#[test]
fn a_copy_passes_over_an_impl_whose_bound_gives_another_output() {
    // #lookup_by_inputs, #several_headers_match: string is no [Array u8 N],
    // though only the next bound settles N
    let who = "(trait [Who T (N : usize)] given T who : [T -> string])
         (impl [forall T (N : usize) with [Got T [Array u8 N]] [Leng T N]] [Who [W T] (+ N 1)]
             who = {fn |x : [W T] -> string| \"first\"})
         (impl [forall T with [Got T string]] [Who [W T] 5]
             who = {fn |x : [W T] -> string| \"second\"})\n";
    let r = run(&format!(
        "{GOT}{who}
         (define by = {{fn [forall T (N : usize) with [Who T N]] |x : T -> string| (who x)}})
         (define main = {{fn |-> Unit| (do
             (print (who (W inner = 1_u8)))
             (print (who (W inner = true)))
             (print (by (W inner = 1_u8)))
             (print (by (W inner = true))))}})"
    ));
    assert_eq!(r.ok(), "second\nfirst\nsecond\nfirst\n");
    // debug finds the Canonical impl by the Who impl's output
    let r = run(&format!(
        "{GOT}{who}
         (impl [forall T with [Who [W T] 5]] [Canonical [W T]]
             canonical = {{fn |x : [W T] -> string| (who x)}})
         (define main = {{fn |-> Unit| (debug (W inner = 1_u8))}})"
    ));
    assert_eq!(r.ok(), "");
    assert_eq!(r.err, "second\n");
    // a method that the trait's own body calls
    let r = run(&format!(
        "{GOT}
         (trait [Who T (N : usize)] given T
             name : [T -> string]
             who = {{fn |x : T -> string| (+ (name x) (to_string (value_of [N])))}})
         (impl [forall T (N : usize) with [Got T [Array u8 N]] [Leng T N]] [Who [W T] (+ N 1)]
             name = {{fn |x : [W T] -> string| \"first\"}})
         (impl [forall T with [Got T string]] [Who [W T] 5]
             name = {{fn |x : [W T] -> string| \"second\"}})
         (define main = {{fn |-> Unit| (print (who (W inner = 1_u8)))}})"
    ));
    assert_eq!(r.ok(), "second5\n");
    // a method with a forall list of its own
    let r = run(&format!(
        "{GOT}
         (trait [Who T (N : usize)] given T
             who : [[forall S (K : usize) with [Leng S K]] T S -> string])
         (impl [forall T (N : usize) with [Got T [Array u8 N]] [Leng T N]] [Who [W T] (+ N 1)]
             who = {{fn [forall S (K : usize) with [Leng S K]] |x : [W T] y : S -> string|
                 \"first\"}})
         (impl [forall T with [Got T string]] [Who [W T] 5]
             who = {{fn [forall S (K : usize) with [Leng S K]] |x : [W T] y : S -> string|
                 (to_string (value_of [K]))}})
         (define main = {{fn |-> Unit| (print (who (W inner = 1_u8) true))}})"
    ));
    assert_eq!(r.ok(), "4\n");
    // no later bound settles N: the wrong impl gave another output, so that no
    // impl was left for top
    let r = run(&format!(
        "{GOT}
         (trait [Who T (N : usize)] given T)
         (impl [forall T (N : usize) with [Got T [Array u8 N]]] [Who [W T] (+ N 1)])
         (impl [forall T with [Got T string]] [Who [W T] 5])
         (trait [Top T (N : usize)] given T top : [T -> string])
         (impl [forall T (N : usize) with [Who [W T] N]] [Top T (+ N 1)]
             top = {{fn |x : T -> string| (to_string (value_of [N]))}})
         (define main = {{fn |-> Unit| (do (print (top 1_u8)) (print (top true)))}})"
    ));
    assert_eq!(r.ok(), "5\n5\n");
}

#[test]
fn a_copy_looks_at_what_is_known_of_an_open_output() {
    // the sum in Top's output does not settle M, but the bound still names an
    // array. So the copy takes the first Who impl, as its generic body did,
    // though the length of a W of a u8 overflows (#sum_overflow, not checked
    // yet) and the second one holds
    let r = run(&format!(
        "{TOO_LONG}
         (impl [forall T (N : usize) with [Leng [W T] N]] [Who [Option T] [Array u8 3] N]
             who = {{fn |x : [Option T] -> [Array u8 3]| (fill [3] 1_u8)}})
         (impl [forall T (N : usize) with [Leng T N] [Le 4294967295 N]]
             [Who [Option T] string N] who = {{fn |x : [Option T] -> string| \"second\"}})
         (trait [Top T (N : usize)] given T top : [T -> string])
         (impl [forall T (M : usize) (N : usize) with [Who [Option T] [Array u8 M] N]]
             [Top T (+ M N)]
             top = {{fn |x : T -> string| (to_string (len (who (Option.Some x))))}})
         (define use = {{fn [forall T (N : usize) with [Leng T N]] |x : T -> string| (top x)}})
         (define main = {{fn |-> Unit| (print (use 1_u8))}})"
    ));
    assert_eq!(r.ok(), "3\n");
}

#[test]
fn an_impl_of_a_supertrait_may_count_on_the_impl_that_needs_it() {
    // #supertraits_required, #goal_stack
    let r = run("(struct [Crate T] |item : T|)
         (trait [Top T] top : [T -> string])
         (trait [Sup T] with [Top T])
         (trait [Sub T] with [Sup T])
         (impl [forall T with [Sub [Crate T]]] [Sup [Crate T]])
         (impl [forall T] [Sub [Crate T]])
         (impl [forall T] [Top [Crate T]] top = {fn |x : [Crate T] -> string| \"top\"})
         (define f = {fn [forall T with [Sub T]] |x : T -> string| (top x)})
         (define main = {fn |-> Unit| (print (f (Crate item = 1_u8)))})");
    assert_eq!(r.ok(), "top\n");
}

#[test]
fn an_impl_that_another_counts_on_proves_the_lt_further_up() {
    // #supertraits_required, #lt_le_supertraits
    let r = run("(struct [Bx T (N : usize)] |xs : [Array T N]|)
         (trait [Sup T (N : usize)] given T with [Lt 0 N]
             items : [T -> [Array u8 N]]
             fewer = {fn |t : T -> [Array u8 1]| (take [1] [(- N 1)] (items t))})
         (trait [Sub T (N : usize)] given T with [Sup T N])
         (impl [forall T (N : usize) with [Sub [Bx T N] N]] [Sup [Bx T N] N]
             items = {fn |b : [Bx T N] -> [Array u8 N]| (fill [N] 0_u8)})
         (impl [forall T (N : usize) with [Lt 0 N]] [Sub [Bx T N] N])
         (define main = {fn |-> Unit|
             (print (to_string (at [0] (fewer (Bx [u8] [1] xs = (array 1_u8))))))})");
    assert_eq!(r.ok(), "0\n");
}

#[test]
fn bounds_in_another_order_run() {
    // #forall_bounds
    let r = run("(trait [Aa T] aa : [T -> u8])
         (trait [Bb T] bb : [T -> u8])
         (impl [Aa u8] aa = {fn |x : u8 -> u8| 1})
         (impl [Bb u8] bb = {fn |x : u8 -> u8| 2})
         (define a : [[forall T with [Aa T] [Bb T]] T -> u8] =
             {fn [forall T with [Bb T] [Aa T]] |x : T -> u8| (aa x)})
         (define b : [[forall T with [Aa T] [Aa T]] T -> u8] =
             {fn [forall T with [Aa T]] |x : T -> u8| (aa x)})
         (trait [M T] m : [[forall U with [Aa U] [Bb U]] T U -> u8])
         (impl [M u8] m = {fn [forall U with [Bb U] [Aa U]] |t : u8 u : U -> u8| (+ (aa u) (bb u))})
         (define main = {fn |-> Unit| (do
             (print (to_string (a 1_u8)))
             (print (to_string (b 1_u8)))
             (print (to_string (m 1_u8 2_u8))))})");
    assert_eq!(r.ok(), "1\n1\n3\n");
}

#[test]
fn a_bound_that_another_implies_runs() {
    // #forall_bounds, #supertraits_implied, #bounds_settle_outputs
    let r = run("(trait [Aa T] aa : [T -> u8])
         (trait [Sub T] with [Aa T])
         (impl [Aa u8] aa = {fn |x : u8 -> u8| x})
         (impl [Sub u8])
         (define f : [[forall T with [Sub T]] T -> u8] =
             {fn [forall T with [Sub T] [Aa T]] |x : T -> u8| (aa x)})
         (trait [M T] m : [[forall U with [Sub U]] T U -> u8])
         (impl [M u8] m = {fn [forall U with [Sub U] [Aa U]] |t : u8 u : U -> u8| (aa u)})
         (trait [Open T Out] given T open : [T -> Out])
         (trait [Opens T U] with [Open T U])
         (impl [Open u8 string] open = {fn |x : u8 -> string| \"o\"})
         (impl [Opens u8 string])
         (define g : [[forall T U with [Opens T U]] T -> U] =
             {fn [forall T U with [Open T U] [Opens T U]] |x : T -> U| (open x)})
         (define main = {fn |-> Unit| (do
             (print (to_string (f 3_u8)))
             (print (to_string (m 1_u8 4_u8)))
             (print (g 3_u8)))})");
    assert_eq!(r.ok(), "3\n4\no\n");
}

#[test]
fn copies_whose_bounds_trade_places_end() {
    // #forall_bounds, #monomorphization, #no_growing_recursion: Ab and Ba are
    // one type, which each call writes the other way round. Another order may
    // cost a copy more, but no copies without end
    let items = "(trait [Aa T] aa : [T -> u8])
        (trait [Bb T] bb : [T -> u8])
        (trait [Cv T U] cv : [T U -> u8])
        (type Ab = [[[forall T with [Aa T] [Bb T]] T -> u8] -> u8])
        (type Ba = [[[forall U with [Bb U] [Aa U] [Bb U]] U -> u8] -> u8])
        (define ab : Ab = {fn |g : [[forall T with [Aa T] [Bb T]] T -> u8] -> u8| 1})
        (define ba : Ba = {fn |g : [[forall T with [Bb T] [Aa T] [Bb T]] T -> u8] -> u8| 2})
        (struct [W T] |x : T|)
        (trait [Word T] word : [T -> string])
        (impl [forall T] [Word [W T]] word = {fn |x : [W T] -> string| \"w\"})
        (define swap = {fn [forall T U with [Word T] [Word U]] |t : T u : U n : u32 -> string|
            (if (== n 0_u32) (word t) (swap u t (- n 1_u32)))})
        (define lists = {fn [forall T U] |t : T u : U
                g : [[[forall V with [Cv V T] [Cv V U]] V -> u8] -> u8] n : u32 -> string|
            (if (== n 0_u32) \"lists\" (lists u t g (- n 1_u32)))})
        (define both = {fn [forall T] |t : T n : u32 -> string|
            (if (== n 0_u32) \"both\" (if (== n 1_u32) (both ab 0_u32) (both ba (- n 1_u32))))})
        (trait [Step T U] step : [T U u32 -> string])
        (define go = {fn [forall T U with [Step T U]] |t : T u : U n : u32 -> string| (step t u n)})
        (impl [forall T U] [Step [W T] [W U]] step = {fn |t : [W T] u : [W U] n : u32 -> string|
            (if (== n 0_u32) \"step\" (go u t (- n 1_u32)))})
        (trait [Open T Out] given T open : [T -> Out])
        (impl [Open u8 Ab] open = {fn |x : u8 -> Ab| ab})
        (define outs = {fn [forall T U with [Open T U]] |x : T y : U n : u32 -> [List U]|
            (if (== n 0_u32) (list y (open x)) (outs x (open x) (- n 1_u32)))})";
    for (call, want) in [
        ("(swap (W x = ab) (W x = ba) 201_u32)", "w"),
        (
            "(lists ab ba {fn |g : [[forall V with [Cv V Ba] [Cv V Ab]] V -> u8] -> u8| 3} 201_u32)",
            "lists",
        ),
        (
            "(lists 1_u8 \"s\" {fn |g : [[forall V with [Cv V string] [Cv V u8]] V -> u8] -> u8| 3} 201_u32)",
            "lists",
        ),
        ("(both ab 200_u32)", "both"),
        ("(go (W x = ab) (W x = ba) 201_u32)", "step"),
        (
            "(do
                (let f = {fn f [forall T U] |t : T u : U n : u32 -> string|
                    (if (== n 0_u32) \"let\" (f u t (- n 1_u32)))})
                (f ab ba 201_u32))",
            "let",
        ),
        // the impl gives a Ab where the argument is a Ba
        ("(to_string (len (outs 1_u8 ba 201_u32)))", "2"),
    ] {
        let r = run_main(items, &format!("(print {call})"));
        assert_eq!(r.ok(), format!("{want}\n"), "{call}");
    }
}

#[test]
fn a_method_far_up_runs() {
    // #supertraits_implied, #supertraits_required: 70 traits up, called through
    // the bound, with a - that a fact up there proves
    let mut items = String::from(
        "(trait [S0 T (N : usize)] given T with [Lt 0 N] s : [T -> [Array u8 N]])
        (impl [S0 bool 3] s = {fn |x : bool -> [Array u8 3]| (array 7_u8 8_u8 9_u8)})\n",
    );
    for k in 1..=70 {
        items += &format!(
            "(trait [S{k} T (N : usize)] given T with [S{} T N]) (impl [S{k} bool 3])\n",
            k - 1
        );
    }
    items += "(define last = {fn [forall T (N : usize) with [S70 T N]] |x : T -> usize|
        (value_of [(- N 1)])})
        (define all = {fn [forall T (N : usize) with [S70 T N]] |x : T -> [Array u8 N]| (s x)})";
    let r = run_main(
        &items,
        "(do (print (to_string (last true))) (print (to_string (len (all true)))))",
    );
    assert_eq!(r.ok(), "2\n3\n");
}

#[test]
fn any_function_of_its_type_is_main() {
    // #main_type
    let items = "(define d = {fn |-> Unit| (print \"d\")})
        (define mk = {fn |s : string -> [-> Unit]| {fn |-> Unit| (print s)}})
        (define id = {fn [forall T] |x : T -> T| x})
        (define any = {fn [forall T] |-> Unit| (debug (list [T]))})
        (trait [Go T] go : [-> Unit])
        (impl [Go u8] go = {fn |-> Unit| (print \"go\")})
        (trait [Op U V] given U op : [U -> V])
        (impl [Op u8 u32] op = {fn |x : u8 -> u32| 7})
        (define pick = {fn [forall V with [Op u8 V]] |-> Unit| (debug (op [u8] [V] 1))})
        (struct S |f : [-> Unit]|)
        (define s = (S f = d))
        (type Run = [-> Unit])
        (type Nil = Unit)";
    for (main, out, err) in [
        ("= d", "d\n", ""),
        ("= later", "later\n", ""),
        ("= {do (print \"a\") d}", "a\nd\n", ""),
        ("= {if true d (panic \"no\")}", "d\n", ""),
        ("= {match 1 2 => d _ => {mk \"m\"}}", "m\n", ""),
        (
            "= {loop |i : u32 = 0 -> [-> Unit]| {if (== i 2_u32) d {recur (+ i 1_u32)}}}",
            "d\n",
            "",
        ),
        ("= {mk \"made\"}", "made\n", ""),
        ("= {id d}", "d\n", ""),
        ("= {unbox (box d)}", "d\n", ""),
        // #closures
        (
            "= {do (let s = \"kept\") {fn |-> Unit| (print s)}}",
            "kept\n",
            "",
        ),
        ("= s.f", "d\n", ""),
        ("= go [u8]", "go\n", ""),
        ("= any [u8]", "", "(list [u8])\n"),
        ("= pick", "", "7\n"),
        (
            "= {do {fn [forall V with [Op u8 V]] |-> Unit| (debug (op [u8] [V] 1))}}",
            "",
            "7\n",
        ),
        (": [-> Unit] = d", "d\n", ""),
        (": Run = d", "d\n", ""),
        (": Run = {fn |-> Nil| (print \"n\")}", "n\n", ""),
        // #define_fn_path
        (
            "= {do {fn go |-> Unit| (debug go)}}",
            "",
            "<fn main::main::go [-> Unit]>\n",
        ),
    ] {
        let r = run(&format!(
            "{items}\n(define main {main})\n(define later = {{fn |-> Unit| (print \"later\")}})"
        ));
        assert_eq!(r.ok(), out, "{main}");
        assert_eq!(r.err, err, "{main}");
    }
    // one of another module
    let r = eval::with_stack(|| {
        common::run_project(&common::project(&[
            ("main", "(mod lib::util)\n(define main = util::go)"),
            (
                "lib::util",
                "(export go)\n(define go = {fn |-> Unit| (print \"util\")})",
            ),
        ]))
    });
    assert_eq!(r.ok(), "util\n");
}

#[test]
fn mains_value_is_evaluated_as_any_defines() {
    // #define_evaluation_order: once, in its place among the defines
    let r = run("(define a : u8 = (do (print \"a\") 1))
        (define main = {do (print \"main\") {fn |-> Unit| (print \"run\")}})
        (define z : u8 = (do (print \"z\") (main) 2))");
    assert_eq!(r.ok(), "a\nmain\nz\nrun\nrun\n");
    // #exit_codes: a panic in it stops the program there
    for main in [
        "{do (panic \"no\") {fn |-> Unit| (print \"run\")}}",
        "(panic \"no\")",
    ] {
        let r = run(&format!(
            "(define a : u8 = (do (print \"a\") 1))
            (define main = {main})
            (define z : u8 = (do (print \"z\") 2))"
        ));
        r.panics("explicit");
        assert_eq!(r.out, "a\n", "{main}");
        let want = "src/main.tsc:2: panic (explicit): no";
        assert_eq!(r.failure.as_deref(), Some(want), "{main}");
    }
    // one in the call has the line of the form that panicked
    let r = run("(define main = d)\n(define d = {fn |-> Unit|\n(panic \"no\")})");
    r.panics("explicit");
    assert_eq!(
        r.failure.as_deref(),
        Some("src/main.tsc:3: panic (explicit): no")
    );
    // #resource_panics
    let r = run("(define main = {do {fn go |-> Unit| (do (go) ())}})");
    r.panics("stack_overflow");
}
