//! Canonical text (`#canonical_text`): the text of a value that `returns:`
//! (`#returns_as_text`) and assert_eq (`#assert_eq`) compare, and that
//! debug writes (`#debug`).
//!
//! The text is built from a value and its type. The value alone cannot give
//! an empty list's item type or a variant's type arguments
//! (`#constructed_value_text`), so each place that makes text passes the
//! type the typed IR gives it.
//!
//! Temporary choice (The prelude, in compiler/README.md):
//! the text never calls a program's own Canonical impl, though a program
//! can now write one (`#canonical_and_magic`). A program's own types use
//! magic (`#magic`), and the built-in types their built-in impls
//! (`#builtin_canonical_impls`), whose forms are magic's. So canonical_of
//! gives the same text as canonical on a built-in type, and the checks of
//! `#canonical_text_checks` have nothing to check yet.
//!
//! Text is built and laid out recursively, checking the stack at each
//! level, so a value too deep to write is a `stack_overflow` panic
//! (`#resource_panics`), not a crash.

use check::builtins::BUILTINS;
use check::ir::{Access, FnDef, FnRef};
use check::mono::Program;
use check::resolve::ItemId;
use check::ty::{self, Adt, GArg, Namer, ParamId, Subst, Ty, Val};
use syntax::Span;
use syntax::token::FancyPart;

use crate::fail::{Failure, kind};
use crate::interp::bug;
use crate::num;
use crate::stack;
use crate::value::{Func, Value};

/// The canonical text of `v`, a value of type `t`, laid out
/// (`#canonical_layout`). `span` is the form that asked for it, where a
/// value too deep to write panics.
pub fn canonical(program: &Program, v: &Value, t: &Ty, span: Span) -> Result<String, Failure> {
    let w = Writer { program, span };
    let node = w.node(v, t)?;
    let mut out = String::new();
    write(&node, 0, &mut out, span)?;
    Ok(out)
}

/// A piece of canonical text, before layout.
enum Node {
    /// Text that never spreads: a number, a string, a function with no
    /// captures written as one word, `()`.
    Atom(String),
    /// `(head item...)` or `<fn head |capture...|>`. A form counts as a
    /// form for the one around it even when it holds no other
    /// (`#no_line_width`).
    Form {
        fn_form: bool,
        head: String,
        /// Each item, with the name of the field or capture it binds.
        items: Vec<(Option<String>, Node)>,
    },
}

/// Names types as canonical text does: a program's struct or enum by its
/// full path (`#full_paths`).
struct FullNames<'p>(&'p Program);

impl Namer for FullNames<'_> {
    fn param_name(&self, _: ParamId) -> String {
        bug("a type parameter is left after monomorphization")
    }

    fn item_name(&self, id: ItemId) -> String {
        match self.0.adts.get(&Adt::Item(id)) {
            Some(info) => info.path.clone(),
            None => bug("a type names an item that is not a struct or enum"),
        }
    }
}

/// A type as canonical text writes it, every alias expanded
/// (`#alias_canonical_text`): the IR's types are already expanded.
pub fn type_text(program: &Program, t: &Ty) -> String {
    ty::show(t, &FullNames(program))
}

/// A type or value argument in its own `[ ]` group. A value argument is in
/// its normal form (`#value_argument_text`).
fn group(program: &Program, a: &GArg) -> String {
    match a {
        GArg::Ty(t) => format!("[{}]", type_text(program, t)),
        GArg::Val(v) => {
            let v = v.normalize().unwrap_or_else(|_| v.clone());
            match v {
                Val::Nat(n) => format!("[{n}]"),
                Val::Bool(b) => format!("[{b}]"),
                _ => bug("a value argument is left unsettled after monomorphization"),
            }
        }
    }
}

/// The groups of a constructor's or accessor's type arguments, each in its
/// own `[ ]`, as code writes them.
fn groups(program: &Program, args: &[GArg]) -> String {
    args.iter()
        .map(|a| format!(" {}", group(program, a)))
        .collect()
}

struct Writer<'p> {
    program: &'p Program,
    span: Span,
}

