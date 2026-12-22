//! What grows without end. A type may not hold itself at ever bigger types
//! (`#recursive_groups`), and a generic fn may not call itself at them
//! (`#no_growing_recursion`): both would need infinitely many copies.
//!
//! Here is the graph of the first, which canonical text needs before it
//! walks the parts of a type, and what monomorphization knows of a copy: the
//! code that a method call runs, and what tells its copies apart.

use std::collections::HashSet;

use crate::builtins::{BuiltinId, intrinsic};
use crate::ir::{Expr, ExprKind as E, FnRef};
use crate::resolve::{ItemId, ItemKind, Owner, Resolution};
use crate::ty::{Adt, GArg, Goal, ParamId, Subst, TraitRef, Ty, Val};
use crate::typeck::Typed;
use crate::typeck::lookup::{Proof, Solver};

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
    let (index, mut subst) = match found.proof {
        Proof::Impl { index, subst } => (index, subst),
        Proof::FnCanonical => return Some(MethodCode::Builtin(intrinsic("canonical")?)),
        Proof::Scope | Proof::Fact => return Some(MethodCode::Bound),
    };
    let imp = &typed.impls[index];
    let own = &targs[n..];
    let Some(&e) = imp.entries.get(&mi) else {
        let template = typed.trait_bodies.get(&method)?;
        let E::Closure(def) = &template.kind else {
            return None;
        };
        let params: Vec<ParamId> = tinfo.params.iter().chain(&def.forall).copied().collect();
        return Some(MethodCode::Fn {
            key: Key::Auto(method, targs.to_vec()),
            owner: Owner::TraitBody(method),
            template,
            subst: params.iter().copied().zip(targs.iter().cloned()).collect(),
            params,
        });
    };
    let template = typed.impl_entries.get(&(imp.item, e))?;
    if let E::Func(FnRef::Builtin { id, .. }) = &template.kind {
        return Some(MethodCode::Builtin(*id));
    }
    let E::Closure(def) = &template.kind else {
        return None;
    };
    subst.extend(def.forall.iter().copied().zip(own.iter().cloned()));
    let args = imp
        .forall
        .iter()
        .map(|p| subst.get(p).cloned().unwrap_or(GArg::Ty(Ty::Error)))
        .chain(own.iter().cloned())
        .collect();
    Some(MethodCode::Fn {
        key: Key::Entry(imp.item, e, args),
        owner: Owner::ImplEntry(imp.item, e),
        template,
        params: imp.forall.iter().chain(&def.forall).copied().collect(),
        subst,
    })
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
