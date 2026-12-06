//! The signatures of the built-in functions that are not trait methods,
//! and of the special forms (`#builtins`, `#prelude_contents`): what the
//! prelude's source cannot express.
//!
//! The trait methods, the operators among them, are declared in the
//! prelude, `std/prelude.tsc` (`#prelude`), and checked like any program's
//! traits; their intrinsic impl entries run in `eval` (`#intrinsic`).

use std::collections::HashMap;

use syntax::token::NumType;

use crate::builtins::{BuiltinId, lookup as builtin};
use crate::ty::{Adt, FnTy, GArg, Goal, Kind, ParamId, Params, TraitRef, Ty, Val, ValOp};

/// The signature of each built-in function and special form, built once.
/// list, array and value_of have no single type and are checked by the
/// type pass itself (`#list_array_not_values`, `#value_of`).
pub struct Sigs {
    pub sigs: HashMap<BuiltinId, FnTy>,
}

struct B<'a> {
    params: &'a mut Params,
    out: Sigs,
}

impl B<'_> {
    fn param(&mut self, name: &str) -> (ParamId, Ty) {
        let p = self.params.add(name, Kind::Type);
        (p, Ty::Param(p))
    }

    fn vparam(&mut self, name: &str) -> (ParamId, Val) {
        let p = self.params.add(name, Kind::Usize);
        (p, Val::Param(p))
    }

    fn add(&mut self, name: &str, f: FnTy) {
        let id = builtin(name).unwrap_or_else(|| panic!("{name} is a built-in"));
        self.out.sigs.insert(id, f);
    }
}

