//! Values at run time.
//!
//! Values are shared with `Rc`: they are acyclic, so sharing cannot be
//! observed (`#acyclic_values`), and reference counting frees them, but for
//! one case that [`Items`] tells. A value holds no type: the typed IR gives
//! the type wherever one is needed (Types at run time, in
//! compiler/README.md).
//!
//! Freeing a value never recurses (`#resource_panics`): [`Value`]'s `Drop`
//! moves the parts that only it holds onto a work list, so a long chain of
//! boxes is freed in a loop.

use std::cell::OnceCell;
use std::collections::TryReserveError;
use std::fmt;
use std::ops::Deref;
use std::rc::Rc;

use check::ir::{FnDef, FnRef};
use syntax::token::FancyPart;

use crate::bigint::BigInt;
use crate::interp::bug;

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
    Items(Items),
    Box(Rc<Value>),
    Func(Rc<Func>),
}

/// A struct's or variant's fields, in field order. A struct is variant 0.
#[derive(Clone, Debug)]
pub struct Data {
    pub variant: u32,
    pub fields: Vec<Value>,
}

/// The items of a list or an array: the first `len` slots of a buffer.
///
/// A filled slot never changes. So a push fills the first free slot and
/// shares the buffer with the list it was given, which still sees only its
/// own items. When that slot is taken, by an earlier push to the same list,
/// or there is none, the items are copied into a buffer with twice the room.
///
/// So a loop that grows a list takes linear time overall
/// (`#push_reuses_buffer`).
///
/// Temporary choice (The evaluator, in compiler/README.md): an item that
/// holds the list it is pushed to, as `kids` in
/// `(push kids (Node kids = kids))`, ends up in the buffer it refers to, so
/// that buffer is never freed. No program can see it: each list still sees
/// only the items before its own end, so every value is finite. Finding the
/// case would take a walk of each item pushed.
#[derive(Clone)]
pub struct Items {
    slots: Rc<Vec<Slot>>,
    len: usize,
}

/// A place for an item, empty until a push fills it.
#[derive(Default)]
pub struct Slot(OnceCell<Value>);

impl Deref for Slot {
    type Target = Value;

    fn deref(&self) -> &Value {
        self.0
            .get()
            .unwrap_or_else(|| bug("a list reads a slot that holds no item"))
    }
}

impl From<Value> for Slot {
    fn from(v: Value) -> Slot {
        Slot(OnceCell::from(v))
    }
}

impl Deref for Items {
    type Target = [Slot];

    fn deref(&self) -> &[Slot] {
        &self.slots[..self.len]
    }
}

impl fmt::Debug for Items {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter().map(|x| &**x)).finish()
    }
}

impl From<Vec<Value>> for Items {
    fn from(items: Vec<Value>) -> Items {
        let len = items.len();
        let slots = Rc::new(items.into_iter().map(Slot::from).collect());
        Items { slots, len }
    }
}

impl Items {
    /// These items, then `x`. An error when the host has no room for a
    /// bigger buffer.
    pub fn push(&self, x: Value) -> Result<Items, TryReserveError> {
        let len = self.len + 1;
        let x = match self.slots.get(self.len) {
            Some(free) => match free.0.set(x) {
                Ok(()) => {
                    let slots = self.slots.clone();
                    return Ok(Items { slots, len });
                }
                Err(x) => x,
            },
            None => x,
        };
        let room = self.len.saturating_mul(2).max(4);
        let mut slots = Vec::new();
        slots.try_reserve_exact(room)?;
        slots.extend(self.iter().map(|x| Slot::from(Value::clone(x))));
        slots.push(Slot::from(x));
        slots.resize_with(room, Slot::default);
        let slots = Rc::new(slots);
        Ok(Items { slots, len })
    }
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
    /// A generic fn literal that a let is bound to, or that is called where
    /// it is written: the literal with the values it captured, as a closure
    /// has them, and in `copies` the code of each instance its uses need
    /// (`#monomorphization`). They all have the same captures. It is not run
    /// itself, only written (`#generic_fn_text`).
    Generic {
        def: Rc<FnDef>,
        captures: Vec<Value>,
        copies: Vec<Rc<FnDef>>,
    },
    /// One copy of a [`Func::Generic`], as a value. While it runs, the fn's
    /// own name is `generic`, so a call by that name can take another copy
    /// (`#fn_name_per_call`), and no value refers to itself.
    Copy { generic: Value, index: usize },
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
        Value::Items(items.into())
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

