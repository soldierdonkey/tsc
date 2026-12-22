//! Values at run time.
//!
//! Values are shared with `Rc`: they are acyclic, so reference counting
//! never leaks, and sharing cannot be observed (`#acyclic_values`). A
//! value holds no type: the typed IR gives the type wherever one is needed
//! (Types at run time, in compiler/README.md).
//!
//! Freeing a value never recurses (`#resource_panics`): [`Value`]'s `Drop`
//! moves the parts that only it holds onto a work list, so a long chain of
//! boxes is freed in a loop.

use std::rc::Rc;

use check::ir::{FnDef, FnRef};
use syntax::token::FancyPart;

use crate::bigint::BigInt;

#[derive(Clone, Debug)]
pub enum Value {
    Unit,
    Bool(bool),
    Char(char),
    /// An integer of any type up to 64 bits wide, `usize` and `isize`
    /// included (Size types, in compiler/README.md).
    /// i128 holds every such value, so a result is computed exactly and
    /// then checked against its type's range (`#integer_overflow`).
    Int(i128),
    /// An integer of u128, i128, u256 or i256, however small.
    Big(Rc<BigInt>),
    F32(f32),
    F64(f64),
    Str(Rc<str>),
    /// A struct, or a variant of an enum, the built-in ones included
    /// (Option, Result, Pair, ParseError).
    Data(Rc<Data>),
    /// A list or an array: the type tells them apart.
    Items(Rc<Vec<Value>>),
    Box(Rc<Value>),
    Func(Rc<Func>),
}

/// A struct's or variant's fields, in field order. A struct is variant 0.
#[derive(Clone, Debug)]
pub struct Data {
    pub variant: u32,
    pub fields: Vec<Value>,
}

/// A function value.
#[derive(Debug)]
pub enum Func {
    /// A function known where it was written: an instance, a built-in, a
    /// constructor, an accessor or a `value_of`.
    Static(FnRef),
    /// A fn literal with the values it captured, in the order of
    /// `def.captures` (`#closures`). A named fn does not hold itself: its
    /// name is bound at each call (`#fn_name_per_call`).
    Closure {
        def: Rc<FnDef>,
        captures: Vec<Value>,
    },
    /// A fancy string (`#fancy_string_value`).
    Fancy {
        parts: Vec<FancyPart>,
        params: Vec<String>,
    },
    /// A let bound to a generic fn literal: one closure for each instance
    /// its uses need (`#monomorphization`).
    Generic(Vec<Value>),
}

impl Value {
    pub fn str(s: impl Into<Rc<str>>) -> Value {
        Value::Str(s.into())
    }

    pub fn big(n: BigInt) -> Value {
        Value::Big(Rc::new(n))
    }

    pub fn data(variant: u32, fields: Vec<Value>) -> Value {
        Value::Data(Rc::new(Data { variant, fields }))
    }

    pub fn items(items: Vec<Value>) -> Value {
        Value::Items(Rc::new(items))
    }

    pub fn func(f: Func) -> Value {
        Value::Func(Rc::new(f))
    }

    /// `(Option.Some value = v)`.
    pub fn some(v: Value) -> Value {
        Value::data(0, vec![v])
    }

    /// `(Option.None)`.
    pub fn none() -> Value {
        Value::data(1, Vec::new())
    }

