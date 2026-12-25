//! The type pass: literal types, type arguments and impl choice
//! (`#literal_types`, `#settled_by_arguments`, `#lookup_by_inputs`). It
//! gives every expression its type and builds the typed IR (`crate::ir`).
//!
//! Types flow up from a call's arguments and type arguments, never from
//! where the call is used (`#settled_by_arguments`). A written type flows
//! down only to literals (`#literal_takes_written_type`). So each call is
//! checked on its own, and a define's type follows from its annotation or
//! its value (`#annotation_optional`). Each generic body is checked once,
//! against its bounds (`#checked_once`).
//!
//! Left for later: the checks that only reject programs and change no
//! program's meaning, beyond those the type pass needs on its way. They
//! are listed in compiler/README.md, under Checks left for later.

mod call;
mod expr;
mod items;
pub mod lookup;
mod pat;
mod supertraits;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use syntax::ast::{self, Binder, ExprKind as AstExpr, ItemKind as AstItem};
use syntax::diag::category;
use syntax::{Diagnostic, Project, Span};

use crate::builtins::{BuiltinId, BuiltinKind};
use crate::ir;
use crate::prelude::Sigs;
use crate::resolve::{ItemId, ItemKind, LocalId, LocalKind, ModuleId, Res, Resolution};
use crate::ty::{
    self, Adt, FnTy, GArg, Goal, Kind, Namer, ParamId, Params, TraitRef, Ty, Val, ValOp,
};

pub(crate) use expr::{accessor_ty, ctor_ty};
use items::AliasInfo;
pub use items::{AdtInfo, FieldInfo, ImplInfo, MethodInfo, TraitInfo, VariantInfo};

/// The result of the type pass.
pub struct Typed {
    pub params: Params,
    /// Each define's type (`#annotation_optional`).
    pub define_types: HashMap<ItemId, Ty>,
    /// Each define's value. A generic define's value is a generic fn
    /// literal.
    pub define_values: HashMap<ItemId, ir::Expr>,
    /// Every struct and enum, the built-in ones included.
    pub adts: HashMap<Adt, AdtInfo>,
    pub traits: HashMap<ItemId, TraitInfo>,
    pub impls: Vec<ImplInfo>,
    /// Each auto-implemented method's body, by its method
    /// (`#auto_implemented_methods`).
    pub trait_bodies: HashMap<ItemId, ir::Expr>,
    /// Each impl entry's value, by impl and entry (`#impl_entries`). An
    /// intrinsic entry (`#intrinsic`) is its operation, as a built-in with
    /// no type arguments; a call gets them from the impl's header.
    pub impl_entries: HashMap<(ItemId, usize), ir::Expr>,
    /// What each alias with no type parameters expands to
    /// (`#alias_is_expansion`).
    pub alias_types: HashMap<ItemId, Ty>,
    /// The type of each built-in function and special form that has one
    /// ([`Sigs`]).
    pub builtin_sigs: HashMap<BuiltinId, FnTy>,
    /// The first type or value in the program that is an error, if there is one.
    /// Then the program has a report ([`crate::check`]).
    pub first_error: Option<Span>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Typed {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }

    /// A type as messages write it.
    pub fn show(&self, res: &Resolution, t: &Ty) -> String {
        ty::show(
            t,
            &Names {
                params: &self.params,
                res,
            },
        )
    }
}

/// How types name parameters and items.
pub struct Names<'a> {
    pub params: &'a Params,
    pub res: &'a Resolution,
}

impl Namer for Names<'_> {
    fn param_name(&self, p: ParamId) -> String {
        self.params.name(p).to_string()
    }

    fn item_name(&self, id: ItemId) -> String {
        self.res.item(id).name.clone()
    }
}

/// Runs the type pass over a resolved project.
pub fn check(project: &Project, res: &Resolution) -> Typed {
    let mut params = Params::default();
    let sigs = Sigs::new(&mut params);
    let mut c = Checker {
        project,
        res,
        params,
        sigs,
        diags: Vec::new(),
        local_params: HashMap::new(),
        locals: HashMap::new(),
        define_state: HashMap::new(),
        define_stack: Vec::new(),
        define_values: HashMap::new(),
        adts: HashMap::new(),
        adt_params: HashMap::new(),
        aliases: HashMap::new(),
        alias_stack: Vec::new(),
        traits: HashMap::new(),
        facts_known: false,
        unread: HashSet::new(),
        impls: Vec::new(),
        impl_of: HashMap::new(),
        trait_bodies: HashMap::new(),
        impl_entries: HashMap::new(),
        fn_sigs: HashMap::new(),
        unsettled: HashMap::new(),
        forms: HashMap::new(),
        spare_brackets: HashMap::new(),
        open_calls: HashMap::new(),
        doubts: HashMap::new(),
        bound_to: RefCell::new(HashMap::new()),
        disagree: HashSet::new(),
        calls_of_bound: Vec::new(),
        next_recur: 0,
        first_error: None,
        cx: Ctx::default(),
    };
    c.builtin_adts();
    c.run();
    Typed {
        params: c.params,
        define_types: c
            .define_state
            .into_iter()
            .filter_map(|(k, v)| match v {
                DefState::Done(t) => Some((k, t)),
                DefState::InProgress => None,
            })
            .collect(),
        define_values: c.define_values,
        adts: c.adts,
        traits: c.traits,
        impls: c.impls,
        trait_bodies: c.trait_bodies,
        impl_entries: c.impl_entries,
        alias_types: c
            .aliases
            .into_iter()
            .filter_map(|(k, v)| match v {
                Some(a) if a.params.is_empty() => Some((k, a.expansion)),
                _ => None,
            })
            .collect(),
        builtin_sigs: c.sigs.sigs,
        first_error: c.first_error,
        diagnostics: c.diags,
    }
}

enum DefState {
    InProgress,
    Done(Ty),
}

/// What the checker knows of a local.
#[derive(Clone)]
struct LocalTy {
    ty: Ty,
    /// Its parameters' names, when a call may bind them by name: a let
    /// bound directly to a fn literal, or a named fn's own name
    /// (`#names_known_at_call`).
    names: Option<Rc<Vec<SigParam>>>,
    /// A let bound directly to a generic fn literal, or a generic fn's own
    /// name (`#fn_name_per_call`): each use instantiates it.
    generic: bool,
    /// The bare variant with no fields that it is bound to
    /// (`#uncalled_variant`).
    uncalled: Option<Bound>,
}

/// What a let or a define is bound to, if that is a variant with no fields
/// written without its call (`#uncalled_variant`).
#[derive(Clone, Debug)]
struct Bound {
    /// The variant, as it is written where it is first bound.
    variant: Rc<str>,
    /// The value at this binding: the variant, or a name that is bound to it.
    value: String,
    /// Whether the binding may have the call as its value. With an annotation it
    /// may not, since that wants the function.
    may_call: bool,
}

/// A bare variant that has a report since a type argument is missing.
struct OpenCall {
    /// The index of its report, or more if one before it was taken back.
    report: usize,
    /// The type that its call has to build, once a place wants one.
    wanted: Option<Ty>,
    /// The same, where only the values beside it say so.
    beside: Option<Ty>,
}

/// A report that suggests a type argument which only a bare variant beside it may
/// have given ([`Checker::settle_doubts`]).
struct Doubt {
    /// Its message.
    says: String,
    /// The message that leaves that type argument to the reader.
    without: String,
}

/// One parameter of a callee, as a call binds it (`#calls`).
#[derive(Clone, Debug)]
pub(crate) struct SigParam {
    pub name: Option<String>,
    pub ty: Ty,
    pub has_default: bool,
    /// Before `@`: may be bound by position (`#parameter_separator`).
    pub positional: bool,
}

/// What an error calls a bound that holds an expression, in a list of any kind.
const A_BOUND: &str = "a bound";

/// A fn literal's signature, read once (`#fn_signature`). Its body is
/// checked later, against the same parameters.
#[derive(Clone)]
struct FnSig {
    forall: Vec<ParamId>,
    /// As written, for the body.
    bounds: Vec<Goal>,
    params: Vec<SigParam>,
    output: Ty,
    /// For those who use the fn. Its bounds hold no expression.
    ty: FnTy,
}

/// What a recur may start again (`#recur_target`).
#[derive(Clone)]
struct RecurFrame {
    id: ir::RecurId,
    params: Vec<SigParam>,
    output: Ty,
}

/// A value argument that is an expression, as it was written, or as an alias
/// writes it with its parameters filled in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Written {
    value: Val,
    /// For a - that nothing has proved yet (`#subtraction_needs_bound`): the Lt
    /// and Le bounds of the forall lists around it, and those with an error,
    /// that are not in scope any more, as those inside an alias. None if there
    /// is nothing to prove.
    unproved: Option<Vec<Goal>>,
    /// Whether each parameter in it has its name where it is reported. A
    /// parameter of an alias's own forall list has none where the alias is used.
    named: bool,
}

/// What becomes of the value arguments that are written.
#[derive(Default)]
enum Values {
    /// Each is checked at once.
    #[default]
    Check,
    /// In a bound or an impl's input, which its whole forall list may prove: kept
    /// until that has been read.
    Held(Vec<(Written, Span)>),
    /// In the definition of an alias with these parameters: kept for its uses
    /// ([`AliasInfo::values`]).
    Alias(Vec<ParamId>, Vec<Written>),
}

/// The context of the body being checked. A define whose type is needed
/// before its turn is checked with a fresh one (`#annotation_optional`).
#[derive(Default)]
struct Ctx {
    module: Option<ModuleId>,
    /// The bounds in scope, supertraits added (`#bounds_prove_in_body`,
    /// `#supertraits_implied`).
    bounds: Vec<Goal>,
    /// The names of the type parameters in scope
    /// (`#no_reused_type_parameters`).
    param_names: Vec<String>,
    recur: Vec<RecurFrame>,
    /// The path of the declaration or fn being checked, and the segment
    /// each fn literal directly inside it takes (`#function_path`).
    path: Vec<String>,
    segments: Vec<HashMap<Span, String>>,
    /// The locals each enclosing fn literal binds, innermost last, and the
    /// captures found so far (`#closures`).
    fn_scopes: Vec<FnScope>,
    /// The type arguments of each generic on the path, outermost first: a
    /// generic fn's forall list, the trait's types around a method's entry,
    /// or the parameters of a struct or enum around a field's default. A fn
    /// literal's text names them (`#function_text_form`, `#example_fn_path`,
    /// `#default_fn_path`); monomorphization fills them in.
    generics: Vec<Vec<GArg>>,
    values: Values,
    /// The parameters of the struct or enum around, whose header has no bounds
    /// (`#no_subtraction_in_headers`).
    header: Vec<ParamId>,
}

#[derive(Default)]
struct FnScope {
    bound: HashSet<LocalId>,
    captures: Vec<LocalId>,
}