impl Writer<'_> {
    fn too_deep(&self) -> Failure {
        Failure::panic(
            kind::STACK_OVERFLOW,
            self.span,
            "out of stack: the value is too deep to write as text",
        )
    }

    fn node(&self, v: &Value, t: &Ty) -> Result<Node, Failure> {
        if stack::exhausted() {
            return Err(self.too_deep());
        }
        Ok(match (t, v) {
            // #number_text, #float_text
            (Ty::Num(_), Value::Int(n)) => Node::Atom(n.to_string()),
            (Ty::Num(_), Value::Big(n)) => Node::Atom(n.to_string()),
            (Ty::Num(_), Value::F32(x)) => Node::Atom(num::f32_text(*x)),
            (Ty::Num(_), Value::F64(x)) => Node::Atom(num::f64_text(*x)),
            (Ty::Bool, Value::Bool(b)) => Node::Atom(b.to_string()),
            (Ty::Unit, _) => Node::Atom("()".into()),
            // #string_and_char_text
            (Ty::Char, Value::Char(c)) => Node::Atom(quoted([*c], '\'')),
            (Ty::Str, Value::Str(s)) => Node::Atom(quoted(s.chars(), '"')),
            (Ty::Adt(adt @ (Adt::List | Adt::Array), args), Value::Items(xs)) => {
                // #constructed_value_text: (array ...) around an array's
                // items, and the item type on an empty one
                let item = arg_ty(args, 0);
                let mut head = if *adt == Adt::List { "list" } else { "array" }.to_string();
                if xs.is_empty() {
                    head.push_str(&format!(" [{}]", type_text(self.program, item)));
                }
                let items = xs
                    .iter()
                    .map(|x| Ok((None, self.node(x, item)?)))
                    .collect::<Result<_, Failure>>()?;
                paren(head, items)
            }
            (Ty::Adt(Adt::Box, args), Value::Box(x)) => {
                paren("box".into(), vec![(None, self.node(x, arg_ty(args, 0))?)])
            }
            // #pending_type_text: settled with the type (#open_map)
            (Ty::Adt(Adt::Map, _), _) => paren("todo".into(), Vec::new()),
            (Ty::Adt(adt, args), Value::Data(d)) => self.data(*adt, args, d)?,
            (Ty::Fn(_), Value::Func(f)) => self.func(f, t)?,
            _ => bug("a value does not have the type its text is made from"),
        })
    }

    /// A struct or a variant (`#constructed_value_text`): its full name,
    /// every type argument, then every field by name, in declaration order.
    fn data(&self, adt: Adt, args: &[GArg], d: &crate::value::Data) -> Result<Node, Failure> {
        let Some(info) = self.program.adts.get(&adt) else {
            bug("a value of an unknown struct or enum")
        };
        let variant = &info.variants[d.variant as usize];
        let mut head = if info.is_enum {
            format!("{}.{}", info.path, variant.name)
        } else {
            info.path.clone()
        };
        head.push_str(&groups(self.program, args));
        let s: Subst = info
            .params
            .iter()
            .copied()
            .zip(args.iter().cloned())
            .collect();
        let items = variant
            .fields
            .iter()
            .zip(&d.fields)
            .map(|(f, x)| Ok((Some(f.name.clone()), self.node(x, &f.ty.subst(&s))?)))
            .collect::<Result<_, Failure>>()?;
        Ok(paren(head, items))
    }

    /// A function value (`#function_text_form`): `<fn`, its path, its type
    /// arguments, its type, then what it captured.
    fn func(&self, f: &Func, t: &Ty) -> Result<Node, Failure> {
        let ty = type_text(self.program, t);
        let head = |path: String, targs: String| format!("{path}{targs} {ty}");
        Ok(match f {
            Func::Static(r) => fn_form(match r {
                FnRef::Instance(id) => {
                    let def = &self.program.instance(*id).def;
                    head(def.path.clone(), path_groups(self.program, def))
                }
                // #builtin_function_text: no path, and no type arguments
                FnRef::Builtin { id, .. } => {
                    head(BUILTINS[id.0 as usize].name.to_string(), String::new())
                }
                // as code writes it, with every type argument
                FnRef::Ctor {
                    adt,
                    variant,
                    targs,
                } => {
                    let info = &self.program.adts[adt];
                    let name = match variant {
                        Some(k) => format!("{}.{}", info.path, info.variants[*k].name),
                        None => info.path.clone(),
                    };
                    head(name, groups(self.program, targs))
                }
                FnRef::Accessor { adt, access, targs } => {
                    let info = &self.program.adts[adt];
                    let field = match access {
                        Access::Field(i) => &info.variants[0].fields[*i].name,
                        Access::Shared(idx) => &info.variants[0].fields[idx[0]].name,
                        _ => bug("an accessor of a list index"),
                    };
                    head(
                        format!("{}.{field}", info.path),
                        groups(self.program, targs),
                    )
                }
                FnRef::ValueOf(v) => head(
                    "value_of".into(),
                    format!(" {}", group(self.program, &GArg::Val(v.clone()))),
                ),
                FnRef::Define { .. } | FnRef::Method { .. } => {
                    bug("a function value was not bound to an instance")
                }
            }),
            Func::Closure { def, captures } => {
                // #capture_text: sorted by name, as def.captures is
                let items = def
                    .captures
                    .iter()
                    .zip(captures)
                    .map(|(c, v)| Ok((Some(c.name.clone()), self.node(v, &c.ty)?)))
                    .collect::<Result<_, Failure>>()?;
                Node::Form {
                    fn_form: true,
                    head: head(def.path.clone(), path_groups(self.program, def)),
                    items,
                }
            }
            // #fancy_string_text
            Func::Fancy { parts, .. } => Node::Atom(fancy_literal(parts)),
            Func::Generic(_) => bug("a generic fn is turned into text without its type arguments"),
        })
    }
}

