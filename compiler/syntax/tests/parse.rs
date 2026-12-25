//! The parser and doc attachment, against the spec's examples. Each test
//! names the id it checks.

use syntax::ast::*;
use syntax::{Diagnostic, FileId, Span, parse_module};

fn parse(text: &str) -> (Vec<Item>, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    let module = parse_module(FileId(0), vec!["main".into()], text, &mut diags);
    (module.items, diags)
}

fn module(text: &str) -> Module {
    let mut diags = Vec::new();
    let module = parse_module(FileId(0), vec!["main".into()], text, &mut diags);
    assert!(diags.is_empty(), "{text}\n{diags:#?}");
    module
}

/// The items of `text`, which must parse with no diagnostic.
fn items(text: &str) -> Vec<Item> {
    module(text).items
}

/// The one expression `text` holds.
fn expr(text: &str) -> Expr {
    match items(text).pop().map(|i| i.kind) {
        Some(ItemKind::Expr(e)) => e,
        other => panic!("{text}: {other:?}"),
    }
}

/// The one item of `(do text)`.
fn in_do(text: &str) -> Expr {
    match expr(&format!("(do {text})")).kind {
        ExprKind::Do(mut items) if items.len() == 1 => items.pop().unwrap(),
        other => panic!("{text}: {other:?}"),
    }
}

/// `text` has an error whose message contains `part`.
fn error_with(text: &str, part: &str) {
    let (_, diags) = parse(text);
    assert!(
        diags
            .iter()
            .any(|d| d.is_error() && d.message.contains(part)),
        "{text}: no error with {part:?} in {diags:#?}"
    );
}

fn name_text(name: &Name) -> String {
    let mut s: Vec<String> = name.prefix.iter().map(|p| p.name.clone()).collect();
    let parts: Vec<String> = name
        .parts
        .iter()
        .map(|p| match p {
            NamePart::Ident(id) => id.name.clone(),
            NamePart::Index(n, _) => n.to_string(),
        })
        .collect();
    s.push(parts.join("."));
    s.join("::")
}

