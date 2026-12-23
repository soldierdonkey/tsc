//! What grows without end. A type may not hold itself at ever bigger types
//! (`#recursive_groups`), and a generic fn may not call itself at them
//! (`#no_growing_recursion`): both would need infinitely many copies.
//!
//! The first check is the graph of the parameters of types, which canonical
//! text needs before it walks the parts of a type. The second is the same
//! graph, of the parameters of generic fns, built from their calls
//! ([`graph`]). It runs on the typed program, before any copy is made, so a
//! generic fn that grows is an error where it is written, whether or not
//! anything calls it (`#checked_once`).
//!
//! A call that only a bound in scope proves has no edge: its impl is known
//! only in a copy. Growth through such a call is found while the copies are
//! made (`crate::mono`), which shares with the graph how it finds the code
//! that a method call runs, and what tells the copies of code apart.

use std::collections::{HashMap, HashSet};

use syntax::diag::category;
use syntax::{Diagnostic, Span};

use crate::builtins::{BUILTINS, BuiltinId, intrinsic};
use crate::ir::{self, Callee, Expr, ExprKind as E, FnDef, FnRef, PatKind};
use crate::resolve::{ItemId, ItemKind, LocalId, Owner, Resolution};
use crate::ty::{self, Adt, GArg, Goal, ParamId, Subst, TraitRef, Ty, Val};
use crate::typeck::lookup::{Proof, Solver, add_bound, supertraits_of};
use crate::typeck::{Names, Typed};

/// What tells the copies of generic code apart (`#monomorphization`): the
/// code, and an argument for each of its parameters.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Define(ItemId, Vec<GArg>),
    /// An impl's entry: the impl's parameters, then the entry's own.
    Entry(ItemId, usize, Vec<GArg>),
    /// A trait's own body of a method: the trait's parameters, then the
    /// method's own.
    Auto(ItemId, Vec<GArg>),
    /// The default of a field: its type, its variant and its index, then the
    /// type's arguments.
    Default(Adt, usize, usize, Vec<GArg>),
}

impl Key {
    fn subst(&self, s: &Subst) -> Key {
        let sub = |args: &[GArg]| args.iter().map(|a| a.subst(s)).collect();
        match self {
            Key::Define(item, args) => Key::Define(*item, sub(args)),
            Key::Entry(item, e, args) => Key::Entry(*item, *e, sub(args)),
            Key::Auto(item, args) => Key::Auto(*item, sub(args)),
            Key::Default(adt, v, i, args) => Key::Default(*adt, *v, *i, sub(args)),
        }
    }
}

/// What a call of a trait's method runs (`#method_dependencies`).
pub(crate) enum MethodCode<'t> {
    /// The operation of an intrinsic entry (`#intrinsic`), or Canonical's
    /// impl for functions (`#function_canonical_impl`).
    Builtin(BuiltinId),
    /// The entry of the impl lookup finds, or the trait's own body
    /// (`#impl_completeness`).
    Fn {
        key: Key,
        owner: Owner,
        template: &'t Expr,
        /// The parameters the key gives an argument for, in its order.
        params: Vec<ParamId>,
        /// The code's parameters, filled in.
        subst: Subst,
    },
    /// Only a bound in scope proves the call.
    Bound,
    NoImpl,
}

