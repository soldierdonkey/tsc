//! Calls (`#calls`): binding arguments to parameters (`#positional_arguments`,
//! `#named_arguments`, `#parameter_separator`, `#omitted_arguments`,
//! `#names_known_at_call`), and settling a generic callee's type arguments
//! from its written type arguments and its arguments, with nothing else
//! (`#omitted_type_arguments`, `#settled_by_arguments`,
//! `#literal_argument_types`, `#type_argument_conflicts`).

use std::collections::{HashMap, HashSet};

use syntax::Span;
use syntax::ast::{self, Arg, ExprKind as AstExpr};
use syntax::diag::category;
use syntax::token::NumType;

use super::expr::{FnMaker, a, builtin_adt, ctor_ty, generic_closure, number_can_be};
use super::lookup::{self, Open, Proved};
use super::{Checker, KnownBy, SigParam, name_text};
use crate::builtins::{BuiltinId, BuiltinKind};
use crate::ir::{self, Callee, ExprKind as E, FnRef};
use crate::resolve::{ItemKind, Res};
use crate::ty::{self, Adt, FnTy, GArg, Goal, Kind, ParamId, Subst, Ty, Val, ValError};

/// What messages call a callee that is no name.
pub(super) const UNNAMED: &str = "the function";

/// How a function is given type arguments, for messages.
#[derive(Clone, Copy)]
pub(super) enum TypeArgs<'t> {
    /// After its name, as it is written.
    After(&'t str),
    /// Only once it is bound: a fn literal has no name (`#dot_left_side`).
    OnceBound,
    /// Not at all: the name of a value with a generic type
    /// (`#open_generic_function_values`), and those of its type parameters that
    /// an argument can settle by itself (`#settled_by_arguments`).
    Never(&'t str, &'t HashSet<ParamId>),
}

impl<'t> TypeArgs<'t> {
    /// Those of a generic fn, by what messages call it.
    pub(super) fn of(text: &'t str) -> Self {
        match text {
            UNNAMED => TypeArgs::OnceBound,
            name => TypeArgs::After(name),
        }
    }
}

/// What a call calls.
enum Target {
    /// A function known by name.
    Fn {
        maker: FnMaker,
        sig: FnTy,
        params: Vec<SigParam>,
        names_known: bool,
        /// A struct's constructor, which may copy fields (`#copying_fields`).
        struct_ctor: bool,
        /// A variant with no fields (`#option_none_constructor`).
        fieldless: bool,
    },
    /// A computed function value. `generic`: a let-bound generic fn, a
    /// generic fn's own name, or a generic fn literal called where it is
    /// written.
    Value {
        value: ir::Expr,
        sig: FnTy,
        params: Vec<SigParam>,
        names_known: bool,
        generic: bool,
    },
    List(BuiltinId, bool),
    ValueOf,
}

