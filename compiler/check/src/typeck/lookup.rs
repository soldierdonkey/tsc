//! Proving goals (`#impl_lookup`): by a bound in scope
//! (`#bounds_prove_in_body`), or by an impl whose header matches the goal's
//! inputs, a program's or the prelude's (`#prelude`), and whose bounds hold
//! (`#lookup_by_inputs`, `#several_headers_match`). A goal that repeats on
//! the way fails, and with it the impl that needs it (`#goal_stack`). Lt and
//! Le are decided from the facts in scope (`#bound_facts`).
//!
//! Monomorphization runs the same lookup with no bounds in scope, on
//! concrete types, to find the impl each method call runs.

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use syntax::Span;
use syntax::diag::category;

use super::Checker;
use super::call::TypeArgs;
use super::items::{ImplInfo, TraitInfo};
use crate::resolve::ItemId;
use crate::ty::{self, GArg, Goal, ParamId, Subst, TraitRef, Ty, Val, ValOp};

/// How a goal was proved.
#[derive(Clone, Debug)]
pub enum Proof {
    /// A bound in scope.
    Scope,
    /// Lt or Le, from the facts in scope.
    Fact,
    /// A program's impl, by index, with its parameters filled in.
    Impl { index: usize, subst: Subst },
    /// Canonical's impl for every function type, which no source declares
    /// (`#function_canonical_impl`).
    FnCanonical,
    /// None: only an impl with an error of its own ([`ImplInfo::refused`]) may
    /// prove it, or one that needs such an impl. Or the goal is of a bound with
    /// an error ([`TraitRef::Error`]), or of a trait whose given leaves its
    /// inputs unknown ([`TraitInfo::inputs_unknown`]): all its arguments count
    /// as outputs. Or a bound in scope with an error may be the one that was
    /// meant to prove it ([`Solver::about_wrong_bound`]). Each output is an
    /// error type.
    Meant,
}

#[derive(Clone, Debug)]
pub struct Found {
    pub outputs: Vec<GArg>,
    pub proof: Proof,
    /// Whether every output read off an impl on the way fits its kind
    /// (`#value_argument_fits_kind`). Only a copy has a proof where one does
    /// not ([`Solver::copy`]).
    pub fits: bool,
}

/// How an impl's bounds hold.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    Proved,
    /// One is only [`Proof::Meant`].
    Meant,
    /// One is proved with an output that does not fit ([`Found::fits`]).
    Unfit,
}

#[derive(Clone, Debug)]
pub enum LookupErr {
    /// No impl has these inputs.
    NoImpl(Goal),
    /// The goal is already being proved, so it depends on itself
    /// (`#goal_stack`).
    Repeat(Goal),
    /// Lt or Le does not hold, or is not proved.
    NotProved(Goal),
    /// A bound of an impl names another output than the one lookup found for
    /// its inputs (`#lookup_by_inputs`).
    Output {
        /// The bound, with the impl's parameters filled in.
        bound: Goal,
        /// Which of its outputs, counted from 0.
        output: usize,
        found: Box<Found>,
    },
    /// An impl holds, but an output read off it has a value that is no value
    /// argument: it cannot be one expression (`#nested_expressions_flatten`),
    /// or does not fit its kind (`#value_argument_fits_kind`).
    Value {
        goal: Goal,
        /// Which of its outputs, counted from 0.
        output: usize,
        found: Box<Found>,
    },
}

impl LookupErr {
    /// The goal that fails: the one asked for, or one that it needs.
    fn goal(&self) -> &Goal {
        match self {
            LookupErr::NoImpl(g) | LookupErr::Repeat(g) | LookupErr::NotProved(g) => g,
            LookupErr::Output { bound: g, .. } | LookupErr::Value { goal: g, .. } => g,
        }
    }
}

/// What became of a goal where a function is used, or of all its bounds: the
/// least of them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Proved {
    /// It has a report, or meets an error type.
    No,
    /// It is only [`Proof::Meant`]. What is wrong may also be why a type of the
    /// function holds a value that does not fit.
    Meant,
    Yes,
}

/// The report on a supertrait that an impl does not prove.
pub(super) struct Lack {
    /// The goal that fails: the supertrait, or one that it needs.
    pub missing: Goal,
    pub category: &'static str,
    pub message: String,
}

/// The type parameters that nothing settled where a function is used, and what
/// settled the others, for messages.
#[derive(Clone, Default)]
pub struct Open {
    /// A type argument must give these (`#unsettled_type_parameter`), in the
    /// order of the forall list.
    pub missing: Vec<ParamId>,
    /// Outputs of a bound that fails, or whose inputs hold such an output, so
    /// no type argument can help.
    pub failed: HashSet<ParamId>,
    /// What was open before the bounds were read, in the order of the forall
    /// list: what no type argument that is written gives, and no argument.
    pub before: Vec<ParamId>,
    /// The argument that settled each parameter that one did. A parameter that
    /// is neither here nor in `before` has a type argument, or it is of a
    /// constructor, which has no bounds, and `..source` settled it.
    pub settled_by: HashMap<ParamId, Span>,
}

impl Open {
    pub fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.failed.is_empty()
    }

    fn all(&self) -> HashSet<ParamId> {
        self.missing.iter().chain(&self.failed).copied().collect()
    }
}

pub struct Solver<'t> {
    pub traits: &'t HashMap<ItemId, TraitInfo>,
    pub impls: &'t [ImplInfo],
    pub scope: &'t [Goal],
    /// The prelude's Canonical.
    pub canonical: Option<ItemId>,
    /// Whether the lookup is for a copy, on concrete types. Otherwise it is the
    /// type pass's, and an output must fit its kind
    /// (`#value_argument_fits_kind`).
    ///
    /// A copy must find an impl for each goal that the type pass proved, with
    /// the outputs it found. The goal alone does not say which. The type pass
    /// may have passed over an impl whose sum overflows, or taken it in a
    /// generic body, where the sum overflows only in this copy: that is
    /// `#sum_overflow`, which is not checked yet. So in a copy:
    ///
    /// - An impl holds only if it gives the outputs that the goal has. They
    ///   settle its parameters too, and with them the outputs of its bounds.
    /// - Such a sum is left alone, but an impl that needs none comes first
    ///   ([`Found::fits`]).
    pub copy: bool,
}

pub fn inputs_of(traits: &HashMap<ItemId, TraitInfo>, tr: TraitRef) -> usize {
    match tr {
        TraitRef::Item(t) => traits.get(&t).map(|i| i.inputs).unwrap_or(0),
        TraitRef::Lt | TraitRef::Le => 2,
        TraitRef::Error => 0,
    }
}

/// How many goals a bound brings into scope at most, itself and its supertraits.
/// There are only so many (`#supertrait_cycles`, `#supertrait_bare_parameters`).
/// But traits that hand on their parameters in another order may give one for
/// each order: 40320 for eight parameters. A goal that is left out is not
/// proved, so the limit refuses a program and accepts none. compiler/README.md
/// names it.
const MOST_GOALS: usize = 4096;

