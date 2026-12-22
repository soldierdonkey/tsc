//! Monomorphization (`#monomorphization`): one copy of each generic
//! function for each set of type and value arguments it is used with,
//! starting from the defines and main. Every call of a generic define or a
//! trait method is bound to an instance, and every method to the impl
//! lookup finds for it (`#impl_lookup`), so the evaluator meets no type
//! parameter but those a captured generic fn's type declares itself
//! (`#generic_fn_text`).
//!
//! On the way, each instance tells the dependency pass what it uses: the
//! instances it calls, and the impl entry each method call runs
//! (`#method_dependencies`).
//!
//! Canonical text runs a program's own Canonical impls without a call of
//! them in the code: that of the value's type, or of any part it holds
//! (`#magic_per_part`). So for each form that takes canonical text,
//! monomorphization walks the parts of the type, makes an instance of every
//! such impl it finds ([`Program::canonical_impls`]), and tells the
//! dependency pass that the form uses it (`#text_dependencies`).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use syntax::diag::category;
use syntax::{Diagnostic, Span};

use crate::builtins::{BUILTINS, intrinsic};
use crate::deps::{Dependencies, Node};
use crate::ir::{self, Callee, Expr, ExprKind as E, FnDef, FnRef, InstId, PatKind as P, walk_mut};
use crate::resolve::{ItemId, ItemKind, LocalId, Owner, Resolution};
use crate::ty::{self, Adt, FnTy, GArg, Goal, Params, Subst, TraitRef, Ty, Val};
use crate::typeck::lookup::{Proof, Solver};
use crate::typeck::{AdtInfo, Typed};

/// A program ready to run.
pub struct Program {
    pub instances: Vec<Instance>,
    /// The value of each define whose value is not a fn literal.
    pub globals: HashMap<ItemId, Expr>,
    /// Every struct and enum, the built-in ones included.
    pub adts: HashMap<Adt, AdtInfo>,
    /// The names and kinds of the type parameters, for the type of a captured
    /// generic fn (`#generic_fn_text`).
    pub params: Params,
    /// How the bounds in such a type name each trait
    /// ([`crate::typeck::TraitInfo::path`]).
    pub trait_paths: HashMap<ItemId, String>,
    /// The instance of a program's own Canonical impl for each type whose
    /// canonical text can reach one (`#magic_per_part`). A type that is not
    /// here has a built-in impl or magic, which write the same form.
    pub canonical_impls: HashMap<Ty, InstId>,
    pub diagnostics: Vec<Diagnostic>,
}

/// One copy of a function's code, at one set of type arguments.
pub struct Instance {
    pub owner: Owner,
    /// Its type arguments, one group for each generic on its path: a
    /// method's trait, then the method (`#method_text`). A generic with none
    /// has no group.
    pub targs: Vec<Vec<GArg>>,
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

/// A place where canonical text is taken of a value of type `ty`.
#[derive(Clone, PartialEq, Eq, Hash)]
struct TextUse {
    /// The code that takes it.
    from: Node,
    ty: Ty,
    /// The type's own impl is not used, only those of its parts: canonical_of
    /// (`#canonical_of_magic`), or canonical at a type whose impl is
    /// built in.
    magic: bool,
    span: Span,
}

struct Mono<'t> {
    typed: &'t Typed,
    res: &'t Resolution,
    deps: &'t mut Dependencies,
    instances: Vec<Instance>,
    keys: HashMap<Key, InstId>,
    queue: Vec<(InstId, Rc<FnDef>, Subst)>,
    diags: Vec<Diagnostic>,
    /// For each let bound to a generic fn, the type arguments of each use met
    /// so far, in the code being built. It is taken out when the let gets its
    /// copies ([`Mono::fill_lets`]).
    generic_uses: HashMap<LocalId, Vec<Vec<GArg>>>,
    texts: Vec<TextUse>,
    /// The type of each fn literal that captures something, and its
    /// captures' types. A function's type does not say what it captured, but
    /// its text does (`#capture_text`).
    closures: Vec<(Ty, Vec<Ty>)>,
    canonical_impls: HashMap<Ty, InstId>,
    /// What lookup gave for each type: its program's own Canonical impl, or
    /// None.
    own_canonical: HashMap<Ty, Option<InstId>>,
    /// Whether each struct or enum whose parts a text needed holds itself at
    /// ever bigger types ([`Mono::holds_itself_bigger`]). One that does is
    /// reported when it is added.
    growing: HashMap<ItemId, bool>,
}

