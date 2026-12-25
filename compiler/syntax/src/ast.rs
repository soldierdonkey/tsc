//! The syntax tree: a node for every form of `#syntactic_categories`.
//!
//! Sugar stays as written: `for` and fancy strings are expanded by the type
//! pass (`#for_expansion`, `#fancy_string_value`). What the parser cannot
//! know is left to the passes after it: whether a name is a local, a field
//! read or a variant (`#qualified_names`), and whether a form's bracket is
//! right (`#parens_vs_braces`).

use crate::source::{FileId, Span};
use crate::token::{Comment, FancyPart, NumberLit};

#[derive(Clone, Debug, PartialEq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

/// A name as written: `x`, `Weapon.Bow`, `jane.dept`, `grid.0.1`,
/// `circle::Shape.Round`. `::` binds tighter than `.`
/// (`#path_binds_tighter`), so the prefix comes first, then the parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    /// The segments before the last `::` (`#prefix_qualified_access`).
    pub prefix: Vec<Ident>,
    /// The first part is always an identifier. Later parts follow a `.`
    /// (`#qualified_names`, `#dot_index`).
    pub parts: Vec<NamePart>,
    pub span: Span,
}

impl Name {
    /// The name, when it is one identifier with no prefix.
    pub fn as_ident(&self) -> Option<&Ident> {
        match (self.prefix.as_slice(), self.parts.as_slice()) {
            ([], [NamePart::Ident(id)]) => Some(id),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum NamePart {
    Ident(Ident),
    Index(u64, Span),
}

/// What a let or parameter binds: a name, or `_`, which binds nothing
/// (`#unused_binding`).
#[derive(Clone, Debug, PartialEq)]
pub enum Binder {
    Name(Ident),
    Wildcard(Span),
}

/// The bracket a form was written in (`#parens_vs_braces`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bracket {
    Paren,
    Brace,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Number(NumberLit),
    Bool(bool),
    Char(char),
    Str(String),
    /// `()` (`#unit_literal`).
    Unit,
}

// ---- expressions (#expressions) ----

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    /// The bracket of a form; None for a name or a literal.
    pub bracket: Option<Bracket>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Literal(Literal),
    /// `intrinsic`, an impl entry's value in the prelude: a body only the
    /// compiler gives (`#intrinsic`).
    Intrinsic,
    /// A fancy string (`#fancy_strings`).
    Fancy(Vec<FancyPart>),
    /// A name and the type arguments written after it (`#type_arguments`).
    Name {
        name: Name,
        type_args: Vec<Type>,
    },
    /// A call (`#calls`), including one that builds a struct or variant
    /// (`#struct_construction`, `#enum_construction`).
    Call {
        callee: Box<Expr>,
        args: Vec<Arg>,
    },
    Do(Vec<Expr>),
    Fn(Box<FnExpr>),
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        els: Box<Expr>,
    },
    When {
        cond: Box<Expr>,
        body: Box<Expr>,
    },
    Unless {
        cond: Box<Expr>,
        body: Box<Expr>,
    },
    Match {
        subject: Box<Expr>,
        arms: Vec<Arm>,
    },
    Loop {
        sig: Box<BarList>,
        body: Box<Expr>,
    },
    Recur(Vec<Arg>),
    /// `(for |params| cond (recur step...) body)` (`#for`).
    For {
        params: Box<BarList>,
        cond: Box<Expr>,
        step: Vec<Arg>,
        step_span: Span,
        body: Box<Expr>,
    },
    Let {
        binder: Binder,
        ty: Option<Box<Type>>,
        value: Box<Expr>,
    },
    /// A form that did not parse. Its error is already reported.
    Error,
}

/// `{fn name? [forall ...]? |signature| body}` (`#anonymous_functions`).
#[derive(Clone, Debug, PartialEq)]
pub struct FnExpr {
    pub name: Option<Ident>,
    pub forall: Option<Forall>,
    pub sig: BarList,
    pub body: Expr,
}

/// An argument of a call or a recur, in the order written.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Positional(Expr),
    /// `name = value` (`#named_arguments`).
    Named(Ident, Expr),
    /// `..source` (`#copying_fields`). The span covers the `..`.
    Copy(Name, Span),
}