/// Puts a bound in scope, with its supertraits (`#supertraits_implied`).
pub fn add_bound(bounds: &mut Vec<Goal>, g: &Goal, traits: &dyn ty::Supertraits) {
    if !bounds.iter().any(|b| ty::same_goal(b, g, traits)) {
        bounds.extend(ty::with_supertraits(g, traits, MOST_GOALS));
    }
}

/// The direct supertraits of a bound, at its arguments.
pub fn supertraits_of(traits: &HashMap<ItemId, TraitInfo>, g: &Goal) -> Vec<Goal> {
    let TraitRef::Item(t) = g.tr else {
        return Vec::new();
    };
    let Some(info) = traits.get(&t) else {
        return Vec::new();
    };
    let s: Subst = info
        .params
        .iter()
        .copied()
        .zip(g.args.iter().cloned())
        .collect();
    info.supertraits.iter().map(|sup| sup.subst(&s)).collect()
}

/// A bound, and after it what it implies ([`ty::implied_by`]).
fn with_implied(traits: &HashMap<ItemId, TraitInfo>, b: &Goal) -> Vec<Goal> {
    let mut group = ty::implied_by(b, traits);
    group.insert(0, b.clone());
    group
}

impl Solver<'_> {
    pub fn find(&self, g: &Goal) -> Result<Found, LookupErr> {
        self.find_in(g, &mut Vec::new()).or_else(|e| {
            // what the goal needs may name a parameter that it does not, which
            // an output on the way gave
            if self.about_wrong_bound(g) || self.about_wrong_bound(e.goal()) {
                Ok(self.meant(g))
            } else {
                Err(e)
            }
        })
    }

    /// Whether a bound in scope with an error ([`TraitRef::Error`]) may be about
    /// a parameter that would help to prove the goal. What it asks for is not
    /// known, so the goal may only fail for that error, which has a report.
    pub(super) fn about_wrong_bound(&self, g: &Goal) -> bool {
        let mut wrong = self
            .scope
            .iter()
            .filter(|b| b.tr == TraitRef::Error)
            .peekable();
        if wrong.peek().is_none() {
            return false;
        }
        let helpful = self.helpful(g);
        wrong.any(|b| !free_params(&b.args).is_disjoint(&helpful))
    }

    /// The parameters that a bound can be about and help to prove a goal: those
    /// that it names, and for Lt and Le those that the facts in scope join to
    /// them. With `[Le M N]`, what is less than M is less than N.
    fn helpful(&self, g: &Goal) -> HashSet<ParamId> {
        let mut found = free_params(&g.args);
        let (TraitRef::Lt | TraitRef::Le, [GArg::Val(x), GArg::Val(y)]) = (g.tr, &g.args[..])
        else {
            return found;
        };
        // each with whether the goal asks what it is at most, or at least
        let mut todo = Vec::new();
        sides(x, true, &mut todo);
        sides(y, false, &mut todo);
        let mut seen = HashSet::new();
        while let Some((p, most)) = todo.pop() {
            if !seen.insert((p, most)) {
                continue;
            }
            found.insert(p);
            for f in self.scope {
                if let TraitRef::Lt | TraitRef::Le = f.tr
                    && let [GArg::Val(Val::Param(a)), GArg::Val(Val::Param(b))] = f.args[..]
                {
                    let (from, to) = if most { (a, b) } else { (b, a) };
                    if from == p {
                        todo.push((to, most));
                    }
                }
            }
        }
        found
    }

    /// What lookup gives for a goal that is neither proved nor reported.
    fn meant(&self, g: &Goal) -> Found {
        let n = inputs_of(self.traits, g.tr).min(g.args.len());
        Found {
            outputs: g.args[n..].iter().map(|_| GArg::Ty(Ty::Error)).collect(),
            proof: Proof::Meant,
            fits: true,
        }
    }

    fn find_in(&self, g: &Goal, stack: &mut Vec<Goal>) -> Result<Found, LookupErr> {
        let n = inputs_of(self.traits, g.tr).min(g.args.len());
        let unknown = match g.tr {
            TraitRef::Item(t) => self.traits.get(&t).is_some_and(TraitInfo::inputs_unknown),
            tr => tr == TraitRef::Error,
        };
        if unknown {
            return Ok(self.meant(g));
        }
        if g.args[..n]
            .iter()
            .any(|a| matches!(a, GArg::Ty(t) if t.has_error()))
        {
            let outputs = g.args[n..].iter().map(|_| GArg::Ty(Ty::Error)).collect();
            return Ok(Found {
                outputs,
                proof: Proof::Scope,
                fits: true,
            });
        }
        if let TraitRef::Lt | TraitRef::Le = g.tr {
            let (Some(GArg::Val(x)), Some(GArg::Val(y))) = (g.args.first(), g.args.get(1)) else {
                return Err(LookupErr::NotProved(g.clone()));
            };
            if self.fact(g.tr == TraitRef::Lt, x, y) {
                return Ok(Found {
                    outputs: vec![],
                    proof: Proof::Fact,
                    fits: true,
                });
            }
            // a bound with an expression gives no fact, and is reported where
            // it is (#bound_value_arguments), so the goal itself is not
            let refused = !(x.is_atom() && y.is_atom());
            return match self.by_scope(g, n) {
                Some(found) if refused => Ok(found),
                _ => Err(LookupErr::NotProved(g.clone())),
            };
        }
        if let Some(found) = self.by_scope(g, n) {
            return Ok(found);
        }
        match g.tr {
            // #function_canonical_impl: no header can name every function
            // type, so the compiler has this impl
            TraitRef::Item(t)
                if Some(t) == self.canonical
                    && matches!(g.args.first(), Some(GArg::Ty(Ty::Fn(_)))) =>
            {
                Ok(Found {
                    outputs: vec![],
                    proof: Proof::FnCanonical,
                    fits: true,
                })
            }
            TraitRef::Item(_) => {
                // #goal_stack: the same inputs again
                if stack.iter().any(|s| {
                    s.tr == g.tr
                        && s.args[..n]
                            .iter()
                            .zip(&g.args[..n])
                            .all(|(a, b)| ty::same_arg(a, b, self.traits))
                }) {
                    return Err(LookupErr::Repeat(g.clone()));
                }
                stack.push(g.clone());
                let found = self.by_impl(g, n, stack);
                stack.pop();
                found
            }
            TraitRef::Lt | TraitRef::Le | TraitRef::Error => unreachable!(),
        }
    }

    /// Proves a goal by a bound in scope with the same first `n` arguments,
    /// the inputs (`#bounds_prove_in_body`).
    fn by_scope(&self, g: &Goal, n: usize) -> Option<Found> {
        let b = self.scope.iter().find(|b| {
            b.tr == g.tr
                && b.args.len() == g.args.len()
                && b.args[..n]
                    .iter()
                    .zip(&g.args[..n])
                    .all(|(x, y)| ty::same_arg(x, y, self.traits))
        })?;
        Some(Found {
            outputs: b.args[n..].to_vec(),
            proof: Proof::Scope,
            fits: true,
        })
    }

    /// Whether an output that lookup found is the one that was named. In a copy
    /// both may hold a sum that was left alone, so the numbers count.
    fn same_output(&self, found: &GArg, named: &GArg) -> bool {
        ty::same_arg(found, named, self.traits)
            || self.copy && ty::same_arg(&ty::computed(found), &ty::computed(named), self.traits)
    }

    /// Whether an impl that gives `found` may give the outputs `known`, which a
    /// goal has. In a copy, a goal of a bound still has parameters where nothing
    /// has settled them yet. What they stand for is open, but the rest is not:
    /// string is no `[Array u8 N]`, whatever N is.
    fn agrees(&self, found: &[GArg], known: &[GArg]) -> bool {
        let open = free_params(known);
        let mut m = Subst::new();
        found.iter().zip(known).all(|(o, x)| {
            // a conflict shows once they are filled in
            let _ = match_arg(x, o, &open, &mut m, self.traits);
            self.same_output(o, &x.subst(&m))
        })
    }

    /// Proves a goal by an impl whose header matches its first `n`
    /// arguments, the inputs. The headers of several may match, with bounds
    /// that keep them apart, so an impl whose bounds fail is passed over
    /// (`#several_headers_match`). A goal that repeats fails only the impl
    /// that needs it (`#goal_stack`), and so does an output with a value that is
    /// no value argument ([`LookupErr::Value`]). When none is left, that is the
    /// failure given if an impl has it, and else the first one's. Two impls that both
    /// hold overlap (`#no_overlap`), which is not checked yet: the first is
    /// taken. In a copy, some impls are passed over or come last
    /// ([`Solver::copy`]).
    ///
    /// An impl whose header or bounds have an error ([`ImplInfo::refused`])
    /// proves nothing, and nor does one whose bounds hold only through such an
    /// impl. But where no other impl holds and it may be the one that was
    /// meant, the goal has no error of its own: [`Proof::Meant`].
    fn by_impl(&self, g: &Goal, n: usize, stack: &mut Vec<Goal>) -> Result<Found, LookupErr> {
        let mut failed = None;
        let mut value = None;
        let mut meant = false;
        let mut unfit = None;
        for (index, imp) in self.impls.iter().enumerate() {
            // one whose name is not bound, or is no trait's, may be meant for any
            // trait with as many types
            let any = imp.header.tr == TraitRef::Error && imp.header.args.len() == g.args.len();
            if imp.header.tr != g.tr && !any {
                continue;
            }
            let vars: HashSet<ParamId> = imp.forall.iter().copied().collect();
            let mut m = Subst::new();
            for (h, x) in imp.header.args[..n].iter().zip(&g.args[..n]) {
                let _ = match_arg(h, x, &vars, &mut m, self.traits);
            }
            if imp.refused {
                meant |= imp.header.args[..n].iter().zip(&g.args[..n]).all(|(h, x)| {
                    ty::fits_arg(&ty::without_expressions(h).subst(&m), x, self.traits)
                });
                continue;
            }
            let matches = imp.header.args[..n]
                .iter()
                .zip(&g.args[..n])
                .all(|(h, x)| ty::same_arg(&h.subst(&m), x, self.traits));
            if !matches {
                continue;
            }
            if self.copy {
                for (h, x) in imp.header.args[n..].iter().zip(&g.args[n..]) {
                    if free_params(std::slice::from_ref(x)).is_empty() {
                        // a conflict shows in the outputs
                        let _ = match_arg(h, x, &vars, &mut m, self.traits);
                    }
                }
            }
            match self.prove_bounds(imp, &vars, &mut m, stack) {
                Ok(Held::Meant) => meant = true,
                Ok(held) => {
                    let outputs = imp.header.args[n..].iter().map(|a| a.subst(&m));
                    let mut found = Found {
                        outputs: outputs.collect(),
                        proof: Proof::Impl { index, subst: m },
                        fits: true,
                    };
                    if self.copy && !self.agrees(&found.outputs, &g.args[n..]) {
                        continue;
                    }
                    let mut outputs = found.outputs.iter();
                    let bad = outputs.position(|a| ty::fault_arg(a).is_some());
                    found.fits = held == Held::Proved && bad.is_none();
                    if found.fits {
                        return Ok(found);
                    }
                    let Some(output) = bad.filter(|_| !self.copy) else {
                        unfit.get_or_insert(found);
                        continue;
                    };
                    // this impl holds, so no other does
                    return Err(LookupErr::Value {
                        goal: g.clone(),
                        output,
                        found: Box::new(found),
                    });
                }
                Err(e @ LookupErr::Value { .. }) => {
                    value.get_or_insert(e);
                }
                Err(e) => {
                    failed.get_or_insert(e);
                }
            }
        }
        if let Some(found) = unfit {
            return Ok(found);
        }
        if meant {
            return Ok(self.meant(g));
        }
        let failed = value.or(failed);
        Err(failed.unwrap_or_else(|| LookupErr::NoImpl(g.clone())))
    }

    /// Proves an impl's bounds in order, with its parameters filled in from
    /// `m`. Each bound settles the outputs it covers (`#covered_outputs`). An
    /// output that is already known must be the same type, or the bound does
    /// not hold (`#lookup_by_inputs`).
    fn prove_bounds(
        &self,
        imp: &ImplInfo,
        vars: &HashSet<ParamId>,
        m: &mut Subst,
        stack: &mut Vec<Goal>,
    ) -> Result<Held, LookupErr> {
        let mut held = Held::Proved;
        for b in &imp.bounds {
            let n = inputs_of(self.traits, b.tr).min(b.args.len());
            // an output that is an error may leave a parameter with nothing
            let open = |p: &ParamId| vars.contains(p) && !m.contains_key(p);
            if held == Held::Meant && free_params(&b.args[..n]).iter().any(open) {
                continue;
            }
            let bg = b.subst(m);
            let found = self.find_in(&bg, stack)?;
            if matches!(found.proof, Proof::Meant) {
                held = Held::Meant;
            } else if !found.fits {
                held = Held::Unfit;
            }
            for (output, (p, o)) in b.args[n..].iter().zip(&found.outputs).enumerate() {
                // a conflict leaves the first type, which then differs here
                let _ = match_arg(p, o, vars, m, self.traits);
                let named = p.subst(m);
                // an error is reported where it is
                if named.has_error() || o.has_error() || self.same_output(o, &named) {
                    continue;
                }
                return Err(LookupErr::Output {
                    bound: b.subst(m),
                    output,
                    found: Box::new(found),
                });
            }
        }
        Ok(held)
    }

    /// Settles the outputs of bounds whose inputs are known, in order
    /// (`#bounds_settle_outputs`, `#lookup_by_inputs`). Each bound settles with
    /// what it implies. Returns the outputs that stay open because a bound
    /// fails: [`Open::failed`].
    pub fn settle_outputs(
        &self,
        bounds: &[Goal],
        s: &mut Subst,
        vars: &[ParamId],
    ) -> HashSet<ParamId> {
        let mut failed: HashSet<ParamId> = HashSet::new();
        for b in bounds {
            let open = vars.iter().filter(|p| !s.contains_key(p));
            let open: Vec<ParamId> = open.copied().collect();
            if open.is_empty() {
                break;
            }
            if b.tr == TraitRef::Error {
                // it may have been meant to settle any of them, also one that
                // it does not name
                failed.extend(open);
                continue;
            }
            // What a bound implies names nothing that the bound does not
            let names_open = !free_params(&b.args).is_disjoint(&open.into_iter().collect());
            if !names_open && !b.has_error() {
                continue;
            }
            // Supertraits are listed in any order, so each is tried again as
            // long as another one settles something
            let mut group = with_implied(self.traits, b);
            loop {
                let before = (group.len(), failed.len());
                group.retain(|g| !self.settle_outputs_of(g, bounds, s, vars, &mut failed));
                if group.is_empty() || (group.len(), failed.len()) == before {
                    break;
                }
            }
        }
        // a later bound may have settled one
        failed.retain(|p| !s.contains_key(p));
        failed
    }

    /// Settles the outputs of one bound. Gives false if an input is not known
    /// yet, so that nothing is settled.
    fn settle_outputs_of(
        &self,
        b: &Goal,
        bounds: &[Goal],
        s: &mut Subst,
        vars: &[ParamId],
        failed: &mut HashSet<ParamId>,
    ) -> bool {
        let unsettled: HashSet<ParamId> = vars
            .iter()
            .copied()
            .filter(|p| !s.contains_key(p))
            .collect();
        let g = b.subst(s);
        if g.tr == TraitRef::Error {
            // a supertrait with an error may settle what the bound names
            failed.extend(free_params(&g.args).intersection(&unsettled));
            return true;
        }
        let n = inputs_of(self.traits, g.tr).min(g.args.len());
        let free = free_params(&g.args[..n]);
        let known = free.is_disjoint(&unsettled);
        if !known && free.is_disjoint(failed) {
            return false;
        }
        // An output written with an error may hide what it settles, so what
        // no other output shows is not missing
        if known && b.args[n..].iter().any(GArg::has_error) {
            let shown: HashSet<ParamId> = bounds
                .iter()
                .flat_map(|b| with_implied(self.traits, b))
                .flat_map(|b| {
                    let n = inputs_of(self.traits, b.tr).min(b.args.len());
                    free_params(&b.args[n..])
                })
                .collect();
            failed.extend(unsettled.difference(&shown));
        }
        let names_open = !free_params(&g.args[n..]).is_disjoint(&unsettled);
        if known
            && names_open
            && let Ok(found) = self.find(&g)
        {
            for (p, o) in g.args[n..].iter().zip(&found.outputs) {
                // an error settles nothing, and a later bound still may
                if !matches!(o, GArg::Ty(Ty::Error)) {
                    let _ = match_arg(p, o, &unsettled, s, self.traits);
                }
            }
        }
        // No type argument can make right what an output names and the
        // bound did not settle. Matched with itself, an output binds just
        // those: a value parameter in an expression is not one
        let mut named = Subst::new();
        for p in &g.args[n..] {
            let _ = match_arg(p, p, &unsettled, &mut named, self.traits);
        }
        failed.extend(named.into_keys().filter(|p| !s.contains_key(p)));
        known
    }

    /// Whether `x < y` (`lt`) or `x <= y` follows from the facts in scope
    /// (`#facts_in_scope`). Concrete values are computed.
    pub(super) fn fact(&self, lt: bool, x: &Val, y: &Val) -> bool {
        let d = i128::from(lt);
        let number = |v: &Val| match self.copy {
            true => v.number(),
            false => v.as_nat().map(i128::from),
        };
        if let (Some(a), Some(b)) = (number(x), number(y)) {
            return a.saturating_add(d) <= b;
        }
        Facts::new(self.scope, [x, y]).hold(x, y, d)
    }
}

