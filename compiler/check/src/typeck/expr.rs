//! Expressions (`#expressions`): literals and their types
//! (`#literal_types`), names, fields, do, fn, if, when, unless, match,
//! loop, recur and for.

use std::collections::HashMap;
use std::rc::Rc;

use syntax::Span;
use syntax::ast::{self, ArmBody, Binder, ExprKind as AstExpr, NamePart};
use syntax::diag::category;
use syntax::token::{FancyPart, NumType, NumberLit, NumberValue};

use super::call::{TypeArgs, UNNAMED};
use super::lookup::Proved;
use super::{
    Bound, Checker, FnScope, KnownBy, LocalTy, OpenCall, RecurFrame, SigParam, fn_segments,
    name_text, one_line,
};
use crate::builtins::BuiltinKind;
use crate::ir::{self, Access, ExprKind as E, FnRef};
use crate::resolve::{ItemKind, LocalId, Res};
use crate::ty::{self, Adt, FnTy, GArg, Kind, Subst, Ty, Val, num};

/// The article a type takes in a message: "an i32", "a u8".
pub(super) fn a(word: &str) -> String {
    let mut chars = word.trim_start_matches('[').chars();
    let first = chars.next().unwrap_or('x').to_ascii_lowercase();
    let second = chars.next();
    let an = matches!(first, 'a' | 'e' | 'i' | 'o')
        || (first == 'f' && second.is_some_and(|c| c.is_ascii_digit()));
    if an {
        format!("an {word}")
    } else {
        format!("a {word}")
    }
}

/// The text of a type argument that is no name, `[List u8]` or `[[List u8]]`, in
/// one pair of brackets.
fn in_brackets(arg: &str) -> String {
    let strip = |t: &str| Some(t.strip_prefix('[')?.strip_suffix(']')?.trim().to_string());
    // whether the first bracket is closed only by the last
    let is_pair = |t: &str| {
        let mut depth = 0;
        let closed = t.char_indices().find(|(_, c)| {
            depth += i32::from(*c == '[') - i32::from(*c == ']');
            depth == 0
        });
        closed.is_some_and(|(i, c)| c == ']' && i + 1 == t.len())
    };
    let mut arg = arg.to_string();
    while let Some(inner) = strip(&arg).filter(|t| is_pair(t)) {
        arg = inner;
    }
    arg
}

/// Joins a path's segments with `::`. A default's segment ends in `::=`,
/// and the fn after it follows with no `::` (`#default_fn_path`).
pub(super) fn join_path(path: &[String]) -> String {
    let mut s = String::new();
    for seg in path {
        if !s.is_empty() && !s.ends_with('=') {
            s.push_str("::");
        }
        s.push_str(seg);
    }
    s
}

impl<'a> Checker<'a> {
    pub(super) fn src(&self, span: Span) -> String {
        self.project.sources.text(span).to_string()
    }

    /// Records a local's type, bound in the innermost fn.
    pub(super) fn bind_local(&mut self, l: LocalId, info: LocalTy) {
        self.locals.insert(l, info);
        if let Some(s) = self.cx.fn_scopes.last_mut() {
            s.bound.insert(l);
        }
    }

    pub(super) fn bind_plain(&mut self, l: LocalId, ty: Ty) {
        self.bind_local(
            l,
            LocalTy {
                ty,
                names: None,
                generic: false,
                uncalled: None,
            },
        );
    }

    /// A read of a local: each fn between the read and the binding
    /// captures it (`#closures`).
    pub(super) fn use_local(&mut self, l: LocalId) {
        for s in self.cx.fn_scopes.iter_mut().rev() {
            if s.bound.contains(&l) {
                return;
            }
            if !s.captures.contains(&l) {
                s.captures.push(l);
            }
        }
    }

    /// Checks an expression used as a value. A generic function is one only
    /// with its type arguments, so one with a type parameter left is an error
    /// here (`#unsettled_type_parameter`). `want` is the type written where
    /// the expression stands, which reaches only literals
    /// (`#literal_takes_written_type`).
    pub(super) fn expr(&mut self, e: &'a ast::Expr, want: Option<&Ty>) -> ir::Expr {
        let v = self.open_expr(e, want);
        self.settled(e, v)
    }

    /// Checks an expression that may be a generic function with type
    /// parameters left: a callee, whose arguments settle them, or the fn
    /// literal that a let binds, whose uses do. Its parts are still checked as
    /// values, such as the last item of a do.
    pub(super) fn open_expr(&mut self, e: &'a ast::Expr, want: Option<&Ty>) -> ir::Expr {
        let span = e.span;
        if e.bracket.is_some() {
            self.forms.insert(span, e);
        }
        let out = match &e.kind {
            AstExpr::Literal(l) => self.literal(l, want, span),
            AstExpr::Fancy(parts) => self.fancy(parts, span),
            AstExpr::Name { name, type_args } => self.name_expr(name, type_args, span),
            AstExpr::Call { callee, args } => self.call(e, callee, args),
            AstExpr::Do(items) => self.do_expr(items, want, span),
            AstExpr::Fn(f) => {
                let def = self.fn_literal(f, e, false);
                let ty = Ty::Fn(Box::new(self.fn_sigs[&span].ty.clone()));
                ir::Expr {
                    kind: E::Closure(Rc::new(def)),
                    ty,
                    span,
                }
            }
            AstExpr::If { cond, then, els } => {
                let c = self.condition(cond);
                let t = self.expr(then, want);
                let f = self.expr(els, want);
                let ty = match self.fitting(vec![&t, &f], want, "the branch")[..] {
                    [t, f] => {
                        let ty = self.join(&[t], &t.ty, f, "the branches");
                        ty.unwrap_or(Ty::Error)
                    }
                    [one] => one.ty.clone(),
                    _ => Ty::Error,
                };
                if want.is_none_or(Ty::is_error) {
                    self.name_calls(&t, &ty, &KnownBy::Beside);
                    self.name_calls(&f, &ty, &KnownBy::Beside);
                }
                ir::Expr {
                    kind: E::If {
                        cond: Box::new(c),
                        then: Box::new(t),
                        els: Box::new(f),
                    },
                    ty,
                    span,
                }
            }
            AstExpr::When { cond, body } | AstExpr::Unless { cond, body } => {
                // #when_as_if
                let c = self.condition(cond);
                let b = self.expr(body, Some(&Ty::Unit));
                self.coerce(&b, &Ty::Unit, "the body");
                let unit = ir::Expr {
                    kind: E::Lit(ir::Lit::Unit),
                    ty: Ty::Unit,
                    span,
                };
                let (then, els) = if matches!(e.kind, AstExpr::When { .. }) {
                    (b, unit)
                } else {
                    (unit, b)
                };
                ir::Expr {
                    kind: E::If {
                        cond: Box::new(c),
                        then: Box::new(then),
                        els: Box::new(els),
                    },
                    ty: Ty::Unit,
                    span,
                }
            }
            AstExpr::Match { subject, arms } => self.match_expr(subject, arms, want, span),
            AstExpr::Loop { sig, body } => self.loop_expr(sig, body, None, span),
            AstExpr::Recur(args) => self.recur(args, span),
            AstExpr::For {
                params,
                cond,
                step,
                step_span,
                body,
            } => self.for_expr(params, cond, step, *step_span, body, span),
            AstExpr::Let { binder, ty, value } => self.let_expr(binder, ty.as_deref(), value, span),
            // only an impl entry's value, which the impl's check reads
            AstExpr::Error | AstExpr::Intrinsic => ir::Expr::error(span),
        };
        self.note_error(&out.ty, span);
        if !matches!(e.kind, AstExpr::Literal(_) | AstExpr::Fn(_)) {
            self.check_bracket(e, &out.ty);
        }
        out
    }

