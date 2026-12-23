//! The evaluator: runs the typed IR of a monomorphized program
//! (`#monomorphization`), and reads nothing else.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::rc::Rc;

use check::builtins::BUILTINS;
use check::ir::{
    Access, Arm, ArmBody, Call, Callee, Expr, ExprKind as E, FnDef, FnRef, InstId, ListPat, Lit,
    Loop, Param, Pat, PatKind as P, RecurId,
};
use check::mono::Program;
use check::resolve::{ItemId, LocalId};
use check::ty::{Adt, Ty, Val};
use syntax::Span;
use syntax::token::FancyPart;

use crate::bigint::BigInt;
use crate::builtins::Op;
use crate::fail::{Failure, kind};
use crate::layout;
use crate::num::Num;
use crate::stack;
use crate::text::quoted;
use crate::value::{Func, Slot, Value, equal};

/// What stops an expression before it gives a value.
pub(crate) enum Flow {
    Fail(Failure),
    /// A recur in tail position, on its way to the loop or fn whose next
    /// pass it starts: a jump, which uses no host stack
    /// (`#tail_recur_is_jump`). Each value comes with the index of the
    /// parameter it binds.
    Recur(RecurId, Vec<(usize, Value)>),
}

impl From<Failure> for Flow {
    fn from(f: Failure) -> Flow {
        Flow::Fail(f)
    }
}

pub(crate) type R<T> = Result<T, Flow>;

/// Reports a state the front end rules out. A program that reaches one has
/// found a bug in the interpreter, not in itself.
#[track_caller]
pub(crate) fn bug(what: &str) -> ! {
    panic!("tsc interpreter bug: {what}")
}

/// The fn whose body runs in a frame, so that a recur not in tail position
/// can start a new pass of it.
#[derive(Clone)]
enum Me {
    Inst(InstId),
    Value(Value),
    /// A copy of a generic fn literal: the literal's value, and which copy.
    Copy(Value, usize),
}

/// The locals of one call of a fn, or of a define's value.
pub(crate) struct Frame<'e> {
    /// Each local's id is unique in the program, so one list holds every
    /// scope of the body.
    locals: Vec<(LocalId, Value)>,
    me: Option<(Rc<FnDef>, Me)>,
    /// The loops the evaluation is inside, innermost last.
    loops: Vec<&'e Loop>,
}

impl<'e> Frame<'e> {
    fn new(me: Option<(Rc<FnDef>, Me)>) -> Frame<'e> {
        Frame {
            locals: Vec::new(),
            me,
            loops: Vec::new(),
        }
    }

    fn get(&self, l: LocalId) -> Value {
        match self.locals.iter().rev().find(|(k, _)| *k == l) {
            Some((_, v)) => v.clone(),
            None => bug("a local is read before it is bound"),
        }
    }

    fn set(&mut self, l: LocalId, v: Value) {
        match self.locals.iter_mut().find(|(k, _)| *k == l) {
            Some((_, slot)) => *slot = v,
            None => self.locals.push((l, v)),
        }
    }
}

/// Binds the values a recur gives; the other parameters keep theirs
/// (`#recur_arguments`).
fn rebind(params: &[Param], args: Vec<(usize, Value)>, f: &mut Frame) {
    for (i, v) in args {
        if let Some(l) = params.get(i).and_then(|p| p.local) {
            f.set(l, v);
        }
    }
}

fn stack_overflow(span: Span) -> Flow {
    Flow::Fail(Failure::panic(
        kind::STACK_OVERFLOW,
        span,
        "out of stack: calls nest too deeply",
    ))
}

/// The interpreter: a program, the values of its defines, where print
/// writes (the console) and where debug writes (standard error, `#debug`).
pub struct Interp<'a> {
    pub(crate) program: &'a Program,
    globals: HashMap<ItemId, Value>,
    pub(crate) out: &'a mut dyn Write,
    pub(crate) err: &'a mut dyn Write,
    pub(crate) ops: Vec<Op>,
    /// The instances that are a program's own Canonical impls.
    canonical: HashSet<InstId>,
    /// Doc examples run, so what those return is checked
    /// (`#canonical_text_checks`).
    checks_texts: bool,
}