/// The Lt and Le bounds in scope, and what they prove of a goal
/// (`#facts_in_scope`). Each is a difference constraint between two atoms, so an
/// edge in a graph whose nodes are 0 and the parameters. A literal is its
/// distance from 0.
struct Facts {
    /// The node of each parameter. That of 0 is 0.
    nodes: HashMap<ParamId, usize>,
    /// `(a, b, w)` says that `a + w <= b`.
    edges: Vec<(usize, usize, i128)>,
    /// The longest path to every node, for each start asked for so far.
    paths: RefCell<HashMap<(usize, Way), Paths>>,
}

/// The length of the longest path to each node. None if there is none so far.
type Paths = Vec<Option<i128>>;

/// Which way the paths of [`Facts`] go: from their start, or to it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Way {
    From,
    To,
}

impl Facts {
    /// The facts for a goal about two values.
    fn new(scope: &[Goal], goal: [&Val; 2]) -> Facts {
        let mut facts = Facts {
            nodes: HashMap::new(),
            edges: Vec::new(),
            paths: RefCell::default(),
        };
        for f in scope {
            let w = match f.tr {
                TraitRef::Lt => 1,
                TraitRef::Le => 0,
                TraitRef::Item(_) | TraitRef::Error => continue,
            };
            // one with an expression is reported where it is
            // (#bound_value_arguments)
            if let [GArg::Val(a), GArg::Val(b)] = &f.args[..]
                && a.is_atom()
                && b.is_atom()
            {
                facts.add_params(a);
                facts.add_params(b);
                let ends = (facts.node(a), facts.node(b));
                if let (Some((a, c)), Some((b, d))) = ends {
                    facts.edges.push((a, b, c + w - d));
                }
            }
        }
        goal.iter().for_each(|v| facts.add_params(v));
        facts
    }