/// Builds the program's instances from the typed IR. Call it only on a
/// program with no type errors. `returned`: the hidden main of a doc example
/// with a `returns:`, whose last item is turned into canonical text after it
/// has run (`#returns_as_text`).
pub fn monomorphize(
    typed: &Typed,
    res: &Resolution,
    deps: &mut Dependencies,
    returned: Option<ItemId>,
) -> Program {
    let mut m = Mono {
        typed,
        res,
        deps,
        instances: Vec::new(),
        keys: HashMap::new(),
        queue: Vec::new(),
        diags: Vec::new(),
        generic_uses: HashMap::new(),
        texts: Vec::new(),
        closures: Vec::new(),
        canonical_impls: HashMap::new(),
        own_canonical: HashMap::new(),
        growing: HashMap::new(),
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
            if returned == Some(id) {
                let last = match &v.kind {
                    E::Do(items) => items.last(),
                    _ => Some(&v),
                };
                if let Some(e) = last {
                    m.takes_text(from, e.ty.clone(), false, e.span);
                }
            }
            globals.insert(id, v);
        }
        m.drain();
    }
    m.canonical_texts();
    Program {
        instances: m.instances,
        globals,
        adts: typed.adts.clone(),
        params: typed.params.clone(),
        trait_paths: typed
            .traits
            .iter()
            .map(|(id, t)| (*id, t.path.clone()))
            .collect(),
        canonical_impls: m.canonical_impls,
        diagnostics: m.diags,
    }
}