/// `pattern (if guard)? => value` (`#arms_and_guards`).
#[derive(Clone, Debug, PartialEq)]
pub struct Arm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: ArmBody,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ArmBody {
    Value(Expr),
    /// `ditto` (`#ditto`).
    Ditto(Span),
}

// ---- bar lists (#types_parameters_fields) ----

/// A signature or a field list. A signature has an output; a field list
/// does not (`#signature_output`).
#[derive(Clone, Debug, PartialEq)]
pub struct BarList {
    pub params: Vec<Param>,
    /// The separator `@`, if written (`#parameter_separator`).
    pub at: Option<At>,
    pub output: Option<Type>,
    pub span: Span,
}

/// Where `@` stands: the parameters before `index` are positional.
#[derive(Clone, Debug, PartialEq)]
pub struct At {
    pub index: usize,
    pub span: Span,
}

/// `name : Type` or `name : Type = default`.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: Binder,
    pub ty: Type,
    pub default: Option<Expr>,
    pub span: Span,
    /// In-place docs, for a field (`#doc_in_place`).
    pub docs: Docs,
}

// ---- types (#types) ----

#[derive(Clone, Debug, PartialEq)]
pub struct Type {
    pub kind: TypeKind,
    pub span: Span,
    /// The brackets around a type or a value argument that is whole without
    /// them: an error (`#no_bracketed_names`). Of several pairs, the outermost.
    /// The [ ] of a type argument after a name are not among them.
    pub brackets: Option<Span>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TypeKind {
    /// A type identifier, maybe with a prefix: `u32`, `T`, `circle::Shape`.
    /// In a value argument it may name a value parameter
    /// (`#value_arguments`).
    Name(Name),
    /// `[List u32]`, `[Array T (+ N 1)]` (`#generic_types`).
    App { head: Name, args: Vec<Type> },
    /// `[T... -> U]` or `[[forall T] T -> T]` (`#function_types`,
    /// `#generic_function_type`).
    Fn {
        forall: Option<Box<Forall>>,
        params: Vec<FnTypeParam>,
        output: Box<Type>,
    },
    /// A literal value argument: `4`, `true` (`#value_argument_forms`).
    Literal(Literal),
    /// An operator over value arguments: `(+ N 1)` (`#value_operators`).
    Op { op: Ident, operands: Vec<Type> },
}

/// A parameter of a function type. `optional` is the span of `= _`, which
/// only a trait's method type may write (`#optional_parameters`).
#[derive(Clone, Debug, PartialEq)]
pub struct FnTypeParam {
    pub ty: Type,
    pub optional: Option<Span>,
}

/// `[forall T (N : usize) with [Bound ...]...]` (`#forall_list`,
/// `#forall_bounds`).
#[derive(Clone, Debug, PartialEq)]
pub struct Forall {
    pub params: Vec<TypeParam>,
    pub bounds: Vec<Bound>,
    pub span: Span,
}

/// A parameter in a type header, forall list or trait header.
#[derive(Clone, Debug, PartialEq)]
pub enum TypeParam {
    Type(Ident),
    /// `(N : usize)` (`#value_parameter_syntax`).
    Value {
        name: Ident,
        kind: Type,
        span: Span,
    },
}

/// `[Trait Type...]`: a bound, an impl header or a supertrait
/// (`#headers_and_bounds_alike`).
#[derive(Clone, Debug, PartialEq)]
pub struct Bound {
    pub trait_name: Name,
    pub args: Vec<Type>,
    pub span: Span,
}

/// `Name` or `[Name T (N : usize)...]`: what a struct, enum, alias or trait
/// declares (`#generic_types`, `#trait_header`).
#[derive(Clone, Debug, PartialEq)]
pub struct TypeHeader {
    pub name: Ident,
    pub params: Vec<TypeParam>,
    /// Written in `[ ]`.
    pub bracketed: bool,
    pub span: Span,
}

// ---- patterns (#patterns) ----

#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PatternKind {
    /// `_` (`#wildcard_pattern`).
    Wildcard,
    /// A name: binds when it is a fresh identifier, compares when it names a
    /// top-level or built-in name (`#identifier_binds`, `#unpinned_name`).
    Name(Name),
    /// `^name` (`#pins`).
    Pin(Name),
    Literal(Literal),
    /// `(Name pattern... field = pattern... ..)` (`#constructor_patterns`).
    Ctor {
        name: Name,
        args: Vec<PatArg>,
    },
    /// `(list p...)` (`#list_patterns`).
    List(Vec<ListItem>),
    /// `(array p...)` (`#array_patterns`).
    Array(Vec<ListItem>),
    /// `(box p)` (`#box_pattern`).
    Box(Box<Pattern>),
    /// `name @ pattern` (`#at_binding`).
    At {
        name: Ident,
        pattern: Box<Pattern>,
    },
}

