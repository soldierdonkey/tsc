//! Canonical text (`#canonical_text`): the text of a value that `returns:`
//! (`#returns_as_text`) and assert_eq (`#assert_eq`) compare, and that
//! debug writes (`#debug`).
//!
//! The text is built from a value and its type. The value alone cannot give
//! an empty list's item type or a variant's type arguments
//! (`#constructed_value_text`), so each place that makes text passes the
//! type the typed IR gives it. A function is the exception: it knows its own
//! type, whose type parameters may have other names than the place gives them
//! (`#text_describes_value`).
//!
//! A part whose type has a program's own Canonical impl is written by it
//! (`#magic_per_part`): the evaluator calls the instance that
//! monomorphization recorded in `Program::canonical_impls`, and lays the
//! string it returns out with the rest (`#canonical_call`). Every other type
//! is written in magic's form (`#magic`), which the built-in impls share
//! (`#builtin_canonical_impls`).
//!
//! Text is built recursively, checking the stack at each level, so a value
//! too deep to write is a `stack_overflow` panic (`#resource_panics`), not a
//! crash. [`crate::layout`] lays it out.

use check::builtins::BuiltinKind;
use check::ir::{Access, FnDef, FnRef};
use check::mono::Program;
use check::resolve::ItemId;
use check::ty::{self, Adt, GArg, Namer, ParamId, Subst, Ty, Val};
use syntax::token::FancyPart;
use syntax::{Span, prelude};

use crate::fail::Failure;
use crate::interp::{Interp, bug, generic_copy};
use crate::layout::{self, Text};
use crate::num;
use crate::stack;
use crate::value::{Func, Value};

/// The canonical text of `v`, a value of type `t`, laid out
/// (`#canonical_layout`). `magic`: the type's own impl is ignored, though not
/// its parts' (`#canonical_of_magic`). `span` is the form that asked for the
/// text, where a value too deep to write panics.
pub(crate) fn canonical(
    interp: &mut Interp,
    v: &Value,
    t: &Ty,
    magic: bool,
    span: Span,
) -> Result<String, Failure> {
    let program = interp.program;
    let mut w = Writer {
        interp,
        program,
        span,
    };
    let text = if magic { w.magic(v, t)? } else { w.node(v, t)? };
    layout::write(&text, span)
}

/// Names types as canonical text does: a program's struct, enum or trait by
/// its full path (`#full_paths`).
struct FullNames<'p>(&'p Program);

impl Namer for FullNames<'_> {
    fn param_name(&self, p: ParamId) -> String {
        self.0.params.name(p).to_string()
    }

    fn item_name(&self, id: ItemId) -> String {
        let adt = self.0.adts.get(&Adt::Item(id)).map(|info| &info.path);
        match adt.or_else(|| self.0.trait_paths.get(&id)) {
            Some(path) => path.clone(),
            None => bug("a type names an item that is not a struct, an enum or a trait"),
        }
    }
}

/// A type as canonical text writes it, every alias expanded
/// (`#alias_canonical_text`): the IR's types are already expanded.
/// The only parameters left in them are those a generic fn's type declares
/// itself (`#generic_fn_text`).
pub fn type_text(program: &Program, t: &Ty) -> String {
    if t.has_params() {
        bug("a type parameter is left after monomorphization")
    }
    ty::show(t, &FullNames(program))
}

/// A type or value argument. A value argument is in its normal form
/// (`#value_argument_text`).
///
/// Temporary choice (The evaluator, in compiler/README.md): a type argument
/// can hold the type of a generic function, whose type parameters have names.
/// For data, the item type of an empty list or array included, they are the
/// names that its place gives. The groups on a function's path keep the names
/// in the type arguments that the function was made with, wherever it is
/// passed. The order of the bounds in such a type, and those that are repeated
/// or implied, go with the names.
fn arg_text(program: &Program, a: &GArg) -> String {
    match a {
        GArg::Ty(t) => type_text(program, t),
        GArg::Val(v) => {
            let v = v.normalize().unwrap_or_else(|_| v.clone());
            match v {
                Val::Nat(n) => n.to_string(),
                Val::Bool(b) => b.to_string(),
                _ => bug("a value argument is left unsettled after monomorphization"),
            }
        }
    }
}