pub(crate) struct Checker<'a> {
    project: &'a Project,
    res: &'a Resolution,
    params: Params,
    sigs: Sigs,
    diags: Vec<Diagnostic>,
    /// The parameter each type-level local declares.
    local_params: HashMap<LocalId, ParamId>,
    locals: HashMap<LocalId, LocalTy>,
    define_state: HashMap<ItemId, DefState>,
    /// The unannotated defines whose types are being worked out
    /// (`#annotation_cycles`).
    define_stack: Vec<ItemId>,
    define_values: HashMap<ItemId, ir::Expr>,
    adts: HashMap<Adt, AdtInfo>,
    adt_params: HashMap<ItemId, Vec<ParamId>>,
    aliases: HashMap<ItemId, Option<AliasInfo>>,
    alias_stack: Vec<ItemId>,
    traits: HashMap<ItemId, TraitInfo>,
    /// Whether the supertraits of every trait are known, and with them each Lt
    /// and Le that a bound implies. No - is checked before
    /// ([`Checker::trait_heads`]).
    facts_known: bool,
    /// The traits whose methods have not been read.
    unread: HashSet<ItemId>,
    impls: Vec<ImplInfo>,
    /// The index of each impl in `impls`, or None after an error.
    impl_of: HashMap<ItemId, Option<usize>>,
    trait_bodies: HashMap<ItemId, ir::Expr>,
    impl_entries: HashMap<(ItemId, usize), ir::Expr>,
    /// Each fn literal's signature, by its span.
    fn_sigs: HashMap<Span, Rc<FnSig>>,
    /// The type parameters that each function used by name leaves open, by its
    /// span, with the message for them. It is an error only where the function is
    /// a value (`#unsettled_type_parameter`): a call's arguments may settle them.
    unsettled: HashMap<Span, (String, Vec<ParamId>)>,
    /// The syntax of each form in brackets, and of each name with type arguments,
    /// that has been checked, by its span.
    forms: HashMap<Span, &'a ast::Expr>,
    /// The message of each report on brackets that add nothing, by its span
    /// ([`Checker::no_brackets`]).
    spare_brackets: HashMap<Span, String>,
    /// The bare variants that have that error ([`Checker::name_calls`]).
    open_calls: HashMap<Span, OpenCall>,
    /// The reports with a suggestion that another mistake makes doubtful, by their
    /// spans.
    doubts: HashMap<Span, Doubt>,
    /// The bare variant that each define is bound to, by itself or through others,
    /// if it is, for those asked about ([`Checker::bound_variant`]).
    bound_to: RefCell<HashMap<ItemId, Option<Rc<str>>>>,
    /// The arms, items and arguments that are reported since they disagree with
    /// one before them. What they are part of takes its type from that one.
    disagree: HashSet<Span>,
    /// The uses of a let or a define bound to a bare variant that need its call
    /// ([`Checker::blame_bindings`]): what the name stands for, the span of the
    /// name, that of the report, and the value to call where it is bound.
    calls_of_bound: Vec<(Res, Span, Span, String)>,
    next_recur: u32,
    /// As [`Typed::first_error`].
    first_error: Option<Span>,
    cx: Ctx,
}

impl Namer for Checker<'_> {
    fn param_name(&self, p: ParamId) -> String {
        self.params.name(p).to_string()
    }

    // A temporary choice: the name alone, also for an item of another module
    // (`#open_error_categories`)
    fn item_name(&self, id: ItemId) -> String {
        self.res.item(id).name.clone()
    }
}

impl<'a> Checker<'a> {
    fn error(&mut self, cat: &'static str, span: Span, message: impl Into<String>) {
        self.diags.push(Diagnostic::error(cat, span, message));
    }

    /// Takes note of a type or a value with type `t` that is an error. What is
    /// made of it says nothing more, so without a report it would be accepted.
    fn note_error(&mut self, t: &Ty, span: Span) {
        if t.is_error() && self.first_error.is_none() {
            self.first_error = Some(span);
        }
    }

    fn show(&self, t: &Ty) -> String {
        ty::show(t, self)
    }

    fn show_arg(&self, a: &GArg) -> String {
        ty::show_arg(a, self)
    }

    fn show_goal(&self, g: &Goal) -> String {
        ty::show_goal(g, self)
    }

