//! The numerical types at run time: their ranges, the text of a number
//! (`#number_text`, `#float_text`) and reading one (`#parse`).

use syntax::token::NumType;

use crate::bigint::BigInt;
use crate::interp::bug;

/// How the interpreter holds a numerical type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Num {
    /// An integer type of up to 64 bits, held as an i128 between `min` and
    /// `max` (`Value::Int`).
    Int {
        bits: u32,
        signed: bool,
    },
    /// u128, i128, u256 or i256, held as a BigInt (`Value::Big`), however
    /// small the value.
    Big {
        bits: u32,
        signed: bool,
    },
    F32,
    F64,
}

impl Num {
    /// The interpreter's form of a type, or None for a big or wide type it
    /// does not run yet: ubig, ibig, f128 and f256 (Big and wide numbers, in
    /// compiler/README.md).
    ///
    /// Temporary choice: usize and isize are 64 bits (`#size_types`; Size
    /// types, in compiler/README.md).
    pub fn of(t: NumType) -> Option<Num> {
        use NumType::*;
        let int = |bits, signed| Some(Num::Int { bits, signed });
        let big = |bits, signed| Some(Num::Big { bits, signed });
        match t {
            U8 => int(8, false),
            U16 => int(16, false),
            U32 => int(32, false),
            U64 | Usize => int(64, false),
            I8 => int(8, true),
            I16 => int(16, true),
            I32 => int(32, true),
            I64 | Isize => int(64, true),
            U128 => big(128, false),
            U256 => big(256, false),
            I128 => big(128, true),
            I256 => big(256, true),
            F32 => Some(Num::F32),
            F64 => Some(Num::F64),
            Ubig | Ibig | F128 | F256 => None,
        }
    }

    /// The bits of a type held as an i128, and whether it is signed.
    fn int(self) -> (u32, bool) {
        match self {
            Num::Int { bits, signed } => (bits, signed),
            _ => bug("a value held as an i128 is of another type"),
        }
    }

    pub fn min(self) -> i128 {
        match self.int() {
            (bits, true) => -(1i128 << (bits - 1)),
            (_, false) => 0,
        }
    }

    pub fn max(self) -> i128 {
        match self.int() {
            (bits, true) => (1i128 << (bits - 1)) - 1,
            (bits, false) => (1i128 << bits) - 1,
        }
    }

    pub fn fits(self, n: i128) -> bool {
        self.min() <= n && n <= self.max()
    }

    /// `n` wrapped around to this integer type (`#wrap`, `#shl_drops_bits`).
    pub fn wrap(self, n: i128) -> i128 {
        let (bits, signed) = self.int();
        let m = (n as u128) & ((1u128 << bits) - 1);
        if signed && (m >> (bits - 1)) & 1 == 1 {
            m as i128 - (1i128 << bits)
        } else {
            m as i128
        }
    }
}

/// The text of a float (`#float_text`): the shortest digits that read back
/// as the same value, written plain from 0.0001 up to below 1e16, as in
/// 100000.0, and with an exponent outside that range, as in 1e-05 and
/// 1e+16. `sci` is the value in Rust's `{:e}` form, which has the shortest
/// digits for the value's own type.
fn float_text(sci: &str, nan: bool, inf: Option<bool>) -> String {
    if nan {
        return "nan".into();
    }
    if let Some(negative) = inf {
        return if negative { "-inf" } else { "inf" }.into();
    }
    let (negative, sci) = match sci.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, sci),
    };
    let (mantissa, exp) = sci.split_once('e').unwrap_or((sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if (-4..16).contains(&exp) {
        if exp >= 0 {
            let int_len = exp as usize + 1;
            if digits.len() <= int_len {
                out.push_str(&digits);
                out.extend(std::iter::repeat_n('0', int_len - digits.len()));
                out.push_str(".0");
            } else {
                out.push_str(&digits[..int_len]);
                out.push('.');
                out.push_str(&digits[int_len..]);
            }
        } else {
            out.push_str("0.");
            out.extend(std::iter::repeat_n('0', (-exp - 1) as usize));
            out.push_str(&digits);
        }
    } else {
        out.push_str(mantissa);
        out.push('e');
        out.push(if exp < 0 { '-' } else { '+' });
        out.push_str(&format!("{:02}", exp.abs()));
    }
    out
}

pub fn f64_text(x: f64) -> String {
    let inf = x.is_infinite().then_some(x < 0.0);
    float_text(&format!("{x:e}"), x.is_nan(), inf)
}

pub fn f32_text(x: f32) -> String {
    let inf = x.is_infinite().then_some(x < 0.0);
    float_text(&format!("{x:e}"), x.is_nan(), inf)
}

/// Why a string is not a value of a type (`#parse_error`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseFail {
    Empty,
    /// The character at this position, counted in characters from 0,
    /// cannot be read there. Where the string ends too early, the position
    /// is its length.
    Invalid(usize),
    OutOfRange,
}