impl<'a> Interp<'a> {
    pub fn new(program: &'a Program, out: &'a mut dyn Write, err: &'a mut dyn Write) -> Interp<'a> {
        Interp {
            program,
            globals: HashMap::new(),
            out,
            err,
            ops: BUILTINS.iter().map(|b| Op::of(b.name)).collect(),
            canonical: program.canonical_impls.values().copied().collect(),
            checks_texts: false,
        }
    }

    /// The interpreter for a doc example: every string that a Canonical impl
    /// returns is checked, and one that fails stops the run
    /// (`#canonical_text_checks`).
    pub fn checking_texts(mut self) -> Interp<'a> {
        self.checks_texts = true;
        self
    }

    /// Evaluates a define's value and keeps it, once
    /// (`#define_evaluation_order`). A define whose value is a fn literal
    /// runs nothing.
    pub fn define(&mut self, item: ItemId) -> Result<(), Failure> {
        if self.globals.contains_key(&item) {
            return Ok(());
        }
        let program = self.program;
        let Some(e) = program.globals.get(&item) else {
            return Ok(());
        };
        let mut f = Frame::new(None);
        let v = self.eval(e, &mut f).map_err(fail)?;
        self.globals.insert(item, v);
        Ok(())
    }

    /// A define's value, once evaluated.
    pub fn global(&self, item: ItemId) -> Option<&Value> {
        self.globals.get(&item)
    }

    /// Runs the do that is the value of an `example main:`'s main, one item
    /// at a time, in one scope (`#example_kinds`), calling `after` with each
    /// item's index once it has run. Gives the last item's value, or the
    /// failure and the index of the item it stopped.
    pub fn run_do(
        &mut self,
        item: ItemId,
        after: &mut dyn FnMut(usize),
    ) -> Result<Value, (usize, Failure)> {
        let program = self.program;
        let Some(e) = program.globals.get(&item) else {
            bug("an example's main has no value")
        };
        let items: Vec<&Expr> = match &e.kind {
            E::Do(xs) => xs.iter().collect(),
            _ => vec![e],
        };
        let mut f = Frame::new(None);
        let mut last = Value::Unit;
        for (k, x) in items.into_iter().enumerate() {
            last = self.eval(x, &mut f).map_err(|flow| (k, fail(flow)))?;
            after(k);
        }
        Ok(last)
    }

    /// Calls an instance that takes no arguments, such as main.
    pub fn call(&mut self, inst: InstId, span: Span) -> Result<Value, Failure> {
        self.apply_ref(&FnRef::Instance(inst), Vec::new(), span)
            .map_err(fail)
    }

    /// The string a program's own Canonical impl returns for `v`, as it
    /// returned it (`#canonical_call`).
    pub(crate) fn canonical_impl(
        &mut self,
        id: InstId,
        v: &Value,
        span: Span,
    ) -> Result<String, Failure> {
        let s = self
            .apply_ref(&FnRef::Instance(id), vec![Some(v.clone())], span)
            .map_err(fail)?;
        match s.as_str() {
            Some(s) => Ok(s.to_string()),
            None => bug("a Canonical impl returned no string"),
        }
    }

    /// Checks what the Canonical impl `id` returned, while examples run
    /// (`#canonical_text_checks`).
    fn check_text(&self, id: InstId, v: &Value, span: Span) -> R<()> {
        let Some(s) = v.as_str() else {
            bug("a Canonical impl returned no string")
        };
        match layout::read(s, span)? {
            Ok(_) => Ok(()),
            Err(why) => Err(Flow::Fail(Failure::Text {
                message: format!("{why}, in the text {}", quoted(s.chars(), '"')),
                span: self.program.instance(id).def.span,
            })),
        }
    }