/// Arguments bound to parameters.
pub(super) struct Bound<'x> {
    /// Each argument with the parameter it binds, in the order written.
    pub args: Vec<(usize, &'x ast::Expr)>,
    pub copy: Option<(&'x ast::Name, Span)>,
    pub given: Vec<bool>,
    /// How many arguments take no parameter because each is a type with no [ ],
    /// meant for a type argument ([`Checker::is_bare_type`]).
    pub types: usize,
}

fn anonymous(f: &FnTy) -> Vec<SigParam> {
    f.params
        .iter()
        .map(|t| SigParam {
            name: None,
            ty: t.clone(),
            has_default: false,
            positional: true,
        })
        .collect()
}

/// Whether an expression, checked as `v` with no type written where it stands,
/// can be a `t` once that is written there (`#literal_takes_written_type`).
fn can_be(e: &ast::Expr, v: &ir::Expr, t: NumType) -> bool {
    if matches!(v.ty, Ty::Never | Ty::Error) {
        return true;
    }
    match (&e.kind, &v.kind) {
        (AstExpr::Literal(ast::Literal::Number(n)), _) if n.suffix.is_none() => number_can_be(n, t),
        (AstExpr::Do(xs), E::Do(vs)) => {
            let last = xs.last().zip(vs.last());
            last.is_some_and(|(x, v)| can_be(x, v, t))
        }
        (
            AstExpr::If { then, els, .. },
            E::If {
                then: a, els: b, ..
            },
        ) => can_be(then, a, t) && can_be(els, b, t),
        (AstExpr::Match { arms, .. }, E::Match { arms: vs, .. }) => {
            arms.iter().zip(vs).all(|(x, v)| match (&x.body, &v.body) {
                (ast::ArmBody::Value(x), ir::ArmBody::Value(v)) => can_be(x, v, t),
                _ => true,
            })
        }
        _ => v.ty == Ty::Num(t),
    }
}

/// An argument that may be a number of another type than its own, once a type
/// is written where it stands.
struct Number {
    own: NumType,
    /// All that it can be.
    types: Vec<NumType>,
    span: Span,
}

impl Number {
    fn of(e: &ast::Expr, v: &ir::Expr) -> Option<Number> {
        let Ty::Num(own) = v.ty else {
            return None;
        };
        let mut types = NumType::ALL.to_vec();
        types.retain(|t| can_be(e, v, *t));
        let other = types.iter().any(|t| *t != own);
        other.then_some(Number {
            own,
            types,
            span: v.span,
        })
    }

    fn can_be(&self, t: &GArg) -> bool {
        matches!(t, GArg::Ty(Ty::Num(t)) if self.types.contains(t))
    }
}

impl<'a> Checker<'a> {
    pub(super) fn call(
        &mut self,
        e: &'a ast::Expr,
        callee: &'a ast::Expr,
        args: &'a [Arg],
    ) -> ir::Expr {
        let span = e.span;
        let (target, text, targs): (Target, String, &'a [ast::Type]) = match &callee.kind {
            AstExpr::Name { name, type_args } => {
                match self.callee_target(name, type_args, callee.span) {
                    Ok(Some(t)) => (t, name_text(name), type_args.as_slice()),
                    Ok(None) => {
                        let v = self.open_expr(callee, None);
                        let text = name_text(name);
                        match self.value_target(v, &text, span) {
                            Some(t) => (t, text, &[]),
                            None => return self.args_only(args, span),
                        }
                    }
                    Err(()) => return self.args_only(args, span),
                }
            }
            _ => {
                let v = self.open_expr(callee, None);
                let text = self.src(callee.span);
                match self.value_target(v, &text, span) {
                    Some(t) => (t, UNNAMED.to_string(), &[]),
                    None => return self.args_only(args, span),
                }
            }
        };
        match target {
            Target::List(id, is_array) => self.list_call(id, is_array, targs, args, span),
            Target::ValueOf => {
                if !args.is_empty() {
                    self.error(
                        category::ARITY,
                        span,
                        "value_of takes no arguments, only its value argument",
                    );
                }
                self.value_of(targs, span, true)
            }
            t => {
                if let (
                    Target::Fn {
                        maker: FnMaker::Builtin(b),
                        ..
                    },
                    Some(Arg::Named(id, kind)),
                ) = (&t, args.last())
                    && b.name() == "panic"
                    && id.name == "kind"
                {
                    return self.panic_kind(t, &text, targs, &args[..args.len() - 1], kind, span);
                }
                self.apply(t, &text, targs, args, span)
            }
        }
    }

    /// `(panic message kind = name)` (`#panic_kind`): the call becomes the
    /// prelude's panic_kind operation, with the kind as a second argument.
    /// Name resolution has already refused it outside the prelude.
    fn panic_kind(
        &mut self,
        t: Target,
        text: &str,
        targs: &'a [ast::Type],
        rest: &'a [Arg],
        kind: &'a ast::Expr,
        span: Span,
    ) -> ir::Expr {
        let mut e = self.apply(t, text, targs, rest, span);
        let named = match &kind.kind {
            AstExpr::Name { name, type_args } if type_args.is_empty() => name.as_ident(),
            _ => None,
        };
        let Some(named) = named.filter(|i| crate::builtins::PANIC_KINDS.contains(&i.name.as_str()))
        else {
            self.error(
                category::NAME,
                kind.span,
                "panic's kind is the name of a panic kind, such as bad_bounds",
            );
            return e;
        };
        if let E::Call(c) = &mut e.kind
            && let Callee::Fn(FnRef::Builtin { id, .. }) = &mut c.callee
            && let Some(op) = crate::builtins::intrinsic("panic_kind")
        {
            *id = op;
            c.arity = 2;
            c.args.push((
                1,
                ir::Expr {
                    kind: E::Lit(ir::Lit::Str(named.name.clone())),
                    ty: Ty::Str,
                    span: kind.span,
                },
            ));
        }
        e
    }

    /// Checks the arguments of a call whose callee had an error.
    fn args_only(&mut self, args: &'a [Arg], span: Span) -> ir::Expr {
        for a in args {
            if let Arg::Positional(x) | Arg::Named(_, x) = a {
                self.expr(x, None);
            }
        }
        ir::Expr::error(span)
    }

    fn value_target(&mut self, v: ir::Expr, text: &str, span: Span) -> Option<Target> {
        match &v.ty {
            Ty::Fn(f) => {
                let f = (**f).clone();
                let names = match &v.kind {
                    E::Local(l) => self.locals.get(l).and_then(|info| info.names.as_ref()),
                    _ => None,
                };
                let (params, names_known) = match names {
                    Some(n) => ((**n).clone(), true),
                    None => (anonymous(&f), false),
                };
                // its type arguments are settled at the call. A generic local
                // never gets here (Checker::callee_target)
                let generic = matches!(&v.kind, E::Closure(d) if !d.forall.is_empty());
                Some(Target::Value {
                    value: if generic { generic_closure(v) } else { v },
                    sig: f,
                    params,
                    names_known,
                    generic,
                })
            }
            Ty::Error => None,
            t => {
                let shown = self.show(t);
                self.take_back_bracket(&v, true);
                self.error(
                    category::TYPE_MISMATCH,
                    span,
                    format!("{text} is {}, not a function", a(&shown)),
                );
                None
            }
        }
    }

    /// What a name in the callee position calls. `Ok(None)`: a value, to
    /// check as an expression.
    fn callee_target(
        &mut self,
        name: &'a ast::Name,
        targs: &'a [ast::Type],
        span: Span,
    ) -> Result<Option<Target>, ()> {
        let _ = targs;
        let Some(nr) = self.res.name(name) else {
            return Err(());
        };
        let rest = &name.parts[nr.parts..];
        let fixed = |maker, sig: FnTy| Target::Fn {
            params: anonymous(&sig),
            maker,
            sig,
            names_known: false,
            struct_ctor: false,
            fieldless: false,
        };
        let t = match nr.res {
            // its type arguments are settled at the call, as a define's are
            Res::Local(l) if rest.is_empty() && self.locals.get(&l).is_some_and(|i| i.generic) => {
                let info = self.locals[&l].clone();
                let Ty::Fn(f) = &info.ty else {
                    return Err(());
                };
                self.use_local(l);
                Target::Value {
                    value: ir::Expr {
                        kind: E::Local(l),
                        ty: info.ty.clone(),
                        span: name.span,
                    },
                    sig: (**f).clone(),
                    params: match &info.names {
                        Some(n) => (**n).clone(),
                        None => anonymous(f),
                    },
                    names_known: info.names.is_some(),
                    generic: true,
                }
            }
            Res::Local(_) => return Ok(None),
            Res::Item(id) => match self.res.item(id).kind {
                ItemKind::Define { is_fn: true } if rest.is_empty() => {
                    let t = self.define_type(id, span);
                    let Ty::Fn(f) = t else {
                        return Err(());
                    };
                    let value_span = match &self.item_ast(id).kind {
                        ast::ItemKind::Define { value, .. } => value.span,
                        _ => unreachable!(),
                    };
                    let params = match self.fn_sigs.get(&value_span) {
                        Some(s) => s.params.clone(),
                        None => anonymous(&f),
                    };
                    Target::Fn {
                        maker: FnMaker::Define(id),
                        sig: *f,
                        params,
                        names_known: true,
                        struct_ctor: false,
                        fieldless: false,
                    }
                }
                ItemKind::Struct if rest.is_empty() => self.ctor_target(Adt::Item(id), None),
                ItemKind::Method { .. } if rest.is_empty() => {
                    let Some((_, m)) = self.method_info(id) else {
                        return Err(());
                    };
                    fixed(FnMaker::Method(id), m.ty)
                }
                _ => return Ok(None),
            },
            Res::Variant(id, v) if rest.is_empty() => self.ctor_target(Adt::Item(id), Some(v)),
            Res::BuiltinVariant(b, v) if rest.is_empty() => {
                self.ctor_target(builtin_adt(b.name()), Some(v))
            }
            Res::Builtin(b) => match b.kind() {
                // as a value with no call, name_expr reports these
                BuiltinKind::Variadic | BuiltinKind::SpecialForm if !rest.is_empty() => {
                    self.no_fields(b.name(), span);
                    return Err(());
                }
                BuiltinKind::Function if !rest.is_empty() => return Ok(None),
                BuiltinKind::Variadic => Target::List(b, b.name() == "array"),
                BuiltinKind::Function if b.name() == "value_of" => Target::ValueOf,
                BuiltinKind::Function | BuiltinKind::SpecialForm => {
                    let sig = self.sigs.get(b).cloned().expect("a built-in's signature");
                    fixed(FnMaker::Builtin(b), sig)
                }
                BuiltinKind::Struct(_) if rest.is_empty() => self.ctor_target(Adt::Pair, None),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        Ok(Some(t))
    }

    /// The constructor of a struct or a variant. An enum's own name is none:
    /// `name_expr` reports it.
    fn ctor_target(&mut self, adt: Adt, variant: Option<usize>) -> Target {
        let info = self.adt_of(adt).clone();
        let v = variant.unwrap_or(0);
        let params = info.variants[v]
            .fields
            .iter()
            .map(|f| SigParam {
                name: Some(f.name.clone()),
                ty: f.ty.clone(),
                has_default: f.has_default,
                positional: f.positional,
            })
            .collect();
        Target::Fn {
            maker: FnMaker::Ctor(adt, variant),
            sig: ctor_ty(&info, v),
            params,
            names_known: true,
            struct_ctor: !info.is_enum,
            fieldless: info.is_enum && info.variants[v].fields.is_empty(),
        }
    }

    /// A callee's type with type parameters of its own. In a call of a generic
    /// fn inside itself, its parameters are also in scope, where they stand for
    /// what the caller was given (`#type_parameters_per_call`). Those of the
    /// call are other ones, which nothing has settled yet. They keep their
    /// names, for messages.
    pub(super) fn apart(&mut self, f: FnTy) -> FnTy {
        if f.forall.is_empty()
            || self
                .params_in_scope()
                .is_disjoint(&f.forall.iter().copied().collect())
        {
            return f;
        }
        let new: Vec<ParamId> = f
            .forall
            .iter()
            .map(|p| {
                let name = self.params.name(*p).to_string();
                self.params.add(name, p.kind)
            })
            .collect();
        ty::rename_params(&f, &new)
    }

    /// The type arguments written after a name, by its forall list's kinds
    /// (`#type_argument_order`, `#omitted_type_arguments`).
    pub(super) fn given_targs(
        &mut self,
        forall: &[ParamId],
        targs: &'a [ast::Type],
        what: &str,
        span: Span,
    ) -> Option<Vec<GArg>> {
        if targs.len() > forall.len() {
            let n = forall.len();
            let message = match n {
                0 => format!("{what} takes no type arguments"),
                1 => format!("{what} takes one type argument"),
                2 => format!("{what} takes two type arguments"),
                _ => format!("{what} takes {n} type arguments"),
            };
            self.error(category::TYPE, span, message);
            return None;
        }
        let mut out = Vec::new();
        for (p, t) in forall.iter().zip(targs) {
            let name = self.params.name(*p).to_string();
            out.push(self.lower_arg(t, p.kind, &name)?);
        }
        Some(out)
    }

    /// Settles the outputs of bounds whose inputs are known, in order
    /// (`#bounds_settle_outputs`, `#lookup_by_inputs`), and gives what is
    /// still open of `vars`.
    pub(super) fn settle_by_bounds(
        &self,
        bounds: &[Goal],
        s: &mut Subst,
        vars: &[ParamId],
    ) -> Open {
        let open = |s: &Subst| {
            vars.iter()
                .copied()
                .filter(|p| !s.contains_key(p))
                .collect()
        };
        let before: Vec<ParamId> = open(s);
        let failed = self.solver().settle_outputs(bounds, s, vars);
        let mut missing: Vec<ParamId> = open(s);
        missing.retain(|p| !failed.contains(p));
        Open {
            missing,
            failed,
            before,
            settled_by: HashMap::new(),
        }
    }

    /// The message for the type parameters that are missing where a function is
    /// used (`#unsettled_type_parameter`). `args` has what is known of its type
    /// arguments, and each open parameter as itself. `bounds` are as they are
    /// declared: the order in which they settle outputs matters. What a bound
    /// settles once the rest is given is not named ([`Checker::asked`],
    /// [`Checker::fewest`]).
    pub(super) fn unsettled_message(
        &self,
        targs: TypeArgs,
        args: &[GArg],
        bounds: &[Goal],
        open: &Open,
    ) -> String {
        let names = match targs {
            TypeArgs::Never(_, by_args) => {
                let never = self.beyond_arguments(by_args, bounds, open);
                let (hidden, rest): (Vec<_>, Vec<_>) =
                    open.missing.iter().partition(|p| never.contains(p));
                let before: HashSet<ParamId> = open.before.iter().copied().collect();
                let beyond = before.difference(by_args).copied().collect();
                let hidden = self.fewest(bounds, &beyond, &hidden, |_| true);
                let rest = self.fewest(bounds, &before, &rest, |p| by_args.contains(p));
                let mut names = open.missing.clone();
                names.retain(|p| hidden.contains(p) || rest.contains(p));
                names
            }
            _ => self.asked(bounds, open).to_vec(),
        };
        self.advice(targs, args, bounds, open, &names)
    }

    /// The message that says that nothing settles `missing`, and what to do. The
    /// rest is as in [`Checker::unsettled_message`].
    pub(super) fn advice(
        &self,
        targs: TypeArgs,
        args: &[GArg],
        bounds: &[Goal],
        open: &Open,
        missing: &[ParamId],
    ) -> String {
        let names = self.or_names(missing);
        let text = match targs {
            TypeArgs::After(text) => text,
            TypeArgs::OnceBound => {
                return format!(
                    "nothing settles {names}; type arguments follow a name, so bind the fn first"
                );
            }
            TypeArgs::Never(what, by_args) => {
                let never = self.beyond_arguments(by_args, bounds, open);
                let mut hidden = missing.to_vec();
                hidden.retain(|p| never.contains(p));
                let then = match hidden.is_empty() {
                    true => format!("so only its arguments can settle {names}"),
                    false => format!("and no argument can settle {}", self.or_names(&hidden)),
                };
                return format!("nothing settles {names}; {what} takes no type arguments, {then}");
            }
        };
        let end = args
            .iter()
            .rposition(|a| missing.iter().any(|p| p.arg() == *a));
        let args = &args[..end.map_or(0, |i| i + 1)];
        // one that an argument settled is open here if the caller leaves it out
        let named = missing.iter().chain(open.settled_by.keys());
        let open = |a: &GArg| named.clone().find(|p| p.arg() == *a);
        let known: Vec<String> = args
            .iter()
            .filter(|a| open(a).is_none())
            .map(|a| self.show_arg(a))
            .collect();
        let known: Vec<&String> = known.iter().collect();
        let mut w = text.to_string();
        for a in args {
            w.push(' ');
            w.push_str(&match open(a) {
                Some(p) => format!("[{}]", self.hole(*p, &known)),
                None => ty::bracketed(self.show_arg(a)),
            });
        }
        format!("nothing settles {names}; write {w}")
    }

    /// What stands for a type argument that the reader has to fill in, for the
    /// parameter `p`. What is `known` is written as it is, so this can't be a name
    /// that stands there: a parameter of the code around the use, or a type of
    /// another module.
    pub(super) fn hole(&self, p: ParamId, known: &[&String]) -> String {
        let name = self.params.name(p);
        let names = |k: &&String| k.split([' ', '[', ']', '(', ')']).any(|w| w == name);
        match known.iter().any(names) {
            true => "_".to_string(),
            false => name.to_string(),
        }
    }

    /// Type parameters as "nothing settles" names them.
    pub(super) fn or_names(&self, params: &[ParamId]) -> String {
        let names: Vec<&str> = params.iter().map(|p| self.params.name(*p)).collect();
        names.join(" or ")
    }

    /// Whether an argument is just the name of a built-in type. It is meant for a
    /// type argument, and `name_expr` always reports it (`#casts_are_methods`).
    fn is_bare_type(&self, arg: &Arg) -> bool {
        let Arg::Positional(x) = arg else {
            return false;
        };
        let AstExpr::Name { name, .. } = &x.kind else {
            return false;
        };
        self.res
            .name(name)
            .is_some_and(|r| matches!(r.res, Res::Builtin(b) if b.kind() == BuiltinKind::Type))
    }

    /// Binds a call's or a recur's arguments to parameters, by position
    /// and by name (`#positional_arguments`, `#named_arguments`,
    /// `#parameter_separator`, `#recur_arguments`). `names_known`: the
    /// callee's names are known where the call is written
    /// (`#names_known_at_call`).
    pub(super) fn bind_args(
        &mut self,
        params: &[SigParam],
        args: &'a [Arg],
        names_known: bool,
        text: &str,
        span: Span,
        allow_copy: bool,
    ) -> Bound<'a> {
        let mut out = Bound {
            args: Vec::new(),
            copy: None,
            given: vec![false; params.len()],
            types: 0,
        };
        // a type with no [ ] has a report. It takes no parameter where there are
        // too many arguments, so that it does not shift those after it
        let binding = args.iter().filter(|a| !matches!(a, Arg::Copy(..)));
        let too_many = binding.count().saturating_sub(params.len());
        let mut pos = 0;
        let mut named_seen = false;
        // one binding error per call: the ones after it follow from it
        let first = self.diags.len();
        for (k, arg) in args.iter().enumerate() {
            match arg {
                Arg::Positional(x) => {
                    if let Some((copied, dots)) = out.copy {
                        // #copy_only_bindings
                        let c = self.src(dots.to(copied.span));
                        self.error(category::ARITY, x.span, format!("only bindings follow {c}"));
                        self.expr(x, None);
                        continue;
                    }
                    if named_seen {
                        self.error(category::ARITY, x.span, "positional arguments come first");
                        self.expr(x, None);
                        continue;
                    }
                    if out.types < too_many && self.is_bare_type(arg) {
                        self.expr(x, None);
                        out.types += 1;
                        continue;
                    }
                    if pos >= params.len() {
                        let n = params.len();
                        let message = match n {
                            0 => format!("{text} takes no arguments"),
                            1 => format!("{text} takes one argument"),
                            2 => format!("{text} takes two arguments"),
                            _ => format!("{text} takes {n} arguments"),
                        };
                        self.error(category::ARITY, x.span, message);
                        self.expr(x, None);
                        pos += 1;
                        continue;
                    }
                    if !params[pos].positional {
                        let n = params[pos].name.clone().unwrap_or_default();
                        self.error(
                            category::ARITY,
                            x.span,
                            format!("{n} is name-only; write {n} = ..."),
                        );
                        self.expr(x, None);
                        pos += 1;
                        continue;
                    }
                    out.given[pos] = true;
                    out.args.push((pos, x));
                    pos += 1;
                }
                Arg::Named(id, x) => {
                    named_seen = true;
                    if !names_known {
                        self.error(
                            category::ARITY,
                            id.span,
                            format!("{text}'s names are not known here, so it binds by position"),
                        );
                        self.expr(x, None);
                        continue;
                    }
                    let Some(i) = params
                        .iter()
                        .position(|p| p.name.as_deref() == Some(&id.name))
                    else {
                        self.error(
                            category::ARITY,
                            id.span,
                            format!("{text} has no parameter {}", id.name),
                        );
                        self.expr(x, None);
                        continue;
                    };
                    if out.given[i] {
                        self.error(
                            category::ARITY,
                            id.span,
                            format!("{} is bound twice", id.name),
                        );
                        self.expr(x, None);
                        continue;
                    }
                    out.given[i] = true;
                    out.args.push((i, x));
                }
                Arg::Copy(name, dots) => {
                    if !allow_copy {
                        self.error(
                            category::ARITY,
                            *dots,
                            format!("{text} cannot copy fields; only a struct's constructor can"),
                        );
                        continue;
                    }
                    if k != 0 || out.copy.is_some() {
                        let c = self.src(dots.to(name.span));
                        self.error(
                            category::ARITY,
                            *dots,
                            format!("{c} comes first, then bindings"),
                        );
                        continue;
                    }
                    out.copy = Some((name, *dots));
                }
            }
        }
        let _ = span;
        let mut seen = false;
        let mut k = first;
        while k < self.diags.len() {
            if self.diags[k].category == category::ARITY {
                if seen {
                    self.diags.remove(k);
                    continue;
                }
                seen = true;
            }
            k += 1;
        }
        out
    }

    /// Applies a callee to its arguments.
    fn apply(
        &mut self,
        target: Target,
        text: &str,
        targs: &'a [ast::Type],
        args: &'a [Arg],
        span: Span,
    ) -> ir::Expr {
        let (sig, params, names_known, struct_ctor, fieldless) = match &target {
            Target::Fn {
                sig,
                params,
                names_known,
                struct_ctor,
                fieldless,
                ..
            } => (
                sig.clone(),
                params.clone(),
                *names_known,
                *struct_ctor,
                *fieldless,
            ),
            Target::Value {
                sig,
                params,
                names_known,
                ..
            } => (sig.clone(), params.clone(), *names_known, false, false),
            _ => unreachable!(),
        };
        let sig = self.apart(sig);
        // a called accessor is a value too, which has its type arguments, given
        // or open
        let accessor = match &target {
            Target::Value { value, .. } => match &value.kind {
                E::Func(r) => Some(r.targs().to_vec()),
                _ => None,
            },
            _ => None,
        };
        let by_args;
        let takes = match &target {
            Target::Value { generic: false, .. } if accessor.is_none() => {
                by_args = lookup::settles(&sig.params, &sig.forall, &self.traits);
                TypeArgs::Never(text, &by_args)
            }
            _ => TypeArgs::of(text),
        };
        let Some(given) = self.given_targs(&sig.forall, targs, text, span) else {
            return self.args_only(args, span);
        };
        let mut s: Subst = sig.forall.iter().copied().zip(given).collect();
        let given_s = s.clone();
        let vars: Vec<ParamId> = sig
            .forall
            .iter()
            .copied()
            .filter(|p| !s.contains_key(p))
            .collect();
        let varset: HashSet<ParamId> = vars.iter().copied().collect();
        let before = self.diags.len();
        let bound = self.bind_args(&params, args, names_known, text, span, struct_ctor);
        let bind_failed = self.diags[before..]
            .iter()
            .any(|d| d.category == category::ARITY);
        // what an argument with a report would settle. That it is open follows
        // from the same mistake
        let mut hidden: HashSet<ParamId> = HashSet::new();
        // left-out parameters (#omitted_arguments). One report is for them all
        if bound.copy.is_none() && !bind_failed {
            let n = params.len();
            let left_out = |i: &usize| {
                let default = params[*i].has_default && names_known;
                !bound.given[*i] && !default && i + sig.optional < n
            };
            let left_out: Vec<usize> = (0..n).filter(left_out).collect();
            if let Some(&i) = left_out.first() {
                let message = match &params[i].name {
                    Some(name) if names_known => format!("{name} has no default"),
                    _ => match n {
                        1 => format!("{text} takes one argument"),
                        2 => format!("{text} takes two arguments"),
                        _ => format!("{text} takes {n} arguments"),
                    },
                };
                self.error(category::ARITY, span, message);
            }
            let types: Vec<Ty> = left_out.iter().map(|i| sig.params[*i].clone()).collect();
            hidden.extend(lookup::settles(&types, &vars, &self.traits));
        }
        // the arguments, each checked on its own (#literal_argument_types), and
        // whether it is already compared with its parameter
        let mut irs: Vec<(usize, ir::Expr, bool)> = Vec::new();
        let mut settled_by: HashMap<ParamId, Span> = HashMap::new();
        // Beside a type with no [ ], a number with no suffix may have another type
        // once the [ ] is there. These are the parameters that only such numbers
        // settle, with those numbers
        let mut numbers: HashMap<ParamId, Vec<Number>> = HashMap::new();
        for &(pi, arg) in &bound.args {
            let pty = sig.params[pi].clone();
            let written = pty.subst(&given_s);
            let mut free = HashSet::new();
            written.free_params(&mut free);
            // of a type with a fault, that is the error, so nothing is compared
            // with it (below)
            let known = !free.iter().any(|p| varset.contains(p));
            let want = (known && ty::fault(&written).is_none()).then_some(written);
            let v = self.expr(arg, want.as_ref());
            if bound.types > 0
                && let Ty::Param(p) = &pty
                && varset.contains(p)
                && let Some(number) = Number::of(arg, &v)
            {
                let fits = match (numbers.get(p), s.get(p)) {
                    (Some(others), _) => number.types.iter().any(|t| {
                        let t = GArg::Ty(Ty::Num(*t));
                        others.iter().all(|n| n.can_be(&t))
                    }),
                    (None, Some(old)) => number.can_be(old),
                    (None, None) => true,
                };
                if fits {
                    if !s.contains_key(p) {
                        numbers.entry(*p).or_default().push(number);
                    }
                    irs.push((pi, v, true));
                    continue;
                }
            }
            let mut trial = s.clone();
            let matched = ty::match_ty(&pty, &v.ty, &varset, &mut trial, &self.traits);
            // the argument before this one that settled p, if `old` is what it
            // gave. If not, this one gives both
            let matched = matched.map_err(|(p, old, new)| {
                let from = settled_by.get(&p).filter(|_| s.get(&p) == Some(&old));
                (p, old, new, from.copied())
            });
            let clash = vars.iter().find_map(|p| {
                let new = trial.get(p)?;
                let n = numbers.get(p)?.iter().find(|n| !n.can_be(new))?;
                let old = GArg::Ty(Ty::Num(n.own));
                Some((*p, old, new.clone(), Some(n.span)))
            });
            let mut matched = matched.and(clash.map_or(Ok(()), Err));
            // A bare variant does not say what p is if this argument does, and its
            // call would fit that. The comparison below reports it
            if let Err((p, _, new, _)) = &matched
                && bound.types == 0
                && self.lack_calls(&irs, &sig, &s, *p, new)
            {
                let mut without = s.clone();
                without.remove(p);
                if ty::match_ty(&pty, &v.ty, &varset, &mut without, &self.traits).is_ok() {
                    trial = without;
                    matched = Ok(());
                }
            }
            match matched {
                Ok(()) => {
                    for (k, t) in &trial {
                        if s.get(k) != Some(t) {
                            settled_by.insert(*k, v.span);
                        }
                    }
                    numbers.retain(|p, _| !trial.contains_key(p));
                    s = trial;
                    irs.push((pi, v, false));
                }
                Err((p, old, new, from)) => {
                    // #type_argument_conflicts
                    let pname = self.params.name(p).to_string();
                    let from = from.map(|sp| self.src(sp));
                    // the whole parameter: where it wants a function, such as a
                    // [-> [V N 2]], the call would not fit
                    let want = pty.subst(&with_open(&s, &vars));
                    let (o, n) = (self.show_arg(&old), self.show_arg(&new));
                    let here = self.src(v.span);
                    // either argument may be the wrong one, so a report on the
                    // bracket of this one stays, unless it lacks a call
                    let message = match from {
                        Some(from) => {
                            let why =
                                KnownBy::settled(&want, format!("{pname} is {o} from {from}"));
                            let reported = self.report_calls(&[&v], &want, &why);
                            let differ = format!("{pname} is {o} from {from} but {n} from {here}");
                            (!reported).then_some(differ)
                        }
                        None => Some(format!("{pname} is both {o} and {n} from {here}")),
                    };
                    if let Some(message) = message {
                        self.error(category::TYPE_MISMATCH, v.span, message);
                        self.disagree.insert(v.span);
                    }
                    hidden.extend(lookup::settles(&[pty], &vars, &self.traits));
                    irs.push((pi, v, true));
                }
            }
        }
        // ..source settles every type argument (#copy_source)
        let mut by_source = Subst::new();
        let copy = bound.copy.map(|(name, dots)| {
            let v = self.name_expr(name, &[], name.span);
            self.note_error(&v.ty, name.span);
            let whole = sig.output.clone();
            // a bare variant does not say what p is, since the source does
            let _ = ty::match_ty(&whole, &v.ty, &varset, &mut by_source, &self.traits);
            for p in &vars {
                let new = by_source.get(p).filter(|new| s.get(p) != Some(new));
                if let Some(new) = new
                    && self.lack_calls(&irs, &sig, &s, *p, new)
                {
                    settled_by.remove(p);
                    s.insert(*p, new.clone());
                }
            }
            let mut trial = s.clone();
            let _ = ty::match_ty(&whole, &v.ty, &varset, &mut trial, &self.traits);
            s = trial;
            if !ty::fits(&v.ty, &whole.subst(&s), &self.traits) {
                hidden.extend(&vars);
                let (got, want) = (self.show(&v.ty), self.show(&whole.subst(&s)));
                self.error(
                    category::TYPE_MISMATCH,
                    dots.to(name.span),
                    format!("{} is {}, not {}", name_text(name), a(&got), a(&want)),
                );
            }
            v
        });
        // such numbers do not say what the parameter is, unless a bound gives it a
        // type that one of them can't have
        if !numbers.is_empty() {
            let mut by_bounds = s.clone();
            self.settle_by_bounds(&sig.bounds, &mut by_bounds, &vars);
            numbers.retain(|p, numbers| {
                let given = by_bounds.get(p).filter(|t| !t.has_error());
                let Some(n) = given.and_then(|t| numbers.iter().find(|n| !n.can_be(t))) else {
                    return true;
                };
                settled_by.insert(*p, n.span);
                s.insert(*p, GArg::Ty(Ty::Num(n.own)));
                false
            });
        }
        // nor do such arguments where a bound says it, as the T of a [Push C T]
        let of_fn = |t: &GArg| t.as_ty().is_some_and(holds_fn);
        for p in &vars {
            if bound.types > 0 || !s.get(p).is_some_and(of_fn) {
                continue;
            }
            let mut without = s.clone();
            without.remove(p);
            self.settle_by_bounds(&sig.bounds, &mut without, &vars);
            let new = without.get(p).filter(|new| s.get(p) != Some(new));
            if new.is_some_and(|new| self.lack_calls(&irs, &sig, &s, *p, new)) {
                settled_by.remove(p);
                s = without;
            }
        }
        // outputs settled by lookup (#lookup_by_inputs)
        let mut open = self.settle_by_bounds(&sig.bounds, &mut s, &vars);
        open.settled_by = settled_by;
        let mut given = irs.iter().map(|(_, v, _)| v).chain(&copy);
        let arg_error = bind_failed || given.any(|v| v.ty.has_error());
        let bare_type = args.iter().any(|a| self.is_bare_type(a));
        let explained = !open.is_empty() && (arg_error || bare_type);
        if !open.is_empty() {
            // what the call gives may be known in part, and is then no error type
            self.note_error(&Ty::Error, span);
        }
        // the bounds are proved at what is known, without the error types
        let known = s.clone();
        // the same, with an error type for what only an uncalled variant says, or a
        // bound from that
        let mut said = known.clone();
        let has_fn = known.values().any(of_fn);
        if has_fn {
            said = given_s;
            for (pi, v, _) in &irs {
                let (pty, mut says) = (&sig.params[*pi], self.surely(v));
                if pty.is_fn() && says.is_error() {
                    // a function is wanted, so the variant is right without a call
                    says = v.ty.clone();
                }
                let _ = ty::match_ty(pty, &says, &varset, &mut said, &self.traits);
            }
            // for the bounds that is a type of which nothing is known, so an impl
            // for any type still gives the rest
            let any = self.params.add("_", Kind::Type);
            for a in said.values_mut() {
                *a = ty::fill_with(a, &any.arg());
            }
            self.settle_by_bounds(&sig.bounds, &mut said, &vars);
            let error = Subst::from([(any, GArg::Ty(Ty::Error))]);
            let says = |(p, a): (&ParamId, &GArg)| match said.get(p) {
                Some(says) => (*p, says.subst(&error)),
                None => (*p, GArg::Ty(a.as_ty().map_or(Ty::Error, ty::outline))),
            };
            said = known.iter().map(says).collect();
        }
        let mut sure = said.clone();
        sure.retain(|p, a| known.get(p) == Some(a));
        sure.extend(by_source.into_iter().filter(|(_, a)| !a.has_error()));
        for p in open.missing.iter().chain(&open.failed) {
            s.insert(*p, GArg::Ty(Ty::Error));
        }
        // what would still be open if such numbers settled their parameters
        let by_numbers = numbers.into_keys().collect();
        let still = self.open_without(&by_numbers, &sig.bounds, &open);
        let mut open_types = Subst::new();
        for p in still.missing.iter().chain(&still.failed) {
            if p.kind == Kind::Type {
                open_types.insert(*p, GArg::Ty(Ty::Error));
            }
        }
        // every argument fits its parameter. None can fit one whose type holds
        // a value that is no value argument (#value_argument_fits_kind,
        // #nested_expressions_flatten), so that is the error. One whose type
        // holds an open type parameter is not compared: the argument may be why
        // it is open. Of a type with an open value, the rest is compared
        let mut wants = Vec::new();
        let mut fault = None;
        for (pi, v, done) in &irs {
            let pty = &sig.params[*pi];
            let want = pty.subst(&s);
            let bad = ty::fault(&want);
            let open_type = pty.subst(&open_types).has_error();
            // a bare variant whose call would fit is wrong whatever is open
            let lacks_call = open_type && !self.lacking_calls(&[(v, want.clone())]).is_empty();
            let compared = bad.is_none() && !done && (!open_type || lacks_call);
            if compared && !ty::fits(&v.ty, &want, &self.traits) {
                hidden.extend(lookup::settles(
                    std::slice::from_ref(pty),
                    &vars,
                    &self.traits,
                ));
            }
            wants.push(compared.then_some(want));
            fault = fault.or(bad);
        }
        let mut asked = self.open_without(&hidden, &sig.bounds, &open);
        if !explained && !asked.missing.is_empty() {
            let message = if fieldless && sig.forall.len() == 1 {
                format!("{text} needs its type argument")
            } else {
                let args: Vec<GArg> = match &accessor {
                    Some(targs) => targs.iter().map(|a| a.subst(&sure)).collect(),
                    None => ty::filled(&sig.forall, &sure),
                };
                // one that a bound settled from such a variant is open too
                for p in known.keys().filter(|p| !sure.contains_key(p)) {
                    asked.settled_by.entry(*p).or_insert(span);
                }
                self.unsettled_message(takes, &args, &sig.bounds, &asked)
            };
            self.error(category::TYPE, span, message);
            // Where a function is given for a type that is none, or the other way
            // round, this report is the one, as it is where they are compared.
            // That holds only if nothing is open once this argument is corrected:
            // if something is, the report may be about that alone
            for (pi, v, _) in &irs {
                let pty = &sig.params[*pi];
                let mut given = lookup::settles(std::slice::from_ref(pty), &vars, &self.traits);
                given.extend(&hidden);
                let rest = self.open_without(&given, &sig.bounds, &open);
                if !matches!(pty, Ty::Param(_)) && rest.missing.is_empty() {
                    self.take_back_bracket(v, pty.is_fn());
                }
            }
        }
        // what the arguments say that a variant beside them lacks
        said.extend(sure);
        let said = with_open(&said, &vars);
        if has_fn {
            self.sure_types.insert(span, sig.output.subst(&said));
        }
        let mut out_args = Vec::new();
        for ((pi, v, _), want) in irs.into_iter().zip(wants) {
            if let Some(want) = want {
                let place = match &params[pi].name {
                    Some(n) => n.clone(),
                    None => format!("argument {} of {text}", pi + 1),
                };
                self.compare(&v, &want, &place);
            }
            self.name_calls(&v, &sig.params[pi].subst(&said));
            out_args.push((pi, v));
        }
        // the bounds, at the settled types (#bounds_proved_at_call). Only an
        // error type, which has a report, lets a failed output go without one
        let mut prove = !known.values().any(GArg::has_error);
        prove &= open.is_empty() || !arg_error;
        let proved = match prove {
            true => self.prove_at_use(takes, &sig.forall, &sig.bounds, &known, &open, span),
            false => Proved::Yes,
        };
        // a call whose arguments do not bind has no type to go on with
        let malformed = self.diags[before..]
            .iter()
            .any(|d| d.category == category::ARITY);
        let mut output = sig.output.subst(&s);
        fault = fault.or_else(|| ty::fault(&output));
        if malformed || fault.is_some() {
            output = Ty::Error;
        }
        // one error for the call. What is open is reported, and may be why
        if let Some(fault) = fault
            && !malformed
            && open.is_empty()
        {
            self.fault_at_use(fault, proved, span);
        }
        let targs_out = ty::filled(&sig.forall, &s);
        let callee = match target {
            Target::Fn { maker, .. } => Callee::Fn(maker.make(targs_out)),
            Target::Value { value, generic, .. } => {
                if generic {
                    let ty = Ty::func(
                        sig.params.iter().map(|p| p.subst(&s)).collect(),
                        output.clone(),
                    );
                    Callee::Value(ir::Expr {
                        span: value.span,
                        kind: E::Instantiate {
                            value: Box::new(value),
                            targs: targs_out,
                            index: 0,
                        },
                        ty,
                    })
                } else {
                    Callee::Value(value)
                }
            }
            _ => unreachable!(),
        };
        ir::Expr {
            kind: E::Call(Box::new(ir::Call {
                callee,
                args: out_args,
                copy,
                defaults: Vec::new(),
                arity: params.len(),
            })),
            ty: output,
            span,
        }
    }

    /// Whether each argument in `args` that says what the parameter `p` is, and has
    /// no report, fits its parameter once `p` is `new` and the bare variants in it
    /// are called (`#uncalled_variant`). `s` has the other parameters.
    fn lack_calls(
        &self,
        args: &[(usize, ir::Expr, bool)],
        sig: &FnTy,
        s: &Subst,
        p: ParamId,
        new: &GArg,
    ) -> bool {
        let mut s = with_open(s, &sig.forall);
        s.insert(p, new.clone());
        let mut values = Vec::new();
        for (pi, v, reported) in args {
            let pty = &sig.params[*pi];
            let mut says = Subst::new();
            let _ = ty::match_ty(pty, &v.ty, &HashSet::from([p]), &mut says, &self.traits);
            if !reported && says.contains_key(&p) {
                values.push((v, pty.subst(&s)));
            }
        }
        !self.lacking_calls(&values).is_empty()
    }

    /// A type with parameters filled in, or an error type if that gave a value
    /// that is no value argument, which is reported here: one that does not fit
    /// its kind (`#value_argument_fits_kind`), or one that is left nested
    /// (`#nested_expressions_flatten`).
    pub(super) fn flat(&mut self, t: Ty, span: Span) -> Ty {
        self.flat_at_use(t, Proved::Yes, span)
    }

    /// The same for the type of a function where it is used, with whether its
    /// bounds are `proved` there.
    pub(super) fn flat_at_use(&mut self, t: Ty, proved: Proved, span: Span) -> Ty {
        let Some(fault) = ty::fault(&t) else {
            return t;
        };
        self.fault_at_use(fault, proved, span);
        Ty::Error
    }

    /// Reports a value that a function's type has where it is used. One that
    /// does not fit its kind has no report if a bound is not proved: that is why,
    /// and it has one.
    fn fault_at_use(&mut self, (v, e): (Val, ValError), proved: Proved, span: Span) {
        if proved == Proved::Yes || e == ValError::Nested {
            self.value_error(v, e, span);
        }
    }

    pub(super) fn value_error(&mut self, v: Val, e: ValError, span: Span) {
        let shown = self.show_arg(&GArg::Val(v));
        self.error(category::TYPE, span, format!("{shown} {}", e.words()));
    }

    /// `(list ...)` and `(array ...)` (`#list_builtin`, `#array_builtin`).
    fn list_call(
        &mut self,
        id: BuiltinId,
        is_array: bool,
        targs: &'a [ast::Type],
        args: &'a [Arg],
        span: Span,
    ) -> ir::Expr {
        let word = if is_array { "array" } else { "list" };
        if targs.len() > 1 {
            self.error(
                category::TYPE,
                span,
                format!("{word} takes one type argument"),
            );
            return self.args_only(args, span);
        }
        let given = targs.first().map(|t| self.lower_ty(t));
        let mut item: Option<(Ty, Span)> = given.clone().map(|t| (t, span));
        let mut out = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            let x = match arg {
                Arg::Positional(x) => x,
                Arg::Named(id, x) => {
                    self.error(
                        category::ARITY,
                        id.span,
                        format!("{word} takes no named arguments"),
                    );
                    self.expr(x, None);
                    continue;
                }
                Arg::Copy(_, dots) => {
                    self.error(category::ARITY, *dots, format!("{word} copies no fields"));
                    continue;
                }
            };
            let v = self.expr(x, given.as_ref());
            match &item {
                None if !matches!(v.ty, Ty::Never) => {
                    item = Some((v.ty.clone(), v.span));
                }
                Some((t, from)) if !ty::fits(&v.ty, t, &self.traits) => {
                    let t = t.clone();
                    let from = self.src(*from);
                    let why = KnownBy::settled(&t, format!("T is {} from {from}", self.show(&t)));
                    if given.is_some() {
                        self.coerce(&v, &t, "an item");
                    } else if !self.report_calls(&[&v], &t, &why) {
                        // the items before it, if each is a bare variant whose call
                        // gives what this one is, do not say what T is
                        let before: Vec<&ir::Expr> = out.iter().map(|(_, v)| v).collect();
                        let from = self.src(v.span);
                        let why = format!("T is {} from {from}", self.show(&v.ty));
                        if self.report_calls(&before, &v.ty, &KnownBy::settled(&v.ty, why)) {
                            item = Some((v.ty.clone(), v.span));
                            out.push((i, v));
                            continue;
                        }
                        self.disagree.insert(v.span);
                        // either item may be the wrong one, so a report on the
                        // bracket of this one stays
                        let (x, y) = (self.show(&t), self.show(&v.ty));
                        self.error(
                            category::TYPE_MISMATCH,
                            v.span,
                            format!("{} and {} in one {word}", a(&x), a(&y)),
                        );
                    }
                }
                // an error in a type says nothing, so the next may say more
                Some((t, _)) if given.is_none() && t.has_error() => {
                    let merged = ty::merge(t, &v.ty, &self.traits);
                    if merged != *t {
                        item = Some((merged, v.span));
                    }
                }
                _ => {}
            }
            out.push((i, v));
        }
        let Some((t, _)) = item else {
            // #empty_list
            if given.is_none() {
                let message = if args.is_empty() {
                    format!("{word} has no arguments, so it needs [T]")
                } else {
                    format!("nothing settles T; write ({word} [T] ...)")
                };
                self.error(category::TYPE, span, message);
            }
            return ir::Expr::error(span);
        };
        let said = match given {
            Some(_) => t.clone(),
            None => self.said_by(out.iter().map(|(_, v)| v)),
        };
        for (_, v) in &out {
            self.name_calls(v, &said);
        }
        let n = out.len() as u64;
        let of = |t: Ty| match is_array {
            true => Ty::array(t, Val::Nat(n)),
            false => Ty::list(t),
        };
        if holds_fn(&t) {
            self.sure_types.insert(span, of(said));
        }
        let ty = of(t.clone());
        let mut targs = vec![GArg::Ty(t)];
        if is_array {
            targs.push(GArg::Val(Val::Nat(n)));
        }
        let arity = out.len();
        ir::Expr {
            kind: E::Call(Box::new(ir::Call {
                callee: Callee::Fn(FnRef::Builtin { id, targs, own: 0 }),
                args: out,
                copy: None,
                defaults: Vec::new(),
                arity,
            })),
            ty,
            span,
        }
    }
}

/// What is settled of `params`, with an error type for each that is still open.
fn with_open(s: &Subst, params: &[ParamId]) -> Subst {
    let mut s = s.clone();
    for p in params {
        s.entry(*p).or_insert(GArg::Ty(Ty::Error));
    }
    s
}

/// Whether a type is a function's, or has one as a type argument.
pub(super) fn holds_fn(t: &Ty) -> bool {
    match t {
        Ty::Fn(_) => true,
        Ty::Adt(_, args) => args.iter().filter_map(GArg::as_ty).any(holds_fn),
        _ => false,
    }
}