    /// Gives each parameter in a value its node, with the range of its kind.
    fn add_params(&mut self, v: &Val) {
        let mut params = HashSet::new();
        v.params(&mut params);
        for p in params {
            let n = self.nodes.len() + 1;
            if let Entry::Vacant(e) = self.nodes.entry(p) {
                e.insert(n);
                self.edges.push((0, n, 0));
                self.edges.push((n, 0, -i128::from(ty::USIZE_KIND_MAX)));
            }
        }
    }

    /// An atom as a node and its distance from it.
    fn node(&self, v: &Val) -> Option<(usize, i128)> {
        match v {
            Val::Nat(n) => Some((0, i128::from(*n))),
            Val::Param(p) => Some((*self.nodes.get(p)?, 0)),
            _ => None,
        }
    }

    /// The longest path between two nodes: the largest `w` for which the facts
    /// chain to `start + w <= end`, or the other way round.
    fn path(&self, start: usize, way: Way, end: usize) -> i128 {
        let mut paths = self.paths.borrow_mut();
        let longest = paths.entry((start, way)).or_insert_with(|| {
            let mut longest: Paths = vec![None; self.nodes.len() + 1];
            longest[start] = Some(0);
            // bounds that cannot all hold (#contradictory_bounds) make paths
            // that never end, so the rounds are counted
            for _ in 0..longest.len() {
                let mut longer = false;
                for &(a, b, w) in &self.edges {
                    let (a, b) = match way {
                        Way::From => (a, b),
                        Way::To => (b, a),
                    };
                    let w = longest[a].map(|d| d + w);
                    if w > longest[b] {
                        longest[b] = w;
                        longer = true;
                    }
                }
                if !longer {
                    break;
                }
            }
            longest
        });
        longest[end].expect("the range of its kind joins each parameter to 0")
    }

