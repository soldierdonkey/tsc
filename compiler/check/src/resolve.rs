//! Name resolution: every name becomes a local, a top-level item of its
//! module, a built-in, or an item reached through a prefix
//! (`#bindings_and_scope`, `#global_scope`, `#prefix_qualified_access`).
//!
//! It also checks the rules that are about names alone: unknown names,
//! `#unique_top_level_names`, `#reserved_names`, `#private_by_default`, the
//! export rules (`#export`) and the rules between modules (`#mod`,
//! `#import_cycles`, `#no_sibling_imports`, `#internal_modules`). Whether a
//! name is the right kind of thing where it stands, a type where a type
//! goes, is the type pass's check.
//!
//! The result is a side table keyed by the span of each name, so the tree
//! stays as the parser built it.

use std::collections::{HashMap, HashSet};

use syntax::ast::{
    Arg, ArmBody, BarList, Binder, Bound, Expr, ExprKind, Forall, Ident, ImplEntry, Item,
    ItemKind as AstItem, ListItem, Name, NamePart, PatArg, Pattern, PatternKind, TraitEntryKind,
    Type, TypeHeader, TypeKind, TypeParam,
};
use syntax::diag::category;
use syntax::{Diagnostic, Project, Span};

use crate::builtins::{self, BuiltinId, BuiltinKind};

/// The index of a module in [`Project::modules`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModuleId(pub u32);

/// The index of an item in [`Resolution::items`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub u32);

/// The index of a local binding in [`Resolution::locals`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalId(pub u32);

/// What a top-level item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    /// `is_fn`: its value is a fn literal, so defining it runs nothing
    /// (`#define_dependencies`).
    Define {
        is_fn: bool,
    },
    Struct,
    Enum,
    Alias,
    Trait,
    /// A trait's method, a top-level name of the trait's module
    /// (`#method_is_top_level`). `entry` indexes the trait's entries.
    Method {
        trait_item: ItemId,
        entry: usize,
    },
    Impl,
}

/// A top-level item.
#[derive(Clone, Debug)]
pub struct ItemInfo {
    pub module: ModuleId,
    /// The index of its form in the module's items. A method has its
    /// trait's index.
    pub index: usize,
    /// Its name; empty for an impl, which has none.
    pub name: String,
    /// Its name's span, or the impl's span.
    pub span: Span,
    pub kind: ItemKind,
}

/// What a name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Res {
    Local(LocalId),
    Item(ItemId),
    /// An enum's variant, by index (`#enum_construction`).
    Variant(ItemId, usize),
    Builtin(BuiltinId),
    /// A variant of a built-in enum (`#option_result_variants`).
    BuiltinVariant(BuiltinId, usize),
}

/// The resolution of a name: what its first `parts` parts refer to. The
/// parts after them read fields (`#qualified_names`), which the type pass
/// checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameRes {
    pub res: Res,
    pub parts: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalKind {
    Let,
    Param,
    /// A name a pattern binds (`#identifier_binds`, `#at_binding`).
    Pattern,
    /// A named fn's own name (`#fn_name_per_call`).
    FnName,
    TypeParam,
    /// `(N : usize)` (`#value_parameter_syntax`).
    ValueParam,
}

impl LocalKind {
    fn is_type_level(self) -> bool {
        matches!(self, LocalKind::TypeParam | LocalKind::ValueParam)
    }
}

#[derive(Clone, Debug)]
pub struct LocalInfo {
    pub name: String,
    pub span: Span,
    pub kind: LocalKind,
}

/// The code a mention is found in: an item's value, or one entry of an
/// impl.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Owner {
    /// A define's value, or a struct's or enum's field defaults.
    Item(ItemId),
    /// A method's auto-implemented body (`#auto_implemented_methods`).
    TraitBody(ItemId),
    /// An impl's entry, by index (`#impl_entries`).
    ImplEntry(ItemId, usize),
}

/// One module's top-level names.
#[derive(Clone, Debug, Default)]
pub struct ModuleScope {
    /// Every top-level name, methods included (`#method_is_top_level`).
    pub names: HashMap<String, ItemId>,
    /// Each prefix its mod forms bind, as written with `::`, to its module
    /// (`#default_prefix`, `#suffix_prefix`).
    pub prefixes: HashMap<String, ModuleId>,
    /// The modules its mod forms import, in the order of the forms. A
    /// module that did not load is left out.
    pub imports: Vec<(ModuleId, Span)>,
    /// The items it exports, with their parts: a trait's methods
    /// (`#export_includes_parts`).
    pub exports: HashSet<ItemId>,
}