/// A part of a constructor pattern, in the order written.
#[derive(Clone, Debug, PartialEq)]
pub enum PatArg {
    Positional(Pattern),
    Field(Ident, Pattern),
    /// `..` (`#skipping_fields`).
    Rest(Span),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ListItem {
    Pattern(Pattern),
    /// `..` (`#rest_pattern`).
    Rest(Span),
}

// ---- items (#declarations, #traits, #programs) ----

/// The doc comment and lint commands attached to an item
/// (`#doc_attachment`, `#lint_command_form`). They are read by later steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Docs {
    /// The `;:` lines, in order.
    pub doc: Vec<Comment>,
    /// The `;!` lines, in order.
    pub lints: Vec<Comment>,
}

/// A top-level form.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    pub span: Span,
    pub docs: Docs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemKind {
    /// `(define name : T = value)` (`#define`).
    Define {
        name: Ident,
        ty: Option<Type>,
        value: Expr,
    },
    /// `(struct Header |fields|)` (`#struct_definition`).
    Struct {
        header: TypeHeader,
        fields: Option<BarList>,
    },
    /// `(enum Header Variant...)` (`#enum_definition`).
    Enum {
        header: TypeHeader,
        variants: Vec<Variant>,
    },
    /// `(type Header = Type)` (`#type_aliases`).
    Alias { header: TypeHeader, ty: Type },
    /// `(trait [Name T...] given ... with ... entry...)`
    /// (`#trait_declarations`).
    Trait {
        header: TypeHeader,
        given: Vec<Ident>,
        supertraits: Vec<Bound>,
        entries: Vec<TraitEntry>,
    },
    /// `(impl [forall ...]? [Trait T...] entry...)` (`#impls`).
    Impl {
        forall: Option<Forall>,
        header: Bound,
        entries: Vec<ImplEntry>,
    },
    /// `(mod a::b::c)` or `(mod b::c = a::b::c)` (`#mod`).
    Mod {
        prefix: Option<Vec<Ident>>,
        path: Vec<Ident>,
    },
    /// `(export name...)` (`#export`).
    Export(Vec<Ident>),
    /// An expression at the top level. Only doc examples and spec files hold
    /// these; the passes after the parser reject one in a module.
    Expr(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    pub name: Ident,
    pub fields: Option<BarList>,
    pub span: Span,
    pub docs: Docs,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TraitEntry {
    pub name: Ident,
    pub kind: TraitEntryKind,
    pub span: Span,
    pub docs: Docs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TraitEntryKind {
    /// `name : [Method Type]` (`#required_methods`).
    Required(Type),
    /// `name = {fn ...}` (`#auto_implemented_methods`).
    Auto(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImplEntry {
    pub name: Ident,
    pub value: Expr,
    pub span: Span,
    pub docs: Docs,
}

/// One parsed file (`#file_is_module`).
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub file: FileId,
    /// The module's path from the project root (`#module_path`).
    pub path: Vec<String>,
    /// The `;::` lines (`#module_docs`).
    pub doc: Vec<Comment>,
    /// The `;!!` lines (`#module_lint_commands`).
    pub lints: Vec<Comment>,
    pub items: Vec<Item>,
    /// The items, by index, whose names no code can reach: those a doc
    /// example's program adds for its own use, such as the main of an
    /// `example main:`, which does not hide the module's own main
    /// (`#example_kinds`). Empty in a module read from a file.
    pub hidden: Vec<usize>,
}
