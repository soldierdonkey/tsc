//! Monomorphization (`#monomorphization`): one copy of each generic
//! function for each set of type and value arguments it is used with,
//! starting from the defines and main. Every call of a generic define or a
//! trait method is bound to an instance, and every method to the impl
//! lookup finds for it (`#impl_lookup`), so the evaluator never meets a
//! type parameter.
//!
//! On the way, each instance tells the dependency pass what it uses: the
//! instances it calls, and the impl entry each method call runs
//! (`#method_dependencies`).

use std::collections::HashMap;
use std::rc::Rc;

use syntax::diag::category;
use syntax::{Diagnostic, Span};

use crate::deps::{Dependencies, Node};
use crate::ir::{self, Callee, Expr, ExprKind as E, FnDef, FnRef, InstId, PatKind as P};
use crate::resolve::{ItemId, ItemKind, LocalId, Owner, Resolution};
use crate::ty::{GArg, Subst, Ty};
use crate::typeck::lookup::{Proof, Solver};
use crate::typeck::{AdtInfo, Typed};

/// A program ready to run.
pub struct Program {
    pub instances: Vec<Instance>,
    /// The value of each define whose value is not a fn literal.
    pub globals: HashMap<ItemId, Expr>,
    /// Every struct and enum, the built-in ones included.
    pub adts: HashMap<crate::ty::Adt, AdtInfo>,
    pub diagnostics: Vec<Diagnostic>,
}

/// One copy of a function's code, at one set of type arguments.
pub struct Instance {
    pub owner: Owner,
    pub targs: Vec<GArg>,
    pub def: Rc<FnDef>,
    /// Its node in the dependency graph.
    pub node: Node,
}

impl Program {
    pub fn instance(&self, id: InstId) -> &Instance {
        &self.instances[id.0 as usize]
    }

    /// The instance of a non-generic define's fn, such as main.
    pub fn define_fn(&self, item: ItemId) -> Option<InstId> {
        self.instances
            .iter()
            .position(|i| i.owner == Owner::Item(item) && i.targs.is_empty())
            .map(|i| InstId(i as u32))
    }
}

/// The deepest a type argument may nest before an instance is refused: a
/// generic function that calls itself at ever bigger types would need
/// infinitely many (`#no_growing_recursion`).
const MAX_DEPTH: usize = 40;

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Define(ItemId, Vec<GArg>),
    Entry(ItemId, usize, Vec<GArg>),
    Auto(ItemId, Vec<GArg>),
}

struct Mono<'t> {
    typed: &'t Typed,
    res: &'t Resolution,
    deps: &'t mut Dependencies,
    instances: Vec<Instance>,
    keys: HashMap<Key, InstId>,
    queue: Vec<(InstId, Rc<FnDef>, Subst)>,
    diags: Vec<Diagnostic>,
    /// For each let bound to a generic fn, the type arguments of each use,
    /// in the instance being built.
    generic_uses: HashMap<LocalId, Vec<Vec<GArg>>>,
}

/// Builds the program's instances from the typed IR. Call it only on a
/// program with no type errors.
pub fn monomorphize(typed: &Typed, res: &Resolution, deps: &mut Dependencies) -> Program {
    let mut m = Mono {
        typed,
        res,
        deps,
        instances: Vec::new(),
        keys: HashMap::new(),
        queue: Vec::new(),
        diags: Vec::new(),
        generic_uses: HashMap::new(),
    };
    let mut globals = HashMap::new();
    for (i, item) in res.items.iter().enumerate() {
        let id = ItemId(i as u32);
        let ItemKind::Define { is_fn } = item.kind else {
            continue;
        };
        let Some(value) = typed.define_values.get(&id) else {
            continue;
        };
        if is_fn {
            let generic = matches!(&value.kind, E::Closure(d) if !d.forall.is_empty());
            if !generic {
                m.define_instance(id, Vec::new(), value.span);
            }
        } else {
            let from = Node::Code(Owner::Item(id));
            let v = m.body(value, &Subst::new(), from);
            globals.insert(id, v);
        }
        m.drain();
    }
    Program {
        instances: m.instances,
        globals,
        adts: typed.adts.clone(),
        diagnostics: m.diags,
    }
}

