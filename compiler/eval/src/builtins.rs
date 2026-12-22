//! How each built-in runs (`#builtins`): the built-in functions that are
//! not trait methods, the special forms, and the intrinsic operations that
//! the prelude's impl entries name (`#intrinsic`). An intrinsic gets the
//! types of its impl's header as its type arguments.
//!
//! The traits and impls themselves are the prelude's source,
//! `std/prelude.tsc`, which the type pass checks like any module.

use std::cmp::Ordering;
use std::rc::Rc;

use check::ty::{GArg, Ty, Val};
use syntax::Span;
use syntax::token::NumType;

use crate::bigint::BigInt;
use crate::fail::{Failure, kind};
use crate::interp::{Interp, R, bug};
use crate::layout::same_tokens;
use crate::num::{self, Num, ParseFail};
use crate::text;
use crate::value::{Slot, Value, equal};

/// A built-in, by what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Eq,
    Lt,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Powf,
    Abs,
    Neg,
    Zero,
    One,
    Min,
    Max,
    Clamp,
    Not,
    And,
    Or,
    Xor,
    BitNot,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    As,
    TryAs,
    Wrap,
    Parse,
    ToString,
    Bineq,
    List,
    Get,
    Len,
    Push,
    Box,
    Unbox,
    Fill,
    Build,
    ToList,
    ToArray,
    Head,
    Rest,
    Append,
    Take,
    Drop,
    Split,
    At,
    Set,
    SetAt,
    Map,
    Fold,
    Zip,
    Print,
    Panic,
    PanicKind,
    Assert,
    /// canonical and canonical_of (`#canonical_and_magic`,
    /// `#canonical_of`).
    Canonical,
    Debug,
    AssertEq,
    /// A type or bound, never called.
    None,
}

impl Op {
    pub(crate) fn of(name: &str) -> Op {
        match name {
            "==" => Op::Eq,
            "<" => Op::Lt,
            "+" => Op::Add,
            "-" => Op::Sub,
            "*" => Op::Mul,
            "/" => Op::Div,
            "%" => Op::Rem,
            "pow" => Op::Pow,
            "powf" => Op::Powf,
            "abs" => Op::Abs,
            "neg" => Op::Neg,
            "zero" => Op::Zero,
            "one" => Op::One,
            "min" => Op::Min,
            "max" => Op::Max,
            "clamp" => Op::Clamp,
            "not" => Op::Not,
            "and" => Op::And,
            "or" => Op::Or,
            "xor" => Op::Xor,
            "bit_not" => Op::BitNot,
            "bit_and" => Op::BitAnd,
            "bit_or" => Op::BitOr,
            "bit_xor" => Op::BitXor,
            "shl" => Op::Shl,
            "shr" => Op::Shr,
            "as" => Op::As,
            "try_as" => Op::TryAs,
            "wrap" => Op::Wrap,
            "parse" => Op::Parse,
            "to_string" => Op::ToString,
            "bineq" => Op::Bineq,
            "list" | "array" => Op::List,
            "get" => Op::Get,
            "len" => Op::Len,
            "push" => Op::Push,
            "box" => Op::Box,
            "unbox" => Op::Unbox,
            "fill" => Op::Fill,
            "build" => Op::Build,
            "to_list" => Op::ToList,
            "to_array" => Op::ToArray,
            "head" => Op::Head,
            "rest" => Op::Rest,
            "append" => Op::Append,
            "take" => Op::Take,
            "drop" => Op::Drop,
            "split" => Op::Split,
            "at" => Op::At,
            "set" => Op::Set,
            "set_at" => Op::SetAt,
            "map" => Op::Map,
            "fold" => Op::Fold,
            "zip" => Op::Zip,
            "print" => Op::Print,
            "panic" => Op::Panic,
            "panic_kind" => Op::PanicKind,
            "assert" => Op::Assert,
            "canonical" | "canonical_of" => Op::Canonical,
            "debug" => Op::Debug,
            "assert_eq" => Op::AssertEq,
            _ => Op::None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "*",
            Op::Div => "/",
            Op::Rem => "%",
            Op::Pow => "pow",
            Op::Abs => "abs",
            Op::Neg => "neg",
            _ => "the operation",
        }
    }
}

/// An empty vector with room for `n` items, or an out_of_memory panic when
/// the host has no room (`#resource_panics`). Every other allocation still
/// stops the process when it fails.
pub(crate) fn vec(n: usize, span: Span) -> Result<Vec<Value>, Failure> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| out_of_memory(span))?;
    Ok(v)
}

