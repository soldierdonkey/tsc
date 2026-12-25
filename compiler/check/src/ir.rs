//! The typed IR: what the type pass gives codegen and the evaluator.
//!
//! Every expression carries its type and its span, every name is resolved,
//! and sugar is expanded: `for` becomes a loop (`#for_expansion`), `when`
//! and `unless` become an if (`#when_as_if`). A call is bound to what it
//! calls: a function instance, a built-in with its type arguments, a
//! constructor, an accessor, or a computed function value.
//!
//! The type pass checks each generic body once (`#checked_once`), so the
//! IR it builds still holds type parameters and calls of generic defines
//! and trait methods. Monomorphization (`crate::mono`) fills in the
//! parameters, one copy for each set of arguments (`#monomorphization`),
//! and binds every call to an instance, so the evaluator meets no type
//! parameter but those a captured generic fn's type declares itself, whose
//! names its text writes (`#generic_fn_text`).
//!
//! The IR keeps what canonical text needs (`#constructed_value_text`,
//! `#function_text_form`): each fn literal's path (`#function_path`), the
//! type arguments of each constructor, and the names and types of each
//! closure's captures.

use std::collections::HashSet;
use std::rc::Rc;

use syntax::Span;
use syntax::token::{BigUint, FancyPart};

use crate::builtins::BuiltinId;
use crate::resolve::{ItemId, LocalId};
use crate::ty::{Adt, GArg, ParamId, Ty, Val};

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: Ty,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Lit {
    /// An integer of the expression's type. `negative` is the literal's
    /// sign; the value is its magnitude.
    Int {
        negative: bool,
        value: BigUint,
    },
    /// A float of the expression's type: the exact decimal text of the
    /// literal, rounded once, to its type, where it is read
    /// (`#literal_fits_type`).
    Float {
        negative: bool,
        text: String,
    },
    Bool(bool),
    Char(char),
    Str(String),
    Unit,
}

/// The index of an instance in [`crate::mono::Program::instances`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstId(pub u32);

/// What a loop or a fn's recur starts again (`#recur_target`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RecurId(pub u32);

#[derive(Clone, Debug)]
pub enum ExprKind {
    Lit(Lit),
    Local(LocalId),
    /// A define whose value is not a fn literal: the value it was given
    /// before main ran (`#define_evaluation_order`).
    Global(ItemId),
    /// A function used as a value.
    Func(FnRef),
    Call(Box<Call>),
    Do(Vec<Expr>),
    /// A let, which binds nothing for `_` (`#unused_binding`). Its value is
    /// ().
    Let {
        local: Option<LocalId>,
        value: Box<Expr>,
    },
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        els: Box<Expr>,
    },
    Match {
        subject: Box<Expr>,
        arms: Vec<Arm>,
    },
    Loop(Box<Loop>),
    /// `args` gives each parameter it binds, by index, in the order
    /// written; the others keep their values (`#recur_arguments`).
    Recur {
        target: RecurId,
        args: Vec<(usize, Expr)>,
        /// In tail position, so a jump (`#tail_recur_is_jump`).
        tail: bool,
    },
    /// A fn literal (`#anonymous_functions`).
    Closure(Rc<FnDef>),
    /// A generic fn literal that a let is bound to directly, or that is
    /// called or used as a value where it is written. Each use, by the let's
    /// name, by the fn's own (`#fn_name_per_call`) or right there, names the
    /// instance it needs; before monomorphization `instances` is empty.
    /// After it, `template` is kept only for the text of a capture of the
    /// name (`#generic_fn_text`): its captures and `type_args` have the
    /// parameters around it filled in, but its parameters and body do not,
    /// and never run.
    GenericClosure {
        template: Rc<FnDef>,
        instances: Vec<Rc<FnDef>>,
    },
    /// A use of a let-bound generic fn, of a generic fn's own name, or of a
    /// generic fn literal used where it is written, which is then `value`
    /// itself: before monomorphization, the type arguments; after, the index
    /// of the instance in its [`ExprKind::GenericClosure`]. The own name of a
    /// define's or a method's fn is a [`FnRef::Instance`] by then.
    Instantiate {
        value: Box<Expr>,
        targs: Vec<GArg>,
        index: usize,
    },
    /// A fancy string (`#fancy_string_value`): its parts, and its
    /// parameters in order of first appearance.
    Fancy {
        parts: Vec<FancyPart>,
        params: Vec<String>,
    },
    /// A field read, or a literal index (`#dot_field_read`,
    /// `#shared_field_read`, `#list_dot_index`, `#array_dot_index`).
    Field {
        value: Box<Expr>,
        access: Access,
    },
    /// `(value_of [N])` (`#value_of`).
    ValueOf(Val),
    /// A form whose error is already reported.
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Access {
    /// A struct's field, by index.
    Field(usize),
    /// An enum's shared field (`#shared_fields`): its index in each
    /// variant.
    Shared(Vec<usize>),
    /// `xs.N` on a list, which panics when N is out of range
    /// (`#list_index_panics`).
    ListIndex(u64),
    /// `xs.N` on an array, which never panics (`#array_index_bound`).
    ArrayIndex(u64),
}

