//! The lexer (`#tokens`, `#literals`).
//!
//! It takes the longest token it can (`#maximal_munch`), from a fixed set of
//! symbols. Comments are dropped, except doc comments and lint commands,
//! which are kept for the parser to attach (`#doc_attachment`). Layout
//! (`#layout`) and the lints (`#lints`) are left to the VS Code extension,
//! which already checks them.

use crate::diag::{Diagnostic, category};
use crate::source::{FileId, Span, line_index, line_starts};
use crate::token::{
    BigUint, Comment, CommentKind, Delim, FancyPart, Keyword, NumType, NumberLit, NumberValue,
    Punct, Token, TokenKind,
};

/// The tokens and kept comments of one file.
#[derive(Debug, Default)]
pub struct Lexed {
    pub tokens: Vec<Token>,
    pub comments: Vec<Comment>,
}

/// The symbols that are names (`TokenKind::Ident`): the operators, the
/// methods of prelude traits (`#arithmetic`, `#comparison`). The other
/// symbols are the punctuation (`Punct::ALL`).
const OPERATORS: [&str; 11] = ["==", "!=", "<=", ">=", "+", "-", "*", "/", "%", "<", ">"];

pub fn lex(file: FileId, text: &str, diags: &mut Vec<Diagnostic>) -> Lexed {
    let mut lexer = Lexer {
        file,
        text,
        pos: 0,
        line_starts: line_starts(text),
        out: Lexed::default(),
        diags,
        space_before: true,
    };
    lexer.run();
    lexer.out
}