/// An empty string with room for `n` bytes; see [`vec`].
pub(crate) fn string(n: usize, span: Span) -> Result<String, Failure> {
    let mut s = String::new();
    s.try_reserve_exact(n).map_err(|_| out_of_memory(span))?;
    Ok(s)
}

fn out_of_memory(span: Span) -> Failure {
    Failure::panic(kind::OUT_OF_MEMORY, span, "out of memory")
}

/// "a u8", "an i32".
fn a(t: NumType) -> String {
    let name = t.as_str();
    let article = if name.starts_with('u') { "a" } else { "an" };
    format!("{article} {name}")
}

fn overflow(op: Op, t: NumType, span: Span) -> Failure {
    Failure::panic(
        kind::OVERFLOW,
        span,
        format!("the result of {} does not fit in {}", op.name(), a(t)),
    )
}

fn arg_ty(targs: &[GArg], i: usize) -> &Ty {
    match targs.get(i) {
        Some(GArg::Ty(t)) => t,
        _ => bug("a built-in is missing a type argument"),
    }
}

/// A numerical type argument, with the interpreter's form of it.
fn num_arg(targs: &[GArg], i: usize, span: Span) -> Result<(NumType, Num), Failure> {
    let Ty::Num(k) = arg_ty(targs, i) else {
        bug("a numerical built-in on a type that is not numerical")
    };
    match Num::of(*k) {
        Some(n) => Ok((*k, n)),
        None => Err(Failure::unsupported(span, k.as_str())),
    }
}

/// A value argument, after monomorphization: a number.
fn nat_arg(targs: &[GArg], i: usize) -> usize {
    match targs.get(i) {
        Some(GArg::Val(v)) => match v.normalize() {
            Ok(Val::Nat(n)) => n as usize,
            _ => bug("a value argument is not a number"),
        },
        _ => bug("a built-in is missing a value argument"),
    }
}

fn int(v: &Value) -> i128 {
    v.as_int()
        .unwrap_or_else(|| bug("an integer operand is not an integer"))
}

/// An integer operand of any type.
fn big(v: &Value) -> BigInt {
    match v {
        Value::Int(n) => BigInt::from(*n),
        Value::Big(n) => (**n).clone(),
        _ => bug("an integer operand is not an integer"),
    }
}

/// An integer as a value of the integer type `t`, in the form that type
/// uses, or None when it does not fit (`#integer_overflow`).
fn held(t: Num, n: BigInt) -> Option<Value> {
    match t {
        Num::Int { .. } => n.to_i128().filter(|n| t.fits(*n)).map(Value::Int),
        Num::Big { bits, signed } => n.fits(bits, signed).then(|| Value::big(n)),
        Num::F32 | Num::F64 => bug("an integer held as a float"),
    }
}

fn items(v: &Value) -> &[Slot] {
    v.as_items()
        .unwrap_or_else(|| bug("a list operand is not a list or array"))
}

fn text(v: &Value) -> &str {
    v.as_str()
        .unwrap_or_else(|| bug("a string operand is not a string"))
}

/// The arguments, the optional ones that were left out as None.
struct Args(Vec<Option<Value>>);

impl Args {
    fn get(&self, i: usize) -> &Value {
        match self.0.get(i) {
            Some(Some(v)) => v,
            _ => bug("a built-in's argument is missing"),
        }
    }

    fn opt(&self, i: usize) -> Option<&Value> {
        self.0.get(i).and_then(Option::as_ref)
    }
}

/// How two primitives are ordered (`#ordered_types`): None when they are
/// not, as with a NaN (`#nan_comparison`). The containers' `<` is prelude
/// code, so no intrinsic orders them.
fn ordering(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        (Value::Big(x), Value::Big(y)) => Some(x.cmp(y)),
        (Value::F32(x), Value::F32(y)) => x.partial_cmp(y),
        (Value::F64(x), Value::F64(y)) => x.partial_cmp(y),
        (Value::Bool(x), Value::Bool(y)) => Some(x.cmp(y)),
        (Value::Char(x), Value::Char(y)) => Some(x.cmp(y)),
        // UTF-8 bytes sort as their code points do
        (Value::Str(x), Value::Str(y)) => Some(x.as_bytes().cmp(y.as_bytes())),
        (Value::Unit, Value::Unit) => Some(Ordering::Equal),
        _ => bug("an intrinsic ordering of values that are not primitives"),
    }
}

/// Whether a type holds a program's own struct or enum. An intrinsic
/// compares the built-in types only: it cannot call the program's own impl
/// of an item inside a map.
fn holds_program_type(t: &Ty) -> bool {
    use check::ty::Adt;
    match t {
        Ty::Adt(Adt::Item(_), _) => true,
        Ty::Adt(_, args) => args
            .iter()
            .any(|a| matches!(a, GArg::Ty(t) if holds_program_type(t))),
        _ => false,
    }
}

