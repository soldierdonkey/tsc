//! Patterns (`#patterns`), checked against the type of the value they
//! match, which they take no type arguments from
//! (`#no_pattern_type_arguments`), and the exhaustiveness of a match
//! (`#exhaustive_match`, `#guards_not_exhaustive`).

use std::collections::{HashMap, HashSet, VecDeque};

use syntax::Span;
use syntax::ast::{self, ListItem, PatArg, PatternKind};
use syntax::diag::category;

use super::expr::{a, builtin_adt};
use super::{Checker, LocalTy, name_text};
use crate::ir::{self, ExprKind as E, FnRef, ListPat, PatKind as P};
use crate::resolve::{ItemKind, LocalId, Res};
use crate::ty::{self, Adt, GArg, Goal, Subst, TraitRef, Ty, Val};

impl<'a> Checker<'a> {
    /// Checks a pattern against `ty`, binding its names. `binds` collects
    /// the names it binds, for ditto (`#ditto_same_bindings`).
    pub(super) fn pattern(
        &mut self,
        p: &'a ast::Pattern,
        ty: &Ty,
        binds: &mut HashMap<String, (LocalId, Ty)>,
    ) -> ir::Pat {
        let span = p.span;
        let kind = match &p.kind {
            PatternKind::Wildcard => P::Wild,
            PatternKind::Name(name) => {
                if let Some(id) = name.as_ident()
                    && let Some(&l) = self.res.binders.get(&id.span)
                {
                    // #identifier_binds
                    self.bind_pat(l, &id.name, ty, binds);
                    P::Bind(l)
                } else {
                    // #unpinned_name: compares by ==
                    self.compare_pat(name, ty, span)
                }
            }
            PatternKind::Pin(name) => self.compare_pat(name, ty, span),
            PatternKind::Literal(l) => {
                let v = self.literal(l, Some(ty), span);
                if !ty::fits(&v.ty, ty, &self.traits) {
                    let (x, y) = (self.show(&v.ty), self.show(ty));
                    self.error(
                        category::TYPE_MISMATCH,
                        span,
                        format!("the pattern is {}, and the value {}", a(&x), a(&y)),
                    );
                }
                match v.kind {
                    E::Lit(lit) => P::Lit(lit),
                    _ => P::Wild,
                }
            }
            PatternKind::Ctor { name, args } => self.ctor_pat(name, args, ty, span, binds),
            PatternKind::List(items) => match ty {
                Ty::Adt(Adt::List, targs) => {
                    let item = targs[0].as_ty().cloned().unwrap_or(Ty::Error);
                    P::List(self.items_pat(items, &item, binds))
                }
                Ty::Error => P::Wild,
                _ => self.wrong_pat("a list pattern", ty, span),
            },
            PatternKind::Array(items) => match ty {
                Ty::Adt(Adt::Array, targs) => {
                    let item = targs[0].as_ty().cloned().unwrap_or(Ty::Error);
                    let pats = self.items_pat(items, &item, binds);
                    // #array_pattern_fit
                    let k = pats.iter().filter(|x| matches!(x, ListPat::Pat(_))).count() as u64;
                    let rest = pats.len() as u64 != k;
                    let len = &targs[1];
                    let items = GArg::Val(Val::Nat(k));
                    let fits = if rest {
                        self.holds(&Goal {
                            tr: TraitRef::Le,
                            args: vec![items, len.clone()],
                        })
                    } else {
                        ty::fits_arg(len, &items, &self.traits)
                    };
                    if !fits {
                        let shown = self.show_arg(len);
                        let message = match (rest, len) {
                            (false, GArg::Val(Val::Nat(n))) => {
                                format!("{k} items, and the array has {n}")
                            }
                            (false, _) => format!("{k} items, and the array has {shown}"),
                            (true, GArg::Val(Val::Nat(n))) => {
                                format!("{k} items, and the array has only {n}")
                            }
                            (true, _) => format!("[Le {k} {shown}] is not proved"),
                        };
                        self.error(category::TYPE_MISMATCH, span, message);
                    }
                    P::Array(pats)
                }
                Ty::Error => P::Wild,
                _ => self.wrong_pat("an array pattern", ty, span),
            },
            PatternKind::Box(inner) => match ty {
                Ty::Adt(Adt::Box, targs) => {
                    let item = targs[0].as_ty().cloned().unwrap_or(Ty::Error);
                    P::Box(Box::new(self.pattern(inner, &item, binds)))
                }
                Ty::Error => P::Wild,
                _ => self.wrong_pat("a box pattern", ty, span),
            },
            PatternKind::At { name, pattern } => {
                let inner = self.pattern(pattern, ty, binds);
                match self.res.binders.get(&name.span) {
                    Some(&l) => {
                        self.bind_pat(l, &name.name, ty, binds);
                        P::At(l, Box::new(inner))
                    }
                    None => inner.kind,
                }
            }
        };
        ir::Pat {
            kind,
            ty: ty.clone(),
            span,
        }
    }