/// The result of name resolution.
#[derive(Debug, Default)]
pub struct Resolution {
    /// Every top-level item, module by module, in file order. A trait's
    /// methods come right after it.
    pub items: Vec<ItemInfo>,
    /// Parallel to [`Project::modules`].
    pub modules: Vec<ModuleScope>,
    /// Each resolved name, by the span of its [`Name`].
    pub names: HashMap<Span, NameRes>,
    pub locals: Vec<LocalInfo>,
    /// Each binding site, by the span of the identifier that binds.
    pub binders: HashMap<Span, LocalId>,
    /// The items each owner's code mentions as values, in the order
    /// written: defines, structs and enums, by their constructors and
    /// variants (`#define_dependencies`). A method's mentions are left
    /// out: a call is followed only into the impl lookup finds
    /// (`#method_dependencies`), which the type pass adds.
    pub mentions: HashMap<Owner, Vec<ItemId>>,
    /// For each impl entry, the method it gives (`#impl_entries`).
    pub impl_methods: HashMap<(ItemId, usize), ItemId>,
    /// The item of each top-level form, by module and index. A trait's
    /// entry gives its trait.
    pub item_of: HashMap<(ModuleId, usize), ItemId>,
    /// The prelude's module (`#prelude_module`), when the project has it.
    pub prelude: Option<ModuleId>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Resolution {
    pub fn item(&self, id: ItemId) -> &ItemInfo {
        &self.items[id.0 as usize]
    }

    pub fn local(&self, id: LocalId) -> &LocalInfo {
        &self.locals[id.0 as usize]
    }

    /// The resolution of a name, by its span.
    pub fn name(&self, name: &Name) -> Option<NameRes> {
        self.names.get(&name.span).copied()
    }

    /// A name the prelude exports (`#prelude_module`): a trait or a method.
    pub fn prelude_item(&self, name: &str) -> Option<ItemId> {
        let scope = &self.modules[self.prelude?.0 as usize];
        let id = *scope.names.get(name)?;
        scope.exports.contains(&id).then_some(id)
    }

    /// The define of this name in a module, if there is one.
    pub fn define(&self, module: ModuleId, name: &str) -> Option<ItemId> {
        let id = *self.modules[module.0 as usize].names.get(name)?;
        matches!(self.item(id).kind, ItemKind::Define { .. }).then_some(id)
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// Resolves every name of a loaded project.
pub fn resolve(project: &Project) -> Resolution {
    let prelude = project
        .modules
        .iter()
        .position(|m| syntax::prelude::is_prelude(&m.path))
        .map(|i| ModuleId(i as u32));
    let mut r = Resolver {
        project,
        out: Resolution {
            modules: vec![ModuleScope::default(); project.modules.len()],
            prelude,
            ..Resolution::default()
        },
        module_ids: project
            .modules
            .iter()
            .enumerate()
            .map(|(i, m)| (m.path.clone(), ModuleId(i as u32)))
            .collect(),
        module: ModuleId(0),
        scopes: Vec::new(),
        owner: None,
        lacks_parameters: false,
    };
    // the prelude first, so a module's prefixes and names can clash with it
    // (#prefix_name_clashes, #unique_top_level_names)
    if let Some(m) = prelude {
        r.module = m;
        r.bind_prefixes();
        r.declare_items();
        r.read_exports();
    }
    let others: Vec<ModuleId> = (0..project.modules.len())
        .map(|m| ModuleId(m as u32))
        .filter(|&m| Some(m) != prelude)
        .collect();
    for &m in &others {
        r.module = m;
        r.bind_prefixes();
    }
    r.check_import_cycles();
    for &m in &others {
        r.module = m;
        r.declare_items();
    }
    for &m in &others {
        r.module = m;
        r.read_exports();
    }
    r.check_main();
    for m in 0..project.modules.len() {
        r.module = ModuleId(m as u32);
        r.resolve_items();
    }
    r.out
}

/// Whether a name stands in a type or in a value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ns {
    Type,
    Value,
}

struct Resolver<'a> {
    project: &'a Project,
    out: Resolution,
    module_ids: HashMap<Vec<String>, ModuleId>,
    /// The module being resolved.
    module: ModuleId,
    /// The local scopes, innermost last.
    scopes: Vec<Vec<(String, LocalId)>>,
    /// Whose code is being resolved, for its mentions.
    owner: Option<Owner>,
    /// Whether the header of the item being resolved lacks its parameters
    /// ([`Resolver::lacks_parameters`]), so an unbound type may be one.
    lacks_parameters: bool,
}

impl<'a> Resolver<'a> {
    fn error(&mut self, cat: &'static str, span: Span, message: impl Into<String>) {
        self.out
            .diagnostics
            .push(Diagnostic::error(cat, span, message));
    }

    fn items(&self) -> &'a [Item] {
        &self.project.modules[self.module.0 as usize].items
    }