/// Reads a run of digits in `radix`, each _ between two digits
/// (`#digit_separator`), from `i`. Returns the digits and where the run
/// ended, or where a _ broke the rule.
fn digits(s: &[char], mut i: usize, radix: u32) -> Result<(String, usize), usize> {
    let mut out = String::new();
    if !s.get(i).is_some_and(|c| c.is_digit(radix)) {
        return Err(i);
    }
    while i < s.len() {
        let c = s[i];
        if c.is_digit(radix) {
            out.push(c);
            i += 1;
        } else if c == '_' {
            if !s.get(i + 1).is_some_and(|c| c.is_digit(radix)) {
                return Err(i);
            }
            i += 1;
        } else {
            break;
        }
    }
    Ok((out, i))
}

/// Reads an integer in the literal syntax, without a suffix (`#parse`,
/// `#decimal_integer`, `#radix_integer`): whether it is negative, its digits
/// with no _, and their radix.
fn int_syntax(text: &str) -> Result<(bool, String, u32), ParseFail> {
    let s: Vec<char> = text.chars().collect();
    if s.is_empty() {
        return Err(ParseFail::Empty);
    }
    let mut i = 0;
    let negative = s[0] == '-';
    if negative {
        i += 1;
    }
    let mut radix = 10;
    if s.get(i) == Some(&'0') {
        radix = match s.get(i + 1) {
            Some('x') => 16,
            Some('o') => 8,
            Some('b') => 2,
            _ => 10,
        };
        if radix != 10 {
            i += 2;
        }
    }
    let (ds, end) = digits(&s, i, radix).map_err(ParseFail::Invalid)?;
    if end < s.len() {
        return Err(ParseFail::Invalid(end));
    }
    Ok((negative, ds, radix))
}

/// Reads an integer of `t`, a type of up to 64 bits (`#parse`).
pub fn parse_int(text: &str, t: Num) -> Result<i128, ParseFail> {
    let (negative, ds, radix) = int_syntax(text)?;
    let magnitude = u128::from_str_radix(&ds, radix).map_err(|_| ParseFail::OutOfRange)?;
    let n = i128::try_from(magnitude).map_err(|_| ParseFail::OutOfRange)?;
    let n = if negative { -n } else { n };
    if t.fits(n) {
        Ok(n)
    } else {
        Err(ParseFail::OutOfRange)
    }
}

/// Reads an integer of a type of 128 or 256 bits (`#parse`).
pub fn parse_big(text: &str, bits: u32, signed: bool) -> Result<BigInt, ParseFail> {
    let (negative, ds, radix) = int_syntax(text)?;
    let n = BigInt::from_digits(&ds, radix, bits).ok_or(ParseFail::OutOfRange)?;
    let n = if negative { n.neg() } else { n };
    if n.fits(bits, signed) {
        Ok(n)
    } else {
        Err(ParseFail::OutOfRange)
    }
}

/// Checks that `text` is a float in the literal syntax, without a suffix
/// (`#parse`, `#float_literal`, `#exponent`), and returns it with no _.
/// `inf`, `-inf` and `nan` are read too.
///
/// Temporary choice: a decimal integer with no . and no exponent, such as
/// 5, reads as a float too, as 5_f64 would (`#open_float_from_integer`).
fn float_syntax(text: &str) -> Result<String, ParseFail> {
    let s: Vec<char> = text.chars().collect();
    if s.is_empty() {
        return Err(ParseFail::Empty);
    }
    if matches!(text, "inf" | "-inf" | "nan") {
        return Ok(text.to_string());
    }
    let mut out = String::new();
    let mut i = 0;
    if s[0] == '-' {
        out.push('-');
        i += 1;
    }
    let (int, end) = digits(&s, i, 10).map_err(ParseFail::Invalid)?;
    out.push_str(&int);
    i = end;
    if s.get(i) == Some(&'.') {
        let (frac, end) = digits(&s, i + 1, 10).map_err(ParseFail::Invalid)?;
        out.push('.');
        out.push_str(&frac);
        i = end;
    }
    if s.get(i) == Some(&'e') {
        out.push('e');
        i += 1;
        if let Some(sign @ ('+' | '-')) = s.get(i) {
            out.push(*sign);
            i += 1;
        }
        let (exp, end) = digits(&s, i, 10).map_err(ParseFail::Invalid)?;
        out.push_str(&exp);
        i = end;
    }
    if i < s.len() {
        return Err(ParseFail::Invalid(i));
    }
    Ok(out)
}

