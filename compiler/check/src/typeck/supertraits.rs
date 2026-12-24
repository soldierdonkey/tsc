//! The check that no trait is its own supertrait, however far up
//! (`#supertrait_cycles`), and the check that an impl has every supertrait of
//! its trait (`#supertraits_required`), with which of the failures get a report.

use std::collections::{HashMap, HashSet};

use syntax::ast::ItemKind as AstItem;
use syntax::diag::{Diagnostic, category};

use super::Checker;
use super::lookup::{Lack, Proof};
use crate::deps::{reach, shortest_cycle};
use crate::resolve::ItemId;
use crate::ty::{self, Goal, TraitRef};

impl Checker<'_> {
    /// Reports the traits that reach themselves (`#supertrait_cycles`), and cuts
    /// each cycle. `read` has the supertraits of each of the `traits`, which are
    /// in file order. What the arguments are makes no difference.
    ///
    /// Each group of traits that reach each other is reported once, at the first
    /// of them, with the shortest cycle from it, as [`Dependencies::check`] does
    /// for defines. Any supertrait inside the group may be the mistake, so each
    /// is unknown from here on. Those that lead out of it stay.
    ///
    /// [`Dependencies::check`]: crate::deps::Dependencies::check
    pub(super) fn cut_cycles(&mut self, traits: &[ItemId], read: &mut [Vec<Goal>]) {
        let index: HashMap<ItemId, usize> = traits.iter().copied().zip(0..).collect();
        let to = |g: &Goal| match g.tr {
            TraitRef::Item(t) => Some(index[&t]),
            _ => None,
        };
        let edges = |sups: &Vec<Goal>| sups.iter().filter_map(to).collect();
        let edges: Vec<Vec<usize>> = read.iter().map(edges).collect();

        // Those that lead to no cycle are taken off, from the top down. In a
        // right program that is all of them
        let mut users = vec![Vec::new(); traits.len()];
        for (i, to) in edges.iter().enumerate() {
            to.iter().for_each(|&j| users[j].push(i));
        }
        let mut left: Vec<usize> = edges.iter().map(Vec::len).collect();
        let mut done: Vec<usize> = (0..left.len()).filter(|&i| left[i] == 0).collect();
        while let Some(j) = done.pop() {
            for &i in &users[j] {
                left[i] -= 1;
                if left[i] == 0 {
                    done.push(i);
                }
            }
        }

        let mut reported = vec![false; traits.len()];
        for x in (0..traits.len()).filter(|&i| left[i] > 0) {
            if reported[x] {
                continue;
            }
            // it may only lead to one
            let Some(cycle) = shortest_cycle(&edges, x) else {
                continue;
            };
            let names = cycle.iter().map(|&i| &self.res.item(traits[i]).name[..]);
            let names = names.collect::<Vec<_>>().join(" -> ");
            let message = format!("supertrait cycle {names}");
            self.error(category::CYCLE, self.res.item(traits[x]).span, message);
            let (up, down) = (reach(&edges, &[x], false), reach(&edges, &[x], true));
            let group = |i: usize| up[i] && down[i];
            for i in (0..traits.len()).filter(|&i| group(i)) {
                reported[i] = true;
                for g in &mut read[i] {
                    if to(g).is_some_and(group) {
                        g.tr = TraitRef::Error;
                    }
                }
            }
        }
    }

    /// Checks that each impl has every supertrait of its trait, those further up
    /// too (`#supertraits_required`): each is a goal, proved from the impl's own
    /// bounds and the impls of the program. All of those have been read.
    ///
    /// The header is not in scope, or the impl would vouch for itself. Nor is it
    /// a goal being proved (`#goal_stack`), so the impl of a supertrait may count
    /// on this impl.
    ///
    /// With no report here, a goal that impls prove with no bound in scope has
    /// all its supertraits proved so too. That goes by induction on how high the
    /// proof is. What the impl's bounds need is lower, so what they imply holds,
    /// and the check of the impl made each supertrait from that and the impls.
    /// With only the direct supertraits checked, the proof of one may be higher
    /// than that of the goal, and then nothing is known of what is above it.
    pub(super) fn check_supertraits(&mut self) {
        let mut walks = Vec::new();
        for i in 0..self.impls.len() {
            let goals = self.supertrait_goals(i);
            if !goals.is_empty() {
                walks.push(self.in_impl(i, |c, info| c.walk_supertraits(i, &info.header, goals)));
            }
        }
        if walks.iter().all(|w| w.proved) {
            return;
        }
        let reported = reported(&walks);
        for (w, walk) in walks.iter().enumerate() {
            let AstItem::Impl { header, .. } = &self.item_ast(self.impls[walk.index].item).kind
            else {
                unreachable!()
            };
            // two supertraits may need the same goal
            let mut missing: Vec<&Goal> = Vec::new();
            for (step, lack) in &walk.lacks {
                let known = |g: &&Goal| ty::same_goal(g, &lack.missing, &self.traits);
                if reported.contains(&(w, *step)) && !missing.iter().any(known) {
                    missing.push(&lack.missing);
                    self.diags.push(Diagnostic::error(
                        lack.category,
                        header.span,
                        lack.message.clone(),
                    ));
                }
            }
        }
        // The types of an impl may hold a value that its trait rules out, as
        // (- N 1) does where [Lt 0 N] fails. That follows from a report, here or
        // at an impl or a header that this one counts on, so the impl is refused.
        for walk in &walks {
            self.impls[walk.index].refused |=
                self.in_impl(walk.index, |c, info| c.breaks_a_fact(&info.header));
        }
    }

    /// Looks at the supertraits of an impl, from the direct ones up.
    ///
    /// It goes on from one only if an impl with bounds proves it. If a bound in
    /// scope does, what is above it is in scope too. If an impl with no bounds
    /// does, the check of that impl proves the same goals, from the impls alone.
    fn walk_supertraits(&self, index: usize, header: &Goal, direct: Vec<Goal>) -> Walk {
        let mut walk = Walk {
            index,
            direct: direct.len(),
            steps: direct.into_iter().map(Step::new).collect(),
            lacks: Vec::new(),
            proved: true,
        };
        let mut implied = None;
        let mut next = 0;
        while next < walk.steps.len() {
            let goal = walk.steps[next].goal.clone();
            match self.prove_supertrait(header.tr, &goal) {
                Ok(Proof::Impl { index, .. }) if !self.impls[index].bounds.is_empty() => {
                    // Only what the header implies, which ends where supertraits
                    // grow: #supertrait_bare_parameters is not checked yet
                    let implied =
                        implied.get_or_insert_with(|| ty::implied_by(header, &self.traits));
                    for g in self.required(&goal) {
                        let is_g = |h: &Goal| ty::same_goal(h, &g, &self.traits);
                        if !implied.iter().any(is_g) {
                            continue;
                        }
                        let step = walk.steps.iter().position(|s| is_g(&s.goal));
                        let step = step.unwrap_or_else(|| {
                            walk.steps.push(Step::new(g));
                            walk.steps.len() - 1
                        });
                        walk.steps[next].above.push(step);
                    }
                }
                Ok(proof) => walk.proved &= !matches!(proof, Proof::Meant),
                Err(lack) => {
                    walk.proved = false;
                    walk.lacks.push((next, lack));
                }
            }
            next += 1;
        }
        // which impls a failure further up follows from
        if walk.lacks.iter().any(|(step, _)| *step >= walk.direct) {
            for step in &mut walk.steps {
                if !step.above.is_empty() {
                    self.counts_on(&step.goal, &mut Vec::new(), &mut step.on);
                }
            }
        }
        walk
    }
}