/// The type arguments of each generic on a fn's path, one group each,
/// outermost first (`#function_text_form`).
fn path_groups(program: &Program, def: &FnDef) -> String {
    def.type_args
        .iter()
        .map(|g| {
            let args: Vec<String> = g
                .iter()
                .map(|a| {
                    let s = group(program, a);
                    s[1..s.len() - 1].to_string()
                })
                .collect();
            format!(" [{}]", args.join(" "))
        })
        .collect()
}

fn arg_ty(args: &[GArg], i: usize) -> &Ty {
    match args.get(i) {
        Some(GArg::Ty(t)) => t,
        _ => bug("a type is missing a type argument"),
    }
}

fn paren(head: String, items: Vec<(Option<String>, Node)>) -> Node {
    Node::Form {
        fn_form: false,
        head,
        items,
    }
}

fn fn_form(head: String) -> Node {
    Node::Form {
        fn_form: true,
        head,
        items: Vec::new(),
    }
}

/// A string or char as its literal (`#string_and_char_text`): only `\`,
/// the quote, `\n`, `\t`, `\r`, `\0` and the other control chars are
/// escaped, the others as `\u{H}` with lower-case hex digits.
pub fn quoted(chars: impl IntoIterator<Item = char>, quote: char) -> String {
    let mut s = String::new();
    s.push(quote);
    escape_into(&mut s, chars, quote);
    s.push(quote);
    s
}

fn escape_into(s: &mut String, chars: impl IntoIterator<Item = char>, quote: char) {
    for c in chars {
        match c {
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\t' => s.push_str("\\t"),
            '\r' => s.push_str("\\r"),
            '\0' => s.push_str("\\0"),
            c if c == quote => {
                s.push('\\');
                s.push(c);
            }
            c if c.is_control() => s.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => s.push(c),
        }
    }
}

/// A fancy string as its backtick literal, escaped as a string is, with `
/// as its quote (`#fancy_string_text`). A `$` before a `{` in its text is
/// escaped, so it does not start a parameter.
fn fancy_literal(parts: &[FancyPart]) -> String {
    let mut s = String::from("`");
    for p in parts {
        match p {
            FancyPart::Text(t) => {
                let mut chars = t.chars().peekable();
                while let Some(c) = chars.next() {
                    if c == '$' && chars.peek() == Some(&'{') {
                        s.push_str("\\$");
                    } else {
                        escape_into(&mut s, [c], '`');
                    }
                }
            }
            FancyPart::Param(name, _) => {
                s.push_str("${");
                s.push_str(name);
                s.push('}');
            }
        }
    }
    s.push('`');
    s
}

// ---- layout (#canonical_layout) ----

/// Whether a form stays on one line: it holds no other form
/// (`#no_line_width`).
fn flat(items: &[(Option<String>, Node)]) -> bool {
    items.iter().all(|(_, n)| matches!(n, Node::Atom(_)))
}

fn atom_text(n: &Node) -> &str {
    match n {
        Node::Atom(s) => s,
        Node::Form { .. } => bug("a flat form holds a form"),
    }
}

