//! Tokens (`#tokens`, `#token_classes`) and the values of literals
//! (`#literals`).

use std::fmt;

use crate::source::Span;

/// The keywords (`#keywords`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Keyword {
    Do,
    Fn,
    Forall,
    With,
    Given,
    Define,
    Let,
    If,
    When,
    Unless,
    Struct,
    Enum,
    Type,
    Trait,
    Impl,
    Match,
    Ditto,
    Loop,
    Recur,
    For,
    Mod,
    Export,
    Intrinsic,
}

impl Keyword {
    pub const ALL: [Keyword; 23] = [
        Keyword::Do,
        Keyword::Fn,
        Keyword::Forall,
        Keyword::With,
        Keyword::Given,
        Keyword::Define,
        Keyword::Let,
        Keyword::If,
        Keyword::When,
        Keyword::Unless,
        Keyword::Struct,
        Keyword::Enum,
        Keyword::Type,
        Keyword::Trait,
        Keyword::Impl,
        Keyword::Match,
        Keyword::Ditto,
        Keyword::Loop,
        Keyword::Recur,
        Keyword::For,
        Keyword::Mod,
        Keyword::Export,
        Keyword::Intrinsic,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Keyword::Do => "do",
            Keyword::Fn => "fn",
            Keyword::Forall => "forall",
            Keyword::With => "with",
            Keyword::Given => "given",
            Keyword::Define => "define",
            Keyword::Let => "let",
            Keyword::If => "if",
            Keyword::When => "when",
            Keyword::Unless => "unless",
            Keyword::Struct => "struct",
            Keyword::Enum => "enum",
            Keyword::Type => "type",
            Keyword::Trait => "trait",
            Keyword::Impl => "impl",
            Keyword::Match => "match",
            Keyword::Ditto => "ditto",
            Keyword::Loop => "loop",
            Keyword::Recur => "recur",
            Keyword::For => "for",
            Keyword::Mod => "mod",
            Keyword::Export => "export",
            Keyword::Intrinsic => "intrinsic",
        }
    }

    pub fn from_name(word: &str) -> Option<Keyword> {
        Keyword::ALL.into_iter().find(|k| k.as_str() == word)
    }

    /// The keywords whose forms may only appear at the top level
    /// (`#top_level_only`).
    pub fn is_top_level_only(self) -> bool {
        matches!(
            self,
            Keyword::Define
                | Keyword::Struct
                | Keyword::Enum
                | Keyword::Type
                | Keyword::Trait
                | Keyword::Impl
                | Keyword::Mod
                | Keyword::Export
        )
    }
}

/// The numerical types (`#numerical_types`), which are the names a type
/// suffix may take (`#type_suffix`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NumType {
    U8,
    U16,
    U32,
    U64,
    U128,
    U256,
    Ubig,
    Usize,
    I8,
    I16,
    I32,
    I64,
    I128,
    I256,
    Ibig,
    Isize,
    F32,
    F64,
    F128,
    F256,
}

impl NumType {
    pub const ALL: [NumType; 20] = [
        NumType::U8,
        NumType::U16,
        NumType::U32,
        NumType::U64,
        NumType::U128,
        NumType::U256,
        NumType::Ubig,
        NumType::Usize,
        NumType::I8,
        NumType::I16,
        NumType::I32,
        NumType::I64,
        NumType::I128,
        NumType::I256,
        NumType::Ibig,
        NumType::Isize,
        NumType::F32,
        NumType::F64,
        NumType::F128,
        NumType::F256,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            NumType::U8 => "u8",
            NumType::U16 => "u16",
            NumType::U32 => "u32",
            NumType::U64 => "u64",
            NumType::U128 => "u128",
            NumType::U256 => "u256",
            NumType::Ubig => "ubig",
            NumType::Usize => "usize",
            NumType::I8 => "i8",
            NumType::I16 => "i16",
            NumType::I32 => "i32",
            NumType::I64 => "i64",
            NumType::I128 => "i128",
            NumType::I256 => "i256",
            NumType::Ibig => "ibig",
            NumType::Isize => "isize",
            NumType::F32 => "f32",
            NumType::F64 => "f64",
            NumType::F128 => "f128",
            NumType::F256 => "f256",
        }
    }

    pub fn from_name(name: &str) -> Option<NumType> {
        NumType::ALL.into_iter().find(|t| t.as_str() == name)
    }

    pub fn is_float(self) -> bool {
        matches!(
            self,
            NumType::F32 | NumType::F64 | NumType::F128 | NumType::F256
        )
    }
}