struct Lexer<'a> {
    file: FileId,
    text: &'a str,
    pos: usize,
    line_starts: Vec<usize>,
    out: Lexed,
    diags: &'a mut Vec<Diagnostic>,
    space_before: bool,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl<'a> Lexer<'a> {
    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.text
            .get(self.pos + offset..)
            .and_then(|s| s.chars().next())
    }

    fn span(&self, start: usize, end: usize) -> Span {
        Span::new(self.file, start, end)
    }

    fn error(
        &mut self,
        category: &'static str,
        start: usize,
        end: usize,
        message: impl Into<String>,
    ) {
        let span = self.span(start, end);
        self.diags.push(Diagnostic::error(category, span, message));
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        let span = self.span(start, self.pos);
        self.out.tokens.push(Token {
            kind,
            span,
            space_before: self.space_before,
        });
        self.space_before = false;
    }

    fn line_of(&self, offset: usize) -> usize {
        line_index(&self.line_starts, offset)
    }

    fn run(&mut self) {
        while let Some(c) = self.peek() {
            let start = self.pos;
            match c {
                ' ' | '\t' | '\r' | '\n' => {
                    self.pos += 1;
                    self.space_before = true;
                }
                ';' => self.comment(),
                '"' => self.string(),
                '\'' => self.char_literal(),
                '`' => self.fancy_string(),
                '(' | '[' | '{' | ')' | ']' | '}' | '|' => {
                    self.pos += 1;
                    let kind = match c {
                        '(' => TokenKind::Open(Delim::Paren),
                        '[' => TokenKind::Open(Delim::Bracket),
                        '{' => TokenKind::Open(Delim::Brace),
                        ')' => TokenKind::Close(Delim::Paren),
                        ']' => TokenKind::Close(Delim::Bracket),
                        '}' => TokenKind::Close(Delim::Brace),
                        _ => TokenKind::Bar,
                    };
                    self.push(kind, start);
                }
                _ if c.is_ascii_digit() => self.number(),
                '-' if self.peek_at(1).is_some_and(|d| d.is_ascii_digit()) => self.number(),
                _ if c.is_alphabetic() || c == '_' => self.word(),
                _ => self.symbol(),
            }
        }
    }

    /// `;` to the end of the line (`#comment_syntax`). Doc comments and lint
    /// commands are kept (`#doc_comment_syntax`, `#lint_command_syntax`).
    fn comment(&mut self) {
        let start = self.pos;
        let mut end = self.text[start..]
            .find('\n')
            .map_or(self.text.len(), |i| start + i);
        if self.text[..end].ends_with('\r') {
            end -= 1;
        }
        let body = &self.text[start..end];
        let (kind, marker) = if let Some(rest) = body.strip_prefix(";::") {
            (
                if rest.starts_with(':') {
                    CommentKind::Plain
                } else {
                    CommentKind::ModuleDoc
                },
                3,
            )
        } else if let Some(rest) = body.strip_prefix(";:") {
            (
                if rest.starts_with(':') {
                    CommentKind::Plain
                } else {
                    CommentKind::Doc
                },
                2,
            )
        } else if let Some(rest) = body.strip_prefix(";!!") {
            (
                if rest.starts_with('!') {
                    CommentKind::Plain
                } else {
                    CommentKind::ModuleLint
                },
                3,
            )
        } else if let Some(rest) = body.strip_prefix(";!") {
            (
                if rest.starts_with('!') {
                    CommentKind::Plain
                } else {
                    CommentKind::Lint
                },
                2,
            )
        } else {
            (CommentKind::Plain, 1)
        };
        let line = self.line_of(start);
        let line_start = self.line_starts[line];
        let trailing = self
            .out
            .tokens
            .last()
            .is_some_and(|t| self.line_of(t.span.end as usize - 1) == line);
        self.out.comments.push(Comment {
            kind,
            span: self.span(start, end),
            text: body[marker.min(body.len())..].to_string(),
            line: line as u32,
            column: self.text[line_start..start].chars().count() as u32,
            trailing,
        });
        self.pos = end;
        self.space_before = true;
    }

    /// An identifier, a keyword, `true`, `false` or `_`.
    fn word(&mut self) {
        let start = self.pos;
        let len: usize = self.text[start..]
            .chars()
            .take_while(|&c| is_word_char(c))
            .map(char::len_utf8)
            .sum();
        self.pos += len;
        let word = &self.text[start..self.pos];
        let kind = match word {
            "_" => TokenKind::Punct(Punct::Underscore),
            "true" => TokenKind::Bool(true),
            "false" => TokenKind::Bool(false),
            _ => match Keyword::from_name(word) {
                Some(k) => TokenKind::Keyword(k),
                None => TokenKind::Ident(word.to_string()),
            },
        };
        self.push(kind, start);
    }

    fn symbol(&mut self) {
        let start = self.pos;
        let rest = &self.text[start..];
        // #maximal_munch: the longest symbol that matches, punctuation or
        // operator.
        let puncts = Punct::ALL
            .into_iter()
            .map(|p| (p.as_str(), TokenKind::Punct(p)));
        let ops = OPERATORS
            .into_iter()
            .map(|op| (op, TokenKind::Ident(op.to_string())));
        let Some((sym, kind)) = puncts
            .chain(ops)
            .filter(|(sym, _)| rest.starts_with(sym))
            .max_by_key(|(sym, _)| sym.len())
        else {
            let c = self.peek().unwrap();
            self.pos += c.len_utf8();
            self.error(
                category::TOKEN,
                start,
                self.pos,
                format!("{c} is not a token"),
            );
            self.space_before = true;
            return;
        };
        self.pos += sym.len();
        match kind {
            TokenKind::Punct(Punct::Dot) => self.check_dot(start),
            TokenKind::Punct(Punct::Caret) if self.peek().is_none_or(char::is_whitespace) => {
                // #pin_token
                self.error(
                    category::TOKEN,
                    start,
                    self.pos,
                    "^ is written directly before the name",
                );
            }
            _ => {}
        }
        self.push(kind, start);
    }

    /// Whitespace around `.` is an error (`#joiner_spacing`), and a `.`
    /// needs digits on both sides to be part of a number (`#float_literal`).
    fn check_dot(&mut self, start: usize) {
        let after = self.peek();
        let space_after = after.is_none_or(char::is_whitespace);
        if self.space_before && after.is_some_and(|c| c.is_ascii_digit()) {
            self.error(
                category::LITERAL,
                start,
                self.pos,
                "a . needs digits on both sides; write 0. before the digits",
            );
        } else if self.space_before || space_after {
            self.error(category::TOKEN, start, self.pos, "no whitespace around .");
        }
    }

    /// A number literal (`#number_literals`), or digits after a `.`, which
    /// are an index (`#dot_index`).
    fn number(&mut self) {
        let start = self.pos;
        let after_dot = !self.space_before
            && self
                .out
                .tokens
                .last()
                .is_some_and(|t| t.kind == TokenKind::Punct(Punct::Dot));
        if after_dot {
            let len = self.text[start..]
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count();
            self.pos += len;
            let digits = &self.text[start..self.pos];
            match digits.parse::<u64>() {
                Ok(n) => self.push(TokenKind::Index(n), start),
                Err(_) => {
                    self.error(category::LITERAL, start, self.pos, "the index is too large");
                    self.push(TokenKind::Index(u64::MAX), start);
                }
            }
            return;
        }

        // The extent of the token, as the extension's lexer finds it: a
        // word, then a fraction, then an exponent's sign and digits.
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let body_start = self.pos;
        self.word_tail();
        let body = &self.text[body_start..self.pos];
        let radix = body.len() >= 2 && body.starts_with('0') && "xobXOB".contains(&body[1..2]);
        if !radix && self.peek() == Some('.') && self.peek_at(1).is_some_and(|c| c.is_ascii_digit())
        {
            self.pos += 1;
            self.word_tail();
        }
        if !radix
            && self.text[..self.pos].ends_with('e')
            && matches!(self.peek(), Some('+' | '-'))
            && self.peek_at(1).is_some_and(|c| c.is_ascii_digit())
        {
            self.pos += 1;
            self.word_tail();
        }

        let negative = self.text[start..].starts_with('-');
        let body = &self.text[body_start..self.pos];
        let kind = match decode_number(body) {
            Ok((value, suffix)) => TokenKind::Number(NumberLit {
                negative,
                value,
                suffix,
            }),
            Err(message) => {
                self.error(category::LITERAL, start, self.pos, message);
                TokenKind::Number(NumberLit {
                    negative,
                    value: NumberValue::Int(BigUint::zero()),
                    suffix: None,
                })
            }
        };
        self.push(kind, start);

        // 5. is an error: a . needs digits on both sides (#float_literal).
        // A . before a name is left to the parser (#dot_left_side).
        if self.peek() == Some('.') && self.peek_at(1).is_none_or(|c| c != '.' && !is_word_char(c))
        {
            self.pos += 1;
            self.error(
                category::LITERAL,
                start,
                self.pos,
                "a . needs digits on both sides",
            );
        }
    }

    fn word_tail(&mut self) {
        let len: usize = self.text[self.pos..]
            .chars()
            .take_while(|&c| is_word_char(c))
            .map(char::len_utf8)
            .sum();
        self.pos += len;
    }

    /// `"..."` (`#simple_strings`).
    fn string(&mut self) {
        let start = self.pos;
        let Some((chars, _)) = self.quoted('"', "string") else {
            return;
        };
        let text: String = chars.into_iter().map(|(c, _)| c).collect();
        self.push(TokenKind::Str(text), start);
    }

    /// `'c'` (`#char_literal_syntax`, `#unicode_scalar`).
    fn char_literal(&mut self) {
        let start = self.pos;
        let Some((chars, bad_escape)) = self.quoted('\'', "char") else {
            return;
        };
        let c = match chars.as_slice() {
            _ if bad_escape => '\0',
            [(c, _)] => *c,
            [] => {
                self.error(
                    category::LITERAL,
                    start,
                    self.pos,
                    "a char literal holds one char, and this one is empty",
                );
                '\0'
            }
            _ if chars.iter().any(|&(_, escaped)| escaped) || has_combining(&chars) => {
                // What looks like one char can be several scalar values
                // (#unicode_scalar).
                let n = chars.len();
                self.error(
                    category::LITERAL,
                    start,
                    self.pos,
                    format!("a char literal holds one char, and this one holds {n} scalar values"),
                );
                '\0'
            }
            _ => {
                self.error(
                    category::LITERAL,
                    start,
                    self.pos,
                    "' delimits a single char; write a string in \" \"",
                );
                '\0'
            }
        };
        self.push(TokenKind::Char(c), start);
    }

    /// The chars between two `quote`s, with escapes decoded, each marked
    /// with whether it was escaped, and whether an escape was bad. Reports
    /// an unterminated literal.
    fn quoted(&mut self, quote: char, what: &str) -> Option<(Vec<(char, bool)>, bool)> {
        let start = self.pos;
        self.pos += 1;
        let mut chars = Vec::new();
        let mut bad_escape = false;
        loop {
            let Some(c) = self.peek() else {
                self.error(
                    category::LITERAL,
                    start,
                    self.pos,
                    format!("this {what} has no closing {quote}"),
                );
                self.space_before = true;
                return None;
            };
            if c == quote {
                self.pos += 1;
                return Some((chars, bad_escape));
            }
            if c == '\\' {
                match self.escape() {
                    Some(e) => chars.push((e, true)),
                    None => bad_escape = true,
                }
            } else {
                self.pos += c.len_utf8();
                chars.push((c, false));
            }
        }
    }

    /// One escape, from its `\` (`#escapes`). Reports a bad one and returns
    /// None.
    fn escape(&mut self) -> Option<char> {
        let start = self.pos;
        self.pos += 1;
        let Some(c) = self.peek() else {
            self.error(
                category::LITERAL,
                start,
                self.pos,
                "a \\ at the end of the file starts no escape",
            );
            return None;
        };
        self.pos += c.len_utf8();
        let simple = match c {
            'n' => Some('\n'),
            't' => Some('\t'),
            'r' => Some('\r'),
            '0' => Some('\0'), // never the start of a longer escape (#null_escape)
            '\\' => Some('\\'),
            '`' => Some('`'),
            '$' => Some('$'),
            '"' => Some('"'),
            '\'' => Some('\''),
            _ => None,
        };
        if simple.is_some() {
            return simple;
        }
        match c {
            // #unicode_escape
            'u' => {
                if self.peek() != Some('{') {
                    self.error(
                        category::LITERAL,
                        start,
                        self.pos,
                        "\\u is written \\u{H}, with 1 to 6 hex digits",
                    );
                    return None;
                }
                self.pos += 1;
                let len = self.text[self.pos..]
                    .bytes()
                    .take_while(u8::is_ascii_hexdigit)
                    .count();
                let digits = &self.text[self.pos..self.pos + len];
                self.pos += len;
                if self.peek() != Some('}') || !(1..=6).contains(&len) {
                    if self.peek() == Some('}') {
                        self.pos += 1;
                    }
                    self.error(
                        category::LITERAL,
                        start,
                        self.pos,
                        "\\u{} needs 1 to 6 hex digits",
                    );
                    return None;
                }
                self.pos += 1;
                let code = u32::from_str_radix(digits, 16).unwrap();
                match char::from_u32(code) {
                    Some(ch) => Some(ch),
                    None => {
                        let why = if (0xD800..=0xDFFF).contains(&code) {
                            "a surrogate is not a Unicode scalar value"
                        } else {
                            "the code point is past U+10FFFF"
                        };
                        self.error(category::LITERAL, start, self.pos, why);
                        None
                    }
                }
            }
            // #hex_escape
            'x' => {
                let len = self.text[self.pos..]
                    .bytes()
                    .take(2)
                    .take_while(u8::is_ascii_hexdigit)
                    .count();
                if len != 2 {
                    self.pos += len;
                    self.error(
                        category::LITERAL,
                        start,
                        self.pos,
                        "\\x takes exactly 2 hex digits",
                    );
                    return None;
                }
                let code = u32::from_str_radix(&self.text[self.pos..self.pos + 2], 16).unwrap();
                self.pos += 2;
                if code > 0x7F {
                    self.error(
                        category::LITERAL,
                        start,
                        self.pos,
                        format!("\\x goes up to 7F; write \\u{{{code:X}}}"),
                    );
                    return None;
                }
                char::from_u32(code)
            }
            // #unknown_escape
            _ => {
                self.error(
                    category::LITERAL,
                    start,
                    self.pos,
                    format!("\\{c} is not an escape"),
                );
                None
            }
        }
    }

    /// `` `...` ``, with `${name}` parameters (`#fancy_string_syntax`,
    /// `#fancy_string_parameters`).
    fn fancy_string(&mut self) {
        let start = self.pos;
        self.pos += 1;
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            let Some(c) = self.peek() else {
                self.error(
                    category::LITERAL,
                    start,
                    self.pos,
                    "this fancy string has no closing `",
                );
                self.space_before = true;
                return;
            };
            match c {
                '`' => {
                    self.pos += 1;
                    break;
                }
                '\\' => {
                    if let Some(e) = self.escape() {
                        text.push(e);
                    }
                }
                '$' if self.peek_at(1) == Some('{') => {
                    let param_start = self.pos;
                    self.pos += 2;
                    let name_start = self.pos;
                    self.word_tail();
                    let name = &self.text[name_start..self.pos];
                    let valid = name
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_alphabetic() || c == '_');
                    if !valid || self.peek() != Some('}') {
                        let end = self.text[self.pos..]
                            .find(['}', '`'])
                            .map_or(self.pos, |i| self.pos + i);
                        self.pos = if self.text[end..].starts_with('}') {
                            end + 1
                        } else {
                            end
                        };
                        self.error(
                            category::LITERAL,
                            param_start,
                            self.pos,
                            "${ is followed by a parameter's name and }; write \\$ for a $",
                        );
                        continue;
                    }
                    self.pos += 1;
                    if !text.is_empty() {
                        parts.push(FancyPart::Text(std::mem::take(&mut text)));
                    }
                    parts.push(FancyPart::Param(
                        name.to_string(),
                        self.span(name_start, self.pos - 1),
                    ));
                }
                _ => {
                    self.pos += c.len_utf8();
                    text.push(c);
                }
            }
        }
        if !text.is_empty() {
            parts.push(FancyPart::Text(text));
        }
        self.push(TokenKind::Fancy(parts), start);
    }
}

