//! Types as the type pass sees them (`#types`): the primitive types, Unit
//! and Never, function types, the built-in generic types, a program's own
//! structs and enums, and type parameters. Aliases are already expanded
//! (`#alias_is_expansion`), so no type here names one.
//!
//! A value argument (`#value_arguments`) is kept in its normal form
//! (`#normal_form`), so two value arguments are equal exactly when they are
//! the same value.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use syntax::token::NumType;

use crate::resolve::ItemId;

/// A type or value parameter: its index in [`Params`], and what it takes. The
/// kind is here so that a type shows it by itself, as a forall list does where
/// it is written (`#value_parameter_syntax`). The index comes first, since it
/// alone orders two parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParamId {
    pub index: u32,
    pub kind: Kind,
}

impl ParamId {
    /// The parameter as the argument that names it.
    pub fn arg(self) -> GArg {
        match self.kind {
            Kind::Type => GArg::Ty(Ty::Param(self)),
            Kind::Usize | Kind::Bool => GArg::Val(Val::Param(self)),
        }
    }

    /// Parameter `n` of a comparison, counted from the outermost forall list
    /// ([`Compare`]). It is no parameter of the program: [`Params`] counts up
    /// from 0, and has no name for it.
    fn compared(n: u32, kind: Kind) -> ParamId {
        ParamId {
            index: u32::MAX - n,
            kind,
        }
    }
}

/// Parameters as the arguments that name them.
pub fn param_args(ps: &[ParamId]) -> Vec<GArg> {
    ps.iter().map(|p| p.arg()).collect()
}

/// The argument that `s` has for each parameter of a forall list, or the
/// parameter itself where it is open.
pub fn filled(forall: &[ParamId], s: &Subst) -> Vec<GArg> {
    let arg = |p: &ParamId| s.get(p).cloned().unwrap_or_else(|| p.arg());
    forall.iter().map(arg).collect()
}

/// What a parameter takes: a type, or a value of a kind
/// (`#value_parameter_kinds`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Type,
    Usize,
    Bool,
}

impl Kind {
    pub fn describe(self) -> &'static str {
        match self {
            Kind::Type => "a type",
            Kind::Usize => "a usize value",
            Kind::Bool => "a bool value",
        }
    }
}

/// The name of every type and value parameter the pass has met, the
/// built-ins' own included.
#[derive(Clone, Debug, Default)]
pub struct Params {
    names: Vec<String>,
}

impl Params {
    pub fn add(&mut self, name: impl Into<String>, kind: Kind) -> ParamId {
        self.names.push(name.into());
        ParamId {
            index: self.names.len() as u32 - 1,
            kind,
        }
    }

    pub fn name(&self, p: ParamId) -> &str {
        &self.names[p.index as usize]
    }
}

/// A type that takes arguments, or a program's own struct or enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Adt {
    /// `[List T]` (`#list`).
    List,
    /// `[Array T N]` (`#array`).
    Array,
    /// `[Map K V]` (`#map`): a type only, for now (`#open_map`).
    Map,
    /// `[Box T]` (`#box`).
    Box,
    /// `[Option T]` and `[Result T E]` (`#option_and_result`).
    Option,
    Result,
    /// `[Pair A B]` (`#pair`).
    Pair,
    /// `ParseError` (`#parse_error`).
    ParseError,
    /// A program's struct or enum.
    Item(ItemId),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Num(NumType),
    Bool,
    Char,
    Str,
    Unit,
    Never,
    Adt(Adt, Vec<GArg>),
    Fn(Box<FnTy>),
    /// A type parameter, abstract where it is in scope.
    Param(ParamId),
    /// A type an error already reported. It fits everywhere, so one error
    /// is not reported again by every form around it.
    Error,
}

/// A type or value argument. An error type also stands for a value that is not
/// known, for an error that has a report: an array's length may be one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum GArg {
    Ty(Ty),
    Val(Val),
}