    fn item_ast(&self, id: ItemId) -> &'a ast::Item {
        let info = self.res.item(id);
        &self.project.modules[info.module.0 as usize].items[info.index]
    }

    fn new_recur(&mut self) -> ir::RecurId {
        self.next_recur += 1;
        ir::RecurId(self.next_recur - 1)
    }

    fn module_path(&self, m: ModuleId) -> Vec<String> {
        self.project.modules[m.0 as usize].path.clone()
    }

    /// Runs `f` with a fresh context for module `m`, then restores the one
    /// before.
    fn in_fresh_ctx<T>(&mut self, m: ModuleId, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = std::mem::take(&mut self.cx);
        self.cx.module = Some(m);
        self.cx.path = self.module_path(m);
        let out = f(self);
        self.cx = saved;
        out
    }

    // ---- the whole program ----

    fn run(&mut self) {
        let n = self.res.items.len();
        // what each bound implies first, which any signature may need
        self.trait_heads();
        // then the signatures: structs and enums, traits, impls
        for i in 0..n {
            let id = ItemId(i as u32);
            match self.res.item(id).kind {
                ItemKind::Struct | ItemKind::Enum => {
                    self.adt_info(id);
                }
                ItemKind::Alias => {
                    self.alias(id);
                }
                ItemKind::Trait => {
                    self.trait_info(id);
                }
                ItemKind::Impl => {
                    self.impl_info(id);
                }
                _ => {}
            }
        }
        // every impl is known now, so their order makes no difference
        self.check_supertraits();
        // then the bodies, in file order
        for i in 0..n {
            let id = ItemId(i as u32);
            match self.res.item(id).kind {
                ItemKind::Define { .. } => self.check_define(id),
                ItemKind::Struct | ItemKind::Enum => self.check_field_defaults(id),
                ItemKind::Trait => self.check_trait_bodies(id),
                ItemKind::Impl => self.check_impl_entries(id),
                _ => {}
            }
        }
        self.settle_doubts();
        self.blame_bindings();
    }

    // ---- defines (#define, #annotation_optional) ----

    /// A define's type: its annotation, its fn literal's signature, or the
    /// type of its value, which is checked now if it has not been.
    fn define_type(&mut self, id: ItemId, use_span: Span) -> Ty {
        match self.define_state.get(&id) {
            Some(DefState::Done(t)) => return t.clone(),
            Some(DefState::InProgress) => {
                // #annotation_cycles
                let start = self.define_stack.iter().position(|&d| d == id).unwrap_or(0);
                let mut names: Vec<String> = self.define_stack[start..]
                    .iter()
                    .map(|&d| self.res.item(d).name.clone())
                    .collect();
                names.push(self.res.item(id).name.clone());
                let _ = use_span;
                let span = self.res.item(id).span;
                self.error(
                    category::CYCLE,
                    span,
                    format!(
                        "{} need each other's types; annotate one (cycle {})",
                        names[..names.len() - 1].join(", "),
                        names.join(" -> ")
                    ),
                );
                self.define_state.insert(id, DefState::Done(Ty::Error));
                return Ty::Error;
            }
            None => {}
        }
        let module = self.res.item(id).module;
        let AstItem::Define { ty, value, .. } = &self.item_ast(id).kind else {
            unreachable!("a define item is a define form")
        };
        if let Some(t) = ty {
            let t = self.in_fresh_ctx(module, |c| c.lower_ty(t));
            self.define_state.insert(id, DefState::Done(t.clone()));
            return t;
        }
        if let AstExpr::Fn(f) = &value.kind {
            let sig = self.in_fresh_ctx(module, |c| c.fn_sig(f, value.span));
            let t = Ty::Fn(Box::new(sig.ty.clone()));
            self.define_state.insert(id, DefState::Done(t.clone()));
            return t;
        }
        self.define_state.insert(id, DefState::InProgress);
        self.define_stack.push(id);
        let ir = self.in_fresh_ctx(module, |c| c.define_value(id, value, None));
        self.define_stack.pop();
        let t = ir.ty.clone();
        if !matches!(self.define_state.get(&id), Some(DefState::Done(_))) {
            self.define_state.insert(id, DefState::Done(t.clone()));
        }
        self.define_values.insert(id, ir);
        t
    }

    fn check_define(&mut self, id: ItemId) {
        let mut t = self.define_type(id, self.res.item(id).span);
        let module = self.res.item(id).module;
        let AstItem::Define { ty, value, .. } = &self.item_ast(id).kind else {
            unreachable!()
        };
        let main = self.is_main(id);
        // an annotation that main may not have is wrong whatever the value is,
        // so the value is not compared with it
        if let Some(a) = ty
            && main
        {
            let written = ir::Expr {
                kind: ir::ExprKind::Error,
                ty: t.clone(),
                span: a.span,
            };
            if !self.main_fits(&written) {
                self.take_back_type_brackets(a, &t);
                t = Ty::Error;
            }
        }
        if !self.define_values.contains_key(&id) {
            let ir = self.in_fresh_ctx(module, |c| c.define_value(id, value, Some(&t)));
            self.define_values.insert(id, ir);
        }
        if main
            && ty.is_none()
            && !t.is_error()
            && let Some(ir) = self.define_values.remove(&id)
        {
            self.main_fits(&ir);
            self.define_values.insert(id, ir);
        }
    }

    /// Whether a define is the main that a run calls: the entry module's, or
    /// the one that an `example:` defines (`#main_type`, `#example_kinds`).
    /// Any other main has a report already (`#entry_module`), but for the
    /// hidden one of an `example main:`, which may have any type.
    fn is_main(&self, id: ItemId) -> bool {
        let m = self.res.item(id).module;
        let defined_by_example = || {
            let module = &self.project.modules[m.0 as usize];
            let is_define = |&i: &usize| matches!(module.items[i].kind, AstItem::Define { .. });
            self.project.example == Some(m.0 as usize) && !module.hidden.iter().any(is_define)
        };
        self.res.define(m, "main") == Some(id) && (m == ModuleId(0) || defined_by_example())
    }

    /// Checks main's type, which is that of its value, or of an expression that
    /// stands for its annotation (`#main_type`).
    fn main_fits(&mut self, main: &ir::Expr) -> bool {
        self.coerce(main, &main_type(), "main")
    }

    /// Checks a define's value against its type, if it has one yet.
    fn define_value(&mut self, id: ItemId, value: &'a ast::Expr, want: Option<&Ty>) -> ir::Expr {
        let name = self.res.item(id).name.clone();
        self.cx.path.push(name);
        // #define_fn_path: a fn literal that is the value takes the
        // define's path
        let ir = if let AstExpr::Fn(f) = &value.kind {
            self.cx.segments.push(HashMap::new());
            let def = self.fn_literal(f, value, true);
            self.cx.segments.pop();
            let ty = Ty::Fn(Box::new(self.fn_sigs[&value.span].ty.clone()));
            ir::Expr {
                kind: ir::ExprKind::Closure(Rc::new(def)),
                ty,
                span: value.span,
            }
        } else {
            self.cx
                .segments
                .push(fn_segments(std::slice::from_ref(value)));
            // main's is known without an annotation, for its branches
            let main = (want.is_none() && self.is_main(id)).then(main_type);
            let ir = self.expr(value, want.or(main.as_ref()));
            self.cx.segments.pop();
            ir
        };
        self.cx.path.pop();
        if let Some(want) = want {
            self.coerce(&ir, want, "the define's annotation");
        }
        ir
    }

    // ---- types (#types) ----

    /// The type a written type stands for, aliases expanded
    /// (`#alias_is_expansion`).
    fn lower_ty(&mut self, t: &ast::Type) -> Ty {
        self.lower_ty_opt(t, false).0
    }

    /// Lowers a type. `allow_optional`: the type is a trait's required
    /// method, which may mark trailing parameters `= _`
    /// (`#optional_parameters`).
    fn lower_ty_opt(&mut self, t: &ast::Type, allow_optional: bool) -> (Ty, usize) {
        let (written, before) = (self.values_written(), self.diags.len());
        let out = self.lower_ty_in(t, allow_optional);
        self.note_error(&out.0, t.span);
        if out.0.is_error() {
            self.forget_values(written);
        }
        match &t.kind {
            // a name that is wrong by itself has the report that says why
            ast::TypeKind::Name(_) if out.0.is_error() => {}
            // and a value that stands for a type is replaced, with its brackets
            ast::TypeKind::Literal(_) | ast::TypeKind::Op { .. } => {}
            _ => self.no_brackets(t, !out.0.has_error(), before),
        }
        out
    }

    fn lower_ty_in(&mut self, t: &ast::Type, allow_optional: bool) -> (Ty, usize) {
        match &t.kind {
            ast::TypeKind::Name(name) => (self.named_type(name, &[], t.span), 0),
            ast::TypeKind::App { head, args } => (self.named_type(head, args, t.span), 0),
            ast::TypeKind::Fn {
                forall,
                params,
                output,
            } => {
                let mark = self.cx.param_names.len();
                let bounds_mark = self.cx.bounds.len();
                let (fa, bounds) = match forall {
                    Some(f) => self.forall(f),
                    None => (Vec::new(), Vec::new()),
                };
                let mut ps = Vec::new();
                let mut optional = 0;
                for (i, p) in params.iter().enumerate() {
                    ps.push(self.lower_ty(&p.ty));
                    if let Some(span) = p.optional {
                        if !allow_optional {
                            self.error(
                                category::TYPE,
                                span,
                                "= _ only appears in a trait's required method",
                            );
                        } else if optional == 0 {
                            optional = params.len() - i;
                        }
                    } else if optional > 0 {
                        // #optional_parameters: only trailing ones
                        self.error(
                            category::TYPE,
                            p.ty.span,
                            "only trailing parameters may be optional",
                        );
                        optional = 0;
                    }
                }
                let out = self.lower_ty(output);
                self.cx.param_names.truncate(mark);
                self.cx.bounds.truncate(bounds_mark);
                (
                    Ty::Fn(Box::new(FnTy {
                        forall: fa,
                        bounds: bounds.iter().map(Goal::without_expressions).collect(),
                        params: ps,
                        optional,
                        output: out,
                    })),
                    optional,
                )
            }
            ast::TypeKind::Literal(_) | ast::TypeKind::Op { .. } => {
                self.error(
                    category::TYPE,
                    t.span,
                    "a value argument is not a type here",
                );
                (Ty::Error, 0)
            }
        }
    }

    /// A type's name, with its arguments (`#generic_type_use`).
    fn named_type(&mut self, name: &ast::Name, args: &[ast::Type], span: Span) -> Ty {
        let Some(nr) = self.res.name(name) else {
            return Ty::Error;
        };
        let what = name_text(name);
        match nr.res {
            Res::Local(l) => {
                let info = self.res.local(l);
                match (info.kind, self.local_params.get(&l)) {
                    (_, Some(&p)) if p.kind == Kind::Type => {
                        self.no_args(&what, args, span);
                        Ty::Param(p)
                    }
                    (LocalKind::ValueParam, _) => {
                        // #parameter_kind_errors
                        self.error(
                            category::TYPE,
                            span,
                            format!("{what} is a value parameter, not a type"),
                        );
                        Ty::Error
                    }
                    _ => Ty::Error,
                }
            }
            Res::Item(id) => match self.res.item(id).kind {
                ItemKind::Struct | ItemKind::Enum => {
                    let ps = self.adt_params(id);
                    let args = self.type_args_for(&what, &ps, args, span);
                    match args {
                        Some(a) => Ty::Adt(Adt::Item(id), a),
                        None => Ty::Error,
                    }
                }
                ItemKind::Alias => self.expand_alias(id, &what, args, span),
                ItemKind::Trait => {
                    // #trait_not_a_type
                    self.error(
                        category::TYPE,
                        span,
                        format!("{what} is a trait, not a type"),
                    );
                    Ty::Error
                }
                _ => {
                    self.error(category::TYPE, span, format!("{what} is not a type"));
                    Ty::Error
                }
            },
            Res::Builtin(b) => self.builtin_type(b, &what, args, span),
            Res::Variant(..) | Res::BuiltinVariant(..) => {
                self.error(
                    category::TYPE,
                    span,
                    format!("{what} is a variant, not a type"),
                );
                Ty::Error
            }
        }
    }

    fn no_args(&mut self, what: &str, args: &[ast::Type], span: Span) {
        if !args.is_empty() {
            self.error(
                category::TYPE,
                span,
                format!("{what} takes no type arguments"),
            );
        }
    }

    /// Reports the brackets around a type or a value argument that is whole
    /// without them (`#no_bracketed_names`). It still stands for what is in them,
    /// so nothing follows from the error. What to write is left out if something
    /// else is wrong in it: if it is not `right`, or has a report since `before`.
    /// Other such brackets in it don't count, since what to write is without them.
    fn no_brackets(&mut self, t: &ast::Type, right: bool, before: usize) {
        let Some(span) = t.brackets else {
            return;
        };
        let inside = |d: &Diagnostic| {
            d.span.file == t.span.file && t.span.start <= d.span.start && d.span.end <= t.span.end
        };
        let is_spare = |d: &Diagnostic| self.spare_brackets.get(&d.span) == Some(&d.message);
        let names = self.res.diagnostics.iter();
        let mut reports = names.chain(self.diags.iter().skip(before));
        let right = right && !reports.any(|d| inside(d) && !is_spare(d));
        let what = self.type_text(t);
        // in a type argument after a name, whose own [ ] stay
        let (inner, write) = match span == t.span {
            true => ("", what.clone()),
            false => ("inner ", ty::bracketed(what.clone())),
        };
        let message = match &t.kind {
            ast::TypeKind::Name(_) => format!("{what} takes no type arguments; write {write}"),
            _ if right => format!("the {inner}brackets around {what} add nothing; write {write}"),
            _ => format!("the {inner}brackets around {what} add nothing"),
        };
        self.spare_brackets.insert(span, message.clone());
        self.error(category::TYPE, span, message);
    }

    fn builtin_type(&mut self, b: BuiltinId, what: &str, args: &[ast::Type], span: Span) -> Ty {
        use syntax::token::NumType;
        if let Some(n) = NumType::from_name(b.name()) {
            self.no_args(what, args, span);
            return Ty::Num(n);
        }
        let simple = match b.name() {
            "bool" => Some(Ty::Bool),
            "char" => Some(Ty::Char),
            "string" => Some(Ty::Str),
            "Unit" => Some(Ty::Unit),
            "Never" => Some(Ty::Never),
            "ParseError" => Some(Ty::Adt(Adt::ParseError, vec![])),
            _ => None,
        };
        if let Some(t) = simple {
            self.no_args(what, args, span);
            return t;
        }
        let adt = match b.name() {
            "List" => Adt::List,
            "Array" => Adt::Array,
            "Map" => Adt::Map,
            "Box" => Adt::Box,
            "Option" => Adt::Option,
            "Result" => Adt::Result,
            "Pair" => Adt::Pair,
            _ => {
                let noun = builtin_noun(b.kind());
                self.error(
                    category::TYPE,
                    span,
                    format!("{what} is a {noun}, not a type"),
                );
                return Ty::Error;
            }
        };
        let kinds = builtin_adt_kinds(adt);
        let ps: Vec<(String, Kind)> = kinds.iter().map(|(n, k)| (n.to_string(), *k)).collect();
        match self.args_by_kinds(what, &ps, args, span) {
            Some(a) => Ty::Adt(adt, a),
            None => Ty::Error,
        }
    }

    /// The arguments of a generic type, checked against its parameters.
    fn type_args_for(
        &mut self,
        what: &str,
        ps: &[ParamId],
        args: &[ast::Type],
        span: Span,
    ) -> Option<Vec<GArg>> {
        let kinds = self.param_kinds(ps);
        self.args_by_kinds(what, &kinds, args, span)
    }

    fn param_kinds(&self, ps: &[ParamId]) -> Vec<(String, Kind)> {
        ps.iter()
            .map(|p| (self.params.name(*p).to_string(), p.kind))
            .collect()
    }

    fn args_by_kinds(
        &mut self,
        what: &str,
        kinds: &[(String, Kind)],
        args: &[ast::Type],
        span: Span,
    ) -> Option<Vec<GArg>> {
        if !self.as_many_args(what, kinds.len(), args.len(), span) {
            return None;
        }
        let mut out = Vec::new();
        for ((pname, kind), a) in kinds.iter().zip(args) {
            out.push(self.lower_arg(a, *kind, pname)?);
        }
        Some(out)
    }

    /// The arguments of a bound or a header. One with an error is an error
    /// type, also for a value parameter, so the rest still says what it says.
    ///
    /// What the first `inputs` write is held back, and given too.
    fn bound_args(
        &mut self,
        what: &str,
        kinds: &[(String, Kind)],
        args: &[ast::Type],
        inputs: usize,
        span: Span,
    ) -> Option<(Vec<GArg>, Vec<(Written, Span)>)> {
        if !self.as_many_args(what, kinds.len(), args.len(), span) {
            return None;
        }
        let mut out = Vec::new();
        let mut held = Vec::new();
        for (i, ((pname, kind), a)) in kinds.iter().zip(args).enumerate() {
            let arg = if i < inputs {
                let outer = std::mem::replace(&mut self.cx.values, Values::Held(Vec::new()));
                let arg = self.lower_arg(a, *kind, pname);
                if let Values::Held(more) = std::mem::replace(&mut self.cx.values, outer) {
                    held.extend(more);
                }
                arg
            } else {
                self.lower_arg(a, *kind, pname)
            };
            out.push(arg.unwrap_or(GArg::Ty(Ty::Error)));
        }
        Some((out, held))
    }

    /// Whether `what`, which takes `n` arguments, is given that many. If not,
    /// it is reported.
    fn as_many_args(&mut self, what: &str, n: usize, given: usize, span: Span) -> bool {
        if given != n {
            // #generic_type_use, #generic_alias_use
            let message = match n {
                0 => format!("{what} takes no type arguments"),
                1 => format!("{what} takes one type argument"),
                2 => format!("{what} takes two type arguments"),
                _ => format!("{what} takes {n} type arguments"),
            };
            self.error(category::TYPE, span, message);
        }
        given == n
    }

    /// A type or value argument for a parameter of `kind`
    /// (`#parameter_kind_errors`).
    fn lower_arg(&mut self, a: &ast::Type, kind: Kind, pname: &str) -> Option<GArg> {
        match kind {
            Kind::Type => {
                if let Some(found) = self.value_arg_shape(a) {
                    self.error(
                        category::TYPE,
                        a.span,
                        format!("{pname} expects a type, found {found}"),
                    );
                    return None;
                }
                Some(GArg::Ty(self.lower_ty(a)))
            }
            Kind::Usize | Kind::Bool => {
                if self.is_unresolved(a) || self.applied_value(a) {
                    return None;
                }
                if self.value_arg_shape(a).is_none() {
                    let found = match &a.kind {
                        ast::TypeKind::Name(n) => format!("the {} {}", self.noun(a), name_text(n)),
                        _ => format!("a {}", self.noun(a)),
                    };
                    self.error(
                        category::TYPE,
                        a.span,
                        format!("{pname} expects {}, found {found}", kind.describe()),
                    );
                    return None;
                }
                self.lower_val(a, kind, pname).map(GArg::Val)
            }
        }
    }

    /// Whether a written argument is a name that is not bound, or has one as its
    /// head, which name resolution reports. It may have been meant as a type or as
    /// a value.
    fn is_unresolved(&self, a: &ast::Type) -> bool {
        match &a.kind {
            ast::TypeKind::Name(n) | ast::TypeKind::App { head: n, .. } => {
                self.res.name(n).is_none()
            }
            _ => false,
        }
    }

    /// Whether what stands where a value is wanted is a value parameter with
    /// arguments, `[N 1]`, which is reported here.
    fn applied_value(&mut self, a: &ast::Type) -> bool {
        let ast::TypeKind::App { head, args } = &a.kind else {
            return false;
        };
        let Some(Res::Local(l)) = self.res.name(head).map(|r| r.res) else {
            return false;
        };
        let value = self
            .local_params
            .get(&l)
            .is_some_and(|p| p.kind != Kind::Type);
        value && !self.as_many_args(&name_text(head), 0, args.len(), a.span)
    }

    /// What a message calls what stands in a type argument: what its name names,
    /// or the head of `[Shape u8]`.
    fn noun(&self, a: &ast::Type) -> &'static str {
        let (ast::TypeKind::Name(name) | ast::TypeKind::App { head: name, .. }) = &a.kind else {
            return "type";
        };
        match self.res.name(name).map(|r| r.res) {
            Some(Res::Item(id)) => match self.res.item(id).kind {
                ItemKind::Define { .. } => "define",
                ItemKind::Trait => "trait",
                ItemKind::Method { .. } => "method",
                _ => "type",
            },
            Some(Res::Builtin(b)) => builtin_noun(b.kind()),
            _ => "type",
        }
    }

    /// A type or a value argument as code writes it, for a message: what is
    /// written, on one line, with no comments and no brackets that add nothing.
    fn type_text(&self, t: &ast::Type) -> String {
        let all =
            |ts: &[ast::Type]| -> Vec<String> { ts.iter().map(|t| self.type_text(t)).collect() };
        match &t.kind {
            ast::TypeKind::Name(name) => name_text(name),
            ast::TypeKind::App { head, args } => {
                format!("[{} {}]", name_text(head), all(args).join(" "))
            }
            ast::TypeKind::Fn {
                forall,
                params,
                output,
            } => {
                let mut words = Vec::new();
                words.extend(forall.as_ref().map(|f| self.forall_text(f)));
                for p in params {
                    words.push(self.type_text(&p.ty));
                    words.extend(p.optional.map(|_| "= _".to_string()));
                }
                words.push(format!("-> {}", self.type_text(output)));
                format!("[{}]", words.join(" "))
            }
            // as the program writes it: 0x10, 1_000
            ast::TypeKind::Literal(_) => {
                let text = one_line(&self.src(t.span));
                text.trim_matches(['[', ']', ' ']).to_string()
            }
            ast::TypeKind::Op { op, operands } => {
                let mut words = vec![op.name.clone()];
                words.extend(all(operands));
                format!("({})", words.join(" "))
            }
        }
    }

    fn forall_text(&self, f: &ast::Forall) -> String {
        let mut words = vec!["forall".to_string()];
        words.extend(f.params.iter().map(|p| match p {
            ast::TypeParam::Type(name) => name.name.clone(),
            ast::TypeParam::Value { name, kind, .. } => {
                format!("({} : {})", name.name, self.type_text(kind))
            }
        }));
        if !f.bounds.is_empty() {
            words.push("with".to_string());
        }
        words.extend(f.bounds.iter().map(|b| {
            let args = b.args.iter().map(|a| format!(" {}", self.type_text(a)));
            format!("[{}{}]", name_text(&b.trait_name), args.collect::<String>())
        }));
        format!("[{}]", words.join(" "))
    }

    /// A use of a name as code writes it, with its type arguments.
    fn name_use(&self, name: &ast::Name, type_args: &[ast::Type]) -> String {
        let mut text = name_text(name);
        for t in type_args {
            text.push(' ');
            text.push_str(&ty::bracketed(self.type_text(t)));
        }
        text
    }

    /// The name used at `span`, as code writes it.
    fn as_written(&self, span: Span) -> String {
        match self.forms.get(&span).map(|e| &e.kind) {
            Some(AstExpr::Name { name, type_args }) => self.name_use(name, type_args),
            _ => one_line(&self.src(span)),
        }
    }

    /// What a written argument is when it is a value argument: a literal,
    /// a value parameter, or an expression.
    fn value_arg_shape(&self, a: &ast::Type) -> Option<&'static str> {
        match &a.kind {
            ast::TypeKind::Literal(ast::Literal::Number(_)) => Some("a usize value"),
            ast::TypeKind::Literal(ast::Literal::Bool(_)) => Some("a bool value"),
            ast::TypeKind::Literal(_) => Some("a value"),
            ast::TypeKind::Op { .. } => Some("a value expression"),
            ast::TypeKind::Name(n) => match self.res.name(n).map(|r| r.res) {
                Some(Res::Local(l)) if self.res.local(l).kind == LocalKind::ValueParam => {
                    let param = self.local_params.get(&l);
                    let meant_a_type = param.is_some_and(|p| p.kind == Kind::Type);
                    (!meant_a_type).then_some("a value parameter")
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// Takes in a value argument that is written here, or that an alias used
    /// here writes, and checks that a - in it is proved
    /// (`#subtraction_needs_bound`). An alias keeps the values of its expansion,
    /// which each use of it checks (`#alias_value_flattening`). But a - is an
    /// error of the alias if no parameter of the alias is in it or in the facts
    /// around it, since no use can help then. If one is only in the facts, as
    /// the A of `[Le A K]` around `(- N 1)`, each use has the error, though
    /// none can prove it. Gives false after a report.
    fn written(&mut self, mut w: Written, span: Span) -> bool {
        if !self.facts_known {
            return true;
        }
        if let Some(around) = w.unproved.take() {
            let mut facts: Vec<Goal> = Vec::new();
            for g in self.cx.bounds.iter().chain(&around) {
                if !matches!(g.tr, TraitRef::Item(_)) && !facts.contains(g) {
                    facts.push(g.clone());
                }
            }
            if let Some(goal) = self.unproved_difference(&w.value, &facts) {
                let may_help = match &self.cx.values {
                    Values::Check => false,
                    Values::Held(_) => true,
                    Values::Alias(params, _) => {
                        let mut named = HashSet::new();
                        w.value.params(&mut named);
                        let args = facts.iter().flat_map(|g| &g.args);
                        args.for_each(|a| a.free_params(&mut named));
                        params.iter().any(|p| named.contains(p))
                    }
                };
                if !may_help {
                    self.difference_error(&w, &goal, span);
                    return false;
                }
                w.unproved = Some(facts);
            }
        }
        if !w.value.is_atom() {
            match &mut self.cx.values {
                Values::Check => {}
                Values::Held(held) => held.push((w, span)),
                Values::Alias(_, values) => values.push(w),
            }
        }
        true
    }

    /// The goal that a - needs, `[Le B A]` for `(- A B)`, if the facts do not
    /// prove it, and none of them has an error that may be why. The normal form
    /// counts: `(- N N)` is 0.
    fn unproved_difference(&self, v: &Val, facts: &[Goal]) -> Option<Goal> {
        let Val::Op(ValOp::Sub, xs) = v else {
            return None;
        };
        let mut solver = self.solver();
        solver.scope = facts;
        let goal = Goal {
            tr: TraitRef::Le,
            args: vec![GArg::Val(xs[1].clone()), GArg::Val(xs[0].clone())],
        };
        let quiet = solver.fact(false, &xs[1], &xs[0]) || solver.about_wrong_bound(&goal);
        (!quiet).then_some(goal)
    }

    /// Reports a - whose goal is not proved, with the bound that would prove it.
    /// There is none to write in a type header, nor where it would hold an
    /// expression (`#bound_value_arguments`) or a name that is not there.
    fn difference_error(&mut self, w: &Written, goal: &Goal, span: Span) {
        let shown = self.show_arg(&GArg::Val(w.value.clone()));
        let mut params = HashSet::new();
        w.value.params(&mut params);
        let message = if params.iter().all(|p| self.cx.header.contains(p)) {
            format!("a type header has no bounds, so {shown} cannot be proved")
        } else if w.named && goal.args.iter().all(|a| ty::expression(a).is_none()) {
            // #literal_bound
            let bound = match &goal.args[..] {
                [GArg::Val(Val::Nat(n)), y] if *n > 0 => Goal {
                    tr: TraitRef::Lt,
                    args: vec![GArg::Val(Val::Nat(n - 1)), y.clone()],
                },
                _ => goal.clone(),
            };
            format!("{shown} may underflow; add {}", self.show_goal(&bound))
        } else {
            let goal = self.show_goal(goal);
            format!("{shown} may underflow, since {goal} is not proved")
        };
        self.error(category::TYPE, span, message);
    }

    /// How many values are kept so far.
    fn values_written(&self) -> usize {
        match &self.cx.values {
            Values::Check => 0,
            Values::Held(held) => held.len(),
            Values::Alias(_, values) => values.len(),
        }
    }

    /// Drops the values after the first `n`: what wrote them has a report, so
    /// they have none.
    fn forget_values(&mut self, n: usize) {
        match &mut self.cx.values {
            Values::Check => {}
            Values::Held(held) => held.truncate(n),
            Values::Alias(_, values) => values.truncate(n),
        }
    }

    /// A value argument (`#value_argument_forms`), in normal form.
    fn lower_val(&mut self, a: &ast::Type, kind: Kind, pname: &str) -> Option<Val> {
        let before = self.diags.len();
        let v = self.lower_val_in(a, kind, pname);
        self.no_value_brackets(a, v.is_some(), before);
        v
    }

    /// Reports the brackets around a value argument or an operand, as
    /// [`Checker::no_brackets`] does. A name that is wrong by itself, and a type,
    /// are replaced with them.
    fn no_value_brackets(&mut self, a: &ast::Type, right: bool, before: usize) {
        if right || matches!(a.kind, ast::TypeKind::Literal(_) | ast::TypeKind::Op { .. }) {
            self.no_brackets(a, right, before);
        }
    }

    fn lower_val_in(&mut self, a: &ast::Type, kind: Kind, pname: &str) -> Option<Val> {
        let v = self.val_atom_or_op(a, kind, pname, true)?;
        match v.normalize() {
            Ok(v) => {
                let difference = matches!(v, Val::Op(ValOp::Sub, _));
                let w = Written {
                    value: v.clone(),
                    unproved: difference.then(Vec::new),
                    named: true,
                };
                self.written(w, a.span).then_some(v)
            }
            Err(e) => {
                // #value_argument_fits_kind
                self.value_error(v, e, a.span);
                None
            }
        }
    }

    fn val_atom_or_op(&mut self, a: &ast::Type, kind: Kind, pname: &str, top: bool) -> Option<Val> {
        let wrong = |c: &mut Self, found: &str| {
            c.error(
                category::TYPE,
                a.span,
                format!("{pname} expects {}, found {found}", kind.describe()),
            );
            None
        };
        match &a.kind {
            ast::TypeKind::Literal(ast::Literal::Number(n)) => {
                if kind != Kind::Usize {
                    return wrong(self, "a number");
                }
                if n.suffix.is_some() {
                    // #value_argument_forms
                    self.error(
                        category::TYPE,
                        a.span,
                        "a value argument's literal takes no suffix",
                    );
                    return None;
                }
                let syntax::token::NumberValue::Int(v) = &n.value else {
                    return wrong(self, "a float");
                };
                match v.to_u64() {
                    Some(k) if !n.negative && k <= ty::USIZE_KIND_MAX => Some(Val::Nat(k)),
                    _ => {
                        // #value_argument_fits_kind
                        self.error(
                            category::TYPE,
                            a.span,
                            "the value does not fit a usize on every target",
                        );
                        None
                    }
                }
            }
            ast::TypeKind::Literal(ast::Literal::Bool(b)) => {
                if kind != Kind::Bool {
                    return wrong(self, "a bool");
                }
                Some(Val::Bool(*b))
            }
            ast::TypeKind::Name(n) => {
                let nr = self.res.name(n)?;
                match nr.res {
                    Res::Local(l) => match self.local_params.get(&l) {
                        Some(&p) => {
                            if p.kind != kind {
                                let found = match p.kind {
                                    Kind::Type => "a type".to_string(),
                                    k => format!("a value parameter of kind {}", kind_name(k)),
                                };
                                return wrong(self, &found);
                            }
                            Some(Val::Param(p))
                        }
                        None => None,
                    },
                    _ => {
                        let found = format!("the {} {}", self.noun(a), name_text(n));
                        wrong(self, &found)
                    }
                }
            }
            ast::TypeKind::Op { op, operands } => {
                if !top {
                    // #flat_operands
                    self.error(
                        category::TYPE,
                        a.span,
                        "an operand cannot be an expression; write one operator over its operands",
                    );
                    return None;
                }
                let Some(vop) = ValOp::from_name(&op.name) else {
                    self.error(
                        category::TYPE,
                        op.span,
                        format!("{} is not a value operator", op.name),
                    );
                    return None;
                };
                if vop.kind() != kind {
                    self.error(
                        category::TYPE,
                        op.span,
                        format!(
                            "{} takes {} operands, and {pname} expects {}",
                            op.name,
                            kind_name(vop.kind()),
                            kind.describe()
                        ),
                    );
                    return None;
                }
                let arity_ok = match vop {
                    ValOp::Sub => operands.len() == 2,
                    ValOp::Not => operands.len() == 1,
                    _ => operands.len() >= 2,
                };
                if !arity_ok {
                    self.error(
                        category::TYPE,
                        a.span,
                        format!("{} takes the wrong number of operands here", op.name),
                    );
                    return None;
                }
                let mut xs = Vec::new();
                for o in operands {
                    let before = self.diags.len();
                    let x = self.val_atom_or_op(o, kind, pname, false);
                    // an expression is no operand, so it is replaced too
                    if !matches!(o.kind, ast::TypeKind::Op { .. }) {
                        self.no_value_brackets(o, x.is_some(), before);
                    }
                    xs.push(x?);
                }
                Some(Val::Op(vop, xs))
            }
            _ => {
                if self.is_unresolved(a) || self.applied_value(a) {
                    return None;
                }
                let found = format!("a {}", self.noun(a));
                wrong(self, &found)
            }
        }
    }

    /// Declares the parameters of a forall list and lowers its bounds, which
    /// are put in scope (`#forall_list`, `#forall_bounds`).
    fn forall(&mut self, f: &ast::Forall) -> (Vec<ParamId>, Vec<Goal>) {
        let ps: Vec<ParamId> = f.params.iter().map(|p| self.declare_param(p)).collect();
        let mut bounds = Vec::new();
        let mut held = Vec::new();
        for b in &f.bounds {
            if let Some((g, values)) = self.lower_bound(b, false) {
                // what is reported here has no second report
                if !self.no_expression(&g.args, &b.args, A_BOUND) {
                    held.extend(values);
                }
                let g = self.names_one(&ps, g, b.span);
                self.push_listed(&ps, g.clone());
                bounds.push(g);
            } else {
                let g = self.wrong_bound(&ps, b);
                self.push_bound(g.clone());
                bounds.push(g);
            }
        }
        // the whole list is in scope for each of its bounds (#facts_in_scope)
        for (w, span) in held {
            self.written(w, span);
        }
        (ps, bounds)
    }

    /// Gives a bound of the list that declares `ps` back, if it names a
    /// parameter (`#bound_names`). One that names none is reported, and becomes
    /// a wrong bound that may be about any of the list.
    fn names_one(&mut self, ps: &[ParamId], g: Goal, span: Span) -> Goal {
        let mut free = HashSet::new();
        for a in &g.args {
            a.free_params(&mut free);
        }
        // an error may hide one, and is reported where it is
        if !free.is_empty() || g.args.iter().any(GArg::has_error) {
            return g;
        }
        self.error(
            category::IMPL,
            span,
            format!("the bound {} names no type parameter", self.show_goal(&g)),
        );
        // it was meant to name one of them
        wrong_goal(ps, g.args, true)
    }

    /// Declares a type or value parameter (`#type_parameters`,
    /// `#value_parameter_syntax`).
    fn declare_param(&mut self, p: &ast::TypeParam) -> ParamId {
        let (ident, kind) = match p {
            ast::TypeParam::Type(id) => (id, Kind::Type),
            ast::TypeParam::Value { name, kind, .. } => {
                let k = match &kind.kind {
                    ast::TypeKind::Name(n) if name_text(n) == "usize" => Some(Kind::Usize),
                    ast::TypeKind::Name(n) if name_text(n) == "bool" => Some(Kind::Bool),
                    _ => None,
                };
                if k.is_some() {
                    self.no_brackets(kind, true, self.diags.len());
                } else if !self.is_unresolved(kind) {
                    // #value_parameter_kinds
                    self.error(category::TYPE, kind.span, "the kinds are usize and bool");
                }
                (name, k.unwrap_or_else(|| meant_kind(kind)))
            }
        };
        let name = ident.name.clone();
        // #no_reused_type_parameters
        if self.cx.param_names.contains(&name) {
            self.error(
                category::TYPE,
                ident.span,
                format!("{name} is already a type parameter here"),
            );
        }
        // #type_parameter_not_a_type
        if self.is_type_name(&name) {
            let first = name.chars().next().unwrap_or('T').to_ascii_uppercase();
            let mut suggestion = String::new();
            let mut chars = name.chars();
            if let Some(c) = chars.next() {
                suggestion.push(c.to_ascii_uppercase());
                suggestion.extend(chars);
            }
            self.error(
                category::TYPE,
                ident.span,
                format!("{name} is an existing type; write {first} or {suggestion}Type"),
            );
        }
        self.cx.param_names.push(name.clone());
        let id = self.params.add(name, kind);
        if let Some(&l) = self.res.binders.get(&ident.span) {
            self.local_params.insert(l, id);
        }
        id
    }

    /// Whether a name is a type: built-in, or a struct, enum or alias of
    /// the current module.
    fn is_type_name(&self, name: &str) -> bool {
        if let Some(b) = crate::builtins::lookup(name)
            && matches!(
                b.kind(),
                BuiltinKind::Type | BuiltinKind::Enum(_) | BuiltinKind::Struct(_)
            )
        {
            return true;
        }
        let Some(m) = self.cx.module else {
            return false;
        };
        self.res.modules[m.0 as usize]
            .names
            .get(name)
            .is_some_and(|&id| {
                matches!(
                    self.res.item(id).kind,
                    ItemKind::Struct | ItemKind::Enum | ItemKind::Alias
                )
            })
    }

    /// Puts a bound in scope, with its supertraits (`#supertraits_implied`).
    fn push_bound(&mut self, g: Goal) {
        let mut bounds = std::mem::take(&mut self.cx.bounds);
        lookup::add_bound(&mut bounds, &g, &self.traits);
        self.cx.bounds = bounds;
    }

    /// Puts a bound of the forall list `ps` in scope. One with a report is there
    /// as a wrong one too.
    fn push_listed(&mut self, ps: &[ParamId], g: Goal) {
        if g.tr != TraitRef::Error
            && let Some(w) = refused_goal(ps, &g)
        {
            self.push_bound(w);
        }
        self.push_bound(g);
    }

    /// What stands for a bound that [`Checker::lower_bound`] gives nothing for,
    /// in the list that declares `ps`. If only its trait is wrong, it is about
    /// the parameters that it names. Whatever that trait was meant to be, the
    /// bound proves nothing of the others.
    fn wrong_bound(&self, ps: &[ParamId], b: &ast::Bound) -> Goal {
        let is_trait = self.res.name(&b.trait_name).is_some_and(|n| match n.res {
            Res::Item(t) => self.res.item(t).kind == ItemKind::Trait,
            Res::Builtin(b) => b.kind() == BuiltinKind::Bound,
            _ => false,
        });
        // with the trait's name left out, a parameter is in its place
        let mut named = Vec::from_iter(self.param_named(&b.trait_name));
        let mut clear = !is_trait;
        for a in &b.args {
            clear &= self.params_named(a, &mut named);
        }
        let any = !clear || named.is_empty();
        wrong_goal(ps, named, any)
    }

    /// The parameter that a name is, if it is one.
    fn param_named(&self, n: &ast::Name) -> Option<GArg> {
        let Res::Local(l) = self.res.name(n)?.res else {
            return None;
        };
        self.local_params.get(&l).map(|p| p.arg())
    }

    /// Adds the parameters that a written type names to `out`. Gives false if a
    /// name in it is not bound, or it has a forall list, which is not read here.
    fn params_named(&self, t: &ast::Type, out: &mut Vec<GArg>) -> bool {
        let mut each = |ts: &mut dyn Iterator<Item = &ast::Type>| {
            ts.fold(true, |clear, t| self.params_named(t, out) && clear)
        };
        match &t.kind {
            ast::TypeKind::Name(n) => {
                if let Some(p) = self.param_named(n)
                    && !out.contains(&p)
                {
                    out.push(p);
                }
                self.res.name(n).is_some()
            }
            ast::TypeKind::App { head, args } => {
                each(&mut args.iter()) && self.res.name(head).is_some()
            }
            ast::TypeKind::Op { operands, .. } => each(&mut operands.iter()),
            ast::TypeKind::Fn {
                forall,
                params,
                output,
            } => {
                let types = params.iter().map(|p| &p.ty);
                each(&mut types.chain([&**output])) && forall.is_none()
            }
            ast::TypeKind::Literal(_) => true,
        }
    }

    /// Reports each argument of a bound or an impl's input that holds an
    /// expression (`#where_expressions_appear`), also inside a type and in what
    /// an alias expands to (`#structure_checks_expand`). Gives whether one does.
    fn no_expression(&mut self, args: &[GArg], written: &[ast::Type], place: &str) -> bool {
        let mut found = false;
        for (a, w) in args.iter().zip(written) {
            if let Some(v) = ty::expression(a) {
                self.expression_error(a, v, place, w.span);
                found = true;
            }
        }
        found
    }

    /// A type is shown with the expression in it, which an alias may hide.
    fn expression_error(&mut self, a: &GArg, v: Val, place: &str, span: Span) {
        let mut message = format!("{place} holds no expression");
        if let GArg::Ty(t) = a {
            let v = self.show_arg(&GArg::Val(v));
            message.push_str(&format!(", and {} holds {v}", self.show(t)));
        }
        self.error(category::TYPE, span, message);
    }

    /// A bound, an impl's header or a supertrait (`#bound_syntax`). Whether it
    /// may hold an expression is left to the caller. So is what it writes, which
    /// is given to be checked once every bound around it is in scope. Those of an
    /// impl are when its header is read, so only what its inputs write is left.
    fn lower_bound(
        &mut self,
        b: &ast::Bound,
        header: bool,
    ) -> Option<(Goal, Vec<(Written, Span)>)> {
        let nr = self.res.name(&b.trait_name)?;
        let what = name_text(&b.trait_name);
        match nr.res {
            Res::Item(t) if self.res.item(t).kind == ItemKind::Trait => {
                let ps = self.adt_params(t);
                let kinds = self.param_kinds(&ps);
                let inputs = match header {
                    true => self.traits[&t].inputs,
                    false => ps.len(),
                };
                let (args, held) = self.bound_args(&what, &kinds, &b.args, inputs, b.span)?;
                let tr = TraitRef::Item(t);
                Some((Goal { tr, args }, held))
            }
            Res::Builtin(bi) if bi.kind() == BuiltinKind::Bound => {
                // #lt_le_meaning
                let kinds = [
                    ("A".to_string(), Kind::Usize),
                    ("B".to_string(), Kind::Usize),
                ];
                let (args, held) = self.bound_args(&what, &kinds, &b.args, 2, b.span)?;
                let tr = if bi.name() == "Lt" {
                    TraitRef::Lt
                } else {
                    TraitRef::Le
                };
                Some((Goal { tr, args }, held))
            }
            _ => {
                self.error(
                    category::TYPE,
                    b.trait_name.span,
                    format!("{what} is not a trait"),
                );
                None
            }
        }
    }

    // ---- fn literals (#anonymous_functions) ----

    /// A fn literal's signature, read once and kept by its span.
    fn fn_sig(&mut self, f: &ast::FnExpr, span: Span) -> Rc<FnSig> {
        if let Some(s) = self.fn_sigs.get(&span) {
            return s.clone();
        }
        let mark = self.cx.param_names.len();
        let bounds_mark = self.cx.bounds.len();
        let (forall, bounds) = match &f.forall {
            Some(fa) => self.forall(fa),
            None => (Vec::new(), Vec::new()),
        };
        let params = self.sig_params(&f.sig, true);
        let output = match &f.sig.output {
            Some(o) => self.lower_ty(o),
            None => {
                // #fn_signature: the parser reports it, as a loop's
                self.note_error(&Ty::Error, f.sig.span);
                Ty::Error
            }
        };
        self.cx.param_names.truncate(mark);
        self.cx.bounds.truncate(bounds_mark);
        // an auto-implemented method's defaults mark parameters optional. The
        // body sees each bound as written, and a use sees an error type where
        // one holds an expression, so neither reports it again
        let ty = FnTy {
            forall: forall.clone(),
            bounds: bounds.iter().map(Goal::without_expressions).collect(),
            params: params.iter().map(|p| p.ty.clone()).collect(),
            optional: 0,
            output: output.clone(),
        };
        let sig = Rc::new(FnSig {
            forall,
            bounds,
            params,
            output,
            ty,
        });
        self.fn_sigs.insert(span, sig.clone());
        sig
    }

    /// The parameters of a bar list. `signature`: with no `@`, every
    /// parameter is positional; a field list reads as if `@` came first
    /// (`#parameter_separator`).
    fn sig_params(&mut self, list: &ast::BarList, signature: bool) -> Vec<SigParam> {
        let at = match &list.at {
            Some(a) => a.index,
            None if signature => list.params.len(),
            None => 0,
        };
        let mut seen: HashSet<String> = HashSet::new();
        let mut out = Vec::new();
        for (i, p) in list.params.iter().enumerate() {
            let name = match &p.name {
                Binder::Name(id) => {
                    // #unique_parameters
                    if !seen.insert(id.name.clone()) {
                        self.error(
                            category::ARITY,
                            id.span,
                            format!("two parameters are named {}", id.name),
                        );
                    }
                    Some(id.name.clone())
                }
                Binder::Wildcard(_) => None,
            };
            let ty = self.lower_ty(&p.ty);
            out.push(SigParam {
                name,
                ty,
                has_default: p.default.is_some(),
                positional: i < at,
            });
        }
        out
    }

    // ---- brackets (#parens_vs_braces) ----

    /// A form is in `{ }` exactly when its value is a function, by the type
    /// known here (`#braces_for_functions`, `#bracket_by_known_type`). A fn
    /// literal's is checked with the literal (`#fn_in_braces`).
    fn check_bracket(&mut self, e: &ast::Expr, t: &Ty) {
        let Some(b) = e.bracket else {
            return;
        };
        if matches!(t, Ty::Error | Ty::Never) {
            return;
        }
        let braced = b == ast::Bracket::Brace;
        if braced != t.is_fn() {
            let what = form_word(e);
            let shown = expr::a(&self.show(t));
            let message = if t.is_fn() {
                format!("the {what} gives a function, {shown}; write it in {{ }}")
            } else {
                format!("the {what} gives {shown}, not a function; write it in ( )")
            };
            self.error(category::BRACKET, e.span, message);
        }
    }

    /// Takes back the report on the bracket of a value whose type is about to be
    /// reported, if the bracket is right for what is wanted there: a function,
    /// or a value that is none. The value is then the one mistake, and has its
    /// error still (`#wrong_bracket`). Only for a place where the type wanted is
    /// known: where two values just differ, correcting the other one leaves this
    /// bracket wrong. The forms inside that give the value, such as the last item
    /// of a do, have their bracket for the same reason, so theirs goes too.
    fn take_back_bracket(&mut self, e: &ir::Expr, wants_fn: bool) {
        if e.ty.is_fn() == wants_fn || matches!(e.ty, Ty::Error | Ty::Never) {
            return;
        }
        let about = |d: &Diagnostic| d.category == category::BRACKET && d.span == e.span;
        if let Some(i) = self.diags.iter().rposition(about) {
            self.diags.remove(i);
        }
        for value in gives(e) {
            self.take_back_bracket(value, wants_fn);
        }
    }

    /// Takes back the report on the brackets around a type, where a function type
    /// is wanted and `ty`, the type that `t` stands for, is none. One is written in
    /// [ ], so the brackets are right there, and the type is the one mistake.
    /// Around another function type they are wrong still (`#no_bracketed_names`),
    /// so the report stays. It is the last one on them, since
    /// [`Checker::lower_ty_opt`] makes it last. Not for an error type:
    /// the last one there may be what says why it is one.
    fn take_back_type_brackets(&mut self, t: &ast::Type, ty: &Ty) {
        if ty.is_fn() {
            return;
        }
        let about = |d: &Diagnostic| d.category == category::TYPE && Some(d.span) == t.brackets;
        if let Some(i) = self.diags.iter().rposition(about) {
            self.diags.remove(i);
        }
    }

    // ---- type errors ----

    /// Reports a value that does not fit the type expected of it, or the bare
    /// variants that give it ([`Checker::report_calls`]).
    fn coerce(&mut self, e: &ir::Expr, want: &Ty, place: &str) -> bool {
        self.name_calls(e, want, &KnownBy::Place);
        self.compare(e, want, place)
    }

    /// The same, where the variants in it that lack a type argument are named by
    /// the caller.
    fn compare(&mut self, e: &ir::Expr, want: &Ty, place: &str) -> bool {
        if ty::fits(&e.ty, want, &self.traits) {
            return true;
        }
        if self.report_calls(&[e], want, &KnownBy::Place) {
            return false;
        }
        self.take_back_bracket(e, want.is_fn());
        self.error(
            category::TYPE_MISMATCH,
            e.span,
            format!(
                "expected {} for {place}, found {}",
                expr::a(&self.show(want)),
                expr::a(&self.show(&e.ty))
            ),
        );
        false
    }

    /// Reports the bare variants with no fields that some values are from, if their
    /// calls are all that is missing where a type `want` is wanted
    /// (`#uncalled_variant`). Each needs its own call, so each has a report. If
    /// not, there is none, and this is false.
    fn report_calls(&mut self, values: &[&ir::Expr], want: &Ty, known_by: &KnownBy) -> bool {
        let each: Vec<_> = values.iter().map(|v| (*v, want.clone())).collect();
        let bare = self.lacking_calls(&each);
        if bare.is_empty() {
            return false;
        }
        for v in values {
            self.turn_brackets(v, want);
        }
        for (e, variant, want) in bare {
            let message = self.call_wanted(e, &variant, &want, known_by);
            self.error(category::UNCALLED_VARIANT, e.span, message);
            self.note_call_of_bound(&variant, e.span, e.span);
        }
        true
    }

    /// Takes note of a use of a name that is reported since it is bound to a bare
    /// variant without a call.
    fn note_call_of_bound(&mut self, bare: &Bare, name: Span, report: Span) {
        if let Some((res, bound)) = &bare.bound
            && bound.may_call
        {
            let value = bound.value.clone();
            self.calls_of_bound.push((*res, name, report, value));
        }
    }

    /// Adds to the reports on a name bound to a bare variant that the call may be
    /// written there as well (`#uncalled_variant`). That is so only if every use of
    /// the name needs the call: any other may want the function.
    fn blame_bindings(&mut self) {
        let calls = std::mem::take(&mut self.calls_of_bound);
        let mut used: HashMap<Res, usize> = HashMap::new();
        for (res, ..) in &calls {
            used.insert(*res, 0);
        }
        for name in self.res.names.values() {
            if let Some(n) = used.get_mut(&name.res) {
                *n += 1;
            }
        }
        let mut wrong: HashMap<Res, HashSet<Span>> = HashMap::new();
        for (res, name, ..) in &calls {
            wrong.entry(*res).or_default().insert(*name);
        }
        let mut reports: HashMap<Span, usize> = HashMap::new();
        for (i, d) in self.diags.iter().enumerate() {
            if d.category == category::UNCALLED_VARIANT {
                reports.entry(d.span).or_insert(i);
            }
        }
        for (res, name, report, value) in calls {
            if wrong[&res].len() < used[&res] {
                continue;
            }
            let name = self.src(name);
            if let Some(i) = reports.get(&report) {
                self.diags[*i].message += &format!(", or ({value}) where {name} is bound");
            }
        }
    }

    /// Checks the brackets of the forms that give the values of bare variants,
    /// whose calls are about to be asked for. Once those are written, such a form
    /// gives a `want`, which is no function, so ( ) is right around it and { } is
    /// wrong.
    fn turn_brackets(&mut self, e: &ir::Expr, want: &Ty) {
        if ty::fits(&e.ty, want, &self.traits) || self.disagree.contains(&e.span) {
            return;
        }
        let what = match &e.kind {
            ir::ExprKind::Do(_) => Some("do"),
            ir::ExprKind::If { .. } => Some("if"),
            ir::ExprKind::Match { .. } => Some("match"),
            _ => None,
        };
        if let Some(what) = what.filter(|_| e.ty.is_fn()) {
            let form = self.forms.get(&e.span);
            if form.is_some_and(|f| f.bracket == Some(ast::Bracket::Brace)) {
                let given = expr::a(&self.show_known(want));
                let message = format!("the {what} gives {given}, not a function; write it in ( )");
                self.error(category::BRACKET, e.span, message);
            } else {
                let about = |d: &Diagnostic| d.category == category::BRACKET && d.span == e.span;
                self.diags.retain(|d| !about(d));
            }
        }
        for (value, want) in self.parts(e, want) {
            self.turn_brackets(value, &want);
        }
    }

    /// The values inside `e` that its type is from, each with the type that it
    /// needs for `e` to be a `want` ([`Checker::inside`]). None if they are not
    /// enough to make it a `want`.
    fn parts<'e>(&self, e: &'e ir::Expr, want: &Ty) -> Vec<(&'e ir::Expr, Ty)> {
        let ir::ExprKind::Call(call) = &e.kind else {
            return self.inside(e, want);
        };
        let (Ty::Adt(adt, wanted), Ty::Adt(of, built)) = (want, &e.ty) else {
            return Vec::new();
        };
        if adt != of || call.copy.is_some() {
            return Vec::new();
        }
        // what no value in it says is as the call has it
        let fit = |k: usize| ty::fits_arg(&built[k], &wanted[k], &self.traits);
        let enough = match &call.callee {
            ir::Callee::Fn(ir::FnRef::Ctor { variant, .. }) => {
                let info = &self.adts[adt];
                let fields = &info.variants[variant.unwrap_or(0)].fields;
                let types = call.args.iter().map(|(i, _)| fields[*i].ty.clone());
                let types: Vec<Ty> = types.collect();
                let said = lookup::settles(&types, &info.params, &self.traits);
                let mut params = info.params.iter().enumerate();
                params.all(|(k, p)| said.contains(p) || fit(k))
            }
            _ => (1..wanted.len()).all(fit),
        };
        match enough {
            true => self.inside(e, want),
            false => Vec::new(),
        }
    }

    /// The values inside `e` that say what its type is, each with the type that it
    /// needs where a `want` is wanted of `e`: those that give a form its value, the
    /// fields of a struct or a variant, and the items of a list, an array or a box.
    /// That holds whatever else is wrong with `e`: a call may lack an argument, or
    /// have a source of another type, and an array another length.
    fn inside<'e>(&self, e: &'e ir::Expr, want: &Ty) -> Vec<(&'e ir::Expr, Ty)> {
        let ir::ExprKind::Call(call) = &e.kind else {
            return gives(e).into_iter().map(|v| (v, want.clone())).collect();
        };
        let (Ty::Adt(adt, wanted), ir::Callee::Fn(callee)) = (want, &call.callee) else {
            return Vec::new();
        };
        // a type argument that is written in the call says what its values are
        if self.has_type_args(e) {
            return Vec::new();
        }
        match callee {
            ir::FnRef::Ctor {
                adt: of, variant, ..
            } if of == adt => {
                let info = &self.adts[adt];
                let fields = &info.variants[variant.unwrap_or(0)].fields;
                let s = info.params.iter().copied().zip(wanted.iter().cloned());
                let s: ty::Subst = s.collect();
                let part = |(i, v): &'e (usize, ir::Expr)| (v, fields[*i].ty.subst(&s));
                call.args.iter().map(part).collect()
            }
            ir::FnRef::Builtin { id, .. } => {
                // each holds items of its first type argument, also where another
                // of the three is wanted
                let of = matches!(adt, Adt::List | Adt::Array | Adt::Box)
                    && matches!(id.name(), "list" | "array" | "box");
                let item = wanted.first().and_then(GArg::as_ty).filter(|_| of);
                let each = |item: &Ty| call.args.iter().map(|(_, v)| (v, item.clone())).collect();
                item.map_or(Vec::new(), each)
            }
            _ => Vec::new(),
        }
    }

    /// Whether a call has a type argument written after its callee's name.
    fn has_type_args(&self, call: &ir::Expr) -> bool {
        let Some(AstExpr::Call { callee, .. }) = self.forms.get(&call.span).map(|f| &f.kind) else {
            return false;
        };
        matches!(&callee.kind, AstExpr::Name { type_args, .. } if !type_args.is_empty())
    }

    /// A type that a place wants as a message for a bare variant shows it: only its
    /// name, if there is an error in it.
    fn show_known(&self, t: &Ty) -> String {
        match t {
            Ty::Adt(adt, _) if t.has_error() => ty::adt_name(*adt, self),
            _ => self.show(t),
        }
    }

    /// The bare variants that some values are from, each with the type that is
    /// wanted there, if each value fits the type beside it once those are called,
    /// and not before.
    fn lacking_calls<'e>(&self, values: &[(&'e ir::Expr, Ty)]) -> Vec<(&'e ir::Expr, Bare, Ty)> {
        let mut bare = Vec::new();
        if !values
            .iter()
            .all(|(v, want)| self.fits_called(v, want, &mut bare))
        {
            bare.clear();
        }
        bare
    }

    /// Whether a value fits `want` once each bare variant that it is from is
    /// called. Those are put in `bare`. A part of it that has a report of its own
    /// is left out.
    fn fits_called<'e>(
        &self,
        e: &'e ir::Expr,
        want: &Ty,
        bare: &mut Vec<(&'e ir::Expr, Bare, Ty)>,
    ) -> bool {
        if ty::fits(&e.ty, want, &self.traits) || self.disagree.contains(&e.span) {
            return true;
        }
        if let Some(variant) = self.bare_variant(e) {
            let fits = self.call_fits(&variant, want);
            bare.push((e, variant, want.clone()));
            return fits;
        }
        let parts = self.parts(e, want);
        !parts.is_empty()
            && parts
                .iter()
                .all(|(v, want)| self.fits_called(v, want, bare))
    }

    /// Says of the bare variants that `e` is from, each reported for a
    /// missing type argument, that they lack their call, now that a value of type
    /// `want` is known to be wanted (`#uncalled_variant`). Each keeps its report,
    /// with that category and message. This is done again for each value that `e`
    /// stands in: a type from further out goes before one from further in, and the
    /// type of a place before one that only values beside the variant gave.
    fn name_calls(&mut self, e: &ir::Expr, want: &Ty, known_by: &KnownBy) {
        if self.open_calls.is_empty() || !matches!(want, Ty::Adt(..)) {
            return;
        }
        if let Some(open) = self.open_calls.get(&e.span)
            && let Some(bare) = self.bare_variant(e)
            && self.call_fits(&bare, want)
        {
            let (mut wanted, mut beside) = (open.wanted.clone(), open.beside.clone());
            let said = match known_by {
                KnownBy::Place => &mut wanted,
                _ => &mut beside,
            };
            *said = self.over(Some(want), said.as_ref());
            if (&wanted, &beside) != (&open.wanted, &open.beside) {
                self.name_call(e, &bare, wanted, beside);
            }
        }
        for (value, want) in self.inside(e, want) {
            self.name_calls(value, &want, known_by);
        }
    }

    /// Writes the report of one such variant, `e`, now that it is known what its
    /// call has to build.
    fn name_call(&mut self, e: &ir::Expr, bare: &Bare, wanted: Option<Ty>, beside: Option<Ty>) {
        let about = |d: &Diagnostic| {
            d.span == e.span && matches!(d.category, category::TYPE | category::UNCALLED_VARIANT)
        };
        let end = self.diags.len().min(self.open_calls[&e.span].report + 1);
        let report = self.diags[..end].iter().rposition(about);
        let known = self.over(wanted.as_ref(), beside.as_ref());
        let (Some(report), Some(want)) = (report, known) else {
            return;
        };
        let says = self.call_wanted(e, bare, &want, &KnownBy::Place);
        let sure = beside.as_ref().map(|t| self.without_ctors(t));
        let sure = self.over(wanted.as_ref(), sure.as_ref());
        if let Some(sure) = sure.filter(|sure| *sure != want) {
            let without = self.call_wanted(e, bare, &sure, &KnownBy::Place);
            let says = says.clone();
            self.doubts.insert(e.span, Doubt { says, without });
        } else {
            self.doubts.remove(&e.span);
        }
        self.diags[report] = Diagnostic::error(category::UNCALLED_VARIANT, e.span, says);
        let open = OpenCall {
            report,
            wanted,
            beside,
        };
        self.open_calls.insert(e.span, open);
    }

    /// What two types say together. Where they disagree, the first is right.
    fn over(&self, first: Option<&Ty>, then: Option<&Ty>) -> Option<Ty> {
        match (first, then) {
            (Some(a), Some(b)) if ty::fits(b, a, &self.traits) => {
                Some(ty::merge(a, b, &self.traits))
            }
            _ => first.or(then).cloned(),
        }
    }

    /// `t` with an error type in place of each function that may be a struct or a
    /// variant with no fields, written without its call: a `[-> W]` for such a W.
    fn without_ctors(&self, t: &Ty) -> Ty {
        let fieldless = |of: &Adt| {
            let info = self.adts.get(of);
            info.is_some_and(|info| info.variants.iter().any(|v| v.fields.is_empty()))
        };
        match t {
            Ty::Fn(f) if f.params.is_empty() => match &f.output {
                Ty::Adt(of, _) if fieldless(of) => Ty::Error,
                _ => t.clone(),
            },
            Ty::Adt(adt, args) => {
                let args = args.iter().map(|a| match a {
                    GArg::Ty(t) => GArg::Ty(self.without_ctors(t)),
                    GArg::Val(_) => a.clone(),
                });
                Ty::Adt(*adt, args.collect())
            }
            _ => t.clone(),
        }
    }

    /// Takes a type argument out of a suggestion if only a bare variant may have
    /// given it, as the `[-> W]` of a W.Fist, and there is another report in the
    /// same item. Then that variant may lack its call, or something else says what
    /// the type is once the other mistake is corrected.
    fn settle_doubts(&mut self) {
        let doubts = std::mem::take(&mut self.doubts);
        if doubts.is_empty() {
            return;
        }
        let modules = &self.project.modules;
        let modules: HashMap<_, _> = modules.iter().map(|m| (m.file, &m.items)).collect();
        let item_of = |span: Span| {
            let items = modules.get(&span.file)?;
            let after = items.partition_point(|i| i.span.start <= span.start);
            Some((span.file, after))
        };
        // a missing type argument is no other mistake
        let own = |d: &Diagnostic| {
            let open = matches!(d.category, category::TYPE | category::UNCALLED_VARIANT)
                && self.open_calls.contains_key(&d.span);
            open || doubts.get(&d.span).is_some_and(|t| t.says == d.message)
        };
        let before = self.project.diagnostics.iter().chain(&self.res.diagnostics);
        let all = before.chain(&self.diags);
        let others = all.filter(|d| d.is_error() && !own(d));
        let wrong: HashSet<_> = others.filter_map(|d| item_of(d.span)).collect();
        for d in &mut self.diags {
            if let Some(doubt) = doubts.get(&d.span)
                && doubt.says == d.message
                && item_of(d.span).is_some_and(|item| wrong.contains(&item))
            {
                d.message.clone_from(&doubt.without);
            }
        }
    }

    /// The message for a bare variant where a value of type `want` is wanted,
    /// which its call would build. `known_by` says how that type is known.
    fn call_wanted(&self, e: &ir::Expr, bare: &Bare, want: &Ty, known_by: &KnownBy) -> String {
        let name = one_line(&self.src(e.span));
        let ctor = Ty::func(Vec::new(), want.clone());
        let ctor = (!want.has_error()).then(|| expr::a(&self.show(&ctor)));
        let wanted = expr::a(&self.show_known(want));
        let why = match known_by {
            KnownBy::Beside => String::new(),
            KnownBy::Settled(why) => format!("; {why}"),
            _ => format!(", where {wanted} is expected"),
        };
        let at_place = why.starts_with(',');
        if let Some((_, bound)) = &bare.bound {
            let is = match ctor {
                Some(ctor) if at_place => format!(", {ctor} bound without a call"),
                _ => ", bound without a call".to_string(),
            };
            return format!("{name} is {}{is}{why}; write ({name})", bound.variant);
        }
        let ctor = match ctor {
            Some(ctor) if at_place => format!(", {ctor}"),
            _ => String::new(),
        };
        let call = self.call_text(e, bare, want);
        format!("{name} is a constructor{ctor}{why}; write ({call})")
    }

    /// The variant with no fields that `e` is, written without its call.
    fn bare_variant(&self, e: &ir::Expr) -> Option<Bare> {
        match &e.kind {
            ir::ExprKind::Func(ir::FnRef::Ctor {
                adt,
                variant: Some(v),
                targs,
            }) if self.adts[adt].variants[*v].fields.is_empty() => {
                let open = self.unsettled.get(&e.span);
                Some(Bare {
                    ty: Ty::Adt(*adt, targs.clone()),
                    open: open.map_or(Vec::new(), |(_, open)| open.clone()),
                    bound: None,
                })
            }
            ir::ExprKind::Local(_) | ir::ExprKind::Global(_) => {
                let (res, bound) = match &e.kind {
                    ir::ExprKind::Local(l) => {
                        (Res::Local(*l), self.locals.get(l)?.uncalled.clone()?)
                    }
                    ir::ExprKind::Global(id) => (Res::Item(*id), self.bound_variant(*id)?),
                    _ => return None,
                };
                let Ty::Fn(f) = &e.ty else {
                    return None;
                };
                Some(Bare {
                    ty: f.output.clone(),
                    open: Vec::new(),
                    bound: Some((res, bound)),
                })
            }
            _ => None,
        }
    }

    /// How the module names a variant of `adt`, if it can, which is written as
    /// `variant` in the module that binds it.
    fn variant_path(&self, adt: Adt, variant: &str) -> Option<String> {
        let of = match adt {
            Adt::Item(id) => self.path(id)?,
            _ => ty::adt_name(adt, self),
        };
        let name = without_targs(variant).rsplit('.').next()?;
        Some(format!("{of}.{name}"))
    }

    /// The bare variant that a define is bound to, by itself or through the
    /// defines in its value, if there is one. It reads what is written, since the
    /// define may not be checked yet.
    fn bound_variant(&self, id: ItemId) -> Option<Bound> {
        let mut chain = Vec::new();
        let mut at = id;
        let variant: Option<Rc<str>> = loop {
            if let Some(known) = self.bound_to.borrow().get(&at) {
                break known.clone();
            }
            // none, if the chain comes back to it
            self.bound_to.borrow_mut().insert(at, None);
            chain.push(at);
            match self.bound_name(at) {
                Some((_, Res::Item(of))) => at = of,
                Some((written, Res::Variant(of, v))) => {
                    break self.fieldless(Adt::Item(of), v).then_some(written.into());
                }
                Some((written, Res::BuiltinVariant(b, v))) => {
                    let adt = expr::builtin_adt(b.name());
                    break self.fieldless(adt, v).then_some(written.into());
                }
                _ => break None,
            }
        };
        for define in chain {
            self.bound_to.borrow_mut().insert(define, variant.clone());
        }
        let AstItem::Define { ty, .. } = &self.item_ast(id).kind else {
            return None;
        };
        Some(Bound {
            variant: variant?,
            value: self.bound_name(id)?.0,
            may_call: ty.is_none(),
        })
    }

    /// The name that is a define's value, as it is written, and what it stands
    /// for, if the value is only a name.
    fn bound_name(&self, id: ItemId) -> Option<(String, Res)> {
        let AstItem::Define { value, .. } = &self.item_ast(id).kind else {
            return None;
        };
        let AstExpr::Name { name, type_args } = &value.kind else {
            return None;
        };
        let nr = self.res.name(name)?;
        (nr.parts == name.parts.len()).then(|| (self.name_use(name, type_args), nr.res))
    }

    fn fieldless(&self, adt: Adt, variant: usize) -> bool {
        let info = self.adts.get(&adt);
        info.is_some_and(|info| info.variants[variant].fields.is_empty())
    }

    /// Whether the call of a bare variant fits `want`. The type arguments that it
    /// lacks may be any.
    fn call_fits(&self, bare: &Bare, want: &Ty) -> bool {
        let open = bare.open.iter().map(|p| {
            let any = GArg::Ty(Ty::Error);
            (*p, any)
        });
        ty::fits(&bare.ty.subst(&open.collect()), want, &self.traits)
    }

    /// The call of a bare variant, without its ( ): the type arguments that are
    /// written stay, and `want` gives the others. One that is not known, or that
    /// the module has no name for, has the name of its parameter, for the reader to
    /// fill in, or _ where that name stands for something.
    fn call_text(&self, e: &ir::Expr, bare: &Bare, want: &Ty) -> String {
        let written = self.as_written(e.span);
        let (Ty::Adt(adt, own), Ty::Adt(_, wanted)) = (&bare.ty, want) else {
            return written;
        };
        let open = |a: &GArg| bare.open.iter().any(|p| p.arg() == *a);
        let kept = !own.iter().any(GArg::has_error);
        let args: Vec<Option<String>> = own
            .iter()
            .zip(wanted)
            .map(|(a, w)| {
                let known = [a, w].into_iter().find(|a| !open(a) && !a.has_error());
                known.and_then(|a| self.written_here(a))
            })
            .collect();
        let known: Vec<&String> = args.iter().flatten().collect();
        let mut call = match kept {
            true => written.clone(),
            false => without_targs(&written).to_string(),
        };
        for ((a, p), text) in own.iter().zip(&self.adts[adt].params).zip(&args) {
            if kept && !open(a) {
                continue;
            }
            call.push(' ');
            call.push_str(&match text {
                Some(text) => text.clone(),
                None => match self.hole(*p, &known) {
                    name if self.names_type(&name) => "[_]".to_string(),
                    name => format!("[{name}]"),
                },
            });
        }
        call
    }

    /// A type or value argument in [ ], as the module can write it, or None if it
    /// has no name for a type in it.
    fn written_here(&self, a: &GArg) -> Option<String> {
        let here = Here {
            checker: self,
            unnamed: Cell::new(false),
        };
        let text = ty::show_arg(a, &here);
        (!here.unnamed.get()).then(|| ty::bracketed(text))
    }

    /// Whether a name stands for a type parameter in scope, or for an item of the
    /// module.
    fn names_type(&self, name: &str) -> bool {
        let module = self.cx.module.map(|m| &self.res.modules[m.0 as usize]);
        self.cx.param_names.iter().any(|p| p == name)
            || module.is_some_and(|m| m.names.contains_key(name))
    }

    /// How the module names an item (`#prefix_qualified_access`), if it can.
    fn path(&self, id: ItemId) -> Option<String> {
        let (res, name) = (self.res, self.item_name(id));
        let (here, there) = (self.cx.module?, res.item(id).module);
        if here == there || res.prelude == Some(there) {
            return Some(name);
        }
        if !res.modules[there.0 as usize].exports.contains(&id) {
            return None;
        }
        let prefixes = res.modules[here.0 as usize].prefixes.iter();
        let to_it = prefixes.filter(|(_, m)| **m == there).map(|(p, _)| p);
        Some(format!("{}::{name}", to_it.min()?))
    }
}