    pub fn as_items(&self) -> Option<&[Slot]> {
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
        Value::Items(xs) => {
            // every filled slot, those past this list's end included
            if let Some(slots) = Rc::get_mut(&mut xs.slots) {
                xs.len = 0;
                let slots = std::mem::take(slots);
                work.extend(slots.into_iter().filter_map(|s| s.0.into_inner()));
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
                    Func::Closure { captures, .. } | Func::Generic { captures, .. } => {
                        work.append(captures);
                    }
                    Func::Copy { generic, .. } => {
                        work.push(std::mem::replace(generic, Value::Unit));
                    }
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
                    work.extend(x.iter().zip(y.iter()).map(|(x, y)| (&**x, &**y)));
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
        assert_eq!(inner.as_items().map(<[_]>::len), Some(2));
    }

    fn ints(xs: &[i128]) -> Items {
        xs.iter().map(|&n| Value::Int(n)).collect::<Vec<_>>().into()
    }

    fn push(xs: &Items, n: i128) -> Items {
        xs.push(Value::Int(n)).unwrap()
    }

    fn same(xs: &Items, ns: &[i128]) -> bool {
        equal(&Value::Items(xs.clone()), &Value::Items(ints(ns)))
    }

    #[test]
    fn a_push_leaves_the_list_it_was_given() {
        // #bindings_immutable, whether or not the buffer is shared
        let a = push(&ints(&[1, 2]), 3);
        assert_eq!(a.slots.len(), 4);
        let b = push(&a, 4);
        let c = push(&a, 5);
        assert!(Rc::ptr_eq(&a.slots, &b.slots));
        assert!(!Rc::ptr_eq(&a.slots, &c.slots));
        assert!(same(&a, &[1, 2, 3]));
        assert!(same(&b, &[1, 2, 3, 4]));
        assert!(same(&c, &[1, 2, 3, 5]));
        // past the room
        let d = push(&b, 6);
        assert!(!Rc::ptr_eq(&b.slots, &d.slots));
        assert!(same(&d, &[1, 2, 3, 4, 6]) && same(&b, &[1, 2, 3, 4]));
        assert!(same(&push(&ints(&[]), 1), &[1]));
        assert_eq!(format!("{a:?}"), "[Int(1), Int(2), Int(3)]");
    }

    #[test]
    fn a_growing_list_is_copied_a_few_times_only() {
        let mut xs = ints(&[]);
        let mut copies = 0;
        for n in 0..100_000 {
            let next = push(&xs, n);
            copies += usize::from(!Rc::ptr_eq(&xs.slots, &next.slots));
            xs = next;
        }
        assert_eq!((xs.len(), copies), (100_000, 16));
    }

    #[test]
    fn pushed_lists_are_freed_without_recursion() {
        // #resource_panics
        let mut v = Value::items(Vec::new());
        for _ in 0..1_000_000 {
            v = Value::Items(ints(&[]).push(v).unwrap());
        }
        drop(v);
    }

    #[test]
    fn items_past_a_lists_end_are_freed_with_its_buffer() {
        let item: Rc<str> = "x".into();
        let short = ints(&[1]).push(Value::Int(2)).unwrap();
        let long = short.push(Value::Str(item.clone())).unwrap();
        assert_eq!(Rc::strong_count(&item), 2);
        drop(Value::Items(long));
        assert!(same(&short, &[1, 2]));
        assert_eq!(Rc::strong_count(&item), 2);
        drop(Value::Items(short));
        assert_eq!(Rc::strong_count(&item), 1);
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