/// What [`Checker::walk_supertraits`] found at one impl.
struct Walk {
    /// The impl.
    index: usize,
    /// How many of the steps are direct supertraits. They come first.
    direct: usize,
    steps: Vec<Step>,
    /// The supertraits that are not proved, by step.
    lacks: Vec<(usize, Lack)>,
    /// Whether every one is, and none is only [`Proof::Meant`].
    proved: bool,
}

/// A supertrait of an impl.
struct Step {
    goal: Goal,
    /// The steps that were reached from this one: its own supertraits.
    above: Vec<usize>,
    /// The impls that its proof counts on, if a supertrait further up is not
    /// proved.
    on: HashSet<usize>,
}

impl Step {
    fn new(goal: Goal) -> Step {
        Step {
            goal,
            above: Vec::new(),
            on: HashSet::new(),
        }
    }
}

impl Walk {
    /// Whether a step is reached with no proof on the way that counts on one of
    /// the `faulty` impls. The impl itself is not one of them.
    fn reaches(&self, step: usize, faulty: impl Fn(usize) -> bool) -> bool {
        let mut todo = Vec::from_iter(0..self.direct);
        let mut seen: HashSet<usize> = todo.iter().copied().collect();
        while let Some(s) = todo.pop() {
            if s == step {
                return true;
            }
            let Step { above, on, .. } = &self.steps[s];
            if !on.iter().any(|&i| i != self.index && faulty(i)) {
                todo.extend(above.iter().filter(|s| seen.insert(**s)));
            }
        }
        false
    }
}

