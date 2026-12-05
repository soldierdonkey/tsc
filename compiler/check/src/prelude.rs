//! The built-ins' signatures, and the traits behind them with the built-in
//! types that implement each (`#builtins`).
//!
//! Provisional: the prelude's traits are not designed yet
//! (`#open_prelude_traits`), so this hard-coded table stands in for them.
//! Only the interpreter may hard-code them (Shortcuts, in the todo
//! programs-provisional-interpreter). The trait names are the spec's
//! working names; how each built-in runs is in `eval`.

use std::collections::HashMap;

use syntax::token::NumType;

use crate::builtins::{BuiltinId, lookup as builtin};
use crate::ty::{Adt, FnTy, GArg, Goal, Kind, ParamId, Params, TraitRef, Ty, Val, ValOp, num};

/// A trait of the built-ins. The names are working names
/// (`#open_prelude_traits`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BTrait {
    PartialEq,
    PartialOrd,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Pow,
    Powf,
    Abs,
    Neg,
    Zero,
    One,
    /// min, max and clamp. Provisional: whether they move to Ord is open
    /// (`#open_prelude_traits`), so this name is the interpreter's own.
    MinMax,
    Bits,
    Widen,
    TryAs,
    Wrap,
    Parse,
    ToString,
    /// bineq's trait, which has no name yet (`#bineq`).
    Bineq,
    Canonical,
    Get,
    Unwrap,
    MapItems,
    Fold,
    Zip,
}

impl BTrait {
    pub fn name(self) -> &'static str {
        match self {
            BTrait::PartialEq => "PartialEq",
            BTrait::PartialOrd => "PartialOrd",
            BTrait::Add => "Add",
            BTrait::Subtract => "Subtract",
            BTrait::Multiply => "Multiply",
            BTrait::Divide => "Divide",
            BTrait::Remainder => "Remainder",
            BTrait::Pow => "Pow",
            BTrait::Powf => "Powf",
            BTrait::Abs => "Abs",
            BTrait::Neg => "Neg",
            BTrait::Zero => "Zero",
            BTrait::One => "One",
            BTrait::MinMax => "MinMax",
            BTrait::Bits => "Bits",
            BTrait::Widen => "Widen",
            BTrait::TryAs => "TryAs",
            BTrait::Wrap => "Wrap",
            BTrait::Parse => "Parse",
            BTrait::ToString => "ToString",
            BTrait::Bineq => "Bineq",
            BTrait::Canonical => "Canonical",
            BTrait::Get => "Get",
            BTrait::Unwrap => "Unwrap",
            BTrait::MapItems => "MapItems",
            BTrait::Fold => "Fold",
            BTrait::Zip => "Zip",
        }
    }

    /// How many of its parameters are inputs; the rest are outputs
    /// (`#trait_inputs`).
    pub fn inputs(self) -> usize {
        match self {
            BTrait::Widen | BTrait::TryAs | BTrait::Wrap => 2,
            BTrait::Get | BTrait::Unwrap | BTrait::Fold => 1,
            BTrait::MapItems => 2,
            BTrait::Zip => 3,
            _ => 1,
        }
    }
}

/// What lookup found for a goal on a built-in trait.
pub enum Lookup {
    /// The impl's outputs, and the goals its bounds still need.
    Found {
        outputs: Vec<GArg>,
        needs: Vec<Goal>,
    },
    NotFound,
}

fn found(outputs: Vec<GArg>) -> Lookup {
    Lookup::Found {
        outputs,
        needs: Vec::new(),
    }
}

fn needs_each(t: BTrait, items: Vec<&Ty>) -> Lookup {
    Lookup::Found {
        outputs: Vec::new(),
        needs: items
            .into_iter()
            .map(|i| Goal {
                tr: TraitRef::Builtin(t),
                args: vec![GArg::Ty(i.clone())],
            })
            .collect(),
    }
}

fn arg_ty(args: &[GArg], i: usize) -> Option<&Ty> {
    args.get(i).and_then(GArg::as_ty)
}