/// Finds the code that a call of `method` runs, at the trait's type
/// arguments and then its own. The bounds in scope are the solver's.
pub(crate) fn method_code<'t>(
    typed: &'t Typed,
    res: &Resolution,
    solver: &Solver<'_>,
    method: ItemId,
    targs: &[GArg],
) -> Option<MethodCode<'t>> {
    let ItemKind::Method { trait_item, .. } = res.item(method).kind else {
        return None;
    };
    let tinfo = typed.traits.get(&trait_item)?;
    let mi = tinfo.methods.iter().position(|m| m.item == method)?;
    let n = tinfo.params.len();
    let goal = Goal {
        tr: TraitRef::Item(trait_item),
        args: targs[..n].to_vec(),
    };
    let Ok(found) = solver.find(&goal) else {
        return Some(MethodCode::NoImpl);
    };
    let (index, subst) = match found.proof {
        Proof::Impl { index, subst } => (index, subst),
        Proof::FnCanonical => return Some(MethodCode::Builtin(intrinsic("canonical")?)),
        Proof::Scope | Proof::Fact => return Some(MethodCode::Bound),
    };
    let imp = &typed.impls[index];
    let own = &targs[n..];
    let Some(&e) = imp.entries.get(&mi) else {
        let subst = tinfo.params.iter().copied().zip(targs.iter().cloned());
        let owner = Owner::TraitBody(method);
        return method_fn(typed, owner, &tinfo.params, subst.collect(), own);
    };
    if let E::Func(FnRef::Builtin { id, .. }) = &typed.impl_entries.get(&(imp.item, e))?.kind {
        return Some(MethodCode::Builtin(*id));
    }
    method_fn(
        typed,
        Owner::ImplEntry(imp.item, e),
        &imp.forall,
        subst,
        own,
    )
}

/// The fn of an impl's entry, or of a trait's own body, as a call runs it.
/// `outer`: the parameters of the impl or the trait, which `subst` fills in.
/// `own`: the arguments for the fn's own. A call by the method's name and one
/// by the fn's own name (`#fn_name_per_call`) both get their key here, so
/// that they run the same copy.
pub(crate) fn method_fn<'t>(
    typed: &'t Typed,
    owner: Owner,
    outer: &[ParamId],
    mut subst: Subst,
    own: &[GArg],
) -> Option<MethodCode<'t>> {
    let template = match owner {
        Owner::Item(_) => return None,
        Owner::TraitBody(method) => typed.trait_bodies.get(&method)?,
        Owner::ImplEntry(item, e) => typed.impl_entries.get(&(item, e))?,
    };
    let E::Closure(def) = &template.kind else {
        return None;
    };
    subst.extend(def.forall.iter().copied().zip(own.iter().cloned()));
    let args = outer
        .iter()
        .map(|p| subst.get(p).cloned().unwrap_or(GArg::Ty(Ty::Error)))
        .chain(own.iter().cloned())
        .collect();
    Some(MethodCode::Fn {
        key: match owner {
            Owner::ImplEntry(item, e) => Key::Entry(item, e, args),
            Owner::Item(item) | Owner::TraitBody(item) => Key::Auto(item, args),
        },
        owner,
        template,
        params: outer.iter().chain(&def.forall).copied().collect(),
        subst,
    })
}

/// Whether a built-in takes canonical text of its first type argument, and
/// if so, whether the type's own impl is left out, only those of its parts
/// used (`#canonical_of_magic`).
pub(crate) fn takes_text(id: BuiltinId) -> Option<bool> {
    match BUILTINS[id.0 as usize].name {
        "debug" | "assert_eq" => Some(false),
        "canonical" | "canonical_of" => Some(true),
        _ => None,
    }
}

// ---- generic fns ----

/// Code whose parameters are nodes of the graph. The entries of one impl are
/// apart, and so are the defaults of one struct: one may grow while the
/// other does not.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Code {
    Owner(Owner),
    /// The default of a field: its type, its variant and its index.
    Default(Adt, usize, usize),
}

/// A call that gives the parameter `to` an argument with `from` in it.
struct Edge {
    from: usize,
    to: usize,
    /// The argument is more than the parameter itself.
    expands: bool,
    arg: GArg,
    span: Span,
}