/// Temporary choice (The prelude, in compiler/README.md):
/// a map of a program's own type is not compared (`#open_map`). The other
/// containers' `==` is prelude code, which calls the item's own impl.
fn built_in_only(t: &Ty, span: Span) -> Result<(), Failure> {
    if holds_program_type(t) {
        return Err(Failure::unsupported(
            span,
            "comparing a map that holds a program's own type",
        ));
    }
    Ok(())
}

/// `pow` by squaring, a few multiplications (`#pow`). An integer result
/// that does not fit is None (`#integer_overflow`).
fn int_pow(t: Num, mut base: i128, mut e: i128) -> Option<i128> {
    let mut acc: i128 = 1;
    loop {
        if e & 1 == 1 {
            acc = acc.checked_mul(base)?;
            if !t.fits(acc) {
                return None;
            }
        }
        e >>= 1;
        if e == 0 {
            return Some(acc);
        }
        // |base| >= 2 here means a later factor holds this square, so a
        // square too large for i128 is too large for the result
        base = base.checked_mul(base)?;
    }
}

/// `pow` for a type of 128 or 256 bits, as [`int_pow`].
fn big_pow(t: Num, base: &BigInt, e: i128) -> Option<Value> {
    let Num::Big { bits, .. } = t else {
        bug("a wide integer of a narrow type")
    };
    let e = u32::try_from(e).unwrap_or_else(|_| bug("an exponent is not a u32"));
    held(t, base.pow(e, bits)?)
}

macro_rules! float_pow {
    ($base:expr, $e:expr) => {{
        let (mut base, mut e, mut acc) = ($base, $e, 1.0);
        while e > 0 {
            if e & 1 == 1 {
                acc *= base;
            }
            e >>= 1;
            if e > 0 {
                base *= base;
            }
        }
        acc
    }};
}

/// min or max with a NaN gives nan, and -0.0 is less than 0.0, in either
/// order (`#min_max_clamp`). The float impls run this; every other type
/// runs PartialOrd's own bodies.
macro_rules! float_min_max {
    ($x:expr, $y:expr, $min:expr) => {{
        let (x, y) = ($x, $y);
        if x.is_nan() || y.is_nan() {
            x + y
        } else if x == y {
            // only the sign tells 0.0 from -0.0; other equal values are the same
            if x.is_sign_negative() == $min { x } else { y }
        } else if $min {
            if y < x { y } else { x }
        } else if y > x {
            y
        } else {
            x
        }
    }};
}