/// A value argument, in normal form (`#normal_form`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Val {
    Nat(u64),
    Bool(bool),
    Param(ParamId),
    /// An operator over literals and value parameters (`#value_operators`).
    /// After normalizing, an operand that is no atom could not be flattened
    /// (`#nested_expressions_flatten`): see [`Val::is_flat`].
    Op(ValOp, Vec<Val>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ValOp {
    Add,
    Sub,
    Min,
    Max,
    And,
    Or,
    Not,
}

impl ValOp {
    pub fn from_name(name: &str) -> Option<ValOp> {
        Some(match name {
            "+" => ValOp::Add,
            "-" => ValOp::Sub,
            "min" => ValOp::Min,
            "max" => ValOp::Max,
            "and" => ValOp::And,
            "or" => ValOp::Or,
            "not" => ValOp::Not,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ValOp::Add => "+",
            ValOp::Sub => "-",
            ValOp::Min => "min",
            ValOp::Max => "max",
            ValOp::And => "and",
            ValOp::Or => "or",
            ValOp::Not => "not",
        }
    }

    /// The kind of its operands and result.
    pub fn kind(self) -> Kind {
        match self {
            ValOp::Add | ValOp::Sub | ValOp::Min | ValOp::Max => Kind::Usize,
            ValOp::And | ValOp::Or | ValOp::Not => Kind::Bool,
        }
    }
}

/// A function type (`#function_types`). A generic one starts with its
/// forall list and bounds (`#generic_function_type`, `#forall_bounds`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FnTy {
    pub forall: Vec<ParamId>,
    pub bounds: Vec<Goal>,
    pub params: Vec<Ty>,
    /// How many trailing parameters a trait's method marks optional
    /// (`#optional_parameters`); 0 for every other function type.
    pub optional: usize,
    pub output: Ty,
}

/// A trait applied to arguments: a bound, a goal or an impl header
/// (`#headers_and_bounds_alike`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Goal {
    pub tr: TraitRef,
    pub args: Vec<GArg>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TraitRef {
    /// A trait declared in source: a program's, or the prelude's
    /// (`#prelude`).
    Item(ItemId),
    /// The built-in bounds (`#lt_and_le`).
    Lt,
    Le,
    /// A bound with an error, which has a report. What it asks for is not
    /// known, so a goal for it is not proved, and has no report. Its arguments
    /// say which parameters it may be about. One of them is an error type where
    /// it may be about any of its list.
    Error,
}

pub type Subst = HashMap<ParamId, GArg>;

impl Ty {
    pub fn is_fn(&self) -> bool {
        matches!(self, Ty::Fn(_))
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Ty::Error)
    }

    pub fn list(item: Ty) -> Ty {
        Ty::Adt(Adt::List, vec![GArg::Ty(item)])
    }

    pub fn option(item: Ty) -> Ty {
        Ty::Adt(Adt::Option, vec![GArg::Ty(item)])
    }

    pub fn boxed(item: Ty) -> Ty {
        Ty::Adt(Adt::Box, vec![GArg::Ty(item)])
    }

    pub fn array(item: Ty, len: Val) -> Ty {
        Ty::Adt(Adt::Array, vec![GArg::Ty(item), GArg::Val(len)])
    }

    pub fn func(params: Vec<Ty>, output: Ty) -> Ty {
        Ty::Fn(Box::new(FnTy {
            forall: Vec::new(),
            bounds: Vec::new(),
            params,
            optional: 0,
            output,
        }))
    }

    /// The type argument `i`, when this type has one.
    pub fn arg(&self, i: usize) -> Option<&Ty> {
        match self {
            Ty::Adt(_, args) => match args.get(i) {
                Some(GArg::Ty(t)) => Some(t),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether the type holds an error, anywhere: an error type, or a bound with
    /// an error ([`TraitRef::Error`]).
    pub fn has_error(&self) -> bool {
        let mut found = false;
        self.walk(&mut |t| {
            found |= match t {
                Ty::Fn(f) => f.has_wrong_bound(),
                t => t.is_error(),
            }
        });
        found
    }

    /// Calls `f` on this type and every type inside it.
    pub fn walk(&self, f: &mut impl FnMut(&Ty)) {
        f(self);
        match self {
            Ty::Adt(_, args) => {
                for a in args {
                    if let GArg::Ty(t) = a {
                        t.walk(f);
                    }
                }
            }
            Ty::Fn(ft) => {
                for p in &ft.params {
                    p.walk(f);
                }
                ft.output.walk(f);
                for b in &ft.bounds {
                    for a in &b.args {
                        if let GArg::Ty(t) = a {
                            t.walk(f);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// The parameters that appear in the type, value parameters included,
    /// leaving out those a function type inside binds itself.
    pub fn free_params(&self, out: &mut HashSet<ParamId>) {
        match self {
            Ty::Param(p) => {
                out.insert(*p);
            }
            Ty::Adt(_, args) => {
                for a in args {
                    a.free_params(out);
                }
            }
            Ty::Fn(ft) => {
                let mut inner = HashSet::new();
                for p in &ft.params {
                    p.free_params(&mut inner);
                }
                ft.output.free_params(&mut inner);
                for b in &ft.bounds {
                    for a in &b.args {
                        a.free_params(&mut inner);
                    }
                }
                for p in &ft.forall {
                    inner.remove(p);
                }
                out.extend(inner);
            }
            _ => {}
        }
    }

    pub fn has_params(&self) -> bool {
        let mut s = HashSet::new();
        self.free_params(&mut s);
        !s.is_empty()
    }

    /// The type with parameters filled in.
    pub fn subst(&self, s: &Subst) -> Ty {
        if s.is_empty() {
            return self.clone();
        }
        match self {
            Ty::Param(p) => match s.get(p) {
                Some(GArg::Ty(t)) => t.clone(),
                _ => self.clone(),
            },
            Ty::Adt(a, args) => Ty::Adt(*a, args.iter().map(|g| g.subst(s)).collect()),
            Ty::Fn(ft) => Ty::Fn(Box::new(ft.subst(s))),
            _ => self.clone(),
        }
    }
}

impl FnTy {
    /// Whether a bound of its forall list has an error, so what the list asks
    /// for is not known.
    fn has_wrong_bound(&self) -> bool {
        self.bounds.iter().any(|b| b.tr == TraitRef::Error)
    }

    /// The type of a generic function given all its type arguments.
    pub fn filled(&self, targs: &[GArg]) -> Ty {
        let s: Subst = self
            .forall
            .iter()
            .copied()
            .zip(targs.iter().cloned())
            .collect();
        Ty::func(
            self.params.iter().map(|p| p.subst(&s)).collect(),
            self.output.subst(&s),
        )
    }

    pub fn subst(&self, s: &Subst) -> FnTy {
        let inner: Subst;
        let s = if self.forall.iter().any(|p| s.contains_key(p)) {
            inner = s
                .iter()
                .filter(|(k, _)| !self.forall.contains(k))
                .map(|(k, v)| (*k, v.clone()))
                .collect();
            &inner
        } else {
            s
        };
        FnTy {
            forall: self.forall.clone(),
            bounds: self.bounds.iter().map(|b| b.subst(s)).collect(),
            params: self.params.iter().map(|p| p.subst(s)).collect(),
            optional: self.optional,
            output: self.output.subst(s),
        }
    }
}

impl Goal {
    /// Whether what it asks for is not known, for an error in it.
    pub fn has_error(&self) -> bool {
        self.tr == TraitRef::Error || self.args.iter().any(GArg::has_error)
    }

    pub fn subst(&self, s: &Subst) -> Goal {
        Goal {
            tr: self.tr,
            args: self.args.iter().map(|a| a.subst(s)).collect(),
        }
    }

    /// A bound as those who use its function see it: see
    /// [`without_expressions`].
    pub fn without_expressions(&self) -> Goal {
        Goal {
            tr: self.tr,
            args: self.args.iter().map(without_expressions).collect(),
        }
    }
}

impl GArg {
    /// The argument with parameters filled in. A value parameter for which `s`
    /// has an error type has a report, and a value that holds it is not known
    /// either, so it becomes an error type too.
    pub fn subst(&self, s: &Subst) -> GArg {
        match self {
            GArg::Ty(t) => GArg::Ty(t.subst(s)),
            GArg::Val(v) if v.is_lost(s) => GArg::Ty(Ty::Error),
            GArg::Val(v) => GArg::Val(v.subst(s)),
        }
    }

    pub fn free_params(&self, out: &mut HashSet<ParamId>) {
        match self {
            GArg::Ty(t) => t.free_params(out),
            GArg::Val(v) => v.params(out),
        }
    }

    /// Whether it is a type that holds an error, anywhere.
    pub fn has_error(&self) -> bool {
        matches!(self, GArg::Ty(t) if t.has_error())
    }

    pub fn as_ty(&self) -> Option<&Ty> {
        match self {
            GArg::Ty(t) => Some(t),
            GArg::Val(_) => None,
        }
    }
}

impl Val {
    pub fn params(&self, out: &mut HashSet<ParamId>) {
        match self {
            Val::Param(p) => {
                out.insert(*p);
            }
            Val::Op(_, xs) => {
                for x in xs {
                    x.params(out);
                }
            }
            _ => {}
        }
    }

    /// Whether it holds a parameter for which `s` has an error type.
    fn is_lost(&self, s: &Subst) -> bool {
        match self {
            Val::Param(p) => matches!(s.get(p), Some(GArg::Ty(_))),
            Val::Op(_, xs) => xs.iter().any(|x| x.is_lost(s)),
            _ => false,
        }
    }

    pub fn is_atom(&self) -> bool {
        !matches!(self, Val::Op(..))
    }

    /// Whether every operand is an atom: the value is one expression.
    pub fn is_flat(&self) -> bool {
        match self {
            Val::Op(_, xs) => xs.iter().all(Val::is_atom),
            _ => true,
        }
    }

    pub fn subst(&self, s: &Subst) -> Val {
        match self {
            Val::Param(p) => match s.get(p) {
                Some(GArg::Val(v)) => v.clone(),
                _ => self.clone(),
            },
            Val::Op(op, xs) => {
                let v = Val::Op(*op, xs.iter().map(|x| x.subst(s)).collect());
                v.normalize().unwrap_or(v)
            }
            _ => self.clone(),
        }
    }

    /// The normal form (`#normal_form`), flattening what one expression can
    /// hold (`#nested_expressions_flatten`). An operand that is an expression
    /// of another operator is kept whole, so the result may still be nested
    /// ([`Val::is_flat`]). An error is a value that does not fit its kind
    /// (`#value_argument_fits_kind`), or a literal too large to write, which is
    /// [`ValError::Nested`].
    pub fn normalize(&self) -> Result<Val, ValError> {
        match self {
            Val::Op(op, xs) => {
                let xs: Vec<Val> = xs.iter().map(Val::normalize).collect::<Result<_, _>>()?;
                norm_op(*op, xs)
            }
            _ => Ok(self.clone()),
        }
    }

    /// The number that a value of kind usize stands for, whether or not it fits.
    /// None if it has a parameter in it.
    pub fn number(&self) -> Option<i128> {
        let Val::Op(op, xs) = self else {
            return self.as_nat().map(i128::from);
        };
        let xs = xs.iter().map(Val::number).collect::<Option<Vec<i128>>>()?;
        let xs = xs.into_iter();
        match op {
            ValOp::Add => xs.reduce(i128::saturating_add),
            ValOp::Sub => xs.reduce(i128::saturating_sub),
            ValOp::Min => xs.min(),
            ValOp::Max => xs.max(),
            ValOp::And | ValOp::Or | ValOp::Not => None,
        }
    }

    pub fn as_nat(&self) -> Option<u64> {
        match self {
            Val::Nat(n) => Some(*n),
            _ => None,
        }
    }

    /// What is wrong with the value, if anything, and the part of it that is
    /// wrong: the innermost that does not fit its kind, or the whole value when
    /// no one expression can hold it. [`Val::subst`] keeps such a value.
    pub fn fault(&self) -> Option<(Val, ValError)> {
        let Val::Op(_, xs) = self else {
            return None;
        };
        match self.normalize() {
            Ok(v) if v.is_flat() => None,
            Ok(_) | Err(ValError::Nested) => Some((self.clone(), ValError::Nested)),
            Err(e) => {
                let mut inner = xs.iter().filter_map(Val::fault);
                let inner = inner.find(|(_, e)| *e != ValError::Nested);
                Some(inner.unwrap_or_else(|| (self.clone(), e)))
            }
        }
    }
}

/// Why no value argument can be what an expression gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValError {
    /// Below 0, whatever its parameters are (`#value_argument_fits_kind`).
    Underflow,
    /// Above [`USIZE_KIND_MAX`], whatever its parameters are.
    Overflow,
    /// It may fit, but no one expression can hold it
    /// (`#nested_expressions_flatten`).
    Nested,
}

impl ValError {
    /// What a message says of the value.
    pub fn words(self) -> &'static str {
        match self {
            ValError::Underflow => "underflows",
            ValError::Overflow => "overflows",
            ValError::Nested => "cannot be one expression",
        }
    }
}

/// The largest value of kind usize, which every target can hold
/// (`#value_argument_fits_kind`).
pub const USIZE_KIND_MAX: u64 = u32::MAX as u64;

/// A sum or a difference taken apart: the terms added, those taken away, and a
/// literal offset, which may be negative. A term is no literal, sum or
/// difference.
#[derive(Default)]
struct Sum {
    plus: Vec<Val>,
    minus: Vec<Val>,
    offset: i128,
}

impl Sum {
    fn add(&mut self, v: Val, negative: bool) {
        match v {
            Val::Nat(n) if negative => self.offset -= n as i128,
            Val::Nat(n) => self.offset += n as i128,
            Val::Op(ValOp::Add, xs) => {
                for x in xs {
                    self.add(x, negative);
                }
            }
            Val::Op(ValOp::Sub, xs) => {
                for (i, x) in xs.into_iter().enumerate() {
                    self.add(x, negative != (i == 1));
                }
            }
            x if negative => self.minus.push(x),
            x => self.plus.push(x),
        }
    }

    /// One expression if there is one, else a nested value.
    fn value(self) -> Result<Val, ValError> {
        let Sum {
            mut plus,
            mut minus,
            offset,
        } = self;
        // a term on both sides cancels, once for each time that it is on both
        minus.retain(|x| match plus.iter().position(|y| y == x) {
            Some(i) => {
                plus.swap_remove(i);
                false
            }
            None => true,
        });
        let max = USIZE_KIND_MAX as i128;
        let (low, high) = sum_range(&plus);
        let (less, most) = sum_range(&minus);
        if offset + high - less < 0 {
            return Err(ValError::Underflow);
        }
        if offset + low - most > max {
            return Err(ValError::Overflow);
        }
        if offset.abs() > max {
            // it may fit, but no signature can hold the literal
            return Err(ValError::Nested);
        }
        if minus.is_empty() {
            return Ok(from_sum(plus, offset));
        }
        let a = from_sum(plus, offset.max(0));
        let b = from_sum(minus, (-offset).max(0));
        Ok(Val::Op(ValOp::Sub, vec![a, b]))
    }
}

/// What a value of kind usize is at least and at most, whatever its parameters
/// are.
fn range(v: &Val) -> (i128, i128) {
    range_in(v, &|_| (0, USIZE_KIND_MAX as i128))
}

/// The same with what `of` says that each parameter is at least and at most: the
/// interval of an expression in `#facts_in_scope`. Each part is taken by itself,
/// and fits its kind.
pub fn range_in(v: &Val, of: &dyn Fn(ParamId) -> (i128, i128)) -> (i128, i128) {
    let max = USIZE_KIND_MAX as i128;
    let each = |xs: &[Val], f: fn(i128, i128) -> i128| {
        let ranges = xs.iter().map(|x| range_in(x, of));
        ranges.reduce(|(a, b), (c, d)| (f(a, c), f(b, d))).unwrap()
    };
    let (low, high) = match v {
        Val::Nat(n) => (*n as i128, *n as i128),
        Val::Param(p) => of(*p),
        Val::Op(ValOp::Add, xs) => each(xs, |a, b| a + b),
        Val::Op(ValOp::Sub, xs) => {
            let ((a, b), (c, d)) = (range_in(&xs[0], of), range_in(&xs[1], of));
            (a - d, b - c)
        }
        Val::Op(ValOp::Min, xs) => each(xs, i128::min),
        Val::Op(ValOp::Max, xs) => each(xs, i128::max),
        _ => (0, max),
    };
    (low.clamp(0, max), high.clamp(0, max))
}

fn sum_range(xs: &[Val]) -> (i128, i128) {
    let ranges = xs.iter().map(range);
    ranges.fold((0, 0), |(a, b), (c, d)| (a + c, b + d))
}

/// The sum of the terms and an offset, which is negative only beside a term.
fn from_sum(mut terms: Vec<Val>, offset: i128) -> Val {
    terms.sort();
    if terms.is_empty() {
        return Val::Nat(offset as u64);
    }
    if offset > 0 {
        terms.insert(0, Val::Nat(offset as u64));
    }
    let sum = match terms.len() {
        1 => terms.pop().unwrap(),
        _ => Val::Op(ValOp::Add, terms),
    };
    if offset < 0 {
        // of several terms, this is not one expression
        let c = Val::Nat((-offset) as u64);
        return Val::Op(ValOp::Sub, vec![sum, c]);
    }
    sum
}

fn norm_op(op: ValOp, xs: Vec<Val>) -> Result<Val, ValError> {
    match op {
        ValOp::Add | ValOp::Sub => {
            let mut sum = Sum::default();
            sum.add(Val::Op(op, xs), false);
            sum.value()
        }
        ValOp::Min | ValOp::Max => {
            let mut operands: Vec<Val> = Vec::new();
            let mut lit: Option<u64> = None;
            for x in xs {
                let parts = match x {
                    Val::Op(o, ys) if o == op => ys,
                    other => vec![other],
                };
                for y in parts {
                    match y {
                        Val::Nat(n) => {
                            lit = Some(match lit {
                                None => n,
                                Some(m) if op == ValOp::Min => m.min(n),
                                Some(m) => m.max(n),
                            })
                        }
                        y => {
                            if !operands.contains(&y) {
                                operands.push(y)
                            }
                        }
                    }
                }
            }
            match (op, lit) {
                (ValOp::Min, Some(0)) => return Ok(Val::Nat(0)),
                // it changes nothing, but alone it is the value
                (ValOp::Max, Some(0)) if !operands.is_empty() => lit = None,
                _ => {}
            }
            operands.sort();
            if let Some(n) = lit {
                if operands.is_empty() {
                    return Ok(Val::Nat(n));
                }
                operands.insert(0, Val::Nat(n));
            }
            if operands.len() == 1 {
                return Ok(operands.pop().unwrap());
            }
            Ok(Val::Op(op, operands))
        }
        ValOp::And | ValOp::Or => {
            let absorbing = op == ValOp::Or;
            let mut operands: Vec<Val> = Vec::new();
            for x in xs {
                let parts = match x {
                    Val::Op(o, ys) if o == op => ys,
                    other => vec![other],
                };
                for y in parts {
                    match y {
                        Val::Bool(b) if b == absorbing => return Ok(Val::Bool(b)),
                        Val::Bool(_) => {}
                        y => {
                            if !operands.contains(&y) {
                                operands.push(y)
                            }
                        }
                    }
                }
            }
            operands.sort();
            match operands.len() {
                0 => Ok(Val::Bool(!absorbing)),
                1 => Ok(operands.pop().unwrap()),
                _ => Ok(Val::Op(op, operands)),
            }
        }
        ValOp::Not => match xs.into_iter().next().unwrap() {
            Val::Bool(b) => Ok(Val::Bool(!b)),
            Val::Op(ValOp::Not, mut ys) => Ok(ys.pop().unwrap()),
            a => Ok(Val::Op(ValOp::Not, vec![a])),
        },
    }
}

/// What `look` gives for the first value argument in a type that it gives
/// anything for, those of the bounds in it included.
fn find_val<T>(t: &Ty, look: fn(&Val) -> Option<T>) -> Option<T> {
    let mut found = None;
    // walk goes into the types
    let mut each = |args: &[GArg]| {
        let mut vals = args.iter().filter_map(|a| match a {
            GArg::Val(v) => look(v),
            GArg::Ty(_) => None,
        });
        found = found.take().or_else(|| vals.next());
    };
    t.walk(&mut |x| match x {
        Ty::Adt(_, args) => each(args),
        Ty::Fn(f) => f.bounds.iter().for_each(|b| each(&b.args)),
        _ => {}
    });
    found
}

fn find_val_arg<T>(a: &GArg, look: fn(&Val) -> Option<T>) -> Option<T> {
    match a {
        GArg::Ty(t) => find_val(t, look),
        GArg::Val(v) => look(v),
    }
}

/// What is wrong with the first value argument in a type that has a fault
/// ([`Val::fault`]).
pub fn fault(t: &Ty) -> Option<(Val, ValError)> {
    find_val(t, Val::fault)
}

/// The same for a type or value argument.
pub fn fault_arg(a: &GArg) -> Option<(Val, ValError)> {
    find_val_arg(a, Val::fault)
}

/// The first expression in a type or value argument. A bound and an impl's
/// input hold none (`#where_expressions_appear`).
pub fn expression(a: &GArg) -> Option<Val> {
    find_val_arg(a, |v| (!v.is_atom()).then(|| v.clone()))
}

/// The first expression in a bound of a function type in `t`
/// (`#bound_value_arguments`).
pub fn expression_in_bound(t: &Ty) -> Option<Val> {
    let mut found = None;
    t.walk(&mut |x| {
        if let Ty::Fn(f) = x
            && found.is_none()
        {
            found = f.bounds.iter().flat_map(|b| &b.args).find_map(expression);
        }
    });
    found
}

/// An argument of a bound or of an impl's header with an error type in place
/// of each expression, which has a report.
pub fn without_expressions(a: &GArg) -> GArg {
    map_args(a, &|a| match a {
        GArg::Val(v) if !v.is_atom() => Some(GArg::Ty(Ty::Error)),
        _ => None,
    })
}

/// A type or value argument of a copy with each value computed, also one that
/// does not fit its kind. There are many ways to write such a value, as it has
/// no normal form. It is only for comparing.
pub fn computed(a: &GArg) -> GArg {
    map_args(a, &|a| match a {
        GArg::Val(v) => v.number().map(|n| {
            GArg::Val(match n < 0 {
                true => Val::Op(ValOp::Sub, vec![Val::Nat(0), nat(-n)]),
                false => nat(n),
            })
        }),
        GArg::Ty(_) => None,
    })
}

/// A type or value argument with `by` in place of each error type in it.
pub fn fill_with(a: &GArg, by: &GArg) -> GArg {
    map_args(a, &|a| matches!(a, GArg::Ty(Ty::Error)).then(|| by.clone()))
}

/// The structs and enums with type arguments that a type is made of, with an
/// error type in place of all else.
pub fn outline(t: &Ty) -> Ty {
    let arg = |a: &GArg| GArg::Ty(a.as_ty().map_or(Ty::Error, outline));
    match t {
        Ty::Adt(adt, args) if !args.is_empty() => Ty::Adt(*adt, args.iter().map(arg).collect()),
        _ => Ty::Error,
    }
}

fn nat(n: i128) -> Val {
    Val::Nat(u64::try_from(n).unwrap_or(u64::MAX))
}

/// An argument with what `f` gives for it, or if that is none, for each argument
/// and type in it.
fn map_args(a: &GArg, f: &dyn Fn(&GArg) -> Option<GArg>) -> GArg {
    if let Some(b) = f(a) {
        return b;
    }
    let map = |a: &GArg| map_args(a, f);
    let all = |args: &[GArg]| args.iter().map(map).collect();
    match a {
        GArg::Ty(Ty::Adt(adt, args)) => GArg::Ty(Ty::Adt(*adt, all(args))),
        GArg::Ty(Ty::Fn(f)) => {
            let ty = |t: &Ty| match map(&GArg::Ty(t.clone())) {
                GArg::Ty(t) => t,
                GArg::Val(_) => unreachable!("a type stays a type"),
            };
            GArg::Ty(Ty::Fn(Box::new(FnTy {
                forall: f.forall.clone(),
                bounds: f
                    .bounds
                    .iter()
                    .map(|b| Goal {
                        tr: b.tr,
                        args: all(&b.args),
                    })
                    .collect(),
                params: f.params.iter().map(ty).collect(),
                optional: f.optional,
                output: ty(&f.output),
            })))
        }
        _ => a.clone(),
    }
}

/// What a bound on each trait implies directly (`#supertraits_implied`), as the
/// type pass knows it.
pub trait Supertraits {
    /// A trait's parameters, and its supertraits, which name them.
    fn direct(&self, t: ItemId) -> Option<(&[ParamId], &[Goal])>;
}

/// An argument of a bound that another bound implies.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Slot {
    /// The argument of the bound that implies it, counted from 0.
    Arg(usize),
    /// A literal, which only Lt and Le take (`#lt_le_supertraits`).
    Literal(Val),
}

/// A bound that another one implies, whatever the arguments of that one are.
type FromSlots = (TraitRef, Vec<Slot>);

/// What a bound on a trait implies, whatever its arguments are.
struct Implied {
    /// Each bound once, the one that implies the rest first.
    bounds: Vec<FromSlots>,
    /// Whether a supertrait has an error, so it may imply more. That can only be
    /// about its own arguments.
    unknown: bool,
}

/// The direct supertraits of a bound on `tr`, whose arguments are `slots`. Each
/// argument of a supertrait is bare (`#supertrait_bare_parameters`), so it is one
/// of those or a literal. One with an error is a [`TraitRef::Error`], with the
/// arguments that it may be about.
fn direct(tr: TraitRef, slots: &[Slot], traits: &dyn Supertraits) -> Vec<FromSlots> {
    let TraitRef::Item(t) = tr else {
        return Vec::new();
    };
    let Some((params, supertraits)) = traits.direct(t) else {
        return Vec::new();
    };
    let slot = |a: &GArg| match a {
        GArg::Ty(Ty::Param(p)) | GArg::Val(Val::Param(p)) => {
            let i = params.iter().position(|q| q == p);
            slots[i.expect("a supertrait names the trait's parameters")].clone()
        }
        GArg::Val(v) => Slot::Literal(v.clone()),
        GArg::Ty(_) => unreachable!("a supertrait that is not bare is an error"),
    };
    let supertrait = |g: &Goal| {
        if g.tr != TraitRef::Error {
            return (g.tr, g.args.iter().map(slot).collect());
        }
        let mut named = HashSet::new();
        g.args.iter().for_each(|a| a.free_params(&mut named));
        let about = params.iter().zip(slots).filter(|(p, _)| named.contains(p));
        (g.tr, about.map(|(_, slot)| slot.clone()).collect())
    };
    supertraits.iter().map(supertrait).collect()
}

/// The arguments of a bound, as `slots` of it.
fn slots_of(args: usize) -> Vec<Slot> {
    (0..args).map(Slot::Arg).collect()
}

/// What `g` implies, at the arguments of `g`.
fn at(g: &Goal, (tr, slots): FromSlots) -> Goal {
    let arg = |slot| match slot {
        Slot::Arg(i) => g.args[i].clone(),
        Slot::Literal(v) => GArg::Val(v),
    };
    Goal {
        tr,
        args: slots.into_iter().map(arg).collect(),
    }
}

/// The bounds that a bound with `args` arguments on `tr` implies, itself
/// included. Two ways may lead to one bound, which counts once.
fn implied(tr: TraitRef, args: usize, traits: &dyn Supertraits) -> Implied {
    let mut bounds = vec![(tr, slots_of(args))];
    let mut seen: HashSet<_> = bounds.iter().cloned().collect();
    let mut unknown = false;
    let mut next = 0;
    while let Some((tr, slots)) = bounds.get(next).cloned() {
        next += 1;
        for bound in direct(tr, &slots, traits) {
            if bound.0 == TraitRef::Error {
                unknown = true;
            } else if seen.insert(bound.clone()) {
                bounds.push(bound);
            }
        }
    }
    Implied { bounds, unknown }
}

/// The bounds that a bound implies through supertraits, each once, without the
/// bound itself. If one of them has an error, there is a [`TraitRef::Error`]
/// too, about what the bound names.
pub fn implied_by(g: &Goal, traits: &dyn Supertraits) -> Vec<Goal> {
    let Implied { bounds, unknown } = implied(g.tr, g.args.len(), traits);
    let filled = bounds.into_iter().skip(1).map(|b| at(g, b));
    let wrong = unknown.then(|| Goal {
        tr: TraitRef::Error,
        args: g.args.clone(),
    });
    filled.chain(wrong).collect()
}

/// A bound and what it implies through supertraits, each once, but no more than
/// `most`. Each supertrait with an error is there, about what it may be about.
/// It goes up from the last supertrait of each trait first.
pub fn with_supertraits(g: &Goal, traits: &dyn Supertraits, most: usize) -> Vec<Goal> {
    let mut seen = HashSet::new();
    let mut goals = Vec::new();
    let mut todo = vec![(g.tr, slots_of(g.args.len()))];
    while let Some(bound) = todo.pop() {
        if goals.len() < most && seen.insert(bound.clone()) {
            todo.extend(direct(bound.0, &bound.1, traits));
            goals.push(at(g, bound));
        }
    }
    goals
}

/// Whether two types are the same type. Two generic function types are the
/// same when they differ only in the names of their parameters, which are
/// compared by position: what each parameter takes is a part of the type
/// (`#generic_function_type`). Their bounds are compared as sets, and what a
/// bound implies is one of them (`#forall_bounds`). So two types that are the
/// same can still differ in `==` and in their hashes.
pub fn same(a: &Ty, b: &Ty, traits: &dyn Supertraits) -> bool {
    Compare::new(true, traits).ty(a, b)
}

pub fn same_arg(a: &GArg, b: &GArg, traits: &dyn Supertraits) -> bool {
    Compare::new(true, traits).arg(a, b)
}

/// Whether two goals ask for the same.
pub fn same_goal(g: &Goal, h: &Goal, traits: &dyn Supertraits) -> bool {
    Compare::new(true, traits).goal(g, h)
}

/// Whether two arguments are the same, or can be, as [`fits`] says it of types.
pub fn fits_arg(a: &GArg, b: &GArg, traits: &dyn Supertraits) -> bool {
    Compare::new(false, traits).arg(a, b)
}

/// How two types are compared.
#[derive(Clone, Copy)]
struct Compare<'t> {
    /// Whether they are the same. If not, whether they can be: an error inside
    /// one may stand for any type, or for a value ([`without_expressions`]).
    exact: bool,
    /// How many parameters the forall lists around both have.
    depth: u32,
    traits: &'t dyn Supertraits,
}

impl<'t> Compare<'t> {
    fn new(exact: bool, traits: &'t dyn Supertraits) -> Compare<'t> {
        Compare {
            exact,
            depth: 0,
            traits,
        }
    }

    fn ty(self, a: &Ty, b: &Ty) -> bool {
        match (a, b) {
            (Ty::Error, _) | (_, Ty::Error) if !self.exact => true,
            (Ty::Fn(x), Ty::Fn(y)) => {
                // their kinds, and so their lengths
                let kinds = y.forall.iter().map(|p| p.kind);
                if !x.forall.iter().map(|p| p.kind).eq(kinds)
                    || x.params.len() != y.params.len()
                    || x.optional != y.optional
                {
                    return false;
                }
                // Both lists get parameters of their own. A type may hold two
                // copies of one list, with the same parameters, so with those of
                // either list a list inside could capture them.
                let own = x.forall.iter().zip(self.depth..);
                let own: Vec<ParamId> = own.map(|(p, n)| ParamId::compared(n, p.kind)).collect();
                let inside = Compare {
                    depth: self.depth + own.len() as u32,
                    ..self
                };
                let renamed;
                let (x, y) = if own.is_empty() {
                    (&**x, &**y)
                } else {
                    renamed = (rename_params(x, &own), rename_params(y, &own));
                    (&renamed.0, &renamed.1)
                };
                let unknown = x.has_wrong_bound() || y.has_wrong_bound();
                let mut params = x.params.iter().zip(&y.params);
                params.all(|(p, q)| inside.ty(p, q))
                    && inside.ty(&x.output, &y.output)
                    && (!self.exact && unknown || inside.bounds(&x.bounds, &y.bounds))
            }
            (Ty::Adt(x, xs), Ty::Adt(y, ys)) => {
                let mut args = xs.iter().zip(ys);
                x == y && xs.len() == ys.len() && args.all(|(a, b)| self.arg(a, b))
            }
            _ => a == b,
        }
    }

    fn arg(self, a: &GArg, b: &GArg) -> bool {
        match (a, b) {
            (GArg::Ty(x), GArg::Ty(y)) => self.ty(x, y),
            (GArg::Val(x), GArg::Val(y)) => x == y,
            (GArg::Ty(t), GArg::Val(_)) | (GArg::Val(_), GArg::Ty(t)) => {
                !self.exact && t.is_error()
            }
        }
    }

    fn goal(self, g: &Goal, h: &Goal) -> bool {
        let mut args = g.args.iter().zip(&h.args);
        g.tr == h.tr && g.args.len() == h.args.len() && args.all(|(a, b)| self.arg(a, b))
    }

    /// Whether each bound of either list is one of the other's, or is implied by
    /// one of them (`#forall_bounds`). If not `exact`, a bound with an error is
    /// one of those that it may be.
    fn bounds(self, xs: &[Goal], ys: &[Goal]) -> bool {
        let mut pairs = Pairs::new(self, xs, ys);
        let mut left = (vec![true; xs.len()], vec![true; ys.len()]);
        for (i, g) in xs.iter().enumerate() {
            for (j, h) in ys.iter().enumerate() {
                let same = match pairs.nested {
                    false => self.goal(g, h),
                    true => pairs.same_goal(i, j),
                };
                if same {
                    left.0[i] = false;
                    left.1[j] = false;
                }
            }
        }
        pairs.implied(&left.0, false) && pairs.implied(&left.1, true)
    }
}

/// Two lists of bounds that are compared. A bound may hold a function type with
/// bounds of its own, and so on down, and what a bound implies has the same
/// arguments again. So the answer for each pair of arguments is kept, or it would
/// be worked out twice at every level.
struct Pairs<'a> {
    how: Compare<'a>,
    xs: &'a [Goal],
    ys: &'a [Goal],
    /// Whether there is such a function type. If not, nothing is kept.
    nested: bool,
    known: HashMap<[usize; 4], bool>,
}

impl<'a> Pairs<'a> {
    fn new(how: Compare<'a>, xs: &'a [Goal], ys: &'a [Goal]) -> Pairs<'a> {
        let mut nested = false;
        for a in xs.iter().chain(ys).flat_map(|g| &g.args) {
            if let GArg::Ty(t) = a {
                t.walk(&mut |t| nested |= matches!(t, Ty::Fn(f) if !f.bounds.is_empty()));
            }
        }
        Pairs {
            how,
            xs,
            ys,
            nested,
            known: HashMap::new(),
        }
    }

    /// Compares argument `k` of bound `i` of `xs` with argument `l` of bound `j`
    /// of `ys`.
    fn same(&mut self, (i, k): (usize, usize), (j, l): (usize, usize)) -> bool {
        let (a, b) = (&self.xs[i].args[k], &self.ys[j].args[l]);
        if !self.nested {
            return self.how.arg(a, b);
        }
        let how = self.how;
        let known = self.known.entry([i, k, j, l]);
        *known.or_insert_with(|| how.arg(a, b))
    }

    /// Compares bound `i` of `xs` with bound `j` of `ys`.
    fn same_goal(&mut self, i: usize, j: usize) -> bool {
        let (g, h) = (&self.xs[i], &self.ys[j]);
        g.tr == h.tr
            && g.args.len() == h.args.len()
            && (0..g.args.len()).all(|k| self.same((i, k), (j, k)))
    }

    /// Whether bound `i` of `xs` is what bound `j` of `ys` implies with `slots`,
    /// or the other way round if `turned`. They are of one trait.
    fn is_implied(&mut self, i: usize, j: usize, slots: &[Slot], turned: bool) -> bool {
        let g = match turned {
            false => &self.xs[i],
            true => &self.ys[i],
        };
        g.args.len() == slots.len()
            && slots.iter().zip(&g.args).enumerate().all(|(k, (slot, a))| {
                match (slot, a) {
                    (Slot::Arg(l), _) if turned => self.same((j, *l), (i, k)),
                    (Slot::Arg(l), _) => self.same((i, k), (j, *l)),
                    (Slot::Literal(v), GArg::Val(x)) => v == x,
                    // it may stand for a value
                    (Slot::Literal(_), GArg::Ty(t)) => !self.how.exact && t.is_error(),
                }
            })
    }

    /// Whether each bound of `xs` that is `left` is implied by one of `ys`, or
    /// the other way round if `turned`. A trait whose supertraits have an error
    /// may imply any bound about its own arguments. Its report is enough.
    fn implied(&mut self, left: &[bool], turned: bool) -> bool {
        if !left.contains(&true) {
            return true;
        }
        let (gs, hs) = match turned {
            false => (self.xs, self.ys),
            true => (self.ys, self.xs),
        };
        let mut by_trait = HashMap::new();
        for h in hs {
            let of = || implied(h.tr, h.args.len(), self.how.traits);
            by_trait.entry(h.tr).or_insert_with(of);
        }
        let implied: Vec<&Implied> = hs.iter().map(|h| &by_trait[&h.tr]).collect();
        let mut left = (0..gs.len()).filter(|i| left[*i]);
        left.all(|i| {
            let g = &gs[i];
            (0..hs.len()).any(|j| {
                let mut bounds = implied[j].bounds.iter().skip(1);
                let mut about_it = |k: usize| {
                    (0..hs[j].args.len()).any(|l| match turned {
                        false => self.same((i, k), (j, l)),
                        true => self.same((j, l), (i, k)),
                    })
                };
                let literal = |a: &GArg| matches!(a, GArg::Val(Val::Nat(_) | Val::Bool(_)));
                implied[j].unknown && (0..g.args.len()).all(|k| literal(&g.args[k]) || about_it(k))
                    || bounds.any(|(tr, slots)| *tr == g.tr && self.is_implied(i, j, slots, turned))
            })
        })
    }
}

/// A generic function type with its forall list renamed to `to`. No forall list
/// inside `f` may have a parameter of `to`, since it would capture it. The
/// caller sees to that: with new parameters, with those of a comparison
/// ([`ParamId::compared`]), or by a look at the result ([`fill_errors`]).
pub fn rename_params(f: &FnTy, to: &[ParamId]) -> FnTy {
    let s: Subst = f.forall.iter().copied().zip(param_args(to)).collect();
    FnTy {
        forall: to.to_vec(),
        bounds: f.bounds.iter().map(|b| b.subst(&s)).collect(),
        params: f.params.iter().map(|p| p.subst(&s)).collect(),
        optional: f.optional,
        output: f.output.subst(&s),
    }
}

/// Whether a value of type `found` fits where `want` is expected. Never
/// fits everywhere (`#never_fits_anywhere`). An error has a report, so it fits
/// everywhere too. Of a type with an error inside, the rest is compared.
pub fn fits(found: &Ty, want: &Ty, traits: &dyn Supertraits) -> bool {
    matches!(found, Ty::Never) || Compare::new(false, traits).ty(found, want)
}

/// The type that stands for two that fit each other, such as those of two
/// branches: `a`, but with what `b` says where `a` has an error. A Never says
/// nothing of the other type (`#never_fits_anywhere`).
pub fn merge(a: &Ty, b: &Ty, traits: &dyn Supertraits) -> Ty {
    match (a, b) {
        (Ty::Never, _) => b.clone(),
        (_, Ty::Never) => a.clone(),
        _ => fill_errors(a, b, traits),
    }
}

/// `a` with each error in it replaced by what `b`, which fits it, has there.
/// Without an error it is `a`, with the names of its parameters. A forall list
/// with an error under it takes the parameters of b's list if that can't take
/// its own. Its bounds are b's if all of those are known, or if one of its own
/// is wrong. Otherwise each takes what the bounds of b that it may be agree on
/// ([`fill_bounds`]).
fn fill_errors(a: &Ty, b: &Ty, traits: &dyn Supertraits) -> Ty {
    match (a, b) {
        (Ty::Error, _) => b.clone(),
        (Ty::Fn(x), Ty::Fn(y)) => {
            if !a.has_error() {
                return a.clone();
            }
            // `f`, whose type is `t`, with the forall list `to`, unless a
            // parameter would then belong to another list
            let rename = |f: &FnTy, t: &Ty, to: &[ParamId]| {
                if f.forall == to {
                    return Some(f.clone());
                }
                let f = rename_params(f, to);
                same(&Ty::Fn(Box::new(f.clone())), t, traits).then_some(f)
            };
            let (mut f, y) = if let Some(y) = rename(y, b, &x.forall) {
                ((**x).clone(), y)
            } else if let Some(x) = rename(x, a, &y.forall) {
                (x, (**y).clone())
            } else {
                // Neither list can take the other's parameters, so every error
                // under a's stays. An error fits anything, so a third type
                // that differs from b there then passes.
                return a.clone();
            };
            for (p, q) in f.params.iter_mut().zip(&y.params) {
                *p = fill_errors(p, q, traits);
            }
            f.output = fill_errors(&f.output, &y.output, traits);
            let known = |bounds: &[Goal]| !bounds.iter().any(Goal::has_error);
            if f.has_wrong_bound() || !known(&f.bounds) && known(&y.bounds) {
                f.bounds = y.bounds;
            } else if !known(&f.bounds)
                && let Some(filled) = fill_bounds(&f.bounds, &y.bounds, traits)
                && Compare::new(false, traits).bounds(&filled, &y.bounds)
            {
                // else one that is filled in may not meet another of b's now,
                // which it met when it could still be any
                f.bounds = filled;
            }
            Ty::Fn(Box::new(f))
        }
        (Ty::Adt(adt, xs), Ty::Adt(_, ys)) => Ty::Adt(*adt, fill_args(xs, ys, traits)),
        _ => a.clone(),
    }
}

/// The bounds `xs` with each error in them replaced by what the bounds that it
/// may be, of `ys` and of what they imply, have there. A bound stays as it is if
/// they do not all say the same. None if one of them has an error as a whole, as
/// it may be the one.
fn fill_bounds(xs: &[Goal], ys: &[Goal], traits: &dyn Supertraits) -> Option<Vec<Goal>> {
    let implied: Vec<Implied> = ys
        .iter()
        .map(|h| implied(h.tr, h.args.len(), traits))
        .collect();
    if ys.iter().any(|h| h.tr == TraitRef::Error) || implied.iter().any(|h| h.unknown) {
        return None;
    }
    let mut pairs = Pairs::new(Compare::new(false, traits), xs, ys);
    // each pair of arguments is filled in once, as it is compared once
    let mut args: HashMap<[usize; 4], GArg> = HashMap::new();
    let mut fill = |i: usize, g: &Goal| {
        let mut one: Option<Goal> = None;
        for (j, h) in implied.iter().enumerate() {
            for (tr, slots) in &h.bounds {
                if *tr != g.tr || !pairs.is_implied(i, j, slots, false) {
                    continue;
                }
                let arg = |(k, slot): (usize, &Slot)| match slot {
                    Slot::Arg(l) => {
                        let fill = || fill_arg(&g.args[k], &ys[j].args[*l], traits);
                        args.entry([i, k, j, *l]).or_insert_with(fill).clone()
                    }
                    Slot::Literal(v) => GArg::Val(v.clone()),
                };
                let filled = Goal {
                    tr: g.tr,
                    args: slots.iter().enumerate().map(arg).collect(),
                };
                match &one {
                    None => one = Some(filled),
                    Some(one) if same_goal(one, &filled, traits) => {}
                    Some(_) => return None,
                }
            }
        }
        one
    };
    let filled = xs.iter().enumerate().map(|(i, g)| match g.has_error() {
        true => fill(i, g).unwrap_or_else(|| g.clone()),
        false => g.clone(),
    });
    Some(filled.collect())
}

fn fill_args(xs: &[GArg], ys: &[GArg], traits: &dyn Supertraits) -> Vec<GArg> {
    let pairs = xs.iter().zip(ys);
    pairs.map(|(x, y)| fill_arg(x, y, traits)).collect()
}

fn fill_arg(a: &GArg, b: &GArg, traits: &dyn Supertraits) -> GArg {
    match (a, b) {
        (GArg::Ty(Ty::Error), _) => b.clone(),
        (GArg::Ty(x), GArg::Ty(y)) => GArg::Ty(fill_errors(x, y, traits)),
        _ => a.clone(),
    }
}

/// Matches `pattern` against `actual`, binding the parameters in `vars`
/// that `pattern` holds bare (`#settled_by_arguments`). A value parameter
/// inside an expression is never settled by matching: 4 against (+ N 1) is
/// solving, not matching. What does not match is left to the caller, which
/// compares the two types once every parameter is filled in. A parameter
/// bound twice to different arguments is a conflict, returned as the
/// parameter, what it was bound to and what it met. An argument of type Never
/// fits any parameter (`#never_fits_anywhere`), so it settles none. A type that
/// holds Never, such as `[List Never]`, is like any other. An error settles
/// nothing, wherever it is.
pub fn match_ty(
    pattern: &Ty,
    actual: &Ty,
    vars: &HashSet<ParamId>,
    out: &mut Subst,
    traits: &dyn Supertraits,
) -> Result<(), (ParamId, GArg, GArg)> {
    if matches!(actual, Ty::Never) {
        return Ok(());
    }
    match_in(pattern, actual, vars, false, out, traits)
}

/// Matches a type as [`match_ty`] does, but a Never or an error settles a
/// parameter like any other type. The inputs and outputs of an impl must be
/// the same types (`#lookup_by_inputs`), so a Never does not fit any other.
pub fn match_exact(
    pattern: &Ty,
    actual: &Ty,
    vars: &HashSet<ParamId>,
    out: &mut Subst,
    traits: &dyn Supertraits,
) -> Result<(), (ParamId, GArg, GArg)> {
    match_in(pattern, actual, vars, true, out, traits)
}

fn match_in(
    pattern: &Ty,
    actual: &Ty,
    vars: &HashSet<ParamId>,
    exact: bool,
    out: &mut Subst,
    traits: &dyn Supertraits,
) -> Result<(), (ParamId, GArg, GArg)> {
    match (pattern, actual) {
        (_, Ty::Error) if !exact => Ok(()),
        (Ty::Param(p), _) if vars.contains(p) => {
            bind(*p, GArg::Ty(actual.clone()), exact, out, traits)
        }
        (Ty::Adt(a, xs), Ty::Adt(b, ys)) if a == b && xs.len() == ys.len() => {
            for (x, y) in xs.iter().zip(ys) {
                match (x, y) {
                    (GArg::Ty(x), GArg::Ty(y)) => match_in(x, y, vars, exact, out, traits)?,
                    (GArg::Val(Val::Param(p)), GArg::Val(v)) if vars.contains(p) => {
                        bind(*p, GArg::Val(v.clone()), exact, out, traits)?
                    }
                    _ => {}
                }
            }
            Ok(())
        }
        (Ty::Fn(f), Ty::Fn(g))
            if f.forall.is_empty() && g.forall.is_empty() && f.params.len() == g.params.len() =>
        {
            for (x, y) in f.params.iter().zip(&g.params) {
                match_in(x, y, vars, exact, out, traits)?;
            }
            match_in(&f.output, &g.output, vars, exact, out, traits)
        }
        _ => Ok(()),
    }
}

fn bind(
    p: ParamId,
    value: GArg,
    exact: bool,
    out: &mut Subst,
    traits: &dyn Supertraits,
) -> Result<(), (ParamId, GArg, GArg)> {
    let value = match out.get(&p) {
        None => value,
        // an error settles nothing, so the other type may say more there
        Some(old)
            if matches!(old, GArg::Ty(Ty::Error))
                || Compare::new(exact, traits).arg(old, &value) =>
        {
            fill_arg(old, &value, traits)
        }
        Some(old) => return Err((p, old.clone(), value)),
    };
    out.insert(p, value);
    Ok(())
}

/// How a type's names are shown.
pub trait Namer {
    fn param_name(&self, p: ParamId) -> String;
    fn item_name(&self, id: ItemId) -> String;
}

/// A type as messages write it: `[List i32]`, `[u32 -> u32]`,
/// `[[forall T] T -> T]`.
pub fn show(t: &Ty, n: &dyn Namer) -> String {
    let mut s = String::new();
    write_ty(&mut s, t, n, false);
    s
}

pub fn show_arg(a: &GArg, n: &dyn Namer) -> String {
    let mut s = String::new();
    match a {
        GArg::Ty(t) => write_ty(&mut s, t, n, false),
        GArg::Val(v) => write_val(&mut s, v, n),
    }
    s
}

/// A type or value argument, as [`show_arg`] writes it, in one pair of
/// brackets (`#one_argument_per_bracket`). An applied type and a function
/// type have their own, and nothing else starts with one.
pub fn bracketed(arg: String) -> String {
    if arg.starts_with('[') {
        arg
    } else {
        format!("[{arg}]")
    }
}

pub fn show_goal(g: &Goal, n: &dyn Namer) -> String {
    if g.tr == TraitRef::Error {
        return "?".into(); // as an error type
    }
    let mut s = String::from("[");
    s.push_str(&trait_name(g.tr, n));
    for a in &g.args {
        s.push(' ');
        match a {
            GArg::Ty(t) => write_ty(&mut s, t, n, true),
            GArg::Val(v) => write_val(&mut s, v, n),
        }
    }
    s.push(']');
    s
}

pub fn trait_name(t: TraitRef, n: &dyn Namer) -> String {
    match t {
        TraitRef::Item(id) => n.item_name(id),
        TraitRef::Lt => "Lt".into(),
        TraitRef::Le => "Le".into(),
        TraitRef::Error => "?".into(),
    }
}

pub fn adt_name(a: Adt, n: &dyn Namer) -> String {
    match a {
        Adt::List => "List".into(),
        Adt::Array => "Array".into(),
        Adt::Map => "Map".into(),
        Adt::Box => "Box".into(),
        Adt::Option => "Option".into(),
        Adt::Result => "Result".into(),
        Adt::Pair => "Pair".into(),
        Adt::ParseError => "ParseError".into(),
        Adt::Item(id) => n.item_name(id),
    }
}

/// `nested`: the type is an argument inside brackets, where a type with
/// arguments still takes its own brackets.
fn write_ty(s: &mut String, t: &Ty, n: &dyn Namer, _nested: bool) {
    match t {
        Ty::Num(k) => s.push_str(k.as_str()),
        Ty::Bool => s.push_str("bool"),
        Ty::Char => s.push_str("char"),
        Ty::Str => s.push_str("string"),
        Ty::Unit => s.push_str("Unit"),
        Ty::Never => s.push_str("Never"),
        Ty::Error => s.push('?'),
        Ty::Param(p) => s.push_str(&n.param_name(*p)),
        Ty::Adt(a, args) => {
            if args.is_empty() {
                s.push_str(&adt_name(*a, n));
                return;
            }
            s.push('[');
            s.push_str(&adt_name(*a, n));
            for g in args {
                s.push(' ');
                match g {
                    GArg::Ty(t) => write_ty(s, t, n, true),
                    GArg::Val(v) => write_val(s, v, n),
                }
            }
            s.push(']');
        }
        Ty::Fn(f) => {
            s.push('[');
            if !f.forall.is_empty() {
                s.push_str("[forall");
                for p in &f.forall {
                    let name = n.param_name(*p);
                    // #value_parameter_syntax
                    let _ = match p.kind {
                        Kind::Type => write!(s, " {name}"),
                        Kind::Usize => write!(s, " ({name} : usize)"),
                        Kind::Bool => write!(s, " ({name} : bool)"),
                    };
                }
                if !f.bounds.is_empty() {
                    s.push_str(" with");
                    for b in &f.bounds {
                        s.push(' ');
                        s.push_str(&show_goal(b, n));
                    }
                }
                s.push_str("] ");
            }
            let total = f.params.len();
            for (i, p) in f.params.iter().enumerate() {
                write_ty(s, p, n, true);
                if i >= total - f.optional {
                    s.push_str(" = _");
                }
                s.push(' ');
            }
            s.push_str("-> ");
            write_ty(s, &f.output, n, true);
            s.push(']');
        }
    }
}

fn write_val(s: &mut String, v: &Val, n: &dyn Namer) {
    match v {
        Val::Nat(k) => {
            let _ = write!(s, "{k}");
        }
        Val::Bool(b) => {
            let _ = write!(s, "{b}");
        }
        Val::Param(p) => s.push_str(&n.param_name(*p)),
        Val::Op(op, xs) => {
            // #normal_form: literals first, then names in alphabetical
            // order. A Val holds no names, so its own order is another
            let mut shown: Vec<(u8, String)> = xs
                .iter()
                .map(|x| {
                    let rank = match x {
                        Val::Nat(_) | Val::Bool(_) => 0,
                        Val::Param(_) => 1,
                        Val::Op(..) => 2,
                    };
                    let mut text = String::new();
                    write_val(&mut text, x, n);
                    (rank, text)
                })
                .collect();
            if !matches!(op, ValOp::Sub | ValOp::Not) {
                shown.sort();
            }
            s.push('(');
            s.push_str(op.as_str());
            for (_, text) in &shown {
                s.push(' ');
                s.push_str(text);
            }
            s.push(')');
        }
    }
}

/// The numerical types' families and ranges (`#fixed_size_integers`,
/// `#size_types`, `#big_types`).
pub mod num {
    use syntax::token::NumType;

    pub fn is_int(t: NumType) -> bool {
        !t.is_float()
    }

    pub fn is_signed(t: NumType) -> bool {
        use NumType::*;
        matches!(t, I8 | I16 | I32 | I64 | I128 | I256 | Ibig | Isize) || t.is_float()
    }

    pub fn is_big(t: NumType) -> bool {
        matches!(t, NumType::Ubig | NumType::Ibig)
    }

    /// The width in bits of a fixed-size integer, a size type taken at 32,
    /// the narrowest target (`#size_types_checked_at_32`).
    pub fn checked_width(t: NumType) -> Option<u32> {
        use NumType::*;
        Some(match t {
            U8 | I8 => 8,
            U16 | I16 => 16,
            U32 | I32 | Usize | Isize => 32,
            U64 | I64 => 64,
            U128 | I128 => 128,
            U256 | I256 => 256,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // These say it of a program with no supertraits
    const NONE: &Table = &Table(Vec::new());

    fn same(a: &Ty, b: &Ty) -> bool {
        super::same(a, b, NONE)
    }

    fn same_arg(a: &GArg, b: &GArg) -> bool {
        super::same_arg(a, b, NONE)
    }

    fn fits(a: &Ty, b: &Ty) -> bool {
        super::fits(a, b, NONE)
    }

    fn fits_arg(a: &GArg, b: &GArg) -> bool {
        super::fits_arg(a, b, NONE)
    }

    fn merge(a: &Ty, b: &Ty) -> Ty {
        super::merge(a, b, NONE)
    }

    fn p(n: u32) -> Val {
        Val::Param(ParamId {
            index: n,
            kind: Kind::Usize,
        })
    }

    fn op(o: ValOp, xs: Vec<Val>) -> Val {
        Val::Op(o, xs)
    }

    #[test]
    fn normal_forms() {
        // #normal_form
        let n = p(0);
        let m = p(1);
        assert_eq!(
            op(ValOp::Add, vec![n.clone(), Val::Nat(2), Val::Nat(3)]).normalize(),
            Ok(op(ValOp::Add, vec![Val::Nat(5), n.clone()]))
        );
        assert_eq!(
            op(ValOp::Add, vec![m.clone(), n.clone()]).normalize(),
            op(ValOp::Add, vec![n.clone(), m.clone()]).normalize()
        );
        assert_eq!(
            op(ValOp::Max, vec![n.clone(), Val::Nat(0)]).normalize(),
            Ok(n.clone())
        );
        assert_eq!(
            op(ValOp::Min, vec![n.clone(), Val::Nat(0)]).normalize(),
            Ok(Val::Nat(0))
        );
        assert_eq!(
            op(ValOp::Sub, vec![n.clone(), n.clone()]).normalize(),
            Ok(Val::Nat(0))
        );
        assert_eq!(
            op(ValOp::Add, vec![Val::Nat(2), Val::Nat(3)]).normalize(),
            Ok(Val::Nat(5))
        );
        assert_eq!(
            op(ValOp::Sub, vec![Val::Nat(2), Val::Nat(5)]).normalize(),
            Err(ValError::Underflow)
        );
    }

    #[test]
    fn nested_expressions_flatten() {
        // #nested_expressions_flatten
        let (n, m, l) = (p(0), p(1), p(2));
        let nm = op(ValOp::Add, vec![n.clone(), m.clone()]);
        assert_eq!(
            op(ValOp::Add, vec![nm.clone(), l.clone()]).normalize(),
            Ok(op(ValOp::Add, vec![n.clone(), m.clone(), l.clone()]))
        );
        let n1 = op(ValOp::Add, vec![n.clone(), Val::Nat(1)]);
        assert_eq!(
            op(ValOp::Sub, vec![n1, Val::Nat(1)]).normalize(),
            Ok(n.clone())
        );
        let nm_minus = op(ValOp::Sub, vec![nm, Val::Nat(1)]);
        assert!(!nm_minus.normalize().unwrap().is_flat());
        let n_minus = op(ValOp::Sub, vec![n.clone(), Val::Nat(1)]);
        assert_eq!(
            op(ValOp::Sub, vec![n_minus, Val::Nat(1)]).normalize(),
            Ok(op(ValOp::Sub, vec![n.clone(), Val::Nat(2)]))
        );
        let b = p(3);
        let nn = op(ValOp::Not, vec![op(ValOp::Not, vec![b.clone()])]);
        assert_eq!(nn.normalize(), Ok(b));
    }

    #[test]
    fn literal_offsets_combine_on_both_sides() {
        // #nested_expressions_flatten
        let (n, m) = (p(0), p(1));
        let nat = Val::Nat;
        let add = |x: &Val, y: &Val| op(ValOp::Add, vec![x.clone(), y.clone()]);
        let sub = |x: &Val, y: &Val| op(ValOp::Sub, vec![x.clone(), y.clone()]);
        let less = |c: u64, x: &Val| sub(&nat(c), x);
        // a sum is the same in either order
        let turned = |v: &Val| match v {
            Val::Op(ValOp::Add, xs) => add(&xs[1], &xs[0]),
            v => v.clone(),
        };
        let flat = [
            (add(&less(8, &n), &nat(1)), less(9, &n)),
            (less(9, &add(&n, &nat(1))), less(8, &n)),
            (less(9, &sub(&n, &nat(1))), less(10, &n)),
            (less(9, &less(3, &n)), add(&nat(6), &n)),
            (less(3, &less(9, &n)), sub(&n, &nat(6))),
            (less(9, &less(9, &n)), n.clone()),
            (sub(&less(9, &n), &nat(2)), less(7, &n)),
            (sub(&add(&n, &nat(1)), &add(&m, &nat(1))), sub(&n, &m)),
            (add(&less(8, &n), &sub(&m, &nat(8))), sub(&m, &n)),
            (sub(&add(&n, &nat(5)), &less(5, &m)), add(&n, &m)),
            (less(2, &add(&n, &nat(2))), less(0, &n)),
        ];
        for (v, want) in flat {
            assert_eq!(v.normalize(), Ok(want.clone()), "{v:?}");
            assert_eq!(turned(&v).normalize(), Ok(want), "{v:?}");
        }
        let nested = [
            less(9, &add(&n, &m)),
            sub(&less(9, &n), &m),
            add(&less(8, &n), &less(8, &m)),
            add(&less(8, &n), &m),
            add(&sub(&n, &m), &nat(1)),
            sub(&sub(&n, &nat(1)), &m),
        ];
        for v in nested {
            let one = v.normalize().unwrap();
            assert!(!one.is_flat(), "{v:?}");
            assert_eq!(one.normalize(), Ok(one.clone()), "{v:?}");
            assert_eq!(turned(&v).normalize(), Ok(one), "{v:?}");
        }
        // below 0 whatever n is
        for v in [less(1, &add(&n, &nat(3))), sub(&less(2, &n), &nat(5))] {
            assert_eq!(v.normalize(), Err(ValError::Underflow), "{v:?}");
        }
        // no signature can hold the literal
        assert_eq!(
            add(&less(8, &n), &nat(USIZE_KIND_MAX)).normalize(),
            Err(ValError::Nested)
        );
    }

    #[test]
    fn a_value_that_fits_for_no_parameter() {
        // #value_argument_fits_kind
        let (n, m) = (p(0), p(1));
        let nat = Val::Nat;
        let max = USIZE_KIND_MAX;
        let add = |x: &Val, y: &Val| op(ValOp::Add, vec![x.clone(), y.clone()]);
        let sub = |x: &Val, y: &Val| op(ValOp::Sub, vec![x.clone(), y.clone()]);
        let (under, over) = (Err(ValError::Underflow), Err(ValError::Overflow));
        // each limit, and one past it
        let cases = [
            (sub(&n, &nat(max)), Ok(())),
            (sub(&sub(&n, &nat(max)), &nat(1)), under),
            (
                sub(&sub(&add(&n, &m), &nat(max)), &nat(1)),
                Err(ValError::Nested),
            ),
            (sub(&nat(0), &n), Ok(())),
            (sub(&nat(1), &add(&n, &nat(2))), under),
            (add(&nat(max), &n), Ok(())),
            (add(&add(&nat(max), &n), &nat(1)), over),
            (add(&sub(&nat(max), &n), &nat(max)), Err(ValError::Nested)),
            (
                op(ValOp::Add, vec![sub(&nat(max), &n), nat(max), nat(1)]),
                over,
            ),
            (add(&nat(max), &nat(1)), over),
            (sub(&nat(2), &nat(5)), under),
        ];
        for (v, want) in cases {
            assert_eq!(v.normalize().map(|_| ()), want, "{v:?}");
            let fault = want.err().map(|e| (v.clone(), e));
            assert_eq!(v.fault(), fault, "{v:?}");
        }
        // the innermost part that does not fit, but not one that only nests
        let low = sub(&nat(2), &nat(5));
        let max_n = op(ValOp::Max, vec![nat(3), n.clone()]);
        for v in [
            add(&low, &nat(9)),
            op(ValOp::Min, vec![nat(0), low.clone()]),
            add(&add(&sub(&max_n, &m), &low), &nat(max)),
        ] {
            assert_eq!(v.fault(), Some((low.clone(), ValError::Underflow)), "{v:?}");
        }
        let v = sub(&add(&max_n, &nat(1)), &m);
        assert_eq!(v.fault(), Some((v.clone(), ValError::Nested)));
    }

    #[test]
    fn expressions_are_found_and_left_out() {
        // #where_expressions_appear
        let n = GArg::Val(p(0));
        let sum = op(ValOp::Add, vec![Val::Nat(1), p(0)]);
        let more = GArg::Val(sum.clone());
        let error = GArg::Ty(Ty::Error);
        let array = |len: &GArg| Ty::Adt(Adt::Array, vec![GArg::Ty(Ty::Bool), len.clone()]);
        // a function type, with the length in a parameter, the output or a
        // bound, inside a type or by itself
        let func = |param: &GArg, output: &GArg, bound: &GArg| {
            let mut f = Ty::func(vec![array(param)], array(output));
            if let Ty::Fn(f) = &mut f {
                let goal = |a: GArg| Goal {
                    tr: TraitRef::Le,
                    args: vec![GArg::Val(Val::Nat(1)), a],
                };
                f.bounds = vec![goal(n.clone()), goal(bound.clone())];
            }
            GArg::Ty(Ty::list(f))
        };
        let cases = [
            (more.clone(), error.clone(), false),
            (GArg::Ty(array(&more)), GArg::Ty(array(&error)), false),
            (func(&more, &n, &n), func(&error, &n, &n), false),
            (func(&n, &more, &n), func(&n, &error, &n), false),
            (func(&n, &n, &more), func(&n, &n, &error), true),
            (
                func(&n, &n, &GArg::Ty(array(&more))),
                func(&n, &n, &GArg::Ty(array(&error))),
                true,
            ),
        ];
        for (a, without, in_bound) in cases {
            assert_eq!(expression(&a), Some(sum.clone()), "{a:?}");
            assert_eq!(without_expressions(&a), without, "{a:?}");
            assert_eq!(expression(&without), None, "{a:?}");
            assert!(fits_arg(&a, &without) && !same_arg(&a, &without), "{a:?}");
            assert_eq!(fill_arg(&without, &a, NONE), a);
            if let GArg::Ty(t) = &a {
                let found = expression_in_bound(t);
                assert_eq!(found.is_some(), in_bound, "{a:?}");
            }
        }
        for a in [n.clone(), GArg::Ty(array(&n)), func(&n, &n, &n)] {
            assert_eq!(expression(&a), None, "{a:?}");
            assert_eq!(without_expressions(&a), a);
        }
    }

    #[test]
    fn a_forall_list_inside_its_own_copy() {
        // #generic_function_type
        // [[forall own] own item -> u8]
        let list = |own: ParamId, item: Ty| {
            let mut f = Ty::func(vec![Ty::Param(own), item], Ty::Num(NumType::U8));
            if let Ty::Fn(f) = &mut f {
                f.forall = vec![own];
            }
            f
        };
        let kind = Kind::Type;
        let [t, a, b] = [0, 1, 2].map(|index| ParamId { index, kind });
        let of = |own: ParamId, inner: ParamId, first: ParamId| {
            // the inner list's own first parameter is `first`
            let Ty::Fn(mut f) = list(inner, Ty::Bool) else {
                unreachable!()
            };
            f.params[0] = Ty::Param(first);
            list(own, Ty::Fn(f))
        };
        let copied = of(t, t, t);
        let inner = of(a, b, b);
        let outer = of(a, b, a);
        let both = |x: &Ty, y: &Ty, want: bool| {
            for (x, y) in [(x, y), (y, x)] {
                assert_eq!(same(x, y), want, "{x:?} {y:?}");
                assert_eq!(fits(x, y), want, "{x:?} {y:?}");
            }
        };
        both(&copied, &copied, true);
        both(&copied, &inner, true);
        both(&copied, &outer, false);
        both(&inner, &outer, false);
        // a list that takes its parameter from another place
        both(&list(t, Ty::Param(t)), &list(a, Ty::Param(b)), false);

        // an error beside such a copy: what stands for both fits both
        let error = list(t, list(t, Ty::Error));
        let other = list(a, list(t, Ty::Param(a)));
        for (x, y) in [(&error, &other), (&other, &error)] {
            assert!(fits(x, y));
            let one = merge(x, y);
            assert!(fits(&one, x) && fits(&one, y), "{one:?}");
        }
        // an inner list that would capture what is filled in takes the names of
        // the other type's list
        let apart = list(a, list(b, Ty::Param(a)));
        let filled = list(t, list(b, Ty::Param(t)));
        assert_eq!(merge(&error, &apart), filled);
        assert_eq!(merge(&list(t, list(b, Ty::Error)), &apart), filled);
        // the names are those of the first type if it has no error
        let crossed = of(t, a, t);
        for (x, y) in [(&outer, &crossed), (&crossed, &outer), (&apart, &error)] {
            assert!(fits(x, y));
            assert_eq!(merge(x, y), *x);
        }
        // each has a list inside that would capture the parameter of the other
        let pair = |x: Ty, y: Ty| Ty::func(vec![x, y], Ty::Bool);
        let error = list(t, list(a, pair(Ty::Param(t), Ty::Error)));
        let other = list(a, list(t, pair(Ty::Param(a), Ty::Bool)));
        assert!(fits(&error, &other));
        assert_eq!(merge(&error, &other), error);
    }

    /// `[[forall T U with bounds] T U -> u8]`.
    fn bounded(bounds: &[Goal]) -> Ty {
        let kind = Kind::Type;
        let forall = [0, 1].map(|index| ParamId { index, kind });
        let mut f = Ty::func(
            forall.iter().map(|p| Ty::Param(*p)).collect(),
            Ty::Num(NumType::U8),
        );
        if let Ty::Fn(f) = &mut f {
            f.forall = forall.to_vec();
            f.bounds = bounds.to_vec();
        }
        f
    }

    fn bound(tr: u32, args: &[Ty]) -> Goal {
        Goal {
            tr: TraitRef::Item(ItemId(tr)),
            args: args.iter().cloned().map(GArg::Ty).collect(),
        }
    }

    /// Traits by index: how many parameters each has, all types, and its
    /// supertraits, whose arguments [`own`] gives.
    struct Table(Vec<(Vec<ParamId>, Vec<Goal>)>);

    impl Table {
        fn new(traits: &[(usize, &[Goal])]) -> Table {
            let params = |n: usize| {
                (0..n as u32).map(|i| match own(i) {
                    Ty::Param(p) => p,
                    _ => unreachable!(),
                })
            };
            Table(
                traits
                    .iter()
                    .map(|(n, sups)| (params(*n).collect(), sups.to_vec()))
                    .collect(),
            )
        }
    }

    impl Supertraits for Table {
        fn direct(&self, t: ItemId) -> Option<(&[ParamId], &[Goal])> {
            let (params, sups) = self.0.get(t.0 as usize)?;
            Some((params, sups))
        }
    }

    /// Parameter `i` of any trait of a [`Table`].
    fn own(i: u32) -> Ty {
        let kind = Kind::Type;
        Ty::Param(ParamId {
            index: 100 + i,
            kind,
        })
    }

    #[test]
    fn what_a_bound_implies() {
        // #supertraits_implied
        let [a, b] = [0, 1].map(own);
        let (u8, u16) = (Ty::Num(NumType::U8), Ty::Num(NumType::U16));
        let ab = [a.clone(), b.clone()];
        let ba = [b.clone(), a.clone()];
        let wrong = Goal {
            tr: TraitRef::Error,
            args: vec![GArg::Ty(a.clone())],
        };
        let traits = Table::new(&[
            // one below another
            (1, &[]),
            (1, &[bound(0, &ab[..1])]),
            // two that swap their parameters
            (2, &[bound(1, &ab[..1])]),
            (2, &[bound(2, &ab), bound(2, &ba)]),
            // two ways to one trait
            (2, &[bound(3, &ba), bound(2, &ab), bound(0, &ab[1..])]),
            (1, &[bound(4, &[a.clone(), a.clone()]), bound(1, &ab[..1])]),
            // one with an error, one level up
            (2, &[wrong]),
            (2, &[bound(6, &ba)]),
        ]);
        let x = std::slice::from_ref(&u8);
        let xy = [u8.clone(), u16.clone()];
        let yx = [u16.clone(), u8.clone()];
        let (y, unknown) = (&xy[1..], |args: &[Ty]| Goal {
            tr: TraitRef::Error,
            args: args.iter().cloned().map(GArg::Ty).collect(),
        });
        for (g, want) in [
            (bound(0, x), vec![]),
            (bound(1, x), vec![bound(0, x)]),
            (
                bound(3, &xy),
                vec![
                    bound(2, &xy),
                    bound(2, &yx),
                    bound(1, x),
                    bound(1, y),
                    bound(0, x),
                    bound(0, y),
                ],
            ),
            (
                bound(4, &xy),
                vec![
                    bound(3, &yx),
                    bound(2, &xy),
                    bound(0, y),
                    bound(2, &yx),
                    bound(1, x),
                    bound(1, y),
                    bound(0, x),
                ],
            ),
            (
                bound(5, x),
                vec![
                    bound(4, &[u8.clone(), u8.clone()]),
                    bound(1, x),
                    bound(3, &[u8.clone(), u8.clone()]),
                    bound(2, &[u8.clone(), u8.clone()]),
                    bound(0, x),
                ],
            ),
            (bound(6, &xy), vec![unknown(&xy)]),
            (bound(7, &xy), vec![bound(6, &yx), unknown(&xy)]),
            (bound(99, x), vec![]),
        ] {
            assert_eq!(implied_by(&g, &traits), want, "{g:?}");
            // what it brings into scope is the same, itself first
            let all = with_supertraits(&g, &traits, 99);
            assert_eq!(all[0], g);
            assert_eq!(all.len(), want.len() + 1, "{g:?}");
            let about = |h: &Goal| h.tr == TraitRef::Error || all.contains(h);
            assert!(want.iter().all(about), "{g:?}");
            for most in 1..all.len() {
                assert_eq!(with_supertraits(&g, &traits, most), all[..most]);
            }
        }
        // a wrong supertrait is only about what it names
        let [_, _, about] = &with_supertraits(&bound(7, &xy), &traits, 99)[..] else {
            panic!("two supertraits")
        };
        assert_eq!(*about, unknown(y));
    }

    #[test]
    fn supertraits_that_permute_their_parameters_come_once() {
        // #supertraits_implied: each trait swaps two of its five parameters, and
        // turns them round. A list of what was met decides, so this takes no time
        let args = [0, 1, 2, 3, 4].map(own);
        let swapped = [1, 0, 2, 3, 4].map(own);
        let turned = [1, 2, 3, 4, 0].map(own);
        let traits: Vec<_> = (0..40)
            .map(|k: u32| [bound(k, &swapped), bound(k, &turned)])
            .collect();
        let mut table = vec![(5, &[][..])];
        table.extend(traits.iter().map(|sups| (5, &sups[..])));
        let goals = with_supertraits(&bound(40, &args), &Table::new(&table), 4096);
        assert!(goals.len() < 4096);
        // from some level on each trait is there in all 120 orders
        let count = |k| {
            let of = |g: &&Goal| g.tr == TraitRef::Item(ItemId(k));
            goals.iter().filter(of).count()
        };
        assert_eq!((count(40), count(39), count(1), count(0)), (1, 2, 120, 120));
    }

    #[test]
    fn a_bound_implies_literals_and_values() {
        // #lt_le_supertraits
        let n = ParamId {
            index: 100,
            kind: Kind::Usize,
        };
        let le = |a: &GArg, b: &GArg| Goal {
            tr: TraitRef::Le,
            args: vec![a.clone(), b.clone()],
        };
        let nat = |k| GArg::Val(Val::Nat(k));
        let traits = Table(vec![(vec![n], vec![le(&nat(1), &n.arg())])]);
        let of = |a: &GArg| Goal {
            tr: TraitRef::Item(ItemId(0)),
            args: vec![a.clone()],
        };
        // an error type may stand for a value
        for a in [nat(7), GArg::Val(p(3)), GArg::Ty(Ty::Error)] {
            assert_eq!(implied_by(&of(&a), &traits), [le(&nat(1), &a)]);
        }
        assert_eq!(implied_by(&le(&nat(1), &nat(2)), &traits), []);
    }

    #[test]
    fn bounds_are_compared_as_sets() {
        // #forall_bounds
        let kind = Kind::Type;
        let [t, u] = [0, 1].map(|index| Ty::Param(ParamId { index, kind }));
        let (a, b, c) = (
            bound(0, std::slice::from_ref(&t)),
            bound(1, std::slice::from_ref(&t)),
            bound(0, std::slice::from_ref(&u)),
        );
        let (tu, ut) = (bound(2, &[t.clone(), u.clone()]), bound(2, &[u, t]));
        let cases: [(&[&Goal], &[&Goal], bool); 13] = [
            (&[&a, &b], &[&b, &a], true),
            (&[&a, &b, &tu], &[&tu, &a, &b], true),
            (&[&a], &[&a, &a], true),
            (&[&a, &b], &[&b, &a, &b], true),
            (&[&a, &a, &b], &[&a, &b, &b], true),
            (&[&tu, &ut], &[&ut, &tu], true),
            (&[&a, &a], &[&a, &b], false),
            (&[&a, &b], &[&a, &tu], false),
            (&[&a], &[], false),
            (&[&a], &[&a, &b], false),
            (&[&a], &[&b], false),
            (&[&a], &[&c], false),
            (&[&tu], &[&ut], false),
        ];
        for (xs, ys, want) in cases {
            let ty = |gs: &[&Goal]| bounded(&gs.iter().copied().cloned().collect::<Vec<_>>());
            let (x, y) = (ty(xs), ty(ys));
            for (x, y) in [(&x, &y), (&y, &x)] {
                assert_eq!(same(x, y), want, "{xs:?} {ys:?}");
                assert_eq!(fits(x, y), want, "{xs:?} {ys:?}");
                // what has no error stays as it is written
                assert_eq!(merge(x, y), *x);
            }
        }
    }

    #[test]
    fn a_bound_that_another_implies_does_not_count() {
        // #forall_bounds, #supertraits_implied
        let kind = Kind::Type;
        let [t, u] = [0, 1].map(|index| Ty::Param(ParamId { index, kind }));
        let [a, b] = [0, 1].map(own);
        let one = std::slice::from_ref::<Ty>;
        let fact = |tr, x: &Val, y: &Val| Goal {
            tr,
            args: vec![GArg::Val(x.clone()), GArg::Val(y.clone())],
        };
        let (n, m, zero) = (&p(0), &p(1), &Val::Nat(0));
        let mut traits = Table::new(&[
            (1, &[]),
            (1, &[bound(0, one(&a))]),
            (1, &[bound(1, one(&a))]),
            // swaps its parameters
            (2, &[bound(4, &[b.clone(), a.clone()])]),
            (2, &[]),
            // a cycle
            (1, &[bound(6, one(&a))]),
            (1, &[bound(5, one(&a))]),
            // one whose supertrait has an error
            (
                1,
                &[Goal {
                    tr: TraitRef::Error,
                    args: vec![GArg::Ty(a.clone())],
                }],
            ),
        ]);
        // [Lt 0 N]
        let own_n = ParamId {
            index: 100,
            kind: Kind::Usize,
        };
        let positive = fact(TraitRef::Lt, zero, &Val::Param(own_n));
        traits.0.push((vec![own_n], vec![positive]));
        let ne = |v: &Val| Goal {
            tr: TraitRef::Item(ItemId(8)),
            args: vec![GArg::Val(v.clone())],
        };
        let of = |tr: u32| bound(tr, one(&t));
        let on_u = |tr: u32| bound(tr, one(&u));
        let (tu, ut) = ([t.clone(), u.clone()], [u.clone(), t.clone()]);
        let u8 = Ty::Num(NumType::U8);
        let cases: Vec<(Vec<Goal>, Vec<Goal>, bool)> = vec![
            (vec![of(1)], vec![of(1), of(0)], true),
            (vec![of(1)], vec![of(0), of(1)], true),
            (vec![of(1)], vec![of(1), of(1), of(0), of(0)], true),
            // two levels up, and each list with one that the other has not
            (vec![of(2)], vec![of(0), of(2)], true),
            (vec![of(2), of(0)], vec![of(1), of(2)], true),
            (vec![of(1), of(0)], vec![of(2)], false),
            (vec![of(1)], vec![of(0)], false),
            (vec![of(1)], vec![of(1), on_u(0)], false),
            (vec![of(1), on_u(1)], vec![on_u(0), of(1), on_u(1)], true),
            // at the parameters that the supertrait names
            (
                vec![bound(3, &tu)],
                vec![bound(3, &tu), bound(4, &ut)],
                true,
            ),
            (
                vec![bound(3, &tu)],
                vec![bound(3, &tu), bound(4, &tu)],
                false,
            ),
            (vec![of(5)], vec![of(6)], true),
            (vec![of(5)], vec![of(6), of(5)], true),
            (vec![of(5)], vec![on_u(6)], false),
            // a literal. What only follows from a fact is one more bound
            (vec![ne(n)], vec![fact(TraitRef::Lt, zero, n), ne(n)], true),
            (
                vec![ne(zero)],
                vec![ne(zero), fact(TraitRef::Lt, zero, zero)],
                true,
            ),
            (
                vec![ne(n)],
                vec![ne(n), fact(TraitRef::Le, &Val::Nat(1), n)],
                false,
            ),
            (vec![ne(n)], vec![ne(n), fact(TraitRef::Lt, zero, m)], false),
            (
                vec![fact(TraitRef::Lt, n, m)],
                vec![fact(TraitRef::Lt, n, m), fact(TraitRef::Le, n, m)],
                false,
            ),
            // whatever its supertrait was meant to be, it is about T
            (vec![of(7)], vec![of(7), of(0)], true),
            (vec![of(7)], vec![of(7), on_u(0)], false),
            (vec![of(7)], vec![of(7), bound(4, &[t.clone(), u8])], false),
            (vec![of(7)], vec![of(0)], false),
        ];
        for (xs, ys, want) in cases {
            let (x, y) = (bounded(&xs), bounded(&ys));
            for (x, y) in [(&x, &y), (&y, &x)] {
                assert_eq!(super::same(x, y, &traits), want, "{xs:?} {ys:?}");
                assert_eq!(super::fits(x, y, &traits), want, "{xs:?} {ys:?}");
                assert_eq!(super::merge(x, y, &traits), *x);
            }
        }
    }

    #[test]
    fn being_the_same_type_is_transitive() {
        // #forall_bounds: every list of up to three bounds, where 2 implies 1 at
        // the parameters turned round, 1 implies 0, and 3 and 4 imply each other
        let kind = Kind::Type;
        let [t, u] = [0, 1].map(|index| Ty::Param(ParamId { index, kind }));
        let [a, b] = [0, 1].map(own);
        let one = std::slice::from_ref::<Ty>;
        let traits = Table::new(&[
            (1, &[]),
            (2, &[bound(0, one(&b))]),
            (2, &[bound(1, &[b.clone(), a.clone()])]),
            (1, &[bound(4, one(&a))]),
            (1, &[bound(3, one(&a)), bound(0, one(&a))]),
        ]);
        let goals = [
            bound(0, one(&t)),
            bound(0, one(&u)),
            bound(1, &[t.clone(), u.clone()]),
            bound(1, &[u.clone(), t.clone()]),
            bound(2, &[t.clone(), u.clone()]),
            bound(3, one(&t)),
            bound(4, one(&t)),
        ];
        // what each list stands for, as bits over `goals`
        let bits = |g: &Goal| {
            let all = [vec![g.clone()], implied_by(g, &traits)].concat();
            let bit = |g: &Goal| goals.iter().position(|h| h == g).map(|i| 1u32 << i);
            all.iter().map(|g| bit(g).unwrap()).sum::<u32>()
        };
        let mut lists = vec![(bounded(&[]), 0)];
        for g in &goals {
            for h in &goals {
                for k in &goals {
                    let list = [g.clone(), h.clone(), k.clone()];
                    let set = list.iter().fold(0, |set, g| set | bits(g));
                    lists.push((bounded(&list), set));
                }
            }
        }
        for (x, xs) in &lists {
            for (y, ys) in &lists {
                assert_eq!(super::same(x, y, &traits), xs == ys, "{x:?} {y:?}");
            }
        }
    }

    #[test]
    fn an_error_in_a_bound_takes_what_the_bounds_it_may_be_agree_on() {
        // #forall_bounds
        let n = |t: NumType| Ty::Num(t);
        let (u8, u16) = (n(NumType::U8), n(NumType::U16));
        let a = bound(0, std::slice::from_ref(&u8));
        let one = |t: &Ty| bound(1, std::slice::from_ref(t));
        let two = |t: &Ty, u: &Ty| bound(2, &[t.clone(), u.clone()]);
        let e = Ty::Error;
        let wrong = Goal {
            tr: TraitRef::Error,
            args: Vec::new(),
        };
        let cases: [(Vec<Goal>, Vec<Goal>, Vec<Goal>); 10] = [
            // b's list, which is known
            (
                vec![a.clone(), one(&e)],
                vec![one(&u8), a.clone()],
                vec![one(&u8), a.clone()],
            ),
            (
                vec![one(&e), one(&u8)],
                vec![one(&u8), one(&u16)],
                vec![one(&u8), one(&u16)],
            ),
            // neither is known: found in another place
            (
                vec![two(&e, &u8)],
                vec![two(&u16, &e)],
                vec![two(&u16, &u8)],
            ),
            (
                vec![a.clone(), two(&e, &u8)],
                vec![two(&u16, &e), a.clone()],
                vec![a.clone(), two(&u16, &u8)],
            ),
            // twice the same
            (
                vec![two(&e, &u8)],
                vec![two(&u16, &e), two(&u16, &u8)],
                vec![two(&u16, &u8)],
            ),
            // it may be either
            (
                vec![two(&e, &u8)],
                vec![two(&u16, &e), two(&u8, &e)],
                vec![two(&e, &u8)],
            ),
            // a wrong bound may be any, so the other list says more
            (
                vec![one(&u8), wrong.clone()],
                vec![one(&e), a.clone()],
                vec![one(&e), a.clone()],
            ),
            (
                vec![one(&e), one(&u8)],
                vec![one(&u8), wrong.clone()],
                vec![one(&e), one(&u8)],
            ),
            (vec![one(&e)], vec![wrong.clone()], vec![one(&e)]),
            (vec![one(&u8)], vec![one(&e)], vec![one(&u8)]),
        ];
        for (x, y, want) in cases {
            let (x, y) = (bounded(&x), bounded(&y));
            assert!(fits(&x, &y) && fits(&y, &x), "{x:?} {y:?}");
            let one = merge(&x, &y);
            assert_eq!(one, bounded(&want), "{x:?} {y:?}");
            for (x, y) in [(&one, &y), (&one, &x)] {
                assert!(fits(x, y), "{x:?} {y:?}");
            }
        }
    }

    #[test]
    fn what_merging_gives_refuses_no_type_that_both_may_be() {
        // Lists of bounds, each with arguments that are u8, u16 or an error, or
        // wrong as a whole
        let types = [Ty::Num(NumType::U8), Ty::Num(NumType::U16), Ty::Error];
        let [a, b] = [0, 1].map(own);
        let one = std::slice::from_ref::<Ty>;
        let hierarchies: &[(&[usize], Table, usize)] = &[
            (&[2], Table(Vec::new()), 2),
            // 0 implies 1: at its first argument, at both, or turned round
            (
                &[2, 1],
                Table::new(&[(2, &[bound(1, one(&a))]), (1, &[])]),
                2,
            ),
            (
                &[2, 1],
                Table::new(&[(2, &[bound(1, one(&a)), bound(1, one(&b))]), (1, &[])]),
                2,
            ),
            (
                &[2, 2],
                Table::new(&[(2, &[bound(1, &[b.clone(), a.clone()])]), (2, &[])]),
                2,
            ),
            // a cycle
            (
                &[1, 1],
                Table::new(&[(1, &[bound(1, one(&a))]), (1, &[bound(0, one(&a))])]),
                3,
            ),
        ];
        for (arities, traits, longest) in hierarchies {
            merging_refuses_nothing(&types, arities, traits, *longest);
        }
    }

    fn merging_refuses_nothing(types: &[Ty], arities: &[usize], traits: &Table, longest: usize) {
        let mut goals: Vec<Goal> = Vec::new();
        for (tr, n) in arities.iter().enumerate() {
            for x in types {
                match n {
                    1 => goals.push(bound(tr as u32, std::slice::from_ref(x))),
                    _ => goals.extend(
                        types
                            .iter()
                            .map(|y| bound(tr as u32, &[x.clone(), y.clone()])),
                    ),
                }
            }
        }
        goals.push(Goal {
            tr: TraitRef::Error,
            args: Vec::new(),
        });
        let known: Vec<&Goal> = goals.iter().filter(|g| !g.has_error()).collect();
        // what a bound may be, as bits over `known`, with what that implies
        let may_be = |g: &Goal| -> Vec<u32> {
            let is = |k: &Goal| g.tr == TraitRef::Error || Compare::new(false, NONE).goal(g, k);
            let bit = |g: &Goal| 1 << known.iter().position(|k| *k == g).unwrap();
            let with = |k: &Goal| {
                let implied = implied_by(k, traits);
                implied.iter().fold(bit(k), |set, g| set | bit(g))
            };
            known.iter().filter(|k| is(k)).map(|k| with(k)).collect()
        };
        let mut lists: Vec<(Vec<Goal>, HashSet<u32>)> = vec![(Vec::new(), HashSet::from([0]))];
        let mut next = 0;
        while let Some((list, sets)) = lists.get(next).cloned() {
            next += 1;
            if list.len() == longest {
                break;
            }
            let last = list.last().and_then(|g| goals.iter().position(|h| h == g));
            for g in &goals[last.unwrap_or(0)..] {
                let more = may_be(g);
                let sets = sets
                    .iter()
                    .flat_map(|x| more.iter().map(move |y| x | y))
                    .collect();
                lists.push(([&list[..], std::slice::from_ref(g)].concat(), sets));
            }
        }
        let of = |set: u32| {
            let some = (0..known.len()).filter(|i| set & 1 << i != 0);
            bounded(&some.map(|i| known[i].clone()).collect::<Vec<_>>())
        };
        let fits = |x: &Ty, y: &Ty| super::fits(x, y, traits);
        let lists: Vec<(Ty, HashSet<u32>)> = lists
            .into_iter()
            .map(|(list, sets)| (bounded(&list), sets))
            .collect();
        for (x, xs) in &lists {
            for (y, ys) in &lists {
                let mut both = xs.intersection(ys).peekable();
                if !fits(x, y) {
                    assert!(both.peek().is_none(), "{x:?} {y:?}");
                    continue;
                }
                let one = super::merge(x, y, traits);
                assert!(fits(&one, x) && fits(&one, y), "{one:?} {x:?} {y:?}");
                for set in both {
                    assert!(fits(&one, &of(*set)), "{one:?} {x:?} {y:?}");
                }
            }
        }
    }

    #[test]
    fn bounds_inside_bounds_are_compared_once() {
        // twice each at 40 levels would never end
        let mut t = Ty::Num(NumType::U8);
        let mut e = Ty::Error;
        for _ in 0..40 {
            t = bounded(&[bound(0, &[t])]);
            e = bounded(&[bound(0, &[e])]);
        }
        assert!(same(&t, &t) && fits(&t, &e) && !same(&t, &e));
        assert_eq!(merge(&e, &t), t);

        // also where each implies the other, once or in two ways
        let [a, b, c] = [0, 1, 2].map(own);
        let abc = [a.clone(), b.clone(), c.clone()];
        let acb = [a.clone(), c, b];
        let one = std::slice::from_ref::<Ty>;
        let traits = &Table::new(&[
            (1, &[bound(1, one(&a))]),
            (1, &[bound(0, one(&a))]),
            (3, &[bound(3, &abc), bound(3, &acb)]),
            (3, &[bound(2, &abc), bound(2, &acb)]),
        ]);
        let deep = |tr: u32, leaf: &[Ty; 2]| {
            let leaf = Ty::Adt(Adt::Pair, leaf.iter().cloned().map(GArg::Ty).collect());
            (0..40).fold(leaf, |t, _| match tr {
                0 | 1 => bounded(&[bound(tr, &[t])]),
                _ => bounded(&[bound(tr, &[t, Ty::Bool, Ty::Bool])]),
            })
        };
        let (bool, e) = (Ty::Bool, Ty::Error);
        let known = [bool.clone(), bool.clone()];
        let (first, second) = ([e.clone(), bool.clone()], [bool, e]);
        for (x, y) in [(0, 1), (1, 0), (2, 3), (3, 2)] {
            assert!(super::same(&deep(x, &known), &deep(y, &known), traits));
            assert!(!super::same(&deep(x, &known), &deep(y, &first), traits));
            assert!(super::fits(&deep(x, &first), &deep(y, &second), traits));
            let one = super::merge(&deep(x, &first), &deep(y, &known), traits);
            assert_eq!(one, deep(y, &known));
            // with an error in both lists, each is filled in where it is
            let one = super::merge(&deep(x, &first), &deep(y, &second), traits);
            assert_eq!(one, deep(x, &known));
        }
    }

    #[test]
    fn what_is_added_and_subtracted_cancels() {
        // #nested_expressions_flatten
        let (n, m, l) = (p(0), p(1), p(2));
        let nat = Val::Nat;
        let add = |x: &Val, y: &Val| op(ValOp::Add, vec![x.clone(), y.clone()]);
        let sub = |x: &Val, y: &Val| op(ValOp::Sub, vec![x.clone(), y.clone()]);
        let less = |c: u64, x: &Val| sub(&nat(c), x);
        let max = op(ValOp::Max, vec![nat(3), n.clone()]);
        let cases = [
            (add(&less(8, &n), &n), nat(8)),
            (add(&n, &less(8, &n)), nat(8)),
            (sub(&add(&n, &m), &m), n.clone()),
            (add(&sub(&n, &m), &m), n.clone()),
            (sub(&n, &sub(&n, &m)), m.clone()),
            (add(&sub(&n, &m), &sub(&m, &l)), sub(&n, &l)),
            (sub(&add(&n, &nat(3)), &add(&n, &nat(1))), nat(2)),
            (sub(&add(&n, &m), &add(&m, &nat(1))), sub(&n, &nat(1))),
            (sub(&add(&n, &m), &add(&l, &m)), sub(&n, &l)),
            (add(&sub(&n, &m), &sub(&m, &n)), nat(0)),
            // one at a time, so the other n is left
            (sub(&add(&n, &n), &n), n.clone()),
            (sub(&n, &add(&n, &n)), less(0, &n)),
            (sub(&n, &add(&n, &m)), less(0, &m)),
            // an expression cancels as a name does
            (sub(&add(&max, &nat(1)), &max), nat(1)),
            (sub(&add(&max, &m), &m), max.clone()),
        ];
        for (v, want) in cases {
            assert_eq!(v.normalize(), Ok(want), "{v:?}");
        }
        // below 0 whatever n is
        for v in [
            sub(&n, &add(&n, &nat(1))),
            sub(&sub(&n, &nat(1)), &n),
            sub(&less(8, &n), &less(9, &n)),
        ] {
            assert_eq!(v.normalize(), Err(ValError::Underflow), "{v:?}");
        }
        // two names on one side are left
        let one = sub(&add(&n, &m), &add(&l, &nat(1))).normalize().unwrap();
        assert!(!one.is_flat());
        assert_eq!(one.normalize(), Ok(one));
    }

    #[test]
    fn an_operand_that_is_an_expression_follows_the_other_rules() {
        // #nested_expressions_flatten, #normal_form
        let (n, m) = (p(0), p(1));
        let nat = Val::Nat;
        let max = op(ValOp::Max, vec![nat(3), n.clone()]);
        let both = |o: ValOp, x: &Val, y: &Val| {
            let one = op(o, vec![x.clone(), y.clone()]).normalize();
            assert_eq!(one, op(o, vec![y.clone(), x.clone()]).normalize());
            one
        };
        assert_eq!(both(ValOp::Add, &max, &nat(0)), Ok(max.clone()));
        assert_eq!(
            op(ValOp::Sub, vec![max.clone(), nat(0)]).normalize(),
            Ok(max.clone())
        );
        let sum = op(ValOp::Add, vec![nat(1), n.clone()]);
        assert_eq!(both(ValOp::Max, &sum, &nat(0)), Ok(sum.clone()));
        assert_eq!(both(ValOp::Max, &sum, &sum), Ok(sum.clone()));
        assert_eq!(both(ValOp::Min, &sum, &nat(0)), Ok(nat(0)));
        let plus = both(ValOp::Add, &max, &nat(1)).unwrap();
        assert!(!plus.is_flat());
        assert_eq!(op(ValOp::Sub, vec![plus, nat(1)]).normalize(), Ok(max));
        let less = both(ValOp::Add, &n, &m).unwrap();
        let less = op(ValOp::Sub, vec![less, nat(1)]).normalize().unwrap();
        assert_eq!(both(ValOp::Add, &less, &nat(1)), both(ValOp::Add, &n, &m));

        let flag = |index| {
            Val::Param(ParamId {
                index,
                kind: Kind::Bool,
            })
        };
        let or = op(ValOp::Or, vec![flag(0), flag(1)]);
        assert_eq!(
            both(ValOp::And, &or, &Val::Bool(false)),
            Ok(Val::Bool(false))
        );
        assert_eq!(both(ValOp::And, &or, &Val::Bool(true)), Ok(or.clone()));
        assert!(!op(ValOp::Not, vec![or]).normalize().unwrap().is_flat());
    }
}
