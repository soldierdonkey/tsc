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

/// A type or value parameter, by its index in [`Params`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParamId(pub u32);

/// What a parameter takes: a type, or a value of a kind
/// (`#value_parameter_kinds`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

#[derive(Clone, Debug)]
pub struct ParamInfo {
    pub name: String,
    pub kind: Kind,
}

/// Every type and value parameter the pass has met, the built-ins' own
/// included.
#[derive(Clone, Debug, Default)]
pub struct Params {
    pub list: Vec<ParamInfo>,
}

impl Params {
    pub fn add(&mut self, name: impl Into<String>, kind: Kind) -> ParamId {
        self.list.push(ParamInfo {
            name: name.into(),
            kind,
        });
        ParamId(self.list.len() as u32 - 1)
    }

    pub fn get(&self, p: ParamId) -> &ParamInfo {
        &self.list[p.0 as usize]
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

/// A type or value argument.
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
    /// After normalizing, every operand is an atom; one that is not could
    /// not be flattened (`#nested_expressions_flatten`).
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

    /// Whether the type holds an error, anywhere.
    pub fn has_error(&self) -> bool {
        let mut found = false;
        self.walk(&mut |t| found |= t.is_error());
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
    pub fn subst(&self, s: &Subst) -> Goal {
        Goal {
            tr: self.tr,
            args: self.args.iter().map(|a| a.subst(s)).collect(),
        }
    }
}

impl GArg {
    pub fn subst(&self, s: &Subst) -> GArg {
        match self {
            GArg::Ty(t) => GArg::Ty(t.subst(s)),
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
    /// hold (`#nested_expressions_flatten`). An error is a value that
    /// underflows (`#value_argument_fits_kind`) or cannot be one
    /// expression.
    pub fn normalize(&self) -> Result<Val, ValError> {
        match self {
            Val::Op(op, xs) => {
                let xs: Vec<Val> = xs.iter().map(Val::normalize).collect::<Result<_, _>>()?;
                norm_op(*op, xs)
            }
            _ => Ok(self.clone()),
        }
    }

    pub fn as_nat(&self) -> Option<u64> {
        match self {
            Val::Nat(n) => Some(*n),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValError {
    Underflow,
    /// The largest value a usize kind holds on every target is 2^32 - 1
    /// (`#value_argument_fits_kind`).
    Overflow,
    Nested,
}

/// The largest value of kind usize (`#value_argument_fits_kind`).
pub const USIZE_KIND_MAX: u64 = u32::MAX as u64;

/// A sum of atoms plus an offset, which may be negative.
fn sum_terms(xs: Vec<Val>) -> Result<(Vec<Val>, i128), ValError> {
    let mut terms = Vec::new();
    let mut offset: i128 = 0;
    for x in xs {
        match x {
            Val::Nat(n) => offset += n as i128,
            Val::Op(ValOp::Add, ys) => {
                for y in ys {
                    match y {
                        Val::Nat(n) => offset += n as i128,
                        y if y.is_atom() => terms.push(y),
                        _ => return Err(ValError::Nested),
                    }
                }
            }
            Val::Op(ValOp::Sub, ys) => match (&ys[0], &ys[1]) {
                (a, Val::Nat(c)) if a.is_atom() => {
                    terms.push(a.clone());
                    offset -= *c as i128;
                }
                _ => return Err(ValError::Nested),
            },
            x if x.is_atom() => terms.push(x),
            _ => return Err(ValError::Nested),
        }
    }
    Ok((terms, offset))
}

fn from_sum(mut terms: Vec<Val>, offset: i128) -> Result<Val, ValError> {
    terms.sort();
    if terms.is_empty() {
        if offset < 0 {
            return Err(ValError::Underflow);
        }
        if offset > USIZE_KIND_MAX as i128 {
            return Err(ValError::Overflow);
        }
        return Ok(Val::Nat(offset as u64));
    }
    if offset < 0 {
        if terms.len() == 1 {
            return Ok(Val::Op(
                ValOp::Sub,
                vec![terms.pop().unwrap(), Val::Nat((-offset) as u64)],
            ));
        }
        return Err(ValError::Nested);
    }
    if offset > 0 {
        terms.insert(0, Val::Nat(offset as u64));
    }
    if terms.len() == 1 {
        return Ok(terms.pop().unwrap());
    }
    Ok(Val::Op(ValOp::Add, terms))
}

fn norm_op(op: ValOp, xs: Vec<Val>) -> Result<Val, ValError> {
    match op {
        ValOp::Add => {
            let (terms, offset) = sum_terms(xs)?;
            from_sum(terms, offset)
        }
        ValOp::Sub => {
            let (a, b) = (xs[0].clone(), xs[1].clone());
            if a == b {
                return Ok(Val::Nat(0));
            }
            match b {
                Val::Nat(c) => {
                    let (terms, offset) = sum_terms(vec![a])?;
                    from_sum(terms, offset - c as i128)
                }
                b if b.is_atom() && a.is_atom() => Ok(Val::Op(ValOp::Sub, vec![a, b])),
                _ => Err(ValError::Nested),
            }
        }
        ValOp::Min | ValOp::Max => {
            let mut atoms: Vec<Val> = Vec::new();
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
                        y if y.is_atom() => {
                            if !atoms.contains(&y) {
                                atoms.push(y)
                            }
                        }
                        _ => return Err(ValError::Nested),
                    }
                }
            }
            match (op, lit) {
                (ValOp::Min, Some(0)) => return Ok(Val::Nat(0)),
                (ValOp::Max, Some(0)) => lit = None,
                _ => {}
            }
            atoms.sort();
            if let Some(n) = lit {
                if atoms.is_empty() {
                    return Ok(Val::Nat(n));
                }
                atoms.insert(0, Val::Nat(n));
            }
            if atoms.len() == 1 {
                return Ok(atoms.pop().unwrap());
            }
            Ok(Val::Op(op, atoms))
        }
        ValOp::And | ValOp::Or => {
            let absorbing = op == ValOp::Or;
            let mut atoms: Vec<Val> = Vec::new();
            for x in xs {
                let parts = match x {
                    Val::Op(o, ys) if o == op => ys,
                    other => vec![other],
                };
                for y in parts {
                    match y {
                        Val::Bool(b) if b == absorbing => return Ok(Val::Bool(b)),
                        Val::Bool(_) => {}
                        y if y.is_atom() || matches!(&y, Val::Op(ValOp::Not, _)) => {
                            if !atoms.contains(&y) {
                                atoms.push(y)
                            }
                        }
                        _ => return Err(ValError::Nested),
                    }
                }
            }
            atoms.sort();
            match atoms.len() {
                0 => Ok(Val::Bool(!absorbing)),
                1 => Ok(atoms.pop().unwrap()),
                _ => Ok(Val::Op(op, atoms)),
            }
        }
        ValOp::Not => match xs.into_iter().next().unwrap() {
            Val::Bool(b) => Ok(Val::Bool(!b)),
            Val::Op(ValOp::Not, mut ys) => Ok(ys.pop().unwrap()),
            a if a.is_atom() => Ok(Val::Op(ValOp::Not, vec![a])),
            _ => Err(ValError::Nested),
        },
    }
}

/// Whether two types are the same type. Two generic function types are
/// the same when they differ only in the names of their parameters.
pub fn same(a: &Ty, b: &Ty) -> bool {
    match (a, b) {
        (Ty::Fn(x), Ty::Fn(y)) => {
            if x.forall.len() != y.forall.len()
                || x.params.len() != y.params.len()
                || x.optional != y.optional
            {
                return false;
            }
            let y = if y.forall.is_empty() {
                (**y).clone()
            } else {
                rename_params(y, &x.forall)
            };
            x.params.iter().zip(&y.params).all(|(p, q)| same(p, q))
                && same(&x.output, &y.output)
                && x.bounds.len() == y.bounds.len()
                && x.bounds.iter().zip(&y.bounds).all(|(g, h)| {
                    g.tr == h.tr && g.args.iter().zip(&h.args).all(|(a, b)| same_arg(a, b))
                })
        }
        (Ty::Adt(x, xs), Ty::Adt(y, ys)) => {
            x == y && xs.len() == ys.len() && xs.iter().zip(ys).all(|(a, b)| same_arg(a, b))
        }
        _ => a == b,
    }
}

pub fn same_arg(a: &GArg, b: &GArg) -> bool {
    match (a, b) {
        (GArg::Ty(x), GArg::Ty(y)) => same(x, y),
        (GArg::Val(x), GArg::Val(y)) => x == y,
        _ => false,
    }
}

/// A generic function type with its forall list renamed to `to`.
pub fn rename_params(f: &FnTy, to: &[ParamId]) -> FnTy {
    let mut s = Subst::new();
    for (from, to) in f.forall.iter().zip(to) {
        s.insert(*from, GArg::Ty(Ty::Param(*to)));
    }
    let mut out = FnTy {
        forall: to.to_vec(),
        bounds: f.bounds.iter().map(|b| b.subst(&s)).collect(),
        params: f.params.iter().map(|p| p.subst(&s)).collect(),
        optional: f.optional,
        output: f.output.subst(&s),
    };
    // value parameters are renamed in values
    let mut vs = Subst::new();
    for (from, to) in f.forall.iter().zip(to) {
        vs.insert(*from, GArg::Val(Val::Param(*to)));
    }
    out = FnTy {
        forall: out.forall,
        bounds: out.bounds.iter().map(|b| rename_vals(b, &vs)).collect(),
        params: out.params.iter().map(|p| rename_vals_ty(p, &vs)).collect(),
        optional: out.optional,
        output: rename_vals_ty(&out.output, &vs),
    };
    out
}

fn rename_vals(g: &Goal, s: &Subst) -> Goal {
    Goal {
        tr: g.tr,
        args: g
            .args
            .iter()
            .map(|a| match a {
                GArg::Ty(t) => GArg::Ty(rename_vals_ty(t, s)),
                GArg::Val(v) => GArg::Val(v.subst(s)),
            })
            .collect(),
    }
}

fn rename_vals_ty(t: &Ty, s: &Subst) -> Ty {
    match t {
        Ty::Adt(a, args) => Ty::Adt(
            *a,
            args.iter()
                .map(|g| match g {
                    GArg::Ty(t) => GArg::Ty(rename_vals_ty(t, s)),
                    GArg::Val(v) => GArg::Val(v.subst(s)),
                })
                .collect(),
        ),
        Ty::Fn(f) => Ty::Fn(Box::new(FnTy {
            forall: f.forall.clone(),
            bounds: f.bounds.iter().map(|b| rename_vals(b, s)).collect(),
            params: f.params.iter().map(|p| rename_vals_ty(p, s)).collect(),
            optional: f.optional,
            output: rename_vals_ty(&f.output, s),
        })),
        _ => t.clone(),
    }
}

/// Whether a value of type `found` fits where `want` is expected. Never
/// fits everywhere (`#never_fits_anywhere`), and so does an error.
pub fn fits(found: &Ty, want: &Ty) -> bool {
    matches!(found, Ty::Never | Ty::Error) || want.is_error() || same(found, want)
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
) -> Result<(), (ParamId, GArg, GArg)> {
    if matches!(actual, Ty::Never) {
        return Ok(());
    }
    match_in(pattern, actual, vars, false, out)
}

/// Matches a type as [`match_ty`] does, but a Never or an error settles a
/// parameter like any other type. The inputs and outputs of an impl must be
/// the same types (`#lookup_by_inputs`), so a Never does not fit any other.
pub fn match_exact(
    pattern: &Ty,
    actual: &Ty,
    vars: &HashSet<ParamId>,
    out: &mut Subst,
) -> Result<(), (ParamId, GArg, GArg)> {
    match_in(pattern, actual, vars, true, out)
}

fn match_in(
    pattern: &Ty,
    actual: &Ty,
    vars: &HashSet<ParamId>,
    exact: bool,
    out: &mut Subst,
) -> Result<(), (ParamId, GArg, GArg)> {
    match (pattern, actual) {
        (_, Ty::Error) if !exact => Ok(()),
        (Ty::Param(p), _) if vars.contains(p) => bind(*p, GArg::Ty(actual.clone()), out),
        (Ty::Adt(a, xs), Ty::Adt(b, ys)) if a == b && xs.len() == ys.len() => {
            for (x, y) in xs.iter().zip(ys) {
                match (x, y) {
                    (GArg::Ty(x), GArg::Ty(y)) => match_in(x, y, vars, exact, out)?,
                    (GArg::Val(Val::Param(p)), GArg::Val(v)) if vars.contains(p) => {
                        bind(*p, GArg::Val(v.clone()), out)?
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
                match_in(x, y, vars, exact, out)?;
            }
            match_in(&f.output, &g.output, vars, exact, out)
        }
        _ => Ok(()),
    }
}

fn bind(p: ParamId, value: GArg, out: &mut Subst) -> Result<(), (ParamId, GArg, GArg)> {
    match out.get(&p) {
        Some(old) if !same_arg(old, &value) => {
            // an error settles nothing
            if let GArg::Ty(Ty::Error) = old {
                out.insert(p, value);
                return Ok(());
            }
            Err((p, old.clone(), value))
        }
        Some(_) => Ok(()),
        None => {
            out.insert(p, value);
            Ok(())
        }
    }
}

/// How a type's names are shown.
pub trait Namer {
    fn param_name(&self, p: ParamId) -> String;
    fn param_kind(&self, p: ParamId) -> Kind;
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
                    let _ = match n.param_kind(*p) {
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

    fn p(n: u32) -> Val {
        Val::Param(ParamId(n))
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
        assert_eq!(nm_minus.normalize(), Err(ValError::Nested));
        let n_minus = op(ValOp::Sub, vec![n.clone(), Val::Nat(1)]);
        assert_eq!(
            op(ValOp::Sub, vec![n_minus, Val::Nat(1)]).normalize(),
            Ok(op(ValOp::Sub, vec![n.clone(), Val::Nat(2)]))
        );
        let b = p(3);
        let nn = op(ValOp::Not, vec![op(ValOp::Not, vec![b.clone()])]);
        assert_eq!(nn.normalize(), Ok(b));
    }
}