/// Whether the chars hold a combining mark after the first, as in e
/// followed by an accent: one char to a reader, but several scalar values
/// (`#unicode_scalar`).
fn has_combining(chars: &[(char, bool)]) -> bool {
    chars[1..].iter().all(|&(c, _)| matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F))
}

/// The value and suffix of a number literal, from its text after any `-`.
fn decode_number(body: &str) -> Result<(NumberValue, Option<NumType>), String> {
    let bytes = body.as_bytes();
    if bytes.len() >= 2 && bytes[0] == b'0' && matches!(bytes[1], b'X' | b'O' | b'B') {
        let lower = (bytes[1] as char).to_ascii_lowercase();
        return Err(format!("the prefix is lowercase: write 0{lower}"));
    }
    if bytes.len() >= 2 && bytes[0] == b'0' && matches!(bytes[1], b'x' | b'o' | b'b') {
        return decode_radix(body);
    }
    decode_decimal(body)
}

/// `0x`, `0o` or `0b` and digits (`#radix_integer`). A suffix wins over hex
/// digits (`#radix_suffix`).
fn decode_radix(body: &str) -> Result<(NumberValue, Option<NumType>), String> {
    let (radix, name) = match &body[..2] {
        "0x" => (16, "hex"),
        "0o" => (8, "octal"),
        _ => (2, "binary"),
    };
    let rest = &body[2..];
    let (digits, suffix) = match rest.rfind('_') {
        Some(i) if NumType::from_name(&rest[i + 1..]).is_some() => {
            (&rest[..i], NumType::from_name(&rest[i + 1..]))
        }
        _ => (rest, None),
    };
    if digits.is_empty() {
        return Err(format!("{} needs {name} digits after it", &body[..2]));
    }
    let value = digit_run(digits, radix, name)?;
    Ok((NumberValue::Int(value), suffix))
}

