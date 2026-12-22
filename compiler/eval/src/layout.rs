//! The layout of canonical text (`#canonical_layout`), and reading a text
//! back from its tokens.
//!
//! Magic builds a [`Text`] from a value ([`crate::text`]). What a program's
//! own Canonical impl returns is a string, which [`read`] turns into the
//! same tree, so [`write`] lays both out alike, whatever spacing the impl
//! returned. `read` also makes the checks of `#canonical_text_checks`.
//!
//! Both walk the text recursively, checking the stack at each level, so a
//! text too deep to lay out is a `stack_overflow` panic
//! (`#resource_panics`), not a crash. No tree is deeper than `read`, or the
//! walk over the value, could go, so dropping one is safe too.

use syntax::token::{Delim, FancyPart, Keyword, Punct, Token, TokenKind};
use syntax::{FileId, Span};

use crate::fail::{Failure, kind};
use crate::stack;

/// A text before layout: pieces in a row. The text of a value is one piece
/// when magic writes it, and an impl may return any number, as in `1 / 2`.
#[derive(Debug, Default)]
pub struct Text(Vec<Piece>);

#[derive(Debug)]
struct Piece {
    /// Written straight after the piece before it, with no space.
    glued: bool,
    node: Node,
}

#[derive(Debug)]
enum Node {
    /// Text that never spreads: a literal, a name with its path, a
    /// separator, `()`.
    Word(String),
    /// `[ ]`: stays on one line, whatever it holds.
    Brackets(Text),
    /// `| |`: the captures of a `<fn ...>`, which spread with it. Anywhere
    /// else it stays on one line.
    Bars(Vec<Text>),
    /// The first item is the head, with its type arguments.
    Form(Shape, Vec<Text>),
}

/// What a form is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Parens,
    Braces,
    Fn,
}

impl Shape {
    fn open(self) -> &'static str {
        match self {
            Shape::Parens => "(",
            Shape::Braces => "{",
            Shape::Fn => "<fn",
        }
    }

    fn close(self) -> char {
        match self {
            Shape::Parens => ')',
            Shape::Braces => '}',
            Shape::Fn => '>',
        }
    }
}

impl Text {
    fn of(node: Node) -> Text {
        Text(vec![Piece { glued: false, node }])
    }

    /// Text that never spreads.
    pub fn word(s: impl Into<String>) -> Text {
        Text::of(Node::Word(s.into()))
    }

    /// `name = part`: a field or a capture. The part is one item with its
    /// name, however many pieces it has (`#part_is_one_item`).
    pub fn bind(name: &str, part: Text) -> Text {
        let mut t = Text::word(format!("{name} ="));
        t.0.extend(part.0);
        t
    }

    /// `(head item...)`. The head comes with its type arguments.
    pub fn form(head: impl Into<String>, items: Vec<Text>) -> Text {
        let mut all = vec![Text::word(head)];
        all.extend(items);
        Text::of(Node::Form(Shape::Parens, all))
    }

    /// `<fn head |capture...|>`. The head is the path, its type arguments
    /// and the type (`#function_text_form`).
    pub fn func(head: impl Into<String>, captures: Vec<Text>) -> Text {
        let mut head = Text::word(head);
        if !captures.is_empty() {
            head.0.push(Piece {
                glued: false,
                node: Node::Bars(captures),
            });
        }
        Text::of(Node::Form(Shape::Fn, vec![head]))
    }

    /// Whether the text is or holds a form, so a form around it is spread
    /// (`#no_line_width`).
    fn has_form(&self) -> bool {
        self.0.iter().any(|p| match &p.node {
            Node::Word(_) | Node::Brackets(_) => false,
            Node::Bars(items) => items.iter().any(Text::has_form),
            Node::Form(..) => true,
        })
    }
}

/// The panic of a value or a text that nests too deeply to write.
pub fn too_deep(span: Span) -> Failure {
    Failure::panic(
        kind::STACK_OVERFLOW,
        span,
        "out of stack: the value is too deep to write as text",
    )
}

// ---- writing ----