/// The name in a use of one, which may have type arguments after it.
fn without_targs(written: &str) -> &str {
    let end = written.find(|c: char| c.is_whitespace() || c == '[');
    &written[..end.unwrap_or(written.len())]
}

/// Text of the program, for a message.
fn one_line(text: &str) -> String {
    let lines = text.lines().map(|l| l.split(';').next().unwrap_or(l));
    let words: Vec<&str> = lines.flat_map(str::split_whitespace).collect();
    words.join(" ")
}

/// How the type is known that is wanted where a bare variant stands.
enum KnownBy {
    /// It is that of the place, such as an annotation or a parameter.
    Place,
    /// It is that of another branch or arm.
    Beside,
    /// The words say what settles it.
    Settled(String),
}

impl KnownBy {
    /// `why` shows what settles `want`, unless that has an error in it, which is
    /// not known.
    fn settled(want: &Ty, why: String) -> KnownBy {
        match want.has_error() {
            true => KnownBy::Place,
            false => KnownBy::Settled(why),
        }
    }
}

/// A variant with no fields, written without its call (`#uncalled_variant`).
struct Bare {
    /// The type that its call builds, with each type parameter in `open` as
    /// itself.
    ty: Ty,
    /// The type parameters that nothing settles.
    open: Vec<ParamId>,
    /// The local or define that stands for it, if one does.
    bound: Option<(Res, Bound)>,
}