    fn path_of(&self, m: ModuleId) -> &'a [String] {
        &self.project.modules[m.0 as usize].path
    }

    fn scope(&self) -> &ModuleScope {
        &self.out.modules[self.module.0 as usize]
    }

    fn scope_mut(&mut self) -> &mut ModuleScope {
        &mut self.out.modules[self.module.0 as usize]
    }

    // ---- modules (#mod, #module_visibility) ----

    fn bind_prefixes(&mut self) {
        let importer: Vec<String> = self.path_of(self.module).to_vec();
        let mut paths: HashSet<Vec<String>> = HashSet::new();
        for item in self.items() {
            let AstItem::Mod { prefix, path } = &item.kind else {
                continue;
            };
            let segs: Vec<String> = path.iter().map(|s| s.name.clone()).collect();
            let joined = segs.join("::");
            let path_span = path[0].span.to(path[path.len() - 1].span);
            let Some(&target) = self.module_ids.get(&segs) else {
                // Not loaded: project loading reported it.
                continue;
            };
            let key = match prefix {
                None => segs[segs.len() - 1].clone(),
                Some(written) => {
                    let w: Vec<String> = written.iter().map(|s| s.name.clone()).collect();
                    let key = w.join("::");
                    let span = written[0].span.to(written[written.len() - 1].span);
                    // #suffix_prefix
                    if !segs.ends_with(&w) {
                        self.error(
                            category::MODULE,
                            span,
                            format!("{key} is not a suffix of the path {joined}"),
                        );
                        continue;
                    }
                    key
                }
            };
            // #duplicate_imports
            if !paths.insert(segs.clone()) {
                self.error(
                    category::MODULE,
                    path_span,
                    format!("{joined} is already imported"),
                );
                continue;
            }
            if let Some(mut message) = self.taken_everywhere(&key) {
                // #prefix_name_clashes. The prefix is bound too, so its uses
                // have no report; of two with one name, the first is. The advice
                // is the shortest longer prefix that is free (#suffix_prefix).
                let longer = (0..segs.len() - 1).rev().map(|i| segs[i..].join("::"));
                let prefixes = &self.scope().prefixes;
                if let Some(free) = longer.into_iter().find(|p| !prefixes.contains_key(p)) {
                    message.push_str(&format!("; write (mod {free} = {joined})"));
                }
                self.error(category::NAME, path_span, message);
            } else if self.scope().prefixes.contains_key(&key) {
                self.error(
                    category::MODULE,
                    path_span,
                    format!("{key} is already bound, as a prefix"),
                );
                continue;
            }
            // #no_sibling_imports, #modules_in_directories
            let dir = &segs[..segs.len() - 1];
            if importer[..importer.len() - 1] == *dir {
                let last = &segs[segs.len() - 1];
                let message = if dir.is_empty() {
                    format!("{last} is a sibling at the root; only the entry module may sit there")
                } else {
                    format!("{last} is a sibling, in the same directory")
                };
                self.error(category::MODULE, path_span, message);
            }
            // #internal_modules, #nested_internal
            for (i, seg) in segs.iter().enumerate() {
                if seg == "internal" && !importer.starts_with(&segs[..i]) {
                    let owner = if i == 0 {
                        "the root".to_string()
                    } else {
                        format!("{}/", segs[..i].join("/"))
                    };
                    self.error(
                        category::MODULE,
                        path_span,
                        format!(
                            "{joined} is internal to {owner}; only modules under it may import it"
                        ),
                    );
                    break;
                }
            }
            self.scope_mut().prefixes.entry(key).or_insert(target);
            self.scope_mut().imports.push((target, path_span));
        }
    }

    /// `#import_cycles`: a walk from the entry module along mod forms.
    fn check_import_cycles(&mut self) {
        if self.project.modules.is_empty() {
            return;
        }
        let n = self.project.modules.len();
        // 0: not seen, 1: on the walk, 2: done
        let mut state = vec![0u8; n];
        let mut stack: Vec<(ModuleId, usize)> = vec![(ModuleId(0), 0)];
        state[0] = 1;
        while let Some(top) = stack.last_mut() {
            let (m, next) = *top;
            top.1 += 1;
            let imports = &self.out.modules[m.0 as usize].imports;
            if next >= imports.len() {
                state[m.0 as usize] = 2;
                stack.pop();
                continue;
            }
            let (target, span) = imports[next];
            match state[target.0 as usize] {
                0 => {
                    state[target.0 as usize] = 1;
                    stack.push((target, 0));
                }
                1 => {
                    let start = stack.iter().position(|&(s, _)| s == target).unwrap();
                    let mut names: Vec<String> = stack[start..]
                        .iter()
                        .map(|&(s, _)| self.path_of(s).join("::"))
                        .collect();
                    names.push(self.path_of(target).join("::"));
                    self.error(
                        category::MODULE,
                        span,
                        format!("cycle {}", names.join(" -> ")),
                    );
                }
                _ => {}
            }
        }
    }

    // ---- top-level names (#unique_top_level_names) ----

    /// Why no top-level name and no prefix of any module may be this, if none
    /// may: the prelude has it, whose names are in every module, or it is a
    /// built-in name (`#unique_top_level_names`, `#method_not_builtin_name`,
    /// `#reserved_names`).
    fn taken_everywhere(&self, name: &str) -> Option<String> {
        let in_prelude = (self.out.prelude != Some(self.module))
            .then(|| self.out.prelude_item(name))
            .flatten();
        if let Some(p) = in_prelude {
            return Some(match self.item(p).kind {
                ItemKind::Method { trait_item, .. } => format!(
                    "{name} is already bound, as {}'s method in the prelude",
                    self.item(trait_item).name
                ),
                _ => format!("{name} is already bound, in the prelude"),
            });
        }
        let b = builtins::lookup(name)?;
        Some(if b.kind() == BuiltinKind::SpecialForm {
            format!("{name} is a special form")
        } else {
            format!("{name} is a built-in name ({})", builtin_what(b))
        })
    }

    fn add_item(&mut self, index: usize, name: &Ident, kind: ItemKind) -> ItemId {
        let id = ItemId(self.out.items.len() as u32);
        self.out.items.push(ItemInfo {
            module: self.module,
            index,
            name: name.name.clone(),
            span: name.span,
            kind,
        });
        if self.project.modules[self.module.0 as usize]
            .hidden
            .contains(&index)
        {
            // an item a doc example's program adds, which no name reaches
            return id;
        }
        if let Some(message) = self.taken_everywhere(&name.name) {
            self.error(category::NAME, name.span, message);
        } else if let Some(&earlier) = self.scope().names.get(&name.name) {
            let message = match self.item(earlier).kind {
                ItemKind::Method { trait_item, .. } => format!(
                    "{} is already bound, as {}'s method",
                    name.name,
                    self.item(trait_item).name
                ),
                _ => format!("{} is already bound", name.name),
            };
            self.error(category::NAME, name.span, message);
        } else if self.scope().prefixes.contains_key(&name.name) {
            // #prefix_name_clashes
            self.error(
                category::NAME,
                name.span,
                format!("{} is already a prefix", name.name),
            );
        } else {
            self.scope_mut().names.insert(name.name.clone(), id);
        }
        id
    }

    fn item(&self, id: ItemId) -> &ItemInfo {
        &self.out.items[id.0 as usize]
    }

    fn declare_items(&mut self) {
        for (index, item) in self.items().iter().enumerate() {
            let id = match &item.kind {
                AstItem::Define { name, value, .. } => {
                    let is_fn = matches!(value.kind, ExprKind::Fn(_));
                    self.add_item(index, name, ItemKind::Define { is_fn })
                }
                AstItem::Struct { header, .. } => {
                    self.add_item(index, &header.name, ItemKind::Struct)
                }
                AstItem::Enum { header, .. } => self.add_item(index, &header.name, ItemKind::Enum),
                AstItem::Alias { header, .. } => {
                    self.add_item(index, &header.name, ItemKind::Alias)
                }
                AstItem::Trait {
                    header, entries, ..
                } => {
                    let t = self.add_item(index, &header.name, ItemKind::Trait);
                    for (entry, e) in entries.iter().enumerate() {
                        self.add_item(
                            index,
                            &e.name,
                            ItemKind::Method {
                                trait_item: t,
                                entry,
                            },
                        );
                    }
                    t
                }
                AstItem::Impl { .. } => {
                    let id = ItemId(self.out.items.len() as u32);
                    self.out.items.push(ItemInfo {
                        module: self.module,
                        index,
                        name: String::new(),
                        span: item.span,
                        kind: ItemKind::Impl,
                    });
                    id
                }
                AstItem::Mod { .. } | AstItem::Export(_) => continue,
                AstItem::Expr(e) => {
                    // The parser leaves this to the passes after it.
                    self.error(
                        category::SYNTAX,
                        e.span,
                        "an expression cannot stand at the top level of a module; use define",
                    );
                    continue;
                }
            };
            self.out.item_of.insert((self.module, index), id);
        }
    }

    /// `#export`
    fn read_exports(&mut self) {
        let mut seen: HashSet<String> = HashSet::new();
        for item in self.items() {
            let AstItem::Export(names) = &item.kind else {
                continue;
            };
            for name in names {
                // #export_once
                if !seen.insert(name.name.clone()) {
                    self.error(
                        category::NAME,
                        name.span,
                        format!("{} is already exported", name.name),
                    );
                    continue;
                }
                let Some(&id) = self.scope().names.get(&name.name) else {
                    // #exportable_names
                    self.error(
                        category::NAME,
                        name.span,
                        format!("{} is not defined in this module", name.name),
                    );
                    continue;
                };
                match self.item(id).kind {
                    ItemKind::Method { trait_item, .. } => {
                        // #export_includes_parts
                        let t = self.item(trait_item).name.clone();
                        self.error(
                            category::NAME,
                            name.span,
                            format!("{} is a method; export its trait, {t}", name.name),
                        );
                    }
                    ItemKind::Trait => {
                        let methods: Vec<ItemId> = (0..self.out.items.len())
                            .map(|i| ItemId(i as u32))
                            .filter(|&m| {
                                matches!(self.item(m).kind,
                                    ItemKind::Method { trait_item, .. } if trait_item == id)
                            })
                            .collect();
                        let exports = &mut self.scope_mut().exports;
                        exports.insert(id);
                        exports.extend(methods);
                    }
                    _ => {
                        self.scope_mut().exports.insert(id);
                    }
                }
            }
        }
    }

    /// `#main_type`, `#entry_module`
    fn check_main(&mut self) {
        // a doc example's program needs no main, and its documented module
        // may define one: an example: may define its own (#example_kinds)
        let example = self.project.example;
        for m in 0..self.project.modules.len() {
            let module = ModuleId(m as u32);
            let main = self.out.define(module, "main");
            if example == Some(m) {
                continue;
            }
            if m == 0 && main.is_none() && example.is_none() {
                let span = Span::new(self.project.modules[0].file, 0, 0);
                self.error(
                    category::NAME,
                    span,
                    "the entry module does not define main",
                );
            } else if m != 0
                && let Some(main) = main
            {
                let span = self.item(main).span;
                self.error(
                    category::NAME,
                    span,
                    "only the entry module may define main",
                );
            }
        }
    }

    // ---- local scopes ----

    fn push(&mut self) {
        self.scopes.push(Vec::new());
    }

    fn pop(&mut self) {
        self.scopes.pop();
    }

    /// Why no local and no type parameter may have this name, if none may: it
    /// is a trait's (`#trait_names`), or it is Lt or Le, which stand where a
    /// trait does (`#lt_le_built_in`).
    fn cannot_hide(&self, name: &str) -> Option<&'static str> {
        let top = self.scope().names.get(name).copied();
        if let Some(id) = top.or_else(|| self.out.prelude_item(name)) {
            let is_trait = self.item(id).kind == ItemKind::Trait;
            return is_trait.then_some("a trait, and a trait's name cannot be hidden");
        }
        let is_bound = builtins::lookup(name)?.kind() == BuiltinKind::Bound;
        is_bound.then_some("a built-in bound, and its name cannot be hidden")
    }

    /// Binds a local in the innermost scope. Checks `#reserved_names` and
    /// `#shadowing`, whose warning is a lint, left to the extension. A name
    /// with a report is bound too, so its uses have none.
    fn bind(&mut self, name: &Ident, kind: LocalKind) -> LocalId {
        if let Some(b) = builtins::lookup(&name.name)
            && b.kind() == BuiltinKind::SpecialForm
        {
            self.error(
                category::NAME,
                name.span,
                format!(
                    "{} is a special form, and no binding may take its name",
                    name.name
                ),
            );
        }
        if let Some(why) = self.cannot_hide(&name.name) {
            self.error(category::NAME, name.span, format!("{} is {why}", name.name));
        }
        let id = LocalId(self.out.locals.len() as u32);
        self.out.locals.push(LocalInfo {
            name: name.name.clone(),
            span: name.span,
            kind,
        });
        self.out.binders.insert(name.span, id);
        if self.scopes.is_empty() {
            self.push();
        }
        self.scopes
            .last_mut()
            .unwrap()
            .push((name.name.clone(), id));
        id
    }

    fn bind_binder(&mut self, binder: &Binder, kind: LocalKind) {
        if let Binder::Name(id) = binder {
            self.bind(id, kind);
        }
    }

    fn lookup_local(&self, name: &str, ns: Ns) -> Option<LocalId> {
        for scope in self.scopes.iter().rev() {
            for (n, id) in scope.iter().rev() {
                if n == name
                    && self.out.locals[id.0 as usize].kind.is_type_level() == (ns == Ns::Type)
                {
                    return Some(*id);
                }
            }
        }
        None
    }

    // ---- names ----

    /// What a name with no prefix is bound to.
    fn in_scope(&self, name: &str, ns: Ns) -> Option<Res> {
        if let Some(local) = self.lookup_local(name, ns) {
            Some(Res::Local(local))
        } else if let Some(&id) = self.scope().names.get(name) {
            Some(Res::Item(id))
        } else if let Some(id) = self.out.prelude_item(name) {
            // #prelude_module: in scope unqualified everywhere
            Some(Res::Item(id))
        } else {
            builtins::lookup(name).map(Res::Builtin)
        }
    }

    /// Whether an item's header, or that of the trait whose method it is, lacks
    /// its parameters: `[Name]`, or `Name` for a trait. The parser reports
    /// that, and a use of the item would only repeat it.
    fn lacks_parameters(&self, id: ItemId) -> bool {
        let item = match self.item(id) {
            &ItemInfo {
                kind: ItemKind::Method { trait_item, .. },
                ..
            } => self.item(trait_item),
            item => item,
        };
        let module = &self.project.modules[item.module.0 as usize];
        match &module.items[item.index].kind {
            AstItem::Struct { header, .. }
            | AstItem::Enum { header, .. }
            | AstItem::Alias { header, .. } => header.bracketed && header.params.is_empty(),
            // #trait_header
            AstItem::Trait { header, .. } => header.params.is_empty(),
            _ => false,
        }
    }

    /// Resolves a name and records it, or reports that it is not bound. A name
    /// that a pattern reads goes through [`Resolver::pattern_name`].
    fn resolve_name(&mut self, name: &Name, ns: Ns) -> Option<NameRes> {
        let NamePart::Ident(first) = &name.parts[0] else {
            return None;
        };
        let res = if name.prefix.is_empty() {
            if let Some(res) = self.in_scope(&first.name, ns) {
                res
            } else {
                let message = if self.scope().prefixes.contains_key(&first.name) {
                    // #prefix_not_value
                    format!(
                        "{} is a prefix, not a value; write {}::name",
                        first.name, first.name
                    )
                } else {
                    format!("{} is not bound", first.name)
                };
                self.error(category::NAME, first.span, message);
                return None;
            }
        } else {
            let key = name
                .prefix
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join("::");
            let prefix_span = name.prefix[0]
                .span
                .to(name.prefix[name.prefix.len() - 1].span);
            // #prelude_module: std::prelude::name, with no mod form
            let bound = self.scope().prefixes.get(&key).copied();
            let prelude = (key == syntax::prelude::PATH.join("::"))
                .then_some(self.out.prelude)
                .flatten();
            let Some(m) = bound.or(prelude) else {
                self.error(
                    category::NAME,
                    prefix_span,
                    format!("{key} is not a prefix; no mod form binds it"),
                );
                return None;
            };
            let Some(&id) = self.out.modules[m.0 as usize].names.get(&first.name) else {
                self.error(
                    category::NAME,
                    first.span,
                    format!("{} has no {}", self.path_of(m).join("::"), first.name),
                );
                return None;
            };
            // #private_by_default
            if !self.out.modules[m.0 as usize].exports.contains(&id) {
                self.error(
                    category::NAME,
                    first.span,
                    format!("{} is not exported", first.name),
                );
            }
            Res::Item(id)
        };
        if let Res::Item(id) = res
            && self.lacks_parameters(id)
        {
            // unresolved, so no later pass reports it
            return None;
        }
        // A variant (#enum_construction, #option_result_variants).
        let mut nr = NameRes { res, parts: 1 };
        if let Some(NamePart::Ident(second)) = name.parts.get(1) {
            match res {
                Res::Item(id) if self.item(id).kind == ItemKind::Enum => {
                    let item = self.item(id);
                    let module = &self.project.modules[item.module.0 as usize];
                    let AstItem::Enum { variants, .. } = &module.items[item.index].kind else {
                        unreachable!()
                    };
                    // a field every variant has may be a shared field
                    // (#shared_fields); whether its types agree is the type
                    // pass's check
                    let in_every = |name: &str| {
                        variants.iter().all(|v| {
                            v.fields.as_ref().is_some_and(|f| {
                                f.params
                                    .iter()
                                    .any(|p| matches!(&p.name, Binder::Name(n) if n.name == name))
                            })
                        })
                    };
                    match variants.iter().position(|v| v.name.name == second.name) {
                        Some(i) => {
                            nr = NameRes {
                                res: Res::Variant(id, i),
                                parts: 2,
                            }
                        }
                        None if in_every(&second.name) => {}
                        None => {
                            let e = item.name.clone();
                            self.error(
                                category::NAME,
                                second.span,
                                format!("{e} has no variant {}", second.name),
                            );
                            // unresolved, so no later pass reports it again
                            return None;
                        }
                    }
                }
                Res::Builtin(b) => {
                    if let BuiltinKind::Enum(variants) = b.kind() {
                        match variants.iter().position(|v| *v == second.name) {
                            Some(i) => {
                                nr = NameRes {
                                    res: Res::BuiltinVariant(b, i),
                                    parts: 2,
                                }
                            }
                            None => {
                                self.error(
                                    category::NAME,
                                    second.span,
                                    format!("{} has no variant {}", b.name(), second.name),
                                );
                                return None;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.out.names.insert(name.span, nr);
        if ns == Ns::Value {
            self.mention(nr.res);
        }
        Some(nr)
    }

    /// Records a value mention for the dependency pass.
    fn mention(&mut self, res: Res) {
        let id = match res {
            Res::Item(id) | Res::Variant(id, _) => id,
            _ => return,
        };
        if matches!(
            self.item(id).kind,
            ItemKind::Define { .. } | ItemKind::Struct | ItemKind::Enum
        ) && let Some(owner) = self.owner
        {
            self.out.mentions.entry(owner).or_default().push(id);
        }
    }

    // ---- items ----

    fn resolve_items(&mut self) {
        for (index, item) in self.items().iter().enumerate() {
            let Some(&id) = self.out.item_of.get(&(self.module, index)) else {
                continue;
            };
            self.scopes.clear();
            self.owner = Some(Owner::Item(id));
            self.lacks_parameters = self.lacks_parameters(id);
            match &item.kind {
                AstItem::Define { ty, value, .. } => {
                    if let Some(ty) = ty {
                        self.ty(ty);
                    }
                    self.expr(value);
                }
                AstItem::Struct { header, fields } => {
                    self.push();
                    self.header(header);
                    if let Some(fields) = fields {
                        self.bar_list(fields);
                    }
                }
                AstItem::Enum { header, variants } => {
                    self.push();
                    self.header(header);
                    for v in variants {
                        if let Some(fields) = &v.fields {
                            self.push();
                            self.bar_list(fields);
                            self.pop();
                        }
                    }
                }
                AstItem::Alias { header, ty } => {
                    self.push();
                    self.header(header);
                    self.ty(ty);
                }
                AstItem::Trait {
                    header,
                    given,
                    supertraits,
                    entries,
                } => {
                    self.push();
                    self.header(header);
                    for g in given {
                        // #given_list: each names a parameter of the header.
                        if !self.lacks_parameters && self.lookup_local(&g.name, Ns::Type).is_none()
                        {
                            self.error(
                                category::NAME,
                                g.span,
                                format!("{} is not a parameter of {}", g.name, header.name.name),
                            );
                        }
                    }
                    for b in supertraits {
                        self.bound(b);
                    }
                    for (entry, e) in entries.iter().enumerate() {
                        let method = ItemId(id.0 + 1 + entry as u32);
                        self.owner = Some(Owner::TraitBody(method));
                        match &e.kind {
                            TraitEntryKind::Required(t) => self.ty(t),
                            TraitEntryKind::Auto(v) => self.expr(v),
                        }
                    }
                }
                AstItem::Impl {
                    forall,
                    header,
                    entries,
                } => {
                    self.push();
                    if let Some(f) = forall {
                        self.forall(f);
                    }
                    let trait_res = self.bound(header);
                    for (entry, e) in entries.iter().enumerate() {
                        self.impl_entry(id, entry, e, trait_res);
                    }
                }
                AstItem::Mod { .. } | AstItem::Export(_) | AstItem::Expr(_) => {}
            }
        }
        self.scopes.clear();
        self.owner = None;
    }

    fn impl_entry(
        &mut self,
        impl_id: ItemId,
        entry: usize,
        e: &ImplEntry,
        trait_res: Option<NameRes>,
    ) {
        // #impl_entries: the name is bare, and names a method of the
        // header's trait.
        if let Some(NameRes {
            res: Res::Item(t), ..
        }) = trait_res
            && self.item(t).kind == ItemKind::Trait
        {
            let module = self.item(t).module;
            let method = self.out.modules[module.0 as usize]
                .names
                .get(&e.name.name)
                .copied()
                .filter(|&m| {
                    matches!(self.item(m).kind,
                            ItemKind::Method { trait_item, .. } if trait_item == t)
                });
            match method {
                Some(m) => {
                    self.out.impl_methods.insert((impl_id, entry), m);
                }
                None => {
                    let tname = self.item(t).name.clone();
                    self.error(
                        category::NAME,
                        e.name.span,
                        format!("{} is not a method of {tname}", e.name.name),
                    );
                }
            }
        }
        self.owner = Some(Owner::ImplEntry(impl_id, entry));
        if let ExprKind::Intrinsic = e.value.kind {
            // #intrinsic
            if self.out.prelude != Some(self.module) {
                self.error(
                    category::IMPL,
                    e.value.span,
                    "intrinsic is only allowed in the prelude",
                );
            }
            return;
        }
        self.expr(&e.value);
    }

    /// Binds a type header's parameters (`#generic_types`).
    fn header(&mut self, header: &TypeHeader) {
        for p in &header.params {
            self.type_param(p);
        }
    }

    fn type_param(&mut self, p: &TypeParam) {
        match p {
            TypeParam::Type(name) => {
                self.bind(name, LocalKind::TypeParam);
            }
            TypeParam::Value { name, kind, .. } => {
                self.ty(kind);
                self.bind(name, LocalKind::ValueParam);
            }
        }
    }

    /// `#forall_list`, `#forall_bounds`: the parameters, then the bounds,
    /// which may name any of them.
    fn forall(&mut self, f: &Forall) {
        for p in &f.params {
            self.type_param(p);
        }
        for b in &f.bounds {
            self.bound(b);
        }
    }

    /// A bound, a supertrait or an impl's header. A parameter with a trait's
    /// name has its report where it is declared ([`Resolver::bind`]), and the
    /// name still means the trait here, so the locals are set aside.
    fn bound(&mut self, b: &Bound) -> Option<NameRes> {
        let is_kept = matches!(&b.trait_name.parts[..], [NamePart::Ident(name)]
            if self.cannot_hide(&name.name).is_some());
        let locals = is_kept.then(|| std::mem::take(&mut self.scopes));
        let res = self.resolve_name(&b.trait_name, Ns::Type);
        if let Some(locals) = locals {
            self.scopes = locals;
        }
        for a in &b.args {
            self.ty(a);
        }
        res
    }

    /// A signature or field list: each parameter's type and default, then
    /// the parameter, so a default sees only the parameters before it
    /// (`#defaults_see_earlier_parameters`).
    fn bar_list(&mut self, list: &BarList) {
        for p in &list.params {
            self.ty(&p.ty);
            if let Some(d) = &p.default {
                self.expr(d);
            }
            self.bind_binder(&p.name, LocalKind::Param);
        }
        if let Some(out) = &list.output {
            self.ty(out);
        }
    }

    // ---- types ----

    fn ty(&mut self, t: &Type) {
        match &t.kind {
            TypeKind::Name(n) => {
                let may_be_a_parameter = self.lacks_parameters
                    && n.prefix.is_empty()
                    && matches!(&n.parts[..], [NamePart::Ident(name)]
                        if self.in_scope(&name.name, Ns::Type).is_none());
                if !may_be_a_parameter {
                    self.resolve_name(n, Ns::Type);
                }
            }
            TypeKind::App { head, args } => {
                self.resolve_name(head, Ns::Type);
                for a in args {
                    self.ty(a);
                }
            }
            TypeKind::Fn {
                forall,
                params,
                output,
            } => {
                self.push();
                if let Some(f) = forall {
                    self.forall(f);
                }
                for p in params {
                    self.ty(&p.ty);
                }
                self.ty(output);
                self.pop();
            }
            TypeKind::Literal(_) => {}
            // The operator is a built-in one (#value_operators).
            TypeKind::Op { operands, .. } => {
                for o in operands {
                    self.ty(o);
                }
            }
        }
    }

    // ---- expressions ----

    /// Resolves an expression. A let outside a do binds a name nothing can
    /// read (`#let_scope`), so it gets a scope of its own; a do binds its
    /// lets for its later items.
    fn expr(&mut self, e: &Expr) {
        if let ExprKind::Let { .. } = e.kind {
            self.push();
            self.expr_inner(e);
            self.pop();
        } else {
            self.expr_inner(e);
        }
    }

    fn expr_inner(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Literal(_) | ExprKind::Fancy(_) | ExprKind::Error | ExprKind::Intrinsic => {}
            ExprKind::Name { name, type_args } => {
                self.resolve_name(name, Ns::Value);
                for t in type_args {
                    self.ty(t);
                }
            }
            ExprKind::Call { callee: f, args } => {
                self.expr(f);
                if self.is_panic(f) {
                    self.panic_args(args);
                } else {
                    self.args(args);
                }
            }
            ExprKind::Do(items) => {
                self.push();
                for item in items {
                    self.expr_inner_in_do(item);
                }
                self.pop();
            }
            ExprKind::Fn(f) => {
                self.push();
                if let Some(name) = &f.name {
                    self.bind(name, LocalKind::FnName);
                }
                if let Some(forall) = &f.forall {
                    self.forall(forall);
                }
                self.bar_list(&f.sig);
                self.expr(&f.body);
                self.pop();
            }
            ExprKind::If { cond, then, els } => {
                self.expr(cond);
                self.expr(then);
                self.expr(els);
            }
            ExprKind::When { cond, body } | ExprKind::Unless { cond, body } => {
                self.expr(cond);
                self.expr(body);
            }
            ExprKind::Match { subject, arms } => {
                self.expr(subject);
                for arm in arms {
                    self.push();
                    let mut bound = HashMap::new();
                    self.pattern(&arm.pattern, &mut bound);
                    if let Some(g) = &arm.guard {
                        self.expr(g);
                    }
                    if let ArmBody::Value(v) = &arm.body {
                        self.expr(v);
                    }
                    self.pop();
                }
            }
            ExprKind::Loop { sig, body } => {
                self.push();
                self.bar_list(sig);
                self.expr(body);
                self.pop();
            }
            // A recur's names name the loop's parameters (#recur_names).
            ExprKind::Recur(args) => self.args(args),
            ExprKind::For {
                params,
                cond,
                step,
                body,
                ..
            } => {
                self.push();
                self.bar_list(params);
                self.expr(cond);
                self.args(step);
                self.expr(body);
                self.pop();
            }
            ExprKind::Let { binder, ty, value } => {
                if let Some(ty) = ty {
                    self.ty(ty);
                }
                self.expr(value);
                self.bind_binder(binder, LocalKind::Let);
            }
        }
    }

    fn expr_inner_in_do(&mut self, e: &Expr) {
        if let ExprKind::Let { .. } = e.kind {
            self.expr_inner(e);
        } else {
            self.expr(e);
        }
    }

    /// Whether a callee is the special form panic.
    fn is_panic(&self, callee: &Expr) -> bool {
        let ExprKind::Name { name, .. } = &callee.kind else {
            return false;
        };
        matches!(
            self.out.name(name),
            Some(NameRes { res: Res::Builtin(b), .. }) if b.name() == "panic"
        )
    }

    /// The arguments of a call to panic. `kind = name` names a panic kind,
    /// not a value, so it is not resolved, and only the prelude may write it
    /// (`#panic_kind`).
    fn panic_args(&mut self, args: &[Arg]) {
        for a in args {
            if let Arg::Named(id, _) = a
                && id.name == "kind"
            {
                if self.out.prelude != Some(self.module) {
                    self.error(
                        category::NAME,
                        id.span,
                        "panic's kind is only allowed in the prelude",
                    );
                }
                continue;
            }
            self.args(std::slice::from_ref(a));
        }
    }

    fn args(&mut self, args: &[Arg]) {
        for a in args {
            match a {
                Arg::Positional(e) | Arg::Named(_, e) => self.expr(e),
                Arg::Copy(name, _) => {
                    self.resolve_name(name, Ns::Value);
                }
            }
        }
    }

    // ---- patterns (#patterns) ----

    /// Resolves a pattern, binding its names in the current scope, which is
    /// its arm's and holds nothing else. `bound` holds the names this pattern
    /// binds, for `#unique_pattern_names`.
    fn pattern(&mut self, p: &Pattern, bound: &mut HashMap<String, Span>) {
        match &p.kind {
            PatternKind::Wildcard | PatternKind::Literal(_) => {}
            PatternKind::Name(name) => {
                if let Some(id) = name.as_ident() {
                    // #identifier_binds, #unpinned_name: a top-level or
                    // built-in name compares; anything else binds.
                    let top = self
                        .scope()
                        .names
                        .get(&id.name)
                        .copied()
                        .or_else(|| self.out.prelude_item(&id.name));
                    if let Some(item) = top {
                        // else it is left unresolved, as in resolve_name
                        if !self.lacks_parameters(item) {
                            let nr = NameRes {
                                res: Res::Item(item),
                                parts: 1,
                            };
                            self.out.names.insert(name.span, nr);
                            self.mention(nr.res);
                        }
                    } else if let Some(b) =
                        builtins::lookup(&id.name).filter(|b| b.kind() != BuiltinKind::SpecialForm)
                    {
                        self.out.names.insert(
                            name.span,
                            NameRes {
                                res: Res::Builtin(b),
                                parts: 1,
                            },
                        );
                    } else {
                        self.pattern_bind(id, bound);
                    }
                } else {
                    self.pattern_name(name);
                }
            }
            PatternKind::Pin(name) => {
                // #pin_needs_binding
                self.pattern_name(name);
            }
            PatternKind::Ctor { name, args } => {
                self.pattern_name(name);
                for a in args {
                    match a {
                        PatArg::Positional(p) | PatArg::Field(_, p) => self.pattern(p, bound),
                        PatArg::Rest(_) => {}
                    }
                }
            }
            PatternKind::List(items) | PatternKind::Array(items) => {
                for item in items {
                    if let ListItem::Pattern(p) = item {
                        self.pattern(p, bound);
                    }
                }
            }
            PatternKind::Box(inner) => self.pattern(inner, bound),
            PatternKind::At { name, pattern } => {
                // #whole_value_binding: the name before @ always binds.
                self.pattern_bind(name, bound);
                self.pattern(pattern, bound);
            }
        }
    }

    /// Resolves a name that a pattern reads. What the pattern binds is
    /// visible only in the arm's guard and value (`#arm_bindings`), so the
    /// arm's scope is set aside.
    fn pattern_name(&mut self, name: &Name) {
        let arm = self.scopes.pop();
        self.resolve_name(name, Ns::Value);
        self.scopes.extend(arm);
    }

    fn pattern_bind(&mut self, id: &Ident, bound: &mut HashMap<String, Span>) {
        if bound.insert(id.name.clone(), id.span).is_some() {
            self.error(
                category::NAME,
                id.span,
                format!("{} is bound twice in one pattern", id.name),
            );
        }
        self.bind(id, LocalKind::Pattern);
    }
}

/// How an error names what a built-in is.
fn builtin_what(b: BuiltinId) -> &'static str {
    match b.kind() {
        BuiltinKind::Type | BuiltinKind::Enum(_) | BuiltinKind::Struct(_) => "a built-in type",
        BuiltinKind::Function | BuiltinKind::Variadic => "a built-in function",
        BuiltinKind::SpecialForm => "a special form",
        BuiltinKind::Bound => "a built-in bound",
        BuiltinKind::Intrinsic => "an intrinsic operation",
    }
}