/// Reads an f64 (`#parse`). A finite text too large for the type is out of
/// range (`#literal_fits_type`).
pub fn parse_f64(text: &str) -> Result<f64, ParseFail> {
    let clean = float_syntax(text)?;
    let x: f64 = clean.parse().map_err(|_| ParseFail::Invalid(0))?;
    if x.is_infinite() && !clean.ends_with("inf") {
        return Err(ParseFail::OutOfRange);
    }
    Ok(x)
}

pub fn parse_f32(text: &str) -> Result<f32, ParseFail> {
    let clean = float_syntax(text)?;
    let x: f32 = clean.parse().map_err(|_| ParseFail::Invalid(0))?;
    if x.is_infinite() && !clean.ends_with("inf") {
        return Err(ParseFail::OutOfRange);
    }
    Ok(x)
}

/// Reads true or false (`#parse`). The position is the first character
/// that neither word can have there.
pub fn parse_bool(text: &str) -> Result<bool, ParseFail> {
    match text {
        "" => Err(ParseFail::Empty),
        "true" => Ok(true),
        "false" => Ok(false),
        _ => {
            let s: Vec<char> = text.chars().collect();
            let at = ["true", "false"]
                .iter()
                .map(|w| {
                    s.iter()
                        .zip(w.chars())
                        .take_while(|(a, b)| **a == *b)
                        .count()
                })
                .max()
                .unwrap_or(0);
            Err(ParseFail::Invalid(at))
        }
    }
}