/// How a row of pieces is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Each form in it spreads when it holds another.
    Free,
    /// All on one line: inside `[ ]`, or `| |` outside a `<fn ...>`.
    Line,
    /// Directly in a `<fn ...>` that is spread: its `| |` puts each capture
    /// on a line of its own.
    Captures,
}

/// The text laid out. `span` is where a text too deep to write panics.
pub fn write(text: &Text, span: Span) -> Result<String, Failure> {
    let mut out = String::new();
    row(text, 0, Mode::Free, &mut out, span)?;
    Ok(out)
}

fn new_line(indent: usize, out: &mut String) {
    out.push('\n');
    out.extend(std::iter::repeat_n(' ', indent));
}

/// Writes the pieces of `text` on the line `out` ends with. `indent` is the
/// indent of the item they are in.
fn row(
    text: &Text,
    indent: usize,
    mode: Mode,
    out: &mut String,
    span: Span,
) -> Result<(), Failure> {
    if stack::exhausted() {
        return Err(too_deep(span));
    }
    for (i, p) in text.0.iter().enumerate() {
        if i > 0 && !p.glued {
            out.push(' ');
        }
        match &p.node {
            Node::Word(s) => out.push_str(s),
            Node::Brackets(t) => {
                out.push('[');
                row(t, indent, Mode::Line, out, span)?;
                out.push(']');
            }
            Node::Bars(items) => {
                out.push('|');
                let mut first = true;
                for t in items.iter().filter(|t| !t.0.is_empty()) {
                    if mode == Mode::Captures {
                        new_line(indent + 4, out);
                        row(t, indent + 4, Mode::Free, out, span)?;
                    } else {
                        if !first {
                            out.push(' ');
                        }
                        row(t, indent, Mode::Line, out, span)?;
                    }
                    first = false;
                }
                out.push('|');
            }
            Node::Form(shape, items) => {
                let mode = if mode == Mode::Line {
                    Mode::Line
                } else {
                    Mode::Free
                };
                form(*shape, items, indent, mode, out, span)?;
            }
        }
    }
    Ok(())
}

/// A form: on one line when it holds no other, and otherwise with its head
/// on the first line, then one item per line, four spaces in, and the
/// closers stacked at the end of the last (`#no_line_width`,
/// `#spread_fn_layout`).
fn form(
    shape: Shape,
    items: &[Text],
    indent: usize,
    mode: Mode,
    out: &mut String,
    span: Span,
) -> Result<(), Failure> {
    let spread = mode != Mode::Line && items.iter().any(Text::has_form);
    let inner = match (spread, shape) {
        (false, _) => mode,
        (true, Shape::Fn) => Mode::Captures,
        (true, _) => Mode::Free,
    };
    out.push_str(shape.open());
    // `<fn` is a word, so its first item has a space before it
    let mut first = shape != Shape::Fn;
    for (i, t) in items.iter().enumerate() {
        if t.0.is_empty() {
            continue; // an impl returned no text
        }
        let mut at = indent;
        if spread && i > 0 {
            at += 4;
            new_line(at, out);
        } else if !first {
            out.push(' ');
        }
        first = false;
        row(t, at, inner, out, span)?;
    }
    out.push(shape.close());
    Ok(())
}

// ---- reading ----

/// The tokens of a text, each with its closer when it opens something.
struct Tokens<'s> {
    source: &'s str,
    toks: Vec<Token>,
    /// For a `(`, `[` or `{`, an opening `|`, and the `<` of a `<fn ...>`
    /// that a `>` closes: the index of its closer.
    closer: Vec<Option<usize>>,
}

/// Reads a text from its tokens. The inner error says how the string fails
/// the check of `#canonical_text_checks`: it does not lex, holds a comment,
/// or does not close what it opens.
pub fn read(source: &str, span: Span) -> Result<Result<Text, String>, Failure> {
    let mut diags = Vec::new();
    let lexed = syntax::lexer::lex(FileId(0), source, &mut diags);
    if let Some(d) = diags.into_iter().next() {
        return Ok(Err(d.message));
    }
    if !lexed.comments.is_empty() {
        return Ok(Err("it holds a comment".into()));
    }
    let mut tokens = Tokens {
        source,
        closer: vec![None; lexed.tokens.len()],
        toks: lexed.tokens,
    };
    if let Err(why) = tokens.match_brackets() {
        return Ok(Err(why));
    }
    let n = tokens.toks.len();
    tokens.pair_level(0, n);
    let pieces = tokens.pieces(0, n, span)?;
    Ok(Ok(Text(pieces.into_iter().map(|(p, _)| p).collect())))
}