    /// A Some for `Some(v)`, a None for `None`.
    pub fn option(v: Option<Value>) -> Value {
        match v {
            Some(v) => Value::some(v),
            None => Value::none(),
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i128> {
        match self {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_items(&self) -> Option<&[Value]> {
        match self {
            Value::Items(xs) => Some(xs),
            _ => None,
        }
    }

    pub fn as_data(&self) -> Option<&Data> {
        match self {
            Value::Data(d) => Some(d),
            _ => None,
        }
    }
}

/// Moves the parts only `v` holds onto `work`, leaving `v` with none.
fn take_parts(v: &mut Value, work: &mut Vec<Value>) {
    match v {
        Value::Data(rc) => {
            if let Some(d) = Rc::get_mut(rc) {
                work.append(&mut d.fields);
            }
        }
        Value::Items(rc) => {
            if let Some(xs) = Rc::get_mut(rc) {
                work.append(xs);
            }
        }
        Value::Box(rc) => {
            if let Some(x) = Rc::get_mut(rc)
                && x.has_parts()
            {
                work.push(std::mem::replace(x, Value::Unit));
            }
        }
        Value::Func(rc) => {
            if let Some(f) = Rc::get_mut(rc) {
                match f {
                    Func::Closure { captures, .. } => work.append(captures),
                    Func::Generic(vs) => work.append(vs),
                    Func::Static(_) | Func::Fancy { .. } => {}
                }
            }
        }
        _ => {}
    }
}

impl Value {
    /// Whether the value may hold other values.
    fn has_parts(&self) -> bool {
        matches!(
            self,
            Value::Data(_) | Value::Items(_) | Value::Box(_) | Value::Func(_)
        )
    }
}

impl Drop for Value {
    fn drop(&mut self) {
        if !self.has_parts() {
            return;
        }
        let mut work = Vec::new();
        take_parts(self, &mut work);
        while let Some(mut v) = work.pop() {
            take_parts(&mut v, &mut work);
            // v has no parts left that only it holds, so dropping it here
            // does not recurse
        }
    }
}

/// The intrinsic `==` (`#equality`), and the comparison of literal patterns
/// and of `bineq`'s values other than floats. The containers' `==` is
/// prelude code, a map's apart. Compared without recursion, so deep values
/// cannot run out of stack. Floats compare as IEEE 754 does
/// (`#nan_comparison`). No function type has `==`, so two functions are
/// never compared.
pub fn equal(a: &Value, b: &Value) -> bool {
    let mut work: Vec<(&Value, &Value)> = vec![(a, b)];
    while let Some((a, b)) = work.pop() {
        let same = match (a, b) {
            (Value::Unit, Value::Unit) => true,
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::Char(x), Value::Char(y)) => x == y,
            (Value::Int(x), Value::Int(y)) => x == y,
            (Value::Big(x), Value::Big(y)) => x == y,
            (Value::F32(x), Value::F32(y)) => x == y,
            (Value::F64(x), Value::F64(y)) => x == y,
            (Value::Str(x), Value::Str(y)) => x == y,
            (Value::Data(x), Value::Data(y)) => {
                if x.variant != y.variant || x.fields.len() != y.fields.len() {
                    false
                } else {
                    work.extend(x.fields.iter().zip(&y.fields));
                    true
                }
            }
            (Value::Items(x), Value::Items(y)) => {
                if x.len() != y.len() {
                    false
                } else {
                    work.extend(x.iter().zip(y.iter()));
                    true
                }
            }
            (Value::Box(x), Value::Box(y)) => {
                work.push((x, y));
                true
            }
            _ => false,
        };
        if !same {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_million_boxes_are_freed_without_recursion() {
        // #resource_panics: freeing never runs out of stack
        let mut v = Value::Unit;
        for _ in 0..1_000_000 {
            v = Value::Box(Rc::new(Value::data(0, vec![v])));
        }
        drop(v);
        let mut v = Value::items(Vec::new());
        for _ in 0..1_000_000 {
            v = Value::items(vec![v, Value::Int(1)]);
        }
        drop(v);
    }

    #[test]
    fn shared_parts_stay_alive() {
        let inner = Value::items(vec![Value::Int(1), Value::Int(2)]);
        let outer = Value::Box(Rc::new(inner.clone()));
        drop(outer);
        assert_eq!(inner.as_items().map(<[Value]>::len), Some(2));
    }

    #[test]
    fn equality_is_structural() {
        // #equality, #nan_comparison, #box_identity_hidden
        let l = |xs: &[i128]| Value::items(xs.iter().map(|&n| Value::Int(n)).collect());
        assert!(equal(&l(&[1, 2]), &l(&[1, 2])));
        assert!(!equal(&l(&[1, 2]), &l(&[1, 2, 3])));
        assert!(!equal(&Value::F64(f64::NAN), &Value::F64(f64::NAN)));
        assert!(equal(&Value::F64(0.0), &Value::F64(-0.0)));
        let b = |n| Value::Box(Rc::new(Value::Int(n)));
        assert!(equal(&b(5), &b(5)));
        assert!(!equal(&Value::some(Value::Int(1)), &Value::none()));
    }

    #[test]
    fn deep_values_compare_without_recursion() {
        let chain = || {
            let mut v = Value::Unit;
            for _ in 0..200_000 {
                v = Value::Box(Rc::new(v));
            }
            v
        };
        assert!(equal(&chain(), &chain()));
    }
}