    // ---- expressions ----

    pub(crate) fn eval<'e>(&mut self, e: &'e Expr, f: &mut Frame<'e>) -> R<Value> {
        match &e.kind {
            E::Lit(l) => Ok(lit(l, &e.ty, e.span)?),
            E::Local(l) => Ok(f.get(*l)),
            E::Global(g) => match self.globals.get(g) {
                Some(v) => Ok(v.clone()),
                None => bug("a define is read before it is evaluated"),
            },
            E::Func(r) => Ok(func_value(r)),
            E::Call(c) => self.call_expr(c, e.span, f),
            E::Do(items) => {
                let mut last = Value::Unit;
                for x in items {
                    last = self.eval(x, f)?;
                }
                Ok(last)
            }
            E::Let { local, value } => {
                let v = self.eval(value, f)?;
                if let Some(l) = local {
                    f.set(*l, v);
                }
                Ok(Value::Unit)
            }
            E::If { cond, then, els } => {
                if truth(&self.eval(cond, f)?) {
                    self.eval(then, f)
                } else {
                    self.eval(els, f)
                }
            }
            E::Match { subject, arms } => self.match_expr(subject, arms, f),
            E::Loop(l) => {
                // #loop_defaults: each default sees the parameters before it
                for p in &l.params {
                    let Some(d) = &p.default else {
                        bug("a loop parameter has no default")
                    };
                    let v = self.eval(d, f)?;
                    if let Some(local) = p.local {
                        f.set(local, v);
                    }
                }
                f.loops.push(l);
                let r = self.passes(l, f);
                f.loops.pop();
                r
            }
            E::Recur { target, args, tail } => {
                let mut vals = Vec::with_capacity(args.len());
                for (i, a) in args {
                    vals.push((*i, self.eval(a, f)?));
                }
                if *tail {
                    return Err(Flow::Recur(*target, vals));
                }
                self.recur_call(*target, vals, e.span, f)
            }
            E::Closure(def) => Ok(closure(def, f)),
            E::GenericClosure {
                template,
                instances,
            } => Ok(Value::func(Func::Generic {
                def: template.clone(),
                captures: captured(template, f),
                copies: instances.clone(),
            })),
            E::Instantiate { value, index, .. } => {
                let v = self.eval(value, f)?;
                // else the own name of a fn literal with one body
                // (Mono::expr): the fn that runs
                Ok(match generic_parts(&v) {
                    Some(_) => Value::func(Func::Copy {
                        generic: v,
                        index: *index,
                    }),
                    None => v,
                })
            }
            E::Fancy { parts, params } => Ok(Value::func(Func::Fancy {
                parts: parts.clone(),
                params: params.clone(),
            })),
            E::Field { value, access } => {
                let v = self.eval(value, f)?;
                Ok(read(&v, access, e.span)?)
            }
            E::ValueOf(v) => Ok(value_of(v)),
            E::Error => bug("a form with an error reached the evaluator"),
        }
    }

    /// Runs a loop's passes until one ends without a recur in tail
    /// position (`#loop_value`).
    fn passes<'e>(&mut self, l: &'e Loop, f: &mut Frame<'e>) -> R<Value> {
        loop {
            match self.eval(&l.body, f) {
                Err(Flow::Recur(id, args)) if id == l.recur => rebind(&l.params, args, f),
                r => return r,
            }
        }
    }

    /// A recur not in tail position: it evaluates to the value of the pass
    /// it starts (`#loop_value`, `#recur_type`), so the pass runs here, on
    /// the host stack.
    fn recur_call<'e>(
        &mut self,
        target: RecurId,
        vals: Vec<(usize, Value)>,
        span: Span,
        f: &mut Frame<'e>,
    ) -> R<Value> {
        if stack::exhausted() {
            return Err(stack_overflow(span));
        }
        if let Some(&l) = f.loops.last()
            && l.recur == target
        {
            // the new pass binds the same locals; this pass keeps its own
            let saved = f.locals.clone();
            rebind(&l.params, vals, f);
            let r = self.passes(l, f);
            f.locals = saved;
            return r;
        }
        let Some((def, me)) = f.me.clone() else {
            bug("a recur has no loop or fn to start again")
        };
        if def.recur != target {
            bug("a recur's target is not the innermost loop or fn");
        }
        // left-out parameters keep their values (#recur_arguments); a _
        // parameter's value can never be read
        let mut slots: Vec<Option<Value>> = def
            .params
            .iter()
            .map(|p| Some(p.local.map_or(Value::Unit, |l| f.get(l))))
            .collect();
        for (i, v) in vals {
            if let Some(s) = slots.get_mut(i) {
                *s = Some(v);
            }
        }
        match me {
            Me::Inst(id) => self.call_fn(&def, Me::Inst(id), &[], slots, span),
            Me::Value(v) => self.apply(&v, slots, span),
            Me::Copy(v, index) => self.call_copy(&v, index, slots, span),
        }
    }

    fn match_expr<'e>(
        &mut self,
        subject: &'e Expr,
        arms: &'e [Arm],
        f: &mut Frame<'e>,
    ) -> R<Value> {
        let v = self.eval(subject, f)?;
        // #first_arm_wins
        for (i, arm) in arms.iter().enumerate() {
            if !self.pat(&arm.pat, &v, f)? {
                continue;
            }
            if let Some(g) = &arm.guard
                && !truth(&self.eval(g, f)?)
            {
                continue;
            }
            // #ditto_shares_value
            let mut k = i;
            for _ in 0..=arms.len() {
                match &arms[k].body {
                    ArmBody::Value(x) => return self.eval(x, f),
                    ArmBody::Ditto(n) => k = *n,
                }
            }
            bug("a ditto arm shares no value");
        }
        bug("no arm of a match applies")
    }

    // ---- patterns ----

    fn pat<'e>(&mut self, p: &'e Pat, v: &Value, f: &mut Frame<'e>) -> R<bool> {
        Ok(match &p.kind {
            P::Wild => true,
            P::Bind(l) => {
                f.set(*l, v.clone());
                true
            }
            P::At(l, q) => {
                f.set(*l, v.clone());
                self.pat(q, v, f)?
            }
            P::Lit(l) => equal(v, &lit(l, &p.ty, p.span)?),
            P::Eq { value, eq } => {
                // #pin_compares, #unpinned_name
                let w = self.eval(value, f)?;
                let r = self.apply_ref(eq, vec![Some(v.clone()), Some(w)], p.span)?;
                truth(&r)
            }
            P::Ctor {
                variant, fields, ..
            } => {
                let Some(d) = v.as_data() else {
                    bug("a constructor pattern meets a value that is not a struct or variant")
                };
                if variant.is_some_and(|k| k as u32 != d.variant) {
                    return Ok(false);
                }
                for (i, q) in fields {
                    if !self.pat(q, &d.fields[*i], f)? {
                        return Ok(false);
                    }
                }
                true
            }
            P::List(items) | P::Array(items) => {
                let Some(xs) = v.as_items() else {
                    bug("a list pattern meets a value that is not a list or array")
                };
                self.items_pat(items, xs, f)?
            }
            P::Box(q) => {
                let Value::Box(b) = v else {
                    bug("a box pattern meets a value that is not a box")
                };
                self.pat(q, b, f)?
            }
        })
    }

    /// Items, with any number of `..` (`#rest_pattern`,
    /// `#several_rest_patterns`). The items before the first `..` match from
    /// the start and those after the last from the end. Each run between
    /// two `..` binds nothing, so it is placed at the first position where
    /// it matches, after the run before it: that leaves the most room for
    /// the runs after it.
    fn items_pat<'e>(&mut self, items: &'e [ListPat], xs: &[Slot], f: &mut Frame<'e>) -> R<bool> {
        let runs: Vec<&'e [ListPat]> = items.split(|i| matches!(i, ListPat::Rest)).collect();
        let fixed: usize = runs.iter().map(|r| r.len()).sum();
        let [first, middle @ .., last] = runs.as_slice() else {
            // no ..: the lengths must be equal
            return Ok(xs.len() == fixed && self.run_at(items, xs, f)?);
        };
        if xs.len() < fixed {
            return Ok(false);
        }
        let end = xs.len() - last.len();
        if !self.run_at(first, xs, f)? || !self.run_at(last, &xs[end..], f)? {
            return Ok(false);
        }
        let mut at = first.len();
        for run in middle {
            loop {
                if at + run.len() > end {
                    return Ok(false);
                }
                if self.run_at(run, &xs[at..], f)? {
                    at += run.len();
                    break;
                }
                at += 1;
            }
        }
        Ok(true)
    }

    /// Whether each pattern of a run of items matches the item at its
    /// place at the start of `xs`.
    fn run_at<'e>(&mut self, run: &'e [ListPat], xs: &[Slot], f: &mut Frame<'e>) -> R<bool> {
        for (q, x) in run.iter().zip(xs) {
            if let ListPat::Pat(q) = q
                && !self.pat(q, x, f)?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // ---- calls ----

    fn call_expr<'e>(&mut self, c: &'e Call, span: Span, f: &mut Frame<'e>) -> R<Value> {
        // #call_evaluation_order: the callee, then the arguments as written
        match &c.callee {
            Callee::Fn(FnRef::Ctor { adt, variant, .. }) => self.construct(c, *adt, *variant, f),
            Callee::Fn(r) => {
                let slots = self.args(c, f)?;
                self.apply_ref(r, slots, span)
            }
            Callee::Value(v) => {
                // a copy of a generic fn literal that is called right here
                // needs no value of its own
                let (v, copy) = match &v.kind {
                    E::Instantiate { value, index, .. } => (&**value, Some(*index)),
                    _ => (v, None),
                };
                let fv = self.eval(v, f)?;
                let slots = self.args(c, f)?;
                match copy {
                    Some(index) if generic_parts(&fv).is_some() => {
                        self.call_copy(&fv, index, slots, span)
                    }
                    _ => self.apply(&fv, slots, span),
                }
            }
        }
    }

    /// The arguments, in the order written, each in the slot of its
    /// parameter.
    fn args<'e>(&mut self, c: &'e Call, f: &mut Frame<'e>) -> R<Vec<Option<Value>>> {
        let mut slots: Vec<Option<Value>> = vec![None; c.arity];
        for (i, a) in &c.args {
            let v = self.eval(a, f)?;
            if let Some(s) = slots.get_mut(*i) {
                *s = Some(v);
            }
        }
        Ok(slots)
    }

    /// A constructor call: its ..source, then its arguments, as written
    /// (`#call_evaluation_order`), then the defaults of the fields left
    /// out, in field order, each seeing the fields before it
    /// (`#default_evaluation`).
    fn construct<'e>(
        &mut self,
        c: &'e Call,
        adt: Adt,
        variant: Option<usize>,
        f: &mut Frame<'e>,
    ) -> R<Value> {
        let mut slots: Vec<Option<Value>> = vec![None; c.arity];
        if let Some(src) = &c.copy {
            // #copy_source
            let s = self.eval(src, f)?;
            let Some(d) = s.as_data() else {
                bug("..source is not a struct")
            };
            for (slot, x) in slots.iter_mut().zip(&d.fields) {
                *slot = Some(x.clone());
            }
        }
        for (i, a) in &c.args {
            let v = self.eval(a, f)?;
            if let Some(s) = slots.get_mut(*i) {
                *s = Some(v);
            }
        }
        if !c.defaults.is_empty() {
            let program = self.program;
            let Some(info) = program.adts.get(&adt) else {
                bug("a constructor of an unknown type")
            };
            let fields = &info.variants[variant.unwrap_or(0)].fields;
            let mut g = Frame::new(None);
            for (s, field) in slots.iter().zip(fields) {
                if let (Some(v), Some(l)) = (s, field.local) {
                    g.set(l, v.clone());
                }
            }
            for (i, d) in &c.defaults {
                let v = self.eval(d, &mut g)?;
                if let Some(l) = fields[*i].local {
                    g.set(l, v.clone());
                }
                slots[*i] = Some(v);
            }
        }
        Ok(Value::data(variant.unwrap_or(0) as u32, filled(slots)))
    }

    /// Calls a function known where it is used.
    pub(crate) fn apply_ref(
        &mut self,
        r: &FnRef,
        slots: Vec<Option<Value>>,
        span: Span,
    ) -> R<Value> {
        match r {
            FnRef::Instance(id) => {
                let program = self.program;
                let def = &program.instance(*id).def;
                let v = self.call_fn(def, Me::Inst(*id), &[], slots, span)?;
                if self.checks_texts && self.canonical.contains(id) {
                    self.check_text(*id, &v, span)?;
                }
                Ok(v)
            }
            FnRef::Builtin { id, targs, .. } => {
                let op = self.ops[id.0 as usize];
                self.builtin(op, targs, slots, span)
            }
            FnRef::Ctor { variant, .. } => {
                Ok(Value::data(variant.unwrap_or(0) as u32, filled(slots)))
            }
            FnRef::Accessor { access, .. } => {
                let v = slots.into_iter().next().flatten();
                let Some(v) = v else {
                    bug("an accessor is called with no value")
                };
                Ok(read(&v, access, span)?)
            }
            FnRef::ValueOf(v) => Ok(value_of(v)),
            FnRef::Define { .. } | FnRef::Method { .. } => {
                bug("a call was not bound to an instance by monomorphization")
            }
        }
    }

    /// Calls a function value.
    pub(crate) fn apply(&mut self, fv: &Value, slots: Vec<Option<Value>>, span: Span) -> R<Value> {
        let Value::Func(rc) = fv else {
            bug("a call of a value that is not a function")
        };
        match &**rc {
            Func::Static(r) => self.apply_ref(r, slots, span),
            Func::Closure { def, captures } => {
                self.call_fn(def, Me::Value(fv.clone()), captures, slots, span)
            }
            Func::Fancy { parts, params } => Ok(fancy(parts, params, slots, span)?),
            Func::Generic { .. } => bug("a generic fn is called without its type arguments"),
            Func::Copy { generic, index } => self.call_copy(generic, *index, slots, span),
        }
    }

    /// Calls one copy of a generic fn literal, whose value is `generic`.
    fn call_copy(
        &mut self,
        generic: &Value,
        index: usize,
        slots: Vec<Option<Value>>,
        span: Span,
    ) -> R<Value> {
        let (def, captures) = generic_copy(generic, index);
        self.call_fn(def, Me::Copy(generic.clone(), index), captures, slots, span)
    }

    /// Calls a fn: binds its captures, its own name (`#fn_name_per_call`)
    /// and its parameters, runs the defaults of those left out after the
    /// given ones, in parameter order (`#default_evaluation`), then runs the
    /// body, jumping back to its start at each tail recur
    /// (`#tail_recur_is_jump`).
    fn call_fn(
        &mut self,
        def: &Rc<FnDef>,
        me: Me,
        captures: &[Value],
        slots: Vec<Option<Value>>,
        span: Span,
    ) -> R<Value> {
        // #resource_panics: at the call that runs out
        if stack::exhausted() {
            return Err(stack_overflow(span));
        }
        let own = def.self_local.map(|l| {
            let v = match &me {
                Me::Inst(id) => Value::func(Func::Static(FnRef::Instance(*id))),
                Me::Value(v) => v.clone(),
                // the generic fn, so that a call can take another copy
                Me::Copy(v, _) => v.clone(),
            };
            (l, v)
        });
        let mut f = Frame::new(Some((def.clone(), me)));
        for (c, v) in def.captures.iter().zip(captures) {
            f.set(c.local, v.clone());
        }
        if let Some((l, v)) = own {
            f.set(l, v);
        }
        let mut missing = Vec::new();
        for (i, (p, s)) in def.params.iter().zip(slots).enumerate() {
            match s {
                Some(v) => {
                    if let Some(l) = p.local {
                        f.set(l, v);
                    }
                }
                None => missing.push(i),
            }
        }
        for i in missing {
            let p = &def.params[i];
            let Some(d) = &p.default else {
                bug("a parameter with no default is left out")
            };
            let v = self.eval(d, &mut f)?;
            if let Some(l) = p.local {
                f.set(l, v);
            }
        }
        loop {
            match self.eval(&def.body, &mut f) {
                Err(Flow::Recur(id, args)) if id == def.recur => rebind(&def.params, args, &mut f),
                r => return r,
            }
        }
    }
}

