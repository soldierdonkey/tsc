//! Monomorphization (`#monomorphization`): one copy of each generic
//! function for each set of type and value arguments it is used with,
//! starting from the defines and main. Every call of a generic define or a
//! trait method is bound to an instance, and every method to the impl
//! lookup finds for it (`#impl_lookup`), so the evaluator meets no type
//! parameter but those a captured generic fn's type declares itself
//! (`#generic_fn_text`). A generic fn literal that a let is bound to, or that
//! is called or used as a value where it is written, gets its copies where it
//! is, beside its captures. A generic fn's own name counts as its define, its
//! method, its let or that use: a use of it is bound to a copy in the same way
//! (`#fn_name_per_call`). The default of a field is copied like a generic
//! function, once for each set of its type's arguments that a constructor call
//! fills it in at, and that call is bound to the copy.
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
//!
//! No generic fn grows by the calls in its generic code: the growth graph
//! has checked that ([`crate::growth`]). Which impl a call runs may be known
//! only in a copy, though, so growth through such a call
//! (`#no_growing_recursion`) is found here, by a limit on how often the
//! copies of one method ask for each other at ever bigger types.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use syntax::diag::category;
use syntax::token::NumType;
use syntax::{Diagnostic, Span};

use crate::builtins::{self, BUILTINS, BuiltinId};
use crate::deps::{Dependencies, Node};
use crate::growth::{self, Graph, Key, MethodCode};
use crate::ir::{
    self, Access, Callee, Expr, ExprKind as E, FnDef, FnRef, InstId, PatKind as P, RecurId,
    walk_mut,
};
use crate::resolve::{ItemId, ItemKind, LocalId, Owner, Resolution};
use crate::ty::{self, Adt, FnTy, GArg, Goal, ParamId, Params, Subst, TraitRef, Ty, Val};
use crate::typeck::lookup::Solver;
use crate::typeck::{AdtInfo, Typed, accessor_ty, ctor_ty};

/// A program ready to run.
pub struct Program {
    pub instances: Vec<Instance>,
    /// The value of each define whose value is not a fn literal.
    pub globals: HashMap<ItemId, Expr>,
    /// Every struct and enum, the built-in ones included.
    pub adts: HashMap<Adt, AdtInfo>,
    /// The names of the type and value parameters, for the types in canonical
    /// text (`#generic_fn_text`, `#text_describes_value`).
    pub params: Params,
    /// How the bounds in such a type name each trait
    /// ([`crate::typeck::TraitInfo::path`]).
    pub trait_paths: HashMap<ItemId, String>,
    /// The instance of a program's own Canonical impl for each type whose
    /// canonical text can reach one (`#magic_per_part`). A type that is not
    /// here has a built-in impl or magic, which write the same form.
    pub canonical_impls: HashMap<Ty, InstId>,
    /// The type of each built-in function and intrinsic method, as a generic
    /// function, for the text of one used as a value
    /// (`#builtin_function_text`, `#method_text`).
    pub builtin_types: HashMap<BuiltinId, FnTy>,
    pub diagnostics: Vec<Diagnostic>,
}

/// One copy of a function's code, or of a field's default, at one set of type
/// arguments.
pub struct Instance {
    /// The struct or enum, for a field's default.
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

    /// The type of a function known where it was written. The type parameters
    /// inside it have the names that its own fn literal gives them, or its
    /// declaration if it has no literal, which its text has too
    /// (`#text_describes_value`). None if it is not bound to an instance.
    pub fn type_of(&self, r: &FnRef) -> Option<Ty> {
        Some(match r {
            FnRef::Instance(id) => self.instance(*id).def.ty(),
            FnRef::Builtin { id, targs, .. } => self.builtin_types.get(id)?.filled(targs),
            FnRef::Ctor {
                adt,
                variant,
                targs,
            } => {
                let info = self.adts.get(adt)?;
                ctor_ty(info, variant.unwrap_or(0)).filled(targs)
            }
            FnRef::Accessor { adt, access, targs } => {
                let info = self.adts.get(adt)?;
                let fields = &info.variants[0].fields;
                let field = match access {
                    Access::Field(i) => fields[*i].ty.clone(),
                    // the names are the first variant's (AdtInfo::shared_field)
                    Access::Shared(idx) => fields[idx[0]].ty.clone(),
                    Access::ListIndex(_) | Access::ArrayIndex(_) => return None,
                };
                accessor_ty(info, field).filled(targs)
            }
            // #value_of: it takes nothing, and gives a value of N's kind
            FnRef::ValueOf(v) => {
                let v = v.normalize().unwrap_or_else(|_| v.clone());
                let output = match v {
                    Val::Bool(_) => Ty::Bool,
                    _ => Ty::Num(NumType::Usize),
                };
                Ty::func(Vec::new(), output)
            }
            FnRef::Define { .. } | FnRef::Method { .. } => return None,
        })
    }
}