/// Finds the built-in impl for a goal's inputs (`#lookup_by_inputs`).
pub fn lookup(t: BTrait, inputs: &[GArg]) -> Lookup {
    let Some(x) = arg_ty(inputs, 0) else {
        return Lookup::NotFound;
    };
    let numeric = |t: &Ty| matches!(t, Ty::Num(_));
    let yes = |b: bool| {
        if b {
            found(Vec::new())
        } else {
            Lookup::NotFound
        }
    };
    match t {
        BTrait::PartialEq | BTrait::Canonical => match x {
            Ty::Num(_) | Ty::Bool | Ty::Char | Ty::Str | Ty::Unit => found(Vec::new()),
            Ty::Adt(Adt::ParseError, _) => found(Vec::new()),
            Ty::Adt(
                Adt::List | Adt::Array | Adt::Option | Adt::Result | Adt::Pair | Adt::Box,
                args,
            ) => needs_each(t, args.iter().filter_map(GArg::as_ty).collect()),
            // #function_canonical_impl; no function type has ==
            Ty::Fn(_) => yes(t == BTrait::Canonical),
            _ => Lookup::NotFound,
        },
        BTrait::PartialOrd
        | BTrait::Subtract
        | BTrait::Multiply
        | BTrait::Divide
        | BTrait::Remainder
        | BTrait::Pow
        | BTrait::Abs
        | BTrait::Zero
        | BTrait::One
        | BTrait::MinMax => yes(numeric(x)),
        BTrait::Add => yes(numeric(x) || *x == Ty::Str),
        BTrait::Powf => yes(matches!(x, Ty::Num(k) if k.is_float())),
        BTrait::Neg => yes(matches!(x, Ty::Num(k) if num::is_signed(*k))),
        // #bitwise_stack_types: the fixed-size integers and the size types
        BTrait::Bits => yes(matches!(x, Ty::Num(k) if num::is_int(*k) && !num::is_big(*k))),
        BTrait::Bineq => yes(matches!(x, Ty::Num(_) | Ty::Bool | Ty::Char)),
        BTrait::Parse => yes(matches!(x, Ty::Num(_) | Ty::Bool | Ty::Char)),
        BTrait::ToString => yes(matches!(
            x,
            Ty::Num(_) | Ty::Bool | Ty::Char | Ty::Str | Ty::Unit
        )),
        BTrait::Widen | BTrait::TryAs | BTrait::Wrap => {
            let Some(from) = arg_ty(inputs, 1) else {
                return Lookup::NotFound;
            };
            yes(cast_pair(t, x, from))
        }
        BTrait::Get => match x {
            Ty::Adt(Adt::List | Adt::Array, args) => found(vec![args[0].clone()]),
            _ => Lookup::NotFound,
        },
        BTrait::Unwrap => match x {
            Ty::Adt(Adt::Box, args) => found(vec![args[0].clone()]),
            _ => Lookup::NotFound,
        },
        BTrait::Fold => match x {
            Ty::Adt(Adt::Array, args) => found(vec![args[0].clone()]),
            _ => Lookup::NotFound,
        },
        BTrait::MapItems => {
            let (Ty::Adt(Adt::Array, args), Some(Ty::Fn(f))) = (x, arg_ty(inputs, 1)) else {
                return Lookup::NotFound;
            };
            if !f.forall.is_empty()
                || f.params.len() != 1
                || args[0] != GArg::Ty(f.params[0].clone())
            {
                return Lookup::NotFound;
            }
            found(vec![GArg::Ty(Ty::Adt(
                Adt::Array,
                vec![GArg::Ty(f.output.clone()), args[1].clone()],
            ))])
        }
        BTrait::Zip => {
            let (Ty::Adt(Adt::Array, a), Some(Ty::Adt(Adt::Array, b)), Some(Ty::Fn(f))) =
                (x, arg_ty(inputs, 1), arg_ty(inputs, 2))
            else {
                return Lookup::NotFound;
            };
            if a[1] != b[1]
                || !f.forall.is_empty()
                || f.params.len() != 2
                || a[0] != GArg::Ty(f.params[0].clone())
                || b[0] != GArg::Ty(f.params[1].clone())
            {
                return Lookup::NotFound;
            }
            found(vec![GArg::Ty(Ty::Adt(
                Adt::Array,
                vec![GArg::Ty(f.output.clone()), a[1].clone()],
            ))])
        }
    }
}