/// Turns a flow that left a call into its failure: a tail recur never
/// leaves the fn it targets.
fn fail(flow: Flow) -> Failure {
    match flow {
        Flow::Fail(f) => f,
        Flow::Recur(..) => bug("a recur left its fn"),
    }
}

fn truth(v: &Value) -> bool {
    match v.as_bool() {
        Some(b) => b,
        None => bug("a condition is not a bool"),
    }
}

/// Every slot, which must be filled.
fn filled(slots: Vec<Option<Value>>) -> Vec<Value> {
    slots
        .into_iter()
        .map(|s| match s {
            Some(v) => v,
            None => bug("a field is left out with no default"),
        })
        .collect()
}

/// A fn literal's value: the fn with what it captures (`#closures`).
fn closure(def: &Rc<FnDef>, f: &Frame) -> Value {
    Value::func(Func::Closure {
        def: def.clone(),
        captures: captured(def, f),
    })
}

/// The copies and the captures of a generic fn literal's value, or None for any
/// other value.
fn generic_parts(v: &Value) -> Option<(&[Rc<FnDef>], &[Value])> {
    let Value::Func(rc) = v else {
        return None;
    };
    match &**rc {
        Func::Generic {
            copies, captures, ..
        } => Some((copies, captures)),
        _ => None,
    }
}