/// Names types as the module that is checked writes them, for code that a
/// message says to write.
struct Here<'c, 'a> {
    checker: &'c Checker<'a>,
    /// Whether the module has no name for one of them.
    unnamed: Cell<bool>,
}

impl Namer for Here<'_, '_> {
    fn param_name(&self, p: ParamId) -> String {
        self.checker.param_name(p)
    }

    fn item_name(&self, id: ItemId) -> String {
        self.checker.path(id).unwrap_or_else(|| {
            self.unnamed.set(true);
            self.checker.item_name(id)
        })
    }
}

/// A bound with an error, in the list that declares `ps`. It may be about the
/// parameters in `args`, and about any of the list if `any`.
fn wrong_goal(ps: &[ParamId], mut args: Vec<GArg>, any: bool) -> Goal {
    if any {
        args.extend(ty::param_args(ps));
        args.push(GArg::Ty(Ty::Error));
    }
    let tr = TraitRef::Error;
    Goal { tr, args }
}

/// What stands beside a bound of the list that declares `ps` if an argument of
/// it has a report: one with an expression is about the parameters in it, and
/// one with an error may hide which it is about.
fn refused_goal(ps: &[ParamId], g: &Goal) -> Option<Goal> {
    let hidden = g.args.iter().any(GArg::has_error);
    let refused = hidden || g.args.iter().any(|a| ty::expression(a).is_some());
    refused.then(|| wrong_goal(ps, g.args.clone(), hidden))
}