/// Reads exactly one character, raw (`#parse`).
pub fn parse_char(text: &str) -> Result<char, ParseFail> {
    let mut cs = text.chars();
    match (cs.next(), cs.next()) {
        (None, _) => Err(ParseFail::Empty),
        (Some(c), None) => Ok(c),
        (Some(_), Some(_)) => Err(ParseFail::Invalid(1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_text_cases() {
        // #float_text
        assert_eq!(f64_text(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(f64_text(100000.0), "100000.0");
        assert_eq!(f64_text(0.0001), "0.0001");
        assert_eq!(f64_text(0.00001), "1e-05");
        assert_eq!(f64_text(1e16), "1e+16");
        assert_eq!(f64_text(9999999999999998.0), "9999999999999998.0");
        assert_eq!(f64_text(1.5e300), "1.5e+300");
        assert_eq!(f64_text(2.5e-3), "0.0025");
        assert_eq!(f64_text(0.0), "0.0");
        assert_eq!(f64_text(-0.0), "-0.0");
        assert_eq!(f64_text(f64::INFINITY), "inf");
        assert_eq!(f64_text(f64::NEG_INFINITY), "-inf");
        assert_eq!(f64_text(f64::NAN), "nan");
        assert_eq!(f64_text(3.5), "3.5");
        assert_eq!(f64_text(-1.5), "-1.5");
        assert_eq!(f64_text(std::f64::consts::SQRT_2), "1.4142135623730951");
        // the shortest digits for an f32, not for its f64 value
        assert_eq!(f32_text(0.1), "0.1");
        assert_eq!(f32_text(1e20), "1e+20");
    }

    #[test]
    fn integers_read_in_the_literal_syntax() {
        // #parse, #parse_error
        let u32t = Num::of(NumType::U32).unwrap();
        let u8t = Num::of(NumType::U8).unwrap();
        let i8t = Num::of(NumType::I8).unwrap();
        assert_eq!(parse_int("42", u32t), Ok(42));
        assert_eq!(parse_int("forty-two", u32t), Err(ParseFail::Invalid(0)));
        assert_eq!(parse_int("4x", u32t), Err(ParseFail::Invalid(1)));
        assert_eq!(parse_int("", u32t), Err(ParseFail::Empty));
        assert_eq!(parse_int("300", u8t), Err(ParseFail::OutOfRange));
        assert_eq!(parse_int("-1", u32t), Err(ParseFail::OutOfRange));
        assert_eq!(parse_int("5_u8", u8t), Err(ParseFail::Invalid(1)));
        assert_eq!(parse_int(" 5", u32t), Err(ParseFail::Invalid(0)));
        assert_eq!(parse_int("+5", u32t), Err(ParseFail::Invalid(0)));
        assert_eq!(parse_int("1_000", u32t), Ok(1000));
        assert_eq!(parse_int("1__000", u32t), Err(ParseFail::Invalid(1)));
        assert_eq!(parse_int("0xFF", u32t), Ok(255));
        assert_eq!(parse_int("0o17", u32t), Ok(15));
        assert_eq!(parse_int("0b1010", u32t), Ok(10));
        assert_eq!(parse_int("-0x80", i8t), Ok(-128));
        assert_eq!(parse_int("2.5", u32t), Err(ParseFail::Invalid(1)));
        assert_eq!(parse_int("-", i8t), Err(ParseFail::Invalid(1)));
        assert_eq!(
            parse_int("99999999999999999999999999999999999999999", u32t),
            Err(ParseFail::OutOfRange)
        );
    }

    #[test]
    fn wide_integers_read_in_the_literal_syntax() {
        // #parse, #parse_error
        let u = |text: &str| parse_big(text, 128, false).map(|n| n.to_string());
        let i = |text: &str| parse_big(text, 128, true).map(|n| n.to_string());
        assert_eq!(u("1_000").as_deref(), Ok("1000"));
        assert_eq!(u("-0").as_deref(), Ok("0"));
        assert_eq!(u("-1"), Err(ParseFail::OutOfRange));
        assert_eq!(u(""), Err(ParseFail::Empty));
        assert_eq!(u("5_u128"), Err(ParseFail::Invalid(1)));
        let max = u128::MAX.to_string();
        assert_eq!(u(&max), Ok(max.clone()));
        assert_eq!(i(&max), Err(ParseFail::OutOfRange));
        assert_eq!(
            u("340282366920938463463374607431768211456"),
            Err(ParseFail::OutOfRange)
        );
        let hex = format!("-0x8{}", "0".repeat(31));
        assert_eq!(i(&hex), Ok(i128::MIN.to_string()));
        assert_eq!(i(&hex[1..]), Err(ParseFail::OutOfRange));
    }

    #[test]
    fn only_the_unbounded_types_and_the_widest_floats_have_no_form() {
        // Big and wide numbers, in compiler/README.md
        use NumType::*;
        let big = |bits, signed| Some(Num::Big { bits, signed });
        assert_eq!(Num::of(U128), big(128, false));
        assert_eq!(Num::of(I128), big(128, true));
        assert_eq!(Num::of(U256), big(256, false));
        assert_eq!(Num::of(I256), big(256, true));
        for t in [Ubig, Ibig, F128, F256] {
            assert_eq!(Num::of(t), None);
        }
    }

    #[test]
    fn floats_read_in_the_literal_syntax() {
        // #parse
        assert_eq!(parse_f64("1e-05"), Ok(1e-5));
        assert_eq!(parse_f64("-inf"), Ok(f64::NEG_INFINITY));
        assert!(parse_f64("nan").unwrap().is_nan());
        assert_eq!(parse_f64("2.5e-3"), Ok(0.0025));
        assert_eq!(parse_f64("1e+3"), Ok(1000.0));
        assert_eq!(parse_f64("1_000.5"), Ok(1000.5));
        assert_eq!(parse_f64("5"), Ok(5.0));
        assert_eq!(parse_f64("5."), Err(ParseFail::Invalid(2)));
        assert_eq!(parse_f64(".5"), Err(ParseFail::Invalid(0)));
        assert_eq!(parse_f64("1E5"), Err(ParseFail::Invalid(1)));
        assert_eq!(parse_f64("1e400"), Err(ParseFail::OutOfRange));
        assert_eq!(parse_f32("1e39"), Err(ParseFail::OutOfRange));
        assert_eq!(parse_f64(""), Err(ParseFail::Empty));
        // what to_string writes reads back
        for x in [0.1, -0.0, 1e-5, 1e16, 123.456, f64::INFINITY] {
            assert_eq!(parse_f64(&f64_text(x)).unwrap().to_bits(), x.to_bits());
        }
    }

    #[test]
    fn bools_and_chars() {
        // #parse
        assert_eq!(parse_bool("true"), Ok(true));
        assert_eq!(parse_bool("false"), Ok(false));
        assert_eq!(parse_bool("x"), Err(ParseFail::Invalid(0)));
        assert_eq!(parse_bool("tru"), Err(ParseFail::Invalid(3)));
        assert_eq!(parse_bool("truex"), Err(ParseFail::Invalid(4)));
        assert_eq!(parse_char("c"), Ok('c'));
        assert_eq!(parse_char("ab"), Err(ParseFail::Invalid(1)));
        assert_eq!(parse_char(""), Err(ParseFail::Empty));
    }

    #[test]
    fn wrapping() {
        // #wrap, #shl_drops_bits
        let u8t = Num::of(NumType::U8).unwrap();
        let i8t = Num::of(NumType::I8).unwrap();
        assert_eq!(u8t.wrap(300), 44);
        assert_eq!(u8t.wrap(-1), 255);
        assert_eq!(i8t.wrap(128), -128);
        assert_eq!(i8t.wrap(200 << 1), -112);
        let u64t = Num::of(NumType::Usize).unwrap();
        assert_eq!(u64t.wrap(-1), u64::MAX as i128);
    }
}