    /// What a parameter is at least and at most: the range of its kind,
    /// narrowed by the facts.
    fn interval(&self, p: ParamId) -> (i128, i128) {
        let n = self.nodes[&p];
        (self.path(0, Way::From, n), -self.path(0, Way::To, n))
    }

    /// Whether `x + d <= y` follows. The rules are those of `#facts_in_scope`,
    /// and no others: a true goal that they do not reach is not proved.
    fn hold(&self, x: &Val, y: &Val, d: i128) -> bool {
        // an expression is at most itself. The step below that takes literals
        // off comes back here: (+ N M) and (+ N M 1) are then the same x and y,
        // with the 1 in d
        if x == y && d <= 0 {
            return true;
        }
        if let (Some((a, c)), Some((b, e))) = (self.node(x), self.node(y)) {
            return c + d - e <= self.path(a, Way::From, b);
        }
        let interval = |p| self.interval(p);
        if ty::range_in(x, &interval).1 + d <= ty::range_in(y, &interval).0 {
            return true;
        }
        let ((a, c), (b, e)) = (offset(x), offset(y));
        if (&a, &b) != (x, y) {
            return self.hold(&a, &b, c + d - e);
        }
        // max is at most what each operand is, and min at least that, so these
        // two lose nothing and come before what only one operand has to prove
        match (x, y) {
            (Val::Op(ValOp::Max, xs), _) => return xs.iter().all(|x| self.hold(x, y, d)),
            (_, Val::Op(ValOp::Min, ys)) => return ys.iter().all(|y| self.hold(x, y, d)),
            _ => {}
        }
        let by_x = match x {
            Val::Op(ValOp::Min, xs) => &xs[..],
            Val::Op(ValOp::Sub, xs) => &xs[..1],
            _ => &[],
        };
        let by_y = match y {
            Val::Op(ValOp::Max | ValOp::Add, ys) => &ys[..],
            _ => &[],
        };
        by_x.iter().any(|x| self.hold(x, y, d)) || by_y.iter().any(|y| self.hold(x, y, d))
    }
}

/// An expression without the literals that it adds or takes away, and their
/// sum.
fn offset(v: &Val) -> (Val, i128) {
    match v {
        Val::Op(ValOp::Add, xs) => {
            let (literals, mut rest): (Vec<_>, Vec<_>) =
                xs.iter().cloned().partition(|x| x.as_nat().is_some());
            let c = literals.iter().filter_map(Val::number).sum::<i128>();
            match rest.len() {
                0 => (Val::Nat(0), c),
                1 => {
                    let (x, e) = offset(&rest.remove(0));
                    (x, c + e)
                }
                _ => (Val::Op(ValOp::Add, rest), c),
            }
        }
        Val::Op(ValOp::Sub, xs) => match xs[1].number() {
            Some(c) => {
                let (x, e) = offset(&xs[0]);
                (x, e - c)
            }
            None => (v.clone(), 0),
        },
        _ => (v.clone(), 0),
    }
}

/// The parameters in a value, for a goal that asks what the value is at most, or
/// at least without `most`. Each has which of the two it asks of the parameter:
/// the other one for what a - takes away.
fn sides(v: &Val, most: bool, out: &mut Vec<(ParamId, bool)>) {
    match v {
        Val::Param(p) => out.push((*p, most)),
        Val::Op(ValOp::Sub, xs) => {
            sides(&xs[0], most, out);
            sides(&xs[1], !most, out);
        }
        Val::Op(_, xs) => xs.iter().for_each(|x| sides(x, most, out)),
        _ => {}
    }
}

fn free_params(args: &[GArg]) -> HashSet<ParamId> {
    let mut free = HashSet::new();
    for a in args {
        a.free_params(&mut free);
    }
    free
}

/// Which of `vars` the arguments for `params` settle (`#settled_by_arguments`):
/// matched with itself, a type binds just those. A value parameter in an
/// expression is not one, nor is what only a generic function type names.
pub(super) fn settles(
    params: &[Ty],
    vars: &[ParamId],
    traits: &dyn ty::Supertraits,
) -> HashSet<ParamId> {
    let vars: HashSet<ParamId> = vars.iter().copied().collect();
    let mut named = Subst::new();
    for t in params {
        let _ = ty::match_ty(t, t, &vars, &mut named, traits);
    }
    named.into_keys().collect()
}

/// Matches an argument of a header or a bound against a goal's, or against
/// what lookup found, binding `vars`. Never is a type like any other here
/// (`#lookup_by_inputs`). An error is a parameter bound twice to different
/// arguments.
#[allow(clippy::result_unit_err)]
pub fn match_arg(
    pattern: &GArg,
    actual: &GArg,
    vars: &HashSet<ParamId>,
    out: &mut Subst,
    traits: &dyn ty::Supertraits,
) -> Result<(), ()> {
    match (pattern, actual) {
        (GArg::Ty(p), GArg::Ty(t)) => ty::match_exact(p, t, vars, out, traits).map_err(|_| ()),
        (GArg::Val(Val::Param(p)), GArg::Val(v)) if vars.contains(p) => {
            if let Some(old) = out.get(p)
                && old != actual
            {
                return Err(());
            }
            out.insert(*p, GArg::Val(v.clone()));
            Ok(())
        }
        _ => Ok(()),
    }
}