/// The type that main has (`#main_type`).
fn main_type() -> Ty {
    Ty::func(Vec::new(), Ty::Unit)
}

/// The expressions inside a form whose value is the form's: the last item of a
/// do, the branches of an if and the arms of a match. A when's or unless's body
/// is none, since such a form is a Unit whatever stands in it.
fn gives(e: &ir::Expr) -> Vec<&ir::Expr> {
    match &e.kind {
        ir::ExprKind::Do(items) => items.last().into_iter().collect(),
        // the branch that a when or unless leaves out stands where the form does
        ir::ExprKind::If { then, els, .. } if then.span != e.span && els.span != e.span => {
            vec![then, els]
        }
        ir::ExprKind::Match { arms, .. } => arms.iter().filter_map(ir::Arm::value).collect(),
        _ => Vec::new(),
    }
}

/// What a message calls a built-in name.
fn builtin_noun(kind: BuiltinKind) -> &'static str {
    match kind {
        BuiltinKind::Type | BuiltinKind::Enum(_) | BuiltinKind::Struct(_) => "type",
        BuiltinKind::Bound => "built-in bound",
        BuiltinKind::SpecialForm => "special form",
        BuiltinKind::Function | BuiltinKind::Variadic | BuiltinKind::Intrinsic => {
            "built-in function"
        }
    }
}