impl Mono<'_> {
    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.diags
            .push(Diagnostic::error(category::TYPE, span, message));
    }

    /// Impl lookup on concrete types, with no bounds in scope.
    fn solver(&self) -> Solver<'_> {
        Solver {
            traits: &self.typed.traits,
            impls: &self.typed.impls,
            scope: &[],
            canonical: self.res.prelude_item("Canonical"),
        }
    }

    fn drain(&mut self) {
        while let Some((id, template, s)) = self.queue.pop() {
            let node = self.instances[id.0 as usize].node;
            let targs = self.instances[id.0 as usize].targs.clone();
            let mut def = self.fn_def(&template, &s, node);
            self.fill_def(&mut def, &s, node);
            def.type_args = targs;
            self.instances[id.0 as usize].def = Rc::new(def);
        }
    }

    /// The instance for a key, made and queued the first time.
    /// `generic`: the code has parameters, so this copy gets a node of its
    /// own in the dependency graph. `targs`: a define's type arguments, or
    /// a trait's, then those of a method's own (`#method_forall`).
    #[allow(clippy::too_many_arguments)]
    fn instance(
        &mut self,
        key: Key,
        generic: bool,
        owner: Owner,
        targs: [&[GArg]; 2],
        template: &Expr,
        s: Subst,
        span: Span,
    ) -> Option<InstId> {
        if let Some(&id) = self.keys.get(&key) {
            return Some(id);
        }
        if targs
            .iter()
            .copied()
            .flatten()
            .any(|a| depth(a) > MAX_DEPTH)
        {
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
            targs: targs
                .iter()
                .filter(|g| !g.is_empty())
                .map(|g| g.to_vec())
                .collect(),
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
            [&targs, &[]],
            template,
            s,
            span,
        )
    }

    /// What a method call runs: the instance of the entry of the impl
    /// lookup finds, or of the trait's own body (`#impl_completeness`), or
    /// the operation of an intrinsic entry (`#intrinsic`), with the
    /// method's type arguments.
    fn method_instance(&mut self, method: ItemId, targs: Vec<GArg>, span: Span) -> Option<FnRef> {
        let ItemKind::Method { trait_item, .. } = self.res.item(method).kind else {
            return None;
        };
        let tinfo = self.typed.traits.get(&trait_item)?;
        let mi = tinfo.methods.iter().position(|m| m.item == method)?;
        let n = tinfo.params.len();
        let goal = Goal {
            tr: TraitRef::Item(trait_item),
            args: targs[..n].to_vec(),
        };
        let found = match self.solver().find(&goal) {
            Ok(f) => f,
            Err(_) => {
                let name = self.res.item(method).name.clone();
                self.error(span, format!("no impl runs {name} here"));
                return None;
            }
        };
        let (index, subst) = match found.proof {
            Proof::Impl { index, subst } => (index, subst),
            Proof::FnCanonical => {
                let id = intrinsic("canonical")?;
                return Some(FnRef::Builtin { id, targs, own: 0 });
            }
            Proof::Scope | Proof::Fact => return None,
        };
        let imp = &self.typed.impls[index];
        let own = targs[n..].to_vec();
        match imp.entries.get(&mi) {
            Some(&e) => {
                let template = self.typed.impl_entries.get(&(imp.item, e))?;
                if let E::Func(FnRef::Builtin { id, .. }) = &template.kind {
                    return Some(FnRef::Builtin {
                        id: *id,
                        targs,
                        own: own.len(),
                    });
                }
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
                key_args.extend(own.iter().cloned());
                let owner = Owner::ImplEntry(imp.item, e);
                let generic = !imp.forall.is_empty() || !def.forall.is_empty();
                self.instance(
                    Key::Entry(imp.item, e, key_args),
                    generic,
                    owner,
                    [&goal.args, &own],
                    template,
                    s,
                    span,
                )
                .map(FnRef::Instance)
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
                    [&goal.args, &own],
                    template,
                    s,
                    span,
                )
                .map(FnRef::Instance)
            }
        }
    }

    /// A fn literal with its parameters filled in. Its generic lets have no
    /// copies yet ([`Mono::fill_lets`]).
    fn fn_def(&mut self, d: &FnDef, s: &Subst, from: Node) -> FnDef {
        let params: Vec<ir::Param> = d
            .params
            .iter()
            .map(|p| ir::Param {
                local: p.local,
                name: p.name.clone(),
                ty: p.ty.subst(s),
                default: p.default.as_ref().map(|x| self.expr(x, s, from)),
            })
            .collect();
        let body = self.expr(&d.body, s, from);
        let output = d.output.subst(s);
        let captures = captures_at(d, s);
        let inputs = params.iter().map(|p| p.ty.clone()).collect();
        self.captures(&Ty::func(inputs, output.clone()), &captures);
        FnDef {
            path: d.path.clone(),
            self_local: d.self_local,
            params,
            output,
            body,
            captures,
            forall: Vec::new(),
            type_args: type_args_at(d, s),
            recur: d.recur,
            span: d.span,
        }
    }

    /// An expression that is no part of a fn's body, with its parameters
    /// filled in and its generic lets given their copies: a define's value,
    /// or the default of a field.
    fn body(&mut self, e: &Expr, s: &Subst, from: Node) -> Expr {
        let saved = std::mem::take(&mut self.generic_uses);
        let mut out = self.expr(e, s, from);
        self.fill_lets(&mut out, s, from);
        self.generic_uses = saved;
        out
    }

    /// Gives the generic lets of a fn its copies, as [`Mono::fill_lets`]
    /// does.
    fn fill_def(&mut self, d: &mut FnDef, s: &Subst, from: Node) {
        for p in &mut d.params {
            if let Some(x) = &mut p.default {
                self.fill_lets(x, s, from);
            }
        }
        self.fill_lets(&mut d.body, s, from);
    }

    /// Makes the copies of each generic let in `e`, one for each set of type
    /// arguments it is used with (`#monomorphization`). `s` fills in the
    /// parameters around it.
    ///
    /// A copy may use the lets before it, never one after it, so the items
    /// of a do are taken from the last to the first: every use of a let is
    /// then known when its copies are made. The lets inside a copy are used
    /// only there, so they get their copies, and lose their uses, before the
    /// next copy is made. Each copy is made once, and what is left to look
    /// at is always a part of the code before it, so this ends.
    fn fill_lets(&mut self, e: &mut Expr, s: &Subst, from: Node) {
        if let E::Do(items) = &mut e.kind {
            for x in items.iter_mut().rev() {
                self.fill_lets(x, s, from);
            }
            return;
        }
        if let E::Let {
            local: Some(l),
            value,
        } = &mut e.kind
            && let E::GenericClosure {
                template,
                instances,
            } = &mut value.kind
        {
            // none for a let in the default of a field, which has its copies
            // already
            for targs in self.generic_uses.remove(l).unwrap_or_default() {
                let mut s2 = s.clone();
                for (p, a) in template.forall.iter().zip(&targs) {
                    s2.insert(*p, a.clone());
                }
                let mut d = self.fn_def(template, &s2, from);
                self.fill_def(&mut d, &s2, from);
                d.type_args.push(targs);
                instances.push(Rc::new(d));
            }
            return;
        }
        walk_mut(e, &mut |x| self.fill_lets(x, s, from));
    }

    // ---- canonical text ----

    fn takes_text(&mut self, from: Node, ty: Ty, magic: bool, span: Span) {
        let u = TextUse {
            from,
            ty,
            magic,
            span,
        };
        if !self.texts.contains(&u) {
            self.texts.push(u);
        }
    }

    /// Records what a fn literal of type `ty` captures, for the text of a
    /// function of its type.
    fn captures(&mut self, ty: &Ty, captures: &[ir::Capture]) {
        if captures.is_empty() {
            return;
        }
        let closure = (ty.clone(), captures.iter().map(|c| c.ty.clone()).collect());
        if !self.closures.contains(&closure) {
            self.closures.push(closure);
        }
    }

    /// Makes the instance of each program's own Canonical impl that the
    /// recorded texts can run (`#text_dependencies`). An impl's body may take
    /// text itself, or write a closure, so it repeats until neither happens.
    fn canonical_texts(&mut self) {
        loop {
            self.drain();
            let found = |m: &Self| (m.instances.len(), m.texts.len(), m.closures.len());
            let before = found(self);
            for k in 0..self.texts.len() {
                self.text_use(k);
            }
            self.drain();
            if found(self) == before {
                return;
            }
        }
    }

    /// Walks the parts of the type a text is taken of, down to those a
    /// program's own impl writes (`#magic_per_part`).
    fn text_use(&mut self, k: usize) {
        let u = self.texts[k].clone();
        let mut todo = if u.magic {
            self.finite_parts(&u.ty, u.span)
        } else {
            vec![u.ty]
        };
        let mut seen: HashSet<Ty> = HashSet::new();
        while let Some(t) = todo.pop() {
            if seen.contains(&t) {
                continue;
            }
            match self.own_canonical(&t, u.span) {
                Some(id) => {
                    let node = self.instances[id.0 as usize].node;
                    self.deps.add_use(u.from, node);
                }
                None => todo.extend(self.finite_parts(&t, u.span)),
            }
            seen.insert(t);
        }
    }

    /// The parts of a type, as [`Mono::text_parts`] gives them, but none for
    /// a struct or enum that breaks `#recursive_groups`: its parts may
    /// never end. It is reported the first time. Every other type has
    /// finitely many parts, however deep, so the walk needs no limit.
    fn finite_parts(&mut self, t: &Ty, span: Span) -> Vec<Ty> {
        if let Ty::Adt(Adt::Item(item), _) = t {
            let grows = match self.growing.get(item) {
                Some(&known) => known,
                None => {
                    let grows = self.holds_itself_bigger(*item);
                    self.growing.insert(*item, grows);
                    if grows {
                        let name = self.res.item(*item).name.clone();
                        self.error(
                            span,
                            format!("{name} holds itself at ever bigger types, which would need infinitely many copies"),
                        );
                    }
                    grows
                }
            };
            if grows {
                return Vec::new();
            }
        }
        self.text_parts(t)
    }

    /// Whether a struct or enum is on a cycle that `#recursive_groups`
    /// refuses: in the graph of type parameters, a way from one of its
    /// parameters back to it, through at least one expanding edge.
    fn holds_itself_bigger(&self, item: ItemId) -> bool {
        let Some(info) = self.typed.adts.get(&Adt::Item(item)) else {
            return false;
        };
        (0..info.params.len()).any(|i| {
            // a parameter, and whether an edge on the way to it expands
            let mut todo = vec![(item, i, false)];
            let mut seen = HashSet::new();
            while let Some((from, k, expands)) = todo.pop() {
                for (to, j, nested) in self.parameter_edges(from, k) {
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
    fn parameter_edges(&self, item: ItemId, k: usize) -> Vec<(ItemId, usize, bool)> {
        let mut edges = Vec::new();
        let Some(info) = self.typed.adts.get(&Adt::Item(item)) else {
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
                        let plain = matches!(a, GArg::Ty(Ty::Param(_)) | GArg::Val(Val::Param(_)));
                        edges.push((*to, j, !plain));
                    }
                }
            });
        }
        edges
    }

    /// The instance of the program's own Canonical impl for a type, if it
    /// has one. A generic impl whose bounds do not hold for this type is not
    /// one, so the type uses magic, as a container whose type arguments lack
    /// impls does (`#builtin_canonical_impls`).
    fn own_canonical(&mut self, t: &Ty, span: Span) -> Option<InstId> {
        if let Some(&known) = self.own_canonical.get(t) {
            return known;
        }
        let tr = self.res.prelude_item("Canonical")?;
        let method = self.res.prelude_item("canonical")?;
        let targs = vec![GArg::Ty(t.clone())];
        let goal = Goal {
            tr: TraitRef::Item(tr),
            args: targs.clone(),
        };
        let own = match self.solver().find(&goal) {
            Ok(_) => match self.method_instance(method, targs, span) {
                Some(FnRef::Instance(id)) => Some(id),
                _ => None, // built in
            },
            Err(_) => None,
        };
        self.own_canonical.insert(t.clone(), own);
        if let Some(id) = own {
            self.canonical_impls.insert(t.clone(), id);
        }
        own
    }

    /// The types of the parts that magic, or a built-in impl, writes for a
    /// value of a type.
    fn text_parts(&self, t: &Ty) -> Vec<Ty> {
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
                let Some(info) = self.typed.adts.get(adt) else {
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
            // #capture_text, #generic_fn_text: what any closure of this type
            // captured. A trait's method may have optional parameters, and a
            // fn literal's type never says so (#function_types_no_defaults)
            Ty::Fn(f) => {
                let f = Ty::Fn(Box::new(FnTy {
                    optional: 0,
                    ..(**f).clone()
                }));
                self.closures
                    .iter()
                    .filter(|(c, _)| ty::same(c, &f))
                    .flat_map(|(_, captures)| captures.iter().cloned())
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// Records the canonical text that a call or a use of a built-in takes.
    fn text_of_builtin(&mut self, r: &FnRef, from: Node, span: Span) {
        let FnRef::Builtin { id, targs, .. } = r else {
            return;
        };
        let magic = match BUILTINS[id.0 as usize].name {
            "debug" | "assert_eq" => false,
            "canonical" | "canonical_of" => true,
            _ => return,
        };
        if let Some(GArg::Ty(t)) = targs.first() {
            self.takes_text(from, t.clone(), magic, span);
        }
    }

    fn fn_ref(&mut self, r: &FnRef, s: &Subst, from: Node, span: Span) -> FnRef {
        let r = self.bind(r, s, from, span);
        self.text_of_builtin(&r, from, span);
        r
    }

    /// A function with its type arguments filled in, bound to the instance
    /// it runs.
    fn bind(&mut self, r: &FnRef, s: &Subst, from: Node, span: Span) -> FnRef {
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
                    Some(FnRef::Instance(id)) => {
                        let node = self.instances[id.0 as usize].node;
                        self.deps.add_use(from, node);
                        if self.res.prelude_item("canonical") == Some(*method)
                            && let Some(GArg::Ty(t)) = targs.first()
                        {
                            self.canonical_impls.insert(t.clone(), id);
                        }
                        FnRef::Instance(id)
                    }
                    Some(other) => other,
                    None => FnRef::Method {
                        method: *method,
                        targs,
                    },
                }
            }
            FnRef::Instance(id) => FnRef::Instance(*id),
            FnRef::Builtin { id, targs, own } => FnRef::Builtin {
                id: *id,
                targs: sub(targs),
                own: *own,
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
                            // it sees only the fields before it, so it uses
                            // no generic let of the code around the call
                            defaults.push((i, self.body(d, &cs, from)));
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
            E::Closure(d) => E::Closure(Rc::new(self.fn_def(d, s, from))),
            E::GenericClosure { template, .. } => {
                let captures = captures_at(template, s);
                self.captures(&ty, &captures);
                E::GenericClosure {
                    template: if s.is_empty() {
                        template.clone()
                    } else {
                        Rc::new(FnDef {
                            captures,
                            type_args: type_args_at(template, s),
                            ..(**template).clone()
                        })
                    },
                    instances: Vec::new(),
                }
            }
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

/// What a fn literal captures, with the parameters around it filled in.
fn captures_at(d: &FnDef, s: &Subst) -> Vec<ir::Capture> {
    d.captures
        .iter()
        .map(|c| ir::Capture {
            local: c.local,
            name: c.name.clone(),
            ty: c.ty.subst(s),
        })
        .collect()
}

/// The type arguments on a fn literal's path, with the parameters around it
/// filled in.
fn type_args_at(d: &FnDef, s: &Subst) -> Vec<Vec<GArg>> {
    d.type_args
        .iter()
        .map(|g| g.iter().map(|a| a.subst(s)).collect())
        .collect()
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