impl Interp<'_> {
    /// Runs a built-in with its type arguments.
    pub(crate) fn builtin(
        &mut self,
        op: Op,
        targs: &[GArg],
        slots: Vec<Option<Value>>,
        span: Span,
    ) -> R<Value> {
        if op == Op::List {
            // #list_returns_arguments, #array_returns_arguments
            let mut v = vec(slots.len(), span)?;
            v.extend(
                slots
                    .into_iter()
                    .map(|s| s.unwrap_or_else(|| bug("an item is missing"))),
            );
            return Ok(Value::items(v));
        }
        let args = Args(slots);
        let x = || args.get(0);
        Ok(match op {
            // #comparison
            Op::Eq => {
                built_in_only(arg_ty(targs, 0), span)?;
                Value::Bool(equal(x(), args.get(1)))
            }
            Op::Lt => {
                // #nan_comparison: every ordering with a NaN is false; >,
                // <= and >= are PartialOrd's own bodies, from < and ==
                Value::Bool(ordering(x(), args.get(1)) == Some(Ordering::Less))
            }
            Op::Bineq => Value::Bool(match (x(), args.get(1)) {
                // #bineq: the binary representations
                (Value::F32(a), Value::F32(b)) => a.to_bits() == b.to_bits(),
                (Value::F64(a), Value::F64(b)) => a.to_bits() == b.to_bits(),
                (a, b) => equal(a, b),
            }),
            // #arithmetic
            Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Rem => {
                if let Ty::Str = arg_ty(targs, 0) {
                    // #string_plus
                    let (a, b) = (text(x()), text(args.get(1)));
                    let mut s = string(a.len() + b.len(), span)?;
                    s.push_str(a);
                    s.push_str(b);
                    return Ok(Value::str(s));
                }
                let (k, t) = num_arg(targs, 0, span)?;
                arith(op, k, t, x(), args.get(1), span)?
            }
            Op::Pow => {
                let (k, t) = num_arg(targs, 0, span)?;
                let e = int(args.get(1));
                let whole = |r: Option<Value>| r.ok_or_else(|| overflow(op, k, span));
                match x() {
                    Value::Int(b) => whole(int_pow(t, *b, e).map(Value::Int))?,
                    Value::Big(b) => whole(big_pow(t, b, e))?,
                    Value::F32(b) => Value::F32(float_pow!(*b, e)),
                    Value::F64(b) => Value::F64(float_pow!(*b, e)),
                    _ => bug("pow of a value that is not a number"),
                }
            }
            Op::Powf => match (x(), args.get(1)) {
                (Value::F32(a), Value::F32(b)) => Value::F32(a.powf(*b)),
                (Value::F64(a), Value::F64(b)) => Value::F64(a.powf(*b)),
                _ => bug("powf of values that are not floats"),
            },
            Op::Abs | Op::Neg => {
                let (k, t) = num_arg(targs, 0, span)?;
                match x() {
                    Value::Int(n) => {
                        let r = if op == Op::Abs { n.abs() } else { -n };
                        if !t.fits(r) {
                            return Err(overflow(op, k, span).into());
                        }
                        Value::Int(r)
                    }
                    Value::Big(n) => {
                        let r = if op == Op::Abs { n.abs() } else { n.neg() };
                        held(t, r).ok_or_else(|| overflow(op, k, span))?
                    }
                    Value::F32(n) => Value::F32(if op == Op::Abs { n.abs() } else { -n }),
                    Value::F64(n) => Value::F64(if op == Op::Abs { n.abs() } else { -n }),
                    _ => bug("abs or neg of a value that is not a number"),
                }
            }
            Op::Zero | Op::One => {
                // #zero_and_one
                let one = op == Op::One;
                match num_arg(targs, 0, span)?.1 {
                    Num::Int { .. } => Value::Int(i128::from(one)),
                    Num::Big { .. } => Value::big(BigInt::from(i128::from(one))),
                    Num::F32 => Value::F32(if one { 1.0 } else { 0.0 }),
                    Num::F64 => Value::F64(if one { 1.0 } else { 0.0 }),
                }
            }
            Op::Min | Op::Max => {
                let min = op == Op::Min;
                match (x(), args.get(1)) {
                    (Value::Int(a), Value::Int(b)) => {
                        Value::Int(if min { *a.min(b) } else { *a.max(b) })
                    }
                    (Value::F32(a), Value::F32(b)) => Value::F32(float_min_max!(*a, *b, min)),
                    (Value::F64(a), Value::F64(b)) => Value::F64(float_min_max!(*a, *b, min)),
                    _ => bug("min or max of values that are not numbers"),
                }
            }
            Op::Clamp => clamp(x(), args.get(1), args.get(2), span)?,
            // #boolean_logic: eager, so both operands are already values
            // (#eager_logic)
            Op::Not => Value::Bool(!bool_of(x())),
            Op::And => Value::Bool(bool_of(x()) & bool_of(args.get(1))),
            Op::Or => Value::Bool(bool_of(x()) | bool_of(args.get(1))),
            Op::Xor => Value::Bool(bool_of(x()) ^ bool_of(args.get(1))),
            // #bitwise
            Op::BitNot | Op::BitAnd | Op::BitOr | Op::BitXor | Op::Shl | Op::Shr => {
                let (k, t) = num_arg(targs, 0, span)?;
                bits(op, k, t, &args, span)?
            }
            // #casting
            Op::As | Op::TryAs | Op::Wrap => cast(op, targs, x(), span)?,
            Op::Parse => parse(arg_ty(targs, 0), text(x()), span)?,
            Op::ToString => to_string(x()),
            // #list_array_builtins
            Op::List => bug("list is run above"),
            Op::Get => {
                // #get_returns_option
                let i = usize::try_from(int(args.get(1))).ok();
                Value::option(i.and_then(|i| match x() {
                    // #string_bytes
                    Value::Str(s) => s.as_bytes().get(i).map(|&b| Value::Int(b.into())),
                    v => items(v).get(i).map(|x| Value::clone(x)),
                }))
            }
            // #len, and a string's is in bytes (#string_bytes)
            Op::Len => Value::Int(match x() {
                Value::Str(s) => s.len(),
                v => items(v).len(),
            } as i128),
            Op::Push => {
                // #push
                let Value::Items(xs) = x() else {
                    bug("push to a value that is not a list")
                };
                let longer = xs.push(args.get(1).clone());
                Value::Items(longer.map_err(|_| out_of_memory(span))?)
            }
            Op::Box => Value::Box(Rc::new(x().clone())),
            Op::Unbox => match x() {
                Value::Box(b) => (**b).clone(),
                _ => bug("unbox of a value that is not a box"),
            },
            Op::Fill => {
                // #fill: N copies
                let n = nat_arg(targs, 0);
                let mut v = vec(n, span)?;
                v.extend(std::iter::repeat_n(x().clone(), n));
                Value::items(v)
            }
            Op::Build => {
                // #build: each index from 0 up, in order
                let n = nat_arg(targs, 0);
                let f = x().clone();
                let mut v = vec(n, span)?;
                for i in 0..n {
                    v.push(self.apply(&f, vec![Some(Value::Int(i as i128))], span)?);
                }
                Value::items(v)
            }
            // a list and an array hold their items alike, and sharing them
            // cannot be observed (#acyclic_values)
            Op::ToList => x().clone(),
            Op::ToArray => {
                let n = nat_arg(targs, 0);
                Value::option((items(x()).len() == n).then(|| x().clone()))
            }
            Op::Head => match items(x()).first() {
                Some(v) => Value::clone(v),
                None => bug("head of an empty array"),
            },
            Op::Rest => slice(&items(x())[1..], span)?,
            Op::Append => {
                let (a, b) = (items(x()), items(args.get(1)));
                let mut v = vec(a.len() + b.len(), span)?;
                v.extend(a.iter().map(|x| Value::clone(x)));
                v.extend(b.iter().map(|x| Value::clone(x)));
                Value::items(v)
            }
            Op::Take | Op::Drop | Op::Split => {
                // #take_and_drop, #split: the first N, then the last M
                let n = nat_arg(targs, 0);
                let xs = items(x());
                let (first, last) = xs.split_at(n.min(xs.len()));
                match op {
                    Op::Take => slice(first, span)?,
                    Op::Drop => slice(last, span)?,
                    _ => Value::data(0, vec![slice(first, span)?, slice(last, span)?]),
                }
            }
            Op::At => match items(x()).get(nat_arg(targs, 0)) {
                Some(v) => Value::clone(v),
                None => bug("at past the end of an array"),
            },
            Op::Set => {
                // #set, on a list or an array: Option.None when the index is
                // out of range
                let xs = items(x());
                match usize::try_from(int(args.get(1))) {
                    Ok(i) if i < xs.len() => Value::some(replaced(xs, i, args.get(2), span)?),
                    _ => Value::none(),
                }
            }
            Op::SetAt => replaced(items(x()), nat_arg(targs, 0), args.get(1), span)?,
            Op::Map => {
                // #map_items: in order
                let f = args.get(1).clone();
                let xs = items(x());
                let mut v = vec(xs.len(), span)?;
                for item in xs {
                    v.push(self.apply(&f, vec![Some(Value::clone(item))], span)?);
                }
                Value::items(v)
            }
            Op::Fold => {
                // #fold
                let step = args.get(2).clone();
                let mut acc = args.get(1).clone();
                for item in items(x()) {
                    acc = self.apply(&step, vec![Some(acc), Some(Value::clone(item))], span)?;
                }
                acc
            }
            Op::Zip => {
                // #zip: the two items at each index
                let f = args.get(2).clone();
                let (a, b) = (items(x()), items(args.get(1)));
                let mut v = vec(a.len(), span)?;
                for (p, q) in a.iter().zip(b) {
                    let pair = vec![Some(Value::clone(p)), Some(Value::clone(q))];
                    v.push(self.apply(&f, pair, span)?);
                }
                Value::items(v)
            }
            // #output_and_failure
            Op::Print => {
                // #print: the string, then a newline. Output that cannot be
                // written is lost, as a closed console loses it.
                let _ = writeln!(self.out, "{}", text(x()));
                Value::Unit
            }
            Op::Panic => {
                // #panic
                let message = args.opt(0).map_or("panic", text);
                return Err(Failure::panic(kind::EXPLICIT, span, message).into());
            }
            Op::PanicKind => {
                // #panic_kind: the kind comes as the second argument
                let message = args.opt(0).map_or("panic", text);
                let named = args.opt(1).map_or("explicit", text);
                let kind = kind::ALL
                    .iter()
                    .copied()
                    .find(|k| *k == named)
                    .unwrap_or(kind::EXPLICIT);
                return Err(Failure::panic(kind, span, message).into());
            }
            Op::Assert => {
                // #assert
                if !bool_of(x()) {
                    let message = args.opt(1).map_or("assertion failed", text);
                    return Err(Failure::panic(kind::ASSERTION, span, message).into());
                }
                Value::Unit
            }
            // canonical_of ignores the type's own impl (#canonical_of_magic),
            // and canonical comes here only at a type with a built-in impl,
            // whose form is magic's (#canonical_and_magic)
            Op::Canonical => Value::str(text::canonical(self, x(), arg_ty(targs, 0), true, span)?),
            Op::Debug => {
                // #debug: the text, then a newline, to standard error.
                // Output that cannot be written is lost, as for print.
                let t = text::canonical(self, x(), arg_ty(targs, 0), false, span)?;
                let _ = writeln!(self.err, "{t}");
                Value::Unit
            }
            Op::AssertEq => {
                // #assert_eq: by canonical text, not by ==. The spaces
                // between tokens do not count (#canonical_layout).
                let t = arg_ty(targs, 0);
                let left = text::canonical(self, x(), t, false, span)?;
                let right = text::canonical(self, args.get(1), t, false, span)?;
                if left != right && !same_tokens(&left, &right) {
                    let mut message = String::from("assertion failed");
                    if let Some(m) = args.opt(2) {
                        message.push_str(": ");
                        message.push_str(text(m));
                    }
                    message.push('\n');
                    message.push_str(&text::listing(&left, &right));
                    return Err(Failure::panic(kind::ASSERTION, span, message).into());
                }
                Value::Unit
            }
            Op::None => bug("a built-in that is not a function is called"),
        })
    }
}