/// One copy of a generic fn literal's value: its code, and what it captured.
pub(crate) fn generic_copy(v: &Value, index: usize) -> (&Rc<FnDef>, &[Value]) {
    let Some((copies, captures)) = generic_parts(v) else {
        bug("a copy of a value that is not a generic fn")
    };
    match copies.get(index) {
        Some(def) => (def, captures),
        None => bug("a generic fn has no instance for this use"),
    }
}

/// The values a fn literal captures.
fn captured(def: &FnDef, f: &Frame) -> Vec<Value> {
    def.captures.iter().map(|c| f.get(c.local)).collect()
}

/// A function known where it is used, as a value.
fn func_value(r: &FnRef) -> Value {
    Value::func(Func::Static(r.clone()))
}

/// `(value_of [N])` (`#value_of`): after monomorphization, N is a number
/// or a bool.
fn value_of(v: &Val) -> Value {
    match v.normalize() {
        Ok(Val::Nat(n)) => Value::Int(n as i128),
        Ok(Val::Bool(b)) => Value::Bool(b),
        _ => bug("value_of has a value parameter left"),
    }
}

/// A literal of its type (`#literal_types`). A float literal is its exact
/// decimal text, rounded once, to its type, here (`#literal_fits_type`).
pub(crate) fn lit(l: &Lit, ty: &Ty, span: Span) -> Result<Value, Failure> {
    let num = |t: &Ty| -> Result<Num, Failure> {
        let Ty::Num(k) = t else {
            bug("a number literal of a type that is not numerical")
        };
        Num::of(*k).ok_or_else(|| Failure::unsupported(span, k.as_str()))
    };
    Ok(match l {
        Lit::Int { negative, value } => {
            let n = num(ty)?;
            match n {
                Num::Int { .. } => {
                    let Some(m) = value.to_u128().and_then(|m| i128::try_from(m).ok()) else {
                        bug("an integer literal does not fit its type")
                    };
                    Value::Int(if *negative { -m } else { m })
                }
                Num::Big { bits, .. } => {
                    let Some(m) = BigInt::from_digits(&value.to_string(), 10, bits) else {
                        bug("an integer literal does not fit its type")
                    };
                    Value::big(if *negative { m.neg() } else { m })
                }
                Num::F32 | Num::F64 => float(n, *negative, &value.to_string()),
            }
        }
        Lit::Float { negative, text } => float(num(ty)?, *negative, text),
        Lit::Bool(b) => Value::Bool(*b),
        Lit::Char(c) => Value::Char(*c),
        Lit::Str(s) => Value::str(s.as_str()),
        Lit::Unit => Value::Unit,
    })
}