impl<'a> Checker<'a> {
    pub(super) fn solver(&self) -> Solver<'_> {
        Solver {
            traits: &self.traits,
            impls: &self.impls,
            scope: &self.cx.bounds,
            canonical: self.res.prelude_item("Canonical"),
            copy: false,
        }
    }

    pub(super) fn inputs_of(&self, tr: TraitRef) -> usize {
        inputs_of(&self.traits, tr)
    }

    /// Whether a goal holds, with no report.
    pub(super) fn holds(&self, g: &Goal) -> bool {
        self.solver().find(g).is_ok()
    }

    /// Proves a goal at a call, reporting what fails
    /// (`#bounds_proved_at_call`). An output the goal already has must be
    /// the one the impl gives (`#type_argument_conflicts`).
    pub(super) fn prove(&mut self, g: &Goal, span: Span) -> bool {
        let mut reported = Vec::new();
        self.prove_open(g, &Subst::new(), &Open::default(), &mut reported, span) != Proved::No
    }

    /// Proves a function's bounds where it is used, at the type arguments
    /// `s` (`#bounds_proved_at_call`). `s` has nothing for a parameter that is
    /// open. A bound that takes one as an input is left out, since what left
    /// it open is reported.
    ///
    /// A failed output becomes an error type, which keeps every later use of it
    /// quiet, so one that no bound gave a report for gets one here. What is
    /// missing is left to the caller.
    pub(super) fn prove_at_use(
        &mut self,
        targs: TypeArgs,
        forall: &[ParamId],
        bounds: &[Goal],
        s: &Subst,
        open: &Open,
        span: Span,
    ) -> Proved {
        let vars = open.all();
        let mut proved = Proved::Yes;
        let mut reported = Vec::new();
        for b in bounds {
            if self.inputs_known(b, s, &vars) {
                proved = proved.min(self.prove_open(b, s, open, &mut reported, span));
            }
        }
        if proved != Proved::No && !open.failed.is_empty() {
            // One that a bound implies may be what failed, where the bound itself
            // could not be proved or says less for an error
            let implied = bounds.iter().flat_map(|b| ty::implied_by(b, &self.traits));
            for b in implied.collect::<Vec<_>>() {
                if self.inputs_known(&b, s, &vars)
                    && self.prove_open(&b, s, open, &mut reported, span) == Proved::No
                {
                    return Proved::No;
                }
            }
            let mut failed = forall.to_vec();
            failed.retain(|p| open.failed.contains(p));
            let args = ty::filled(forall, s);
            let message = self.advice(targs, &args, bounds, open, &failed);
            self.error(category::TYPE, span, message);
            return Proved::No;
        }
        proved
    }

    /// Whether the inputs of a bound, filled in by `s`, hold none of the `open`
    /// parameters.
    fn inputs_known(&self, b: &Goal, s: &Subst, open: &HashSet<ParamId>) -> bool {
        let g = b.subst(s);
        let n = self.inputs_of(g.tr).min(g.args.len());
        free_params(&g.args[..n]).is_disjoint(open)
    }

    /// Which of the missing type parameters to ask type arguments for: the
    /// fewest from the left (`#omitted_type_arguments`) with which the bounds
    /// settle the rest (`#unsettled_type_parameter`). `bounds` are as they are
    /// declared. What to write gives every parameter up to the last that is
    /// asked for. One after it that a bound settled is open again until that
    /// bound is read, so an earlier bound can't use it.
    pub(super) fn asked<'m>(&self, bounds: &[Goal], open: &'m Open) -> &'m [ParamId] {
        let missing = &open.missing;
        let enough = |k: &usize| {
            let last = open.before.iter().position(|p| *p == missing[*k - 1]);
            let after = last.map_or(0, |i| i + 1);
            let mut left = open.before[after..].iter().copied().collect();
            self.read_bounds(bounds, &mut left);
            missing.iter().all(|p| !left.contains(p))
        };
        let k = (1..missing.len()).find(enough).unwrap_or(missing.len());
        &missing[..k]
    }

    /// Type parameters among the `missing` with which the bounds settle the rest,
    /// where any can be given and not only from the left. None of them can be
    /// left out, though fewer others may do. `open` is what is open before the
    /// bounds are read. One that can't be `given` is known only once a bound
    /// settles it.
    pub(super) fn fewest(
        &self,
        bounds: &[Goal],
        open: &HashSet<ParamId>,
        missing: &[ParamId],
        given: impl Fn(&ParamId) -> bool,
    ) -> Vec<ParamId> {
        let mut out = missing.to_vec();
        let last = missing.iter().rev();
        // what can't be given is left out first: naming it helps less
        for p in last
            .clone()
            .filter(|p| !given(p))
            .chain(last.filter(|p| given(p)))
        {
            let rest: Vec<ParamId> = out.iter().copied().filter(|q| q != p).collect();
            let mut left = open.clone();
            left.retain(|q| !(rest.contains(q) && given(q)));
            self.read_bounds(bounds, &mut left);
            if missing
                .iter()
                .all(|q| rest.contains(q) || !left.contains(q))
            {
                out = rest;
            }
        }
        out
    }

    /// The type parameters that no argument can settle, not even through a bound.
    /// `by_args` are those that one can settle by itself ([`settles`]).
    pub(super) fn beyond_arguments(
        &self,
        by_args: &HashSet<ParamId>,
        bounds: &[Goal],
        open: &Open,
    ) -> HashSet<ParamId> {
        let mut never: HashSet<ParamId> = open.before.iter().copied().collect();
        never.retain(|p| !by_args.contains(p));
        self.read_bounds(bounds, &mut never);
        never
    }

    /// What is open where the parameters in `given` are not: those that an
    /// argument would settle once its mistake, which has a report, is corrected.
    /// With them, bounds may settle more.
    pub(super) fn open_without(
        &self,
        given: &HashSet<ParamId>,
        bounds: &[Goal],
        open: &Open,
    ) -> Open {
        let mut open = open.clone();
        if given.is_empty() {
            return open;
        }
        open.before.retain(|p| !given.contains(p));
        let mut left = open.before.iter().copied().collect();
        self.read_bounds(bounds, &mut left);
        open.missing.retain(|p| left.contains(p));
        open
    }

    /// Takes from `open` what the bounds settle, read in order
    /// (`#bounds_settle_outputs`), if each holds whose inputs are known.
    fn read_bounds(&self, bounds: &[Goal], open: &mut HashSet<ParamId>) {
        for b in bounds {
            if open.is_empty() {
                break;
            }
            // as in Solver::settle_outputs
            let group = with_implied(&self.traits, b);
            loop {
                let before = open.len();
                for b in &group {
                    let n = self.inputs_of(b.tr).min(b.args.len());
                    if !free_params(&b.args[..n]).is_disjoint(open) {
                        continue;
                    }
                    let mut named = Subst::new();
                    for p in &b.args[n..] {
                        let _ = match_arg(p, p, open, &mut named, &self.traits);
                    }
                    open.retain(|p| !named.contains_key(p));
                }
                if open.len() == before {
                    break;
                }
            }
        }
    }

    /// Proves a bound as [`Checker::prove`] does, at the type arguments `s`. An
    /// output may hold open parameters, which take what lookup finds. One that
    /// meets an error type is not proved, and has no report here.
    ///
    /// `reported` has the goals with no proof that are reported at this use, with
    /// the words. One that another bound needs too is one mistake.
    fn prove_open(
        &mut self,
        b: &Goal,
        s: &Subst,
        open: &Open,
        reported: &mut Vec<(Goal, String)>,
        span: Span,
    ) -> Proved {
        let g = &b.subst(s);
        let n = self.inputs_of(g.tr).min(g.args.len());
        let vars = open.all();
        match self.solver().find(g) {
            Ok(found) => {
                let mut proved = match found.proof {
                    Proof::Meant => Proved::Meant,
                    _ => Proved::Yes,
                };
                for (k, (given, got)) in g.args[n..].iter().zip(&found.outputs).enumerate() {
                    let mut m = Subst::new();
                    let _ = match_arg(given, got, &vars, &mut m, &self.traits);
                    let named = given.subst(&m);
                    // an error is reported where it is
                    if named.has_error() || got.has_error() {
                        proved = Proved::No;
                        continue;
                    }
                    if ty::same_arg(&named, got, &self.traits) {
                        continue;
                    }
                    // what is missing is reported as such. An output that has a
                    // failed one is reported here, as the message shows it:
                    // before what lookup found is filled in
                    let failed =
                        !free_params(std::slice::from_ref(given)).is_disjoint(&open.failed);
                    let free = free_params(std::slice::from_ref(&named));
                    if !failed && open.missing.iter().any(|p| free.contains(p)) {
                        continue;
                    }
                    let message = format!(
                        "{} is {} {}, but {}",
                        self.output_name(g.tr, k),
                        self.show_arg(given),
                        self.output_source(b, &b.args[n + k], s, open),
                        self.gives(g, k, &found)
                    );
                    self.error(category::TYPE_MISMATCH, span, message);
                    return Proved::No;
                }
                proved
            }
            Err(e) => {
                let (category, message) = self.failure(&e, &vars);
                if let LookupErr::NoImpl(h) | LookupErr::Repeat(h) | LookupErr::NotProved(h) = e {
                    // two types can have one name, so the words are not enough
                    let n = self.inputs_of(h.tr).min(h.args.len());
                    let same = |(f, words): &(Goal, String)| {
                        let mut inputs = f.args.iter().zip(&h.args).take(n);
                        f.tr == h.tr
                            && *words == message
                            && inputs.all(|(a, b)| ty::same_arg(a, b, &self.traits))
                    };
                    if reported.iter().any(same) {
                        return Proved::No;
                    }
                    reported.push((h, message.clone()));
                }
                self.error(category, span, message);
                Proved::No
            }
        }
    }

    /// The category and the words of a failed lookup. `open` is as in
    /// [`Checker::show_lookup`].
    fn failure(&self, e: &LookupErr, open: &HashSet<ParamId>) -> (&'static str, String) {
        let message = match e {
            LookupErr::NoImpl(h) => self.no_impl_message(h, open),
            LookupErr::Repeat(h) => format!(
                "the goal {} repeats: it depends on itself",
                self.show_lookup(h, open)
            ),
            LookupErr::NotProved(h) => {
                let concrete = h.args.iter().all(|a| matches!(a, GArg::Val(Val::Nat(_))));
                if concrete {
                    format!("{} does not hold", self.show_goal(h))
                } else {
                    format!("{} is not proved", self.show_goal(h))
                }
            }
            LookupErr::Output {
                bound,
                output,
                found,
            } => format!(
                "{} is {} in the bound {}, but {}",
                self.output_name(bound.tr, *output),
                self.show_arg(&bound.args[self.inputs_of(bound.tr) + output]),
                self.show_goal(bound),
                self.gives(bound, *output, found)
            ),
            // the code shows no such value, so the impl is named
            LookupErr::Value {
                goal,
                output,
                found,
            } => {
                let given = &found.outputs[*output];
                let (v, e) = ty::fault_arg(given).expect("a value with a fault");
                // the part that has it, unless that is the output
                let v = GArg::Val(v);
                let which = if v == *given {
                    "which".into()
                } else {
                    format!("and {}", self.show_arg(&v))
                };
                let gives = self.gives(goal, *output, found);
                format!("{gives}, {which} {}", e.words())
            }
        };
        let category = match e {
            LookupErr::Value { .. } => category::TYPE,
            _ => category::IMPL,
        };
        (category, message)
    }

    /// Proves a supertrait of the trait `tr` at an impl, one further up too
    /// (`#supertraits_required`). An output must be the one that lookup finds
    /// (`#lookup_by_inputs`). Gives how it is proved, or the report.
    pub(super) fn prove_supertrait(&self, tr: TraitRef, g: &Goal) -> Result<Proof, Lack> {
        let lack = |missing: &Goal, category, message| Lack {
            missing: missing.clone(),
            category,
            message,
        };
        let needs = || format!("{} needs {}", ty::trait_name(tr, self), self.show_goal(g));
        match self.solver().find(g) {
            Ok(found) => {
                let n = self.inputs_of(g.tr).min(g.args.len());
                let mut outputs = g.args[n..].iter().zip(&found.outputs);
                // an error is reported where it is
                let other = outputs.position(|(named, got)| {
                    !named.has_error()
                        && !got.has_error()
                        && !ty::same_arg(named, got, &self.traits)
                });
                let Some(k) = other else {
                    return Ok(found.proof);
                };
                let gives = self.gives(g, k, &found);
                let message = format!("{}, but {gives}", needs());
                Err(lack(g, category::TYPE_MISMATCH, message))
            }
            Err(e) => {
                let (category, why) = self.failure(&e, &HashSet::new());
                let message = if matches!(g.tr, TraitRef::Lt | TraitRef::Le) {
                    // it says which bound was needed
                    why
                } else if why.starts_with("no [") {
                    format!("{}, and there is {why}", needs())
                } else {
                    format!("{}, and {why}", needs())
                };
                Err(lack(e.goal(), category, message))
            }
        }
    }

    /// Adds the impls that the proof of a goal counts on, however far down.
    /// `seen` has the goals that were looked at.
    pub(super) fn counts_on(&self, g: &Goal, seen: &mut Vec<Goal>, on: &mut HashSet<usize>) {
        if seen.iter().any(|s| ty::same_goal(s, g, &self.traits)) {
            return;
        }
        seen.push(g.clone());
        if let Ok(found) = self.solver().find(g)
            && let Proof::Impl { index, subst } = found.proof
        {
            on.insert(index);
            for b in &self.impls[index].bounds {
                self.counts_on(&b.subst(&subst), seen, on);
            }
        }
    }

    /// The name of a trait's output `k`, counted from 0.
    fn output_name(&self, tr: TraitRef, k: usize) -> String {
        match tr {
            TraitRef::Item(t) => self.traits[&t]
                .params
                .get(self.inputs_of(tr) + k)
                .map(|p| self.params.name(*p).to_string())
                .unwrap_or_default(),
            _ => "the output".into(),
        }
    }

    /// Where `output` of the bound `b` has its argument from, for a message.
    /// Both are as they are declared, and `s` is what is known. It is the bound,
    /// unless the output is just a parameter that a type argument or an argument
    /// settled.
    fn output_source(&self, b: &Goal, output: &GArg, s: &Subst, open: &Open) -> String {
        let param = match output {
            GArg::Ty(Ty::Param(p)) | GArg::Val(Val::Param(p)) => Some(p),
            _ => None,
        };
        // not a parameter of the code around, which `s` does not have, nor one
        // that an earlier bound settled
        match param.filter(|p| s.contains_key(p) && !open.before.contains(p)) {
            Some(p) => match open.settled_by.get(p) {
                Some(arg) => format!("from {}", self.src(*arg)),
                None => "as given".into(),
            },
            None => format!("in the bound {}", self.show_goal(&b.subst(s))),
        }
    }

    /// What gives output `k` of a goal: the impl or the bound that proves it.
    fn gives(&self, g: &Goal, k: usize, found: &Found) -> String {
        let by = match &found.proof {
            Proof::Impl { index, .. } => {
                format!("the impl {}", self.show_goal(&self.impls[*index].header))
            }
            _ => {
                let mut bound = g.clone();
                bound.args.truncate(self.inputs_of(g.tr));
                bound.args.extend(found.outputs.iter().cloned());
                format!("the bound {} in scope", self.show_goal(&bound))
            }
        };
        format!("{by} gives {}", self.show_arg(&found.outputs[k]))
    }

    /// The type and value parameters of the code being checked.
    pub(super) fn params_in_scope(&self) -> HashSet<ParamId> {
        let generics = self.cx.generics.iter();
        generics.flat_map(|args| free_params(args)).collect()
    }

    /// A goal as lookup sees it: an output that nothing gives is `_`, as in
    /// `#lookup_by_inputs`. Such an output holds a parameter in `open`, or one
    /// that is not in scope, as an impl's.
    fn show_lookup(&self, g: &Goal, open: &HashSet<ParamId>) -> String {
        let scope = self.params_in_scope();
        let n = self.inputs_of(g.tr).min(g.args.len());
        let mut s = format!("[{}", ty::trait_name(g.tr, self));
        for (i, a) in g.args.iter().enumerate() {
            let given = i < n
                || free_params(std::slice::from_ref(a))
                    .iter()
                    .all(|p| scope.contains(p) && !open.contains(p));
            s.push(' ');
            s.push_str(&if given { self.show_arg(a) } else { "_".into() });
        }
        s.push(']');
        s
    }

    fn no_impl_message(&self, h: &Goal, open: &HashSet<ParamId>) -> String {
        // #functions_not_comparable
        if let (TraitRef::Item(t), Some(GArg::Ty(Ty::Fn(_)))) = (h.tr, h.args.first())
            && Some(t) == self.res.prelude_item("PartialEq")
        {
            return "functions cannot be compared".into();
        }
        let n = self.inputs_of(h.tr);
        if !free_params(&h.args[..n]).is_empty() {
            return format!("no {} bound", self.show_lookup(h, open));
        }
        let tname = ty::trait_name(h.tr, self);
        if n == 1 {
            let x = self.show_arg(&h.args[0]);
            format!("{x} has no {tname} impl")
        } else {
            let inputs: Vec<String> = h.args[..n].iter().map(|a| self.show_arg(a)).collect();
            format!("no {tname} impl takes {}", inputs.join(" and "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ty::Kind;

    const MAX: i128 = ty::USIZE_KIND_MAX as i128;

    fn n(index: u32) -> Val {
        let kind = Kind::Usize;
        Val::Param(ParamId { index, kind })
    }

    /// Numbers that look random, and are the same each time.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, n: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
            (self.0 >> 33) % n
        }

        fn atom(&mut self) -> Val {
            match self.below(9) {
                k @ 0..3 => n(k as u32),
                3 => Val::Nat(MAX as u64 - self.below(3)),
                4 => Val::Nat(self.below(9)),
                k => n(k as u32 % 3),
            }
        }

        /// An expression, one level deeper than any program can write.
        fn value(&mut self, depth: u32) -> Val {
            if depth == 0 || self.below(4) == 0 {
                return self.atom();
            }
            let ops = [ValOp::Add, ValOp::Sub, ValOp::Min, ValOp::Max];
            let op = ops[self.below(4) as usize];
            let count = match op {
                ValOp::Sub => 2,
                _ => 2 + self.below(2),
            };
            let v = Val::Op(op, (0..count).map(|_| self.value(depth - 1)).collect());
            v.normalize().unwrap_or(v)
        }
    }

    /// A value where the parameters are `at`, or None if a part of it does not
    /// fit its kind.
    fn value_at(v: &Val, at: &[i128]) -> Option<i128> {
        let each = |xs: &[Val]| {
            xs.iter()
                .map(|x| value_at(x, at))
                .collect::<Option<Vec<_>>>()
        };
        let k = match v {
            Val::Nat(k) => i128::from(*k),
            Val::Param(p) => at[p.index as usize],
            Val::Op(op, xs) => {
                let xs = each(xs)?.into_iter();
                match op {
                    ValOp::Add => xs.sum(),
                    ValOp::Sub => xs.reduce(|a, b| a - b)?,
                    ValOp::Min => xs.min()?,
                    _ => xs.max()?,
                }
            }
            Val::Bool(_) => return None,
        };
        (0..=MAX).contains(&k).then_some(k)
    }

    /// Bounds and goals made at random, each tried at every choice of numbers
    /// near the ends of the range.
    #[test]
    fn nothing_false_is_proved() {
        let numbers: Vec<i128> = (0..7).chain(MAX - 2..=MAX).collect();
        let mut points = Vec::new();
        for a in &numbers {
            for b in &numbers {
                points.extend(numbers.iter().map(|c| [*a, *b, *c]));
            }
        }
        let mut dice = Dice(7);
        let (mut proved, mut open) = (0, 0);
        for _ in 0..1000 {
            let mut bounds: Vec<(Val, Val, bool)> = Vec::new();
            for _ in 0..dice.below(5) {
                bounds.push((dice.atom(), dice.atom(), dice.below(2) == 0));
            }
            let holds = |at: &[i128; 3], (x, y, lt): &(Val, Val, bool)| {
                Some(value_at(x, at)? + i128::from(*lt) <= value_at(y, at)?)
            };
            let scope: Vec<Goal> = bounds
                .iter()
                .map(|(x, y, lt)| Goal {
                    tr: if *lt { TraitRef::Lt } else { TraitRef::Le },
                    args: vec![GArg::Val(x.clone()), GArg::Val(y.clone())],
                })
                .collect();
            let within: Vec<_> = points
                .iter()
                .filter(|at| bounds.iter().all(|b| holds(at, b) == Some(true)))
                .collect();
            for depth in [0, 1, 1, 2] {
                let x = dice.value(depth);
                // one expression on both sides is rare unless it is asked for
                let y = match dice.below(4) {
                    0 => x.clone(),
                    1 => {
                        let more = Val::Nat(dice.below(3));
                        let y = Val::Op(ValOp::Add, vec![x.clone(), more]);
                        y.normalize().unwrap_or(y)
                    }
                    _ => dice.value(depth),
                };
                let goal = (x, y, dice.below(2) == 0);
                let wrong = within.iter().find(|at| holds(at, &goal) == Some(false));
                let facts = Facts::new(&scope, [&goal.0, &goal.1]);
                assert!(facts.hold(&goal.0, &goal.0, 0), "{:?}", goal.0);
                if !facts.hold(&goal.0, &goal.1, goal.2.into()) {
                    open += 1;
                    continue;
                }
                proved += 1;
                assert_eq!(wrong, None, "{bounds:?} do not prove {goal:?}");
            }
        }
        // or the test shows nothing
        assert!(proved > 1000 && open > 1000, "{proved} {open}");
    }
}