/// Writes `node`, its first line continuing the line `out` ends with, at
/// indent `indent`. A spread form puts its head (and a fn's type and `|`)
/// on its first line, then one item per line, four spaces in, with the
/// closers stacked at the end of the last (`#no_line_width`,
/// `#spread_fn_layout`, `#fn_text_spacing`).
fn write(node: &Node, indent: usize, out: &mut String, span: Span) -> Result<(), Failure> {
    if stack::exhausted() {
        return Err(Failure::panic(
            kind::STACK_OVERFLOW,
            span,
            "out of stack: the value is too deep to write as text",
        ));
    }
    let Node::Form {
        fn_form,
        head,
        items,
    } = node
    else {
        out.push_str(atom_text(node));
        return Ok(());
    };
    let item = |out: &mut String, (label, _): &(Option<String>, Node)| {
        if let Some(l) = label {
            out.push_str(l);
            out.push_str(" = ");
        }
    };
    out.push_str(if *fn_form { "<fn " } else { "(" });
    out.push_str(head);
    if flat(items) {
        if *fn_form && !items.is_empty() {
            out.push_str(" |");
        }
        for (i, it) in items.iter().enumerate() {
            if !(*fn_form && i == 0) {
                out.push(' ');
            }
            item(out, it);
            out.push_str(atom_text(&it.1));
        }
        if *fn_form && !items.is_empty() {
            out.push('|');
        }
    } else {
        if *fn_form {
            out.push_str(" |");
        }
        for it in items {
            out.push('\n');
            out.extend(std::iter::repeat_n(' ', indent + 4));
            item(out, it);
            write(&it.1, indent + 4, out, span)?;
        }
        if *fn_form {
            out.push('|');
        }
    }
    out.push(if *fn_form { '>' } else { ')' });
    Ok(())
}

// ---- assert_eq's listing (#assert_eq) ----