/// The graph of `#no_growing_recursion`: a node for each parameter of each
/// generic fn, and an edge for each parameter inside an argument of a call.
#[derive(Default)]
pub struct Graph {
    nodes: Vec<(Code, ParamId)>,
    index: HashMap<(Code, ParamId), usize>,
    edges: Vec<Edge>,
    /// The name that each parameter of a generic let, or of a generic fn
    /// literal called where it is written, is reported under: the let's, or
    /// the fn's own. The fn is a generic fn of its own, in the code around it.
    /// One with no name has that of the nearest such fn around it, and is not
    /// here if there is none.
    names: HashMap<ParamId, LocalId>,
    /// The copies of methods that the code at each place asks for, over the
    /// parameters around it.
    known: HashMap<Span, Vec<Key>>,
}

/// Builds the graph from every generic body of a program, the prelude's
/// included. Call it only on a program with no type errors.
pub fn graph<'t>(typed: &'t Typed, res: &'t Resolution) -> Graph {
    let mut b = Builder {
        typed,
        res,
        graph: Graph::default(),
        code: Code::Owner(Owner::Item(ItemId(0))),
        bounds: Vec::new(),
        within: None,
        foralls: HashMap::new(),
        growing: HashMap::new(),
    };
    for id in sorted(typed.define_values.keys()) {
        b.body(Code::Owner(Owner::Item(id)), &[], &typed.define_values[&id]);
    }
    for id in sorted(typed.trait_bodies.keys()) {
        let ItemKind::Method { trait_item, .. } = res.item(id).kind else {
            continue;
        };
        // the trait itself bounds its own body (#auto_body_checked_once)
        let own = Goal {
            tr: TraitRef::Item(trait_item),
            args: typed.traits[&trait_item]
                .params
                .iter()
                .map(|p| match typed.params.get(*p).kind {
                    ty::Kind::Type => GArg::Ty(Ty::Param(*p)),
                    _ => GArg::Val(Val::Param(*p)),
                })
                .collect(),
        };
        let code = Code::Owner(Owner::TraitBody(id));
        b.body(code, &[own], &typed.trait_bodies[&id]);
    }
    let impls: HashMap<ItemId, usize> = typed
        .impls
        .iter()
        .enumerate()
        .map(|(i, imp)| (imp.item, i))
        .collect();
    for (id, e) in sorted(typed.impl_entries.keys()) {
        let code = Code::Owner(Owner::ImplEntry(id, e));
        let bounds = &typed.impls[impls[&id]].bounds;
        b.body(code, bounds, &typed.impl_entries[&(id, e)]);
    }
    for adt in sorted(typed.adts.keys()) {
        for (v, variant) in typed.adts[&adt].variants.iter().enumerate() {
            for (i, field) in variant.fields.iter().enumerate() {
                if let Some(d) = &field.default {
                    b.body(Code::Default(adt, v, i), &[], d);
                }
            }
        }
    }
    b.graph
}

/// Keys in order, so that the graph is the same each time.
fn sorted<'k, K: Copy + Ord + 'k>(keys: impl Iterator<Item = &'k K>) -> Vec<K> {
    let mut keys: Vec<K> = keys.copied().collect();
    keys.sort();
    keys
}

struct Builder<'t> {
    typed: &'t Typed,
    res: &'t Resolution,
    graph: Graph,
    /// The code being walked. The generic fn literals inside it are part of
    /// it.
    code: Code,
    /// The bounds in scope, supertraits added.
    bounds: Vec<Goal>,
    /// What the generic fn literal around the walk is reported as
    /// ([`Graph::names`]).
    within: Option<LocalId>,
    /// The forall list of each generic let and of each generic fn's own name
    /// (`#fn_name_binding`) met so far.
    foralls: HashMap<LocalId, &'t [ParamId]>,
    /// What [`holds_itself_bigger`] gave for each type whose text is taken.
    growing: HashMap<ItemId, bool>,
}

impl<'t> Builder<'t> {
    /// Walks one body, with `bounds` in scope.
    fn body(&mut self, code: Code, bounds: &[Goal], e: &'t Expr) {
        self.code = code;
        self.bounds.clear();
        self.within = None;
        self.in_scope(bounds);
        self.expr(e);
    }