    fn bind_pat(
        &mut self,
        l: LocalId,
        name: &str,
        ty: &Ty,
        binds: &mut HashMap<String, (LocalId, Ty)>,
    ) {
        self.bind_local(
            l,
            LocalTy {
                ty: ty.clone(),
                names: None,
                generic: false,
                uncalled: None,
            },
        );
        binds.insert(name.to_string(), (l, ty.clone()));
    }

    fn wrong_pat(&mut self, what: &str, ty: &Ty, span: Span) -> P {
        let shown = self.show(ty);
        let message = match ty {
            // #only_box_sees_through
            Ty::Adt(Adt::Box, _) => {
                format!("the value is {}; match it with a box pattern", a(&shown))
            }
            _ => format!("{what} cannot match {}", a(&shown)),
        };
        self.error(category::TYPE_MISMATCH, span, message);
        P::Wild
    }

    /// A pin or an unpinned top-level name: a comparison by ==
    /// (`#pin_compares`, `#unpinned_name`).
    fn compare_pat(&mut self, name: &'a ast::Name, ty: &Ty, span: Span) -> P {
        let v = self.name_expr(name, &[], span);
        self.note_error(&v.ty, span);
        if v.ty.is_error() || ty.is_error() {
            return P::Wild;
        }
        // #fieldless_variant_pattern: only the variant is checked, so the type
        // arguments make no difference, and a pattern takes none
        if let Some(bare) = self.bare_variant(&v)
            && let (Ty::Adt(adt, _), Ty::Adt(of, _)) = (&bare.ty, ty)
            && adt == of
        {
            let text = name_text(name);
            let message = match &bare.bound {
                None => format!("{text} is a constructor; write ({text})"),
                Some((_, bound)) => {
                    let write = match self.variant_path(*adt, &bound.variant) {
                        Some(path) => format!("({path})"),
                        None => "the call of that variant".to_string(),
                    };
                    format!(
                        "{text} is {}, bound without a call; write {write}",
                        bound.variant
                    )
                }
            };
            self.error(category::UNCALLED_VARIANT, span, message);
            // the pattern may keep the name of a value that == compares
            let equal = self.res.prelude_item("PartialEq").is_some_and(|t| {
                let tr = TraitRef::Item(t);
                let args = vec![GArg::Ty(ty.clone())];
                self.holds(&Goal { tr, args })
            });
            if equal && ty::fits(&bare.ty, ty, &self.traits) {
                self.note_call_of_bound(&bare, name.span, span);
            }
            return P::Wild;
        }
        if !self.coerce(&v, ty, "the pattern") {
            return P::Wild;
        }
        // == is PartialEq's method, in the prelude (#comparison_traits)
        let (Some(partial_eq), Some(eq)) = (
            self.res.prelude_item("PartialEq"),
            self.res.prelude_item("=="),
        ) else {
            self.error(
                category::NAME,
                span,
                "== is not bound: the prelude is missing",
            );
            return P::Wild;
        };
        let g = Goal {
            tr: TraitRef::Item(partial_eq),
            args: vec![GArg::Ty(ty.clone())],
        };
        if !self.prove(&g, span) {
            return P::Wild;
        }
        P::Eq {
            value: v,
            eq: FnRef::Method {
                method: eq,
                targs: vec![GArg::Ty(ty.clone())],
            },
        }
    }

