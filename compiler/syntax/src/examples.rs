//! Reading doc examples (`#doc_examples`): the example entries of each doc
//! (`#doc_entries`, `#example_kinds`), each example's code
//! (`#example_code`), and the outcomes stated on its lines
//! (`#outcome_words`, `#prints_check`), with the rules of where each may go
//! (`#outcome_placement`).
//!
//! An example's code is parsed with spans into its module's own file: every
//! byte of the file but the code is blanked, so each token keeps its offset,
//! line and column, and a report gives the real line.
//!
//! Only the example entries are read. The other rules of docs (summaries,
//! entry order, what each doc needs) are not checked yet.

use std::ops::Range;

use crate::ast::{Docs, Expr, Item, ItemKind, Module, Type};
use crate::diag::{Diagnostic, category};
use crate::lexer;
use crate::parser;
use crate::source::{Span, line_index, line_starts};
use crate::token::{Comment, CommentKind};

/// Where an example's code goes, and whether it runs (`#example_kinds`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExampleKind {
    /// `example main:`: the lines are the items of one do, main's body.
    Main,
    /// `example:`: the lines are top-level items.
    Items,
    /// `example main compile:`: as `example main:`, never run.
    MainCompile,
    /// `example compile:`: as `example:`, never run.
    ItemsCompile,
}

impl ExampleKind {
    pub fn runs(self) -> bool {
        matches!(self, ExampleKind::Main | ExampleKind::Items)
    }

    /// The lines are the items of main's do.
    pub fn is_main(self) -> bool {
        matches!(self, ExampleKind::Main | ExampleKind::MainCompile)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ExampleKind::Main => "example main:",
            ExampleKind::Items => "example:",
            ExampleKind::MainCompile => "example main compile:",
            ExampleKind::ItemsCompile => "example compile:",
        }
    }
}

/// An example's code, parsed.
#[derive(Clone, Debug)]
pub enum Code {
    /// The items of main's do (`example main:`).
    Values(Vec<Expr>),
    /// Top-level items (`example:`).
    Items(Vec<Item>),
}

impl Code {
    /// The span of each item, in order.
    pub fn spans(&self) -> Vec<Span> {
        match self {
            Code::Values(vs) => vs.iter().map(|v| v.span).collect(),
            Code::Items(is) => is.iter().map(|i| i.span).collect(),
        }
    }
}

/// One doc example.
#[derive(Clone, Debug)]
pub struct Example {
    pub kind: ExampleKind,
    /// The example entry's line, as `;: example main:`.
    pub entry: Span,
    pub code: Code,
    /// The 0-based lines of the file its code is on.
    pub lines: Range<usize>,
    pub outcomes: Vec<Outcome>,
    /// The errors of its code (lexical and syntax errors), each to be
    /// stated by an `error:` (`#errors_stated`), and of its outcomes, which
    /// never are.
    pub code_errors: Vec<Diagnostic>,
    pub outcome_errors: Vec<Diagnostic>,
}

impl Example {
    /// Whether the example states an error, so is never run
    /// (`#outcome_placement`).
    pub fn states_error(&self) -> bool {
        self.outcomes
            .iter()
            .any(|o| matches!(o.kind, OutcomeKind::Error(_)))
    }
}

/// An outcome stated on a line of an example (`#outcome_words`).
#[derive(Clone, Debug)]
pub struct Outcome {
    pub kind: OutcomeKind,
    /// The outcome's text in its comment.
    pub span: Span,
    /// The 0-based line it is on.
    pub line: usize,
}

#[derive(Clone, Debug)]
pub enum OutcomeKind {
    /// `returns: X`: the text X, compared with the value's canonical text
    /// (`#returns_as_text`).
    Returns(String),
    /// `type: T`; None when T does not parse, an error already reported.
    Type(Option<Type>),
    /// `name : T` (`#type_outcomes`).
    Binds(String, Option<Type>),
    /// `prints: X`, with the lines that continue it (`#prints_check`).
    Prints(Vec<String>),
    /// `warning: L`, by its category (`#outcome_category`).
    Warning(String),
    /// `error: E`, by its category.
    Error(String),
    /// `panics: P`, by its category, the panic's kind.
    Panics(String),
}