/// The type of each built-in function, and of the prelude's method for each
/// intrinsic operation, whose type arguments are the trait's, then the
/// method's own, as [`FnRef::Builtin`] has them.
fn builtin_types(typed: &Typed, res: &Resolution) -> HashMap<BuiltinId, FnTy> {
    let mut types = typed.builtin_sigs.clone();
    for b in BUILTINS {
        // panic_kind has no method, and is never a value (#panic_kind)
        if let Some(id) = builtins::intrinsic(b.name)
            && let Some(item) = res.prelude_item(b.name)
            && let ItemKind::Method { trait_item, .. } = res.item(item).kind
            && let Some(t) = typed.traits.get(&trait_item)
            && let Some(m) = t.methods.iter().find(|m| m.item == item)
        {
            types.insert(id, m.ty.clone());
        }
    }
    types
}

/// How often the copies of one method may ask for each other, each at bigger
/// types than the one before, until it counts as growth without end
/// (`#no_growing_recursion`). Only copies that the growth graph has no call
/// for count ([`crate::growth`]); the others are finitely many.
const MAX_STEPS: u32 = 64;

/// The most parts the type arguments of such a copy may have, once they
/// have grown. Types that double at each step get here first.
const MAX_PARTS: u64 = 4096;

/// How a copy came to be made.
struct Made {
    /// The copy whose code asked for it; None for a define's value.
    by: Option<InstId>,
    /// Where it was asked for.
    span: Span,
    /// How big its type arguments are ([`weight`]).
    weight: u64,
    /// How many copies of the same code, each bigger than the one before,
    /// led to it, by the calls the growth graph does not have.
    steps: u32,
}

/// A place where canonical text is taken of a value of type `ty`.
#[derive(Clone)]
struct TextUse {
    /// The code that takes it.
    from: Node,
    ty: Ty,
    /// The type's own impl is not used, only those of its parts: canonical_of
    /// (`#canonical_of_magic`), or canonical at a type whose impl is
    /// built in.
    magic: bool,
    span: Span,
    /// The copy whose code takes it.
    by: Option<InstId>,
    /// The copies of Canonical impls that the growth graph has a call for
    /// here. None: all of them, since the type holds no parameter where it is
    /// written.
    known: Option<Vec<Key>>,
}

/// What a fn literal captured. A function's type does not say it, but its
/// text does (`#capture_text`).
struct Closure {
    ty: Ty,
    captures: Vec<Ty>,
    /// The copy that makes the function.
    by: Option<InstId>,
}

/// A part of a value whose canonical text is taken.
struct Part {
    ty: Ty,
    /// The copy that the part comes from: the one that takes the text, or the
    /// one that made the function that captured it.
    by: Option<InstId>,
    captured: bool,
}

struct Mono<'t> {
    typed: &'t Typed,
    res: &'t Resolution,
    graph: &'t Graph,
    deps: &'t mut Dependencies,
    instances: Vec<Instance>,
    /// How each instance came to be made.
    made: Vec<Made>,
    /// The copy whose code is being built, or whose text is being walked.
    by: Option<InstId>,
    /// A copy was refused, so no more are made.
    stopped: bool,
    keys: HashMap<Key, InstId>,
    queue: Vec<(InstId, Rc<FnDef>, Subst)>,
    diags: Vec<Diagnostic>,
    /// For each generic fn literal that has its copies where it is, the type
    /// arguments of each use met so far, in the code being built: by the let's
    /// name, by the fn's own, or by the call where it is written. It is taken
    /// out once the literal has its copies ([`Mono::fill_copies`]).
    generic_uses: HashMap<RecurId, Vec<Vec<GArg>>>,
    /// The code of each generic fn with a name of its own that is a define's
    /// value, an impl's entry or a trait's own body, by that name.
    own_fns: HashMap<LocalId, Owner>,
    /// The generic fn literal, among those in `generic_uses`, that each name
    /// stands for: a let's, or the fn's own. A literal is met before any use
    /// of a name of it. Its `recur` tells it apart, since it may have no name.
    literals: HashMap<LocalId, RecurId>,
    texts: Vec<TextUse>,
    /// Each fn literal that captures something, once for each type and
    /// captures' types.
    closures: Vec<Closure>,
    canonical_impls: HashMap<Ty, InstId>,
    /// What lookup gave for each type: its program's own Canonical impl, or
    /// None.
    own_canonical: HashMap<Ty, Option<InstId>>,
    /// For each struct or enum whose parts a text needed: if it holds itself
    /// at ever bigger types ([`growth::holds_itself_bigger`]), the first such
    /// text.
    growing: HashMap<ItemId, Option<usize>>,
}