/// `(clamp a b c)` on the floats, where a NaN in any argument gives nan,
/// unless b > c, which panics even when a is a NaN (`#clamp`,
/// `#min_max_clamp`). Every other type runs PartialOrd's own body.
fn clamp(a: &Value, b: &Value, c: &Value, span: Span) -> Result<Value, Failure> {
    if ordering(b, c) == Some(Ordering::Greater) {
        let show = |v: &Value| text_of(v);
        return Err(Failure::panic(
            kind::BAD_BOUNDS,
            span,
            format!(
                "the lower bound {} is above the upper bound {}",
                show(b),
                show(c)
            ),
        ));
    }
    let nan = |v: &Value| {
        matches!(v, Value::F32(x) if x.is_nan()) || matches!(v, Value::F64(x) if x.is_nan())
    };
    if nan(a) || nan(b) || nan(c) {
        return Ok(match a {
            Value::F32(_) => Value::F32(f32::NAN),
            _ => Value::F64(f64::NAN),
        });
    }
    Ok(if ordering(a, b) == Some(Ordering::Less) {
        b.clone()
    } else if ordering(a, c) == Some(Ordering::Greater) {
        c.clone()
    } else {
        a.clone()
    })
}

/// The bitwise operations and shifts (`#bitwise`).
fn bits(op: Op, k: NumType, t: Num, args: &Args, span: Span) -> Result<Value, Failure> {
    // #shift_amount: n defaults to 1
    let shift = |bits: u32| match args.opt(1).map_or(1, int) {
        n if n < i128::from(bits) => Ok(n as u32),
        // #shift_width
        n => Err(Failure::panic(
            kind::OVERFLOW,
            span,
            format!(
                "a shift by {n} is not less than the {bits} bits of {}",
                a(k)
            ),
        )),
    };
    Ok(match (t, args.get(0)) {
        (Num::Int { bits, signed }, Value::Int(x)) => Value::Int(match op {
            Op::BitNot => {
                if signed {
                    !x
                } else {
                    x ^ t.max()
                }
            }
            Op::BitAnd => x & int(args.get(1)),
            Op::BitOr => x | int(args.get(1)),
            Op::BitXor => x ^ int(args.get(1)),
            // #shl_drops_bits
            Op::Shl => t.wrap(((*x as u128) << shift(bits)?) as i128),
            // #shr_sign: x holds its sign, so >> copies it
            _ => x >> shift(bits)?,
        }),
        (Num::Big { bits, signed }, Value::Big(x)) => {
            let with = |f: fn(u32, u32) -> u32| x.bit_op(&big(args.get(1)), bits, signed, f);
            Value::big(match op {
                Op::BitNot => x.bit_op(x, bits, signed, |a, _| !a),
                Op::BitAnd => with(|a, b| a & b),
                Op::BitOr => with(|a, b| a | b),
                Op::BitXor => with(|a, b| a ^ b),
                // #shl_drops_bits
                Op::Shl => x.shl(shift(bits)?).wrap(bits, signed),
                // #shr_sign
                _ => x.shr(shift(bits)?),
            })
        }
        _ => bug("a bitwise operation on a value that is not an integer of its type"),
    })
}