impl OutcomeKind {
    pub fn word(&self) -> &'static str {
        match self {
            OutcomeKind::Returns(_) => "returns:",
            OutcomeKind::Type(_) => "type:",
            OutcomeKind::Binds(..) => "name : T",
            OutcomeKind::Prints(_) => "prints:",
            OutcomeKind::Warning(_) => "warning:",
            OutcomeKind::Error(_) => "error:",
            OutcomeKind::Panics(_) => "panics:",
        }
    }
}

/// The words that start an entry (`#doc_entries`), and whether each takes
/// names before its `:`.
const ENTRY_WORDS: [(&str, bool); 10] = [
    ("type", true),
    ("param", true),
    ("default", true),
    ("field", true),
    ("variant", true),
    ("example", true),
    ("returns", false),
    ("errors", false),
    ("panics", false),
    ("law", false),
];

/// The words that start an outcome (`#outcome_words`). The `name : T` form
/// has none.
const OUTCOME_WORDS: [&str; 6] = [
    "returns:", "type:", "prints:", "warning:", "error:", "panics:",
];

/// Every doc example of a module, in source order: its module doc's
/// (`#module_doc_contents`), then each doc's, the docs in place included
/// (`#doc_in_place`).
pub fn read_examples(module: &Module, text: &str) -> Vec<Example> {
    let mut docs: Vec<&[Comment]> = Vec::new();
    if !module.doc.is_empty() {
        docs.push(&module.doc);
    }
    for item in &module.items {
        collect_docs(item, &mut docs);
    }
    docs.sort_by_key(|d| d[0].span.start);
    let reader = Reader {
        file_text: text,
        starts: line_starts(text),
    };
    docs.into_iter().flat_map(|d| reader.doc(d)).collect()
}

fn collect_docs<'m>(item: &'m Item, out: &mut Vec<&'m [Comment]>) {
    let mut push = |d: &'m Docs| {
        if !d.doc.is_empty() {
            out.push(&d.doc);
        }
    };
    push(&item.docs);
    let fields = |list: &'m Option<crate::ast::BarList>| {
        list.iter()
            .flat_map(|l| l.params.iter().map(|p| &p.docs))
            .collect::<Vec<_>>()
    };
    match &item.kind {
        ItemKind::Struct { fields: f, .. } => fields(f).into_iter().for_each(push),
        ItemKind::Enum { variants, .. } => {
            for v in variants {
                push(&v.docs);
                fields(&v.fields).into_iter().for_each(&mut push);
            }
        }
        ItemKind::Trait { entries, .. } => entries.iter().for_each(|e| push(&e.docs)),
        ItemKind::Impl { entries, .. } => entries.iter().for_each(|e| push(&e.docs)),
        _ => {}
    }
}

struct Reader<'t> {
    file_text: &'t str,
    starts: Vec<usize>,
}

/// How many spaces start a doc line's text.
fn indent(t: &str) -> usize {
    t.len() - t.trim_start_matches(' ').len()
}

/// The example kind an entry line names, if it is an example entry; None
/// for any other entry. `Err(())` when the line is not an entry.
fn entry_kind(t: &str) -> Result<Option<ExampleKind>, ()> {
    let t = t.trim_start_matches(' ');
    let colon = t.find(':').ok_or(())?;
    let mut words = t[..colon].split(' ').filter(|w| !w.is_empty());
    let first = words.next().ok_or(())?;
    let &(_, takes_names) = ENTRY_WORDS.iter().find(|(w, _)| *w == first).ok_or(())?;
    let names: Vec<&str> = words.collect();
    if !takes_names && !names.is_empty() {
        return Err(());
    }
    let is_name = |n: &str| {
        n.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
    };
    if !names.iter().all(|n| is_name(n)) {
        return Err(());
    }
    if first != "example" {
        return Ok(None);
    }
    Ok(Some(match names.as_slice() {
        [] => ExampleKind::Items,
        ["main"] => ExampleKind::Main,
        ["main", "compile"] => ExampleKind::MainCompile,
        ["compile"] => ExampleKind::ItemsCompile,
        _ => return Err(()),
    }))
}