/// A string laid out from its tokens, or why it fails the check of
/// `#canonical_text_checks`. Only tests use it, to read a text back.
pub fn lay_out(source: &str, span: Span) -> Result<Result<String, String>, Failure> {
    match read(source, span)? {
        Ok(t) => write(&t, span).map(Ok),
        Err(why) => Ok(Err(why)),
    }
}

/// What a piece is to the pieces beside it, when a form is split into items.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// `-> = => @ :`, which join the pieces on both sides.
    Separator,
    /// `[ ]` or `| |`, which belong to the piece before them.
    Group,
    Other,
}

impl Tokens<'_> {
    fn text(&self, i: usize) -> &str {
        let s = self.toks[i].span;
        &self.source[s.start as usize..s.end as usize]
    }

    fn is_punct(&self, i: usize, p: Punct) -> bool {
        self.toks[i].kind == TokenKind::Punct(p)
    }

    fn is_op(&self, i: usize, op: &str) -> bool {
        matches!(&self.toks[i].kind, TokenKind::Ident(s) if s == op)
    }

    /// `<` then `fn`, before `hi`.
    fn is_fn_open(&self, i: usize, hi: usize) -> bool {
        i + 1 < hi && self.is_op(i, "<") && self.toks[i + 1].kind == TokenKind::Keyword(Keyword::Fn)
    }

    /// Whether every bracket and bar closes within the text, bars within
    /// one level of brackets (`#bar_pairing`). Sets the brackets' closers.
    fn match_brackets(&mut self) -> Result<(), String> {
        // None is a bar
        let mut open: Vec<(usize, Option<Delim>)> = Vec::new();
        let show = |d: Option<Delim>, close: bool| match (d, close) {
            (None, _) => '|',
            (Some(d), false) => d.open(),
            (Some(d), true) => d.close(),
        };
        for i in 0..self.toks.len() {
            match self.toks[i].kind {
                TokenKind::Open(d) => open.push((i, Some(d))),
                TokenKind::Bar if matches!(open.last(), Some((_, None))) => {
                    open.pop();
                }
                TokenKind::Bar => open.push((i, None)),
                TokenKind::Close(d) => match open.pop() {
                    None => return Err(format!("{} closes nothing", d.close())),
                    Some((o, Some(od))) if od == d => self.closer[o] = Some(i),
                    Some((_, od)) => {
                        return Err(format!(
                            "expected {} to close the {}, found {}",
                            show(od, true),
                            show(od, false),
                            d.close()
                        ));
                    }
                },
                _ => {}
            }
        }
        match open.last() {
            Some((_, d)) => Err(format!("{} is never closed", show(*d, false))),
            None => Ok(()),
        }
    }

    /// Finds the closers of the bars and the `<fn`s directly in `lo..hi`,
    /// the inside of one pair of brackets. A `<fn` is a level of its own
    /// for the bars in it, so the captures of a closure that another one
    /// captured are paired. Where that does not close every `<fn` and every
    /// bar, `<` and `fn` are plain words, as the spec says they are
    /// (`#function_text_form`), and the bars pair without them.
    fn pair_level(&mut self, lo: usize, hi: usize) {
        for fns in [true, false] {
            let mut pairs: Vec<(usize, usize)> = Vec::new();
            // each open bar (true) or <fn (false)
            let mut open: Vec<(usize, bool)> = Vec::new();
            let mut i = lo;
            while i < hi {
                if matches!(self.toks[i].kind, TokenKind::Open(_)) {
                    i = self.closer[i].map_or(i, |c| c) + 1;
                    continue;
                }
                if self.toks[i].kind == TokenKind::Bar {
                    match open.last() {
                        Some(&(o, true)) => {
                            pairs.push((o, i));
                            open.pop();
                        }
                        _ => open.push((i, true)),
                    }
                } else if fns && self.is_fn_open(i, hi) {
                    open.push((i, false));
                    // the token after it is the path, even when it is >
                    i += if i + 2 < hi && self.is_op(i + 2, ">") {
                        3
                    } else {
                        2
                    };
                    continue;
                } else if self.is_op(i, ">")
                    && let Some(&(o, false)) = open.last()
                    && !self.is_punct(i - 1, Punct::ColonColon)
                {
                    pairs.push((o, i));
                    open.pop();
                }
                i += 1;
            }
            if open.is_empty() {
                for (o, c) in pairs {
                    self.closer[o] = Some(c);
                }
                return;
            }
        }
    }

    /// Whether token `i` is written straight after the one before it, which
    /// is not an opener (`#category_spacing`, `#fn_text_spacing`).
    fn glued(&self, lo: usize, i: usize) -> bool {
        if i == lo {
            return false;
        }
        let word = |i: usize| match &self.toks[i].kind {
            TokenKind::Ident(s) => s.starts_with(|c: char| c.is_alphabetic() || c == '_'),
            TokenKind::Keyword(_) => true,
            _ => false,
        };
        let is = |i: usize, p: Punct| self.is_punct(i, p);
        // joiners: none on either side
        is(i, Punct::Dot)
            || is(i, Punct::ColonColon)
            || is(i - 1, Punct::Dot)
            || is(i - 1, Punct::ColonColon)
            || is(i - 1, Punct::Caret)
            || (is(i - 1, Punct::DotDot) && word(i))
            // <fn
            || self.is_fn_open(i - 1, i + 1)
            // ::=fn.0, the = itself being glued to the ::
            || (is(i - 1, Punct::Eq) && word(i) && i > lo + 1 && is(i - 2, Punct::ColonColon))
            // #infinity_spacing
            || (self.is_op(i - 1, "-") && self.is_op(i, "inf"))
    }

    /// The pieces of the tokens in `lo..hi`, the inside of one group.
    fn pieces(&mut self, lo: usize, hi: usize, span: Span) -> Result<Vec<(Piece, Part)>, Failure> {
        if stack::exhausted() {
            return Err(too_deep(span));
        }
        let mut out = Vec::new();
        let mut i = lo;
        while i < hi {
            let glued = self.glued(lo, i);
            let close = self.closer[i];
            let (node, part) = match (&self.toks[i].kind, close) {
                (TokenKind::Open(d), Some(c)) => {
                    let d = *d;
                    if d == Delim::Paren && c == i + 1 {
                        (Node::Word("()".into()), Part::Other)
                    } else {
                        self.pair_level(i + 1, c);
                        let inner = self.pieces(i + 1, c, span)?;
                        match d {
                            Delim::Paren => (Node::Form(Shape::Parens, items(inner)), Part::Other),
                            Delim::Brace => (Node::Form(Shape::Braces, items(inner)), Part::Other),
                            Delim::Bracket => (
                                Node::Brackets(Text(inner.into_iter().map(|(p, _)| p).collect())),
                                Part::Group,
                            ),
                        }
                    }
                }
                (TokenKind::Bar, Some(c)) => {
                    (Node::Bars(items(self.pieces(i + 1, c, span)?)), Part::Group)
                }
                (_, Some(c)) => (
                    Node::Form(Shape::Fn, items(self.pieces(i + 2, c, span)?)),
                    Part::Other,
                ),
                (kind, None) => {
                    let part = match kind {
                        TokenKind::Punct(
                            Punct::Arrow | Punct::Eq | Punct::FatArrow | Punct::At | Punct::Colon,
                        ) => Part::Separator,
                        _ => Part::Other,
                    };
                    (Node::Word(self.text(i).to_string()), part)
                }
            };
            out.push((Piece { glued, node }, part));
            i = close.unwrap_or(i) + 1;
        }
        Ok(out)
    }
}