    fn in_scope(&mut self, bounds: &[Goal]) {
        let traits = &self.typed.traits;
        for b in bounds {
            add_bound(&mut self.bounds, b.clone(), |g| supertraits_of(traits, g));
        }
    }

    fn solver(&self) -> Solver<'_> {
        Solver {
            traits: &self.typed.traits,
            impls: &self.typed.impls,
            scope: &self.bounds,
            canonical: self.res.prelude_item("Canonical"),
        }
    }

    fn expr(&mut self, e: &'t Expr) {
        let bounds = self.bounds.len();
        let within = self.within;
        match &e.kind {
            E::Func(r) => self.fn_ref(r, e.span),
            E::Call(c) => self.call(c, e.span),
            E::Instantiate { value, targs, .. } => {
                let params = match &value.kind {
                    E::Local(l) => self.foralls.get(l).copied(),
                    // called where it is written
                    E::GenericClosure { template, .. } => Some(&template.forall[..]),
                    _ => None,
                };
                if let Some(params) = params {
                    self.edges(self.code, params, targs, e.span);
                }
            }
            E::Let {
                local: Some(l),
                value,
            } => {
                if let E::GenericClosure { template, .. } = &value.kind {
                    self.foralls.insert(*l, &template.forall);
                    let params = template.forall.iter();
                    self.graph.names.extend(params.map(|p| (*p, *l)));
                }
            }
            E::Match { arms, .. } => {
                for a in arms {
                    a.pat.walk(&mut |p| {
                        if let PatKind::Eq { eq, .. } = &p.kind {
                            self.fn_ref(eq, p.span);
                        }
                    });
                }
            }
            E::Closure(d) | E::GenericClosure { template: d, .. } => {
                if let Ty::Fn(f) = &e.ty
                    && !d.forall.is_empty()
                {
                    self.in_scope(&f.bounds);
                    if let Some(l) = d.self_local {
                        self.foralls.insert(l, &d.forall);
                    }
                }
                if let E::GenericClosure { .. } = &e.kind {
                    self.name(d);
                }
            }
            _ => {}
        }
        ir::walk(e, &mut |x| self.expr(x));
        self.bounds.truncate(bounds);
        self.within = within;
    }

    /// Picks what a generic fn literal that is about to be walked is reported
    /// as ([`Graph::names`]).
    fn name(&mut self, d: &FnDef) {
        let names = &mut self.graph.names;
        let of_let = d.forall.first().and_then(|p| names.get(p).copied());
        self.within = of_let.or(d.self_local).or(self.within);
        if let Some(l) = self.within {
            names.extend(d.forall.iter().map(|p| (*p, l)));
        }
    }

    fn call(&mut self, c: &'t ir::Call, span: Span) {
        match &c.callee {
            Callee::Fn(FnRef::Ctor {
                adt,
                variant,
                targs,
            }) if c.copy.is_none() => {
                // it runs the defaults of the fields left out
                let Some(info) = self.typed.adts.get(adt) else {
                    return;
                };
                let v = variant.unwrap_or(0);
                for (i, field) in info.variants[v].fields.iter().enumerate() {
                    if field.default.is_some() && !c.args.iter().any(|(k, _)| *k == i) {
                        self.edges(Code::Default(*adt, v, i), &info.params, targs, span);
                    }
                }
            }
            Callee::Fn(r) => self.fn_ref(r, span),
            // the walk of the callee finds it
            Callee::Value(_) => {}
        }
    }

    fn fn_ref(&mut self, r: &FnRef, span: Span) {
        let targs = match r {
            FnRef::Define { targs, .. }
            | FnRef::Method { targs, .. }
            | FnRef::Builtin { targs, .. } => targs,
            _ => return,
        };
        if !r.has_params() {
            return;
        }
        match r {
            FnRef::Define { item, .. } => {
                if let Some(value) = self.typed.define_values.get(item)
                    && let E::Closure(def) = &value.kind
                {
                    let code = Code::Owner(Owner::Item(*item));
                    self.edges(code, &def.forall, targs, span);
                }
            }
            FnRef::Method { method, .. } => {
                match method_code(self.typed, self.res, &self.solver(), *method, targs) {
                    Some(MethodCode::Fn {
                        key, owner, params, ..
                    }) => self.runs(&key, owner, &params, span),
                    Some(MethodCode::Builtin(id)) => self.text(id, targs, span),
                    Some(MethodCode::Bound | MethodCode::NoImpl) | None => {}
                }
            }
            FnRef::Builtin { id, .. } => self.text(*id, targs, span),
            _ => {}
        }
    }

    /// A use of the code of a method, at the arguments its key has.
    fn runs(&mut self, key: &Key, owner: Owner, params: &[ParamId], span: Span) {
        let (Key::Define(_, args)
        | Key::Entry(_, _, args)
        | Key::Auto(_, args)
        | Key::Default(_, _, _, args)) = key;
        self.edges(Code::Owner(owner), params, args, span);
        self.graph.known.entry(span).or_default().push(key.clone());
    }

    /// What a built-in that takes canonical text uses: each Canonical impl of
    /// the program's own that can write it (`#text_dependencies`), as far as
    /// it is known before a copy is made.
    fn text(&mut self, id: BuiltinId, targs: &[GArg], span: Span) {
        let (Some(magic), Some(GArg::Ty(t))) = (takes_text(id), targs.first()) else {
            return;
        };
        let Some(canonical) = self.res.prelude_item("canonical") else {
            return;
        };
        let mut todo = if magic {
            self.finite_parts(t)
        } else {
            vec![t.clone()]
        };
        let mut seen: HashSet<Ty> = HashSet::new();
        while let Some(t) = todo.pop() {
            if !seen.insert(t.clone()) {
                continue;
            }
            let targs = [GArg::Ty(t.clone())];
            match method_code(self.typed, self.res, &self.solver(), canonical, &targs) {
                Some(MethodCode::Fn {
                    key, owner, params, ..
                }) => self.runs(&key, owner, &params, span),
                Some(MethodCode::Bound) => {}
                Some(MethodCode::Builtin(_) | MethodCode::NoImpl) | None => {
                    todo.extend(self.finite_parts(&t));
                }
            }
        }
    }

    /// The parts of a type, but none for one that breaks
    /// `#recursive_groups`, whose parts may never end.
    fn finite_parts(&mut self, t: &Ty) -> Vec<Ty> {
        if let Ty::Adt(Adt::Item(item), _) = t
            && *self
                .growing
                .entry(*item)
                .or_insert_with(|| holds_itself_bigger(self.typed, *item))
        {
            return Vec::new();
        }
        parts(self.typed, t)
    }

    /// The edges of one call of `code`, which gives each of `params` an
    /// argument.
    fn edges(&mut self, code: Code, params: &[ParamId], args: &[GArg], span: Span) {
        for (p, a) in params.iter().zip(args) {
            let mut inside = HashSet::new();
            a.free_params(&mut inside);
            for q in sorted(inside.iter()) {
                let edge = Edge {
                    from: self.graph.node(self.code, q),
                    to: self.graph.node(code, *p),
                    expands: !is_plain(a),
                    arg: a.clone(),
                    span,
                };
                self.graph.edges.push(edge);
            }
        }
    }
}