#[derive(Clone, Debug)]
pub struct Call {
    pub callee: Callee,
    /// The arguments, in the order written (`#call_evaluation_order`), each
    /// with the index of the parameter it binds.
    pub args: Vec<(usize, Expr)>,
    /// `..source` (`#copying_fields`): the fields no argument binds are
    /// copied from it.
    pub copy: Option<Expr>,
    /// The instance that gives each field a constructor call leaves out, in
    /// field order. Each takes the fields before its own, and they run after
    /// the arguments (`#default_evaluation`). Filled in by monomorphization.
    /// A fn's defaults are in its [`FnDef`].
    pub defaults: Vec<(usize, InstId)>,
    /// How many parameters the callee has. A call may leave out a trait
    /// method's optional parameters (`#optional_parameters`).
    pub arity: usize,
}

#[derive(Clone, Debug)]
pub enum Callee {
    Fn(FnRef),
    /// A computed function value. It binds every parameter by position
    /// (`#names_known_at_call`), or by name when the value is a local bound
    /// to a fn literal.
    Value(Expr),
}

/// A function known where it is used.
#[derive(Clone, Debug, PartialEq)]
pub enum FnRef {
    /// A define whose value is a fn literal, with its type arguments.
    /// Monomorphization turns it into an instance.
    Define { item: ItemId, targs: Vec<GArg> },
    /// A trait's method with its type arguments: the trait's, then its own
    /// (`#method_forall`). Monomorphization finds the impl
    /// (`#impl_lookup`) and turns it into an instance.
    Method { method: ItemId, targs: Vec<GArg> },
    /// A function body instance (`#monomorphization`).
    Instance(InstId),
    /// A built-in function or special form, or the operation of an
    /// intrinsic method (`#intrinsic`), with its type arguments. `own`: how
    /// many of them, the last ones, are a method's own (`#method_forall`).
    /// How each runs is in `eval`.
    Builtin {
        id: BuiltinId,
        targs: Vec<GArg>,
        own: usize,
    },
    /// A struct's or variant's constructor (`#constructor_is_function`).
    Ctor {
        adt: Adt,
        variant: Option<usize>,
        targs: Vec<GArg>,
    },
    /// A field accessor (`#accessor_functions`, `#shared_fields`).
    Accessor {
        adt: Adt,
        access: Access,
        targs: Vec<GArg>,
    },
    /// `value_of [N]` given but not called, a function that takes nothing
    /// (`#value_of`).
    ValueOf(Val),
}

impl FnRef {
    /// Its type arguments. A copy has none left, nor has `value_of [N]`.
    pub fn targs(&self) -> &[GArg] {
        match self {
            FnRef::Define { targs, .. }
            | FnRef::Method { targs, .. }
            | FnRef::Builtin { targs, .. }
            | FnRef::Ctor { targs, .. }
            | FnRef::Accessor { targs, .. } => targs,
            FnRef::Instance(_) | FnRef::ValueOf(_) => &[],
        }
    }
}