/// Splits the pieces of a form or of `| |` into its items, as code is
/// (`#impl_text_items`): a piece starts a new one unless it is glued, it or
/// the piece before it is a separator, or it is a `[ ]` or a `| |` after
/// another piece.
fn items(pieces: Vec<(Piece, Part)>) -> Vec<Text> {
    let mut out: Vec<Text> = Vec::new();
    let mut before = Part::Separator;
    for (p, part) in pieces {
        let joins = p.glued || part != Part::Other || before == Part::Separator;
        match out.last_mut() {
            Some(t) if joins => t.0.push(p),
            _ => out.push(Text(vec![p])),
        }
        before = part;
    }
    out
}

/// Whether two texts hold the same tokens, so the spaces between tokens do
/// not count (`#returns_as_text`). Text that does not lex is compared with
/// each run of whitespace made one space.
pub fn same_tokens(a: &str, b: &str) -> bool {
    let lex = |t: &str| -> Option<Vec<TokenKind>> {
        let mut diags = Vec::new();
        let lexed = syntax::lexer::lex(FileId(0), t, &mut diags);
        // a fancy string's parameters hold spans, which differ with the
        // spaces before them
        let blank = Span::new(FileId(0), 0, 0);
        let kind = |k: TokenKind| match k {
            TokenKind::Fancy(parts) => TokenKind::Fancy(
                parts
                    .into_iter()
                    .map(|p| match p {
                        FancyPart::Param(n, _) => FancyPart::Param(n, blank),
                        p => p,
                    })
                    .collect(),
            ),
            k => k,
        };
        (diags.is_empty() && lexed.comments.is_empty())
            .then(|| lexed.tokens.into_iter().map(|t| kind(t.kind)).collect())
    };
    match (lex(a), lex(b)) {
        (Some(x), Some(y)) => x == y,
        _ => {
            let words = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
            words(a) == words(b)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span() -> Span {
        Span::new(FileId(0), 0, 0)
    }

    #[track_caller]
    fn laid(source: &str) -> String {
        lay_out(source, span()).unwrap().expect(source)
    }

    #[track_caller]
    fn refused(source: &str) -> String {
        lay_out(source, span()).unwrap().expect_err(source)
    }

    /// The layout is a fixed point: laid out again, a text is the same.
    #[track_caller]
    fn lays(source: &str, want: &str) {
        assert_eq!(laid(source), want);
        assert_eq!(laid(want), want);
        assert!(same_tokens(source, want));
    }

    #[test]
    fn spaces_between_tokens_do_not_count() {
        // #returns_as_text
        assert!(same_tokens("(list 1 2)", "(list 1  2 )"));
        assert!(same_tokens(
            "(Option.Some [Point]\n    value = (Point x = 1 y = 2))",
            "(Option.Some [Point] value = (Point x = 1 y = 2))"
        ));
        assert!(!same_tokens("(list 1 2)", "(list 1 3)"));
        assert!(!same_tokens("9", "8"));
        assert!(!same_tokens("\"a b\"", "\"a  b\""));
        assert!(same_tokens("nan", "nan"));
        assert!(!same_tokens("0.0", "-0.0"));
        assert!(same_tokens("(list `a${x}`)", "(list  `a${x}`)"));
    }

    #[test]
    fn a_form_spreads_only_when_it_holds_a_form() {
        // #no_line_width, #spread_fn_layout
        let text = |t: Text| write(&t, span()).unwrap();
        let bind = |name: &str, value: &str| Text::bind(name, Text::word(value));
        let point = || Text::form("Point", vec![bind("x", "1"), bind("y", "2")]);
        assert_eq!(text(point()), "(Point x = 1 y = 2)");
        assert_eq!(
            text(Text::form(
                "Option.Some [Point]",
                vec![Text::bind("value", point())]
            )),
            "(Option.Some [Point]\n    value = (Point x = 1 y = 2))"
        );
        let rate = Text::form("Rate", vec![bind("percent", "3")]);
        assert_eq!(
            text(Text::func(
                "price::fn.0 [u32 -> u32]",
                vec![bind("base", "10"), Text::bind("rate", rate)]
            )),
            "<fn price::fn.0 [u32 -> u32] |\n    base = 10\n    rate = (Rate percent = 3)|>"
        );
        assert_eq!(
            text(Text::func("add_to::add [u32 -> u32]", vec![bind("x", "1")])),
            "<fn add_to::add [u32 -> u32] |x = 1|>"
        );
        // <fn ...> counts as a form
        let list = || {
            Text::form(
                "list",
                vec![Text::func(
                    "std::prelude::+ [u32] [u32 u32 -> u32]",
                    Vec::new(),
                )],
            )
        };
        assert_eq!(
            text(list()),
            "(list\n    <fn std::prelude::+ [u32] [u32 u32 -> u32]>)"
        );
        assert_eq!(
            text(Text::form("box", vec![Text::form("box", vec![list()])])),
            "(box\n    (box\n        (list\n            <fn std::prelude::+ [u32] [u32 u32 -> u32]>)))"
        );
    }

    #[test]
    fn a_part_is_one_item() {
        // #part_is_one_item: however many words its impl returned
        let part = |s: &str| read(s, span()).unwrap().unwrap();
        let text = |t: Text| write(&t, span()).unwrap();
        assert_eq!(
            text(Text::form(
                "Pair",
                vec![
                    Text::bind("first", part("1/2")),
                    Text::bind("second", part("(box 1)")),
                ]
            )),
            "(Pair\n    first = 1 / 2\n    second = (box 1))"
        );
        // an impl may return no text at all
        assert_eq!(
            text(Text::form("list", vec![part(""), part("a"), part("")])),
            "(list a)"
        );
        assert_eq!(
            text(Text::form("S", vec![Text::bind("a", part(""))])),
            "(S a =)"
        );
        assert_eq!(text(part("")), "");
    }

    #[test]
    fn spaces_follow_the_categories() {
        // #category_spacing
        lays("( Ratio   1 )", "(Ratio 1)");
        lays("1/2", "1 / 2");
        lays("a\n\n b\t c", "a b c");
        lays("(f(g)[u8])", "(f\n    (g) [u8])");
        lays("[  -> u32 ]", "[-> u32]");
        lays("x:u32", "x : u32");
        lays("a=1", "a = 1");
        lays("jane.dept", "jane.dept");
        lays("circle :: Shape", "circle::Shape");
        lays("(list ^LUCKY .. )", "(list ^LUCKY ..)");
        lays("(Hacker .. jane x=1)", "(Hacker ..jane x = 1)");
        lays("(f).x", "(f).x");
        lays("(a.0.1)", "(a.0.1)");
        // a token keeps its own text
        lays(
            "(\"\\x41  b\"   '\\n' 1_000 `a ${n}`)",
            "(\"\\x41  b\" '\\n' 1_000 `a ${n}`)",
        );
    }

    #[test]
    fn infinities_and_fns_are_written_together() {
        // #infinity_spacing
        lays("(P x = - inf y = inf)", "(P x = -inf y = inf)");
        lays("(- 1 inf)", "(- 1 inf)");
        lays("(P x = -1.5 y = 1e-05)", "(P x = -1.5 y = 1e-05)");
        // #fn_text_spacing
        lays(
            "< fn std :: prelude::+ [u32] [u32 u32->u32] >",
            "<fn std::prelude::+ [u32] [u32 u32 -> u32]>",
        );
        lays(
            "<fn m::S::run:: = fn.0 [-> u8]>",
            "<fn m::S::run::=fn.0 [-> u8]>",
        );
        lays(
            "<fn m::E::V::run::=fn.0::go.1 [-> u8]>",
            "<fn m::E::V::run::=fn.0::go.1 [-> u8]>",
        );
    }

    #[test]
    fn forms_spread_from_their_tokens() {
        // #no_line_width
        lays(
            "(A b = (B c = (C)) d = 2)",
            "(A\n    b = (B\n        c = (C))\n    d = 2)",
        );
        lays("(A\n    b = 1)", "(A b = 1)");
        // #impl_text_items: name = value is one item, and so is a pattern
        // with its name
        lays("(Mix a=1 b=(Half 2))", "(Mix\n    a = 1\n    b = (Half 2))");
        lays(
            "(match xs l @ (list ..)=>l)",
            "(match\n    xs\n    l @ (list ..) => l)",
        );
        // () is a literal, and [ ] holds type arguments
        lays(
            "(Option.Some [Unit] value = ())",
            "(Option.Some [Unit] value = ())",
        );
        lays(
            "(Dial [(+ N 3)] reading = 1)",
            "(Dial [(+ N 3)] reading = 1)",
        );
        lays(
            "(list [[[forall T] T -> T]])",
            "(list [[[forall T] T -> T]])",
        );
        // | | outside a <fn ...> stays on the line it starts on
        lays(
            "{fn |x : u32 = (f (g))  -> u32| (+ x y)}",
            "{fn |x : u32 = (f (g)) -> u32|\n    (+ x y)}",
        );
    }

    #[test]
    fn a_fn_is_a_form_when_it_closes() {
        // #function_text_form, #spread_fn_layout
        lays(
            "<fn m::f [u8] [-> u8] | a = (box 1) b = 2 |>",
            "<fn m::f [u8] [-> u8] |\n    a = (box 1)\n    b = 2|>",
        );
        // the captures of a captured closure
        lays(
            "(list <fn a [-> u8] |f = <fn b [-> u8] |x = 1|> y = 2|>)",
            "(list\n    <fn a [-> u8] |\n        f = <fn b [-> u8] |x = 1|>\n        y = 2|>)",
        );
        // the path may be >, alone or after its module
        lays(
            "(box <fn > [i32 i32 -> bool]>)",
            "(box\n    <fn > [i32 i32 -> bool]>)",
        );
        lays(
            "(box <fn std::prelude::> [i32] [i32 i32 -> bool]>)",
            "(box\n    <fn std::prelude::> [i32] [i32 i32 -> bool]>)",
        );
        lays(
            "(box <fn < [i32 i32 -> bool]>)",
            "(box\n    <fn < [i32 i32 -> bool]>)",
        );
        // with no >, they are plain words
        lays("(a <fn b)", "(a <fn b)");
        lays("(a <fn b | c <fn | d)", "(a <fn b |c <fn| d)");
        lays("(> 2 1)", "(> 2 1)");
    }

    #[test]
    fn text_that_fails_its_check_says_why() {
        // #canonical_text_checks
        assert_eq!(refused("(Couple 1 2"), "( is never closed");
        assert_eq!(refused("(a) [b"), "[ is never closed");
        assert_eq!(refused("|a = 1"), "| is never closed");
        assert_eq!(refused("1)"), ") closes nothing");
        assert_eq!(refused("(a]"), "expected ) to close the (, found ]");
        assert_eq!(refused("{fn |a}"), "expected | to close the |, found }");
        assert_eq!(refused("a ; b"), "it holds a comment");
        assert_eq!(refused("\"a"), "this string has no closing \"");
        assert_eq!(refused("1 , 2"), ", is not a token");
        // the first of these is the message
        assert_eq!(refused("(a ; b"), "it holds a comment");
    }

    #[test]
    fn a_deep_text_is_laid_out_or_runs_out_of_stack() {
        // #resource_panics: it never crashes, in reading, writing or
        // dropping the tree
        for depth in [1_000, 100_000, 300_000, 1_000_000] {
            let source = format!("{}{}", "(".repeat(depth), ")".repeat(depth));
            let r = stack::with_stack(|| read(&source, span()).map(|t| t.is_ok()));
            match r {
                Ok(read) => assert!(read),
                Err(f) => assert_eq!(f.kind(), Some(kind::STACK_OVERFLOW)),
            }
        }
        let source = "(a ".repeat(1_000) + &")".repeat(1_000);
        let r = stack::with_stack(|| lay_out(&source, span()));
        let text = r.unwrap().unwrap();
        assert!(text.starts_with("(a\n    (a\n        (a\n"));
        assert_eq!(text.lines().count(), 1_000);
    }
}