/// A natural number of any size, for the value of an integer literal. A
/// literal may be too large for any fixed type (`#default_literal_types`),
/// and whether it fits its type is the type pass's check
/// (`#literal_fits_type`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct BigUint {
    /// Little-endian 32-bit limbs, with no zero limb at the top.
    limbs: Vec<u32>,
}

impl BigUint {
    pub fn zero() -> BigUint {
        BigUint { limbs: Vec::new() }
    }

    pub fn from_u128(mut n: u128) -> BigUint {
        let mut limbs = Vec::new();
        while n > 0 {
            limbs.push(n as u32);
            n >>= 32;
        }
        BigUint { limbs }
    }

    /// `self * mul + add`.
    pub fn mul_add(&mut self, mul: u32, add: u32) {
        let mut carry = add as u64;
        for limb in &mut self.limbs {
            let v = (*limb as u64) * (mul as u64) + carry;
            *limb = v as u32;
            carry = v >> 32;
        }
        if carry > 0 {
            self.limbs.push(carry as u32);
        }
    }

    /// The number of bits needed to write the number: 0 for zero.
    pub fn bits(&self) -> u32 {
        match self.limbs.last() {
            None => 0,
            Some(top) => 32 * (self.limbs.len() as u32 - 1) + (32 - top.leading_zeros()),
        }
    }

    pub fn to_u128(&self) -> Option<u128> {
        if self.limbs.len() > 4 {
            return None;
        }
        Some(
            self.limbs
                .iter()
                .rev()
                .fold(0u128, |n, &limb| (n << 32) | limb as u128),
        )
    }

    pub fn to_u64(&self) -> Option<u64> {
        self.to_u128().and_then(|n| u64::try_from(n).ok())
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    /// Whether the number is 2^k for some k: the most negative value of a
    /// signed type has a power of two as its magnitude.
    pub fn is_power_of_two(&self) -> bool {
        match self.limbs.split_last() {
            Some((top, rest)) => top.is_power_of_two() && rest.iter().all(|&l| l == 0),
            None => false,
        }
    }
}

impl fmt::Display for BigUint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(n) = self.to_u128() {
            return write!(f, "{n}");
        }
        // Repeated division by 10^9.
        let mut limbs = self.limbs.clone();
        let mut chunks = Vec::new();
        while !limbs.is_empty() {
            let mut rem = 0u64;
            for limb in limbs.iter_mut().rev() {
                let v = (rem << 32) | *limb as u64;
                *limb = (v / 1_000_000_000) as u32;
                rem = v % 1_000_000_000;
            }
            while limbs.last() == Some(&0) {
                limbs.pop();
            }
            chunks.push(rem as u32);
        }
        let mut chunks = chunks.into_iter().rev();
        write!(f, "{}", chunks.next().unwrap_or(0))?;
        for chunk in chunks {
            write!(f, "{chunk:09}")?;
        }
        Ok(())
    }
}

/// A number literal (`#number_literals`).
#[derive(Clone, Debug, PartialEq)]
pub struct NumberLit {
    pub negative: bool,
    pub value: NumberValue,
    pub suffix: Option<NumType>,
}