impl Graph {
    /// The copies of methods that the graph has a call for at a place, with
    /// the parameters around it filled in. Lookup may find other code in a
    /// copy than it did here, so a copy that is not among these is one whose
    /// growth the graph cannot see.
    pub(crate) fn known(&self, span: Span, s: &Subst) -> Vec<Key> {
        let keys = self.known.get(&span).into_iter().flatten();
        keys.map(|k| k.subst(s)).collect()
    }

    fn node(&mut self, code: Code, p: ParamId) -> usize {
        *self.index.entry((code, p)).or_insert_with(|| {
            self.nodes.push((code, p));
            self.nodes.len() - 1
        })
    }

    /// Reports each group of generic fns that grows, once: at the first call
    /// in it that grows, with what a parameter becomes there. An edge that
    /// expands grows if it is on a cycle, that is, if both its ends are in
    /// one strongly connected component. The wording is open
    /// (`#open_diagnostic_wording`).
    pub fn errors(&self, typed: &Typed, res: &Resolution) -> Vec<Diagnostic> {
        let component = self.components();
        let mut growing: Vec<&Edge> = self
            .edges
            .iter()
            .filter(|e| e.expands && component[e.from] == component[e.to])
            .collect();
        growing.sort_by_key(|e| (e.span.file, e.span.start, e.from, e.to));
        let mut reported: HashSet<(Code, Option<LocalId>)> = HashSet::new();
        let mut diagnostics = Vec::new();
        for e in growing {
            let group: HashSet<_> = (0..self.nodes.len())
                .filter(|&n| component[n] == component[e.to])
                .map(|n| self.function(n))
                .collect();
            if group.is_disjoint(&reported) {
                let names = Names {
                    params: &typed.params,
                    res,
                };
                diagnostics.push(Diagnostic::error(
                    category::TYPE,
                    e.span,
                    format!(
                        "{} calls itself at ever bigger types, which would need infinitely many copies: {} becomes {} here",
                        self.name(e.to, typed, res),
                        typed.params.get(self.nodes[e.to].1).name,
                        ty::show_arg(&e.arg, &names),
                    ),
                ));
            }
            reported.extend(group);
        }
        diagnostics
    }