impl Sigs {
    pub fn new(params: &mut Params) -> Sigs {
        let mut b = B {
            params,
            out: Sigs {
                sigs: HashMap::new(),
            },
        };
        let usize_t = Ty::Num(NumType::Usize);
        // #boolean_logic: plain functions on bool (#logic_not_methods)
        b.add("not", plain(vec![Ty::Bool], Ty::Bool));
        for op in ["and", "or", "xor"] {
            b.add(op, plain(vec![Ty::Bool, Ty::Bool], Ty::Bool));
        }
        // #box_function
        {
            let (t, tt) = b.param("T");
            b.add("box", generic(vec![t], vec![tt.clone()], Ty::boxed(tt)));
        }
        // #fill_and_build: N first, so a call can give it alone
        {
            let (n, nv) = b.vparam("N");
            let (t, tt) = b.param("T");
            b.add(
                "fill",
                generic(vec![n, t], vec![tt.clone()], Ty::array(tt, nv)),
            );
            let (n, nv) = b.vparam("N");
            let (t, tt) = b.param("T");
            b.add(
                "build",
                generic(
                    vec![n, t],
                    vec![Ty::func(vec![usize_t.clone()], tt.clone())],
                    Ty::array(tt, nv),
                ),
            );
        }
        // #to_list_to_array
        {
            let (t, tt) = b.param("T");
            let (n, nv) = b.vparam("N");
            b.add(
                "to_list",
                generic(vec![t, n], vec![Ty::array(tt.clone(), nv)], Ty::list(tt)),
            );
            let (n, nv) = b.vparam("N");
            let (t, tt) = b.param("T");
            b.add(
                "to_array",
                generic(
                    vec![n, t],
                    vec![Ty::list(tt.clone())],
                    Ty::option(Ty::array(tt, nv)),
                ),
            );
        }
        // #head_rest_append
        {
            let lt0 = |nv: &Val| Goal {
                tr: TraitRef::Lt,
                args: vec![GArg::Val(Val::Nat(0)), GArg::Val(nv.clone())],
            };
            let (t, tt) = b.param("T");
            let (n, nv) = b.vparam("N");
            b.add(
                "head",
                FnTy {
                    forall: vec![t, n],
                    bounds: vec![lt0(&nv)],
                    params: vec![Ty::array(tt.clone(), nv)],
                    optional: 0,
                    output: tt,
                },
            );
            let (t, tt) = b.param("T");
            let (n, nv) = b.vparam("N");
            let less = Val::Op(ValOp::Sub, vec![nv.clone(), Val::Nat(1)]);
            b.add(
                "rest",
                FnTy {
                    forall: vec![t, n],
                    bounds: vec![lt0(&nv)],
                    params: vec![Ty::array(tt.clone(), nv)],
                    optional: 0,
                    output: Ty::array(tt, less),
                },
            );
            let (t, tt) = b.param("T");
            let (n, nv) = b.vparam("N");
            let (m, mv) = b.vparam("M");
            let sum = Val::Op(ValOp::Add, vec![nv.clone(), mv.clone()])
                .normalize()
                .unwrap();
            b.add(
                "append",
                generic(
                    vec![t, n, m],
                    vec![Ty::array(tt.clone(), nv), Ty::array(tt.clone(), mv)],
                    Ty::array(tt, sum),
                ),
            );
        }
        // #take_drop_split
        for op in ["take", "drop", "split"] {
            let (n, nv) = b.vparam("N");
            let (m, mv) = b.vparam("M");
            let (t, tt) = b.param("T");
            let sum = Val::Op(ValOp::Add, vec![nv.clone(), mv.clone()])
                .normalize()
                .unwrap();
            let first = Ty::array(tt.clone(), nv);
            let last = Ty::array(tt.clone(), mv);
            let output = match op {
                "take" => first,
                "drop" => last,
                _ => Ty::Adt(Adt::Pair, vec![GArg::Ty(first), GArg::Ty(last)]),
            };
            b.add(op, generic(vec![n, m, t], vec![Ty::array(tt, sum)], output));
        }
        // #at_set_set_at
        {
            let lt = |iv: &Val, nv: &Val| Goal {
                tr: TraitRef::Lt,
                args: vec![GArg::Val(iv.clone()), GArg::Val(nv.clone())],
            };
            let (i, iv) = b.vparam("I");
            let (t, tt) = b.param("T");
            let (n, nv) = b.vparam("N");
            b.add(
                "at",
                FnTy {
                    forall: vec![i, t, n],
                    bounds: vec![lt(&iv, &nv)],
                    params: vec![Ty::array(tt.clone(), nv)],
                    optional: 0,
                    output: tt,
                },
            );
            let (t, tt) = b.param("T");
            let (n, nv) = b.vparam("N");
            let arr = Ty::array(tt.clone(), nv);
            b.add(
                "set",
                generic(
                    vec![t, n],
                    vec![arr.clone(), usize_t.clone(), tt],
                    Ty::option(arr),
                ),
            );
            let (i, iv) = b.vparam("I");
            let (t, tt) = b.param("T");
            let (n, nv) = b.vparam("N");
            let arr = Ty::array(tt.clone(), nv.clone());
            b.add(
                "set_at",
                FnTy {
                    forall: vec![i, t, n],
                    bounds: vec![lt(&iv, &nv)],
                    params: vec![arr.clone(), tt],
                    optional: 0,
                    output: arr,
                },
            );
        }
        // #output_and_failure, #canonical_of: special forms, only called
        b.add("print", plain(vec![Ty::Str], Ty::Unit));
        b.add(
            "panic",
            FnTy {
                forall: vec![],
                bounds: vec![],
                params: vec![Ty::Str],
                optional: 1,
                output: Ty::Never,
            },
        );
        b.add(
            "assert",
            FnTy {
                forall: vec![],
                bounds: vec![],
                params: vec![Ty::Bool, Ty::Str],
                optional: 1,
                output: Ty::Unit,
            },
        );
        {
            let (t, tt) = b.param("T");
            b.add(
                "assert_eq",
                FnTy {
                    forall: vec![t],
                    bounds: vec![],
                    params: vec![tt.clone(), tt, Ty::Str],
                    optional: 1,
                    output: Ty::Unit,
                },
            );
            let (t, tt) = b.param("T");
            b.add("debug", generic(vec![t], vec![tt], Ty::Unit));
            let (t, tt) = b.param("T");
            b.add("canonical_of", generic(vec![t], vec![tt], Ty::Str));
        }
        b.out
    }

    pub fn get(&self, id: BuiltinId) -> Option<&FnTy> {
        self.sigs.get(&id)
    }
}

fn plain(params: Vec<Ty>, output: Ty) -> FnTy {
    FnTy {
        forall: vec![],
        bounds: vec![],
        params,
        optional: 0,
        output,
    }
}

fn generic(forall: Vec<ParamId>, params: Vec<Ty>, output: Ty) -> FnTy {
    FnTy {
        forall,
        bounds: vec![],
        params,
        optional: 0,
        output,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtins::{BUILTINS, BuiltinKind};

    #[test]
    fn every_builtin_function_has_a_signature() {
        let mut params = Params::default();
        let sigs = Sigs::new(&mut params);
        for (i, b) in BUILTINS.iter().enumerate() {
            let id = BuiltinId(i as u16);
            let needs = matches!(b.kind, BuiltinKind::Function | BuiltinKind::SpecialForm)
                && b.name != "value_of";
            assert_eq!(sigs.get(id).is_some(), needs, "{}", b.name);
        }
    }
}