    /// `(Name pattern... field = pattern... ..)` (`#constructor_patterns`,
    /// `#pattern_fields`, `#skipping_fields`).
    fn ctor_pat(
        &mut self,
        name: &'a ast::Name,
        args: &'a [PatArg],
        ty: &Ty,
        span: Span,
        binds: &mut HashMap<String, (LocalId, Ty)>,
    ) -> P {
        let Some(nr) = self.res.name(name) else {
            return P::Wild;
        };
        let text = name_text(name);
        let (adt, variant) = match nr.res {
            Res::Item(id) if self.res.item(id).kind == ItemKind::Struct => (Adt::Item(id), None),
            Res::Variant(id, v) => (Adt::Item(id), Some(v)),
            Res::BuiltinVariant(b, v) => (builtin_adt(b.name()), Some(v)),
            Res::Builtin(b) if b.name() == "Pair" => (Adt::Pair, None),
            Res::Item(id) if self.res.item(id).kind == ItemKind::Alias => {
                // #alias_only_a_type
                self.error(
                    category::TYPE,
                    span,
                    format!("{text} is a type alias; name the struct or enum it stands for"),
                );
                return P::Wild;
            }
            _ => {
                self.error(
                    category::TYPE,
                    name.span,
                    format!("{text} is not a struct or a variant"),
                );
                return P::Wild;
            }
        };
        if name.parts.len() > nr.parts {
            self.error(
                category::TYPE,
                name.span,
                format!("{text} is not a struct or a variant"),
            );
            return P::Wild;
        }
        let info = self.adt_of(adt).clone();
        let targs = match ty {
            Ty::Adt(x, targs) if *x == adt => targs.clone(),
            Ty::Error => return P::Wild,
            _ => {
                let (x, y) = (self.show(ty), info.name.clone());
                let message = match ty {
                    Ty::Adt(Adt::Box, _) => {
                        format!("the value is {}; write (box ({text} ...))", a(&x))
                    }
                    _ => format!("the value is {}, not {}", a(&x), a(&y)),
                };
                self.error(category::TYPE_MISMATCH, span, message);
                return P::Wild;
            }
        };
        let s: Subst = info.params.iter().copied().zip(targs).collect();
        let v = variant.unwrap_or(0);
        let fields = info.variants[v].fields.clone();
        let mut out: Vec<(usize, ir::Pat)> = Vec::new();
        let mut listed = vec![false; fields.len()];
        let mut pos = 0;
        let mut named = false;
        let mut rest = false;
        for (k, arg) in args.iter().enumerate() {
            match arg {
                PatArg::Positional(q) => {
                    if named {
                        self.error(category::ARITY, q.span, "positional patterns come first");
                        continue;
                    }
                    if pos >= fields.len() {
                        self.error(
                            category::ARITY,
                            q.span,
                            format!("{text} has {} fields", fields.len()),
                        );
                        continue;
                    }
                    if !fields[pos].positional {
                        let n = &fields[pos].name;
                        self.error(
                            category::ARITY,
                            q.span,
                            format!("{n} is name-only; write {n} = ..."),
                        );
                        pos += 1;
                        continue;
                    }
                    let fty = self.field_ty(&fields[pos].ty, &s, q);
                    listed[pos] = true;
                    out.push((pos, self.pattern(q, &fty, binds)));
                    pos += 1;
                }
                PatArg::Field(id, q) => {
                    named = true;
                    let Some(i) = fields.iter().position(|f| f.name == id.name) else {
                        self.error(
                            category::ARITY,
                            id.span,
                            format!("{text} has no field {}", id.name),
                        );
                        continue;
                    };
                    if listed[i] {
                        self.error(
                            category::ARITY,
                            id.span,
                            format!("{} is matched twice", id.name),
                        );
                        continue;
                    }
                    listed[i] = true;
                    let fty = self.field_ty(&fields[i].ty, &s, q);
                    out.push((i, self.pattern(q, &fty, binds)));
                }
                PatArg::Rest(r) => {
                    if k + 1 != args.len() {
                        self.error(category::ARITY, *r, ".. must come last");
                    }
                    rest = true;
                }
            }
        }
        if !rest {
            let missing: Vec<&str> = fields
                .iter()
                .zip(&listed)
                .filter(|(_, l)| !**l)
                .map(|(f, _)| f.name.as_str())
                .collect();
            if !missing.is_empty() {
                let list = match missing.len() {
                    1 => format!("{} is", missing[0]),
                    _ => format!(
                        "{} and {} are",
                        missing[..missing.len() - 1].join(", "),
                        missing[missing.len() - 1]
                    ),
                };
                self.error(
                    category::ARITY,
                    span,
                    format!("{list} not listed; list them, or end with .."),
                );
            }
        }
        out.sort_by_key(|(i, _)| *i);
        P::Ctor {
            adt,
            variant,
            fields: out,
        }
    }

