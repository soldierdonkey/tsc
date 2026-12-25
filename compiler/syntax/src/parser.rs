//! The parser: a tree node for every form of `#syntactic_categories`.
//!
//! Brackets are matched first, over the whole file. A form that does not
//! parse reports one error and is skipped to its closer, so the rest of the
//! file is still parsed. Bars pair up within one level of brackets
//! (`#bar_pairing`), which recursive descent gives for free.

use crate::ast::*;
use crate::diag::{Diagnostic, category};
use crate::source::{FileId, Span, line_index, line_starts};
use crate::token::{Delim, Keyword, Punct, Token, TokenKind};

/// The error is already reported.
type PResult<T> = Result<T, ()>;

/// Parses the tokens of one file into its top-level items. Docs are
/// attached afterwards (`crate::docs`).
pub fn parse_items(
    file: FileId,
    text: &str,
    tokens: &[Token],
    diags: &mut Vec<Diagnostic>,
) -> Vec<Item> {
    let mut parser = Parser::new(file, text, tokens, diags);
    if !parser.match_brackets() {
        return Vec::new();
    }
    parser.items()
}

/// Parses the tokens of an `example main:` into the items of its do: values,
/// lets included (`#example_kinds`).
pub fn parse_values(
    file: FileId,
    text: &str,
    tokens: &[Token],
    diags: &mut Vec<Diagnostic>,
) -> Vec<Expr> {
    let mut parser = Parser::new(file, text, tokens, diags);
    if !parser.match_brackets() {
        return Vec::new();
    }
    let mut values = Vec::new();
    while parser.pos < parser.toks.len() {
        let start = parser.pos;
        if let Ok(v) = parser.value() {
            values.push(v);
        }
        if parser.pos == start {
            parser.pos += 1;
        }
    }
    values
}

/// Parses tokens that hold one type, such as the type a `type:` outcome
/// states (`#type_outcomes`). None when they do not.
pub fn parse_type(
    file: FileId,
    text: &str,
    tokens: &[Token],
    diags: &mut Vec<Diagnostic>,
) -> Option<Type> {
    let mut parser = Parser::new(file, text, tokens, diags);
    if !parser.match_brackets() {
        return None;
    }
    let t = parser.ty().ok()?;
    if parser.pos < parser.toks.len() {
        let span = parser.here();
        parser.error(span, "a type ends here");
        return None;
    }
    Some(t)
}

struct Parser<'t, 'd> {
    file: FileId,
    text: &'t str,
    line_starts: Vec<usize>,
    toks: &'t [Token],
    /// For each bracket, the index of the bracket it pairs with.
    matching: Vec<usize>,
    pos: usize,
    diags: &'d mut Vec<Diagnostic>,
}

impl<'t, 'd> Parser<'t, 'd> {
    fn new(
        file: FileId,
        text: &'t str,
        tokens: &'t [Token],
        diags: &'d mut Vec<Diagnostic>,
    ) -> Parser<'t, 'd> {
        Parser {
            file,
            text,
            line_starts: line_starts(text),
            toks: tokens,
            matching: vec![usize::MAX; tokens.len()],
            pos: 0,
            diags,
        }
    }
}

