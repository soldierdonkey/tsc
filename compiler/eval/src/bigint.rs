//! A whole number of any size, which holds the values of `u128`, `i128`,
//! `u256` and `i256` (`#fixed_size_integers`).
//!
//! Every operation is exact. The caller then checks the result against its
//! type's range (`#integer_overflow`) or wraps it around (`#wrap`). The
//! algorithms are the plainest ones: the numbers are short, and a
//! provisional interpreter need not be fast.

use std::cmp::Ordering;
use std::fmt;

/// A sign and a magnitude. Each number has one form, so `==` on the fields
/// is `==` on the numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigInt {
    /// Never set on zero.
    negative: bool,
    /// The magnitude: little-endian 32-bit limbs, with no zero limb at the
    /// top.
    limbs: Vec<u32>,
}

impl From<u128> for BigInt {
    fn from(n: u128) -> BigInt {
        BigInt::new(false, (0..4).map(|i| (n >> (32 * i)) as u32).collect())
    }
}

impl From<i128> for BigInt {
    fn from(n: i128) -> BigInt {
        BigInt {
            negative: n < 0,
            ..BigInt::from(n.unsigned_abs())
        }
    }
}

impl BigInt {
    /// The number with this sign and magnitude, in its one form. Every
    /// operation ends here.
    fn new(negative: bool, mut limbs: Vec<u32>) -> BigInt {
        trim(&mut limbs);
        BigInt {
            negative: negative && !limbs.is_empty(),
            limbs,
        }
    }

    fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    /// The number of bits of the magnitude: 0 for zero.
    pub fn bits(&self) -> u32 {
        match self.limbs.last() {
            None => 0,
            Some(top) => 32 * self.limbs.len() as u32 - top.leading_zeros(),
        }
    }

    /// The number of 0 bits below the lowest 1 bit: 0 for zero.
    fn trailing_zeros(&self) -> u32 {
        match self.limbs.iter().position(|&l| l != 0) {
            None => 0,
            Some(i) => 32 * i as u32 + self.limbs[i].trailing_zeros(),
        }
    }

    /// Whether an integer type of `bits` bits holds the number
    /// (`#fixed_size_integers`).
    pub fn fits(&self, bits: u32, signed: bool) -> bool {
        match (self.negative, signed) {
            (false, false) => self.bits() <= bits,
            (true, false) => false,
            (false, true) => self.bits() < bits,
            // the most negative value has a power of two as its magnitude
            (true, true) => {
                self.bits() < bits || (self.bits() == bits && self.trailing_zeros() == bits - 1)
            }
        }
    }

    pub fn to_i128(&self) -> Option<i128> {
        self.fits(128, true).then(|| self.low_i128())
    }

    /// The low 128 bits of the two's complement form.
    pub fn low_i128(&self) -> i128 {
        let limbs = self.twos(128);
        limbs
            .iter()
            .rev()
            .fold(0u128, |n, &l| (n << 32) | u128::from(l)) as i128
    }

    pub fn neg(&self) -> BigInt {
        BigInt::new(!self.negative, self.limbs.clone())
    }

    pub fn abs(&self) -> BigInt {
        BigInt::new(false, self.limbs.clone())
    }

    pub fn add(&self, other: &BigInt) -> BigInt {
        if self.negative == other.negative {
            return BigInt::new(self.negative, add_limbs(&self.limbs, &other.limbs));
        }
        // the signs differ: the larger magnitude gives the sign
        match cmp_limbs(&self.limbs, &other.limbs) {
            Ordering::Less => BigInt::new(other.negative, sub_limbs(&other.limbs, &self.limbs)),
            _ => BigInt::new(self.negative, sub_limbs(&self.limbs, &other.limbs)),
        }
    }

    pub fn sub(&self, other: &BigInt) -> BigInt {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &BigInt) -> BigInt {
        let mut out = vec![0u32; self.limbs.len() + other.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.limbs.iter().enumerate() {
                let v = u64::from(a) * u64::from(b) + u64::from(out[i + j]) + carry;
                out[i + j] = v as u32;
                carry = v >> 32;
            }
            out[i + other.limbs.len()] = carry as u32;
        }
        BigInt::new(self.negative != other.negative, out)
    }