/// Where a numerical type sits in its family, for `#as_widens`.
fn family(t: NumType) -> (u8, u8) {
    use NumType::*;
    match t {
        U8 => (0, 0),
        U16 => (0, 1),
        U32 => (0, 2),
        Usize => (0, 3),
        U64 => (0, 4),
        U128 => (0, 5),
        U256 => (0, 6),
        Ubig => (0, 7),
        I8 => (1, 0),
        I16 => (1, 1),
        I32 => (1, 2),
        Isize => (1, 3),
        I64 => (1, 4),
        I128 => (1, 5),
        I256 => (1, 6),
        Ibig => (1, 7),
        F32 => (2, 0),
        F64 => (2, 1),
        F128 => (2, 2),
        F256 => (2, 3),
    }
}

/// Whether every value of an unsigned type fits a signed one, at every
/// target width: u32 into i64, but usize into isize at no width
/// (`#size_types_checked_at_32`).
fn unsigned_into_signed(u: NumType, i: NumType) -> bool {
    use NumType::*;
    let most = match u {
        U8 => 8,
        U16 => 16,
        U32 => 32,
        Usize | U64 => 64,
        U128 => 128,
        U256 => 256,
        _ => return false,
    };
    let least = match i {
        I8 => 8,
        I16 => 16,
        I32 | Isize => 32,
        I64 => 64,
        I128 => 128,
        I256 => 256,
        _ => return false,
    };
    most < least
}

/// Whether a cast trait has an impl for the pair `[Trait To From]`.
///
/// Provisional: which pairs have impls is open (`#open_widen_pairs`).
/// Widen follows `#as_widens` and `#widen_impls`, takes an unsigned type
/// to a signed type wider than it on every target, as the spec's own
/// examples do with u32 to i64 (`#omitted_type_arguments`), and takes char
/// to every
/// unsigned type from u32 up, and to ibig. TryAs goes between any two
/// integers, between any two floats, and from any integer to char. Wrap
/// goes from any integer to any integer but the big types (`#wrap`).
fn cast_pair(t: BTrait, to: &Ty, from: &Ty) -> bool {
    match t {
        BTrait::Widen => match (to, from) {
            (Ty::Num(a), Ty::Num(b)) => {
                let (fa, ra) = family(*a);
                let (fb, rb) = family(*b);
                (fa == fb && ra >= rb)
                    || (*a == NumType::Ibig && fb == 0)
                    || (fa == 1 && fb == 0 && unsigned_into_signed(*b, *a))
            }
            (Ty::Num(a), Ty::Char) => {
                let (fa, ra) = family(*a);
                (fa == 0 && ra >= 2) || *a == NumType::Ibig
            }
            _ => false,
        },
        BTrait::TryAs => match (to, from) {
            (Ty::Num(a), Ty::Num(b)) => a.is_float() == b.is_float(),
            (Ty::Char, Ty::Num(b)) => !b.is_float(),
            _ => false,
        },
        BTrait::Wrap => match (to, from) {
            (Ty::Num(a), Ty::Num(b)) => !a.is_float() && !num::is_big(*a) && !b.is_float(),
            _ => false,
        },
        _ => false,
    }
}

/// The signature of each built-in function and special form, built once.
/// list, array and value_of have no single type and are checked by the
/// type pass itself (`#list_array_not_values`, `#value_of`).
pub struct Sigs {
    pub sigs: HashMap<BuiltinId, FnTy>,
    /// The trait a built-in is the method of, if any (`#operators_are_methods`).
    pub traits: HashMap<BuiltinId, BTrait>,
}

struct B<'a> {
    params: &'a mut Params,
    out: Sigs,
}