/// The merged listing of two texts: `--- left` and `+++ right`, then each
/// unchanged line once, after a space, and each differing line as a `-`
/// line for the left text, then a `+` line for the right (`#assert_eq`).
pub fn listing(left: &str, right: &str) -> String {
    let a: Vec<&str> = left.lines().collect();
    let b: Vec<&str> = right.lines().collect();
    let mut out = String::from("--- left\n+++ right");
    let mut line = |mark: char, text: &str| {
        out.push('\n');
        out.push(mark);
        out.push_str(text);
    };
    // the common start and end, then the lines between by their longest
    // common subsequence, when it is small enough to find
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..]
        .iter()
        .rev()
        .zip(b[pre..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (ma, mb) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    for l in &a[..pre] {
        line(' ', l);
    }
    let mut hunk: (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    let flush = |hunk: &mut (Vec<&str>, Vec<&str>), line: &mut dyn FnMut(char, &str)| {
        let (r, s) = (std::mem::take(&mut hunk.0), std::mem::take(&mut hunk.1));
        for i in 0..r.len().max(s.len()) {
            if let Some(x) = r.get(i) {
                line('-', x);
            }
            if let Some(y) = s.get(i) {
                line('+', y);
            }
        }
    };
    for step in diff(ma, mb) {
        match step {
            Step::Same(l) => {
                flush(&mut hunk, &mut line);
                line(' ', l);
            }
            Step::Left(l) => hunk.0.push(l),
            Step::Right(l) => hunk.1.push(l),
        }
    }
    flush(&mut hunk, &mut line);
    for l in &a[a.len() - suf..] {
        line(' ', l);
    }
    out
}

enum Step<'a> {
    Same(&'a str),
    Left(&'a str),
    Right(&'a str),
}

/// The lines of `a` and `b` as a longest common subsequence pairs them.
/// Past a size where the table would be too large, every line counts as
/// changed.
fn diff<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<Step<'a>> {
    const MAX_CELLS: usize = 4_000_000;
    if a.len().saturating_mul(b.len()) > MAX_CELLS {
        let mut steps: Vec<Step> = a.iter().map(|l| Step::Left(l)).collect();
        steps.extend(b.iter().map(|l| Step::Right(l)));
        return steps;
    }
    // lcs[i][j]: the longest common subsequence of a[i..] and b[j..]
    let w = b.len() + 1;
    let mut lcs = vec![0u32; (a.len() + 1) * w];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i * w + j] = if a[i] == b[j] {
                lcs[(i + 1) * w + j + 1] + 1
            } else {
                lcs[(i + 1) * w + j].max(lcs[i * w + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut steps = Vec::new();
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            steps.push(Step::Same(a[i]));
            i += 1;
            j += 1;
        } else if j < b.len() && (i == a.len() || lcs[i * w + j + 1] >= lcs[(i + 1) * w + j]) {
            steps.push(Step::Right(b[j]));
            j += 1;
        } else {
            steps.push(Step::Left(a[i]));
            i += 1;
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_and_chars_escape_only_what_they_must() {
        // #string_and_char_text
        assert_eq!(quoted("tab\there é".chars(), '"'), "\"tab\\there é\"");
        assert_eq!(quoted(['A'], '\''), "'A'");
        assert_eq!(quoted(['\''], '\''), "'\\''");
        assert_eq!(quoted("\"q\" '".chars(), '"'), "\"\\\"q\\\" '\"");
        assert_eq!(quoted("\u{7}\0\\".chars(), '"'), "\"\\u{7}\\0\\\\\"");
        assert_eq!(quoted("\u{1b}".chars(), '"'), "\"\\u{1b}\"");
    }

    #[test]
    fn fancy_strings_are_their_literal() {
        // #fancy_string_text
        let parts = vec![
            FancyPart::Text("hi ".into()),
            FancyPart::Param("name".into(), Span::new(syntax::FileId(0), 0, 0)),
            FancyPart::Text(" `${x}`".into()),
        ];
        assert_eq!(fancy_literal(&parts), "`hi ${name} \\`\\${x}\\``");
    }

    #[test]
    fn a_form_spreads_only_when_it_holds_a_form() {
        // #no_line_width, #spread_fn_layout
        let point = || {
            paren(
                "Point".into(),
                vec![
                    (Some("x".into()), Node::Atom("1".into())),
                    (Some("y".into()), Node::Atom("2".into())),
                ],
            )
        };
        let span = Span::new(syntax::FileId(0), 0, 0);
        let text = |n: &Node| {
            let mut s = String::new();
            write(n, 0, &mut s, span).unwrap();
            s
        };
        assert_eq!(text(&point()), "(Point x = 1 y = 2)");
        let some = paren(
            "Option.Some [Point]".into(),
            vec![(Some("value".into()), point())],
        );
        assert_eq!(
            text(&some),
            "(Option.Some [Point]\n    value = (Point x = 1 y = 2))"
        );
        let rate = paren(
            "Rate".into(),
            vec![(Some("percent".into()), Node::Atom("3".into()))],
        );
        let closure = Node::Form {
            fn_form: true,
            head: "price::fn.0 [u32 -> u32]".into(),
            items: vec![
                (Some("base".into()), Node::Atom("10".into())),
                (Some("rate".into()), rate),
            ],
        };
        assert_eq!(
            text(&closure),
            "<fn price::fn.0 [u32 -> u32] |\n    base = 10\n    rate = (Rate percent = 3)|>"
        );
        let flat_closure = Node::Form {
            fn_form: true,
            head: "add_to::add [u32 -> u32]".into(),
            items: vec![(Some("x".into()), Node::Atom("1".into()))],
        };
        assert_eq!(text(&flat_closure), "<fn add_to::add [u32 -> u32] |x = 1|>");
        // <fn ...> counts as a form
        let list = paren(
            "list".into(),
            vec![(None, fn_form("+ [u32 u32 -> u32]".into()))],
        );
        assert_eq!(text(&list), "(list\n    <fn + [u32 u32 -> u32]>)");
        let nested = paren(
            "box".into(),
            vec![(None, paren("box".into(), vec![(None, list)]))],
        );
        assert_eq!(
            text(&nested),
            "(box\n    (box\n        (list\n            <fn + [u32 u32 -> u32]>)))"
        );
    }

    #[test]
    fn the_listing_merges_both_texts() {
        // #assert_eq, #failed_example_report
        assert_eq!(listing("9", "8"), "--- left\n+++ right\n-9\n+8");
        let left =
            "(Team\n    name = \"core\"\n    lead = (Hacker skill = \"locks\" salary = 1.0))";
        let right =
            "(Team\n    name = \"core\"\n    lead = (Hacker skill = \"locks\" salary = 2.0))";
        assert_eq!(
            listing(left, right),
            "--- left\n+++ right\n (Team\n     name = \"core\"\n-    lead = (Hacker skill = \"locks\" salary = 1.0))\n+    lead = (Hacker skill = \"locks\" salary = 2.0))"
        );
        assert_eq!(
            listing("a\nb\nc\nd", "a\nx\nc\ny\nd"),
            "--- left\n+++ right\n a\n-b\n+x\n c\n+y\n d"
        );
        assert_eq!(listing("same", "same"), "--- left\n+++ right\n same");
    }
}