    /// The quotient, rounded toward zero, and the remainder, with the sign
    /// of `self` (`#integer_division`). None when `d` is zero.
    pub fn div_rem(&self, d: &BigInt) -> Option<(BigInt, BigInt)> {
        if d.is_zero() {
            return None;
        }
        // long division, one bit of self at a time, from the top
        let mut quotient = vec![0u32; self.limbs.len()];
        let mut rem: Vec<u32> = Vec::new();
        for i in (0..self.bits()).rev() {
            let (limb, bit) = ((i / 32) as usize, i % 32);
            rem = shl_limbs(&rem, 1);
            if (self.limbs[limb] >> bit) & 1 == 1 {
                rem = add_limbs(&rem, &[1]);
            }
            trim(&mut rem);
            if cmp_limbs(&rem, &d.limbs) != Ordering::Less {
                rem = sub_limbs(&rem, &d.limbs);
                trim(&mut rem);
                quotient[limb] |= 1 << bit;
            }
        }
        Some((
            BigInt::new(self.negative != d.negative, quotient),
            BigInt::new(self.negative, rem),
        ))
    }

    /// `self` to the power `e`, by squaring (`#pow`). None once the result
    /// needs more than `bits` bits, so that a large exponent costs little.
    pub fn pow(&self, mut e: u32, bits: u32) -> Option<BigInt> {
        let small = |n: BigInt| (n.bits() <= bits).then_some(n);
        let mut base = self.clone();
        let mut acc = BigInt::from(1u128);
        loop {
            if e & 1 == 1 {
                acc = small(acc.mul(&base))?;
            }
            e >>= 1;
            if e == 0 {
                return Some(acc);
            }
            // a later factor holds this square, so a square that is too
            // large means a result that is too large
            base = small(base.mul(&base))?;
        }
    }

    /// `self * 2^n`.
    pub fn shl(&self, n: u32) -> BigInt {
        BigInt::new(self.negative, shl_limbs(&self.limbs, n))
    }

    /// `self / 2^n`, rounded down (`#shr_sign`).
    pub fn shr(&self, n: u32) -> BigInt {
        let mut limbs = shr_limbs(&self.limbs, n);
        if self.negative && self.trailing_zeros() < n {
            // a 1 bit was dropped, so down is away from zero
            limbs = add_limbs(&limbs, &[1]);
        }
        BigInt::new(self.negative, limbs)
    }

    /// The number wrapped around to an integer type of `bits` bits, a
    /// multiple of 32 (`#wrap`, `#shl_drops_bits`).
    pub fn wrap(&self, bits: u32, signed: bool) -> BigInt {
        BigInt::from_twos(self.twos(bits), signed)
    }

    /// A bitwise operation of a type of `bits` bits, a multiple of 32, on
    /// the two's complement forms (`#bitwise_types`), 32 bits at a time.
    pub fn bit_op(
        &self,
        other: &BigInt,
        bits: u32,
        signed: bool,
        f: impl Fn(u32, u32) -> u32,
    ) -> BigInt {
        let (a, b) = (self.twos(bits), other.twos(bits));
        BigInt::from_twos(a.iter().zip(&b).map(|(&a, &b)| f(a, b)).collect(), signed)
    }

    /// The low `bits` bits of the two's complement form.
    fn twos(&self, bits: u32) -> Vec<u32> {
        debug_assert!(bits.is_multiple_of(32));
        let mut limbs = self.limbs.clone();
        limbs.resize((bits / 32) as usize, 0);
        if self.negative {
            negate_twos(&mut limbs);
        }
        limbs
    }

    /// The number that a two's complement form stands for, whose top bit is
    /// the sign when `signed`.
    fn from_twos(mut limbs: Vec<u32>, signed: bool) -> BigInt {
        let negative = signed && limbs.last().is_some_and(|top| top >> 31 == 1);
        if negative {
            negate_twos(&mut limbs);
        }
        BigInt::new(negative, limbs)
    }