/// A type or value argument in one pair of brackets, as code writes it
/// (`#constructed_value_text`).
fn group(program: &Program, a: &GArg) -> String {
    ty::bracketed(arg_text(program, a))
}

/// The groups of a constructor's or accessor's type arguments, each in its
/// own `[ ]`, as code writes them.
fn groups(program: &Program, args: &[GArg]) -> String {
    args.iter()
        .map(|a| format!(" {}", group(program, a)))
        .collect()
}

struct Writer<'w, 'p> {
    interp: &'w mut Interp<'p>,
    program: &'p Program,
    span: Span,
}

impl Writer<'_, '_> {
    /// The text of a value, by its type's own Canonical impl where the
    /// program has one.
    fn node(&mut self, v: &Value, t: &Ty) -> Result<Text, Failure> {
        let Some(&id) = self.program.canonical_impls.get(t) else {
            return self.magic(v, t);
        };
        let s = self.interp.canonical_impl(id, v, self.span)?;
        // #failing_text_as_returned: only examples check it
        Ok(layout::read(&s, self.span)?.unwrap_or_else(|_| Text::word(s)))
    }

    /// The text of a value in magic's form, whatever impl its type has.
    fn magic(&mut self, v: &Value, t: &Ty) -> Result<Text, Failure> {
        if stack::exhausted() {
            return Err(layout::too_deep(self.span));
        }
        Ok(match (t, v) {
            // #number_text, #float_text
            (Ty::Num(_), Value::Int(n)) => Text::word(n.to_string()),
            (Ty::Num(_), Value::Big(n)) => Text::word(n.to_string()),
            (Ty::Num(_), Value::F32(x)) => Text::word(num::f32_text(*x)),
            (Ty::Num(_), Value::F64(x)) => Text::word(num::f64_text(*x)),
            (Ty::Bool, Value::Bool(b)) => Text::word(b.to_string()),
            (Ty::Unit, _) => Text::word("()"),
            // #string_and_char_text
            (Ty::Char, Value::Char(c)) => Text::word(quoted([*c], '\'')),
            (Ty::Str, Value::Str(s)) => Text::word(quoted(s.chars(), '"')),
            (Ty::Adt(adt @ (Adt::List | Adt::Array), args), Value::Items(xs)) => {
                // #constructed_value_text: (array ...) around an array's
                // items, and the item type on an empty one
                let item = arg_ty(args, 0);
                let mut head = if *adt == Adt::List { "list" } else { "array" }.to_string();
                if xs.is_empty() {
                    head.push(' ');
                    head.push_str(&ty::bracketed(type_text(self.program, item)));
                }
                let items = xs
                    .iter()
                    .map(|x| self.node(x, item))
                    .collect::<Result<_, Failure>>()?;
                Text::form(head, items)
            }
            (Ty::Adt(Adt::Box, args), Value::Box(x)) => {
                Text::form("box", vec![self.node(x, arg_ty(args, 0))?])
            }
            // #pending_type_text: settled with the type (#open_map)
            (Ty::Adt(Adt::Map, _), _) => Text::form("todo", Vec::new()),
            (Ty::Adt(adt, args), Value::Data(d)) => self.data(*adt, args, d)?,
            (Ty::Fn(_), Value::Func(f)) => self.func(f, t)?,
            _ => bug("a value does not have the type its text is made from"),
        })
    }

    /// A struct or a variant (`#constructed_value_text`): its full name,
    /// every type argument, then every field by name, in declaration order.
    fn data(&mut self, adt: Adt, args: &[GArg], d: &crate::value::Data) -> Result<Text, Failure> {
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
            .map(|(f, x)| Ok(Text::bind(&f.name, self.node(x, &f.ty.subst(&s))?)))
            .collect::<Result<_, Failure>>()?;
        Ok(Text::form(head, items))
    }