impl<'t> Parser<'t, '_> {
    // ---- helpers ----

    fn peek(&self) -> Option<&'t TokenKind> {
        self.toks.get(self.pos).map(|t| &t.kind)
    }

    fn peek_at(&self, n: usize) -> Option<&'t TokenKind> {
        self.toks.get(self.pos + n).map(|t| &t.kind)
    }

    fn at(&self, kind: &TokenKind) -> bool {
        self.peek() == Some(kind)
    }

    /// At `[forall`.
    fn at_forall(&self) -> bool {
        self.at(&TokenKind::Open(Delim::Bracket))
            && self.peek_at(1) == Some(&TokenKind::Keyword(Keyword::Forall))
    }

    fn bump(&mut self) -> &'t Token {
        let tok = &self.toks[self.pos];
        self.pos += 1;
        tok
    }

    /// The span of the current token, or the end of the file.
    fn here(&self) -> Span {
        match self.toks.get(self.pos) {
            Some(t) => t.span,
            None => Span::new(self.file, self.text.len(), self.text.len()),
        }
    }

    fn prev_span(&self) -> Span {
        self.toks[self.pos - 1].span
    }

    fn span_of(&self, first: usize, last: usize) -> Span {
        self.toks[first].span.to(self.toks[last].span)
    }

    /// How a message names the current token.
    fn found(&self) -> String {
        match self.peek() {
            Some(kind) => kind.describe(),
            None => "the end of the file".into(),
        }
    }

    fn line(&self, span: Span) -> usize {
        line_index(&self.line_starts, span.start as usize) + 1
    }

    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.diags
            .push(Diagnostic::error(category::SYNTAX, span, message));
    }

    fn fail<T>(&mut self, message: impl Into<String>) -> PResult<T> {
        let span = self.here();
        self.error(span, message);
        Err(())
    }

    /// Runs `f` inside the bracket group at the current token, with the
    /// index of its closer, and leaves the position after the closer,
    /// whether `f` succeeds or not.
    fn group<T>(&mut self, f: impl FnOnce(&mut Self, usize) -> PResult<T>) -> PResult<T> {
        let open = self.pos;
        let close = self.matching[open];
        self.pos += 1;
        let result = f(self, close);
        self.pos = close + 1;
        result
    }

    /// Skips the bracket group at the current token.
    fn skip_group(&mut self) {
        self.pos = self.matching[self.pos] + 1;
    }

    /// The form ends here, at `close`.
    fn expect_end(&mut self, close: usize, message: &str) -> PResult<()> {
        if self.pos == close {
            Ok(())
        } else {
            let found = self.found();
            self.fail(format!("{message}, found {found}"))
        }
    }

    fn expect_eq(&mut self) -> PResult<()> {
        match self.peek() {
            Some(TokenKind::Punct(Punct::Eq)) => {
                self.bump();
                Ok(())
            }
            // #required_whitespace
            Some(TokenKind::Punct(Punct::FatArrow)) => self.fail("=> is one token; write = >"),
            _ => {
                let found = self.found();
                self.fail(format!("expected =, found {found}"))
            }
        }
    }

    fn ident(&mut self, what: &str) -> PResult<Ident> {
        match self.peek() {
            Some(TokenKind::Ident(name)) => {
                let span = self.bump().span;
                Ok(Ident {
                    name: name.clone(),
                    span,
                })
            }
            // #keywords_reserved, #reserved_names
            Some(TokenKind::Keyword(k)) => {
                let k = k.as_str();
                self.fail(format!(
                    "{k} is reserved: {what} may not take a keyword's name"
                ))
            }
            _ => {
                let found = self.found();
                self.fail(format!("expected {what}, found {found}"))
            }
        }
    }

    // ---- brackets ----

    /// Pairs every bracket. A file whose brackets do not pair is not parsed
    /// further: every form after the first mismatch would be misread.
    fn match_brackets(&mut self) -> bool {
        let mut stack: Vec<usize> = Vec::new();
        for (i, tok) in self.toks.iter().enumerate() {
            match tok.kind {
                TokenKind::Open(_) => stack.push(i),
                TokenKind::Close(d) => match stack.pop() {
                    Some(open) => {
                        let TokenKind::Open(od) = self.toks[open].kind else {
                            unreachable!()
                        };
                        if od != d {
                            let line = self.line(self.toks[open].span);
                            let message = format!(
                                "expected {} to close the {} on line {line}, found {}",
                                od.close(),
                                od.open(),
                                d.close()
                            );
                            self.error(tok.span, message);
                            return false;
                        }
                        self.matching[open] = i;
                        self.matching[i] = open;
                    }
                    None => {
                        self.error(tok.span, format!("{} closes nothing", d.close()));
                        return false;
                    }
                },
                _ => {}
            }
        }
        if let Some(&open) = stack.last() {
            let TokenKind::Open(d) = self.toks[open].kind else {
                unreachable!()
            };
            self.error(
                self.toks[open].span,
                format!("this {} is never closed", d.open()),
            );
            return false;
        }
        true
    }

    // ---- top-level items ----

    fn items(&mut self) -> Vec<Item> {
        let mut items = Vec::new();
        while self.pos < self.toks.len() {
            let start = self.pos;
            if let Some(item) = self.top() {
                items.push(item);
            }
            if self.pos == start {
                self.pos += 1;
            }
        }
        items
    }

    fn top(&mut self) -> Option<Item> {
        if let (
            Some(TokenKind::Open(d @ (Delim::Paren | Delim::Brace))),
            Some(TokenKind::Keyword(k)),
        ) = (self.peek(), self.peek_at(1))
        {
            if k.is_top_level_only() {
                return self.item(*d, *k);
            }
            if *k == Keyword::Let {
                // #top_level_only
                let span = self.toks[self.pos + 1].span;
                self.error(span, "let may not appear at the top level; use define");
                self.skip_group();
                return None;
            }
        }
        let expr = self.value().ok()?;
        Some(Item {
            span: expr.span,
            kind: ItemKind::Expr(expr),
            docs: Docs::default(),
        })
    }

    fn item(&mut self, d: Delim, k: Keyword) -> Option<Item> {
        let open = self.pos;
        let close = self.matching[open];
        if d == Delim::Brace {
            // #declarations_return_unit: a declaration is never a function
            self.error(
                self.toks[open].span,
                format!("a {} form is written in ( )", k.as_str()),
            );
        }
        self.pos += 2;
        let kind = match k {
            Keyword::Define => self.define(close),
            Keyword::Struct => self.struct_item(close),
            Keyword::Enum => self.enum_item(close),
            Keyword::Type => self.alias(close),
            Keyword::Trait => self.trait_item(close),
            Keyword::Impl => self.impl_item(close),
            Keyword::Mod => self.mod_item(close),
            Keyword::Export => self.export(close),
            _ => unreachable!(),
        };
        self.pos = close + 1;
        Some(Item {
            kind: kind.ok()?,
            span: self.span_of(open, close),
            docs: Docs::default(),
        })
    }

    /// `(define name : T = value)` (`#define`).
    fn define(&mut self, close: usize) -> PResult<ItemKind> {
        let name = self.ident("a define's name")?;
        let ty = if self.at(&TokenKind::Punct(Punct::Colon)) {
            self.bump();
            Some(self.ty()?)
        } else {
            None
        };
        self.expect_eq()?;
        let value = self.value_in(close, "define needs a value after =")?;
        self.expect_end(close, "define binds one value")?;
        Ok(ItemKind::Define { name, ty, value })
    }

    /// `(struct Header |fields|)` (`#struct_definition`).
    fn struct_item(&mut self, close: usize) -> PResult<ItemKind> {
        let header = self.type_header()?;
        let fields = if self.at(&TokenKind::Bar) {
            Some(self.fields(close)?)
        } else {
            None
        };
        self.expect_end(close, "struct takes a name and one field list")?;
        Ok(ItemKind::Struct { header, fields })
    }

    /// A field list: a bar list with no output (`#signature_output`).
    fn fields(&mut self, limit: usize) -> PResult<BarList> {
        let list = self.bar_list(limit)?;
        if let Some(output) = &list.output {
            self.error(output.span, "a field list has no ->");
        }
        Ok(list)
    }

    /// `(enum Header Variant...)` (`#enum_definition`).
    fn enum_item(&mut self, close: usize) -> PResult<ItemKind> {
        let header = self.type_header()?;
        let mut variants = Vec::new();
        while self.pos < close {
            let name = self.ident("a variant's name")?;
            let fields = if self.at(&TokenKind::Bar) {
                Some(self.fields(close)?)
            } else {
                None
            };
            let span = name.span.to(self.prev_span());
            variants.push(Variant {
                name,
                fields,
                span,
                docs: Docs::default(),
            });
        }
        Ok(ItemKind::Enum { header, variants })
    }

    /// `(type Header = Type)` (`#type_aliases`).
    fn alias(&mut self, close: usize) -> PResult<ItemKind> {
        let header = self.type_header()?;
        self.expect_eq()?;
        let ty = self.ty()?;
        self.expect_end(close, "type names one type")?;
        Ok(ItemKind::Alias { header, ty })
    }

    /// `(trait [Name T...] given A... with [Bound]... entry...)`
    /// (`#trait_declarations`).
    fn trait_item(&mut self, close: usize) -> PResult<ItemKind> {
        let header = self.type_header()?;
        if !header.bracketed {
            // #trait_header
            self.error(header.span, "a trait's header is written [Name T...]");
        }
        let mut given = Vec::new();
        if self.at(&TokenKind::Keyword(Keyword::Given)) {
            self.bump();
            // The inputs end where the first entry, name : or name =, starts.
            while matches!(self.peek(), Some(TokenKind::Ident(_)))
                && !matches!(
                    self.peek_at(1),
                    Some(TokenKind::Punct(Punct::Colon) | TokenKind::Punct(Punct::Eq))
                )
            {
                given.push(self.ident("an input")?);
            }
            if given.is_empty() {
                return self.fail("given names one or more of the trait's parameters");
            }
        }
        let mut supertraits = Vec::new();
        if self.at(&TokenKind::Keyword(Keyword::With)) {
            self.bump();
            while self.at(&TokenKind::Open(Delim::Bracket)) {
                supertraits.push(self.bound()?);
            }
            if supertraits.is_empty() {
                return self.fail("with is followed by one or more bounds [Trait T...]");
            }
        }
        if self.at(&TokenKind::Keyword(Keyword::Given)) {
            // #given_list, #given_before_with
            return self.fail(match given.is_empty() {
                true => "given comes before with",
                false => "a trait has at most one given",
            });
        }
        let mut entries = Vec::new();
        while self.pos < close {
            let name = self.ident("a method's name")?;
            let kind = match self.peek() {
                Some(TokenKind::Punct(Punct::Colon)) => {
                    self.bump();
                    TraitEntryKind::Required(self.ty()?)
                }
                Some(TokenKind::Punct(Punct::Eq)) => {
                    self.bump();
                    TraitEntryKind::Auto(self.value_in(close, "a method needs a value after =")?)
                }
                _ => {
                    let found = self.found();
                    return self.fail(format!(
                        "expected : or = after the method's name, found {found}"
                    ));
                }
            };
            let span = name.span.to(self.prev_span());
            entries.push(TraitEntry {
                name,
                kind,
                span,
                docs: Docs::default(),
            });
        }
        Ok(ItemKind::Trait {
            header,
            given,
            supertraits,
            entries,
        })
    }

    /// `(impl [forall ...]? [Trait T...] name = value...)` (`#impls`).
    fn impl_item(&mut self, close: usize) -> PResult<ItemKind> {
        let forall = if self.at_forall() {
            Some(self.forall()?)
        } else {
            None
        };
        if !self.at(&TokenKind::Open(Delim::Bracket)) {
            let found = self.found();
            return self.fail(format!(
                "expected an impl's header [Trait Type...], found {found}"
            ));
        }
        let header = self.bound()?;
        let mut entries = Vec::new();
        while self.pos < close {
            let name = self.ident("a method's name")?;
            self.expect_eq()?;
            let value = if self.at(&TokenKind::Keyword(Keyword::Intrinsic)) {
                // #intrinsic; whether this module may say it is name
                // resolution's check
                let span = self.bump().span;
                Expr {
                    kind: ExprKind::Intrinsic,
                    bracket: None,
                    span,
                }
            } else {
                self.value_in(close, "a method needs a value after =")?
            };
            let span = name.span.to(self.prev_span());
            entries.push(ImplEntry {
                name,
                value,
                span,
                docs: Docs::default(),
            });
        }
        Ok(ItemKind::Impl {
            forall,
            header,
            entries,
        })
    }

    /// `(mod a::b::c)` or `(mod b::c = a::b::c)` (`#mod`).
    fn mod_item(&mut self, close: usize) -> PResult<ItemKind> {
        let first = self.module_path()?;
        let (prefix, path) = if self.at(&TokenKind::Punct(Punct::Eq)) {
            self.bump();
            (Some(first), self.module_path()?)
        } else {
            (None, first)
        };
        self.expect_end(close, "mod imports one module")?;
        Ok(ItemKind::Mod { prefix, path })
    }

    fn module_path(&mut self) -> PResult<Vec<Ident>> {
        let mut path = vec![self.ident("a module path")?];
        while self.at(&TokenKind::Punct(Punct::ColonColon)) {
            self.bump();
            path.push(self.ident("a path segment after ::")?);
        }
        Ok(path)
    }

    /// `(export name...)` (`#export`).
    fn export(&mut self, close: usize) -> PResult<ItemKind> {
        let mut names = Vec::new();
        while self.pos < close {
            names.push(self.ident("a name to export")?);
        }
        if names.is_empty() {
            return self.fail("export names one or more items");
        }
        Ok(ItemKind::Export(names))
    }

    // ---- headers, forall lists and bounds (#generics, #traits) ----

    /// `Name` or `[Name T (N : usize)...]`.
    fn type_header(&mut self) -> PResult<TypeHeader> {
        match self.peek() {
            Some(TokenKind::Open(Delim::Bracket)) => {
                let start = self.pos;
                let (name, params) = self.group(|p, close| {
                    let name = p.ident("a type's name")?;
                    let mut params = Vec::new();
                    while p.pos < close {
                        params.push(p.type_param()?);
                    }
                    if params.is_empty() {
                        // #type_header, #trait_header. The item is kept, so
                        // that its name is bound
                        let message = "a header in [ ] declares one or more parameters";
                        p.error(p.toks[close].span, message);
                    }
                    Ok((name, params))
                })?;
                Ok(TypeHeader {
                    name,
                    params,
                    bracketed: true,
                    span: self.span_of(start, self.pos - 1),
                })
            }
            _ => {
                let name = self.ident("a type's name")?;
                let span = name.span;
                Ok(TypeHeader {
                    name,
                    params: Vec::new(),
                    bracketed: false,
                    span,
                })
            }
        }
    }

    /// `T` or `(N : usize)` (`#value_parameter_syntax`).
    fn type_param(&mut self) -> PResult<TypeParam> {
        match self.peek() {
            Some(TokenKind::Ident(_)) => Ok(TypeParam::Type(self.ident("a type parameter")?)),
            Some(TokenKind::Open(Delim::Paren)) => {
                let start = self.pos;
                let (name, kind) = self.group(|p, close| {
                    let name = p.ident("a value parameter's name")?;
                    if !p.at(&TokenKind::Punct(Punct::Colon)) {
                        let found = p.found();
                        return p.fail(format!(
                            "a value parameter is written (Name : Kind); expected :, found {found}"
                        ));
                    }
                    p.bump();
                    let kind = p.ty()?;
                    p.expect_end(close, "a value parameter is written (Name : Kind)")?;
                    Ok((name, kind))
                })?;
                Ok(TypeParam::Value {
                    name,
                    kind,
                    span: self.span_of(start, self.pos - 1),
                })
            }
            // #only_functions_take_bounds
            Some(TokenKind::Keyword(Keyword::With)) => {
                self.fail("a type header takes no bounds; bounds go on a fn or an impl")
            }
            _ => {
                let found = self.found();
                self.fail(format!("expected a type parameter, found {found}"))
            }
        }
    }

    /// `[forall T (N : usize) with [Bound]...]` (`#forall_list`).
    fn forall(&mut self) -> PResult<Forall> {
        let start = self.pos;
        let (params, bounds) = self.group(|p, close| {
            p.bump(); // forall
            let mut params = Vec::new();
            while p.pos < close && !p.at(&TokenKind::Keyword(Keyword::With)) {
                params.push(p.type_param()?);
            }
            let mut bounds = Vec::new();
            if p.at(&TokenKind::Keyword(Keyword::With)) {
                p.bump();
                while p.pos < close {
                    if !p.at(&TokenKind::Open(Delim::Bracket)) {
                        let found = p.found();
                        return p.fail(format!("expected a bound [Trait Type...], found {found}"));
                    }
                    bounds.push(p.bound()?);
                }
                if bounds.is_empty() {
                    return p.fail("with is followed by one or more bounds [Trait Type...]");
                }
            }
            if params.is_empty() {
                p.error(p.toks[close].span, "forall declares one or more parameters");
                return Err(());
            }
            Ok((params, bounds))
        })?;
        Ok(Forall {
            params,
            bounds,
            span: self.span_of(start, self.pos - 1),
        })
    }

    /// `[Trait Type...]` (`#bounds`, `#impl_header`).
    fn bound(&mut self) -> PResult<Bound> {
        let start = self.pos;
        let (trait_name, args) = self.group(|p, close| {
            if !matches!(p.peek(), Some(TokenKind::Ident(_))) {
                let found = p.found();
                return p.fail(format!("a bound starts with a trait's name, found {found}"));
            }
            let trait_name = p.type_name()?;
            let mut args = Vec::new();
            while p.pos < close {
                args.push(p.type_atom()?);
            }
            Ok((trait_name, args))
        })?;
        Ok(Bound {
            trait_name,
            args,
            span: self.span_of(start, self.pos - 1),
        })
    }

    // ---- types (#types) ----

    /// A type where one is expected: a type's name, or a bracketed type
    /// (`#type_identifiers`).
    fn ty(&mut self) -> PResult<Type> {
        match self.peek() {
            Some(TokenKind::Ident(_)) => {
                let name = self.type_name()?;
                Ok(Type {
                    span: name.span,
                    kind: TypeKind::Name(name),
                    brackets: None,
                })
            }
            Some(TokenKind::Open(Delim::Bracket)) => self.bracket_type(),
            Some(TokenKind::Open(_)) => self.wrong_type_bracket(false),
            _ => {
                let found = self.found();
                self.fail(format!("expected a type, found {found}"))
            }
        }
    }

    /// Reports a type in `( )` or `{ }` (`#brackets_wrap_types`). `argument`: a
    /// value argument may stand here too.
    fn wrong_type_bracket(&mut self, argument: bool) -> PResult<Type> {
        let pair = match self.peek() {
            Some(TokenKind::Open(Delim::Brace)) => "{ }",
            _ => "( )",
        };
        let message = match self.whole_inside(self.pos, argument) {
            Some(what) => format!("{pair} cannot wrap {what}; write it without them"),
            None => "a type must be in [ ]".into(),
        };
        self.error(self.here(), message);
        self.skip_group();
        Err(())
    }

    /// What the group that opens at `open` holds, maybe inside more pairs, if it
    /// is a type, or where `argument` is true a value argument, that needs no `[ ]`
    /// around it.
    fn whole_inside(&self, open: usize, argument: bool) -> Option<&'static str> {
        let mut group = open;
        loop {
            let (first, close) = (group + 1, self.matching[group]);
            let holds_one = |last: usize| last + 1 == close;
            match self.toks[first].kind {
                TokenKind::Ident(_) => {
                    let rest = &self.toks[first + 1..close];
                    let is_path = rest.chunks(2).all(|two| {
                        matches!(two, [colons, name] if colons.kind
                            == TokenKind::Punct(Punct::ColonColon)
                            && matches!(name.kind, TokenKind::Ident(_)))
                    });
                    // (+ N 1), in a pair that is not its own
                    let is_op = argument
                        && group != open
                        && self.toks[group].kind == TokenKind::Open(Delim::Paren);
                    return match is_path {
                        true => Some("a type"),
                        false => is_op.then_some("a value argument"),
                    };
                }
                TokenKind::Number(_) | TokenKind::Bool(_) if argument && holds_one(first) => {
                    return Some("a value argument");
                }
                TokenKind::Open(delim) if holds_one(self.matching[first]) => match delim {
                    Delim::Bracket => return Some("a type"),
                    _ => group = first,
                },
                _ => return None,
            }
        }
    }

    /// A type's name, maybe with a prefix, and with no `.`.
    fn type_name(&mut self) -> PResult<Name> {
        let name = self.name()?;
        if name.parts.len() > 1 {
            self.error(name.span, "a type's name has no .");
            return Err(());
        }
        Ok(name)
    }

    /// `[...]` where a type is expected: a function type or an applied type. A
    /// type or a value argument that is alone in them keeps its brackets
    /// (`#no_bracketed_names`).
    fn bracket_type(&mut self) -> PResult<Type> {
        let (ty, alone) = self.in_brackets()?;
        let brackets = alone.then_some(ty.span);
        Ok(Type { brackets, ..ty })
    }

    /// `[...]` after a name: a function type, an applied type, or one type or
    /// value argument (`#one_argument_per_bracket`).
    fn type_argument(&mut self) -> PResult<Type> {
        Ok(self.in_brackets()?.0)
    }

    /// What `[...]` holds: a function type, an applied type, or one type or value
    /// argument (`#function_type_syntax`), and whether it is that one part, which
    /// is whole without them.
    fn in_brackets(&mut self) -> PResult<(Type, bool)> {
        let start = self.pos;
        let close = self.matching[start];
        let span = self.span_of(start, close);
        let (kind, brackets, alone) = self.group(|p, close| {
            let forall = if p.at_forall() {
                Some(Box::new(p.forall()?))
            } else {
                None
            };
            let mut params: Vec<FnTypeParam> = Vec::new();
            let mut output = None;
            while p.pos < close {
                if p.at(&TokenKind::Punct(Punct::Arrow)) {
                    p.bump();
                    if p.pos == close {
                        return p.fail("a function type has one output type after ->");
                    }
                    output = Some(p.type_atom()?);
                    if p.pos < close {
                        // #one_output_type
                        return p.fail("a function has one output type");
                    }
                    break;
                }
                let ty = p.type_atom()?;
                let optional = if p.at(&TokenKind::Punct(Punct::Eq))
                    && p.peek_at(1) == Some(&TokenKind::Punct(Punct::Underscore))
                {
                    let eq = p.bump().span;
                    let under = p.bump().span;
                    Some(eq.to(under))
                } else {
                    None
                };
                params.push(FnTypeParam { ty, optional });
            }
            if let Some(output) = output {
                let kind = TypeKind::Fn {
                    forall,
                    params,
                    output: Box::new(output),
                };
                return Ok((kind, None, false));
            }
            if let Some(forall) = forall {
                p.error(
                    forall.span,
                    "a forall list starts a function type, which needs ->",
                );
                return Err(());
            }
            if let Some(optional) = params.iter().find_map(|q| q.optional) {
                // #optional_parameters
                p.error(optional, "= _ marks a parameter of a function type");
                return Err(());
            }
            let mut types = params.into_iter().map(|q| q.ty);
            match (types.next(), types.len()) {
                (None, _) => {
                    p.error(span, "[ ] holds a type");
                    Err(())
                }
                (Some(one), 0) => Ok((one.kind, one.brackets, true)),
                (Some(head), _) => match (head.kind, head.brackets) {
                    (TypeKind::Name(head), None) => {
                        let args = types.collect();
                        Ok((TypeKind::App { head, args }, None, false))
                    }
                    _ => {
                        p.error(head.span, "a type with arguments starts with its name");
                        Err(())
                    }
                },
            }
        })?;
        let ty = Type {
            kind,
            span,
            brackets,
        };
        Ok((ty, alone))
    }

    /// One part of a bracketed type: a type, or a value argument
    /// (`#value_argument_forms`).
    fn type_atom(&mut self) -> PResult<Type> {
        let span = self.here();
        match self.peek() {
            Some(TokenKind::Ident(_)) => {
                let name = self.type_name()?;
                Ok(Type {
                    span: name.span,
                    kind: TypeKind::Name(name),
                    brackets: None,
                })
            }
            Some(TokenKind::Open(Delim::Bracket)) => self.bracket_type(),
            Some(TokenKind::Number(n)) => {
                self.bump();
                Ok(Type {
                    span,
                    kind: TypeKind::Literal(Literal::Number(n.clone())),
                    brackets: None,
                })
            }
            Some(TokenKind::Bool(b)) => {
                self.bump();
                Ok(Type {
                    span,
                    kind: TypeKind::Literal(Literal::Bool(*b)),
                    brackets: None,
                })
            }
            // (+ N 1) (#value_operators)
            Some(TokenKind::Open(Delim::Paren)) => {
                let start = self.pos;
                let (op, operands) = self.group(|p, close| {
                    let op = p.ident("an operator")?;
                    let mut operands = Vec::new();
                    while p.pos < close {
                        operands.push(p.type_atom()?);
                    }
                    Ok((op, operands))
                })?;
                Ok(Type {
                    span: self.span_of(start, self.pos - 1),
                    kind: TypeKind::Op { op, operands },
                    brackets: None,
                })
            }
            Some(TokenKind::Open(Delim::Brace)) => self.wrong_type_bracket(true),
            _ => {
                let found = self.found();
                self.fail(format!("expected a type, found {found}"))
            }
        }
    }

    // ---- bar lists (#types_parameters_fields) ----

    /// `|name : Type = default ... @ ... -> Type|`. `limit` is the closer of
    /// the form the list is in: the list ends before it.
    fn bar_list(&mut self, limit: usize) -> PResult<BarList> {
        let start = self.bump().span;
        let mut params = Vec::new();
        let mut at: Option<At> = None;
        let mut output = None;
        loop {
            if self.pos >= limit {
                self.error(start, "this | has no closing |");
                return Err(());
            }
            match self.peek() {
                Some(TokenKind::Bar) => {
                    self.bump();
                    break;
                }
                Some(TokenKind::Punct(Punct::At)) => {
                    let span = self.bump().span;
                    if at.is_some() {
                        // #parameter_separator
                        self.error(span, "one @ per bar list");
                    } else {
                        at = Some(At {
                            index: params.len(),
                            span,
                        });
                    }
                }
                Some(TokenKind::Punct(Punct::Arrow)) => {
                    self.bump();
                    output = Some(self.ty()?);
                    if !self.at(&TokenKind::Bar) {
                        let found = self.found();
                        // #one_output_type
                        return self.fail(format!(
                            "expected | after the one output type, found {found}"
                        ));
                    }
                }
                Some(TokenKind::Ident(_) | TokenKind::Punct(Punct::Underscore)) => {
                    params.push(self.param(limit)?)
                }
                Some(TokenKind::Keyword(k)) => {
                    let k = k.as_str();
                    // #reserved_names, for fields too: whether a field may
                    // take a keyword's name is open (#open_keyword_fields).
                    return self.fail(format!(
                        "{k} is reserved: a parameter may not take a keyword's name"
                    ));
                }
                _ => {
                    let found = self.found();
                    return self.fail(format!("expected a parameter, ->, @ or |, found {found}"));
                }
            }
        }
        Ok(BarList {
            params,
            at,
            output,
            span: start.to(self.prev_span()),
        })
    }

    fn param(&mut self, limit: usize) -> PResult<Param> {
        let first = self.bump();
        let name = match &first.kind {
            TokenKind::Ident(name) => Binder::Name(Ident {
                name: name.clone(),
                span: first.span,
            }),
            _ => Binder::Wildcard(first.span),
        };
        if !self.at(&TokenKind::Punct(Punct::Colon)) {
            let found = self.found();
            // #struct_fields: every field needs a name
            return self.fail(format!(
                "expected : after a parameter's name, found {found}; each parameter or field is written name : Type"
            ));
        }
        self.bump();
        let ty = self.ty()?;
        let default = if self.at(&TokenKind::Punct(Punct::Eq)) {
            self.bump();
            Some(self.value_in(limit, "a default needs a value after =")?)
        } else {
            None
        };
        Ok(Param {
            name,
            ty,
            default,
            span: first.span.to(self.prev_span()),
            docs: Docs::default(),
        })
    }

    // ---- values (#values_and_expressions) ----

    /// A value: a literal, a name with its type arguments, or a form.
    fn value(&mut self) -> PResult<Expr> {
        let span = self.here();
        let literal = |lit| Expr {
            kind: ExprKind::Literal(lit),
            bracket: None,
            span,
        };
        let expr = match self.peek() {
            Some(TokenKind::Number(n)) => literal(Literal::Number(n.clone())),
            Some(TokenKind::Bool(b)) => literal(Literal::Bool(*b)),
            Some(TokenKind::Char(c)) => literal(Literal::Char(*c)),
            Some(TokenKind::Str(s)) => literal(Literal::Str(s.clone())),
            Some(TokenKind::Fancy(parts)) => Expr {
                kind: ExprKind::Fancy(parts.clone()),
                bracket: None,
                span,
            },
            Some(TokenKind::Ident(_)) => return self.name_expr(),
            Some(TokenKind::Open(Delim::Paren | Delim::Brace)) => {
                let expr = self.form();
                self.no_dot_after();
                return Ok(expr);
            }
            Some(TokenKind::Open(Delim::Bracket)) => {
                let after_form = self.pos > 0
                    && matches!(
                        self.toks[self.pos - 1].kind,
                        TokenKind::Close(Delim::Paren | Delim::Brace)
                    );
                self.skip_group();
                if after_form {
                    // #dot_left_side
                    self.error(
                        span,
                        "type arguments follow only a name; bind the value to a name first",
                    );
                } else {
                    // #brackets_wrap_types
                    self.error(span, "[ ] cannot wrap an expression");
                }
                return Ok(Expr {
                    kind: ExprKind::Error,
                    bracket: None,
                    span,
                });
            }
            Some(TokenKind::Keyword(k)) => {
                // #keywords_reserved
                let k = k.as_str();
                self.bump();
                self.error(span, format!("{k} is a keyword, not a value"));
                return Ok(Expr {
                    kind: ExprKind::Error,
                    bracket: None,
                    span,
                });
            }
            Some(TokenKind::Punct(Punct::Underscore)) => {
                self.bump();
                self.error(span, "_ binds nothing, and is not a value");
                return Ok(Expr {
                    kind: ExprKind::Error,
                    bracket: None,
                    span,
                });
            }
            _ => {
                let found = self.found();
                return self.fail(format!("expected a value, found {found}"));
            }
        };
        self.bump();
        self.no_dot_after();
        Ok(expr)
    }

    /// A value, where the form must not end yet.
    fn value_in(&mut self, close: usize, message: &str) -> PResult<Expr> {
        if self.pos == close {
            self.error(self.toks[close].span, message);
            return Err(());
        }
        self.value()
    }

    /// A `.` after a form or a literal joins nothing (`#dot_left_side`).
    fn no_dot_after(&mut self) {
        if self.at(&TokenKind::Punct(Punct::Dot)) && !self.toks[self.pos].space_before {
            let span = self.here();
            self.error(
                span,
                ". must follow an identifier; call an accessor, or bind the value to a name first",
            );
            self.bump();
            if matches!(self.peek(), Some(TokenKind::Ident(_) | TokenKind::Index(_))) {
                self.bump();
            }
        }
    }

    /// A name, then the type arguments after it (`#type_arguments`). A
    /// `[ ]` directly after a name belongs to that name
    /// (`#type_arguments_in_calls`).
    fn name_expr(&mut self) -> PResult<Expr> {
        let name = self.name()?;
        let mut span = name.span;
        let mut type_args = Vec::new();
        while self.at(&TokenKind::Open(Delim::Bracket)) {
            let ty = self.type_argument()?;
            span = span.to(ty.span);
            type_args.push(ty);
        }
        Ok(Expr {
            kind: ExprKind::Name { name, type_args },
            bracket: None,
            span,
        })
    }

    /// `a::b::c.d.0` (`#qualified_names`, `#path_binds_tighter`).
    fn name(&mut self) -> PResult<Name> {
        let mut last = self.ident("a name")?;
        let start = last.span;
        let mut prefix = Vec::new();
        while self.at(&TokenKind::Punct(Punct::ColonColon)) {
            self.bump();
            let next = self.ident("a name after ::")?;
            prefix.push(std::mem::replace(&mut last, next));
        }
        let mut parts = vec![NamePart::Ident(last)];
        while self.at(&TokenKind::Punct(Punct::Dot)) {
            self.bump();
            match self.peek() {
                Some(TokenKind::Ident(_)) => parts.push(NamePart::Ident(self.ident("a name")?)),
                Some(TokenKind::Index(n)) => {
                    let span = self.bump().span;
                    parts.push(NamePart::Index(*n, span));
                }
                _ => {
                    let found = self.found();
                    return self.fail(format!(
                        "expected a name or an index after ., found {found}"
                    ));
                }
            }
        }
        Ok(Name {
            prefix,
            parts,
            span: start.to(self.prev_span()),
        })
    }

    // ---- forms (#expressions) ----

    /// A form in `( )` or `{ }`. A form that does not parse becomes an
    /// error node, so its parent goes on.
    fn form(&mut self) -> Expr {
        let open = self.pos;
        let close = self.matching[open];
        let bracket = match self.toks[open].kind {
            TokenKind::Open(Delim::Brace) => Bracket::Brace,
            _ => Bracket::Paren,
        };
        self.pos += 1;
        let kind = self.form_body(bracket, close).unwrap_or(ExprKind::Error);
        self.pos = close + 1;
        Expr {
            kind,
            bracket: Some(bracket),
            span: self.span_of(open, close),
        }
    }

    fn form_body(&mut self, bracket: Bracket, close: usize) -> PResult<ExprKind> {
        if self.pos == close {
            return match bracket {
                Bracket::Paren => Ok(ExprKind::Literal(Literal::Unit)),
                Bracket::Brace => {
                    self.fail("{ } calls a function; write a function value on its own bare")
                }
            };
        }
        let Some(&TokenKind::Keyword(k)) = self.peek() else {
            let callee = self.value()?;
            let args = self.args(close)?;
            return Ok(ExprKind::Call {
                callee: Box::new(callee),
                args,
            });
        };
        let kw_span = self.bump().span;
        match k {
            Keyword::Do => {
                let mut items = Vec::new();
                while self.pos < close {
                    items.push(self.value()?);
                }
                Ok(ExprKind::Do(items))
            }
            Keyword::Fn => self.fn_body(close),
            Keyword::If => {
                let msg = "if takes a condition and two branches";
                let cond = self.value_in(close, msg)?;
                let then = self.value_in(close, msg)?;
                let els = self.value_in(close, msg)?;
                self.expect_end(close, msg)?;
                Ok(ExprKind::If {
                    cond: Box::new(cond),
                    then: Box::new(then),
                    els: Box::new(els),
                })
            }
            Keyword::When | Keyword::Unless => {
                let word = k.as_str();
                let cond =
                    self.value_in(close, &format!("{word} takes a condition and one body"))?;
                let body =
                    self.value_in(close, &format!("{word} takes a condition and one body"))?;
                // #when_body_unit
                self.expect_end(
                    close,
                    &format!("{word} takes one body; wrap several in a do"),
                )?;
                let (cond, body) = (Box::new(cond), Box::new(body));
                Ok(if k == Keyword::When {
                    ExprKind::When { cond, body }
                } else {
                    ExprKind::Unless { cond, body }
                })
            }
            Keyword::Match => {
                let subject = self.value_in(close, "match needs a value to match")?;
                let mut arms = Vec::new();
                while self.pos < close {
                    arms.push(self.arm(close)?);
                }
                Ok(ExprKind::Match {
                    subject: Box::new(subject),
                    arms,
                })
            }
            Keyword::Loop => {
                if !self.at(&TokenKind::Bar) {
                    let found = self.found();
                    return self.fail(format!(
                        "loop is followed by its signature |... -> T|, found {found}"
                    ));
                }
                let sig = self.bar_list(close)?;
                if sig.output.is_none() {
                    // #loop_output_type
                    self.error(sig.span, "the output type is required: write |... -> T|");
                }
                let body = self.value_in(close, "loop needs a body")?;
                self.expect_end(close, "loop takes one body")?;
                Ok(ExprKind::Loop {
                    sig: Box::new(sig),
                    body: Box::new(body),
                })
            }
            Keyword::Recur => Ok(ExprKind::Recur(self.args(close)?)),
            Keyword::For => self.for_body(close),
            Keyword::Let => self.let_body(close),
            _ if k.is_top_level_only() => {
                // #top_level_only
                self.error(
                    kw_span,
                    format!("{} only appears at the top level", k.as_str()),
                );
                Err(())
            }
            _ => {
                self.error(kw_span, format!("{} cannot start a form", k.as_str()));
                Err(())
            }
        }
    }

    /// The arguments of a call or a recur, in order (`#calls`).
    fn args(&mut self, close: usize) -> PResult<Vec<Arg>> {
        let mut args = Vec::new();
        while self.pos < close {
            match self.peek() {
                Some(TokenKind::Punct(Punct::DotDot)) => {
                    let span = self.bump().span;
                    if !matches!(self.peek(), Some(TokenKind::Ident(_))) {
                        let found = self.found();
                        return self.fail(format!(
                            ".. in a call is followed by the value to copy, found {found}"
                        ));
                    }
                    args.push(Arg::Copy(self.name()?, span));
                }
                Some(TokenKind::Ident(_))
                    if self.peek_at(1) == Some(&TokenKind::Punct(Punct::Eq)) =>
                {
                    let name = self.ident("a parameter's name")?;
                    self.bump();
                    let value = self.value_in(close, "a binding needs a value after =")?;
                    args.push(Arg::Named(name, value));
                }
                _ => args.push(Arg::Positional(self.value()?)),
            }
        }
        Ok(args)
    }

    /// `{fn name? [forall ...]? |signature| body}` (`#anonymous_functions`).
    fn fn_body(&mut self, close: usize) -> PResult<ExprKind> {
        let name = match self.peek() {
            Some(TokenKind::Ident(_)) => Some(self.ident("a fn's name")?),
            Some(TokenKind::Keyword(_)) => {
                self.ident("a fn's name")?;
                None
            }
            _ => None,
        };
        let forall = if self.at_forall() {
            Some(self.forall()?)
        } else {
            None
        };
        if !self.at(&TokenKind::Bar) {
            let found = self.found();
            return self.fail(format!(
                "fn is followed by its signature |... -> T|, found {found}"
            ));
        }
        let sig = self.bar_list(close)?;
        if sig.output.is_none() {
            // #signature_output, #fn_signature
            self.error(
                sig.span,
                "a fn's signature needs an output type: write |... -> T|",
            );
        }
        let body = self.value_in(close, "fn needs a body")?;
        self.expect_end(close, "fn takes one body")?;
        Ok(ExprKind::Fn(Box::new(FnExpr {
            name,
            forall,
            sig,
            body,
        })))
    }

    /// `(for |params| cond (recur ...) body)` (`#for`).
    fn for_body(&mut self, close: usize) -> PResult<ExprKind> {
        if !self.at(&TokenKind::Bar) {
            let found = self.found();
            return self.fail(format!(
                "for is followed by its parameters |...|, found {found}"
            ));
        }
        let params = self.bar_list(close)?;
        if let Some(output) = &params.output {
            // #for_is_loop
            self.error(output.span, "for takes no ->: its output is always Unit");
        }
        let msg = "for takes its parameters, a condition, a step (recur ...) and a body";
        let cond = self.value_in(close, msg)?;
        let step = self.value_in(close, msg)?;
        let ExprKind::Recur(step_args) = step.kind else {
            self.error(step.span, "the step of a for is a (recur ...)");
            return Err(());
        };
        let body = self.value_in(close, msg)?;
        self.expect_end(close, msg)?;
        Ok(ExprKind::For {
            params: Box::new(params),
            cond: Box::new(cond),
            step: step_args,
            step_span: step.span,
            body: Box::new(body),
        })
    }

    /// `(let name : T = value)` or `(let _ = value)` (`#let`).
    fn let_body(&mut self, close: usize) -> PResult<ExprKind> {
        let binder = match self.peek() {
            Some(TokenKind::Punct(Punct::Underscore)) => Binder::Wildcard(self.bump().span),
            _ => Binder::Name(self.ident("a binding")?),
        };
        let ty = if self.at(&TokenKind::Punct(Punct::Colon)) {
            self.bump();
            Some(Box::new(self.ty()?))
        } else {
            None
        };
        self.expect_eq()?;
        let value = self.value_in(close, "let needs a value after =")?;
        self.expect_end(close, "let binds one value")?;
        Ok(ExprKind::Let {
            binder,
            ty,
            value: Box::new(value),
        })
    }

    // ---- match arms and patterns (#match, #patterns) ----

    /// `pattern (if guard)? => value` or `=> next` (`#arms_and_guards`).
    fn arm(&mut self, close: usize) -> PResult<Arm> {
        let start = self.here();
        let pattern = self.pattern()?;
        let guard = if self.at(&TokenKind::Keyword(Keyword::If)) {
            self.bump();
            Some(self.value_in(close, "a guard needs a condition after if")?)
        } else {
            None
        };
        if !self.at(&TokenKind::Punct(Punct::FatArrow)) {
            let found = self.found();
            return self.fail(format!(
                "expected => after the arm's pattern, found {found}"
            ));
        }
        self.bump();
        let body = if self.at(&TokenKind::Keyword(Keyword::Ditto)) {
            ArmBody::Ditto(self.bump().span)
        } else {
            ArmBody::Value(self.value_in(close, "an arm needs a value after =>")?)
        };
        Ok(Arm {
            pattern,
            guard,
            body,
            span: start.to(self.prev_span()),
        })
    }

    fn pattern(&mut self) -> PResult<Pattern> {
        let span = self.here();
        let literal = |lit| Pattern {
            kind: PatternKind::Literal(lit),
            span,
        };
        let pattern = match self.peek() {
            Some(TokenKind::Punct(Punct::Underscore)) => Pattern {
                kind: PatternKind::Wildcard,
                span,
            },
            Some(TokenKind::Number(n)) => literal(Literal::Number(n.clone())),
            Some(TokenKind::Bool(b)) => literal(Literal::Bool(*b)),
            Some(TokenKind::Char(c)) => literal(Literal::Char(*c)),
            Some(TokenKind::Str(s)) => literal(Literal::Str(s.clone())),
            Some(TokenKind::Ident(_)) => {
                let name = self.name()?;
                if self.at(&TokenKind::Open(Delim::Bracket)) {
                    return self.fail("patterns take no type arguments");
                }
                if !self.at(&TokenKind::Punct(Punct::At)) {
                    return Ok(Pattern {
                        span: name.span,
                        kind: PatternKind::Name(name),
                    });
                }
                let Some(id) = name.as_ident().cloned() else {
                    // #at_binding
                    self.error(name.span, "only a plain name binds a whole value with @");
                    return Err(());
                };
                self.bump();
                let inner = self.pattern()?;
                let span = name.span.to(inner.span);
                return Ok(Pattern {
                    kind: PatternKind::At {
                        name: id,
                        pattern: Box::new(inner),
                    },
                    span,
                });
            }
            Some(TokenKind::Punct(Punct::Caret)) => {
                self.bump();
                let name = self.name()?;
                if self.at(&TokenKind::Punct(Punct::At)) {
                    // #no_pin_before_at
                    return self.fail("the name before @ always binds, so it cannot be pinned");
                }
                return Ok(Pattern {
                    span: span.to(name.span),
                    kind: PatternKind::Pin(name),
                });
            }
            Some(TokenKind::Open(Delim::Paren)) => return self.pattern_form(),
            Some(TokenKind::Open(_)) => {
                self.skip_group();
                self.error(span, "a pattern is written in ( )");
                return Err(());
            }
            Some(TokenKind::Fancy(_)) => {
                return self.fail("a fancy string is a function, not a pattern");
            }
            _ => {
                let found = self.found();
                return self.fail(format!("expected a pattern, found {found}"));
            }
        };
        self.bump();
        Ok(pattern)
    }

    /// `( )`, `(list ...)`, `(array ...)`, `(box p)`, or a constructor
    /// pattern.
    fn pattern_form(&mut self) -> PResult<Pattern> {
        let open = self.pos;
        let span = self.span_of(open, self.matching[open]);
        let kind = self.group(|p, close| {
            if p.pos == close {
                return Ok(PatternKind::Literal(Literal::Unit));
            }
            if !matches!(p.peek(), Some(TokenKind::Ident(_))) {
                let found = p.found();
                return p.fail(format!("a pattern in ( ) starts with a constructor's name, found {found}"));
            }
            let name = p.name()?;
            if p.at(&TokenKind::Open(Delim::Bracket)) {
                // #no_pattern_type_arguments
                return p.fail("patterns take no type arguments; a pattern gets its types from the value it matches");
            }
            let head = name.as_ident().map(|id| id.name.as_str());
            match head {
                Some(word @ ("list" | "array")) => {
                    let mut items = Vec::new();
                    while p.pos < close {
                        if p.at(&TokenKind::Punct(Punct::DotDot)) {
                            items.push(ListItem::Rest(p.bump().span));
                        } else {
                            items.push(ListItem::Pattern(p.pattern()?));
                        }
                    }
                    Ok(if word == "list" { PatternKind::List(items) } else { PatternKind::Array(items) })
                }
                Some("box") => {
                    if matches!(p.peek(), Some(TokenKind::Ident(_))) && p.peek_at(1) == Some(&TokenKind::Punct(Punct::Eq)) {
                        // #box_pattern_one_field
                        return p.fail("a box pattern takes one pattern, not name = pattern");
                    }
                    if p.pos == close {
                        return p.fail("a box pattern takes one pattern");
                    }
                    let inner = p.pattern()?;
                    p.expect_end(close, "a box pattern takes one pattern")?;
                    Ok(PatternKind::Box(Box::new(inner)))
                }
                _ => {
                    let mut args = Vec::new();
                    while p.pos < close {
                        match p.peek() {
                            Some(TokenKind::Punct(Punct::DotDot)) => args.push(PatArg::Rest(p.bump().span)),
                            Some(TokenKind::Ident(_)) if p.peek_at(1) == Some(&TokenKind::Punct(Punct::Eq)) => {
                                let field = p.ident("a field's name")?;
                                p.bump();
                                if p.pos == close {
                                    return p.fail("a field pattern needs a pattern after =");
                                }
                                args.push(PatArg::Field(field, p.pattern()?));
                            }
                            _ => args.push(PatArg::Positional(p.pattern()?)),
                        }
                    }
                    Ok(PatternKind::Ctor { name, args })
                }
            }
        })?;
        Ok(Pattern { kind, span })
    }
}