fn callee_name(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Name { name, .. } => name_text(name),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

// ---- names (#punctuation) ----

#[test]
fn qualified_names() {
    // #qualified_names, #dot_field, #dot_index
    for (text, want) in [
        ("Weapon.Bow", "Weapon.Bow"),
        ("team.lead.dept", "team.lead.dept"),
        ("numbers.0", "numbers.0"),
        ("grid.0.1", "grid.0.1"),
    ] {
        match expr(text).kind {
            ExprKind::Name { name, type_args } => {
                assert_eq!(name_text(&name), want);
                assert!(type_args.is_empty());
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn path_binds_tighter() {
    // #path_binds_tighter: circle::Shape.Round is (circle::Shape).Round
    let ExprKind::Name { name, .. } = expr("circle::Shape.Round").kind else {
        panic!()
    };
    assert_eq!(name.prefix.len(), 1);
    assert_eq!(name.prefix[0].name, "circle");
    assert_eq!(name.parts.len(), 2);
    let ExprKind::Name { name, .. } = expr("shapes::square::area").kind else {
        panic!()
    };
    assert_eq!(name.prefix.len(), 2);
}

#[test]
fn dot_left_side() {
    // #dot_left_side
    error_with("(make_employee).dept", ". must follow an identifier");
    expr("(Employee.dept (make_employee))");
}

// ---- delimiters (#delimiters) ----

#[test]
fn many_pairs_around_a_type_are_one_error() {
    // #brackets_wrap_types: however deep they are
    let deep = |pairs: &[(&str, &str)], inner: &str| {
        let n = 100_000 / pairs.len();
        let open: String = pairs.iter().map(|p| p.0).collect();
        let close: String = pairs.iter().rev().map(|p| p.1).collect();
        format!("{}{inner}{}", open.repeat(n), close.repeat(n))
    };
    let (paren, brace) = (("(", ")"), ("{", "}"));
    for pairs in [&[paren][..], &[brace], &[paren, brace], &[brace, paren]] {
        for (ty, what) in [
            (deep(pairs, "u8"), "a type"),
            (
                format!("[Array u8 {{{}}}]", deep(pairs, "4")),
                "a value argument",
            ),
        ] {
            let (_, diags) = parse(&format!("(define x : {ty} = 1)"));
            assert_eq!(diags.len(), 1, "{pairs:?}");
            let want = format!(" cannot wrap {what}; write it without them");
            assert!(diags[0].message.ends_with(&want), "{}", diags[0].message);
        }
    }
}

#[test]
fn brackets_wrap_types() {
    // #brackets_wrap_types
    in_do("(let xs : [List u32] = (list [u32] 1 2))");
    error_with(
        "(do (let xs : (List u32) = (list [u32] 1 2)))",
        "a type must be in [ ]",
    );
    // one that is whole without brackets needs none
    for (ty, what) in [
        ("(u8)", Some("( ) cannot wrap a type")),
        ("{u8}", Some("{ } cannot wrap a type")),
        ("((u8))", Some("( ) cannot wrap a type")),
        ("(geo::Dot)", Some("( ) cannot wrap a type")),
        ("([List u8])", Some("( ) cannot wrap a type")),
        ("[List {u8}]", Some("{ } cannot wrap a type")),
        ("[Array u8 {4}]", Some("{ } cannot wrap a value argument")),
        (
            "[Array u8 {(+ 1 2)}]",
            Some("{ } cannot wrap a value argument"),
        ),
        ("()", None),
        ("(4)", None),
        ("(u8 -> u8)", None),
        ("{List u8}", None),
        ("([List u8] u8)", None),
        ("[List {List u8}]", None),
        // what several pairs hold in the end
        ("[List {(u8)}]", Some("{ } cannot wrap a type")),
        ("[List {([List u8])}]", Some("{ } cannot wrap a type")),
        ("[Array u8 {(4)}]", Some("{ } cannot wrap a value argument")),
        (
            "[Array u8 {({(+ 1 2)})}]",
            Some("{ } cannot wrap a value argument"),
        ),
        ("[List {()}]", None),
    ] {
        let want = match what {
            Some(what) => format!("{what}; write it without them"),
            None => "a type must be in [ ]".to_string(),
        };
        let (_, diags) = parse(&format!("(define x : {ty} = 1)"));
        let said: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(said, [want], "{ty}");
    }
    error_with("[list 1 2]", "[ ] cannot wrap an expression");
    let e = expr("{fn [forall (N : usize)] |-> usize| (value_of [(+ N 1)])}");
    let ExprKind::Fn(f) = e.kind else { panic!() };
    let forall = f.forall.unwrap();
    assert!(matches!(&forall.params[0], TypeParam::Value { name, .. } if name.name == "N"));
    let ExprKind::Call { callee, .. } = f.body.kind else {
        panic!()
    };
    let ExprKind::Name { type_args, .. } = callee.kind else {
        panic!()
    };
    assert!(
        matches!(&type_args[0].kind, TypeKind::Op { op, operands } if op.name == "+" && operands.len() == 2)
    );
}

#[test]
fn bar_pairing() {
    // #bar_pairing, #breakdown_fn_default
    let e = expr("{fn |f : [u32 -> u32] = {fn |y : u32 -> u32| y} -> u32| (f 1)}");
    let ExprKind::Fn(f) = e.kind else { panic!() };
    assert_eq!(f.sig.params.len(), 1);
    assert!(f.sig.params[0].default.is_some());
    assert!(f.sig.output.is_some());
}

#[test]
fn records_the_bracket() {
    // #parens_vs_braces: the type pass checks it; the parser records it
    let e = expr("{make_adder 1}");
    assert_eq!(e.bracket, Some(Bracket::Brace));
    assert_eq!(callee_name(&e), "make_adder");
    let e = expr("(make_adder 1)");
    assert_eq!(e.bracket, Some(Bracket::Paren));
    // #brace_calls: {f} calls f with no arguments
    let e = expr("{make_adder}");
    assert!(matches!(&e.kind, ExprKind::Call { args, .. } if args.is_empty()));
    // #fn_in_braces is the type pass's check too
    let e = expr("(fn |x : u32 -> u32| x)");
    assert_eq!(e.bracket, Some(Bracket::Paren));
}

// ---- keywords (#keywords) ----

#[test]
fn keywords_reserved() {
    // #keywords_reserved, #reserved_names
    error_with("(define choose = if)", "if is a keyword, not a value");
    error_with("(do (let do : u32 = 1))", "do is reserved");
    error_with("(do (let with : u32 = 1))", "with is reserved");
    error_with("({fn |if : u32 -> u32| if} 1)", "if is reserved");
    // special forms are names; name resolution reports them (#special_forms)
    items("(define say = print)");
}

#[test]
fn top_level_only() {
    // #top_level_only
    error_with(
        "(do (define X : u32 = 1) X)",
        "define only appears at the top level",
    );
    error_with(
        "(do (struct Local |x : i32|) ())",
        "struct only appears at the top level",
    );
    error_with(
        "(do (enum Local A B) ())",
        "enum only appears at the top level",
    );
    error_with(
        "(do (type Local = u8) ())",
        "type only appears at the top level",
    );
    error_with(
        "(let top_level_number : u32 = 7)",
        "let may not appear at the top level; use define",
    );
}

// ---- types (#types_parameters_fields, #function_types) ----

fn define_type(text: &str) -> Type {
    match items(text).pop().unwrap().kind {
        ItemKind::Define { ty: Some(ty), .. } => ty,
        other => panic!("{other:?}"),
    }
}

#[test]
fn function_type_syntax() {
    // #function_type_syntax
    let ty = define_type("(define f : [u32 u32 -> u32] = g)");
    assert!(matches!(ty.kind, TypeKind::Fn { ref params, .. } if params.len() == 2));
    let ty = define_type("(define f : [[u32 -> u32] u32 -> u32] = g)");
    let TypeKind::Fn { params, .. } = ty.kind else {
        panic!()
    };
    assert!(matches!(params[0].ty.kind, TypeKind::Fn { .. }));
    // not a function type: the -> is not at the outermost level
    let ty = define_type("(define f : [List [u32 -> u32]] = g)");
    assert!(
        matches!(ty.kind, TypeKind::App { ref args, .. } if matches!(args[0].kind, TypeKind::Fn { .. }))
    );
    // #one_output_type
    error_with(
        "(define f : [u32 -> u32 bool] = g)",
        "a function has one output type",
    );
    // #emptiest_function_type
    let ty = define_type("(define f : [-> Unit] = g)");
    assert!(matches!(ty.kind, TypeKind::Fn { ref params, .. } if params.is_empty()));
    // #generic_function_type
    let ty = define_type("(define same : [[forall T] T -> T] = g)");
    assert!(matches!(
        ty.kind,
        TypeKind::Fn {
            forall: Some(_),
            ..
        }
    ));
}

#[test]
fn brackets_around_one_part_are_kept() {
    // #no_bracketed_names: the type pass needs the brackets for its report
    let at = |text: &str, s: Span| text[s.start as usize..s.end as usize].to_string();
    let written = |text: &str, ty: &Type| ty.brackets.map(|s| at(text, s));
    for (ty, want) in [
        ("u32", None),
        ("[u32]", Some("[u32]")),
        ("[[u32]]", Some("[[u32]]")),
        ("[List u32]", None),
        ("[u32 -> u32]", None),
        ("[-> u32]", None),
        ("[[List u32]]", Some("[[List u32]]")),
        ("[[[List u32]]]", Some("[[[List u32]]]")),
        ("[[u32 -> u32]]", Some("[[u32 -> u32]]")),
        ("[[u32 -> u32] -> u32]", None),
        ("[[forall T] T -> T]", None),
        ("[[[forall T] T -> T]]", Some("[[[forall T] T -> T]]")),
    ] {
        let text = format!("(define x : {ty} = 1)");
        let got = define_type(&text);
        assert_eq!(written(&text, &got).as_deref(), want, "{ty}");
        assert_eq!(at(&text, got.span), ty);
    }
    let text = "(define x : [List [u32] i32] = 1)";
    let TypeKind::App { args, .. } = define_type(text).kind else {
        panic!()
    };
    assert_eq!(written(text, &args[0]).as_deref(), Some("[u32]"));
    assert_eq!(written(text, &args[1]), None);
    // a value argument and an operand
    let text = "(define x : [Grid [4] [N] [[(+ [N] 1)]] 4 (+ N 1)] = 1)";
    let TypeKind::App { args, .. } = define_type(text).kind else {
        panic!()
    };
    let of_each: Vec<_> = args.iter().map(|a| written(text, a)).collect();
    let of_each: Vec<_> = of_each.iter().map(Option::as_deref).collect();
    assert_eq!(
        of_each,
        [Some("[4]"), Some("[N]"), Some("[[(+ [N] 1)]]"), None, None]
    );
    let TypeKind::Op { operands, .. } = &args[2].kind else {
        panic!()
    };
    assert_eq!(written(text, &operands[0]).as_deref(), Some("[N]"));
    assert_eq!(written(text, &operands[1]), None);
    // #one_argument_per_bracket: the [ ] after a name are not the type's
    for (text, want) in [
        ("(list [u32] 1)", None),
        ("(list [[u32]] 1)", Some("[u32]")),
        ("(list [[[u32]]] 1)", Some("[[u32]]")),
        ("(list [[List u32]])", None),
        ("(list [List u32])", None),
        ("(list [[[List u32]]])", Some("[[List u32]]")),
        ("(list [[u32 -> u32]])", None),
        ("(fill [3] 1)", None),
        ("(fill [[3]] 1)", Some("[3]")),
        ("(fill [[[(+ N 1)]]] 1)", Some("[[(+ N 1)]]")),
    ] {
        let ExprKind::Call { callee, .. } = expr(text).kind else {
            panic!()
        };
        let ExprKind::Name { type_args, .. } = callee.kind else {
            panic!()
        };
        assert_eq!(written(text, &type_args[0]).as_deref(), want, "{text}");
    }
    // a name in brackets is not the head of an applied type
    for ty in ["[[List] u32]", "[[u32] i32]", "[List [[List] u32]]"] {
        error_with(
            &format!("(define x : {ty} = 1)"),
            "a type with arguments starts with its name",
        );
    }
}

#[test]
fn signature_output() {
    // #signature_output
    let e = expr("{fn |x : u32 -> u32| x}");
    let ExprKind::Fn(f) = e.kind else { panic!() };
    assert!(f.sig.output.is_some());
    error_with("{fn |x : u32| x}", "needs an output type");
    let st = items("(struct Point |x : i32 y : i32|)");
    assert!(
        matches!(&st[0].kind, ItemKind::Struct { fields: Some(f), .. } if f.output.is_none() && f.params.len() == 2)
    );
    error_with("(struct Step |x : i32 -> i32|)", "a field list has no ->");
    // #struct_fields: every field needs a name
    error_with(
        "(struct Bad |i32 string|)",
        "expected : after a parameter's name",
    );
}

#[test]
fn parameter_separator() {
    // #parameter_separator, #name_only_fields
    let st = items("(struct Range |start : i32 stop : i32 @ step : i32 = 1|)");
    let ItemKind::Struct {
        fields: Some(f), ..
    } = &st[0].kind
    else {
        panic!()
    };
    assert_eq!(f.at.as_ref().unwrap().index, 2);
    assert!(f.params[2].default.is_some());
    let e = expr("{fn |@ key : string value : u32 -> Unit| ()}");
    let ExprKind::Fn(f) = e.kind else { panic!() };
    assert_eq!(f.sig.at.unwrap().index, 0);
    error_with(
        "{fn |a : u32 @ b : u32 @ c : u32 -> u32| a}",
        "one @ per bar list",
    );
}

#[test]
fn type_arguments_in_calls() {
    // #type_arguments_in_calls: a [ ] directly after a name belongs to it
    let e = expr("(combine [i32] 2 3 + [i32])");
    let ExprKind::Call { callee, args } = e.kind else {
        panic!()
    };
    let ExprKind::Name { type_args, .. } = callee.kind else {
        panic!()
    };
    assert_eq!(type_args.len(), 1);
    assert_eq!(args.len(), 3);
    let Arg::Positional(plus) = &args[2] else {
        panic!()
    };
    assert!(
        matches!(&plus.kind, ExprKind::Name { name, type_args } if name_text(name) == "+" && type_args.len() == 1)
    );
}

// ---- calls (#calls) ----

#[test]
fn call_arguments() {
    // #named_arguments, #copying_fields: kept in the order written
    let e = expr("(pick 2 y = 6)");
    let ExprKind::Call { args, .. } = e.kind else {
        panic!()
    };
    assert!(matches!(&args[0], Arg::Positional(_)));
    assert!(matches!(&args[1], Arg::Named(n, _) if n.name == "y"));
    let e = expr("(Employee ..jane name = \"bob\" age = 23)");
    let ExprKind::Call { args, .. } = e.kind else {
        panic!()
    };
    assert!(matches!(&args[0], Arg::Copy(n, _) if name_text(n) == "jane"));
    assert_eq!(args.len(), 3);
    // positional after named is the checker's error, not the parser's
    expr("(pick y = 6 2)");
}

#[test]
fn unit_and_empty_forms() {
    // #unit_literal, #empty_do
    assert!(matches!(expr("()").kind, ExprKind::Literal(Literal::Unit)));
    assert!(matches!(expr("(do)").kind, ExprKind::Do(ref items) if items.is_empty()));
    error_with("{}", "{ } calls a function");
}

// ---- keyword forms (#expressions) ----

#[test]
fn if_when_unless() {
    // #if_branches, #when_body_unit
    assert!(matches!(
        expr("(if (== 5 2) 4 3)").kind,
        ExprKind::If { .. }
    ));
    error_with("(if true 1)", "if takes a condition and two branches");
    assert!(matches!(
        expr("(when (> x 3_u32) (print \"x is big\"))").kind,
        ExprKind::When { .. }
    ));
    assert!(matches!(
        expr("(unless (> x 3_u32) (print \"x is small\"))").kind,
        ExprKind::Unless { .. }
    ));
    error_with(
        "(when (> x 3_u32) (print \"a\") (print \"b\"))",
        "when takes one body; wrap several in a do",
    );
}

#[test]
fn fn_forms() {
    // #fn_name_binding, #forall_bounds
    let e = expr("{fn fact |n : u64 -> u64| (if (== n 0_u64) 1 (* n (fact (- n 1_u64))))}");
    let ExprKind::Fn(f) = e.kind else { panic!() };
    assert_eq!(f.name.unwrap().name, "fact");
    let e = expr("{fn [forall T with [Shape T]] |a : T b : T -> f64| (+ (area a) (area b))}");
    let ExprKind::Fn(f) = e.kind else { panic!() };
    let forall = f.forall.unwrap();
    assert_eq!(forall.bounds.len(), 1);
    assert_eq!(name_text(&forall.bounds[0].trait_name), "Shape");
}

#[test]
fn loop_and_recur() {
    // #breakdown_loop, #loop_output_type
    let e = expr("(loop |n : u32 = 1 -> u32| (if (< n 9_u32) (recur n = (* n 2_u32)) n))");
    let ExprKind::Loop { sig, body } = e.kind else {
        panic!()
    };
    assert_eq!(sig.params.len(), 1);
    let ExprKind::If { then, .. } = body.kind else {
        panic!()
    };
    assert!(matches!(&then.kind, ExprKind::Recur(args) if args.len() == 1));
    error_with("(loop |n : u32 = 0| n)", "the output type is required");
}

#[test]
fn for_form() {
    // #for, #for_is_loop
    let e = expr("(for |i : u32 = 0| (< i 3_u32) (recur i = (+ i 1_u32)) (print (to_string i)))");
    let ExprKind::For { params, step, .. } = e.kind else {
        panic!()
    };
    assert_eq!(params.params.len(), 1);
    assert_eq!(step.len(), 1);
    error_with(
        "(for |i : u32 = 0 -> Unit| (< i 3_u32) (recur i = (+ i 1_u32)) (print \"x\"))",
        "for takes no ->",
    );
    error_with(
        "(for |i : u32 = 0| (< i 3_u32) (print \"x\") (print \"x\"))",
        "the step of a for is a (recur ...)",
    );
}

#[test]
fn let_forms() {
    // #let
    assert!(matches!(
        in_do("(let x : u32 = 2)").kind,
        ExprKind::Let { ty: Some(_), .. }
    ));
    assert!(matches!(
        in_do("(let _ = (to_string 5))").kind,
        ExprKind::Let {
            binder: Binder::Wildcard(_),
            ..
        }
    ));
    // #maximal_munch, #required_whitespace
    in_do("(let x=-1)");
    error_with(
        "(do (let gt : [i32 i32 -> bool] =>))",
        "=> is one token; write = >",
    );
}

// ---- match and patterns (#match, #patterns) ----

fn arms(text: &str) -> Vec<Arm> {
    match expr(text).kind {
        ExprKind::Match { arms, .. } => arms,
        other => panic!("{other:?}"),
    }
}

#[test]
fn arms_and_guards() {
    // #arm_parts, #ditto
    let a = arms("(match weapon (Weapon.Bow damage = d) if (> d 10.0) => true _ => false)");
    assert!(a[0].guard.is_some());
    assert!(matches!(a[1].pattern.kind, PatternKind::Wildcard));
    let a = arms("(match 2 1 => ditto 2 => \"two\" _ => \"other\")");
    assert!(matches!(a[0].body, ArmBody::Ditto(_)));
}

#[test]
fn constructor_patterns() {
    // #constructor_patterns, #pattern_fields, #skipping_fields
    let a = arms("(match r (Range 0 stop = s ..) => s _ => 0)");
    let PatternKind::Ctor { name, args } = &a[0].pattern.kind else {
        panic!()
    };
    assert_eq!(name_text(name), "Range");
    assert!(matches!(&args[0], PatArg::Positional(_)));
    assert!(matches!(&args[1], PatArg::Field(f, _) if f.name == "stop"));
    assert!(matches!(&args[2], PatArg::Rest(_)));
    // #fieldless_variant_pattern
    let a = arms("(match w (Weapon.Fist) => 1 _ => 0)");
    assert!(matches!(&a[0].pattern.kind, PatternKind::Ctor { args, .. } if args.is_empty()));
    // #no_pattern_type_arguments
    error_with(
        "(match x (Option.Some [i32] value = 0) => 1 _ => 0)",
        "patterns take no type arguments",
    );
}

#[test]
fn list_and_box_patterns() {
    // #list_patterns, #rest_pattern, #at_binding, #maximal_munch
    let a = arms("(match numbers l@(list 1..3)=>l.0 _=>0)");
    let PatternKind::At { name, pattern } = &a[0].pattern.kind else {
        panic!()
    };
    assert_eq!(name.name, "l");
    let PatternKind::List(items) = &pattern.kind else {
        panic!()
    };
    assert_eq!(items.len(), 3);
    assert!(matches!(items[1], ListItem::Rest(_)));
    // #array_patterns
    let a = arms("(match xs (array 255 _ _) => \"red\" (array _ ..) => \"other\")");
    assert!(matches!(&a[1].pattern.kind, PatternKind::Array(items) if items.len() == 2));
    // #box_pattern, #nested_box_patterns
    let a = arms("(match t (Tree.Node left = (box (Tree.Leaf)) ..) => 1 _ => 0)");
    let PatternKind::Ctor { args, .. } = &a[0].pattern.kind else {
        panic!()
    };
    assert!(matches!(&args[0], PatArg::Field(_, p) if matches!(p.kind, PatternKind::Box(_))));
    // #box_pattern_one_field
    error_with(
        "(match leaf (box value = v) => v _ => 0_u8)",
        "a box pattern takes one pattern, not name = pattern",
    );
}

#[test]
fn pins() {
    // #pin_compares, #pin_between_rests, #no_pin_before_at
    let a = arms("(match x (list 1 .. ^middle .. 5) => 1 ^LUCKY => 2 _ => 0)");
    let PatternKind::List(items) = &a[0].pattern.kind else {
        panic!()
    };
    assert!(matches!(&items[2], ListItem::Pattern(p) if matches!(p.kind, PatternKind::Pin(_))));
    assert!(matches!(a[1].pattern.kind, PatternKind::Pin(_)));
    error_with(
        "(match jane ^e @ (Employee ..) => e.name)",
        "the name before @ always binds",
    );
}

// ---- declarations (#declarations, #traits, #programs) ----

#[test]
fn struct_enum_alias() {
    // #struct_definition, #enum_definition, #type_aliases, #generic_types
    let it = items(
        "(enum Weapon\n    Sword |sword : Sword|\n    Bow   |damage : f64|\n    Fist)\n\
         (struct [Couple A B] |first : A second : B|)\n\
         (type [Res T] = [Result T string])\n\
         (struct [Dial (Max : usize)] |reading : usize|)",
    );
    let ItemKind::Enum { variants, .. } = &it[0].kind else {
        panic!()
    };
    assert_eq!(variants.len(), 3);
    assert!(variants[2].fields.is_none());
    let ItemKind::Struct { header, .. } = &it[1].kind else {
        panic!()
    };
    assert!(header.bracketed);
    assert_eq!(header.params.len(), 2);
    assert!(
        matches!(&it[2].kind, ItemKind::Alias { ty, .. } if matches!(ty.kind, TypeKind::App { .. }))
    );
    let ItemKind::Struct { header, .. } = &it[3].kind else {
        panic!()
    };
    assert!(matches!(&header.params[0], TypeParam::Value { .. }));
}

#[test]
fn traits_and_impls() {
    // #trait_declarations, #optional_parameters, #impls, #trait_inputs
    let it = items(
        "(trait [Shape T] area : [T -> f64])\n\
         (trait [Grow T]\n    grow : [T f64 = _ -> T])\n\
         (trait [Into A B] given A into : [A -> B])\n\
         (trait [Show T] with [Debug T] show : [T -> string] twice = {fn |x : T -> string| (show x)})\n\
         (impl [Shape Circle] area = {fn |c : Circle -> f64| 1.0})\n\
         (impl [forall T with [Shape T]] [Shape [List T]] area = {fn |xs : [List T] -> f64| 0.0})",
    );
    let ItemKind::Trait { entries, .. } = &it[1].kind else {
        panic!()
    };
    let TraitEntryKind::Required(ty) = &entries[0].kind else {
        panic!()
    };
    let TypeKind::Fn { params, .. } = &ty.kind else {
        panic!()
    };
    assert!(params[1].optional.is_some());
    let ItemKind::Trait { given, entries, .. } = &it[2].kind else {
        panic!()
    };
    assert_eq!(given.len(), 1);
    assert_eq!(entries.len(), 1);
    let ItemKind::Trait {
        supertraits,
        entries,
        ..
    } = &it[3].kind
    else {
        panic!()
    };
    assert_eq!(supertraits.len(), 1);
    assert!(matches!(entries[1].kind, TraitEntryKind::Auto(_)));
    assert!(
        matches!(&it[5].kind, ItemKind::Impl { forall: Some(_), entries, .. } if entries.len() == 1)
    );
    error_with(
        "(define nudge : [Circle f64 = _] = g)",
        "= _ marks a parameter of a function type",
    );
}

#[test]
fn mod_and_export() {
    // #default_prefix, #suffix_prefix, #export
    let it = items(
        "(mod geometry::shapes::circle)\n(mod shapes::square = geometry::shapes::square)\n(export Circle Shape)",
    );
    assert!(matches!(&it[0].kind, ItemKind::Mod { prefix: None, path } if path.len() == 3));
    assert!(matches!(&it[1].kind, ItemKind::Mod { prefix: Some(p), .. } if p.len() == 2));
    assert!(matches!(&it[2].kind, ItemKind::Export(names) if names.len() == 2));
}

#[test]
fn worked_breakdowns() {
    // #worked_breakdowns
    for text in [
        "(define PI : f64 = 3.14)",
        "{fn |x : u32 y : u32 -> u32| (+ x y)}",
        "{fn |x : u32  f : [u32 -> u32] = {fn |y : u32 -> u32| (+ y 1_u32)} -> u32| (f x)}",
        "(match w (Weapon.Bow damage = d) if (> d 10.0) => true _ => false)",
        "(loop |n : u32 = 1 -> u32| (if (< n 9_u32) (recur n = (* n 2_u32)) n))",
        "{fn [forall T U] |x : T f : [T -> U] -> U| (f x)}",
        "(first_or [i32] numbers 0)",
    ] {
        items(text);
    }
}

#[test]
fn recovers_after_an_error() {
    // one bad form is skipped to its closer, and the rest still parses
    let (items, diags) = parse("(define a = (if))\n(define b = 2)");
    assert_eq!(diags.len(), 1);
    assert_eq!(items.len(), 2);
    assert!(
        matches!(&items[0].kind, ItemKind::Define { value, .. } if value.kind == ExprKind::Error)
    );
}

#[test]
fn unmatched_brackets() {
    error_with("(define a = (+ 1 2)", "never closed");
    error_with(
        "(define a = [u32)",
        "expected ] to close the [ on line 1, found )",
    );
    error_with("(define a = 1))", ") closes nothing");
}

// ---- docs (#doc_attachment, #lint_command_form) ----

fn doc_lines(docs: &Docs) -> Vec<String> {
    docs.doc.iter().map(|c| c.text.trim().to_string()).collect()
}

#[test]
fn doc_above_declaration() {
    // #doc_above_declaration, #lint_command_syntax, #lint_after_doc
    let it = items(
        ";: The answer.\n(define ANSWER : u32 = 42)\n;: Half of it.\n;! allow naming\n(define half : u32 = 21)",
    );
    assert_eq!(doc_lines(&it[0].docs), vec!["The answer."]);
    assert_eq!(doc_lines(&it[1].docs), vec!["Half of it."]);
    assert_eq!(it[1].docs.lints.len(), 1);
    // a blank line or an ordinary comment breaks the doc
    error_with(
        ";: The answer.\n\n(define ANSWER : u32 = 42)",
        "documents nothing",
    );
    error_with(
        ";: The answer.\n; plain\n(define ANSWER : u32 = 42)",
        "documents nothing",
    );
    error_with(
        ";! allow naming\n;: Half.\n(define half : u32 = 21)",
        "a ;: line comes before the ;! lines",
    );
}

#[test]
fn doc_in_place() {
    // #doc_in_place: above each field, and trailing each variant
    let it = items(
        ";: Someone on the payroll.\n(struct Staff |\n    ;: Full legal name.\n    name   : string\n    ;: Age in whole years.\n    age    : u32|)",
    );
    let ItemKind::Struct {
        fields: Some(f), ..
    } = &it[0].kind
    else {
        panic!()
    };
    assert_eq!(doc_lines(&f.params[0].docs), vec!["Full legal name."]);
    assert_eq!(doc_lines(&f.params[1].docs), vec!["Age in whole years."]);
    assert_eq!(doc_lines(&it[0].docs), vec!["Someone on the payroll."]);

    let it = items(
        ";: Something to attack with.\n(enum Arm\n    Blade |sword : Sword|  ;: A bladed weapon.\n                           ;: field sword: the blade's stats\n    Bow   |damage : f64|   ;: A ranged weapon.\n    Fist)                  ;: No weapon at all.\n",
    );
    let ItemKind::Enum { variants, .. } = &it[0].kind else {
        panic!()
    };
    assert_eq!(
        doc_lines(&variants[0].docs),
        vec!["A bladed weapon.", "field sword: the blade's stats"]
    );
    assert_eq!(doc_lines(&variants[1].docs), vec!["A ranged weapon."]);
    assert_eq!(doc_lines(&variants[2].docs), vec!["No weapon at all."]);
    assert_eq!(doc_lines(&it[0].docs), vec!["Something to attack with."]);
}

#[test]
fn doc_documents_nothing() {
    // #doc_documents_nothing
    error_with(
        "(define f = {fn |-> u32| (do\n    ;: How many so far.\n    (let count : u32 = 0)\n    count)})",
        "documents nothing",
    );
    error_with(
        "(define LIMIT : u32 = 10)   ;: The most allowed.",
        "a doc may only trail a field or a variant",
    );
    error_with(
        "(define LIMIT : u32 = 10)\n;: At the end of the file.",
        "documents nothing",
    );
    error_with(";: An export.\n(export LIMIT)", "documents nothing");
}

#[test]
fn module_docs_and_lints() {
    // #module_docs, #module_lint_commands
    let m = module(
        ";:: Shapes on a grid.\n;!! allow layout\n;: A point.\n(struct Point |x : i32 y : i32|)",
    );
    assert_eq!(m.doc.len(), 1);
    assert_eq!(m.lints.len(), 1);
    assert_eq!(doc_lines(&m.items[0].docs), vec!["A point."]);
    error_with(
        "(define a = 1)\n;!! allow naming\n(define b = 2)",
        "a ;!! comes before the module's first form",
    );
}

#[test]
fn a_header_in_brackets_has_a_parameter() {
    // #type_header, #trait_header, #type_aliases
    for text in [
        "(struct [S] |a : u8|)",
        "(enum [S] A |v : u8| B)",
        "(type [S] = u8)",
        "(trait [S])",
        "(trait [S] given T with [Lt 0 1] pad : [u8 -> u8])",
    ] {
        let (_, diags) = parse(text);
        let messages: Vec<&str> = diags.iter().map(|d| d.message.as_str()).collect();
        let want = "a header in [ ] declares one or more parameters";
        assert_eq!(messages, [want], "{text}");
        let span = diags[0].span;
        assert_eq!(&text[span.start as usize..span.end as usize], "]", "{text}");
    }
}

#[test]
fn better_messages_for_misplaced_words() {
    // #given_before_with, #given_list, #only_functions_take_bounds,
    // #dot_left_side
    error_with(
        "(trait [Paint L R Out] with [Show L] given L R\n    paint : [L R -> Out])",
        "given comes before with",
    );
    error_with(
        "(trait [Pad T U] given T given U pad : [T -> U])",
        "a trait has at most one given",
    );
    error_with(
        "(trait [Pad T U] given T with [Show T] given U pad : [T -> U])",
        "a trait has at most one given",
    );
    error_with(
        "(struct [Sheet T with [Shape T]] |items : [List T]|)",
        "a type header takes no bounds",
    );
    error_with(
        "{fn [forall T] |x : T -> T| x} [i32]",
        "type arguments follow only a name",
    );
}