    /// Reads digits in `radix`, with no sign and no `_`. None when the
    /// number needs more than `max_bits` bits, or a character is not a
    /// digit.
    pub fn from_digits(text: &str, radix: u32, max_bits: u32) -> Option<BigInt> {
        let mut n = BigInt::new(false, Vec::new());
        for c in text.chars() {
            let mut carry = u64::from(c.to_digit(radix)?);
            for limb in &mut n.limbs {
                let v = u64::from(*limb) * u64::from(radix) + carry;
                *limb = v as u32;
                carry = v >> 32;
            }
            if carry > 0 {
                n.limbs.push(carry as u32);
            }
            if n.bits() > max_bits {
                return None;
            }
        }
        Some(n)
    }

    /// The number as an f64, when an f64 holds it exactly (`#try_as`).
    pub fn to_f64(&self) -> Option<f64> {
        self.to_float(53, 1024)
    }

    /// The number as an f32, when an f32 holds it exactly (`#try_as`).
    pub fn to_f32(&self) -> Option<f32> {
        // every f32 is an f64, so the cast is exact
        self.to_float(24, 128).map(|x| x as f32)
    }

    /// The number as an f64, when it has at most `precision` significant
    /// bits and is below 2^`max_bits`.
    fn to_float(&self, precision: u32, max_bits: u32) -> Option<f64> {
        let zeros = self.trailing_zeros();
        if self.bits() - zeros > precision || self.bits() > max_bits {
            return None;
        }
        let digits = shr_limbs(&self.limbs, zeros)
            .iter()
            .rev()
            .fold(0u64, |n, &l| (n << 32) | u64::from(l));
        // 2^zeros, written as the exponent of an f64
        let scale = f64::from_bits(u64::from(zeros + 1023) << 52);
        let x = digits as f64 * scale;
        Some(if self.negative { -x } else { x })
    }

    /// The value of a float that is a whole number (`#try_as`), None for
    /// any other. -0.0 is 0.
    pub fn from_f64(x: f64) -> Option<BigInt> {
        if !x.is_finite() || x.trunc() != x {
            return None;
        }
        let exponent = ((x.to_bits() >> 52) & 0x7ff) as i32 - 1023;
        if exponent < 0 {
            // below 1, and whole
            return Some(BigInt::from(0u128));
        }
        // the digits are a whole number of 2^-52
        let digits = (x.to_bits() & ((1 << 52) - 1)) | (1 << 52);
        let n = BigInt::from(u128::from(digits))
            .shl(exponent as u32)
            .shr(52);
        Some(if x < 0.0 { n.neg() } else { n })
    }
}

impl Ord for BigInt {
    fn cmp(&self, other: &BigInt) -> Ordering {
        match (self.negative, other.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => cmp_limbs(&self.limbs, &other.limbs),
            (true, true) => cmp_limbs(&other.limbs, &self.limbs),
        }
    }
}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &BigInt) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The number in decimal (`#number_text`).
impl fmt::Display for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // repeated division by 10^9 gives nine digits at a time, the last
        // ones first
        let mut limbs = self.limbs.clone();
        let mut chunks = Vec::new();
        while !limbs.is_empty() {
            let mut rem = 0u64;
            for limb in limbs.iter_mut().rev() {
                let v = (rem << 32) | u64::from(*limb);
                *limb = (v / 1_000_000_000) as u32;
                rem = v % 1_000_000_000;
            }
            trim(&mut limbs);
            chunks.push(rem);
        }
        if self.negative {
            f.write_str("-")?;
        }
        write!(f, "{}", chunks.pop().unwrap_or(0))?;
        for chunk in chunks.iter().rev() {
            write!(f, "{chunk:09}")?;
        }
        Ok(())
    }
}

/// Removes the zero limbs at the top.
fn trim(limbs: &mut Vec<u32>) {
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
}