fn bool_of(v: &Value) -> bool {
    v.as_bool()
        .unwrap_or_else(|| bug("a bool operand is not a bool"))
}

/// +, -, *, / and % on numbers (`#arithmetic_operand_types`,
/// `#integer_division`, `#integer_overflow`).
fn arith(op: Op, k: NumType, t: Num, a: &Value, b: &Value, span: Span) -> Result<Value, Failure> {
    let by_zero = || {
        let what = if op == Op::Div {
            "division"
        } else {
            "remainder"
        };
        Failure::panic(kind::DIVISION_BY_ZERO, span, format!("{what} by zero"))
    };
    Ok(match (a, b) {
        (Value::Int(x), Value::Int(y)) => {
            if matches!(op, Op::Div | Op::Rem) && *y == 0 {
                return Err(by_zero());
            }
            // rounded toward zero, % with the sign of x
            let r = match op {
                Op::Add => x.checked_add(*y),
                Op::Sub => x.checked_sub(*y),
                Op::Mul => x.checked_mul(*y),
                Op::Div => x.checked_div(*y),
                _ => x.checked_rem(*y),
            };
            match r {
                Some(r) if t.fits(r) => Value::Int(r),
                _ => return Err(overflow(op, k, span)),
            }
        }
        (Value::Big(x), Value::Big(y)) => {
            let r = match op {
                Op::Add => x.add(y),
                Op::Sub => x.sub(y),
                Op::Mul => x.mul(y),
                _ => {
                    let (q, r) = x.div_rem(y).ok_or_else(by_zero)?;
                    if op == Op::Div { q } else { r }
                }
            };
            held(t, r).ok_or_else(|| overflow(op, k, span))?
        }
        (Value::F32(x), Value::F32(y)) => Value::F32(match op {
            Op::Add => x + y,
            Op::Sub => x - y,
            Op::Mul => x * y,
            Op::Div => x / y,
            _ => x % y,
        }),
        (Value::F64(x), Value::F64(y)) => Value::F64(match op {
            Op::Add => x + y,
            Op::Sub => x - y,
            Op::Mul => x * y,
            Op::Div => x / y,
            _ => x % y,
        }),
        _ => bug("arithmetic on values that are not numbers"),
    })
}