fn float(n: Num, negative: bool, text: &str) -> Value {
    match n {
        Num::F32 => {
            let x: f32 = text
                .parse()
                .unwrap_or_else(|_| bug("a float literal's text"));
            Value::F32(if negative { -x } else { x })
        }
        _ => {
            let x: f64 = text
                .parse()
                .unwrap_or_else(|_| bug("a float literal's text"));
            Value::F64(if negative { -x } else { x })
        }
    }
}

/// A field, a shared field or a literal index (`#dot_field_read`,
/// `#shared_field_read`, `#list_dot_index`, `#array_dot_index`).
fn read(v: &Value, access: &Access, span: Span) -> Result<Value, Failure> {
    let field = |i: usize| -> Value {
        match v.as_data().and_then(|d| d.fields.get(i)) {
            Some(x) => x.clone(),
            None => bug("a field read of a value with no such field"),
        }
    };
    Ok(match access {
        Access::Field(i) => field(*i),
        Access::Shared(idx) => {
            let Some(d) = v.as_data() else {
                bug("a shared field read of a value that is not a variant")
            };
            field(idx[d.variant as usize])
        }
        Access::ListIndex(k) | Access::ArrayIndex(k) => {
            let Some(xs) = v.as_items() else {
                bug("an index into a value that is not a list or array")
            };
            match xs.get(*k as usize) {
                Some(x) => Value::clone(x),
                // #list_index_panics; an array's index was checked when
                // the program compiled (#array_index_bound)
                None => {
                    return Err(Failure::panic(
                        kind::INDEX,
                        span,
                        format!("index {k} is out of range for a list of {} items", xs.len()),
                    ));
                }
            }
        }
    })
}

/// A call of a fancy string: its text, with each parameter replaced by its
/// argument (`#fancy_string_value`).
fn fancy(
    parts: &[FancyPart],
    params: &[String],
    slots: Vec<Option<Value>>,
    span: Span,
) -> Result<Value, Failure> {
    let args: Vec<Value> = filled(slots);
    let arg = |name: &str| -> &str {
        params
            .iter()
            .position(|p| p == name)
            .and_then(|i| args.get(i))
            .and_then(Value::as_str)
            .unwrap_or_else(|| bug("a fancy string's parameter has no string"))
    };
    let len = parts
        .iter()
        .map(|p| match p {
            FancyPart::Text(t) => t.len(),
            FancyPart::Param(n, _) => arg(n).len(),
        })
        .sum();
    let mut s = crate::builtins::string(len, span)?;
    for p in parts {
        match p {
            FancyPart::Text(t) => s.push_str(t),
            FancyPart::Param(n, _) => s.push_str(arg(n)),
        }
    }
    Ok(Value::str(s))
}