fn goal(t: BTrait, args: &[&Ty]) -> Goal {
    Goal {
        tr: TraitRef::Builtin(t),
        args: args.iter().map(|t| GArg::Ty((*t).clone())).collect(),
    }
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

    fn method(&mut self, name: &str, t: BTrait, f: FnTy) {
        let id = builtin(name).unwrap_or_else(|| panic!("{name} is a built-in"));
        self.out.traits.insert(id, t);
        self.out.sigs.insert(id, f);
    }

    /// `[[forall T with [Trait T]] params... -> output]`, where `shape`
    /// builds the parameter and output types from T.
    fn unary_trait(&mut self, name: &str, t: BTrait, shape: impl Fn(&Ty) -> (Vec<Ty>, Ty)) {
        let (p, ty) = self.param("T");
        let (params, output) = shape(&ty);
        self.method(
            name,
            t,
            FnTy {
                forall: vec![p],
                bounds: vec![goal(t, &[&ty])],
                params,
                optional: 0,
                output,
            },
        );
    }
}

impl Sigs {
    pub fn new(params: &mut Params) -> Sigs {
        let mut b = B {
            params,
            out: Sigs {
                sigs: HashMap::new(),
                traits: HashMap::new(),
            },
        };
        let u32t = Ty::Num(NumType::U32);
        let usize_t = Ty::Num(NumType::Usize);
        // #comparison
        b.unary_trait("==", BTrait::PartialEq, |t| {
            (vec![t.clone(), t.clone()], Ty::Bool)
        });
        b.unary_trait("bineq", BTrait::Bineq, |t| {
            (vec![t.clone(), t.clone()], Ty::Bool)
        });
        for op in ["<", ">", "<=", ">="] {
            b.unary_trait(op, BTrait::PartialOrd, |t| {
                (vec![t.clone(), t.clone()], Ty::Bool)
            });
        }
        // #arithmetic
        for (op, t) in [
            ("+", BTrait::Add),
            ("-", BTrait::Subtract),
            ("*", BTrait::Multiply),
            ("/", BTrait::Divide),
            ("%", BTrait::Remainder),
            ("powf", BTrait::Powf),
            ("min", BTrait::MinMax),
            ("max", BTrait::MinMax),
        ] {
            b.unary_trait(op, t, |x| (vec![x.clone(), x.clone()], x.clone()));
        }
        b.unary_trait("pow", BTrait::Pow, |x| {
            (vec![x.clone(), Ty::Num(NumType::U32)], x.clone())
        });
        b.unary_trait("clamp", BTrait::MinMax, |x| {
            (vec![x.clone(), x.clone(), x.clone()], x.clone())
        });
        b.unary_trait("abs", BTrait::Abs, |x| (vec![x.clone()], x.clone()));
        b.unary_trait("neg", BTrait::Neg, |x| (vec![x.clone()], x.clone()));
        b.unary_trait("zero", BTrait::Zero, |x| (vec![], x.clone()));
        b.unary_trait("one", BTrait::One, |x| (vec![], x.clone()));
        // #boolean_logic: plain functions on bool (#logic_not_methods)
        b.add("not", plain(vec![Ty::Bool], Ty::Bool));
        for op in ["and", "or", "xor"] {
            b.add(op, plain(vec![Ty::Bool, Ty::Bool], Ty::Bool));
        }
        // #bitwise
        b.unary_trait("bit_not", BTrait::Bits, |x| (vec![x.clone()], x.clone()));
        for op in ["bit_and", "bit_or", "bit_xor"] {
            b.unary_trait(op, BTrait::Bits, |x| {
                (vec![x.clone(), x.clone()], x.clone())
            });
        }
        for op in ["shl", "shr"] {
            // #shift_amount: n is optional, and defaults to 1
            let (p, x) = b.param("T");
            b.method(
                op,
                BTrait::Bits,
                FnTy {
                    forall: vec![p],
                    bounds: vec![goal(BTrait::Bits, &[&x])],
                    params: vec![x.clone(), u32t.clone()],
                    optional: 1,
                    output: x,
                },
            );
        }
        // #casting: the target first, then the source (#casts_are_methods)
        for (op, t) in [
            ("as", BTrait::Widen),
            ("try_as", BTrait::TryAs),
            ("wrap", BTrait::Wrap),
        ] {
            let (to, to_t) = b.param("To");
            let (from, from_t) = b.param("From");
            let output = if t == BTrait::TryAs {
                Ty::option(to_t.clone())
            } else {
                to_t.clone()
            };
            b.method(
                op,
                t,
                FnTy {
                    forall: vec![to, from],
                    bounds: vec![goal(t, &[&to_t, &from_t])],
                    params: vec![from_t],
                    optional: 0,
                    output,
                },
            );
        }
        b.unary_trait("parse", BTrait::Parse, |x| {
            (
                vec![Ty::Str],
                Ty::Adt(
                    Adt::Result,
                    vec![
                        GArg::Ty(x.clone()),
                        GArg::Ty(Ty::Adt(Adt::ParseError, vec![])),
                    ],
                ),
            )
        });
        b.unary_trait("to_string", BTrait::ToString, |x| {
            (vec![x.clone()], Ty::Str)
        });
        b.unary_trait("canonical", BTrait::Canonical, |x| {
            (vec![x.clone()], Ty::Str)
        });
        // #get_trait: [Get C T] given C
        {
            let (c, ct) = b.param("C");
            let (t, tt) = b.param("T");
            b.method(
                "get",
                BTrait::Get,
                FnTy {
                    forall: vec![c, t],
                    bounds: vec![goal(BTrait::Get, &[&ct, &tt])],
                    params: vec![ct, usize_t.clone()],
                    optional: 0,
                    output: Ty::option(tt),
                },
            );
        }
        // #box_function, #unbox: [Unwrap B T] given B
        {
            let (t, tt) = b.param("T");
            b.add("box", generic(vec![t], vec![tt.clone()], Ty::boxed(tt)));
            let (bp, bt) = b.param("B");
            let (t, tt) = b.param("T");
            b.method(
                "unbox",
                BTrait::Unwrap,
                FnTy {
                    forall: vec![bp, t],
                    bounds: vec![goal(BTrait::Unwrap, &[&bt, &tt])],
                    params: vec![bt],
                    optional: 0,
                    output: tt,
                },
            );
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
        // #map_fold_zip_traits
        {
            let (c, ct) = b.param("C");
            let (f, ft) = b.param("F");
            let (o, ot) = b.param("Out");
            b.method(
                "map",
                BTrait::MapItems,
                FnTy {
                    forall: vec![c, f, o],
                    bounds: vec![goal(BTrait::MapItems, &[&ct, &ft, &ot])],
                    params: vec![ct, ft],
                    optional: 0,
                    output: ot,
                },
            );
            let (c, ct) = b.param("C");
            let (t, tt) = b.param("T");
            let (u, ut) = b.param("U");
            b.method(
                "fold",
                BTrait::Fold,
                FnTy {
                    forall: vec![c, t, u],
                    bounds: vec![goal(BTrait::Fold, &[&ct, &tt])],
                    params: vec![ct, ut.clone(), Ty::func(vec![ut.clone(), tt], ut.clone())],
                    optional: 0,
                    output: ut,
                },
            );
            let (a, at) = b.param("A");
            let (bp, bt) = b.param("B");
            let (f, ft) = b.param("F");
            let (o, ot) = b.param("Out");
            b.method(
                "zip",
                BTrait::Zip,
                FnTy {
                    forall: vec![a, bp, f, o],
                    bounds: vec![goal(BTrait::Zip, &[&at, &bt, &ft, &ot])],
                    params: vec![at, bt, ft],
                    optional: 0,
                    output: ot,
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

    #[test]
    fn widening_pairs() {
        // #as_widens
        use NumType::*;
        let w = |to, from| cast_pair(BTrait::Widen, &Ty::Num(to), &Ty::Num(from));
        assert!(w(I64, I32));
        assert!(w(I64, U32));
        assert!(!w(I64, Usize));
        assert!(!w(U8, I32));
        assert!(w(Usize, U32));
        assert!(w(U64, Usize));
        assert!(!w(Usize, U64));
        assert!(!w(Isize, Usize));
        assert!(w(Ibig, U64));
        assert!(!w(U64, Ubig));
        assert!(w(U32, U32));
        assert!(cast_pair(BTrait::Widen, &Ty::Num(U32), &Ty::Char));
    }
}