    /// The type of a field that the pattern `q` matches. A `_` does not read
    /// the field, so a value in the type may be left nested there
    /// (`#nested_expressions_flatten`), or not fit its kind
    /// (`#value_argument_fits_kind`).
    fn field_ty(&mut self, declared: &Ty, s: &Subst, q: &ast::Pattern) -> Ty {
        let t = declared.subst(s);
        match q.kind {
            PatternKind::Wildcard => t,
            _ => self.flat(t, q.span),
        }
    }

    /// The items of a list or array pattern (`#rest_pattern`,
    /// `#several_rest_patterns`).
    fn items_pat(
        &mut self,
        items: &'a [ListItem],
        item: &Ty,
        binds: &mut HashMap<String, (LocalId, Ty)>,
    ) -> Vec<ListPat> {
        let rests: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i, ListItem::Rest(_)))
            .map(|(k, _)| k)
            .collect();
        let mut out = Vec::new();
        for (k, it) in items.iter().enumerate() {
            match it {
                ListItem::Rest(_) => out.push(ListPat::Rest),
                ListItem::Pattern(q) => {
                    let before = binds.len();
                    let pat = self.pattern(q, item, binds);
                    let between = rests.len() >= 2 && rests[0] < k && k < rests[rests.len() - 1];
                    if between && binds.len() > before {
                        self.error(
                            category::MATCH,
                            q.span,
                            "a binding between two .. is ambiguous",
                        );
                    }
                    out.push(ListPat::Pat(pat));
                }
            }
        }
        out
    }

    // ---- exhaustiveness (#exhaustive_match) ----

    /// Reports a match that some value of the subject's type escapes.
    /// Guarded arms do not count (`#guards_not_exhaustive`).
    pub(super) fn check_exhaustive(&mut self, arms: &[ir::Arm], ty: &Ty, span: Span) {
        if ty.has_error() {
            return;
        }
        // a type with no value needs no arm
        let mut values = Values::default();
        if !values.has_value(self, ty) {
            return;
        }
        let rows: Vec<Vec<Sp>> = arms
            .iter()
            .filter(|arm| arm.guard.is_none())
            .map(|arm| vec![simplify(&arm.pat)])
            .collect();
        if useful(self, &mut values, &rows, std::slice::from_ref(ty)) {
            let shown = self.show(ty);
            self.error(
                category::MATCH,
                span,
                format!("the match is not exhaustive: some {shown} values have no arm"),
            );
        }
    }
}

/// A pattern as exhaustiveness sees it.
#[derive(Clone, Debug)]
enum Sp {
    Wild,
    /// A constructor by index, with its fields.
    Ctor(usize, Vec<Sp>),
    /// A pattern that matches only some values of a type no finite set of
    /// constructors covers: a number, a string, a comparison.
    Opaque,
    /// A list or array pattern: the items before the first `..`, then the
    /// wildcards between two `..`; the items after the last; and whether it
    /// has one.
    Seq(Vec<Sp>, Vec<Sp>, bool),
}

fn simplify(p: &ir::Pat) -> Sp {
    match &p.kind {
        P::Wild | P::Bind(_) => Sp::Wild,
        P::At(_, q) => simplify(q),
        P::Lit(ir::Lit::Bool(b)) => Sp::Ctor(*b as usize, vec![]),
        P::Lit(ir::Lit::Unit) => Sp::Wild,
        P::Lit(_) | P::Eq { .. } => Sp::Opaque,
        P::Ctor {
            variant,
            fields,
            adt: _,
        } => {
            let n = match &p.ty {
                Ty::Adt(..) => fields.iter().map(|(i, _)| i + 1).max().unwrap_or(0),
                _ => 0,
            };
            let mut fs = vec![Sp::Wild; n];
            for (i, q) in fields {
                fs[*i] = simplify(q);
            }
            Sp::Ctor(variant.unwrap_or(0), fs)
        }
        P::Box(q) => Sp::Ctor(0, vec![simplify(q)]),
        P::List(items) | P::Array(items) => {
            let first = items.iter().position(|i| matches!(i, ListPat::Rest));
            let last = items.iter().rposition(|i| matches!(i, ListPat::Rest));
            let pats = |xs: &[ListPat]| -> Vec<Sp> {
                xs.iter()
                    .filter_map(|i| match i {
                        ListPat::Pat(q) => Some(simplify(q)),
                        ListPat::Rest => None,
                    })
                    .collect()
            };
            match (first, last) {
                (None, _) => Sp::Seq(pats(items), vec![], false),
                (Some(f), Some(l)) => {
                    let middle = pats(&items[f..=l]);
                    if middle.iter().any(|m| !matches!(m, Sp::Wild)) {
                        Sp::Opaque
                    } else {
                        // each _ between two .. needs an item, wherever it
                        // is: .. _ .. matches what _ .. does
                        let mut before = pats(&items[..f]);
                        before.extend(middle);
                        Sp::Seq(before, pats(&items[l + 1..]), true)
                    }
                }
                _ => unreachable!(),
            }
        }
    }
}