/// Compares two magnitudes, neither with a zero limb at the top.
fn cmp_limbs(a: &[u32], b: &[u32]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add_limbs(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut carry = 0u64;
    for i in 0..a.len().max(b.len()) {
        let limb = |x: &[u32]| u64::from(x.get(i).copied().unwrap_or(0));
        let v = limb(a) + limb(b) + carry;
        out.push(v as u32);
        carry = v >> 32;
    }
    out.push(carry as u32);
    out
}

/// `a - b`, where `a >= b`.
fn sub_limbs(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut borrow = false;
    for (i, &x) in a.iter().enumerate() {
        let (v, under) = x.overflowing_sub(b.get(i).copied().unwrap_or(0));
        let (v, under_again) = v.overflowing_sub(u32::from(borrow));
        out.push(v);
        borrow = under || under_again;
    }
    debug_assert!(!borrow);
    out
}

fn shl_limbs(limbs: &[u32], n: u32) -> Vec<u32> {
    let mut out = vec![0; (n / 32) as usize];
    let mut carry = 0u64;
    for &limb in limbs {
        let v = (u64::from(limb) << (n % 32)) | carry;
        out.push(v as u32);
        carry = v >> 32;
    }
    out.push(carry as u32);
    out
}

/// The dropped bits are lost.
fn shr_limbs(limbs: &[u32], n: u32) -> Vec<u32> {
    let kept = limbs.get((n / 32) as usize..).unwrap_or(&[]);
    (0..kept.len())
        .map(|i| {
            let above = u64::from(kept.get(i + 1).copied().unwrap_or(0));
            (((above << 32) | u64::from(kept[i])) >> (n % 32)) as u32
        })
        .collect()
}

/// Negates a number in two's complement form: every bit inverted, plus 1.
fn negate_twos(limbs: &mut [u32]) {
    let mut carry = true;
    for limb in limbs {
        (*limb, carry) = (!*limb).overflowing_add(u32::from(carry));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(text: &str) -> BigInt {
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let n = BigInt::from_digits(digits, 10, 1024).unwrap();
        if negative { n.neg() } else { n }
    }

    /// 2^n.
    fn two(n: u32) -> BigInt {
        BigInt::from(1u128).shl(n)
    }

    fn zero() -> BigInt {
        BigInt::from(0u128)
    }

    /// The numbers beside each power of two where a limb or a type ends,
    /// with both signs.
    fn edges() -> Vec<BigInt> {
        let one = BigInt::from(1u128);
        let mut out = vec![zero()];
        for n in [0, 1, 31, 32, 63, 64, 95, 96, 127, 128, 255, 256] {
            for x in [two(n).sub(&one), two(n), two(n).add(&one)] {
                out.push(x.neg());
                out.push(x);
            }
        }
        out
    }

    #[test]
    fn arithmetic_laws_at_the_edges() {
        // #integer_division: a = q * b + r, r smaller than b, with a's sign
        for a in &edges() {
            for b in &edges() {
                assert_eq!(a.add(b).sub(b), *a, "{a} + {b}");
                assert_eq!(a.mul(b), b.mul(a), "{a} * {b}");
                let sign = match a.cmp(b) {
                    Ordering::Less => a.sub(b).negative,
                    Ordering::Equal => a.sub(b).is_zero(),
                    Ordering::Greater => b.sub(a).negative,
                };
                assert!(sign, "{a} against {b}");
                let Some((q, r)) = a.div_rem(b) else {
                    assert!(b.is_zero());
                    continue;
                };
                assert_eq!(q.mul(b).add(&r), *a, "{a} / {b}");
                assert!(r.abs() < b.abs(), "{a} % {b}");
                assert!(r.is_zero() || r.negative == a.negative, "{a} % {b}");
            }
        }
    }

    #[test]
    fn agrees_with_the_hosts_integers() {
        let mut values = vec![0, 1, -1, 7, -7, i128::MAX, i128::MIN, i128::MAX - 1];
        for n in [31, 32, 63, 64, 95, 96, 126] {
            for x in [(1 << n) - 1, 1 << n, (1 << n) + 1] {
                values.extend([x, -x]);
            }
        }
        // the low bits of a multiplicative sequence
        let mut x: i128 = 0x2545_f491_4f6c_dd1d_9e37_79b9_7f4a_7c15;
        for n in 0..40 {
            x = x.wrapping_mul(0x5851_f42d_4c95_7f2d_1405_7b7e_f767_814f);
            values.push(x >> (3 * n));
        }
        let big = |n: i128| BigInt::from(n);
        for &a in &values {
            let (x, u) = (big(a), a as u128);
            assert_eq!(x.to_string(), a.to_string());
            assert_eq!(x.to_i128(), Some(a));
            assert_eq!(x.low_i128(), a);
            assert_eq!(BigInt::from(u).to_string(), u.to_string());
            assert_eq!(BigInt::from(u).wrap(128, true), x);
            assert_eq!(x.wrap(128, false), BigInt::from(u));
            assert_eq!(x.bit_op(&x, 128, true, |a, _| !a), big(!a));
            for n in 0..128 {
                assert_eq!(x.shr(n), big(a >> n), "{a} >> {n}");
                assert_eq!(BigInt::from(u).shr(n), BigInt::from(u >> n), "{u} >> {n}");
                assert_eq!(x.shl(n).wrap(128, true), big(a << n), "{a} << {n}");
            }
            for &b in &values {
                let y = big(b);
                assert_eq!(x.cmp(&y), a.cmp(&b));
                assert_eq!(x.add(&y).to_i128(), a.checked_add(b), "{a} + {b}");
                assert_eq!(x.sub(&y).to_i128(), a.checked_sub(b), "{a} - {b}");
                assert_eq!(x.mul(&y).to_i128(), a.checked_mul(b), "{a} * {b}");
                let low = |n: BigInt| n.wrap(128, true).to_i128().unwrap();
                assert_eq!(low(x.add(&y)), a.wrapping_add(b), "{a} + {b}");
                assert_eq!(low(x.mul(&y)), a.wrapping_mul(b), "{a} * {b}");
                if b != 0 {
                    let (q, r) = x.div_rem(&y).unwrap();
                    assert_eq!(q.to_i128(), a.checked_div(b), "{a} / {b}");
                    assert_eq!(r, big(a.wrapping_rem(b)), "{a} % {b}");
                }
                assert_eq!(x.bit_op(&y, 128, true, |a, b| a & b), big(a & b));
                assert_eq!(x.bit_op(&y, 128, true, |a, b| a | b), big(a | b));
                assert_eq!(x.bit_op(&y, 128, true, |a, b| a ^ b), big(a ^ b));
            }
        }
    }

    #[test]
    fn zero_has_one_form() {
        let one = BigInt::from(1u128);
        assert_eq!(zero().neg(), zero());
        assert_eq!(one.neg().add(&one), zero());
        assert_eq!(one.neg().mul(&zero()), zero());
        assert_eq!(one.neg().div_rem(&one).unwrap().1, zero());
        assert_eq!(one.neg().div_rem(&two(40)).unwrap().0, zero());
        assert_eq!(two(128).neg().wrap(128, true), zero());
        assert_eq!(zero().to_string(), "0");
    }

    #[test]
    fn ranges() {
        // #fixed_size_integers
        let one = BigInt::from(1u128);
        for bits in [128, 256] {
            assert!(two(bits).sub(&one).fits(bits, false));
            assert!(!two(bits).fits(bits, false));
            assert!(zero().fits(bits, false));
            assert!(!one.neg().fits(bits, false));
            assert!(two(bits - 1).sub(&one).fits(bits, true));
            assert!(!two(bits - 1).fits(bits, true));
            assert!(two(bits - 1).neg().fits(bits, true));
            assert!(!two(bits - 1).add(&one).neg().fits(bits, true));
        }
    }

    #[test]
    fn text() {
        // #number_text
        for x in edges() {
            assert_eq!(big(&x.to_string()), x);
        }
        assert_eq!(
            two(256).to_string(),
            "115792089237316195423570985008687907853269984665640564039457584007913129639936"
        );
        // the zeros inside are written too
        let ten_40 = format!("1{}", "0".repeat(40));
        assert_eq!(big(&ten_40).to_string(), ten_40);
        assert_eq!(
            BigInt::from_digits("fF", 16, 8),
            Some(BigInt::from(255u128))
        );
        assert_eq!(BigInt::from_digits("17", 8, 8), Some(BigInt::from(15u128)));
        assert_eq!(BigInt::from_digits("101", 2, 8), Some(BigInt::from(5u128)));
        assert_eq!(BigInt::from_digits("12", 2, 8), None);
        let max = "f".repeat(64);
        assert_eq!(
            BigInt::from_digits(&max, 16, 256),
            Some(two(256).sub(&BigInt::from(1u128)))
        );
        assert_eq!(BigInt::from_digits(&format!("1{max}"), 16, 256), None);
        assert_eq!(BigInt::from_digits(&"9".repeat(1_000_000), 10, 256), None);
    }

    #[test]
    fn shr_rounds_down() {
        // #shr_sign
        assert_eq!(BigInt::from(-7i128).shr(1), BigInt::from(-4i128));
        assert_eq!(two(255).neg().shr(255), BigInt::from(-1i128));
        assert_eq!(two(255).neg().shr(300), BigInt::from(-1i128));
        assert_eq!(two(255).shr(300), zero());
        let x = two(200).add(&BigInt::from(1u128)).neg();
        assert_eq!(
            x.shr(64).to_string(),
            "-87112285931760246646623899502532662132737"
        );
        assert_eq!(
            x.div_rem(&two(64)).unwrap().0.to_string(),
            "-87112285931760246646623899502532662132736"
        );
    }

    #[test]
    fn pow_stops_early() {
        // #pow
        let three = BigInt::from(3u128);
        assert_eq!(
            three.pow(161, 256).unwrap().to_string(),
            "65542350158517637872691969508970705427701150314738255642438471845988797065603"
        );
        assert_eq!(three.pow(162, 256), None);
        assert_eq!(BigInt::from(-2i128).pow(255, 256), Some(two(255).neg()));
        assert_eq!(two(1).pow(u32::MAX, 256), None);
        let one = BigInt::from(1u128);
        assert_eq!(one.pow(u32::MAX, 256), Some(one.clone()));
        assert_eq!(one.neg().pow(u32::MAX, 256), Some(one.neg()));
        assert_eq!(zero().pow(0, 256), Some(one));
        assert_eq!(zero().pow(u32::MAX, 256), Some(zero()));
    }

    #[test]
    fn floats_are_exact_or_none() {
        // #try_as
        let one = BigInt::from(1u128);
        assert_eq!(two(53).to_f64(), Some(9007199254740992.0));
        assert_eq!(two(53).add(&one).to_f64(), None);
        assert_eq!(two(24).to_f32(), Some(16777216.0));
        assert_eq!(two(24).add(&one).to_f32(), None);
        assert_eq!(two(127).to_f32(), Some(2f32.powi(127)));
        assert_eq!(two(128).to_f32(), None);
        assert_eq!(two(1023).to_f64(), Some(2f64.powi(1023)));
        assert_eq!(two(1024).to_f64(), None);
        assert_eq!(zero().to_f64().map(f64::to_bits), Some(0));
        assert_eq!(BigInt::from(-5i128).to_f64(), Some(-5.0));
        for x in [0.5, 1.5, -0.1, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            assert_eq!(BigInt::from_f64(x), None, "{x}");
        }
        assert_eq!(BigInt::from_f64(-0.0), Some(zero()));
        assert_eq!(
            BigInt::from_f64(1e40).unwrap().to_string(),
            "10000000000000000303786028427003666890752"
        );
        for x in [1.0, -1.0, 3.0, 4503599627370497.0, -1e22, 1e300, f64::MAX] {
            assert_eq!(BigInt::from_f64(x).and_then(|n| n.to_f64()), Some(x));
        }
    }
}