    /// The generic fn whose parameter a node is.
    fn function(&self, n: usize) -> (Code, Option<LocalId>) {
        let (code, p) = self.nodes[n];
        (code, self.names.get(&p).copied())
    }

    /// The name of the generic fn whose parameter a node is, as a call writes
    /// it.
    fn name(&self, n: usize, typed: &Typed, res: &Resolution) -> String {
        match self.function(n) {
            (_, Some(l)) => res.local(l).name.clone(),
            (Code::Owner(owner), None) => code_name(typed, res, owner),
            (Code::Default(adt, v, _), None) => {
                let info = &typed.adts[&adt];
                if info.is_enum {
                    format!("{}.{}", info.name, info.variants[v].name)
                } else {
                    info.name.clone()
                }
            }
        }
    }

    /// The strongly connected component of each node, by Kosaraju's
    /// algorithm.
    fn components(&self) -> Vec<usize> {
        let n = self.nodes.len();
        let mut forward = vec![Vec::new(); n];
        let mut backward = vec![Vec::new(); n];
        for e in &self.edges {
            forward[e.from].push(e.to);
            backward[e.to].push(e.from);
        }
        // the nodes, each after those it reaches first
        let mut done = Vec::new();
        let mut seen = vec![false; n];
        for start in 0..n {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let mut stack = vec![(start, 0)];
            while let Some((at, next)) = stack.last_mut() {
                if let Some(&to) = forward[*at].get(*next) {
                    *next += 1;
                    if !seen[to] {
                        seen[to] = true;
                        stack.push((to, 0));
                    }
                } else {
                    done.push(*at);
                    stack.pop();
                }
            }
        }
        let mut component = vec![usize::MAX; n];
        for &start in done.iter().rev() {
            if component[start] != usize::MAX {
                continue;
            }
            component[start] = start;
            let mut stack = vec![start];
            while let Some(at) = stack.pop() {
                for &to in &backward[at] {
                    if component[to] == usize::MAX {
                        component[to] = start;
                        stack.push(to);
                    }
                }
            }
        }
        component
    }
}