    /// A function value (`#function_text_form`): `<fn`, its path, its type
    /// arguments, its type, then what it captured. `t`: the type of the
    /// place it was reached through.
    fn func(&mut self, f: &Func, t: &Ty) -> Result<Text, Failure> {
        let generic = matches!(t, Ty::Fn(f) if !f.forall.is_empty());
        // The type is the function's own, not the place's, which may name the
        // type parameters inside it otherwise (#text_describes_value)
        let own = match f {
            // A whole generic fn is in a capture, whose type is that of the
            // literal already (#generic_fn_text)
            _ if generic => t.clone(),
            // its text has no type (#fancy_string_text)
            Func::Fancy { .. } => t.clone(),
            Func::Static(r) => match self.program.type_of(r) {
                Some(own) => own,
                None => bug("a function value was not bound to an instance"),
            },
            Func::Closure { def, .. } => def.ty(),
            Func::Copy { generic, index } => generic_copy(generic, *index).0.ty(),
            Func::Generic { .. } => bug("a generic fn does not have a generic type"),
        };
        let ty = type_text(self.program, &own);
        let head = |path: String, targs: String| format!("{path}{targs} {ty}");
        let literal = |def: &FnDef, groups: &[Vec<GArg>]| {
            head(def.path.clone(), path_groups(self.program, groups))
        };
        Ok(match f {
            Func::Static(r) => Text::func(
                match r {
                    FnRef::Instance(id) => {
                        let def = &self.program.instance(*id).def;
                        let mut groups = &def.type_args[..];
                        // An instance with a generic type is the own name of
                        // the generic fn of a define or a method, used inside
                        // it: it stands for the generic fn, so the instance's
                        // own group, the last, is left out (#generic_fn_text)
                        if generic {
                            groups = groups.split_last().map_or(groups, |(_, around)| around);
                        }
                        literal(def, groups)
                    }
                    FnRef::Builtin { id, targs, own } => {
                        let b = id.get();
                        if b.kind == BuiltinKind::Intrinsic {
                            // #method_text: as if its body were written in
                            // the prelude, whose method it is named after
                            let path = format!("{}::{}", prelude::PATH.join("::"), b.name);
                            let (of_trait, own) = targs.split_at(targs.len() - own);
                            head(path, path_groups(self.program, [of_trait, own]))
                        } else {
                            // #builtin_function_text: no path
                            head(b.name.to_string(), path_groups(self.program, [targs]))
                        }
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
                },
                Vec::new(),
            ),
            Func::Closure { def, captures } | Func::Generic { def, captures, .. } => {
                Text::func(literal(def, &def.type_args), self.captures(def, captures)?)
            }
            Func::Copy { generic, index } => {
                let (def, captures) = generic_copy(generic, *index);
                Text::func(literal(def, &def.type_args), self.captures(def, captures)?)
            }
            // #fancy_string_text
            Func::Fancy { parts, .. } => Text::word(fancy_literal(parts)),
        })
    }

    /// What a fn literal captured (`#capture_text`), sorted by name, as
    /// `def.captures` is.
    fn captures(&mut self, def: &FnDef, values: &[Value]) -> Result<Vec<Text>, Failure> {
        def.captures
            .iter()
            .zip(values)
            .map(|(c, v)| Ok(Text::bind(&c.name, self.node(v, &c.ty)?)))
            .collect()
    }
}

/// The type arguments of each generic on a fn's path, one group each,
/// outermost first (`#function_text_form`). A generic with none has no
/// group.
fn path_groups<G: AsRef<[GArg]>>(program: &Program, groups: impl IntoIterator<Item = G>) -> String {
    groups
        .into_iter()
        .filter(|g| !g.as_ref().is_empty())
        .map(|g| {
            let args: Vec<String> = g.as_ref().iter().map(|a| arg_text(program, a)).collect();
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