/// Builds the program's instances from the typed IR. Call it only on a
/// program with no type errors, and with no growth in `graph`, its growth
/// graph. `returned`: the hidden main of a doc example with a `returns:`,
/// whose last item is turned into canonical text after it has run
/// (`#returns_as_text`).
pub fn monomorphize(
    typed: &Typed,
    res: &Resolution,
    graph: &Graph,
    deps: &mut Dependencies,
    returned: Option<ItemId>,
) -> Program {
    let mut m = Mono {
        typed,
        res,
        graph,
        deps,
        instances: Vec::new(),
        made: Vec::new(),
        by: None,
        stopped: false,
        keys: HashMap::new(),
        queue: Vec::new(),
        diags: Vec::new(),
        generic_uses: HashMap::new(),
        own_fns: own_fns(typed),
        literals: HashMap::new(),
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
        m.by = None;
        if is_fn {
            let generic = matches!(&value.kind, E::Closure(d) if !d.forall.is_empty());
            if !generic {
                m.define_instance(id, Vec::new(), value.span);
            }
        } else {
            let from = Node::Code(Owner::Item(id));
            let v = m.value(value, from);
            if returned == Some(id) {
                let last = match &v.kind {
                    E::Do(items) => items.last(),
                    _ => Some(&v),
                };
                if let Some(e) = last {
                    // a define's value is not generic, so its type is whole
                    m.takes_text(from, e.ty.clone(), false, e.span, None);
                }
            }
            globals.insert(id, v);
        }
        m.drain();
        if m.stopped {
            break;
        }
    }
    m.canonical_texts();
    m.report_growing();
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
        builtin_types: builtin_types(typed, res),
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
            copy: true,
        }
    }

    /// Builds the code of each copy asked for, the last one first, so that a
    /// chain of copies that grows is followed to its limit before the copies
    /// beside it are made.
    fn drain(&mut self) {
        while let Some((id, template, s)) = self.queue.pop() {
            self.by = Some(id);
            let node = self.instances[id.0 as usize].node;
            let targs = self.instances[id.0 as usize].targs.clone();
            let mut def = self.fn_def(&template, &s, node);
            self.fill_def(&mut def, &s, node);
            def.type_args = targs;
            self.instances[id.0 as usize].def = Rc::new(def);
            if self.stopped {
                self.queue.clear();
            }
        }
    }

    /// The instance for a key, made and queued the first time.
    /// `generic`: the code has parameters, so this copy gets a node of its
    /// own in the dependency graph. `targs`: the type arguments of a define,
    /// or of the struct or enum of a field, or a trait's, then those of a
    /// method's own (`#method_forall`).
    /// `known`: whether the growth graph has the call that asks for a key.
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
        known: &dyn Fn(&Key) -> bool,
    ) -> Option<InstId> {
        if let Some(&id) = self.keys.get(&key) {
            return Some(id);
        }
        if self.stopped {
            return None;
        }
        let args = || targs.iter().copied().flatten();
        let weight = args().fold(0u64, |n, a| n.saturating_add(weight(a)));
        let steps = if known(&key) {
            0
        } else {
            self.steps(owner, weight)
        };
        if steps > MAX_STEPS || (steps > 0 && args().map(parts).sum::<u64>() > MAX_PARTS) {
            self.stopped = true;
            let name = growth::code_name(self.typed, self.res, owner);
            let span = self.grew_at(weight, span);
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
        self.made.push(Made {
            by: self.by,
            span,
            weight,
            steps,
        });
        self.keys.insert(key, id);
        self.queue.push((id, def.clone(), s));
        Some(id)
    }

    /// The copy asked for and those that led to it, the last first.
    fn askers(&self) -> impl Iterator<Item = InstId> {
        std::iter::successors(self.by, |id| self.made[id.0 as usize].by)
    }

    /// How many copies of `owner`, each bigger than the one before, led to
    /// one of this weight.
    ///
    /// In theory, the limit on it ends every chain of copies that has no end.
    /// The calls the growth graph has make only finitely many copies from one,
    /// so such a chain has infinitely many copies that other calls asked for,
    /// and infinitely many of those have one code. Only finitely many of them
    /// have the same weight, so ever longer rising runs of them are on the
    /// chain.
    ///
    /// In practice, a run may rise too slowly to get to the limit. The types of
    /// a binary counter written in types get one part bigger only once the
    /// number of copies has doubled, so 64 steps take about 2^64 copies.
    /// Nothing stops such a program.
    fn steps(&self, owner: Owner, weight: u64) -> u32 {
        self.askers()
            .filter(|id| self.instances[id.0 as usize].owner == owner)
            .map(|id| &self.made[id.0 as usize])
            .filter(|m| m.weight < weight)
            .map(|m| m.steps + 1)
            .max()
            .unwrap_or(0)
    }

    /// The call that made the types bigger, for a copy of this weight asked
    /// for at `span`: on the way up from it, the first one in code that is
    /// smaller itself, and not in the prelude. One in a generic fn literal that
    /// has its copies where it is counts as a call of the copy around it.
    fn grew_at(&self, weight: u64, span: Span) -> Span {
        let mut at = span;
        for id in self.askers() {
            let made = &self.made[id.0 as usize];
            let item = self
                .res
                .item(owner_item(self.instances[id.0 as usize].owner));
            if made.weight < weight && Some(item.module) != self.res.prelude {
                break;
            }
            at = made.span;
        }
        at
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
            // a define is known where it is called
            &|_| true,
        )
    }

    /// The instance of a field's default, at its type's arguments. None if it
    /// has no default, or if no more copies are made. Each copy has a node of
    /// its own in the dependency graph, even if the type has no parameters: a
    /// method that a default calls counts only for the code that fills that
    /// default in (`#method_dependencies`).
    fn default_instance(
        &mut self,
        adt: Adt,
        variant: usize,
        field: usize,
        targs: &[GArg],
        span: Span,
    ) -> Option<InstId> {
        let typed = self.typed;
        // no built-in type has a default
        let Adt::Item(item) = adt else {
            return None;
        };
        let info = typed.adts.get(&adt)?;
        let template = info.variants[variant].fields[field].default.as_ref()?;
        let params = info.params.iter().copied();
        self.instance(
            Key::Default(adt, variant, field, targs.to_vec()),
            true,
            Owner::Item(item),
            [targs, &[]],
            template,
            params.zip(targs.iter().cloned()).collect(),
            span,
            // the growth graph has every default that a call fills in
            &|_| true,
        )
    }

    /// What the own name of a generic fn runs, given type arguments
    /// (`#fn_name_per_call`): the instance of its define or its method at
    /// them, with the impl's or the trait's parameters as they are here. It is
    /// this very fn (`#fn_name_binding`), so a method needs no lookup.
    fn own_instance(
        &mut self,
        owner: Owner,
        targs: Vec<GArg>,
        s: &Subst,
        span: Span,
    ) -> Option<InstId> {
        let typed = self.typed;
        // the parameters around the fn, and the trait's type arguments
        let (outer, of_trait): (&[ParamId], Vec<GArg>) = match owner {
            Owner::Item(item) => return self.define_instance(item, targs, span),
            Owner::TraitBody(method) => {
                let ItemKind::Method { trait_item, .. } = self.res.item(method).kind else {
                    return None;
                };
                let params = &typed.traits.get(&trait_item)?.params;
                let args = params.iter().filter_map(|p| s.get(p).cloned()).collect();
                (params, args)
            }
            Owner::ImplEntry(item, _) => {
                let imp = typed.impls.iter().find(|imp| imp.item == item)?;
                let args = imp.header.args.iter().map(|a| a.subst(s)).collect();
                (&imp.forall, args)
            }
        };
        // s may also fill in those of a generic fn literal around the use
        let subst = outer.iter().filter_map(|p| Some((*p, s.get(p)?.clone())));
        let MethodCode::Fn {
            key,
            owner,
            template,
            subst,
            ..
        } = growth::method_fn(typed, owner, outer, subst.collect(), &targs)?
        else {
            return None;
        };
        self.instance(
            key,
            true,
            owner,
            [&of_trait, &targs],
            template,
            subst,
            span,
            // the growth graph has every use of an own name
            &|_| true,
        )
    }

    /// What a method call runs: the instance of the entry of the impl
    /// lookup finds, or of the trait's own body (`#impl_completeness`), or
    /// the operation of an intrinsic entry (`#intrinsic`), with the
    /// method's type arguments. `known`: as [`Mono::instance`] takes it.
    fn method_instance(
        &mut self,
        method: ItemId,
        targs: Vec<GArg>,
        span: Span,
        known: &dyn Fn(&Key) -> bool,
    ) -> Option<FnRef> {
        let code = growth::method_code(self.typed, self.res, &self.solver(), method, &targs)?;
        // how many of them are the trait's
        let ItemKind::Method { trait_item, .. } = self.res.item(method).kind else {
            return None;
        };
        let n = self.typed.traits.get(&trait_item)?.params.len();
        match code {
            MethodCode::Builtin(id) => {
                let own = targs.len() - n;
                Some(FnRef::Builtin { id, targs, own })
            }
            MethodCode::Fn {
                key,
                owner,
                template,
                params,
                subst,
            } => self
                .instance(
                    key,
                    matches!(owner, Owner::TraitBody(_)) || !params.is_empty(),
                    owner,
                    [&targs[..n], &targs[n..]],
                    template,
                    subst,
                    span,
                    known,
                )
                .map(FnRef::Instance),
            MethodCode::Bound => None,
            MethodCode::NoImpl => {
                let name = self.res.item(method).name.clone();
                self.error(span, format!("no impl runs {name} here"));
                None
            }
        }
    }

    /// A fn literal with its parameters filled in. The generic fn literals in
    /// it have no copies yet ([`Mono::fill_copies`]).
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
        let def = FnDef {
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
        };
        self.captures(&def.ty(), &def.captures);
        def
    }

    /// The value of a define that is no fn literal, with the generic fn
    /// literals in it given their copies.
    fn value(&mut self, e: &Expr, from: Node) -> Expr {
        let s = Subst::new();
        let mut out = self.expr(e, &s, from);
        self.fill_copies(&mut out, &s, from);
        out
    }

    /// Gives the generic fn literals in a fn their copies, as
    /// [`Mono::fill_copies`] does.
    fn fill_def(&mut self, d: &mut FnDef, s: &Subst, from: Node) {
        for p in &mut d.params {
            if let Some(x) = &mut p.default {
                self.fill_copies(x, s, from);
            }
        }
        self.fill_copies(&mut d.body, s, from);
    }

    /// Makes the copies of each generic fn literal in `e` that a let is bound
    /// to or that is used where it is written, one for each set of type
    /// arguments it is used with (`#monomorphization`). `s` fills in the
    /// parameters around it.
    ///
    /// A copy may use the lets before it, never one after it, so the items
    /// of a do are taken from the last to the first: every use of a let
    /// outside its own fn is then known when its copies are made. For a
    /// literal used where it is written, that use is the only one. A copy
    /// may use the literal itself, by the fn's own name, so its uses are added
    /// to while its copies are made. The literals inside a copy are used only
    /// there, so they get their copies, and lose their uses, before the next
    /// copy is made.
    ///
    /// Each copy is made once, and a literal's copies ask for finitely many
    /// more, since the growth graph has every use of a literal. What is left
    /// to look at is otherwise a part of the code before it, so this ends.
    fn fill_copies(&mut self, e: &mut Expr, s: &Subst, from: Node) {
        if let E::Do(items) = &mut e.kind {
            for x in items.iter_mut().rev() {
                self.fill_copies(x, s, from);
            }
            return;
        }
        if let E::GenericClosure {
            template,
            instances,
        } = &mut e.kind
        {
            let literal = template.recur;
            // none for one that nothing uses
            let mut k = 0;
            while let Some(targs) = self
                .generic_uses
                .get(&literal)
                .and_then(|u| u.get(k))
                .cloned()
            {
                k += 1;
                let mut s2 = s.clone();
                for (p, a) in template.forall.iter().zip(&targs) {
                    s2.insert(*p, a.clone());
                }
                let mut d = self.fn_def(template, &s2, from);
                self.fill_def(&mut d, &s2, from);
                d.type_args.push(targs);
                instances.push(Rc::new(d));
            }
            self.generic_uses.remove(&literal);
            return;
        }
        walk_mut(e, &mut |x| self.fill_copies(x, s, from));
    }

    // ---- canonical text ----

    fn takes_text(&mut self, from: Node, ty: Ty, magic: bool, span: Span, known: Option<Vec<Key>>) {
        let same = |u: &TextUse| u.span == span && u.from == from && u.magic == magic && u.ty == ty;
        if !self.texts.iter().any(same) {
            self.texts.push(TextUse {
                from,
                ty,
                magic,
                span,
                by: self.by,
                known,
            });
        }
    }

    /// Records what a fn literal of type `ty` captures, for the text of a
    /// function of its type.
    fn captures(&mut self, ty: &Ty, captures: &[ir::Capture]) {
        if captures.is_empty() {
            return;
        }
        let captures: Vec<Ty> = captures.iter().map(|c| c.ty.clone()).collect();
        let same = |c: &Closure| c.ty == *ty && c.captures == captures;
        if !self.closures.iter().any(same) {
            self.closures.push(Closure {
                ty: ty.clone(),
                captures,
                by: self.by,
            });
        }
    }

    /// Makes the instance of each program's own Canonical impl that the
    /// recorded texts can run (`#text_dependencies`). An impl's body may take
    /// text itself, so its texts are walked too. It may also make a function
    /// that captures something, which the text of any function of its type
    /// then writes, so every text is walked again.
    ///
    /// Each time, the last text comes first, and a copy is built before the
    /// next one is asked for: a chain of copies that grows is followed to
    /// its limit before the copies beside it are made.
    fn canonical_texts(&mut self) {
        let mut todo: Vec<usize> = Vec::new();
        let (mut texts, mut closures) = (0, 0);
        loop {
            self.drain();
            if self.stopped {
                return;
            }
            if self.closures.len() > closures {
                closures = self.closures.len();
                todo = (0..self.texts.len()).collect();
            } else {
                todo.extend(texts..self.texts.len());
            }
            texts = self.texts.len();
            let Some(k) = todo.pop() else {
                return;
            };
            if !self.text_use(k) {
                todo.push(k);
            }
        }
    }

    /// Walks the parts of the type a text is taken of, down to those a
    /// program's own impl writes (`#magic_per_part`). Stops at the first copy
    /// it makes, and says whether it came to the end.
    fn text_use(&mut self, k: usize) -> bool {
        let u = self.texts[k].clone();
        let whole = Part {
            ty: u.ty,
            by: u.by,
            captured: false,
        };
        let mut todo = if u.magic {
            self.finite_parts(&whole, k)
        } else {
            vec![whole]
        };
        let made = self.instances.len();
        let mut seen: HashSet<Ty> = HashSet::new();
        while let Some(part) = todo.pop() {
            if seen.contains(&part.ty) {
                continue;
            }
            // what a function captured is known only in a copy
            let known = |key: &Key| {
                !part.captured && u.known.as_ref().is_none_or(|keys| keys.contains(key))
            };
            self.by = part.by;
            match self.own_canonical(&part.ty, u.span, &known) {
                Some(id) => {
                    let node = self.instances[id.0 as usize].node;
                    self.deps.add_use(u.from, node);
                }
                None => todo.extend(self.finite_parts(&part, k)),
            }
            if self.stopped || self.instances.len() > made {
                return false;
            }
            seen.insert(part.ty);
        }
        true
    }

    /// The parts of a type, as [`Mono::text_parts`] gives them, but none for
    /// a struct or enum that breaks `#recursive_groups`: its parts may
    /// never end. Such a type is reported once every text is walked
    /// ([`Mono::report_growing`]). Every other type has finitely many parts,
    /// however deep, so the walk needs no limit. `k`: the text.
    fn finite_parts(&mut self, part: &Part, k: usize) -> Vec<Part> {
        if let Ty::Adt(Adt::Item(item), _) = &part.ty {
            let first = self
                .growing
                .entry(*item)
                .or_insert_with(|| growth::holds_itself_bigger(self.typed, *item).then_some(k));
            if let Some(first) = first {
                *first = k.min(*first);
                return Vec::new();
            }
        }
        self.text_parts(part)
    }

    /// Reports each type that breaks `#recursive_groups`, at the first text
    /// that needs its parts.
    fn report_growing(&mut self) {
        let mut found: Vec<(usize, ItemId)> = self
            .growing
            .iter()
            .filter_map(|(item, k)| Some(((*k)?, *item)))
            .collect();
        found.sort();
        for (k, item) in found {
            let name = self.res.item(item).name.clone();
            self.error(
                self.texts[k].span,
                format!("{name} holds itself at ever bigger types, which would need infinitely many copies"),
            );
        }
    }

    /// The instance of the program's own Canonical impl for a type, if it
    /// has one. A generic impl whose bounds do not hold for this type is not
    /// one, so the type uses magic, as a container whose type arguments lack
    /// impls does (`#builtin_canonical_impls`).
    fn own_canonical(
        &mut self,
        t: &Ty,
        span: Span,
        known: &dyn Fn(&Key) -> bool,
    ) -> Option<InstId> {
        if let Some(&found) = self.own_canonical.get(t) {
            return found;
        }
        let tr = self.res.prelude_item("Canonical")?;
        let method = self.res.prelude_item("canonical")?;
        let targs = vec![GArg::Ty(t.clone())];
        let goal = Goal {
            tr: TraitRef::Item(tr),
            args: targs.clone(),
        };
        let own = match self.solver().find(&goal) {
            Ok(_) => match self.method_instance(method, targs, span, known) {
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
    /// value of a type, those of what a function captured included.
    fn text_parts(&self, part: &Part) -> Vec<Part> {
        let Ty::Fn(f) = &part.ty else {
            return growth::parts(self.typed, &part.ty)
                .into_iter()
                .map(|ty| Part { ty, ..*part })
                .collect();
        };
        // #capture_text, #generic_fn_text: what any closure of this type
        // captured. A trait's method may have optional parameters, and a fn
        // literal's type never says so (#function_types_no_defaults)
        let f = Ty::Fn(Box::new(FnTy {
            optional: 0,
            ..(**f).clone()
        }));
        self.closures
            .iter()
            .filter(|c| ty::same(&c.ty, &f, &self.typed.traits))
            .flat_map(|c| {
                c.captures.iter().map(|ty| Part {
                    ty: ty.clone(),
                    by: c.by,
                    captured: true,
                })
            })
            .collect()
    }

    /// Records the canonical text that a call or a use of a built-in takes.
    /// `known`: as [`TextUse`] has it.
    fn text_of_builtin(&mut self, r: &FnRef, from: Node, span: Span, known: Option<Vec<Key>>) {
        let FnRef::Builtin { id, targs, .. } = r else {
            return;
        };
        let Some(magic) = growth::takes_text(*id) else {
            return;
        };
        if let Some(GArg::Ty(t)) = targs.first() {
            self.takes_text(from, t.clone(), magic, span, known);
        }
    }

    fn fn_ref(&mut self, r: &FnRef, s: &Subst, from: Node, span: Span) -> FnRef {
        // a call with no parameter in it asks for the same copy each time
        let known = r.has_params().then(|| self.graph.known(span, s));
        let r = self.bind(r, s, from, span, &known);
        self.text_of_builtin(&r, from, span, known);
        r
    }

    /// A function with its type arguments filled in, bound to the instance
    /// it runs. `known`: the copies the growth graph has a call for here, or
    /// None if it is any.
    fn bind(
        &mut self,
        r: &FnRef,
        s: &Subst,
        from: Node,
        span: Span,
        known: &Option<Vec<Key>>,
    ) -> FnRef {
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
                let known = |key: &Key| known.as_ref().is_none_or(|keys| keys.contains(key));
                match self.method_instance(*method, targs.clone(), span, &known) {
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
                    Callee::Value(v) => match self.expr(v, s, from) {
                        // a define's or a method's fn, by its own name
                        Expr {
                            kind: E::Func(r @ FnRef::Instance(_)),
                            ..
                        } => Callee::Fn(r),
                        v => Callee::Value(v),
                    },
                };
                let args: Vec<(usize, Expr)> = c
                    .args
                    .iter()
                    .map(|(i, a)| (*i, self.expr(a, s, from)))
                    .collect();
                let copy = c.copy.as_ref().map(|x| self.expr(x, s, from));
                // the defaults of the fields that a constructor call leaves
                // out
                let mut defaults = Vec::new();
                if let Callee::Fn(FnRef::Ctor {
                    adt,
                    variant,
                    targs,
                }) = &callee
                    && copy.is_none()
                {
                    let variant = variant.unwrap_or(0);
                    for i in 0..c.arity {
                        if args.iter().any(|(k, _)| *k == i) {
                            continue;
                        }
                        if let Some(id) = self.default_instance(*adt, variant, i, targs, span) {
                            let node = self.instances[id.0 as usize].node;
                            self.deps.add_use(from, node);
                            defaults.push((i, id));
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
            E::Let { local, value } => {
                if let (Some(l), E::GenericClosure { template, .. }) = (local, &value.kind) {
                    self.literals.insert(*l, template.recur);
                }
                E::Let {
                    local: *local,
                    value: Box::new(self.expr(value, s, from)),
                }
            }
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
                if let Some(own) = template.self_local {
                    self.literals.insert(own, template.recur);
                }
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
                let local = match &value.kind {
                    E::Local(l) => Some(l),
                    _ => None,
                };
                if let Some(&owner) = local.and_then(|l| self.own_fns.get(l)) {
                    match self.own_instance(owner, targs, s, span) {
                        Some(id) => {
                            let node = self.instances[id.0 as usize].node;
                            self.deps.add_use(from, node);
                            E::Func(FnRef::Instance(id))
                        }
                        // no more copies are made, which is reported
                        None => E::Error,
                    }
                } else {
                    let literal = match &value.kind {
                        // used where it is written
                        E::GenericClosure { template, .. } => Some(template.recur),
                        _ => local.and_then(|l| self.literals.get(l)).copied(),
                    };
                    // A generic fn literal that is used with a type parameter
                    // left is an error (#unsettled_type_parameter). A call of
                    // a parameter or a field with a generic type is no
                    // Instantiate: no function can be passed there, so it
                    // never runs
                    let Some(literal) = literal else {
                        unreachable!("type arguments for a fn literal that has no copies")
                    };
                    let uses = self.generic_uses.entry(literal).or_default();
                    let index = match uses.iter().position(|u| *u == targs) {
                        Some(k) => k,
                        None => {
                            uses.push(targs.clone());
                            uses.len() - 1
                        }
                    };
                    E::Instantiate {
                        value: Box::new(self.expr(value, s, from)),
                        targs,
                        index,
                    }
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

/// The code that each generic fn's own name stands for, but for the names of
/// the literals that have their copies where they are ([`Mono::literals`]).
fn own_fns(typed: &Typed) -> HashMap<LocalId, Owner> {
    let defines = typed.define_values.iter();
    let entries = typed.impl_entries.iter();
    let bodies = typed.trait_bodies.iter();
    defines
        .map(|(id, value)| (Owner::Item(*id), value))
        .chain(entries.map(|((id, e), value)| (Owner::ImplEntry(*id, *e), value)))
        .chain(bodies.map(|(id, value)| (Owner::TraitBody(*id), value)))
        .filter_map(|(owner, value)| match &value.kind {
            E::Closure(def) if !def.forall.is_empty() => Some((def.self_local?, owner)),
            _ => None,
        })
        .collect()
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

/// How many parts a type or value argument has: names, literals, function
/// types and operators.
fn parts(a: &GArg) -> u64 {
    let (parts, _) = size(a);
    parts
}

/// How big an argument is: its parts, and the value of each number in it, so
/// that (+ N 1) is bigger than N. Finitely many arguments have the same.
fn weight(a: &GArg) -> u64 {
    let (parts, numbers) = size(a);
    parts.saturating_add(numbers)
}

/// An argument's parts, and the sum of its numbers.
fn size(a: &GArg) -> (u64, u64) {
    fn ty_size(t: &Ty, parts: &mut u64, sum: &mut u64) {
        *parts += 1;
        match t {
            Ty::Adt(_, args) => args.iter().for_each(|a| arg_size(a, parts, sum)),
            Ty::Fn(f) => {
                for t in f.params.iter().chain([&f.output]) {
                    ty_size(t, parts, sum);
                }
                for a in f.bounds.iter().flat_map(|b| &b.args) {
                    arg_size(a, parts, sum);
                }
            }
            _ => {}
        }
    }
    fn val_size(v: &Val, parts: &mut u64, sum: &mut u64) {
        *parts += 1;
        match v {
            Val::Nat(n) => *sum = sum.saturating_add(*n),
            Val::Op(_, xs) => xs.iter().for_each(|x| val_size(x, parts, sum)),
            Val::Bool(_) | Val::Param(_) => {}
        }
    }
    fn arg_size(a: &GArg, parts: &mut u64, sum: &mut u64) {
        match a {
            GArg::Ty(t) => ty_size(t, parts, sum),
            GArg::Val(v) => val_size(v, parts, sum),
        }
    }
    let (mut parts, mut sum) = (0, 0);
    arg_size(a, &mut parts, &mut sum);
    (parts, sum)
}