impl Mono<'_> {
    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.diags
            .push(Diagnostic::error(category::TYPE, span, message));
    }

    fn drain(&mut self) {
        while let Some((id, template, s)) = self.queue.pop() {
            let node = self.instances[id.0 as usize].node;
            let targs = self.instances[id.0 as usize].targs.clone();
            let mut def = self.fn_def(&template, &s, node, true);
            if !targs.is_empty() {
                def.type_args = vec![targs];
            }
            self.instances[id.0 as usize].def = Rc::new(def);
        }
    }

    /// The instance for a key, made and queued the first time.
    /// `generic`: the code has parameters, so this copy gets a node of its
    /// own in the dependency graph.
    #[allow(clippy::too_many_arguments)]
    fn instance(
        &mut self,
        key: Key,
        generic: bool,
        owner: Owner,
        targs: Vec<GArg>,
        template: &Expr,
        s: Subst,
        span: Span,
    ) -> Option<InstId> {
        if let Some(&id) = self.keys.get(&key) {
            return Some(id);
        }
        if targs.iter().any(|a| depth(a) > MAX_DEPTH) {
            let name = self.res.item(owner_item(owner)).name.clone();
            self.error(
                span,
                format!("{name} calls itself at ever bigger types, which would need infinitely many copies"),
            );
            return None;
        }
        let E::Closure(def) = &template.kind else {
            return None;
        };
        let node = if !generic {
            Node::Code(owner)
        } else {
            self.deps.add_instance(owner)
        };
        let id = InstId(self.instances.len() as u32);
        self.instances.push(Instance {
            owner,
            targs,
            def: def.clone(),
            node,
        });
        self.keys.insert(key, id);
        self.queue.push((id, def.clone(), s));
        Some(id)
    }

    fn define_instance(&mut self, item: ItemId, targs: Vec<GArg>, span: Span) -> Option<InstId> {
        let template = self.typed.define_values.get(&item)?;
        let E::Closure(def) = &template.kind else {
            return None;
        };
        let s: Subst = def
            .forall
            .iter()
            .copied()
            .zip(targs.iter().cloned())
            .collect();
        self.instance(
            Key::Define(item, targs.clone()),
            !def.forall.is_empty(),
            Owner::Item(item),
            targs,
            template,
            s,
            span,
        )
    }

    /// The instance a method call runs: the entry of the impl lookup
    /// finds, or the trait's own body (`#impl_completeness`).
    fn method_instance(&mut self, method: ItemId, targs: Vec<GArg>, span: Span) -> Option<InstId> {
        let ItemKind::Method { trait_item, .. } = self.res.item(method).kind else {
            return None;
        };
        let tinfo = self.typed.traits.get(&trait_item)?;
        let mi = tinfo.methods.iter().position(|m| m.item == method)?;
        let n = tinfo.params.len();
        let goal = crate::ty::Goal {
            tr: crate::ty::TraitRef::Item(trait_item),
            args: targs[..n].to_vec(),
        };
        let solver = Solver {
            traits: &self.typed.traits,
            impls: &self.typed.impls,
            scope: &[],
        };
        let found = match solver.find(&goal) {
            Ok(f) => f,
            Err(_) => {
                let name = self.res.item(method).name.clone();
                self.error(span, format!("no impl runs {name} here"));
                return None;
            }
        };
        let Proof::Impl { index, subst } = found.proof else {
            return None;
        };
        let imp = &self.typed.impls[index];
        let own = targs[n..].to_vec();
        match imp.entries.get(&mi) {
            Some(&e) => {
                let template = self.typed.impl_entries.get(&(imp.item, e))?;
                let E::Closure(def) = &template.kind else {
                    return None;
                };
                let mut s = subst.clone();
                for (p, a) in def.forall.iter().zip(&own) {
                    s.insert(*p, a.clone());
                }
                let mut key_args: Vec<GArg> = imp
                    .forall
                    .iter()
                    .map(|p| s.get(p).cloned().unwrap_or(GArg::Ty(Ty::Error)))
                    .collect();
                key_args.extend(own);
                let owner = Owner::ImplEntry(imp.item, e);
                let generic = !imp.forall.is_empty() || !def.forall.is_empty();
                let targs_text = goal.args.clone();
                self.instance(
                    Key::Entry(imp.item, e, key_args),
                    generic,
                    owner,
                    targs_text,
                    template,
                    s,
                    span,
                )
            }
            None => {
                let template = self.typed.trait_bodies.get(&method)?;
                let E::Closure(def) = &template.kind else {
                    return None;
                };
                let mut s: Subst = tinfo
                    .params
                    .iter()
                    .copied()
                    .zip(targs.iter().cloned())
                    .collect();
                for (p, a) in def.forall.iter().zip(&own) {
                    s.insert(*p, a.clone());
                }
                self.instance(
                    Key::Auto(method, targs.clone()),
                    true,
                    Owner::TraitBody(method),
                    goal.args.clone(),
                    template,
                    s,
                    span,
                )
            }
        }
    }

    /// A function body with its parameters filled in. `top`: an
    /// instance's own body, whose generic lets get their instances here.
    fn fn_def(&mut self, d: &FnDef, s: &Subst, from: Node, top: bool) -> FnDef {
        let params = d
            .params
            .iter()
            .map(|p| ir::Param {
                local: p.local,
                name: p.name.clone(),
                ty: p.ty.subst(s),
                default: p.default.as_ref().map(|x| self.expr(x, s, from)),
            })
            .collect();
        let body = if top {
            self.body(&d.body, s, from)
        } else {
            self.expr(&d.body, s, from)
        };
        FnDef {
            path: d.path.clone(),
            self_local: d.self_local,
            params,
            output: d.output.subst(s),
            body,
            captures: d
                .captures
                .iter()
                .map(|c| ir::Capture {
                    local: c.local,
                    name: c.name.clone(),
                    ty: c.ty.subst(s),
                })
                .collect(),
            forall: Vec::new(),
            type_args: d
                .type_args
                .iter()
                .map(|g| g.iter().map(|a| a.subst(s)).collect())
                .collect(),
            recur: d.recur,
            span: d.span,
        }
    }

    /// A body, with the generic lets inside it given their instances.
    fn body(&mut self, e: &Expr, s: &Subst, from: Node) -> Expr {
        let saved = std::mem::take(&mut self.generic_uses);
        let mut out = self.expr(e, s, from);
        // a generic let's instances may use other generic lets: repeat
        // until every use has an instance
        for _ in 0..8 {
            let before: usize = self.generic_uses.values().map(Vec::len).sum();
            self.fill_generic(&mut out, s, from);
            let after: usize = self.generic_uses.values().map(Vec::len).sum();
            if before == after {
                break;
            }
        }
        self.generic_uses = saved;
        out
    }

    fn fill_generic(&mut self, e: &mut Expr, s: &Subst, from: Node) {
        if let E::Let {
            local: Some(l),
            value,
        } = &mut e.kind
            && let E::GenericClosure {
                template,
                instances,
            } = &mut value.kind
        {
            let uses = self.generic_uses.get(l).cloned().unwrap_or_default();
            let template = template.clone();
            let mut made = Vec::new();
            for targs in uses {
                let mut s2 = s.clone();
                for (p, a) in template.forall.iter().zip(&targs) {
                    s2.insert(*p, a.clone());
                }
                let mut d = self.fn_def(&template, &s2, from, false);
                d.type_args.push(targs);
                made.push(Rc::new(d));
            }
            *instances = made;
            return;
        }
        walk_mut(e, &mut |x| self.fill_generic(x, s, from));
    }

    fn fn_ref(&mut self, r: &FnRef, s: &Subst, from: Node, span: Span) -> FnRef {
        let sub = |v: &Vec<GArg>| v.iter().map(|a| a.subst(s)).collect::<Vec<_>>();
        match r {
            FnRef::Define { item, targs } => {
                let targs = sub(targs);
                match self.define_instance(*item, targs.clone(), span) {
                    Some(id) => {
                        let node = self.instances[id.0 as usize].node;
                        self.deps.add_use(from, node);
                        FnRef::Instance(id)
                    }
                    None => FnRef::Define { item: *item, targs },
                }
            }
            FnRef::Method { method, targs } => {
                let targs = sub(targs);
                match self.method_instance(*method, targs.clone(), span) {
                    Some(id) => {
                        let node = self.instances[id.0 as usize].node;
                        self.deps.add_use(from, node);
                        FnRef::Instance(id)
                    }
                    None => FnRef::Method {
                        method: *method,
                        targs,
                    },
                }
            }
            FnRef::Instance(id) => FnRef::Instance(*id),
            FnRef::Builtin { id, targs } => FnRef::Builtin {
                id: *id,
                targs: sub(targs),
            },
            FnRef::Ctor {
                adt,
                variant,
                targs,
            } => FnRef::Ctor {
                adt: *adt,
                variant: *variant,
                targs: sub(targs),
            },
            FnRef::Accessor { adt, access, targs } => FnRef::Accessor {
                adt: *adt,
                access: access.clone(),
                targs: sub(targs),
            },
            FnRef::ValueOf(v) => FnRef::ValueOf(v.subst(s)),
        }
    }

    fn expr(&mut self, e: &Expr, s: &Subst, from: Node) -> Expr {
        let ty = e.ty.subst(s);
        let span = e.span;
        let kind = match &e.kind {
            E::Lit(l) => E::Lit(l.clone()),
            E::Local(l) => E::Local(*l),
            E::Global(g) => E::Global(*g),
            E::Func(r) => E::Func(self.fn_ref(r, s, from, span)),
            E::Call(c) => {
                let callee = match &c.callee {
                    Callee::Fn(r) => Callee::Fn(self.fn_ref(r, s, from, span)),
                    Callee::Value(v) => Callee::Value(self.expr(v, s, from)),
                };
                let args: Vec<(usize, Expr)> = c
                    .args
                    .iter()
                    .map(|(i, a)| (*i, self.expr(a, s, from)))
                    .collect();
                let copy = c.copy.as_ref().map(|x| self.expr(x, s, from));
                // a constructor's defaults, at its type arguments
                let mut defaults = Vec::new();
                if let Callee::Fn(FnRef::Ctor {
                    adt,
                    variant,
                    targs,
                }) = &callee
                    && copy.is_none()
                    && let Some(info) = self.typed.adts.get(adt)
                {
                    let cs: Subst = info
                        .params
                        .iter()
                        .copied()
                        .zip(targs.iter().cloned())
                        .collect();
                    let fields = info.variants[variant.unwrap_or(0)].fields.clone();
                    for (i, f) in fields.iter().enumerate() {
                        if args.iter().any(|(k, _)| *k == i) {
                            continue;
                        }
                        if let Some(d) = &f.default {
                            defaults.push((i, self.expr(d, &cs, from)));
                        }
                    }
                }
                E::Call(Box::new(ir::Call {
                    callee,
                    args,
                    copy,
                    defaults,
                    arity: c.arity,
                }))
            }
            E::Do(items) => E::Do(items.iter().map(|x| self.expr(x, s, from)).collect()),
            E::Let { local, value } => E::Let {
                local: *local,
                value: Box::new(self.expr(value, s, from)),
            },
            E::If { cond, then, els } => E::If {
                cond: Box::new(self.expr(cond, s, from)),
                then: Box::new(self.expr(then, s, from)),
                els: Box::new(self.expr(els, s, from)),
            },
            E::Match { subject, arms } => E::Match {
                subject: Box::new(self.expr(subject, s, from)),
                arms: arms
                    .iter()
                    .map(|a| ir::Arm {
                        pat: self.pat(&a.pat, s, from),
                        guard: a.guard.as_ref().map(|g| self.expr(g, s, from)),
                        body: match &a.body {
                            ir::ArmBody::Value(v) => ir::ArmBody::Value(self.expr(v, s, from)),
                            ir::ArmBody::Ditto(k) => ir::ArmBody::Ditto(*k),
                        },
                    })
                    .collect(),
            },
            E::Loop(l) => E::Loop(Box::new(ir::Loop {
                recur: l.recur,
                params: l
                    .params
                    .iter()
                    .map(|p| ir::Param {
                        local: p.local,
                        name: p.name.clone(),
                        ty: p.ty.subst(s),
                        default: p.default.as_ref().map(|x| self.expr(x, s, from)),
                    })
                    .collect(),
                body: self.expr(&l.body, s, from),
            })),
            E::Recur { target, args, tail } => E::Recur {
                target: *target,
                args: args
                    .iter()
                    .map(|(i, a)| (*i, self.expr(a, s, from)))
                    .collect(),
                tail: *tail,
            },
            E::Closure(d) => E::Closure(Rc::new(self.fn_def(d, s, from, false))),
            E::GenericClosure { template, .. } => E::GenericClosure {
                template: template.clone(),
                instances: Vec::new(),
            },
            E::Instantiate { value, targs, .. } => {
                let targs: Vec<GArg> = targs.iter().map(|a| a.subst(s)).collect();
                let index = match &value.kind {
                    E::Local(l) => {
                        let uses = self.generic_uses.entry(*l).or_default();
                        match uses.iter().position(|u| *u == targs) {
                            Some(k) => k,
                            None => {
                                uses.push(targs.clone());
                                uses.len() - 1
                            }
                        }
                    }
                    _ => 0,
                };
                E::Instantiate {
                    value: Box::new(self.expr(value, s, from)),
                    targs,
                    index,
                }
            }
            E::Fancy { parts, params } => E::Fancy {
                parts: parts.clone(),
                params: params.clone(),
            },
            E::Field { value, access } => E::Field {
                value: Box::new(self.expr(value, s, from)),
                access: access.clone(),
            },
            E::ValueOf(v) => E::ValueOf(v.subst(s)),
            E::Error => E::Error,
        };
        Expr { kind, ty, span }
    }

    fn pat(&mut self, p: &ir::Pat, s: &Subst, from: Node) -> ir::Pat {
        let kind = match &p.kind {
            P::Wild => P::Wild,
            P::Bind(l) => P::Bind(*l),
            P::At(l, q) => P::At(*l, Box::new(self.pat(q, s, from))),
            P::Lit(l) => P::Lit(l.clone()),
            P::Eq { value, eq } => P::Eq {
                value: self.expr(value, s, from),
                eq: self.fn_ref(eq, s, from, p.span),
            },
            P::Ctor {
                adt,
                variant,
                fields,
            } => P::Ctor {
                adt: *adt,
                variant: *variant,
                fields: fields
                    .iter()
                    .map(|(i, q)| (*i, self.pat(q, s, from)))
                    .collect(),
            },
            P::List(items) => P::List(self.items(items, s, from)),
            P::Array(items) => P::Array(self.items(items, s, from)),
            P::Box(q) => P::Box(Box::new(self.pat(q, s, from))),
        };
        ir::Pat {
            kind,
            ty: p.ty.subst(s),
            span: p.span,
        }
    }

    fn items(&mut self, items: &[ir::ListPat], s: &Subst, from: Node) -> Vec<ir::ListPat> {
        items
            .iter()
            .map(|i| match i {
                ir::ListPat::Pat(q) => ir::ListPat::Pat(self.pat(q, s, from)),
                ir::ListPat::Rest => ir::ListPat::Rest,
            })
            .collect()
    }
}