    /// An if's or when's condition (`#if_condition`).
    fn condition(&mut self, cond: &'a ast::Expr) -> ir::Expr {
        let c = self.expr(cond, Some(&Ty::Bool));
        if !ty::fits(&c.ty, &Ty::Bool, &self.traits) {
            self.take_back_bracket(&c, false);
            let shown = self.show(&c.ty);
            self.error(
                category::TYPE_MISMATCH,
                c.span,
                format!("the condition must be a bool, not {}", a(&shown)),
            );
        }
        c
    }

    /// The values of an if's branches or a match's arms that are left to
    /// compare with each other. `want` is the type written where the form
    /// stands, if there is one. It tells which values are wrong, and each of
    /// those is reported here and left out. But values that are all of one type
    /// are one mistake, unless just one of several is wrong: the place that wants
    /// another type reports the form.
    fn fitting<'e>(
        &mut self,
        mut values: Vec<&'e ir::Expr>,
        want: Option<&Ty>,
        place: &str,
    ) -> Vec<&'e ir::Expr> {
        if let Some(want) = want.filter(|w| !w.is_error()) {
            let wrong = |v: &&&ir::Expr| !ty::fits(&v.ty, want, &self.traits);
            let one = values.len() > 1 && values.iter().filter(wrong).count() == 1;
            if one || !self.are_one_type(&values) {
                values.retain(|v| self.coerce(v, want, place));
            }
        }
        values
    }

    /// Whether the types of values fit each other, as `join` compares them.
    fn are_one_type(&self, values: &[&ir::Expr]) -> bool {
        let mut all = Ty::Never;
        values.iter().all(|v| {
            let fits = matches!(all, Ty::Never) || ty::fits(&v.ty, &all, &self.traits);
            if fits {
                all = ty::merge(&all, &v.ty, &self.traits);
            }
            fits
        })
    }

    /// The type of a branch or an arm, `y`, and of those `before` it, which must be
    /// one type (`#if_branch_types`, `#arm_types`), or None after a report that
    /// they are not. A Never fits any (`#never_fits_anywhere`). `ty` is what those
    /// before say it is. No type is written that tells which is wrong, so a report
    /// on the bracket of one stays, unless a bare variant is.
    fn join(&mut self, before: &[&ir::Expr], ty: &Ty, y: &ir::Expr, what: &str) -> Option<Ty> {
        if matches!(ty, Ty::Never) || ty::fits(&y.ty, ty, &self.traits) {
            return Some(ty::merge(ty, &y.ty, &self.traits));
        }
        if self.report_calls(&[y], ty, &KnownBy::Beside) {
            return Some(ty.clone());
        }
        if self.report_calls(before, &y.ty, &KnownBy::Beside) {
            return Some(y.ty.clone());
        }
        let (x, y_ty) = (self.show(ty), self.show(&y.ty));
        self.error(
            category::TYPE_MISMATCH,
            y.span,
            format!("{what} are {} and {}", a(&x), a(&y_ty)),
        );
        self.disagree.insert(y.span);
        None
    }

    /// The type of a match's arms, each compared with all that the arms before
    /// it say.
    fn arms_type(&mut self, arms: &[ir::Arm], want: Option<&Ty>) -> Ty {
        let values: Vec<&ir::Expr> = arms.iter().filter_map(ir::Arm::value).collect();
        if values.is_empty() {
            return Ty::Never;
        }
        let fit = self.fitting(values.clone(), want, "the arm");
        let Some((&first, rest)) = fit.split_first() else {
            return Ty::Error;
        };
        // an arm that is reported says nothing of those after it
        let (mut before, mut ty) = (vec![first], first.ty.clone());
        for v in rest {
            if let Some(t) = self.join(&before, &ty, v, "the arms") {
                before.push(v);
                ty = t;
            }
        }
        if want.is_none_or(Ty::is_error) {
            for v in values {
                self.name_calls(v, &ty, &KnownBy::Beside);
            }
        }
        ty
    }

    // ---- literals (#literal_types) ----

    pub(super) fn literal(&mut self, l: &ast::Literal, want: Option<&Ty>, span: Span) -> ir::Expr {
        let (lit, ty) = match l {
            ast::Literal::Number(n) => return self.number(n, want, span),
            ast::Literal::Bool(b) => (ir::Lit::Bool(*b), Ty::Bool),
            ast::Literal::Char(c) => (ir::Lit::Char(*c), Ty::Char),
            ast::Literal::Str(s) => (ir::Lit::Str(s.clone()), Ty::Str),
            ast::Literal::Unit => (ir::Lit::Unit, Ty::Unit),
        };
        ir::Expr {
            kind: E::Lit(lit),
            ty,
            span,
        }
    }

    /// A number literal's type: its suffix (`#suffix_gives_type`), the type
    /// written where it stands (`#literal_takes_written_type`), or its
    /// default (`#default_literal_types`). Its value must fit
    /// (`#literal_fits_type`).
    fn number(&mut self, n: &NumberLit, want: Option<&Ty>, span: Span) -> ir::Expr {
        let is_float_lit = matches!(n.value, NumberValue::Float(_));
        let ty = match (n.suffix, want) {
            (Some(s), _) => s,
            // #float_literals_stay_float. Provisional: whether an integer
            // literal takes a float type from where it is used is open
            // (#open_float_from_integer); here it does not.
            (None, Some(Ty::Num(k))) if k.is_float() == is_float_lit => *k,
            _ if is_float_lit => NumType::F64,
            _ => {
                let NumberValue::Int(v) = &n.value else {
                    unreachable!()
                };
                if int_fits(v, n.negative, NumType::I32) {
                    NumType::I32
                } else if int_fits(v, n.negative, NumType::I64) {
                    NumType::I64
                } else {
                    self.error(
                        category::LITERAL,
                        span,
                        "the literal is too large for an i64; write a suffix, such as _i128",
                    );
                    return ir::Expr::error(span);
                }
            }
        };
        let lit = match &n.value {
            NumberValue::Int(v) if ty.is_float() => ir::Lit::Float {
                negative: n.negative,
                text: v.to_string(),
            },
            NumberValue::Int(v) => {
                if !int_fits(v, n.negative, ty) {
                    let sign = if n.negative { "-" } else { "" };
                    let message = if n.negative && !num::is_signed(ty) {
                        format!("{} cannot be negative", a(ty.as_str()))
                    } else if matches!(ty, NumType::Usize | NumType::Isize) {
                        format!(
                            "{sign}{v} does not fit a 32-bit {}, the narrowest target",
                            ty.as_str()
                        )
                    } else {
                        format!("{sign}{v} does not fit in {}", a(ty.as_str()))
                    };
                    self.error(category::LITERAL, span, message);
                }
                ir::Lit::Int {
                    negative: n.negative,
                    value: v.clone(),
                }
            }
            NumberValue::Float(text) => {
                if !ty.is_float() {
                    self.error(
                        category::LITERAL,
                        span,
                        format!("a float literal is never {}", a(ty.as_str())),
                    );
                } else if !float_fits(text, ty) {
                    self.error(
                        category::LITERAL,
                        span,
                        format!("{text} is outside the range of {}", a(ty.as_str())),
                    );
                }
                ir::Lit::Float {
                    negative: n.negative,
                    text: text.clone(),
                }
            }
        };
        ir::Expr {
            kind: E::Lit(lit),
            ty: Ty::Num(ty),
            span,
        }
    }

    /// A fancy string: a function of string parameters, one for each
    /// distinct name, in order of first appearance (`#fancy_string_value`,
    /// `#repeated_fancy_parameter`, `#fancy_parameters_are_strings`).
    fn fancy(&mut self, parts: &[FancyPart], span: Span) -> ir::Expr {
        let mut params: Vec<String> = Vec::new();
        for p in parts {
            if let FancyPart::Param(n, _) = p
                && !params.contains(n)
            {
                params.push(n.clone());
            }
        }
        let ty = Ty::func(vec![Ty::Str; params.len()], Ty::Str);
        ir::Expr {
            kind: E::Fancy {
                parts: parts.to_vec(),
                params,
            },
            ty,
            span,
        }
    }

    // ---- names ----

    /// A name used as a value, in an expression, a pattern or a copy
    /// (`#copy_source`). One that names something with no value is reported
    /// here, not by name resolution.
    pub(super) fn name_expr(
        &mut self,
        name: &'a ast::Name,
        targs: &'a [ast::Type],
        span: Span,
    ) -> ir::Expr {
        let Some(nr) = self.res.name(name) else {
            return ir::Expr::error(span);
        };
        let rest = &name.parts[nr.parts..];
        let head_span = match &name.parts[nr.parts - 1] {
            NamePart::Ident(i) => name.span.to(i.span),
            NamePart::Index(_, s) => name.span.to(*s),
        };
        let what = {
            let mut n = name.clone();
            n.parts.truncate(nr.parts);
            name_text(&n)
        };
        let base = match nr.res {
            Res::Local(l) => {
                self.use_local(l);
                let Some(info) = self.locals.get(&l).cloned() else {
                    return ir::Expr::error(span);
                };
                let local = ir::Expr {
                    kind: E::Local(l),
                    ty: info.ty.clone(),
                    span: head_span,
                };
                // with a field after it, the error is that a fn has none
                if info.generic && !targs.is_empty() && rest.is_empty() {
                    let Ty::Fn(f) = &info.ty else { unreachable!() };
                    return self.instantiate(local, f, &what, targs, span);
                }
                local
            }
            Res::Item(id) => match self.res.item(id).kind {
                ItemKind::Define { is_fn } => {
                    let t = self.define_type(id, span);
                    if is_fn && rest.is_empty() {
                        let Ty::Fn(f) = &t else {
                            return ir::Expr::error(span);
                        };
                        let f = (**f).clone();
                        return self.func_value(FnMaker::Define(id), &f, &what, targs, head_span);
                    }
                    ir::Expr {
                        kind: E::Global(id),
                        ty: t,
                        span: head_span,
                    }
                }
                ItemKind::Struct => {
                    return self.adt_name(Adt::Item(id), None, &what, rest, targs, span);
                }
                ItemKind::Enum => {
                    return self.adt_name(Adt::Item(id), None, &what, rest, targs, span);
                }
                ItemKind::Method { .. } if !rest.is_empty() => {
                    return self.no_fields(&what, span);
                }
                ItemKind::Method { .. } => {
                    let Some((_, m)) = self.method_info(id) else {
                        return ir::Expr::error(span);
                    };
                    return self.func_value(FnMaker::Method(id), &m.ty, &what, targs, span);
                }
                ItemKind::Alias => {
                    // #alias_only_a_type
                    self.error(
                        category::TYPE,
                        span,
                        format!("{what} is a type alias, not a value; name the struct or enum it stands for"),
                    );
                    return ir::Expr::error(span);
                }
                ItemKind::Trait => {
                    self.error(
                        category::TYPE,
                        span,
                        format!("{what} is a trait, not a value"),
                    );
                    return ir::Expr::error(span);
                }
                ItemKind::Impl => return ir::Expr::error(span),
            },
            Res::Variant(id, v) => {
                return self.adt_name(Adt::Item(id), Some(v), &what, rest, targs, span);
            }
            Res::BuiltinVariant(b, v) => {
                let adt = builtin_adt(b.name());
                return self.adt_name(adt, Some(v), &what, rest, targs, span);
            }
            Res::Builtin(b) => match b.kind() {
                BuiltinKind::Function if !rest.is_empty() => {
                    return self.no_fields(&what, span);
                }
                BuiltinKind::Function if b.name() == "value_of" => {
                    return self.value_of(targs, span, false);
                }
                BuiltinKind::Function => {
                    let f = self
                        .sigs
                        .get(b)
                        .cloned()
                        .expect("a function has a signature");
                    return self.func_value(FnMaker::Builtin(b), &f, &what, targs, span);
                }
                BuiltinKind::Struct(_) => {
                    return self.adt_name(Adt::Pair, None, &what, rest, targs, span);
                }
                BuiltinKind::Enum(_) => {
                    self.error(
                        category::TYPE,
                        span,
                        format!("{what} is a type, not a value; build one of its variants"),
                    );
                    return ir::Expr::error(span);
                }
                BuiltinKind::Type => {
                    // #casts_are_methods. The [ ] are an error outside a call, and
                    // around a type that needs arguments of its own
                    let advice = match b.name() {
                        "List" | "Array" | "Map" | "Box" => String::new(),
                        _ => format!("; as a type argument, write [{what}]"),
                    };
                    self.error(
                        category::TYPE,
                        span,
                        format!("{what} is a type, not a value{advice}"),
                    );
                    return ir::Expr::error(span);
                }
                BuiltinKind::Bound => {
                    // #lt_le_built_in
                    self.error(
                        category::TYPE,
                        span,
                        format!("{what} is a built-in bound, not a value"),
                    );
                    return ir::Expr::error(span);
                }
                BuiltinKind::SpecialForm => {
                    // #builtin_special_forms
                    self.error(
                        category::NAME,
                        name.span,
                        format!("{what} is a special form; it can only be called, not passed"),
                    );
                    return ir::Expr::error(span);
                }
                BuiltinKind::Variadic => {
                    // #list_array_not_values
                    self.error(
                        category::NAME,
                        name.span,
                        format!("{what} cannot be passed as a value; wrap it in a fn"),
                    );
                    return ir::Expr::error(span);
                }
                BuiltinKind::Intrinsic => unreachable!("{what} is not a name in scope"),
            },
        };
        let v = self.with_fields(base, rest);
        if !targs.is_empty() && !v.ty.is_error() {
            let name = name_text(name);
            self.error(
                category::TYPE,
                span,
                format!("{name} takes no type arguments"),
            );
            return ir::Expr::error(span);
        }
        v
    }

    /// Reports a field after the name of a method or of a built-in function.
    pub(super) fn no_fields(&mut self, what: &str, span: Span) -> ir::Expr {
        self.error(
            category::TYPE,
            span,
            format!("{what} is a function, with no fields"),
        );
        ir::Expr::error(span)
    }

    /// Reads the fields and literal indices after a value
    /// (`#dot_field_read`, `#list_dot_index`, `#array_dot_index`).
    fn with_fields(&mut self, mut base: ir::Expr, rest: &[NamePart]) -> ir::Expr {
        for part in rest {
            if base.ty.is_error() {
                return base;
            }
            let span = match part {
                NamePart::Ident(i) => base.span.to(i.span),
                NamePart::Index(_, s) => base.span.to(*s),
            };
            let (access, ty) = match (part, &base.ty) {
                (NamePart::Ident(f), Ty::Adt(adt @ (Adt::Item(_) | Adt::Pair), args)) => {
                    let info = self.adt_of(*adt).clone();
                    let s: Subst = info
                        .params
                        .iter()
                        .copied()
                        .zip(args.iter().cloned())
                        .collect();
                    if !info.is_enum {
                        match info.variants[0]
                            .fields
                            .iter()
                            .position(|x| x.name == f.name)
                        {
                            Some(i) => {
                                let t = info.variants[0].fields[i].ty.subst(&s);
                                (Access::Field(i), self.flat(t, span))
                            }
                            None => {
                                self.error(
                                    category::TYPE,
                                    f.span,
                                    format!("{} has no field {}", info.name, f.name),
                                );
                                return ir::Expr::error(span);
                            }
                        }
                    } else {
                        match info.shared_field(&f.name, &self.traits) {
                            Some((t, idx)) => (Access::Shared(idx), self.flat(t.subst(&s), span)),
                            None => {
                                // #unshared_fields
                                let missing = info
                                    .variants
                                    .iter()
                                    .find(|v| !v.fields.iter().any(|x| x.name == f.name));
                                let message = match missing {
                                    Some(v) => format!(
                                        "{}.{} has no field {}, so match instead",
                                        info.name, v.name, f.name
                                    ),
                                    None => format!(
                                        "{} has different types in {}'s variants, so match instead",
                                        f.name, info.name
                                    ),
                                };
                                self.error(category::TYPE, f.span, message);
                                return ir::Expr::error(span);
                            }
                        }
                    }
                }
                (NamePart::Index(k, _), Ty::Adt(Adt::List, args)) => (
                    Access::ListIndex(*k),
                    args[0].as_ty().cloned().unwrap_or(Ty::Error),
                ),
                (NamePart::Index(k, s), Ty::Adt(Adt::Array, args)) => {
                    // #array_index_bound
                    let len = &args[1];
                    let goal = ty::Goal {
                        tr: ty::TraitRef::Lt,
                        args: vec![GArg::Val(Val::Nat(*k)), len.clone()],
                    };
                    if !self.holds(&goal) {
                        let shown = self.show_arg(len);
                        let message = match len {
                            GArg::Val(Val::Nat(n)) => {
                                format!("{k} is not less than {n}, the array's length")
                            }
                            _ => format!("[Lt {k} {shown}] is not proved"),
                        };
                        self.error(category::IMPL, *s, message);
                    }
                    (
                        Access::ArrayIndex(*k),
                        args[0].as_ty().cloned().unwrap_or(Ty::Error),
                    )
                }
                (NamePart::Ident(f), t) => {
                    let shown = self.show(t);
                    let message = match t {
                        Ty::Adt(Adt::List, _) => format!(
                            "{} is field access, and a list has no field {}",
                            self.src(span),
                            f.name
                        ),
                        _ => format!("{} has no field {}", a(&shown), f.name),
                    };
                    self.error(category::TYPE, f.span, message);
                    return ir::Expr::error(span);
                }
                (NamePart::Index(_, s), t) => {
                    let shown = self.show(t);
                    self.error(
                        category::TYPE,
                        *s,
                        format!("{} has no items to index", a(&shown)),
                    );
                    return ir::Expr::error(span);
                }
            };
            base = ir::Expr {
                kind: E::Field {
                    value: Box::new(base),
                    access,
                },
                ty,
                span,
            };
        }
        base
    }

    pub(super) fn adt_of(&mut self, adt: Adt) -> &super::AdtInfo {
        if let Adt::Item(id) = adt {
            self.adt_info(id);
        }
        &self.adts[&adt]
    }

    /// A struct's or variant's name as a value: its constructor
    /// (`#constructor_is_function`), or an accessor (`#accessor_functions`,
    /// `#shared_fields`).
    fn adt_name(
        &mut self,
        adt: Adt,
        variant: Option<usize>,
        what: &str,
        rest: &'a [NamePart],
        targs: &'a [ast::Type],
        span: Span,
    ) -> ir::Expr {
        let info = self.adt_of(adt).clone();
        if rest.is_empty() {
            if info.is_enum && variant.is_none() {
                self.error(
                    category::TYPE,
                    span,
                    format!("{what} is a type, not a value; build one of its variants"),
                );
                return ir::Expr::error(span);
            }
            let f = ctor_ty(&info, variant.unwrap_or(0));
            return self.func_value(FnMaker::Ctor(adt, variant), &f, what, targs, span);
        }
        if let Some(v) = variant {
            // #enum_access_like_struct
            self.error(
                category::TYPE,
                span,
                format!(
                    "{}.{} is a constructor, a function with no fields",
                    info.name, info.variants[v].name
                ),
            );
            return ir::Expr::error(span);
        }
        let NamePart::Ident(field) = &rest[0] else {
            self.error(category::TYPE, span, format!("{what} cannot be indexed"));
            return ir::Expr::error(span);
        };
        let (access, fty) = if info.is_enum {
            match info.shared_field(&field.name, &self.traits) {
                Some((t, idx)) => (Access::Shared(idx), t),
                None => {
                    self.error(
                        category::TYPE,
                        field.span,
                        format!("{} has no shared field {}", info.name, field.name),
                    );
                    return ir::Expr::error(span);
                }
            }
        } else {
            match info.variants[0]
                .fields
                .iter()
                .position(|x| x.name == field.name)
            {
                Some(i) => (Access::Field(i), info.variants[0].fields[i].ty.clone()),
                None => {
                    self.error(
                        category::TYPE,
                        field.span,
                        format!("{} has no field {}", info.name, field.name),
                    );
                    return ir::Expr::error(span);
                }
            }
        };
        if rest.len() > 1 {
            self.error(
                category::TYPE,
                span,
                "an accessor is a function, with no fields; call it first",
            );
            return ir::Expr::error(span);
        }
        let f = accessor_ty(&info, fty);
        let text = format!("{what}.{}", field.name);
        self.func_value(FnMaker::Accessor(adt, access), &f, &text, targs, span)
    }

    /// A function used as a value. Its type arguments fill its forall list
    /// from the left (`#type_argument_order`), and bounds settle what they
    /// can (`#unsettled_type_parameter`). What is left keeps the type
    /// generic, which is an error where the value is used.
    pub(super) fn func_value(
        &mut self,
        maker: FnMaker,
        f: &FnTy,
        what: &str,
        targs: &'a [ast::Type],
        span: Span,
    ) -> ir::Expr {
        let f = &self.apart(f.clone());
        let Some(given) = self.given_targs(&f.forall, targs, what, span) else {
            return ir::Expr::error(span);
        };
        let mut s: Subst = f.forall.iter().copied().zip(given).collect();
        let vars: Vec<_> = f
            .forall
            .iter()
            .copied()
            .filter(|p| !s.contains_key(p))
            .collect();
        let open = self.settle_by_bounds(&f.bounds, &mut s, &vars);
        let takes = TypeArgs::After(what);
        let proved = self.prove_at_use(takes, &f.forall, &f.bounds, &s, &open, span);
        if !open.is_empty() && proved == Proved::No {
            // reported, and no type argument makes it a value
            return ir::Expr::error(span);
        }
        let targs = ty::filled(&f.forall, &s);
        let ty = if open.missing.is_empty() {
            let ty = Ty::func(
                f.params.iter().map(|p| p.subst(&s)).collect(),
                f.output.subst(&s),
            );
            self.flat_at_use(ty, proved, span)
        } else {
            // the bounds in the type below are filled in, and no longer say which
            // of them settled what
            let message = self.unsettled_message(takes, &targs, &f.bounds, &open);
            self.unsettled.insert(span, (message, open.missing.clone()));
            // what fills in the rest may still flatten a nested value
            Ty::Fn(Box::new(FnTy {
                forall: open.missing,
                bounds: f.bounds.iter().map(|b| b.subst(&s)).collect(),
                params: f.params.iter().map(|p| p.subst(&s)).collect(),
                optional: f.optional,
                output: f.output.subst(&s),
            }))
        };
        let kind = match maker {
            FnMaker::Value(_) => unreachable!(),
            m => E::Func(m.make(targs)),
        };
        ir::Expr { kind, ty, span }
    }

    /// A generic fn whose copies are made where its literal is, used as a
    /// value: a let-bound one, a generic fn's own name, or the literal itself,
    /// made a [`generic_closure`]. Bounds settle what they can of the type
    /// parameters that `targs` does not give, as in [`Checker::func_value`],
    /// and what is left is an error here (`#unsettled_type_parameter`).
    fn instantiate(
        &mut self,
        generic: ir::Expr,
        f: &FnTy,
        what: &str,
        targs: &'a [ast::Type],
        span: Span,
    ) -> ir::Expr {
        let f = &self.apart(f.clone());
        let Some(given) = self.given_targs(&f.forall, targs, what, span) else {
            return ir::Expr::error(span);
        };
        let vars = &f.forall[given.len()..];
        let mut s: Subst = f.forall.iter().copied().zip(given).collect();
        let open = self.settle_by_bounds(&f.bounds, &mut s, vars);
        let takes = TypeArgs::of(what);
        let proved = self.prove_at_use(takes, &f.forall, &f.bounds, &s, &open, span);
        if !open.is_empty() {
            // a bound that fails is reported
            if proved != Proved::No {
                let message =
                    self.unsettled_message(takes, &ty::filled(&f.forall, &s), &f.bounds, &open);
                self.error(category::TYPE, span, message);
            }
            return ir::Expr::error(span);
        }
        let ty = Ty::func(
            f.params.iter().map(|p| p.subst(&s)).collect(),
            f.output.subst(&s),
        );
        let ty = self.flat_at_use(ty, proved, span);
        ir::Expr {
            kind: E::Instantiate {
                value: Box::new(generic),
                targs: f.forall.iter().map(|p| s[p].clone()).collect(),
                index: 0,
            },
            ty,
            span,
        }
    }

    /// `value_of [N]` (`#value_of`): called, or given and used as a
    /// function.
    pub(super) fn value_of(
        &mut self,
        targs: &'a [ast::Type],
        span: Span,
        called: bool,
    ) -> ir::Expr {
        if targs.len() != 1 {
            self.error(
                category::TYPE,
                span,
                "value_of takes one value argument, as in (value_of [N])",
            );
            return ir::Expr::error(span);
        }
        let a0 = &targs[0];
        if self.is_unresolved(a0) || self.applied_value(a0) {
            return ir::Expr::error(span);
        }
        let Some(kind) = self.value_kind(a0) else {
            let found = match &a0.kind {
                ast::TypeKind::Name(n) => name_text(n),
                _ => in_brackets(&one_line(&self.src(a0.span))),
            };
            let noun = self.noun(a0);
            self.error(
                category::TYPE,
                a0.span,
                format!("{found} is a {noun}, not a value argument"),
            );
            return ir::Expr::error(span);
        };
        let Some(v) = self.lower_val(a0, kind, "value_of") else {
            return ir::Expr::error(span);
        };
        let out = if kind == Kind::Bool {
            Ty::Bool
        } else {
            Ty::Num(NumType::Usize)
        };
        if called {
            ir::Expr {
                kind: E::ValueOf(v),
                ty: out,
                span,
            }
        } else {
            ir::Expr {
                kind: E::Func(FnRef::ValueOf(v)),
                ty: Ty::func(vec![], out),
                span,
            }
        }
    }

    /// The kind of a written value argument, or None for a type.
    fn value_kind(&self, a: &ast::Type) -> Option<Kind> {
        match &a.kind {
            ast::TypeKind::Literal(ast::Literal::Bool(_)) => Some(Kind::Bool),
            ast::TypeKind::Literal(_) => Some(Kind::Usize),
            // one that is no operator is reported with its operands
            ast::TypeKind::Op { op, .. } => {
                Some(ty::ValOp::from_name(&op.name).map_or(Kind::Usize, |o| o.kind()))
            }
            ast::TypeKind::Name(n) => match self.res.name(n)?.res {
                Res::Local(l) => {
                    let p = self.local_params.get(&l)?;
                    match p.kind {
                        Kind::Type => None,
                        k => Some(k),
                    }
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// Reports a generic function used as a value with a type parameter
    /// left unsettled (`#unsettled_type_parameter`), and a variant with no
    /// fields used bare where its type is not known yet. A fn literal, a
    /// let-bound generic fn and a generic fn's own name have not been settled by
    /// their bounds yet, so that is done here. `v` is what `e` was checked to.
    fn settled(&mut self, e: &ast::Expr, v: ir::Expr) -> ir::Expr {
        let Ty::Fn(f) = &v.ty else {
            return v;
        };
        if f.forall.is_empty() {
            return v;
        }
        if let AstExpr::Fn(_) = &e.kind {
            let (f, span) = (f.clone(), v.span);
            return self.instantiate(generic_closure(v), &f, UNNAMED, &[], span);
        }
        // not a parameter with a generic type, which has no copies
        if let E::Local(l) = &v.kind
            && self.locals.get(l).is_some_and(|info| info.generic)
        {
            let (f, what, span) = (f.clone(), self.src(v.span), v.span);
            return self.instantiate(v, &f, &what, &[], span);
        }
        let open = self.settle_by_bounds(&f.bounds, &mut Subst::new(), &f.forall);
        // A bound with an error has its report, and what it may have been meant
        // to settle needs none, as for a define's fn
        if f.bounds.iter().any(|b| b.has_error()) && !open.failed.is_empty() {
            return ir::Expr { ty: Ty::Error, ..v };
        }
        let message = match (&e.kind, &v.kind) {
            // its bounds have settled what they can
            (AstExpr::Name { .. }, E::Func(_)) => {
                if self.bare_variant(&v).is_some() {
                    let report = self.diags.len();
                    let open = OpenCall {
                        report,
                        wanted: None,
                        beside: None,
                    };
                    self.open_calls.insert(v.span, open);
                }
                self.unsettled[&v.span].0.clone()
            }
            // A parameter, a field or a define with a generic type, or what a
            // call, a loop or a recur gives. It is no value, also where its
            // bounds settle all of it (#open_generic_function_values)
            _ => {
                let before = f.forall.iter().copied().collect();
                let named = self.fewest(&f.bounds, &before, &open.missing, |_| true);
                let settles = match self.or_names(&named) {
                    names if names.is_empty() => String::new(),
                    names => format!("nothing settles {names}; "),
                };
                match &e.kind {
                    AstExpr::Name { name, .. } => {
                        let name = name_text(name);
                        format!("{settles}{name} takes no type arguments, so it can only be called")
                    }
                    // binding it is no help, since that uses it as a value too
                    _ => format!("{settles}give type arguments where the function is named"),
                }
            }
        };
        self.error(category::TYPE, v.span, message);
        ir::Expr { ty: Ty::Error, ..v }
    }

    // ---- do and let (#do, #let) ----

    fn do_expr(&mut self, items: &'a [ast::Expr], want: Option<&Ty>, span: Span) -> ir::Expr {
        let mut out = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let last = i + 1 == items.len();
            out.push(self.expr(item, if last { want } else { None }));
        }
        let ty = out.last().map(|e| e.ty.clone()).unwrap_or(Ty::Unit);
        ir::Expr {
            kind: E::Do(out),
            ty,
            span,
        }
    }

    fn let_expr(
        &mut self,
        binder: &'a Binder,
        ann: Option<&'a ast::Type>,
        value: &'a ast::Expr,
        span: Span,
    ) -> ir::Expr {
        let want = ann.map(|t| self.lower_ty(t));
        let generic_literal = matches!(&value.kind, AstExpr::Fn(f) if f.forall.is_some());
        let v = if generic_literal {
            self.open_expr(value, want.as_ref())
        } else {
            self.expr(value, want.as_ref())
        };
        if let Some(w) = &want {
            self.coerce(&v, w, "the let's annotation");
        }
        // A generic fn keeps the type its literal gives it. The annotation's
        // may name the type parameters otherwise, and the fn's text has the
        // names its author gave them (#generic_fn_text)
        let ty = match want {
            Some(w) if !generic_literal => w,
            _ => v.ty.clone(),
        };
        let mut local = None;
        if let Binder::Name(id) = binder
            && let Some(&l) = self.res.binders.get(&id.span)
        {
            local = Some(l);
            // #names_known_at_call: a let bound directly to a fn literal
            let names = match &value.kind {
                AstExpr::Fn(_) => self
                    .fn_sigs
                    .get(&value.span)
                    .map(|s| Rc::new(s.params.clone())),
                _ => None,
            };
            let bare = self.bare_variant(&v).filter(|_| v.ty.is_fn());
            let uncalled = bare.map(|bare| {
                let value = one_line(&self.src(v.span));
                let variant = bare.bound.map(|(_, bound)| bound.variant);
                Bound {
                    variant: variant.unwrap_or_else(|| value.as_str().into()),
                    value,
                    may_call: ann.is_none(),
                }
            });
            self.bind_local(
                l,
                LocalTy {
                    ty,
                    names,
                    generic: generic_literal,
                    uncalled,
                },
            );
        }
        let value = if generic_literal {
            generic_closure(v)
        } else {
            v
        };
        ir::Expr {
            kind: E::Let {
                local,
                value: Box::new(value),
            },
            ty: Ty::Unit,
            span,
        }
    }

    // ---- fn (#fn) ----

    /// Checks a fn literal. `top`: it is a define's value or a method's
    /// entry, and takes the path already pushed (`#define_fn_path`).
    pub(super) fn fn_literal(
        &mut self,
        f: &'a ast::FnExpr,
        e: &'a ast::Expr,
        top: bool,
    ) -> ir::FnDef {
        let span = e.span;
        if e.bracket == Some(ast::Bracket::Paren) {
            // #fn_in_braces
            self.error(
                category::BRACKET,
                span,
                "fn makes a function; write {fn ...}",
            );
        }
        let sig = self.fn_sig(f, span);
        if !top {
            let seg = self
                .cx
                .segments
                .last()
                .and_then(|m| m.get(&span).cloned())
                .unwrap_or_else(|| "fn".into());
            self.cx.path.push(seg);
        }
        let path = join_path(&self.cx.path);
        // the generics around this fn; its own forall list is filled in for
        // each instance by monomorphization
        let type_args = self.cx.generics.clone();
        if !sig.forall.is_empty() {
            let own = ty::param_args(&sig.forall);
            self.cx.generics.push(own);
        }
        let names_mark = self.cx.param_names.len();
        let bounds_mark = self.cx.bounds.len();
        for p in &sig.forall {
            let n = self.params.name(*p).to_string();
            self.cx.param_names.push(n);
        }
        for b in sig.bounds.clone() {
            self.push_listed(&sig.forall, b);
        }
        self.cx.fn_scopes.push(FnScope::default());
        let recur = self.new_recur();
        // #fn_name_binding
        let self_local = f.name.as_ref().and_then(|n| {
            let l = *self.res.binders.get(&n.span)?;
            // #fn_name_not_parameter
            if f.sig
                .params
                .iter()
                .any(|p| matches!(&p.name, Binder::Name(id) if id.name == n.name))
            {
                self.error(
                    category::ARITY,
                    n.span,
                    format!("the fn's name {} is also a parameter", n.name),
                );
            }
            self.bind_local(
                l,
                LocalTy {
                    ty: Ty::Fn(Box::new(sig.ty.clone())),
                    names: Some(Rc::new(sig.params.clone())),
                    generic: !sig.forall.is_empty(),
                    uncalled: None,
                },
            );
            Some(l)
        });
        self.cx.recur.push(RecurFrame {
            id: recur,
            params: sig.params.clone(),
            output: sig.output.clone(),
        });
        let params = self.bind_params(&f.sig, &sig.params);
        self.cx
            .segments
            .push(fn_segments(std::slice::from_ref(&f.body)));
        let body = self.expr(&f.body, Some(&sig.output));
        self.cx.segments.pop();
        self.coerce(&body, &sig.output, "the fn's output");
        let mut body = body;
        mark_tail(&mut body, recur);
        self.cx.recur.pop();
        let scope = self.cx.fn_scopes.pop().unwrap_or_default();
        // what this fn captures, the fns around it capture too
        for &l in &scope.captures {
            self.use_local(l);
        }
        let mut captures: Vec<ir::Capture> = scope
            .captures
            .iter()
            .filter_map(|&l| {
                let info = self.locals.get(&l)?;
                Some(ir::Capture {
                    local: l,
                    name: self.res.local(l).name.clone(),
                    ty: info.ty.clone(),
                })
            })
            .collect();
        captures.sort_by(|x, y| x.name.cmp(&y.name));
        self.cx.param_names.truncate(names_mark);
        self.cx.bounds.truncate(bounds_mark);
        if !sig.forall.is_empty() {
            self.cx.generics.pop();
        }
        if !top {
            self.cx.path.pop();
        }
        ir::FnDef {
            path,
            self_local,
            params,
            output: sig.output.clone(),
            body,
            captures,
            forall: sig.forall.clone(),
            type_args,
            recur,
            span,
        }
    }

    /// Binds a signature's parameters in order, checking each default
    /// against its parameter's type, seeing the ones before it
    /// (`#defaults_see_earlier_parameters`).
    fn bind_params(&mut self, list: &'a ast::BarList, sig: &[SigParam]) -> Vec<ir::Param> {
        let mut out = Vec::new();
        for (p, s) in list.params.iter().zip(sig) {
            let default = p.default.as_ref().map(|d| {
                // #default_fn_path
                let seg = format!("{}::=", s.name.clone().unwrap_or_else(|| "_".into()));
                self.cx.path.push(seg);
                self.cx.segments.push(fn_segments(std::slice::from_ref(d)));
                let ir = self.expr(d, Some(&s.ty));
                self.cx.segments.pop();
                self.cx.path.pop();
                self.coerce(&ir, &s.ty, "the default");
                ir
            });
            let local = match &p.name {
                Binder::Name(id) => self.res.binders.get(&id.span).copied(),
                Binder::Wildcard(_) => None,
            };
            if let Some(l) = local {
                self.bind_plain(l, s.ty.clone());
            }
            out.push(ir::Param {
                local,
                name: s.name.clone(),
                ty: s.ty.clone(),
                default,
            });
        }
        out
    }

    // ---- loop, recur and for (#loop, #recur, #for) ----

    fn loop_expr(
        &mut self,
        sig: &'a ast::BarList,
        body: &'a ast::Expr,
        output: Option<Ty>,
        span: Span,
    ) -> ir::Expr {
        let ps = self.sig_params(sig, true);
        for (p, s) in sig.params.iter().zip(&ps) {
            if p.default.is_none() {
                // #loop_defaults
                let n = s.name.clone().unwrap_or_else(|| "_".into());
                self.error(
                    category::ARITY,
                    p.span,
                    format!("{n} has no starting value; give it a default"),
                );
            }
        }
        let output = output.unwrap_or_else(|| match &sig.output {
            Some(o) => self.lower_ty(o),
            None => Ty::Error,
        });
        let params = self.bind_params(sig, &ps);
        let recur = self.new_recur();
        self.cx.recur.push(RecurFrame {
            id: recur,
            params: ps,
            output: output.clone(),
        });
        let mut b = self.expr(body, Some(&output));
        self.coerce(&b, &output, "the loop's output");
        mark_tail(&mut b, recur);
        self.cx.recur.pop();
        ir::Expr {
            kind: E::Loop(Box::new(ir::Loop {
                recur,
                params,
                body: b,
            })),
            ty: output,
            span,
        }
    }

    fn recur(&mut self, args: &'a [ast::Arg], span: Span) -> ir::Expr {
        let Some(frame) = self.cx.recur.last().cloned() else {
            // #recur_target
            self.error(category::ARITY, span, "no loop or fn contains this recur");
            return ir::Expr::error(span);
        };
        let bound = self.bind_args(&frame.params, args, true, "recur", span, false);
        let mut out = Vec::new();
        for (pi, arg) in bound.args {
            let want = frame.params[pi].ty.clone();
            let v = self.expr(arg, Some(&want));
            self.coerce(&v, &want, "the parameter");
            out.push((pi, v));
        }
        ir::Expr {
            kind: E::Recur {
                target: frame.id,
                args: out,
                tail: false,
            },
            ty: frame.output,
            span,
        }
    }

    /// `for` is a loop that returns Unit (`#for_expansion`).
    fn for_expr(
        &mut self,
        params: &'a ast::BarList,
        cond: &'a ast::Expr,
        step: &'a [ast::Arg],
        step_span: Span,
        body: &'a ast::Expr,
        span: Span,
    ) -> ir::Expr {
        // the parser reports an output type (#for_is_loop)
        let ps = self.sig_params(params, true);
        for (p, s) in params.params.iter().zip(&ps) {
            if p.default.is_none() {
                let n = s.name.clone().unwrap_or_else(|| "_".into());
                self.error(
                    category::ARITY,
                    p.span,
                    format!("{n} has no starting value; give it a default"),
                );
            }
        }
        let iparams = self.bind_params(params, &ps);
        let recur = self.new_recur();
        self.cx.recur.push(RecurFrame {
            id: recur,
            params: ps,
            output: Ty::Unit,
        });
        let c = self.condition(cond);
        let b = self.expr(body, Some(&Ty::Unit));
        self.coerce(&b, &Ty::Unit, "the for's body");
        let r = self.recur(step, step_span);
        self.cx.recur.pop();
        let unit = ir::Expr {
            kind: E::Lit(ir::Lit::Unit),
            ty: Ty::Unit,
            span,
        };
        let mut lbody = ir::Expr {
            kind: E::If {
                cond: Box::new(c),
                then: Box::new(ir::Expr {
                    kind: E::Do(vec![b, r]),
                    ty: Ty::Unit,
                    span,
                }),
                els: Box::new(unit),
            },
            ty: Ty::Unit,
            span,
        };
        mark_tail(&mut lbody, recur);
        ir::Expr {
            kind: E::Loop(Box::new(ir::Loop {
                recur,
                params: iparams,
                body: lbody,
            })),
            ty: Ty::Unit,
            span,
        }
    }

    // ---- match (#match) ----

    fn match_expr(
        &mut self,
        subject: &'a ast::Expr,
        arms: &'a [ast::Arm],
        want: Option<&Ty>,
        span: Span,
    ) -> ir::Expr {
        let s = self.expr(subject, None);
        let sty = s.ty.clone();
        let mut out: Vec<ir::Arm> = Vec::new();
        let mut binds: Vec<HashMap<String, (LocalId, Ty)>> = Vec::new();
        let mut bad_pattern = false;
        for arm in arms {
            let mut b = HashMap::new();
            let before = self.diags.len();
            let pat = self.pattern(&arm.pattern, &sty, &mut b);
            bad_pattern |= self.diags.len() > before;
            let guard = arm.guard.as_ref().map(|g| self.condition(g));
            let body = match &arm.body {
                ArmBody::Value(v) => ir::ArmBody::Value(self.expr(v, want)),
                ArmBody::Ditto(_) => ir::ArmBody::Ditto(usize::MAX),
            };
            binds.push(b);
            out.push(ir::Arm { pat, guard, body });
        }
        let ty = self.arms_type(&out, want);
        // #ditto_shares_value, #ditto_same_bindings, #ditto_not_last
        let n = out.len();
        for i in 0..n {
            if !matches!(out[i].body, ir::ArmBody::Ditto(_)) {
                continue;
            }
            let Some(target) = (i + 1..n).find(|&j| matches!(out[j].body, ir::ArmBody::Value(_)))
            else {
                self.error(
                    category::MATCH,
                    arms[i].span,
                    "the last arm cannot be ditto",
                );
                continue;
            };
            out[i].body = ir::ArmBody::Ditto(target);
            let (mine, theirs) = (&binds[i], &binds[target]);
            // an error is reported where it is
            let agree =
                |t: &Ty, u: &Ty| t.has_error() || u.has_error() || ty::same(t, u, &self.traits);
            let same = mine.len() == theirs.len()
                && mine
                    .iter()
                    .all(|(k, (_, t))| theirs.get(k).is_some_and(|(_, u)| agree(t, u)));
            if !same {
                let names = |m: &HashMap<String, (LocalId, Ty)>| {
                    let mut v: Vec<&String> = m.keys().collect();
                    v.sort();
                    if v.is_empty() {
                        "nothing".to_string()
                    } else {
                        v.into_iter().cloned().collect::<Vec<_>>().join(", ")
                    }
                };
                self.error(
                    category::MATCH,
                    arms[i].span,
                    format!(
                        "this arm binds {}, and the arm it shares with binds {}",
                        names(mine),
                        names(theirs)
                    ),
                );
                continue;
            }
            // the shared value reads the target arm's locals
            let map: HashMap<LocalId, LocalId> =
                mine.iter().map(|(k, (l, _))| (*l, theirs[k].0)).collect();
            rebind(&mut out[i].pat, &map);
            // and so does its guard, which reads what the pattern binds
            if let Some(g) = &mut out[i].guard {
                rename_locals(g, &map);
            }
        }
        // a pattern with an error says nothing about what it covers
        if !bad_pattern {
            self.check_exhaustive(&out, &sty, span);
        }
        ir::Expr {
            kind: E::Match {
                subject: Box::new(s),
                arms: out,
            },
            ty,
            span,
        }
    }
}

/// How a function used as a value is named in the IR.
#[derive(Clone)]
pub(crate) enum FnMaker {
    Define(crate::resolve::ItemId),
    Method(crate::resolve::ItemId),
    Builtin(crate::builtins::BuiltinId),
    Ctor(Adt, Option<usize>),
    Accessor(Adt, Access),
    #[allow(dead_code)]
    Value(()),
}

impl FnMaker {
    pub(crate) fn make(self, targs: Vec<GArg>) -> FnRef {
        match self {
            FnMaker::Define(item) => FnRef::Define { item, targs },
            FnMaker::Method(method) => FnRef::Method { method, targs },
            FnMaker::Builtin(id) => FnRef::Builtin { id, targs, own: 0 },
            FnMaker::Ctor(adt, variant) => FnRef::Ctor {
                adt,
                variant,
                targs,
            },
            FnMaker::Accessor(adt, access) => FnRef::Accessor { adt, access, targs },
            FnMaker::Value(()) => unreachable!(),
        }
    }
}

/// A generic fn literal, so that monomorphization can make its copies. Every
/// use of it is known: it is a let's value, or it is called or used as a value
/// where it is written.
pub(super) fn generic_closure(v: ir::Expr) -> ir::Expr {
    let E::Closure(def) = v.kind else {
        unreachable!()
    };
    ir::Expr {
        kind: E::GenericClosure {
            template: def,
            instances: Vec::new(),
        },
        ..v
    }
}

pub(crate) fn builtin_adt(name: &str) -> Adt {
    match name {
        "Option" => Adt::Option,
        "Result" => Adt::Result,
        "ParseError" => Adt::ParseError,
        "Pair" => Adt::Pair,
        _ => unreachable!("{name} is not a built-in enum"),
    }
}

/// A constructor's type: the fields in declaration order, whatever `@`
/// says (`#constructor_is_function`).
/// A constructor's function type: its fields to its type, with the type's
/// own parameters, value parameters as values (`#value_parameters`).
pub(crate) fn ctor_ty(info: &super::AdtInfo, variant: usize) -> FnTy {
    FnTy {
        forall: info.params.clone(),
        bounds: vec![],
        params: info.variants[variant]
            .fields
            .iter()
            .map(|f| f.ty.clone())
            .collect(),
        optional: 0,
        output: whole_ty(info),
    }
}

/// A field accessor's function type (`#accessor_functions`,
/// `#shared_fields`): the struct or enum to the field's type, `field`, with
/// the type's own parameters.
pub(crate) fn accessor_ty(info: &super::AdtInfo, field: Ty) -> FnTy {
    FnTy {
        forall: info.params.clone(),
        bounds: vec![],
        params: vec![whole_ty(info)],
        optional: 0,
        output: field,
    }
}

/// A struct or enum at its own parameters.
fn whole_ty(info: &super::AdtInfo) -> Ty {
    Ty::Adt(info.adt, ty::param_args(&info.params))
}

/// Marks the recurs in tail position that start `id` again
/// (`#tail_position`).
fn mark_tail(e: &mut ir::Expr, id: ir::RecurId) {
    match &mut e.kind {
        E::Recur { target, tail, .. } if *target == id => *tail = true,
        E::Do(items) => {
            if let Some(last) = items.last_mut() {
                mark_tail(last, id);
            }
        }
        E::If { then, els, .. } => {
            mark_tail(then, id);
            mark_tail(els, id);
        }
        E::Match { arms, .. } => {
            for arm in arms {
                if let ir::ArmBody::Value(v) = &mut arm.body {
                    mark_tail(v, id);
                }
            }
        }
        _ => {}
    }
}

/// Renames the locals a pattern binds.
fn rebind(p: &mut ir::Pat, map: &HashMap<LocalId, LocalId>) {
    use ir::PatKind as P;
    match &mut p.kind {
        P::Bind(l) => {
            if let Some(&m) = map.get(l) {
                *l = m;
            }
        }
        P::At(l, inner) => {
            if let Some(&m) = map.get(l) {
                *l = m;
            }
            rebind(inner, map);
        }
        P::Ctor { fields, .. } => {
            for (_, f) in fields {
                rebind(f, map);
            }
        }
        P::List(items) | P::Array(items) => {
            for i in items {
                if let ir::ListPat::Pat(q) = i {
                    rebind(q, map);
                }
            }
        }
        P::Box(inner) => rebind(inner, map),
        P::Wild | P::Lit(_) | P::Eq { .. } => {}
    }
}

/// Renames the locals an expression reads, in fns and patterns inside it
/// too.
fn rename_locals(e: &mut ir::Expr, map: &HashMap<LocalId, LocalId>) {
    let rename = |l: &mut LocalId| {
        if let Some(&m) = map.get(l) {
            *l = m;
        }
    };
    match &mut e.kind {
        E::Local(l) => rename(l),
        E::Closure(d) => {
            for c in &mut Rc::make_mut(d).captures {
                rename(&mut c.local);
            }
        }
        E::GenericClosure { template, .. } => {
            let d = Rc::make_mut(template);
            for c in &mut d.captures {
                rename(&mut c.local);
            }
            // walk_mut does not go into the template
            for p in &mut d.params {
                if let Some(x) = &mut p.default {
                    rename_locals(x, map);
                }
            }
            rename_locals(&mut d.body, map);
        }
        E::Match { arms, .. } => {
            for a in arms {
                rename_pat_values(&mut a.pat, map);
            }
        }
        _ => {}
    }
    ir::walk_mut(e, &mut |x| rename_locals(x, map));
}

/// Renames the locals that a pattern's pins read.
fn rename_pat_values(p: &mut ir::Pat, map: &HashMap<LocalId, LocalId>) {
    use ir::PatKind as P;
    match &mut p.kind {
        P::Eq { value, .. } => rename_locals(value, map),
        P::At(_, inner) | P::Box(inner) => rename_pat_values(inner, map),
        P::Ctor { fields, .. } => {
            for (_, f) in fields {
                rename_pat_values(f, map);
            }
        }
        P::List(items) | P::Array(items) => {
            for i in items {
                if let ir::ListPat::Pat(q) = i {
                    rename_pat_values(q, map);
                }
            }
        }
        P::Wild | P::Bind(_) | P::Lit(_) => {}
    }
}

/// Whether a number with no suffix can have a type that is written where it
/// stands. As in [`Checker::number`], an integer takes no float type
/// (`#open_float_from_integer`), nor a float an integer type
/// (`#float_literals_stay_float`).
pub(super) fn number_can_be(n: &NumberLit, t: NumType) -> bool {
    match &n.value {
        NumberValue::Int(v) => !t.is_float() && int_fits(v, n.negative, t),
        NumberValue::Float(text) => t.is_float() && float_fits(text, t),
    }
}

/// Whether an integer fits a numerical type (`#literal_fits_type`). A
/// size type is checked at 32 bits (`#size_types_checked_at_32`).
fn int_fits(v: &syntax::token::BigUint, negative: bool, t: NumType) -> bool {
    if t.is_float() {
        return true;
    }
    if v.is_zero() {
        return true;
    }
    let signed = num::is_signed(t);
    if negative && !signed {
        return false;
    }
    let Some(w) = num::checked_width(t) else {
        return true; // a big type
    };
    let bits = v.bits();
    if !signed {
        return bits <= w;
    }
    if negative {
        bits < w || (bits == w && v.is_power_of_two())
    } else {
        bits < w
    }
}

/// Whether a float literal is inside its type's range, once rounded.
fn float_fits(text: &str, t: NumType) -> bool {
    match t {
        NumType::F32 => text
            .parse::<f64>()
            .map(|v| (v as f32).is_finite())
            .unwrap_or(false),
        NumType::F64 => text.parse::<f64>().map(f64::is_finite).unwrap_or(false),
        // f128 and f256 reach far past f64: their largest exponents are
        // about 4932 and 78913 in decimal
        NumType::F128 => decimal_exponent(text) <= 4931,
        NumType::F256 => decimal_exponent(text) <= 78912,
        _ => true,
    }
}

/// The decimal exponent of a float literal's leading digit.
fn decimal_exponent(text: &str) -> i64 {
    let (mantissa, exp) = match text.find(['e', 'E']) {
        Some(i) => (&text[..i], text[i + 1..].parse::<i64>().unwrap_or(0)),
        None => (text, 0),
    };
    let int_part = mantissa.split('.').next().unwrap_or("");
    let digits = int_part.trim_start_matches('0').len() as i64;
    exp + digits - 1
}