/// as, try_as and wrap, whose type arguments are the target, then the
/// source (`#casts_are_methods`). Which pairs each has is the type pass's
/// table (`check::prelude`).
fn cast(op: Op, targs: &[GArg], x: &Value, span: Span) -> Result<Value, Failure> {
    let to = arg_ty(targs, 0);
    if let Ty::Char = to {
        // #try_as: from an integer to char, None for a surrogate or a
        // number past the last code point
        let c = u32::try_from(int(x)).ok().and_then(char::from_u32);
        return Ok(Value::option(c.map(Value::Char)));
    }
    let (_, t) = num_arg(targs, 0, span)?;
    if let Ty::Num(from) = arg_ty(targs, 1)
        && Num::of(*from).is_none()
    {
        return Err(Failure::unsupported(span, from.as_str()));
    }
    let n = match x {
        // #as_widens: the code point of a char
        Value::Char(c) => Value::Int(i128::from(u32::from(*c))),
        v => v.clone(),
    };
    Ok(match op {
        // #as_widens: the value is unchanged, an f32 made an f64 and an
        // integer put in its new type's form
        Op::As => match &n {
            Value::F32(v) if t == Num::F64 => Value::F64(f64::from(*v)),
            Value::Int(v) if matches!(t, Num::Big { .. }) => Value::big(BigInt::from(*v)),
            _ => n,
        },
        // #try_as: Some only when the target holds the value exactly
        Op::TryAs => Value::option(try_as(t, &n)),
        // #wrap
        _ => match (&n, t) {
            (Value::Int(v), Num::Int { .. }) => Value::Int(t.wrap(*v)),
            // the low bits are all that a narrower type keeps
            (Value::Big(v), Num::Int { .. }) => Value::Int(t.wrap(v.low_i128())),
            (_, Num::Big { bits, signed }) => Value::big(big(&n).wrap(bits, signed)),
            _ => bug("wrap of a value that is not an integer"),
        },
    })
}