fn owner_item(o: Owner) -> ItemId {
    match o {
        Owner::Item(i) | Owner::TraitBody(i) | Owner::ImplEntry(i, _) => i,
    }
}

fn depth(a: &GArg) -> usize {
    match a {
        GArg::Ty(t) => ty_depth(t),
        GArg::Val(_) => 1,
    }
}

fn ty_depth(t: &Ty) -> usize {
    match t {
        Ty::Adt(_, args) => 1 + args.iter().map(depth).max().unwrap_or(0),
        Ty::Fn(f) => {
            1 + f
                .params
                .iter()
                .chain(std::iter::once(&f.output))
                .map(ty_depth)
                .max()
                .unwrap_or(0)
        }
        _ => 1,
    }
}

/// Calls `f` on each expression directly inside `e`.
fn walk_mut(e: &mut Expr, f: &mut impl FnMut(&mut Expr)) {
    match &mut e.kind {
        E::Call(c) => {
            if let Callee::Value(v) = &mut c.callee {
                f(v);
            }
            for (_, a) in &mut c.args {
                f(a);
            }
            if let Some(x) = &mut c.copy {
                f(x);
            }
            for (_, d) in &mut c.defaults {
                f(d);
            }
        }
        E::Do(items) => items.iter_mut().for_each(f),
        E::Let { value, .. } => f(value),
        E::If { cond, then, els } => {
            f(cond);
            f(then);
            f(els);
        }
        E::Match { subject, arms } => {
            f(subject);
            for a in arms {
                if let Some(g) = &mut a.guard {
                    f(g);
                }
                if let ir::ArmBody::Value(v) = &mut a.body {
                    f(v);
                }
            }
        }
        E::Loop(l) => {
            for p in &mut l.params {
                if let Some(d) = &mut p.default {
                    f(d);
                }
            }
            f(&mut l.body);
        }
        E::Recur { args, .. } => {
            for (_, a) in args {
                f(a);
            }
        }
        E::Closure(d) => {
            let d = Rc::make_mut(d);
            for p in &mut d.params {
                if let Some(x) = &mut p.default {
                    f(x);
                }
            }
            f(&mut d.body);
        }
        E::Instantiate { value, .. } => f(value),
        E::Field { value, .. } => f(value),
        _ => {}
    }
}