/// What a value parameter's kind stands for where it is none, which has a
/// report. The uses of the parameter are checked against it, so it is what the
/// name was most likely meant to be: `(N : Bool)` a bool, `(T : Type)` a type.
fn meant_kind(kind: &ast::Type) -> Kind {
    let ast::TypeKind::Name(n) = &kind.kind else {
        return Kind::Usize;
    };
    match name_text(n).to_ascii_lowercase().as_str() {
        "bool" | "boolean" => Kind::Bool,
        "type" => Kind::Type,
        _ => Kind::Usize,
    }
}

/// How a message names a form.
fn form_word(e: &ast::Expr) -> &'static str {
    match &e.kind {
        AstExpr::Call { .. } => "call",
        AstExpr::Do(_) => "do",
        AstExpr::If { .. } => "if",
        AstExpr::When { .. } => "when",
        AstExpr::Unless { .. } => "unless",
        AstExpr::Match { .. } => "match",
        AstExpr::Loop { .. } => "loop",
        AstExpr::Recur(_) => "recur",
        AstExpr::For { .. } => "for",
        AstExpr::Let { .. } => "let",
        _ => "form",
    }
}

pub(crate) fn name_text(n: &ast::Name) -> String {
    let mut s = String::new();
    for p in &n.prefix {
        s.push_str(&p.name);
        s.push_str("::");
    }
    for (i, p) in n.parts.iter().enumerate() {
        if i > 0 {
            s.push('.');
        }
        match p {
            ast::NamePart::Ident(id) => s.push_str(&id.name),
            ast::NamePart::Index(k, _) => s.push_str(&k.to_string()),
        }
    }
    s
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Type => "type",
        Kind::Usize => "usize",
        Kind::Bool => "bool",
    }
}