/// The name of code as a call of it writes it: a method's for an impl's
/// entry.
pub(crate) fn code_name(typed: &Typed, res: &Resolution, owner: Owner) -> String {
    match owner {
        Owner::Item(i) | Owner::TraitBody(i) => res.item(i).name.clone(),
        Owner::ImplEntry(i, e) => typed
            .impls
            .iter()
            .find(|imp| imp.item == i)
            .and_then(|imp| {
                let TraitRef::Item(t) = imp.header.tr else {
                    return None;
                };
                let (mi, _) = imp.entries.iter().find(|(_, x)| **x == e)?;
                Some(typed.traits.get(&t)?.methods[*mi].name.clone())
            })
            .unwrap_or_default(),
    }
}

// ---- types ----

/// Whether a struct or enum is on a cycle that `#recursive_groups`
/// refuses: in the graph of type parameters, a way from one of its
/// parameters back to it, through at least one expanding edge.
pub(crate) fn holds_itself_bigger(typed: &Typed, item: ItemId) -> bool {
    let Some(info) = typed.adts.get(&Adt::Item(item)) else {
        return false;
    };
    (0..info.params.len()).any(|i| {
        // a parameter, and whether an edge on the way to it expands
        let mut todo = vec![(item, i, false)];
        let mut seen = HashSet::new();
        while let Some((from, k, expands)) = todo.pop() {
            for (to, j, nested) in parameter_edges(typed, from, k) {
                let next = (to, j, expands || nested);
                if next == (item, i, true) {
                    return true;
                }
                if seen.insert(next) {
                    todo.push(next);
                }
            }
        }
        false
    })
}

/// The edges of `#recursive_groups` from the parameter `k` of a struct or
/// enum: each parameter of a struct or enum its fields mention that is
/// given an argument with it, and whether the edge expands, as the
/// argument is more than the parameter itself.
fn parameter_edges(typed: &Typed, item: ItemId, k: usize) -> Vec<(ItemId, usize, bool)> {
    let mut edges = Vec::new();
    let Some(info) = typed.adts.get(&Adt::Item(item)) else {
        return edges;
    };
    let param = info.params[k];
    for field in info.variants.iter().flat_map(|v| &v.fields) {
        field.ty.walk(&mut |t| {
            let Ty::Adt(Adt::Item(to), args) = t else {
                return;
            };
            for (j, a) in args.iter().enumerate() {
                let mut inside = HashSet::new();
                a.free_params(&mut inside);
                if inside.contains(&param) {
                    edges.push((*to, j, !is_plain(a)));
                }
            }
        });
    }
    edges
}

/// Whether an argument is a parameter itself, so that its edge is plain.
fn is_plain(a: &GArg) -> bool {
    matches!(a, GArg::Ty(Ty::Param(_)) | GArg::Val(Val::Param(_)))
}

/// The types of the parts that magic, or a built-in impl, writes for a
/// value of a type (`#magic_per_part`). None for a function: its type does
/// not say what it captured (`#capture_text`).
pub(crate) fn parts(typed: &Typed, t: &Ty) -> Vec<Ty> {
    match t {
        Ty::Adt(Adt::List | Adt::Array | Adt::Box, args) => args
            .first()
            .and_then(GArg::as_ty)
            .cloned()
            .into_iter()
            .collect(),
        // #pending_type_text: a map's text holds no entry yet
        Ty::Adt(Adt::Map, _) => Vec::new(),
        Ty::Adt(adt, args) => {
            let Some(info) = typed.adts.get(adt) else {
                return Vec::new();
            };
            let s: Subst = info
                .params
                .iter()
                .copied()
                .zip(args.iter().cloned())
                .collect();
            info.variants
                .iter()
                .flat_map(|v| &v.fields)
                .map(|f| f.ty.subst(&s))
                .collect()
        }
        _ => Vec::new(),
    }
}