/// A fn literal, or the default of a field, as a fn that takes the fields
/// before it ([`crate::typeck::FieldInfo::default`]).
#[derive(Clone, Debug)]
pub struct FnDef {
    /// Its path (`#function_path`, `#define_fn_path`,
    /// `#same_name_positions`, `#default_fn_path`), as canonical text writes
    /// it.
    pub path: String,
    /// A named fn's own name, bound at each call (`#fn_name_per_call`). A
    /// generic fn's is the generic fn, and each use of it an
    /// [`ExprKind::Instantiate`].
    pub self_local: Option<LocalId>,
    pub params: Vec<Param>,
    pub output: Ty,
    pub body: Expr,
    /// The locals it captures (`#closures`), sorted by name
    /// (`#capture_text`).
    pub captures: Vec<Capture>,
    /// A generic fn literal's forall list. Empty in an instance, but kept in
    /// the template of an [`ExprKind::GenericClosure`].
    pub forall: Vec<ParamId>,
    /// The type arguments of each generic on its path, outermost first
    /// (`#function_text_form`). Filled by monomorphization.
    pub type_args: Vec<Vec<GArg>>,
    pub recur: RecurId,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Param {
    /// None for `_` (`#unused_binding`).
    pub local: Option<LocalId>,
    pub name: Option<String>,
    pub ty: Ty,
    pub default: Option<Expr>,
}

#[derive(Clone, Debug)]
pub struct Capture {
    pub local: LocalId,
    pub name: String,
    pub ty: Ty,
}

#[derive(Clone, Debug)]
pub struct Loop {
    pub recur: RecurId,
    pub params: Vec<Param>,
    pub body: Expr,
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pat: Pat,
    pub guard: Option<Expr>,
    pub body: ArmBody,
}

impl Arm {
    /// The arm's own value, which a ditto has not.
    pub fn value(&self) -> Option<&Expr> {
        match &self.body {
            ArmBody::Value(v) => Some(v),
            ArmBody::Ditto(_) => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum ArmBody {
    Value(Expr),
    /// `ditto` (`#ditto_shares_value`): the index of the arm whose value it
    /// shares. Its pattern binds that arm's locals.
    Ditto(usize),
}

#[derive(Clone, Debug)]
pub struct Pat {
    pub kind: PatKind,
    pub ty: Ty,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum PatKind {
    Wild,
    Bind(LocalId),
    /// `name @ pattern` (`#at_binding`).
    At(LocalId, Box<Pat>),
    Lit(Lit),
    /// A pin, or an unpinned top-level name: matches a value equal to
    /// `value` by `eq` (`#pin_compares`, `#unpinned_name`).
    Eq {
        value: Expr,
        eq: FnRef,
    },
    /// `(Name field = pattern ...)`: the fields it lists, by index
    /// (`#constructor_patterns`).
    Ctor {
        adt: Adt,
        variant: Option<usize>,
        fields: Vec<(usize, Pat)>,
    },
    List(Vec<ListPat>),
    Array(Vec<ListPat>),
    Box(Box<Pat>),
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum ListPat {
    Pat(Pat),
    /// `..` (`#rest_pattern`).
    Rest,
}

impl FnDef {
    /// The type of a fn with no type parameters of its own left, such as a
    /// copy. The type parameters inside it have the names that the fn literal
    /// gives them, which the fn's text has too (`#text_describes_value`).
    pub fn ty(&self) -> Ty {
        let params = self.params.iter().map(|p| p.ty.clone()).collect();
        Ty::func(params, self.output.clone())
    }
}

impl FnRef {
    /// Whether its type arguments hold a type or value parameter.
    pub fn has_params(&self) -> bool {
        let mut inside = HashSet::new();
        match self {
            FnRef::Define { targs, .. }
            | FnRef::Method { targs, .. }
            | FnRef::Builtin { targs, .. }
            | FnRef::Ctor { targs, .. }
            | FnRef::Accessor { targs, .. } => {
                for a in targs {
                    a.free_params(&mut inside);
                }
            }
            FnRef::ValueOf(v) => v.params(&mut inside),
            FnRef::Instance(_) => {}
        }
        !inside.is_empty()
    }
}

impl Pat {
    /// Calls `f` on this pattern and every pattern inside it.
    pub fn walk<'p>(&'p self, f: &mut impl FnMut(&'p Pat)) {
        f(self);
        match &self.kind {
            PatKind::At(_, q) | PatKind::Box(q) => q.walk(f),
            PatKind::Ctor { fields, .. } => {
                for (_, q) in fields {
                    q.walk(f);
                }
            }
            PatKind::List(items) | PatKind::Array(items) => {
                for i in items {
                    if let ListPat::Pat(q) = i {
                        q.walk(f);
                    }
                }
            }
            PatKind::Wild | PatKind::Bind(_) | PatKind::Lit(_) | PatKind::Eq { .. } => {}
        }
    }
}

impl Expr {
    pub fn error(span: Span) -> Expr {
        Expr {
            kind: ExprKind::Error,
            ty: Ty::Error,
            span,
        }
    }
}

/// Calls `f` on each expression directly inside `e`, those in the template
/// of a generic closure and in a pattern's pins included.
pub fn walk<'e>(e: &'e Expr, f: &mut impl FnMut(&'e Expr)) {
    use ExprKind as E;
    match &e.kind {
        E::Call(c) => {
            if let Callee::Value(v) = &c.callee {
                f(v);
            }
            for (_, a) in &c.args {
                f(a);
            }
            if let Some(x) = &c.copy {
                f(x);
            }
        }
        E::Do(items) => items.iter().for_each(f),
        E::Let { value, .. } => f(value),
        E::If { cond, then, els } => {
            f(cond);
            f(then);
            f(els);
        }
        E::Match { subject, arms } => {
            f(subject);
            for a in arms {
                a.pat.walk(&mut |p| {
                    if let PatKind::Eq { value, .. } = &p.kind {
                        f(value);
                    }
                });
                if let Some(g) = &a.guard {
                    f(g);
                }
                if let ArmBody::Value(v) = &a.body {
                    f(v);
                }
            }
        }
        E::Loop(l) => {
            for p in &l.params {
                if let Some(d) = &p.default {
                    f(d);
                }
            }
            f(&l.body);
        }
        E::Recur { args, .. } => {
            for (_, a) in args {
                f(a);
            }
        }
        E::Closure(d) | E::GenericClosure { template: d, .. } => {
            for p in &d.params {
                if let Some(x) = &p.default {
                    f(x);
                }
            }
            f(&d.body);
        }
        E::Instantiate { value, .. } => f(value),
        E::Field { value, .. } => f(value),
        E::Lit(_)
        | E::Local(_)
        | E::Global(_)
        | E::Func(_)
        | E::Fancy { .. }
        | E::ValueOf(_)
        | E::Error => {}
    }
}

/// Calls `f` on each expression directly inside `e`.
pub fn walk_mut(e: &mut Expr, f: &mut impl FnMut(&mut Expr)) {
    use ExprKind as E;
    match &mut e.kind {
        E::Call(c) => {
            if let Callee::Value(v) = &mut c.callee {
                f(v);
            }
            for (_, a) in &mut c.args {
                f(a);
            }
            if let Some(x) = &mut c.copy {
                f(x);
            }
        }
        E::Do(items) => items.iter_mut().for_each(f),
        E::Let { value, .. } => f(value),
        E::If { cond, then, els } => {
            f(cond);
            f(then);
            f(els);
        }
        E::Match { subject, arms } => {
            f(subject);
            for a in arms {
                if let Some(g) = &mut a.guard {
                    f(g);
                }
                if let ArmBody::Value(v) = &mut a.body {
                    f(v);
                }
            }
        }
        E::Loop(l) => {
            for p in &mut l.params {
                if let Some(d) = &mut p.default {
                    f(d);
                }
            }
            f(&mut l.body);
        }
        E::Recur { args, .. } => {
            for (_, a) in args {
                f(a);
            }
        }
        E::Closure(d) => {
            let d = Rc::make_mut(d);
            for p in &mut d.params {
                if let Some(x) = &mut p.default {
                    f(x);
                }
            }
            f(&mut d.body);
        }
        E::Instantiate { value, .. } => f(value),
        E::Field { value, .. } => f(value),
        _ => {}
    }
}