/// The value as a `t`, when `t` holds it exactly (`#try_as`): between
/// integers when it fits, between an integer and a float when the float is
/// whole and the integer fits, or the integer is one the float holds, and
/// between floats when no rounding happens. A NaN stays a NaN between
/// floats.
fn try_as(t: Num, n: &Value) -> Option<Value> {
    let float_to_int = |f: f64| {
        if !f.is_finite() || f.trunc() != f {
            return None;
        }
        // an f64 past i128's range saturates, past every type's range
        let i = f as i128;
        t.fits(i).then_some(Value::Int(i))
    };
    match (n, t) {
        (Value::Int(v), Num::Int { .. }) => t.fits(*v).then_some(Value::Int(*v)),
        (Value::Int(_), Num::Big { .. }) | (Value::Big(_), Num::Int { .. } | Num::Big { .. }) => {
            held(t, big(n))
        }
        (Value::Big(v), Num::F64) => v.to_f64().map(Value::F64),
        (Value::Big(v), Num::F32) => v.to_f32().map(Value::F32),
        (Value::F32(v), Num::Big { .. }) => held(t, BigInt::from_f64(f64::from(*v))?),
        (Value::F64(v), Num::Big { .. }) => held(t, BigInt::from_f64(*v)?),
        (Value::Int(v), Num::F64) => {
            let f = *v as f64;
            (f as i128 == *v).then_some(Value::F64(f))
        }
        (Value::Int(v), Num::F32) => {
            let f = *v as f32;
            (f as i128 == *v).then_some(Value::F32(f))
        }
        (Value::F32(v), Num::Int { .. }) => float_to_int(f64::from(*v)),
        (Value::F64(v), Num::Int { .. }) => float_to_int(*v),
        (Value::F32(v), Num::F64) => Some(Value::F64(f64::from(*v))),
        (Value::F64(v), Num::F32) => {
            let r = *v as f32;
            (f64::from(r) == *v || v.is_nan()).then_some(Value::F32(r))
        }
        (Value::F32(_), Num::F32) | (Value::F64(_), Num::F64) => Some(n.clone()),
        _ => bug("try_as between types with no TryAs impl"),
    }
}

/// `(parse [T] text)` (`#parse`, `#parse_error`).
fn parse(t: &Ty, text: &str, span: Span) -> Result<Value, Failure> {
    let r: Result<Value, ParseFail> = match t {
        Ty::Num(k) => match Num::of(*k) {
            Some(n @ Num::Int { .. }) => num::parse_int(text, n).map(Value::Int),
            Some(Num::Big { bits, signed }) => num::parse_big(text, bits, signed).map(Value::big),
            Some(Num::F32) => num::parse_f32(text).map(Value::F32),
            Some(Num::F64) => num::parse_f64(text).map(Value::F64),
            None => return Err(Failure::unsupported(span, k.as_str())),
        },
        Ty::Bool => num::parse_bool(text).map(Value::Bool),
        Ty::Char => num::parse_char(text).map(Value::Char),
        _ => bug("parse to a type with no Parse impl"),
    };
    // Result.Ok is variant 0 and Result.Error 1; ParseError's variants are
    // Empty, Invalid and OutOfRange, in that order
    Ok(match r {
        Ok(v) => Value::data(0, vec![v]),
        Err(e) => {
            let error = match e {
                ParseFail::Empty => Value::data(0, Vec::new()),
                ParseFail::Invalid(at) => Value::data(1, vec![Value::Int(at as i128)]),
                ParseFail::OutOfRange => Value::data(2, Vec::new()),
            };
            Value::data(1, vec![error])
        }
    })
}

/// The display text of a primitive value (`#to_string`): a number's
/// canonical text (`#number_text`, `#float_text`), true or false, a
/// string's or char's raw contents, and () for Unit.
pub(crate) fn to_string(v: &Value) -> Value {
    match v {
        Value::Str(_) => v.clone(),
        _ => Value::str(text_of(v)),
    }
}

fn text_of(v: &Value) -> String {
    match v {
        Value::Int(n) => n.to_string(),
        Value::Big(n) => n.to_string(),
        Value::F32(x) => num::f32_text(*x),
        Value::F64(x) => num::f64_text(*x),
        Value::Bool(b) => b.to_string(),
        Value::Char(c) => c.to_string(),
        Value::Str(s) => s.to_string(),
        Value::Unit => "()".into(),
        _ => bug("to_string of a value with no ToString impl"),
    }
}

fn slice(xs: &[Slot], span: Span) -> Result<Value, Failure> {
    let mut v = vec(xs.len(), span)?;
    v.extend(xs.iter().map(|x| Value::clone(x)));
    Ok(Value::items(v))
}

/// A new list or array with item `i` replaced (`#set_returns_new_array`).
/// Temporary choice (The evaluator, in compiler/README.md): it copies every
/// item, whether or not the old list or array is used again.
fn replaced(xs: &[Slot], i: usize, x: &Value, span: Span) -> Result<Value, Failure> {
    let mut v = vec(xs.len(), span)?;
    v.extend(xs.iter().map(|x| Value::clone(x)));
    match v.get_mut(i) {
        Some(slot) => *slot = x.clone(),
        None => bug("set or set_at past the end of a list or array"),
    }
    Ok(Value::items(v))
}