/// The parameters of a built-in generic type, by name and kind.
pub(crate) fn builtin_adt_kinds(a: Adt) -> &'static [(&'static str, Kind)] {
    match a {
        Adt::List | Adt::Box | Adt::Option => &[("T", Kind::Type)],
        Adt::Array => &[("T", Kind::Type), ("N", Kind::Usize)],
        Adt::Map => &[("K", Kind::Type), ("V", Kind::Type)],
        Adt::Result => &[("T", Kind::Type), ("E", Kind::Type)],
        Adt::Pair => &[("A", Kind::Type), ("B", Kind::Type)],
        Adt::ParseError | Adt::Item(_) => &[],
    }
}

/// The segment each fn literal directly inside `exprs` takes in its path
/// (`#function_path`, `#same_name_positions`): fn.N for an unnamed fn, by
/// its position among the unnamed ones, and its name for a named fn, with
/// its position among those of the same name when the name repeats.
/// Fancy strings do not count.
pub(crate) fn fn_segments(exprs: &[ast::Expr]) -> HashMap<Span, String> {
    let mut found: Vec<(Span, Option<String>)> = Vec::new();
    for e in exprs {
        collect_fns(e, &mut found);
    }
    let mut out = HashMap::new();
    let mut unnamed = 0;
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (_, n) in &found {
        if let Some(n) = n {
            *counts.entry(n.clone()).or_default() += 1;
        }
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (span, n) in found {
        let seg = match n {
            None => {
                unnamed += 1;
                format!("fn.{}", unnamed - 1)
            }
            Some(n) if counts[&n] > 1 => {
                let k = seen.entry(n.clone()).or_default();
                *k += 1;
                format!("{n}.{}", *k - 1)
            }
            Some(n) => n,
        };
        out.insert(span, seg);
    }
    out
}

/// The fn literals directly inside an expression, in source order: not
/// those inside another fn literal.
fn collect_fns(e: &ast::Expr, out: &mut Vec<(Span, Option<String>)>) {
    let each = |x: &ast::Expr, out: &mut Vec<_>| collect_fns(x, out);
    match &e.kind {
        AstExpr::Fn(f) => out.push((e.span, f.name.as_ref().map(|n| n.name.clone()))),
        AstExpr::Call { callee, args } => {
            each(callee, out);
            for a in args {
                if let ast::Arg::Positional(x) | ast::Arg::Named(_, x) = a {
                    each(x, out);
                }
            }
        }
        AstExpr::Recur(args) => {
            for a in args {
                if let ast::Arg::Positional(x) | ast::Arg::Named(_, x) = a {
                    each(x, out);
                }
            }
        }
        AstExpr::Do(items) => {
            for x in items {
                each(x, out);
            }
        }
        AstExpr::If { cond, then, els } => {
            each(cond, out);
            each(then, out);
            each(els, out);
        }
        AstExpr::When { cond, body } | AstExpr::Unless { cond, body } => {
            each(cond, out);
            each(body, out);
        }
        AstExpr::Match { subject, arms } => {
            each(subject, out);
            for arm in arms {
                if let Some(g) = &arm.guard {
                    each(g, out);
                }
                if let ast::ArmBody::Value(v) = &arm.body {
                    each(v, out);
                }
            }
        }
        AstExpr::Loop { sig, body } => {
            for p in &sig.params {
                if let Some(d) = &p.default {
                    each(d, out);
                }
            }
            each(body, out);
        }
        AstExpr::For {
            params,
            cond,
            step,
            body,
            ..
        } => {
            for p in &params.params {
                if let Some(d) = &p.default {
                    each(d, out);
                }
            }
            each(cond, out);
            for a in step {
                if let ast::Arg::Positional(x) | ast::Arg::Named(_, x) = a {
                    each(x, out);
                }
            }
            each(body, out);
        }
        AstExpr::Let { value, .. } => each(value, out),
        AstExpr::Literal(_)
        | AstExpr::Fancy(_)
        | AstExpr::Name { .. }
        | AstExpr::Error
        | AstExpr::Intrinsic => {}
    }
}