/// The constructors of a type, each with its fields' types, when a finite
/// set covers it.
fn ctors(c: &mut Checker, t: &Ty, rows: &[Vec<Sp>]) -> Option<Vec<Vec<Ty>>> {
    match t {
        Ty::Bool => Some(vec![vec![], vec![]]),
        Ty::Unit => Some(vec![vec![]]),
        Ty::Adt(Adt::Box, args) => Some(vec![vec![args[0].as_ty().cloned()?]]),
        Ty::Adt(
            adt @ (Adt::Item(_) | Adt::Option | Adt::Result | Adt::Pair | Adt::ParseError),
            args,
        ) => {
            let info = c.adt_of(*adt).clone();
            let s: Subst = info
                .params
                .iter()
                .copied()
                .zip(args.iter().cloned())
                .collect();
            Some(
                info.variants
                    .iter()
                    .map(|v| v.fields.iter().map(|f| f.ty.subst(&s)).collect())
                    .collect(),
            )
        }
        Ty::Adt(Adt::List, args) => {
            // lengths 0 to L, then every length past L. L is the most items
            // at the start of a pattern plus the most at the end of one, so
            // that past L no item is looked at from both sides
            let item = args[0].as_ty().cloned()?;
            let (mut start, mut end) = (0, 0);
            for r in rows {
                if let Sp::Seq(a, b, _) = &r[0] {
                    start = start.max(a.len());
                    end = end.max(b.len());
                }
            }
            Some(
                (0..=start + end + 1)
                    .map(|n| vec![item.clone(); n])
                    .collect(),
            )
        }
        Ty::Adt(Adt::Array, args) => {
            let item = args[0].as_ty().cloned()?;
            match &args[1] {
                GArg::Val(Val::Nat(n)) => Some(vec![vec![item; *n as usize]]),
                _ => None,
            }
        }
        _ => None,
    }
}

/// How many parts the types may have that [`Values`] looks through to
/// decide one type. Past them a type is taken to have a value, so a type
/// that grows without end (`#recursive_groups`, not checked yet) ends here.
const MAX_PARTS: usize = 4096;

/// Which types can have a value (`#uninhabited`), kept for one match.
#[derive(Default)]
struct Values {
    known: HashMap<Ty, bool>,
}

impl Values {
    /// Whether some finite value has type `t`, as an enum with no variants
    /// does not. Finds every type a value of `t` may need, then, until
    /// nothing changes, those that have a value since their parts do.
    fn has_value(&mut self, c: &mut Checker, t: &Ty) -> bool {
        if let Some(&known) = self.known.get(t) {
            return known;
        }
        let mut valued: HashSet<Ty> = HashSet::new();
        let mut open: Vec<(Ty, Vec<Vec<Ty>>)> = Vec::new();
        let mut seen = HashSet::from([t.clone()]);
        let mut todo = VecDeque::from([t.clone()]);
        let mut parts = 0;
        while let Some(x) = todo.pop_front() {
            x.walk(&mut |_| parts += 1);
            if parts > MAX_PARTS {
                valued.insert(x);
                valued.extend(todo);
                break;
            }
            let Some(all) = builds(c, &x) else {
                valued.insert(x);
                continue;
            };
            for f in all.iter().flatten() {
                if seen.insert(f.clone()) {
                    todo.push_back(f.clone());
                }
            }
            open.push((x, all));
        }
        // the last ones found first, so that a chain takes one pass
        open.reverse();
        loop {
            let before = open.len();
            open.retain(|(x, all)| {
                let found = all
                    .iter()
                    .any(|fields| fields.iter().all(|f| valued.contains(f)));
                if found {
                    valued.insert(x.clone());
                }
                !found
            });
            if open.len() == before {
                break;
            }
        }
        let found = valued.contains(t);
        self.known.insert(t.clone(), found);
        found
    }
}