impl NumberLit {
    /// Whether this is a float: a float literal, or an integer literal with
    /// a float suffix (`#suffix_kinds`).
    pub fn is_float(&self) -> bool {
        matches!(self.value, NumberValue::Float(_)) || self.suffix.is_some_and(NumType::is_float)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum NumberValue {
    /// An integer literal, decimal or radix (`#decimal_integer`,
    /// `#radix_integer`). A radix literal is a value, not a bit pattern
    /// (`#literal_fits_type`).
    Int(BigUint),
    /// A float literal (`#float_literal`, `#exponent`): its exact decimal
    /// text, with no sign, no _ and no suffix, such as `2.5e-3`. It is
    /// rounded once, to its type, by the type pass (`#literal_fits_type`).
    Float(String),
}

/// A part of a fancy string (`#fancy_strings`).
#[derive(Clone, Debug, PartialEq)]
pub enum FancyPart {
    Text(String),
    /// `${name}`: a parameter (`#fancy_string_parameters`).
    Param(String, Span),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delim {
    Paren,
    Bracket,
    Brace,
}

impl Delim {
    pub fn open(self) -> char {
        match self {
            Delim::Paren => '(',
            Delim::Bracket => '[',
            Delim::Brace => '{',
        }
    }

    pub fn close(self) -> char {
        match self {
            Delim::Paren => ')',
            Delim::Bracket => ']',
            Delim::Brace => '}',
        }
    }
}

/// The punctuation tokens (`#punctuation`). `|` is a delimiter
/// (`#delimiters`), so it is `TokenKind::Bar`, not one of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Punct {
    Arrow,
    FatArrow,
    ColonColon,
    DotDot,
    Dot,
    Colon,
    Eq,
    At,
    Caret,
    Underscore,
}

impl Punct {
    pub const ALL: [Punct; 10] = [
        Punct::Arrow,
        Punct::FatArrow,
        Punct::ColonColon,
        Punct::DotDot,
        Punct::Dot,
        Punct::Colon,
        Punct::Eq,
        Punct::At,
        Punct::Caret,
        Punct::Underscore,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Punct::Arrow => "->",
            Punct::FatArrow => "=>",
            Punct::ColonColon => "::",
            Punct::DotDot => "..",
            Punct::Dot => ".",
            Punct::Colon => ":",
            Punct::Eq => "=",
            Punct::At => "@",
            Punct::Caret => "^",
            Punct::Underscore => "_",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    /// A name: `x`, `Employee`, `first_or`. The operators `+ - * / % == < >
    /// <= >=` are names too, bound to built-in functions (`#arithmetic`).
    Ident(String),
    Keyword(Keyword),
    Number(NumberLit),
    /// Digits directly after a `.`: always a list or array index, never part
    /// of a float (`#dot_index`).
    Index(u64),
    Bool(bool),
    Char(char),
    Str(String),
    Fancy(Vec<FancyPart>),
    Open(Delim),
    Close(Delim),
    Bar,
    Punct(Punct),
}

impl TokenKind {
    /// How a message names the token.
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Ident(name) => name.clone(),
            TokenKind::Keyword(k) => format!("the keyword {}", k.as_str()),
            TokenKind::Number(_) | TokenKind::Index(_) => "a number".into(),
            TokenKind::Bool(b) => b.to_string(),
            TokenKind::Char(_) => "a char".into(),
            TokenKind::Str(_) => "a string".into(),
            TokenKind::Fancy(_) => "a fancy string".into(),
            TokenKind::Open(d) => d.open().to_string(),
            TokenKind::Close(d) => d.close().to_string(),
            TokenKind::Bar => "|".into(),
            TokenKind::Punct(p) => p.as_str().into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    /// Whitespace or a comment, or the start of the file, comes directly
    /// before the token.
    pub space_before: bool,
}

/// The kinds of comment the compiler keeps (`#comment_syntax`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentKind {
    /// `;:` (`#doc_comment_syntax`).
    Doc,
    /// `;::` (`#doc_comment_syntax`, `#module_docs`).
    ModuleDoc,
    /// `;!` (`#lint_command_syntax`).
    Lint,
    /// `;!!` (`#lint_command_syntax`, `#module_lint_commands`).
    ModuleLint,
    /// Any other comment. Ignored, but kept until docs are attached, since
    /// an ordinary comment between a doc and its item breaks the doc
    /// (`#doc_above_declaration`).
    Plain,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comment {
    pub kind: CommentKind,
    /// The whole comment, from its first `;`.
    pub span: Span,
    /// The text after the marker (`;:`, `;::`, `;!` or `;!!`).
    pub text: String,
    /// The 0-based line it is on.
    pub line: u32,
    /// The 0-based column of its first `;`, in chars.
    pub column: u32,
    /// Code comes before it on its line.
    pub trailing: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_numbers() {
        let mut n = BigUint::zero();
        for _ in 0..21 {
            n.mul_add(10, 0);
            if n.is_zero() {
                n.mul_add(1, 1);
            }
        }
        // 10^20, too large for a u64
        assert_eq!(n.to_string(), "100000000000000000000");
        assert_eq!(n.to_u64(), None);
        assert_eq!(n.to_u128(), Some(100_000_000_000_000_000_000));
        assert_eq!(n.bits(), 67);
        let max = BigUint::from_u128(u128::MAX);
        assert_eq!(max.bits(), 128);
        let mut over = max.clone();
        over.mul_add(1, 1);
        assert_eq!(over.bits(), 129);
        assert_eq!(over.to_string(), "340282366920938463463374607431768211456");
    }
}