/// A supertrait that an impl does not prove.
struct Fault {
    /// Its walk, and its step there.
    id: (usize, usize),
    /// The impl.
    index: usize,
    /// What is missing: the trait of the supertrait, and that of the goal which
    /// it needs and which fails. Lt and Le count as one, as an Le may need an Lt.
    traits: [TraitRef; 2],
}

/// The impls that have a fault, each with a trait that is missing.
type Marks = HashSet<(usize, TraitRef)>;

/// Which of the supertraits that are not proved get a report, each as a walk and
/// a step. A direct one always does. One further up may follow from what another
/// impl lacks, and one mistake has one report.
///
/// It follows from that if each way to it counts on the other impl, and both
/// lack the same trait. Then the other one has a report, or follows from a
/// third, so no trait is missing without one. The order of the impls makes no
/// difference.
fn reported(walks: &[Walk]) -> HashSet<(usize, usize)> {
    let fault = |w: usize, step: usize, lack: &Lack| {
        let walk: &Walk = &walks[w];
        let goals = [&walk.steps[step].goal, &lack.missing];
        Fault {
            id: (w, step),
            index: walk.index,
            traits: goals.map(|g| match g.tr {
                TraitRef::Le => TraitRef::Lt,
                tr => tr,
            }),
        }
    };
    let lacks = |(w, walk): (usize, &Walk)| {
        let faults = walk.lacks.iter().map(|(step, lack)| fault(w, *step, lack));
        faults.collect::<Vec<_>>()
    };
    let faults = walks.iter().enumerate().flat_map(lacks);
    let (direct, mut left): (Vec<_>, Vec<_>) = faults.partition(|f| f.id.1 < walks[f.id.0].direct);

    let marks = |f: &Fault| f.traits.map(|t| (f.index, t));
    let follows = |f: &Fault, from: &[&Marks]| {
        let faulty = |i| {
            let mut marks = f.traits.iter().map(|t| (i, *t));
            marks.any(|m| from.iter().any(|from| from.contains(&m)))
        };
        !walks[f.id.0].reaches(f.id.1, faulty)
    };
    let mut reported: HashSet<_> = direct.iter().map(|f| f.id).collect();
    // those that have a report, or follow from one that has
    let mut known: Marks = direct.iter().flat_map(marks).collect();
    loop {
        loop {
            let (explained, rest): (Vec<_>, _) =
                left.into_iter().partition(|f| follows(f, &[&known]));
            left = rest;
            if explained.is_empty() {
                break;
            }
            known.extend(explained.iter().flat_map(marks));
        }
        if left.is_empty() {
            return reported;
        }
        let all: Marks = left.iter().flat_map(marks).collect();
        let (mut own, mut rest): (Vec<_>, Vec<_>) =
            left.into_iter().partition(|f| !follows(f, &[&known, &all]));
        if own.is_empty() {
            let ends = loops(&rest, |f, g| follows(f, &[&known, &marks(g).into()]));
            (own, rest) = rest.into_iter().partition(|f| ends.contains(&f.id));
        }
        left = rest;
        reported.extend(own.iter().map(|f| f.id));
        known.extend(own.iter().flat_map(marks));
    }
}

/// Of faults that each follow from others, those that go in a loop and follow
/// from none outside it. One that follows only from several together counts as
/// a loop of its own. `follows` says whether one follows from another.
fn loops(faults: &[Fault], follows: impl Fn(&Fault, &Fault) -> bool) -> HashSet<(usize, usize)> {
    let next = |f: &Fault| {
        let next = faults.iter().filter(|g| follows(f, g)).map(|g| g.id);
        (f.id, next.collect::<Vec<_>>())
    };
    let next: HashMap<_, _> = faults.iter().map(next).collect();
    // each with all that it follows from, however far, and itself
    let behind = |f: &Fault| {
        let mut all = HashSet::from([f.id]);
        let mut todo = vec![f.id];
        while let Some(id) = todo.pop() {
            todo.extend(next[&id].iter().filter(|id| all.insert(**id)));
        }
        (f.id, all)
    };
    let behind: HashMap<_, _> = faults.iter().map(behind).collect();
    // what is behind one of those has no less behind it
    let ends = |id: &(usize, usize)| {
        let all = &behind[id];
        all.iter().all(|g| behind[g].len() == all.len())
    };
    behind.keys().copied().filter(ends).collect()
}