/// The ways to build a value of `t`, each as the types of the parts it
/// needs, or None if `t` has a value whatever its parts do. A type
/// [`ctors`] does not list is taken to have one.
fn builds(c: &mut Checker, t: &Ty) -> Option<Vec<Vec<Ty>>> {
    match t {
        Ty::Never => Some(vec![]),
        // the empty one
        Ty::Adt(Adt::List | Adt::Map, _) => None,
        Ty::Adt(Adt::Array, args) => match &args[1] {
            // one item stands for them all
            GArg::Val(Val::Nat(n)) if *n > 0 => Some(vec![vec![args[0].as_ty().cloned()?]]),
            _ => None,
        },
        _ => {
            let all = ctors(c, t, &[])?;
            let bare = all.iter().any(Vec::is_empty);
            (!bare).then_some(all)
        }
    }
}

/// Whether a row of wildcards is useful after `rows`: some value matches
/// none of them. Each of `tys` has a value.
fn useful(c: &mut Checker, values: &mut Values, rows: &[Vec<Sp>], tys: &[Ty]) -> bool {
    if tys.is_empty() {
        return rows.is_empty();
    }
    if rows.is_empty() {
        return true;
    }
    // a row of wildcards matches every value, so there is nothing to split.
    // Without this, long list patterns take seconds even before a last _
    if rows.iter().any(|r| r.iter().all(|x| matches!(x, Sp::Wild))) {
        return false;
    }
    // a column that no row looks into decides nothing, and taking a
    // recursive type apart there would never end
    if rows.iter().all(|r| matches!(r[0], Sp::Wild)) {
        let rest: Vec<Vec<Sp>> = rows.iter().map(|r| r[1..].to_vec()).collect();
        return useful(c, values, &rest, &tys[1..]);
    }
    let is_list = matches!(tys[0], Ty::Adt(Adt::List, _));
    let is_array = matches!(tys[0], Ty::Adt(Adt::Array, _));
    match ctors(c, &tys[0], rows) {
        Some(all) => {
            for (k, fields) in all.iter().enumerate() {
                // a constructor with a field that can have no value builds
                // none, so it needs no arm
                if !fields.iter().all(|f| values.has_value(c, f)) {
                    continue;
                }
                let arity = fields.len();
                // the last list constructor stands for every longer length
                let open = is_list && k + 1 == all.len();
                let mut sub = Vec::new();
                for r in rows {
                    let spec: Option<Vec<Sp>> = match &r[0] {
                        Sp::Wild => Some(vec![Sp::Wild; arity]),
                        Sp::Ctor(i, fs) if !is_list && !is_array => {
                            if *i == k {
                                let mut fs = fs.clone();
                                fs.resize(arity, Sp::Wild);
                                Some(fs)
                            } else {
                                None
                            }
                        }
                        Sp::Seq(a, b, rest) => {
                            let m = a.len() + b.len();
                            if *rest && m <= arity {
                                let mut fs = a.clone();
                                fs.extend(std::iter::repeat_n(Sp::Wild, arity - m));
                                fs.extend(b.iter().cloned());
                                Some(fs)
                            } else if !*rest && m == arity && !open {
                                Some(a.clone())
                            } else {
                                None
                            }
                        }
                        _ => None,
                    };
                    if let Some(mut fs) = spec {
                        fs.extend(r[1..].iter().cloned());
                        sub.push(fs);
                    }
                }
                let mut sub_tys = fields.clone();
                sub_tys.extend(tys[1..].iter().cloned());
                if useful(c, values, &sub, &sub_tys) {
                    return true;
                }
            }
            false
        }
        None => {
            let sub: Vec<Vec<Sp>> = rows
                .iter()
                .filter(|r| match &r[0] {
                    Sp::Wild => true,
                    // an array of unknown length: a pattern whose items
                    // all match anything covers it
                    Sp::Seq(a, b, true) => a.iter().chain(b).all(|x| matches!(x, Sp::Wild)),
                    _ => false,
                })
                .map(|r| r[1..].to_vec())
                .collect();
            useful(c, values, &sub, &tys[1..])
        }
    }
}