/// The value of digits in `radix`, with `_` allowed only between two digits
/// (`#digit_separator`).
fn digit_run(digits: &str, radix: u32, name: &str) -> Result<BigUint, String> {
    let chars: Vec<char> = digits.chars().collect();
    let mut value = BigUint::zero();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' {
            let between = i > 0
                && chars[i - 1].is_digit(radix)
                && chars.get(i + 1).is_some_and(|d| d.is_digit(radix));
            if !between {
                return Err("a _ must sit between two digits".into());
            }
            continue;
        }
        match c.to_digit(radix) {
            Some(d) => value.mul_add(radix, d),
            None => return Err(format!("{c} is not a {name} digit")),
        }
    }
    Ok(value)
}

/// A decimal integer or float, with an optional exponent and suffix
/// (`#decimal_integer`, `#float_literal`, `#exponent`, `#type_suffix`,
/// `#suffix_kinds`).
fn decode_decimal(body: &str) -> Result<(NumberValue, Option<NumType>), String> {
    let b = body.as_bytes();
    let mut i = 0;
    // A run of digits, with _ only between two digits.
    let run = |i: &mut usize| {
        let start = *i;
        while *i < b.len() {
            let digit = b[*i].is_ascii_digit();
            let separator =
                b[*i] == b'_' && *i > start && b.get(*i + 1).is_some_and(u8::is_ascii_digit);
            if !digit && !separator {
                break;
            }
            *i += 1;
        }
        *i > start
    };
    run(&mut i);
    let mut float = false;
    if b.get(i) == Some(&b'.') {
        float = true;
        i += 1;
        if !run(&mut i) {
            return Err("a . needs digits on both sides".into());
        }
    }
    if b.get(i) == Some(&b'e') {
        float = true;
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if !run(&mut i) {
            return Err("an exponent needs digits after e".into());
        }
    }
    let number = &body[..i];
    let rest = &body[i..];
    let suffix = if rest.is_empty() {
        None
    } else if let Some(t) = rest.strip_prefix('_').and_then(NumType::from_name) {
        Some(t)
    } else if NumType::from_name(rest).is_some() {
        return Err(format!("a suffix starts with _; write {number}_{rest}"));
    } else if rest.starts_with('_')
        && rest[1..]
            .chars()
            .next()
            .is_none_or(|c| c == '_' || c.is_ascii_digit())
    {
        return Err("a _ must sit between two digits".into());
    } else if let Some(name) = rest.strip_prefix('_') {
        return Err(format!("{name} is not a numerical type"));
    } else {
        return Err(format!("{rest} cannot follow a number"));
    };
    if float {
        if suffix.is_some_and(|t| !t.is_float()) {
            return Err("an integer suffix on a float literal".into());
        }
        Ok((NumberValue::Float(number.replace('_', "")), suffix))
    } else {
        let value = digit_run(number, 10, "decimal")?;
        Ok((NumberValue::Int(value), suffix))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diag::Diagnostic;

    fn lex_str(text: &str) -> (Vec<TokenKind>, Vec<Diagnostic>) {
        let mut diags = Vec::new();
        let lexed = lex(FileId(0), text, &mut diags);
        (lexed.tokens.into_iter().map(|t| t.kind).collect(), diags)
    }

    /// The tokens of `text`, which must lex with no error.
    fn tokens(text: &str) -> Vec<TokenKind> {
        let (tokens, diags) = lex_str(text);
        assert!(diags.is_empty(), "{text}: {diags:?}");
        tokens
    }

    /// The messages of the errors `text` lexes with.
    fn errors(text: &str) -> Vec<String> {
        let (_, diags) = lex_str(text);
        assert!(!diags.is_empty(), "{text}: expected an error");
        diags.into_iter().map(|d| d.message).collect()
    }

    fn ident(s: &str) -> TokenKind {
        TokenKind::Ident(s.into())
    }

    fn number(text: &str) -> NumberLit {
        match tokens(text).as_slice() {
            [TokenKind::Number(n)] => n.clone(),
            other => panic!("{text}: {other:?}"),
        }
    }

    fn int(text: &str) -> (bool, u128, Option<NumType>) {
        let n = number(text);
        match &n.value {
            NumberValue::Int(v) => (n.negative, v.to_u128().unwrap(), n.suffix),
            other => panic!("{text}: {other:?}"),
        }
    }

    fn float(text: &str) -> (bool, String, Option<NumType>) {
        let n = number(text);
        match &n.value {
            NumberValue::Float(v) => (n.negative, v.clone(), n.suffix),
            other => panic!("{text}: {other:?}"),
        }
    }

    fn error_with(text: &str, part: &str) {
        let errs = errors(text);
        assert!(
            errs.iter().any(|e| e.contains(part)),
            "{text}: {errs:?} has no {part:?}"
        );
    }

    // ---- tokens and whitespace (#tokens) ----

    #[test]
    fn whitespace_separates() {
        // #whitespace_separates
        assert_eq!(tokens("(+ x y)"), tokens("( + x y )"));
        assert_eq!(tokens("|x: u32|"), tokens("|x : u32|"));
        assert_eq!(tokens("first_or[i32]"), tokens("first_or [i32]"));
    }

    #[test]
    fn arrow_token() {
        // #arrow_token
        assert_eq!(
            tokens("string->u32"),
            vec![
                ident("string"),
                TokenKind::Punct(Punct::Arrow),
                ident("u32")
            ]
        );
    }

    #[test]
    fn negative_literal_token() {
        // #negative_literal_token
        assert_eq!(int("-5"), (true, 5, None));
        assert_eq!(int("-5_i8"), (true, 5, Some(NumType::I8)));
        assert_eq!(tokens("(- 5)").len(), 4);
        assert_eq!(tokens("(- 5)")[1], ident("-"));
    }

    #[test]
    fn line_breaks() {
        // #line_breaks
        assert_eq!(tokens("(+ 1\n    2)"), tokens("(+ 1 2)"));
    }

    #[test]
    fn pin_token() {
        // #pin_token
        assert_eq!(
            tokens("^LUCKY"),
            vec![TokenKind::Punct(Punct::Caret), ident("LUCKY")]
        );
        error_with("^ LUCKY", "^ is written directly before the name");
    }

    #[test]
    fn minus_token() {
        // #minus_token
        let t = tokens("x-1");
        assert_eq!(t.len(), 2);
        assert_eq!(t[0], ident("x"));
        assert!(matches!(&t[1], TokenKind::Number(n) if n.negative));
        assert_eq!(
            tokens("first-name"),
            vec![ident("first"), ident("-"), ident("name")]
        );
    }

    #[test]
    fn maximal_munch() {
        // #maximal_munch
        assert_eq!(tokens("(let x=-1)"), tokens("(let x = -1)"));
        assert_eq!(
            tokens("(let add:[i32 i32 -> i32]=+)"),
            tokens("(let add : [i32 i32 -> i32] = +)")
        );
        assert_eq!(
            tokens("l@(list 1..3)=>l.0\n_=>0"),
            tokens("l @ (list 1 .. 3) => l.0\n_ => 0")
        );
        // a . belongs to a number only with a digit after it
        assert_eq!(tokens("1..3")[1], TokenKind::Punct(Punct::DotDot));
        error_with("#", "# is not a token");
    }

    #[test]
    fn required_whitespace() {
        // #required_whitespace: => is one token
        let t = tokens("(let gt : [i32 i32 -> bool] =>)");
        assert!(t.contains(&TokenKind::Punct(Punct::FatArrow)));
        assert!(!t.contains(&TokenKind::Punct(Punct::Eq)));
        assert_eq!(tokens("< =="), vec![ident("<"), ident("==")]);
        assert_eq!(
            tokens("<=="),
            vec![ident("<="), TokenKind::Punct(Punct::Eq)]
        );
        assert_eq!(tokens("- >"), vec![ident("-"), ident(">")]);
        assert_eq!(tokens("->"), vec![TokenKind::Punct(Punct::Arrow)]);
    }

    #[test]
    fn joiner_spacing() {
        // #joiner_spacing: whitespace around . is an error
        error_with("jane . dept", "no whitespace around .");
        error_with("jane. dept", "no whitespace around .");
        error_with("jane .dept", "no whitespace around .");
        // around :: or after .. it is only a warning, which the extension checks
        assert_eq!(
            tokens("circle :: Shape"),
            vec![
                ident("circle"),
                TokenKind::Punct(Punct::ColonColon),
                ident("Shape")
            ]
        );
        assert_eq!(tokens("(Employee .. jane)"), tokens("(Employee ..jane)"));
    }

    #[test]
    fn dot_index() {
        // #dot_index: digits after a . are an index, never part of a float
        assert_eq!(
            tokens("grid.0.1"),
            vec![
                ident("grid"),
                TokenKind::Punct(Punct::Dot),
                TokenKind::Index(0),
                TokenKind::Punct(Punct::Dot),
                TokenKind::Index(1)
            ]
        );
    }

    // ---- comments (#comments) ----

    fn comment_kinds(text: &str) -> Vec<(CommentKind, String, bool)> {
        let mut diags = Vec::new();
        let lexed = lex(FileId(0), text, &mut diags);
        assert!(diags.is_empty());
        lexed
            .comments
            .into_iter()
            .map(|c| (c.kind, c.text, c.trailing))
            .collect()
    }

    #[test]
    fn comment_kinds_by_prefix() {
        // #comment_syntax, #doc_comment_syntax, #lint_command_syntax
        let found = comment_kinds(
            "(+ 1 2)  ; after code\n;: a doc\n;;: not a doc\n;:: a module doc\n;! allow naming\n;;! not a lint\n;!! deny shadowing\n",
        );
        assert_eq!(
            found,
            vec![
                (CommentKind::Plain, " after code".into(), true),
                (CommentKind::Doc, " a doc".into(), false),
                (CommentKind::Plain, ";: not a doc".into(), false),
                (CommentKind::ModuleDoc, " a module doc".into(), false),
                (CommentKind::Lint, " allow naming".into(), false),
                (CommentKind::Plain, ";! not a lint".into(), false),
                (CommentKind::ModuleLint, " deny shadowing".into(), false),
            ]
        );
        assert_eq!(tokens("; only a comment\n"), vec![]);
    }

    // ---- numbers (#number_literals) ----

    #[test]
    fn decimal_integer() {
        // #decimal_integer
        assert_eq!(int("42"), (false, 42, None));
        assert_eq!(int("-7"), (true, 7, None));
    }

    #[test]
    fn radix_integer() {
        // #radix_integer
        assert_eq!(int("0xFF").1, 255);
        assert_eq!(int("0o17").1, 15);
        assert_eq!(int("0b1010").1, 10);
        error_with("0XFF", "the prefix is lowercase");
        error_with("0x", "needs hex digits");
        error_with("0o8", "8 is not a octal digit");
    }

    #[test]
    fn float_literal() {
        // #float_literal
        assert_eq!(float("3.14"), (false, "3.14".into(), None));
        error_with("5.", "a . needs digits on both sides");
        error_with(".5", "a . needs digits on both sides");
    }

    #[test]
    fn exponent() {
        // #exponent
        assert_eq!(float("1e10").1, "1e10");
        assert_eq!(float("2.5e-3").1.parse::<f64>().unwrap(), 0.0025);
        assert_eq!(float("1e+3").1.parse::<f64>().unwrap(), 1000.0);
        // E is a hex digit, not an exponent
        assert_eq!(int("0x1E10").1, 7696);
    }

    #[test]
    fn digit_separator() {
        // #digit_separator
        assert_eq!(int("1_000_000").1, 1_000_000);
        assert_eq!(int("0xFF_FF").1, 65535);
        assert_eq!(int("1_000_u32"), (false, 1000, Some(NumType::U32)));
        assert_eq!(float("1_0.0_5e1_0").1, "10.05e10");
        error_with("1__000", "a _ must sit between two digits");
        error_with("0x_FF", "a _ must sit between two digits");
        error_with("1_", "a _ must sit between two digits");
    }

    #[test]
    fn type_suffix() {
        // #type_suffix
        assert_eq!(int("42_u8").2, Some(NumType::U8));
        assert_eq!(int("-5_i8"), (true, 5, Some(NumType::I8)));
        assert_eq!(float("2.5_f32").2, Some(NumType::F32));
        error_with("42u8", "a suffix starts with _; write 42_u8");
        // a type alias is never a suffix (#alias_canonical_text)
        error_with("5_Byte", "Byte is not a numerical type");
    }

    #[test]
    fn suffix_kinds() {
        // #suffix_kinds
        let zero = number("0_f32");
        assert!(zero.is_float());
        assert_eq!(zero.suffix, Some(NumType::F32));
        assert_eq!(int("0xFF_u8"), (false, 255, Some(NumType::U8)));
        assert_eq!(float("1e10_f32").2, Some(NumType::F32));
        error_with("2.5_u8", "an integer suffix on a float literal");
        error_with("1e10_u32", "an integer suffix on a float literal");
        assert_eq!(int("42_u128").2, Some(NumType::U128));
        assert_eq!(float("2.5_f256").2, Some(NumType::F256));
        error_with("2.5_ibig", "an integer suffix on a float literal");
        assert_eq!(int("42_usize").2, Some(NumType::Usize));
    }

    #[test]
    fn radix_suffix() {
        // #radix_suffix: the suffix wins over the hex digits
        assert_eq!(int("0x1_f32"), (false, 1, Some(NumType::F32)));
        assert!(number("0x1_f32").is_float());
        assert_eq!(int("0x1_f128"), (false, 1, Some(NumType::F128)));
        assert_eq!(int("0x1F_32"), (false, 7986, None));
    }

    #[test]
    fn literal_values_for_the_fit_check() {
        // #literal_fits_type is the type pass's check. The lexer keeps the
        // exact value and the suffix it needs.
        assert_eq!(int("0xFF_i8"), (false, 255, Some(NumType::I8)));
        assert_eq!(int("-0x80_i8"), (true, 128, Some(NumType::I8)));
        assert_eq!(int("300_u8"), (false, 300, Some(NumType::U8)));
        assert_eq!(int("-1_ubig"), (true, 1, Some(NumType::Ubig)));
        assert_eq!(
            float("0.1_f128"),
            (false, "0.1".into(), Some(NumType::F128))
        );
        let max = number("340282366920938463463374607431768211456_u128");
        match max.value {
            NumberValue::Int(v) => assert_eq!(v.bits(), 129),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn leading_zero_is_not_an_error() {
        // #leading_zero is a warning, left to the extension
        assert_eq!(int("007").1, 7);
        assert_eq!(float("1e05").1.parse::<f64>().unwrap(), 100000.0);
    }

    // ---- booleans, chars and strings ----

    #[test]
    fn bool_literals() {
        // #bool_literals, #unit_literal
        assert_eq!(
            tokens("true false"),
            vec![TokenKind::Bool(true), TokenKind::Bool(false)]
        );
        assert_eq!(
            tokens("()"),
            vec![
                TokenKind::Open(Delim::Paren),
                TokenKind::Close(Delim::Paren)
            ]
        );
    }

    #[test]
    fn char_literals() {
        // #char_literal_syntax, #single_quotes, #unicode_scalar
        assert_eq!(tokens("'c'"), vec![TokenKind::Char('c')]);
        error_with("'hello'", "' delimits a single char");
        assert_eq!(tokens("'é'"), vec![TokenKind::Char('\u{E9}')]);
        assert_eq!(tokens("'日'"), vec![TokenKind::Char('\u{65E5}')]);
        error_with("'e\\u{301}'", "holds 2 scalar values");
        error_with("'e\u{301}'", "holds 2 scalar values");
        error_with("''", "is empty");
    }

    #[test]
    fn string_literals() {
        // #simple_strings, #fancy_string_syntax, #fancy_string_parameters,
        // #utf8_strings
        assert_eq!(
            tokens("\"hello world!\""),
            vec![TokenKind::Str("hello world!".into())]
        );
        assert_eq!(
            tokens("`say \"hi\" and 'bye'`"),
            vec![TokenKind::Fancy(vec![FancyPart::Text(
                "say \"hi\" and 'bye'".into()
            )])]
        );
        match tokens("`hello ${name}`").as_slice() {
            [TokenKind::Fancy(parts)] => {
                assert_eq!(parts[0], FancyPart::Text("hello ".into()));
                assert!(matches!(&parts[1], FancyPart::Param(n, _) if n == "name"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            tokens("`hello world!`"),
            vec![TokenKind::Fancy(vec![FancyPart::Text(
                "hello world!".into()
            )])]
        );
        assert_eq!(tokens("\"日本\""), vec![TokenKind::Str("日本".into())]);
        error_with("\"open", "has no closing \"");
        error_with("`${}`", "${ is followed by a parameter's name");
    }

    #[test]
    fn escapes() {
        // #escape_list
        assert_eq!(
            tokens("`\\nthis is a newline, and this is a backtick: \\`!`"),
            vec![TokenKind::Fancy(vec![FancyPart::Text(
                "\nthis is a newline, and this is a backtick: `!".into()
            )])]
        );
        assert_eq!(
            tokens(r#""she said \"hi\"\n""#),
            vec![TokenKind::Str("she said \"hi\"\n".into())]
        );
        assert_eq!(tokens(r"'\''"), vec![TokenKind::Char('\'')]);
        assert_eq!(
            tokens(r"`costs \${price}`"),
            vec![TokenKind::Fancy(vec![FancyPart::Text(
                "costs ${price}".into()
            )])]
        );
        assert_eq!(
            tokens(r#""line\r\n""#),
            vec![TokenKind::Str("line\r\n".into())]
        );
        assert_eq!(tokens(r"'\0'"), vec![TokenKind::Char('\0')]);
        assert_eq!(tokens(r#""a\tb\\""#), vec![TokenKind::Str("a\tb\\".into())]);
    }

    #[test]
    fn unicode_escape() {
        // #unicode_escape
        assert_eq!(tokens(r"'\u{E9}'"), vec![TokenKind::Char('é')]);
        assert_eq!(
            tokens(r#""\u{1F600}""#),
            vec![TokenKind::Str("\u{1F600}".into())]
        );
        error_with(r"'\u{D800}'", "a surrogate is not a Unicode scalar value");
        error_with(r"'\u{}'", "\\u{} needs 1 to 6 hex digits");
        error_with(r"'\u{1234567}'", "\\u{} needs 1 to 6 hex digits");
    }

    #[test]
    fn hex_escape() {
        // #hex_escape
        assert_eq!(tokens(r#""\x41""#), vec![TokenKind::Str("A".into())]);
        error_with(r#""\x80""#, "\\x goes up to 7F; write \\u{80}");
        error_with(r#""\x4""#, "exactly 2 hex digits");
    }

    #[test]
    fn null_escape() {
        // #null_escape
        assert_eq!(tokens(r#""\01""#), vec![TokenKind::Str("\u{0}1".into())]);
    }

    #[test]
    fn unknown_escape() {
        // #unknown_escape
        error_with(r#""\q""#, "\\q is not an escape");
    }

    #[test]
    fn escapes_everywhere() {
        // #escapes_everywhere
        assert_eq!(
            tokens(r#""costs \$5""#),
            vec![TokenKind::Str("costs $5".into())]
        );
        assert_eq!(tokens(r"'\$'"), vec![TokenKind::Char('$')]);
    }

    #[test]
    fn keywords_and_words() {
        // #keywords, #wildcard_pattern
        assert_eq!(
            tokens("define _ x _y"),
            vec![
                TokenKind::Keyword(Keyword::Define),
                TokenKind::Punct(Punct::Underscore),
                ident("x"),
                ident("_y")
            ]
        );
        assert_eq!(tokens("print"), vec![ident("print")]);
    }
}