impl Reader<'_> {
    fn line_of(&self, offset: u32) -> usize {
        line_index(&self.starts, offset as usize)
    }

    /// The examples of one doc: each example entry, and the lines after it
    /// up to the next entry or the end of the doc (`#example_code`).
    fn doc(&self, doc: &[Comment]) -> Vec<Example> {
        let Some(base) = doc
            .iter()
            .find(|c| !c.text.trim().is_empty())
            .map(|c| indent(&c.text))
        else {
            return Vec::new();
        };
        let is_entry = |c: &Comment| indent(&c.text) == base && entry_kind(&c.text).is_ok();
        let mut out = Vec::new();
        for (i, c) in doc.iter().enumerate() {
            if !is_entry(c) {
                continue;
            }
            let Ok(Some(kind)) = entry_kind(&c.text) else {
                continue;
            };
            let end = doc[i + 1..]
                .iter()
                .position(is_entry)
                .map_or(doc.len(), |k| i + 1 + k);
            out.push(self.example(kind, c, &doc[i + 1..end]));
        }
        out
    }

    fn example(&self, kind: ExampleKind, entry: &Comment, lines: &[Comment]) -> Example {
        let file = entry.span.file;
        // the file with everything but the code blanked
        let mut mask: Vec<u8> = self
            .file_text
            .bytes()
            .map(|b| if b == b'\n' { b'\n' } else { b' ' })
            .collect();
        for c in lines {
            let marker = if c.kind == CommentKind::ModuleDoc {
                3
            } else {
                2
            };
            let r = (c.span.start as usize + marker)..c.span.end as usize;
            mask[r.clone()].copy_from_slice(&self.file_text.as_bytes()[r]);
        }
        let mask = String::from_utf8(mask).expect("whole chars are copied, the rest is ASCII");
        let mut code_errors = Vec::new();
        let lexed = lexer::lex(file, &mask, &mut code_errors);
        let code = if kind.is_main() {
            Code::Values(parser::parse_values(
                file,
                &mask,
                &lexed.tokens,
                &mut code_errors,
            ))
        } else {
            Code::Items(parser::parse_items(
                file,
                &mask,
                &lexed.tokens,
                &mut code_errors,
            ))
        };
        let first = self.line_of(entry.span.start) + 1;
        let last = lines
            .last()
            .map_or(first, |c| self.line_of(c.span.start) + 1);
        let mut ex = Example {
            kind,
            entry: entry.span,
            code,
            lines: first..last,
            outcomes: Vec::new(),
            code_errors,
            outcome_errors: Vec::new(),
        };
        self.outcomes(&mut ex, &lexed.comments);
        self.placement(&mut ex);
        ex
    }

    /// The outcomes stated in the code's comments (`#outcome_words`).
    fn outcomes(&self, ex: &mut Example, comments: &[Comment]) {
        // a prints: that further lines may continue: the outcome, the
        // columns of its ; and of its :, and the line that would continue it
        let mut open: Option<(usize, u32, usize, u32)> = None;
        for c in comments {
            if c.kind != CommentKind::Plain {
                continue;
            }
            // the text after all its semicolons, and where it starts in the
            // file (#comment_levels)
            let text = c.text.trim_start_matches(';');
            let semis = c.text.len() - text.len();
            let text_start = c.span.start as usize + 1 + semis;
            if !c.trailing {
                // #prints_check: ; in the column of the ; and : in the
                // column of the : of prints:
                if let Some((o, semi, colon, line)) = open
                    && c.line == line
                    && c.column == semi
                    && let Some(rest) = continues(&c.text, colon - semi as usize - 1)
                {
                    if let OutcomeKind::Prints(ls) = &mut ex.outcomes[o].kind {
                        ls.push(rest);
                    }
                    open = Some((o, semi, colon, line + 1));
                    continue;
                }
                open = None;
                // #outcome_words: on a line of its own, an outcome would be
                // about no item. name : T is not looked for, since an
                // ordinary comment may look like it.
                let t = text.trim();
                if let Some(word) = OUTCOME_WORDS.iter().find(|w| t.starts_with(**w)) {
                    let start = text_start + text.len() - text.trim_start().len();
                    ex.outcome_errors.push(Diagnostic::error(
                        category::DOC,
                        Span::new(c.span.file, start, start + t.len()),
                        format!(
                            "{word} states nothing on a line of its own; \
                             put it at the end of the item's line"
                        ),
                    ));
                }
                continue;
            }
            open = None;
            let parts = split_outcomes(text);
            for (k, (at, part)) in parts.iter().enumerate() {
                let lead = part.len() - part.trim_start().len();
                let part_text = part.trim();
                let start = text_start + at + lead;
                let span = Span::new(c.span.file, start, start + part_text.len());
                let Some(kind) = self.outcome(part_text, start, ex) else {
                    if k == 0 {
                        // an ordinary comment, not checked
                        break;
                    }
                    // a remark after an outcome, for the reader
                    continue;
                };
                if let OutcomeKind::Prints(_) = kind {
                    let colon = c.column as usize
                        + 1
                        + semis
                        + text[..at + lead].chars().count()
                        + "prints".len();
                    open = Some((ex.outcomes.len(), c.column, colon, c.line + 1));
                }
                ex.outcomes.push(Outcome {
                    kind,
                    span,
                    line: c.line as usize,
                });
            }
        }
    }

    /// One outcome, from its text, which starts at byte `start` of the
    /// file. None when the text starts with no outcome word.
    fn outcome(&self, t: &str, start: usize, ex: &mut Example) -> Option<OutcomeKind> {
        let category = |rest: &str| {
            rest.split(|c: char| c == ',' || c.is_whitespace())
                .find(|w| !w.is_empty())
                .unwrap_or("")
                .to_string()
        };
        let after = |word: &str| t.strip_prefix(word);
        if let Some(rest) = after("returns:") {
            return Some(OutcomeKind::Returns(rest.trim().to_string()));
        }
        if let Some(rest) = after("type:") {
            let at = start + t.len() - rest.trim_start().len();
            return Some(OutcomeKind::Type(self.ty(rest.trim(), at, ex)));
        }
        if let Some(rest) = after("prints:") {
            let line = rest.strip_prefix(' ').unwrap_or(rest);
            return Some(OutcomeKind::Prints(vec![line.trim_end().to_string()]));
        }
        if let Some(rest) = after("warning:") {
            return Some(OutcomeKind::Warning(category(rest)));
        }
        if let Some(rest) = after("error:") {
            return Some(OutcomeKind::Error(category(rest)));
        }
        if let Some(rest) = after("panics:") {
            return Some(OutcomeKind::Panics(category(rest)));
        }
        // name : T
        let (name, rest) = t.split_once(" : ")?;
        let is_ident = name
            .chars()
            .next()
            .is_some_and(|c| c.is_lowercase() || c == '_')
            && name.chars().all(|c| c.is_alphanumeric() || c == '_');
        if !is_ident {
            return None;
        }
        let at = start + t.len() - rest.trim_start().len();
        Some(OutcomeKind::Binds(
            name.to_string(),
            self.ty(rest.trim(), at, ex),
        ))
    }

    /// Parses the type an outcome states, at its own place in the file.
    fn ty(&self, t: &str, start: usize, ex: &mut Example) -> Option<Type> {
        let file = ex.entry.file;
        let mut mask: Vec<u8> = self
            .file_text
            .bytes()
            .map(|b| if b == b'\n' { b'\n' } else { b' ' })
            .collect();
        mask[start..start + t.len()].copy_from_slice(t.as_bytes());
        let mask = String::from_utf8(mask).expect("whole chars are copied, the rest is ASCII");
        let lexed = lexer::lex(file, &mask, &mut ex.outcome_errors);
        parser::parse_type(file, &mask, &lexed.tokens, &mut ex.outcome_errors)
    }

    /// Reports each outcome where it may not go (`#outcome_placement`).
    fn placement(&self, ex: &mut Example) {
        let spans = ex.code.spans();
        let end_lines: Vec<usize> = spans.iter().map(|s| self.line_of(s.end - 1)).collect();
        let last_line = end_lines.last().copied();
        // in an example:, the define of main, which comes last
        let main_last = match &ex.code {
            Code::Items(items) => items.last().is_some_and(
                |i| matches!(&i.kind, ItemKind::Define { name, .. } if name.name == "main"),
            ),
            Code::Values(_) => false,
        };
        let states_error = ex.states_error();
        let has = |f: fn(&OutcomeKind) -> bool| ex.outcomes.iter().any(|o| f(&o.kind));
        let both = has(|k| matches!(k, OutcomeKind::Returns(_)))
            && has(|k| matches!(k, OutcomeKind::Panics(_)));
        let mut errors = Vec::new();
        for o in &ex.outcomes {
            let on_last = Some(o.line) == last_line;
            let word = o.kind.word();
            let problem = match &o.kind {
                OutcomeKind::Returns(_) | OutcomeKind::Panics(_) | OutcomeKind::Prints(_)
                    if !ex.kind.runs() =>
                {
                    Some(format!(
                        "{word} cannot be checked in an {}, which never runs",
                        ex.kind.as_str()
                    ))
                }
                OutcomeKind::Returns(_) | OutcomeKind::Panics(_) | OutcomeKind::Prints(_)
                    if states_error =>
                {
                    Some(format!(
                        "{word} cannot be checked in an example with an error:, which never runs"
                    ))
                }
                OutcomeKind::Returns(_) if !ex.kind.is_main() => {
                    Some("returns: is not used in an example:, since main returns ()".into())
                }
                OutcomeKind::Returns(_) | OutcomeKind::Panics(_) if both => {
                    Some("returns: and panics: never go together".into())
                }
                OutcomeKind::Returns(_) | OutcomeKind::Panics(_)
                    if ex.kind.is_main() && !on_last =>
                {
                    Some(format!("{word} may only be on the last item"))
                }
                OutcomeKind::Prints(_) if ex.kind.is_main() && !end_lines.contains(&o.line) => {
                    Some("prints: goes on the line where an item ends".into())
                }
                OutcomeKind::Prints(_) | OutcomeKind::Panics(_)
                    if !(ex.kind.is_main() || on_last && main_last) =>
                {
                    Some(format!(
                        "in an example:, {word} goes only on the define of main, which comes last"
                    ))
                }
                _ => None,
            };
            if let Some(message) = problem {
                errors.push(Diagnostic::error(category::DOC, o.span, message));
            }
        }
        ex.outcome_errors.extend(errors);
    }
}

/// The parts of an outcome comment, separated by `;` outside literals, each
/// with its byte offset in the text (`#outcome_words`).
fn split_outcomes(t: &str) -> Vec<(usize, &str)> {
    let b = t.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            q @ (b'"' | b'`') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
            }
            // a char literal, only when one closes it: a ' in a remark, as
            // in "i32's", starts none
            b'\'' => {
                let len = char_literal_len(&t[i..]);
                if len > 0 {
                    i += len - 1;
                }
            }
            b';' => {
                parts.push((start, &t[start..i]));
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push((start, &t[start..]));
    parts
}

/// The length in bytes of the char literal `t` starts with, or 0.
fn char_literal_len(t: &str) -> usize {
    let mut chars = t.char_indices().skip(1);
    match chars.next() {
        Some((_, '\\')) => t[1..].find('\'').map_or(0, |k| k + 2),
        Some((_, c)) if c != '\'' => match chars.next() {
            Some((k, '\'')) => k + 1,
            _ => 0,
        },
        _ => 0,
    }
}

/// The output line a continuation of prints: gives: its text has a `:` at
/// char `colon`, after more semicolons (`#comment_levels`), if any, and
/// spaces only, then a space and the line, or nothing for an empty line
/// (`#prints_check`).
fn continues(text: &str, colon: usize) -> Option<String> {
    let after = text.trim_start_matches(';');
    let mut chars = after.chars();
    for _ in 0..colon.checked_sub(text.len() - after.len())? {
        if chars.next()? != ' ' {
            return None;
        }
    }
    if chars.next()? != ':' {
        return None;
    }
    let rest: String = chars.collect();
    Some(
        rest.strip_prefix(' ')
            .unwrap_or(&rest)
            .trim_end()
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::SourceMap;

    fn examples(text: &str) -> Vec<Example> {
        let mut sources = SourceMap::new();
        let file = sources.add("src/main.tsc", text);
        let mut diags = Vec::new();
        let module = crate::parse_module(file, vec!["main".into()], text, &mut diags);
        assert!(diags.is_empty(), "{diags:?}");
        read_examples(&module, text)
    }

    #[test]
    fn entries_and_kinds() {
        // #example_entries, #example_kinds, #example_code
        let text = "\
;: Prints n.
;: param n: the number
;: returns: ()
;: example main:
;:   (countdown 3)  ; prints: 3
;:                  ;       : 2
;:                  ;       :
;:                  ;       : 1
;: example main:
;:   (let start : u32 = 2)
;:
;:   (countdown start)  ; type: Unit; start : u32
;: example:
;:   (define main = {fn |-> Unit| (countdown 1)})  ; prints: 1
;: example main compile:
;:   (countdown 0)
(define countdown = {fn |n : u32 -> Unit| ()})
";
        let ex = examples(text);
        let kinds: Vec<ExampleKind> = ex.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            [
                ExampleKind::Main,
                ExampleKind::Main,
                ExampleKind::Items,
                ExampleKind::MainCompile
            ]
        );
        assert!(
            ex.iter()
                .all(|e| e.code_errors.is_empty() && e.outcome_errors.is_empty())
        );
        let Code::Values(vs) = &ex[1].code else {
            panic!("example main: holds values")
        };
        assert_eq!(vs.len(), 2);
        assert_eq!(ex[1].lines, 9..12);
        let OutcomeKind::Prints(lines) = &ex[0].outcomes[0].kind else {
            panic!("a prints:")
        };
        assert_eq!(lines, &["3", "2", "", "1"]);
        assert_eq!(ex[0].outcomes[0].line, 4);
        assert!(matches!(ex[1].outcomes[0].kind, OutcomeKind::Type(Some(_))));
        assert!(matches!(&ex[1].outcomes[1].kind, OutcomeKind::Binds(n, Some(_)) if n == "start"));
        let Code::Items(items) = &ex[2].code else {
            panic!("example: holds items")
        };
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn outcome_words() {
        // #outcome_words, #outcome_category
        let text = "\
;: A value.
;: example main:
;:   (+ 1 2)  ; a plain remark
;:   (foo \"a;b\")  ; error: type_mismatch, \"a;b\" is not; warning: debug_use
;:   (list 1)  ; returns: \"x;y\"; i32's built-in impl
(define x = 1)
";
        let ex = &examples(text)[0];
        let words: Vec<String> = ex
            .outcomes
            .iter()
            .map(|o| match &o.kind {
                OutcomeKind::Error(c) => format!("error {c}"),
                OutcomeKind::Warning(c) => format!("warning {c}"),
                OutcomeKind::Returns(t) => format!("returns {t}"),
                k => k.word().to_string(),
            })
            .collect();
        assert_eq!(
            words,
            [
                "error type_mismatch",
                "warning debug_use",
                "returns \"x;y\""
            ]
        );
        assert_eq!(ex.outcomes[0].line, 3);
    }

    #[test]
    fn outcome_placement() {
        // #outcome_placement
        let errors = |text: &str| -> Vec<String> {
            examples(text)
                .iter()
                .flat_map(|e| e.outcome_errors.iter().map(|d| d.message.clone()))
                .collect()
        };
        let halve = "\
;: Halves.
;: example main:
;:   (halve 4)  ; returns: 2
;:   (halve 5)  ; returns: 2
(define halve = 1)
";
        assert_eq!(errors(halve), ["returns: may only be on the last item"]);
        let banner = "\
;: Hides.
;: example main compile:
;:   (hide_banner)  ; prints: goodbye
(define hide_banner = 1)
";
        assert_eq!(
            errors(banner),
            ["prints: cannot be checked in an example main compile:, which never runs"]
        );
        let stated = "\
;: Incs.
;: example main:
;:   (inc \"one\")  ; error: type_mismatch
;:   (inc 1)  ; returns: 2
(define inc = 1)
";
        assert_eq!(
            errors(stated),
            ["returns: cannot be checked in an example with an error:, which never runs"]
        );
        let items = "\
;: Again.
;: example:
;:   (define main = {fn |-> Unit| ()})  ; prints: 1
;:   (define other = 1)  ; panics: explicit
(define again = 1)
";
        assert_eq!(
            errors(items),
            [
                "in an example:, prints: goes only on the define of main, which comes last",
                "in an example:, panics: goes only on the define of main, which comes last"
            ]
        );
    }

    #[test]
    fn outcomes_on_a_line_of_their_own() {
        // #outcome_words: an error, at the comment's own line, in every kind
        // of example
        let errors = |ex: &Example, text: &str| -> Vec<(usize, String)> {
            ex.outcome_errors
                .iter()
                .map(|d| {
                    assert_eq!(d.category, category::DOC);
                    let line = line_index(&line_starts(text), d.span.start as usize);
                    (line + 1, d.message.clone())
                })
                .collect()
        };
        let message = |word: &str| {
            format!(
                "{word} states nothing on a line of its own; put it at the end of the item's line"
            )
        };
        let main = "(define main = {fn |-> Unit| ()})";
        for (entry, code) in [
            ("example main:", "(twice 2)"),
            ("example main compile:", "(twice 2)"),
            ("example:", main),
            ("example compile:", main),
        ] {
            for outcome in [
                "returns: 5",
                "type: [",
                "prints: 5",
                "warning: debug_use",
                "error: arity, twice takes one argument",
                "panics: explicit; returns: 5",
            ] {
                let word = outcome.split(' ').next().unwrap();
                // after the item, and before it
                let after = format!(
                    ";: Twice.\n;: {entry}\n;:   {code}\n;:   ; {outcome}\n(define twice = 1)\n"
                );
                let before = format!(
                    ";: Twice.\n;: {entry}\n;:   ;{outcome}\n;:   {code}\n(define twice = 1)\n"
                );
                for (text, line) in [(&after, 4), (&before, 3)] {
                    let ex = &examples(text)[0];
                    assert_eq!(errors(ex, text), [(line, message(word))], "{text}");
                    assert!(ex.outcomes.is_empty(), "{text}");
                }
            }
        }
        // after any number of semicolons (#comment_levels); the span starts
        // at the outcome word
        for semis in [";;", ";;;", ";;;;;"] {
            for space in ["", " ", "   "] {
                let text = format!(
                    ";: Twice.\n;: example main:\n;:   (twice 2)\n;:   {semis}{space}returns: 5\n(define twice = 1)\n"
                );
                let ex = &examples(&text)[0];
                assert_eq!(errors(ex, &text), [(4, message("returns:"))], "{text}");
                let span = ex.outcome_errors[0].span;
                assert_eq!(
                    &text[span.start as usize..span.end as usize],
                    "returns: 5",
                    "{text}"
                );
            }
        }
        // inside an item, and below a prints: that it does not continue
        let text = "\
;: Adds.
;: example main:
;:   (print (add 1
;:       ; returns: 3
;:       2))  ; prints: 3
;:            ; prints: 4
;:            ;       : 5
(define add = 1)
";
        let ex = &examples(text)[0];
        assert_eq!(
            errors(ex, text),
            [(4, message("returns:")), (6, message("prints:"))]
        );
        assert_eq!(ex.outcomes.len(), 1);
        let OutcomeKind::Prints(lines) = &ex.outcomes[0].kind else {
            panic!("a prints:")
        };
        assert_eq!(lines, &["3"]);
    }

    #[test]
    fn outcomes_after_several_semicolons() {
        // #comment_levels, #outcome_words: a trailing comment states the same
        // outcomes however many semicolons start it, each at its own span
        let stated = |text: &str| -> Vec<(&'static str, String)> {
            let ex = &examples(text)[0];
            assert!(ex.outcome_errors.is_empty(), "{:?}", ex.outcome_errors);
            ex.outcomes
                .iter()
                .map(|o| {
                    let span = o.span.start as usize..o.span.end as usize;
                    (o.kind.word(), text[span].to_string())
                })
                .collect()
        };
        for semis in [";", ";;", ";;;", ";;;;;"] {
            for space in ["", " ", "   "] {
                let text = format!(
                    ";: Ones.\n;: example main:\n\
                     ;:   (uno)  {semis}{space}type: [List u32]; a : u32\n\
                     ;:   (uno)  {semis}{space}returns: \"x;y\"; prints: 5\n(define uno = 1)\n"
                );
                assert_eq!(
                    stated(&text),
                    [
                        ("type:", "type: [List u32]".to_string()),
                        ("name : T", "a : u32".to_string()),
                        ("returns:", "returns: \"x;y\"".to_string()),
                        ("prints:", "prints: 5".to_string()),
                    ],
                    "{text}"
                );
            }
        }
        // ordinary: a ; after a space starts no level, and ;;: and ;;! start
        // no outcome word
        for comment in [
            "; ; returns: 5",
            ";;: returns: 5",
            ";;! returns: 5",
            ";;",
            ";; a remark; returns: 5",
        ] {
            let text =
                format!(";: Ones.\n;: example main:\n;:   (uno)  {comment}\n(define uno = 1)\n");
            assert_eq!(stated(&text), [], "{text}");
        }
    }

    #[test]
    fn prints_after_several_semicolons() {
        // #prints_check, #comment_levels: the first ; of each comment is in
        // one column, and each : in the column of the : of prints:, however
        // many semicolons start either comment
        let printed = |text: &str| -> Vec<String> {
            let ex = &examples(text)[0];
            assert!(ex.outcome_errors.is_empty(), "{:?}", ex.outcome_errors);
            ex.outcomes
                .iter()
                .find_map(|o| match &o.kind {
                    OutcomeKind::Prints(lines) => Some(lines.clone()),
                    _ => None,
                })
                .expect("a prints:")
        };
        let text = "\
;: Counts.
;: example main:
;:   (count 3)  ;; prints: 3
;:              ;;       : 2
;:              ;        :
;:              ;;;      : returns: 1
;:              ;;       : ; 0
(define count = 1)
";
        assert_eq!(printed(text), ["3", "2", "", "returns: 1", "; 0"]);
        let text = "\
;: Counts.
;: example main:
;:   (count \"é\")  ; type: Unit; prints: 3
;:                ;;                  : 2
(define count = 1)
";
        assert_eq!(printed(text), ["3", "2"]);
        // out of line: the second ; under the first, and the : one to the
        // left, where it would be after one semicolon
        for next in [";:             ;;       : 2", ";:              ;;      : 2"] {
            let text = format!(
                ";: Counts.\n;: example main:\n;:   (count 3)  ;; prints: 3\n{next}\n(define count = 1)\n"
            );
            assert_eq!(printed(&text), ["3"], "{text}");
        }
    }

    #[test]
    fn comments_on_a_line_of_their_own() {
        // #outcome_words: ordinary ones are allowed, one that looks like
        // name : T included; #prints_check: so are the lines that continue a
        // prints:, whatever the output, and one that is out of line is an
        // ordinary comment
        let text = "\
;: Counts.
;: example main:
;:   ; an ordinary comment
;:   ; note : see below
;:   ; what it returns: 5
;:   ; a remark; returns: 5
;:   ; returns 5
;:   ;; a remark; returns: 5
;:   ; ; returns: 5
;:   ;;: returns: 5
;:   ;;! returns: 5
;:   (count 3)  ; prints: returns: 1
;:              ;       : error: 2
;:              ;       : prints: 3
;:             ;       : panics: 4
(define count = 1)
";
        let ex = &examples(text)[0];
        assert!(ex.outcome_errors.is_empty(), "{:?}", ex.outcome_errors);
        assert_eq!(ex.outcomes.len(), 1);
        let OutcomeKind::Prints(lines) = &ex.outcomes[0].kind else {
            panic!("a prints:")
        };
        assert_eq!(lines, &["returns: 1", "error: 2", "prints: 3"]);
    }

    #[test]
    fn code_keeps_its_place_in_the_file() {
        let text = ";: Bad.\n;: example main:\n;:   (inc \"one\") ?\n(define inc = 1)\n";
        let ex = &examples(text)[0];
        let span = ex.code_errors[0].span;
        // the error is on line 3 of the file, inside the doc
        assert_eq!(line_index(&line_starts(text), span.start as usize), 2);
        let Code::Values(vs) = &ex.code else {
            panic!("example main: holds values")
        };
        assert_eq!(&text[vs[0].span.range()], "(inc \"one\")");
    }
}
