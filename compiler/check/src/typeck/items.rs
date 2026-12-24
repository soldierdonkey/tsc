//! The signatures of top-level items: structs and enums (`#struct`,
//! `#enum`, `#generic_types`), aliases (`#type_aliases`), traits
//! (`#trait_declarations`) and impls (`#impls`), and the bodies that hang
//! off them: field defaults, auto-implemented methods and impl entries.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use syntax::Span;
use syntax::ast::{self, Binder, ExprKind as AstExpr, ItemKind as AstItem};
use syntax::diag::category;

use super::expr::join_path;
use super::lookup::{self, Proof};
use super::{A_BOUND, Checker, LocalTy, Values, Written, fn_segments, name_text};
use crate::builtins::BuiltinKind;
use crate::ir;
use crate::resolve::{ItemId, ItemKind, LocalId, ModuleId, Res};
use crate::ty::{self, Adt, FnTy, GArg, Goal, Kind, ParamId, TraitRef, Ty, ValError};

/// A struct or an enum: a struct has one variant, named as the struct.
#[derive(Clone, Debug)]
pub struct AdtInfo {
    pub adt: Adt,
    pub name: String,
    /// Its name as canonical text writes it: the full path of its module,
    /// then its name, as in `geometry::shapes::Circle`, and a built-in's
    /// name alone (`#full_paths`).
    pub path: String,
    /// The module that declares it; None for a built-in.
    pub module: Option<ModuleId>,
    pub params: Vec<ParamId>,
    pub is_enum: bool,
    pub variants: Vec<VariantInfo>,
}

#[derive(Clone, Debug)]
pub struct VariantInfo {
    pub name: String,
    pub fields: Vec<FieldInfo>,
}

#[derive(Clone, Debug)]
pub struct FieldInfo {
    pub name: String,
    pub ty: Ty,
    /// Before `@`: may be bound by position (`#name_only_fields`).
    pub positional: bool,
    /// The local its default sees it as (`#defaults_see_earlier_parameters`).
    pub local: Option<LocalId>,
    pub has_default: bool,
    /// Its default, checked once, as a fn that takes the fields before it. A
    /// constructor call that leaves the field out runs it
    /// (`#default_evaluation`).
    pub default: Option<ir::Expr>,
}

impl AdtInfo {
    /// The shared fields of an enum (`#shared_fields`): a name every
    /// variant has, with one type, and its index in each. The variants may
    /// name the type parameters inside the type otherwise; the names are the
    /// first variant's (`#text_describes_value`).
    pub fn shared_field(
        &self,
        name: &str,
        traits: &dyn ty::Supertraits,
    ) -> Option<(Ty, Vec<usize>)> {
        let mut ty: Option<Ty> = None;
        let mut idx = Vec::new();
        for v in &self.variants {
            let i = v.fields.iter().position(|f| f.name == name)?;
            let t = &v.fields[i].ty;
            match &ty {
                Some(first) if !ty::same(first, t, traits) => return None,
                Some(_) => {}
                None => ty = Some(t.clone()),
            }
            idx.push(i);
        }
        ty.map(|t| (t, idx))
    }
}

#[derive(Clone, Debug)]
pub(super) struct AliasInfo {
    pub(super) params: Vec<ParamId>,
    pub(super) expansion: Ty,
    /// Each expression that the expansion writes, also those that
    /// flattening takes away: [Up (- A 1) 1] may be [Array u8 A], but A is not 0
    /// (`#alias_value_flattening`). An alias used inside adds its own.
    pub(super) values: Vec<Written>,
}

#[derive(Clone, Debug)]
pub struct TraitInfo {
    pub item: ItemId,
    /// Its name as canonical text writes it in a bound
    /// (`#generic_fn_text`): with its module's full path (`#full_paths`), or
    /// bare for a trait of the prelude.
    pub path: String,
    pub params: Vec<ParamId>,
    /// How many of its parameters are inputs; they come first
    /// (`#trait_inputs`, `#given_list`). 0 if its given leaves them unknown.
    pub inputs: usize,
    pub supertraits: Vec<Goal>,
    pub methods: Vec<MethodInfo>,
}

impl TraitInfo {
    /// Whether its given is wrong in a way that leaves unknown which parameters
    /// are inputs. A name that it only has twice does not.
    pub fn inputs_unknown(&self) -> bool {
        self.inputs == 0 && !self.params.is_empty()
    }
}

/// While the supertraits are read for the first time, no trait has any yet
/// ([`Checker::trait_heads`]). What is read then is read again, once they all
/// have those that the first time found.
impl ty::Supertraits for HashMap<ItemId, TraitInfo> {
    fn direct(&self, t: ItemId) -> Option<(&[ParamId], &[Goal])> {
        let info = self.get(&t)?;
        Some((&info.params, &info.supertraits))
    }
}

#[derive(Clone, Debug)]
pub struct MethodInfo {
    pub item: ItemId,
    pub name: String,
    /// Its type as a generic function: the trait's parameters, then its
    /// own, bounded by the trait (`#method_is_generic`, `#method_forall`).
    pub ty: FnTy,
    /// An auto-implemented method (`#auto_implemented_methods`).
    pub auto: bool,
}

#[derive(Clone, Debug)]
pub struct ImplInfo {
    pub item: ItemId,
    pub forall: Vec<ParamId>,
    pub bounds: Vec<Goal>,
    /// The header: the trait and its types (`#impl_header`).
    pub header: Goal,
    /// For each of the trait's methods, by index, the entry that gives it.
    pub entries: HashMap<usize, usize>,
    /// Whether what it proves is not known, because of a report: its header is
    /// wrong or an input of it has an error, or an input or one of its bounds
    /// holds an expression (`#where_expressions_appear`), or an Lt or Le that
    /// its trait implies fails ([`Checker::check_supertraits`]). If its trait
    /// is not known, that is [`TraitRef::Error`].
    pub refused: bool,
}

impl<'a> Checker<'a> {
    // ---- the built-in enums and struct (#option_and_result, #pair,
    // #parse_error) ----

    pub(super) fn builtin_adts(&mut self) {
        let field = |name: &str, ty: Ty, positional: bool| FieldInfo {
            name: name.into(),
            ty,
            positional,
            local: None,
            has_default: false,
            default: None,
        };
        let t = self.params.add("T", Kind::Type);
        self.adts.insert(
            Adt::Option,
            AdtInfo {
                adt: Adt::Option,
                name: "Option".into(),
                path: "Option".into(),
                module: None,
                params: vec![t],
                is_enum: true,
                variants: vec![
                    VariantInfo {
                        name: "Some".into(),
                        fields: vec![field("value", Ty::Param(t), true)],
                    },
                    VariantInfo {
                        name: "None".into(),
                        fields: vec![],
                    },
                ],
            },
        );
        let t = self.params.add("T", Kind::Type);
        let e = self.params.add("E", Kind::Type);
        self.adts.insert(
            Adt::Result,
            AdtInfo {
                adt: Adt::Result,
                name: "Result".into(),
                path: "Result".into(),
                module: None,
                params: vec![t, e],
                is_enum: true,
                variants: vec![
                    VariantInfo {
                        name: "Ok".into(),
                        fields: vec![field("value", Ty::Param(t), false)],
                    },
                    VariantInfo {
                        name: "Error".into(),
                        fields: vec![field("error", Ty::Param(e), false)],
                    },
                ],
            },
        );
        let a = self.params.add("A", Kind::Type);
        let b = self.params.add("B", Kind::Type);
        self.adts.insert(
            Adt::Pair,
            AdtInfo {
                adt: Adt::Pair,
                name: "Pair".into(),
                path: "Pair".into(),
                module: None,
                params: vec![a, b],
                is_enum: false,
                variants: vec![VariantInfo {
                    name: "Pair".into(),
                    fields: vec![
                        field("first", Ty::Param(a), true),
                        field("second", Ty::Param(b), true),
                    ],
                }],
            },
        );
        self.adts.insert(
            Adt::ParseError,
            AdtInfo {
                adt: Adt::ParseError,
                name: "ParseError".into(),
                path: "ParseError".into(),
                module: None,
                params: vec![],
                is_enum: true,
                variants: vec![
                    VariantInfo {
                        name: "Empty".into(),
                        fields: vec![],
                    },
                    VariantInfo {
                        name: "Invalid".into(),
                        fields: vec![field("at", Ty::Num(syntax::token::NumType::Usize), false)],
                    },
                    VariantInfo {
                        name: "OutOfRange".into(),
                        fields: vec![],
                    },
                ],
            },
        );
    }

    // ---- structs and enums ----

    /// The parameters of a struct's, enum's, alias's or trait's header,
    /// declared once.
    pub(super) fn adt_params(&mut self, id: ItemId) -> Vec<ParamId> {
        if let Some(ps) = self.adt_params.get(&id) {
            return ps.clone();
        }
        let header = match &self.item_ast(id).kind {
            AstItem::Struct { header, .. }
            | AstItem::Enum { header, .. }
            | AstItem::Alias { header, .. }
            | AstItem::Trait { header, .. } => header,
            _ => unreachable!("only a type or trait has a header"),
        };
        let module = self.res.item(id).module;
        let ps = self.in_fresh_ctx(module, |c| {
            header
                .params
                .iter()
                .map(|p| c.declare_param(p))
                .collect::<Vec<_>>()
        });
        self.adt_params.insert(id, ps.clone());
        ps
    }

    /// A struct's or enum's fields (`#struct_fields`, `#variant_fields`).
    pub(super) fn adt_info(&mut self, id: ItemId) -> &AdtInfo {
        if !self.adts.contains_key(&Adt::Item(id)) {
            let params = self.adt_params(id);
            let module = self.res.item(id).module;
            let name = self.res.item(id).name.clone();
            let mut path = self.module_path(module);
            path.push(name.clone());
            let path = path.join("::");
            let item = self.item_ast(id);
            let info = self.in_fresh_ctx(module, |c| {
                for p in &params {
                    let n = c.params.name(*p).to_string();
                    c.cx.param_names.push(n);
                }
                c.cx.header = params.clone();
                match &item.kind {
                    AstItem::Struct { fields, header } => {
                        let fields = match fields {
                            Some(f) => c.fields(f),
                            None => {
                                // #open_empty_struct
                                c.error(
                                    category::TYPE,
                                    header.span,
                                    "a struct with no fields is not allowed yet",
                                );
                                Vec::new()
                            }
                        };
                        AdtInfo {
                            adt: Adt::Item(id),
                            name: name.clone(),
                            path,
                            module: Some(module),
                            params: params.clone(),
                            is_enum: false,
                            variants: vec![VariantInfo { name, fields }],
                        }
                    }
                    AstItem::Enum { variants, .. } => AdtInfo {
                        adt: Adt::Item(id),
                        name,
                        path,
                        module: Some(module),
                        params: params.clone(),
                        is_enum: true,
                        variants: variants
                            .iter()
                            .map(|v| VariantInfo {
                                name: v.name.name.clone(),
                                fields: v.fields.as_ref().map(|f| c.fields(f)).unwrap_or_default(),
                            })
                            .collect(),
                    },
                    _ => unreachable!(),
                }
            });
            self.adts.insert(Adt::Item(id), info);
        }
        &self.adts[&Adt::Item(id)]
    }

    fn fields(&mut self, list: &ast::BarList) -> Vec<FieldInfo> {
        let sig = self.sig_params(list, false);
        list.params
            .iter()
            .zip(sig)
            .map(|(p, s)| {
                let local = match &p.name {
                    Binder::Name(id) => self.res.binders.get(&id.span).copied(),
                    Binder::Wildcard(span) => {
                        // #struct_fields: every field is named
                        self.error(category::TYPE, *span, "every field needs a name");
                        None
                    }
                };
                FieldInfo {
                    name: s.name.unwrap_or_default(),
                    ty: s.ty,
                    positional: s.positional,
                    local,
                    has_default: s.has_default,
                    default: None,
                }
            })
            .collect()
    }

    /// Checks the defaults of a struct's or variant's fields, each against
    /// its field's type, seeing the fields before it.
    pub(super) fn check_field_defaults(&mut self, id: ItemId) {
        self.adt_info(id);
        let module = self.res.item(id).module;
        let item = self.item_ast(id);
        let lists: Vec<(Option<String>, &'a ast::BarList)> = match &item.kind {
            AstItem::Struct {
                fields: Some(f), ..
            } => vec![(None, f)],
            AstItem::Enum { variants, .. } => variants
                .iter()
                .filter_map(|v| v.fields.as_ref().map(|f| (Some(v.name.name.clone()), f)))
                .collect(),
            _ => vec![],
        };
        let name = self.res.item(id).name.clone();
        let params = self.adt_params(id);
        for (vi, (variant, list)) in lists.into_iter().enumerate() {
            let vindex = match &variant {
                None => 0,
                Some(v) => self.adts[&Adt::Item(id)]
                    .variants
                    .iter()
                    .position(|x| &x.name == v)
                    .unwrap_or(vi),
            };
            let infos = self.adts[&Adt::Item(id)].variants[vindex].fields.clone();
            let mut defaults = Vec::new();
            self.in_fresh_ctx(module, |c| {
                for p in &params {
                    let n = c.params.name(*p).to_string();
                    c.cx.param_names.push(n);
                }
                c.cx.header = params.clone();
                // #function_text_form: the type's own parameters, as one group
                if !params.is_empty() {
                    let own = ty::param_args(&params);
                    c.cx.generics.push(own);
                }
                c.cx.path.push(name.clone());
                if let Some(v) = &variant {
                    c.cx.path.push(v.clone());
                }
                for (i, (p, f)) in list.params.iter().zip(&infos).enumerate() {
                    if let Some(d) = &p.default {
                        // #default_fn_path
                        c.cx.path.push(format!("{}::=", f.name));
                        c.cx.segments.push(fn_segments(std::slice::from_ref(d)));
                        let ir = c.expr(d, Some(&f.ty));
                        c.cx.segments.pop();
                        let path = join_path(&c.cx.path);
                        c.cx.path.pop();
                        c.coerce(&ir, &f.ty, &format!("the default of {}", f.name));
                        let def = ir::FnDef {
                            path,
                            self_local: None,
                            // #defaults_see_earlier_parameters
                            params: infos[..i]
                                .iter()
                                .map(|before| ir::Param {
                                    local: before.local,
                                    name: Some(before.name.clone()),
                                    ty: before.ty.clone(),
                                    default: None,
                                })
                                .collect(),
                            output: f.ty.clone(),
                            body: ir,
                            captures: Vec::new(),
                            forall: params.clone(),
                            type_args: Vec::new(),
                            recur: c.new_recur(),
                            span: d.span,
                        };
                        defaults.push(Some(ir::Expr {
                            ty: def.ty(),
                            kind: ir::ExprKind::Closure(Rc::new(def)),
                            span: d.span,
                        }));
                    } else {
                        defaults.push(None);
                    }
                    if let Some(l) = f.local {
                        c.locals.insert(
                            l,
                            LocalTy {
                                ty: f.ty.clone(),
                                names: None,
                                generic: false,
                                uncalled: None,
                            },
                        );
                    }
                }
            });
            let info = self.adts.get_mut(&Adt::Item(id)).unwrap();
            for (f, d) in info.variants[vindex].fields.iter_mut().zip(defaults) {
                f.default = d;
            }
        }
    }

    // ---- aliases (#type_aliases) ----

    /// An alias, read once, or None after an error.
    pub(super) fn alias(&mut self, id: ItemId) -> Option<AliasInfo> {
        if let Some(a) = self.aliases.get(&id) {
            return a.clone();
        }
        if let Some(start) = self.alias_stack.iter().position(|&a| a == id) {
            // #recursive_alias
            let mut names: Vec<String> = self.alias_stack[start..]
                .iter()
                .map(|&a| self.res.item(a).name.clone())
                .collect();
            names.push(self.res.item(id).name.clone());
            let span = self.res.item(id).span;
            self.error(
                category::CYCLE,
                span,
                format!("the alias reaches itself: {}", names.join(" -> ")),
            );
            for &a in &self.alias_stack[start..] {
                self.aliases.insert(a, None);
            }
            return None;
        }
        let params = self.adt_params(id);
        let module = self.res.item(id).module;
        let AstItem::Alias { ty, header } = &self.item_ast(id).kind else {
            unreachable!()
        };
        self.alias_stack.push(id);
        let (expansion, values) = self.in_fresh_ctx(module, |c| {
            for p in &params {
                let n = c.params.name(*p).to_string();
                c.cx.param_names.push(n);
            }
            c.cx.values = Values::Alias(params.clone(), Vec::new());
            let expansion = c.lower_ty(ty);
            let mut values = match std::mem::take(&mut c.cx.values) {
                Values::Alias(_, values) => values,
                _ => Vec::new(),
            };
            // once each, or aliases that use each other twice double them
            let mut seen = HashSet::new();
            values.retain(|v| seen.insert(v.clone()));
            (expansion, values)
        });
        self.alias_stack.pop();
        if self.aliases.contains_key(&id) {
            return None;
        }
        // #alias_parameters: each parameter appears in the expansion. One with
        // an error type may not show it, and is reported where it is. So does a
        // wrong bound that may be about more than it names
        let mut free = HashSet::new();
        expansion.free_params(&mut free);
        let mut unknown = false;
        expansion.walk(&mut |t| unknown |= t.is_error());
        for (p, written) in params.iter().zip(&header.params) {
            if !unknown && !free.contains(p) {
                let span = match written {
                    ast::TypeParam::Type(i) => i.span,
                    ast::TypeParam::Value { span, .. } => *span,
                };
                let n = self.params.name(*p).to_string();
                self.error(
                    category::TYPE,
                    span,
                    format!("{n} is not used in the expansion of {}", header.name.name),
                );
            }
        }
        let out = Some(AliasInfo {
            params,
            expansion,
            values,
        });
        self.aliases.insert(id, out.clone());
        out
    }

    pub(super) fn expand_alias(
        &mut self,
        id: ItemId,
        what: &str,
        args: &[ast::Type],
        span: Span,
    ) -> Ty {
        let Some(alias) = self.alias(id) else {
            return Ty::Error;
        };
        let Some(args) = self.type_args_for(what, &alias.params, args, span) else {
            return Ty::Error;
        };
        let mut here = HashSet::new();
        args.iter().for_each(|a| a.free_params(&mut here));
        let s: ty::Subst = alias.params.into_iter().zip(args).collect();
        // flattening hides no error (#alias_value_flattening). A value that
        // only nests may be one that flattening takes away
        let mut values = Vec::new();
        for w in &alias.values {
            let value = w.value.subst(&s);
            if let Some((v, e)) = value.fault()
                && e != ValError::Nested
            {
                self.value_error(v, e, span);
                return Ty::Error;
            }
            let mut params = HashSet::new();
            value.params(&mut params);
            let around = w.unproved.as_ref();
            values.push(Written {
                value,
                unproved: around.map(|facts| facts.iter().map(|g| g.subst(&s)).collect()),
                named: params.is_subset(&here),
            });
        }
        let t = self.flat(alias.expansion.subst(&s), span);
        if t.is_error() {
            return t;
        }
        // an argument may put an expression in a bound of a function type
        // (#alias_is_expansion, #bound_value_arguments)
        if let Some(v) = ty::expression_in_bound(&t) {
            self.expression_error(&GArg::Ty(t), v, A_BOUND, span);
            return Ty::Error;
        }
        match values.into_iter().all(|w| self.written(w, span)) {
            true => t,
            false => Ty::Error,
        }
    }

    // ---- traits (#trait_declarations) ----

    /// Reads each trait but for its methods, before any type that may name one.
    /// So an alias reads no trait, and only its expansion and the aliases in that
    /// can lead back to it (`#recursive_alias`).
    ///
    /// A supertrait may name an alias too, and the Lt or Le of any trait may prove
    /// a - in that. So the supertraits are read twice: the first time no - is
    /// checked, and nothing is kept but what they are. Each type that is wrong
    /// then is wrong the second time too, which reports it.
    pub(super) fn trait_heads(&mut self) {
        let items = (0..self.res.items.len()).map(|i| ItemId(i as u32));
        let traits: Vec<ItemId> = items
            .filter(|&id| self.res.item(id).kind == ItemKind::Trait)
            .collect();
        for &t in &traits {
            self.trait_head(t);
        }
        let reports = self.diags.len();
        let headers = self.adt_params.clone();
        self.read_supertraits(&traits);
        // what is read once is read again, with its reports
        self.diags.truncate(reports);
        self.adt_params = headers;
        self.aliases.clear();
        self.facts_known = true;
        self.read_supertraits(&traits);
    }

    /// A trait with no supertraits and no methods yet.
    fn trait_head(&mut self, t: ItemId) {
        let mut path = self.module_path(self.res.item(t).module);
        if syntax::prelude::is_prelude(&path) {
            path.clear();
        }
        path.push(self.res.item(t).name.clone());
        let info = TraitInfo {
            item: t,
            path: path.join("::"),
            params: self.adt_params(t),
            inputs: self.trait_inputs(t),
            supertraits: Vec::new(),
            methods: Vec::new(),
        };
        self.traits.insert(t, info);
    }

    /// Reads the supertraits of all traits, and then puts them in place together,
    /// so that the order of the traits decides nothing that an alias finds.
    fn read_supertraits(&mut self, traits: &[ItemId]) {
        let read: Vec<_> = traits.iter().map(|&t| self.supertraits(t)).collect();
        for (&t, (supertraits, held)) in traits.iter().zip(read) {
            let info = self.traits.get_mut(&t).expect("its head has been read");
            info.supertraits = supertraits;
            self.unread.insert(t, held);
        }
    }

    /// A trait, with its methods, which are read once.
    pub(super) fn trait_info(&mut self, t: ItemId) -> &TraitInfo {
        if let Some(held) = self.unread.remove(&t) {
            let methods = self.methods(t, held);
            let info = self.traits.get_mut(&t).expect("its head has been read");
            info.methods = methods;
        }
        &self.traits[&t]
    }

    /// Runs `f` with a fresh context for a trait, whose parameters it is given.
    fn in_trait<T>(&mut self, t: ItemId, f: impl FnOnce(&mut Self, &[ParamId]) -> T) -> T {
        let params = self.adt_params(t);
        self.in_fresh_ctx(self.res.item(t).module, |c| {
            for p in &params {
                let n = c.params.name(*p).to_string();
                c.cx.param_names.push(n);
            }
            f(c, &params)
        })
    }

    /// How many parameters of a trait are inputs ([`TraitInfo::inputs`]).
    fn trait_inputs(&mut self, t: ItemId) -> usize {
        let AstItem::Trait { given, .. } = &self.item_ast(t).kind else {
            unreachable!()
        };
        self.in_trait(t, |c, params| {
            // #given_list
            let mut inputs = params.len();
            if !given.is_empty() {
                let names: Vec<String> = params
                    .iter()
                    .map(|p| c.params.name(*p).to_string())
                    .collect();
                // name resolution reports a name that is no parameter, and the
                // header one that it has twice. Which parameters were meant is
                // not known then
                let distinct = names.iter().collect::<HashSet<_>>().len() == names.len();
                let mut clear = distinct && given.iter().all(|g| names.contains(&g.name));
                let mut named = HashSet::new();
                for g in given.iter().filter(|g| names.contains(&g.name)) {
                    if !named.insert(g.name.as_str()) {
                        c.error(
                            category::TYPE,
                            g.span,
                            format!("{} is named twice after given", g.name),
                        );
                    }
                }
                let is_named = |n: &&String| named.contains(n.as_str());
                let first = names.iter().take_while(is_named).count();
                if distinct && !names.is_empty() && first == names.len() {
                    clear = false;
                    c.error(category::TYPE, given[0].span, "given names every parameter");
                } else if clear && first < named.len() {
                    clear = false;
                    c.error(
                        category::TYPE,
                        given[0].span,
                        "the inputs come first in the header, and the outputs after them",
                    );
                }
                inputs = if clear { first } else { 0 };
            }
            inputs
        })
    }

    /// The supertraits of a trait, and what they write, which is checked once
    /// the trait's own bound is in scope.
    fn supertraits(&mut self, t: ItemId) -> (Vec<Goal>, Vec<(Written, Span)>) {
        let AstItem::Trait { supertraits, .. } = &self.item_ast(t).kind else {
            unreachable!()
        };
        self.in_trait(t, |c, params| {
            let mut sups = Vec::new();
            let mut held = Vec::new();
            for b in supertraits {
                if let Some((g, values)) = c.lower_bound(b, false) {
                    if !c.no_expression(&g.args, &b.args, A_BOUND) {
                        held.extend(values);
                    }
                    sups.extend(super::refused_goal(params, &g));
                    sups.push(g);
                } else {
                    sups.push(c.wrong_bound(params, b));
                }
            }
            (sups, held)
        })
    }

    /// The methods of a trait whose supertraits have been read. `held` is what
    /// those write.
    fn methods(&mut self, t: ItemId, held: Vec<(Written, Span)>) -> Vec<MethodInfo> {
        let AstItem::Trait { entries, .. } = &self.item_ast(t).kind else {
            unreachable!()
        };
        self.in_trait(t, |c, params| {
            let own: Goal = Goal {
                tr: TraitRef::Item(t),
                args: ty::param_args(params),
            };
            c.push_bound(own.clone());
            for (w, span) in held {
                c.written(w, span);
            }
            let mut methods = Vec::new();
            for (i, e) in entries.iter().enumerate() {
                let item = ItemId(t.0 + 1 + i as u32);
                let (fty, auto) = match &e.kind {
                    ast::TraitEntryKind::Required(ty) => {
                        let (lowered, _) = c.lower_ty_opt(ty, true);
                        match lowered {
                            Ty::Fn(f) => (*f, false),
                            Ty::Error => continue,
                            other => {
                                // #trait_body
                                let shown = c.show(&other);
                                c.error(
                                    category::TYPE,
                                    ty.span,
                                    format!(
                                        "a trait holds only methods, and {shown} is not a function type"
                                    ),
                                );
                                continue;
                            }
                        }
                    }
                    ast::TraitEntryKind::Auto(v) => match &v.kind {
                        AstExpr::Fn(f) => {
                            let sig = c.fn_sig(f, v.span);
                            let mut fty = sig.ty.clone();
                            fty.optional = sig
                                .params
                                .iter()
                                .rev()
                                .take_while(|p| p.has_default)
                                .count();
                            (fty, true)
                        }
                        _ => {
                            c.error(
                                category::TYPE,
                                v.span,
                                "an auto-implemented method is a fn literal",
                            );
                            continue;
                        }
                    },
                };
                // #trait_body: one entry per method
                if methods.iter().any(|m: &MethodInfo| m.name == e.name.name) {
                    c.error(
                        category::TYPE,
                        e.name.span,
                        format!("{} has two entries", e.name.name),
                    );
                    continue;
                }
                let mut forall = params.to_vec();
                forall.extend(fty.forall.iter().copied());
                let mut bounds = vec![own.clone()];
                bounds.extend(fty.bounds.iter().cloned());
                methods.push(MethodInfo {
                    item,
                    name: e.name.name.clone(),
                    ty: FnTy {
                        forall,
                        bounds,
                        params: fty.params,
                        optional: fty.optional,
                        output: fty.output,
                    },
                    auto,
                });
            }
            methods
        })
    }

    /// The method a trait's method item is, with its trait.
    pub(super) fn method_info(&mut self, method: ItemId) -> Option<(ItemId, MethodInfo)> {
        let ItemKind::Method { trait_item, .. } = self.res.item(method).kind else {
            return None;
        };
        let info = self.trait_info(trait_item);
        let m = info.methods.iter().find(|m| m.item == method)?.clone();
        Some((trait_item, m))
    }

    /// Checks each auto-implemented body once, as if its fn began with a
    /// forall list of the trait's parameters, bounded by the trait itself
    /// (`#auto_body_checked_once`).
    pub(super) fn check_trait_bodies(&mut self, t: ItemId) {
        let info = self.trait_info(t).clone();
        let module = self.res.item(t).module;
        let AstItem::Trait { entries, .. } = &self.item_ast(t).kind else {
            unreachable!()
        };
        for (i, e) in entries.iter().enumerate() {
            let ast::TraitEntryKind::Auto(v) = &e.kind else {
                continue;
            };
            let AstExpr::Fn(f) = &v.kind else {
                continue;
            };
            let method = ItemId(t.0 + 1 + i as u32);
            let own = Goal {
                tr: TraitRef::Item(t),
                args: ty::param_args(&info.params),
            };
            let ir = self.in_fresh_ctx(module, |c| {
                for p in &info.params {
                    let n = c.params.name(*p).to_string();
                    c.cx.param_names.push(n);
                }
                // #example_fn_path: the trait's types, as one group
                c.cx.generics.push(own.args.clone());
                c.push_bound(own);
                c.cx.path.push(e.name.name.clone());
                c.cx.segments.push(HashMap::new());
                let def = c.fn_literal(f, v, true);
                c.cx.segments.pop();
                c.cx.path.pop();
                let ty = Ty::Fn(Box::new(c.fn_sigs[&v.span].ty.clone()));
                ir::Expr {
                    kind: ir::ExprKind::Closure(Rc::new(def)),
                    ty,
                    span: v.span,
                }
            });
            self.trait_bodies.insert(method, ir);
        }
    }

    // ---- impls (#impls) ----

    /// An impl, read once, by its index in `impls`. None if its header does not
    /// say which trait it is of, or gives it another number of types. That is
    /// reported then, and `impls` may hold an impl that stands for it
    /// ([`Checker::wrong_header`]).
    pub(super) fn impl_info(&mut self, id: ItemId) -> Option<usize> {
        if let Some(&i) = self.impl_of.get(&id) {
            return i;
        }
        let module = self.res.item(id).module;
        let AstItem::Impl {
            forall,
            header,
            entries,
        } = &self.item_ast(id).kind
        else {
            unreachable!()
        };
        let made = self.in_fresh_ctx(module, |c| {
            let (fa, bounds) = match forall {
                Some(f) => c.forall(f),
                None => (Vec::new(), Vec::new()),
            };
            let Some((goal, held)) = c.lower_bound(header, true) else {
                return Err(c.wrong_header(header).map(|header| ImplInfo {
                    item: id,
                    forall: fa,
                    bounds,
                    header,
                    entries: HashMap::new(),
                    refused: true,
                }));
            };
            let TraitRef::Item(t) = goal.tr else {
                // #lt_le_built_in
                c.error(
                    category::IMPL,
                    header.span,
                    format!(
                        "{} is built in; a program writes no impl of it",
                        name_text(&header.trait_name)
                    ),
                );
                return Err(None);
            };
            // #impl_parameters_in_header
            let mut free = HashSet::new();
            for a in &goal.args {
                a.free_params(&mut free);
            }
            let unknown = goal.args.iter().any(GArg::has_error);
            for p in &fa {
                if !unknown && !free.contains(p) {
                    let n = c.params.name(*p).to_string();
                    let shown = c.show_goal(&goal);
                    c.error(
                        category::IMPL,
                        header.span,
                        format!("{n} does not appear in {shown}"),
                    );
                }
            }
            let info = c.trait_info(t).clone();
            // #impl_value_arguments
            let inputs = &goal.args[..info.inputs.min(goal.args.len())];
            if !c.no_expression(inputs, &header.args, "an impl's input") {
                for (w, span) in held {
                    c.written(w, span);
                }
            }
            let mut held = inputs.iter().chain(bounds.iter().flat_map(|b| &b.args));
            let refused =
                held.any(|a| ty::expression(a).is_some()) || inputs.iter().any(GArg::has_error);
            let mut map = HashMap::new();
            for (ei, e) in entries.iter().enumerate() {
                let Some(mi) = info.methods.iter().position(|m| m.name == e.name.name) else {
                    continue; // name resolution reported it
                };
                if map.insert(mi, ei).is_some() {
                    c.error(
                        category::IMPL,
                        e.name.span,
                        format!("{} has two entries", e.name.name),
                    );
                }
            }
            // #impl_completeness
            for (mi, m) in info.methods.iter().enumerate() {
                if !m.auto && !map.contains_key(&mi) {
                    c.error(
                        category::IMPL,
                        header.span,
                        format!("the required method {} has no entry", m.name),
                    );
                }
            }
            Ok(ImplInfo {
                item: id,
                forall: fa,
                bounds,
                header: goal,
                entries: map,
                refused,
            })
        });
        let i = made.is_ok().then_some(self.impls.len());
        self.impls.extend(made.map_or_else(|wrong| wrong, Some));
        self.impl_of.insert(id, i);
        i
    }

    /// What stands for an impl's header that [`Checker::lower_bound`] gives
    /// nothing for, so that the goals it may have been meant to prove are quiet.
    /// If its name is no trait's, what it says of its types still counts. If
    /// their number is wrong, which one is for which parameter is not known.
    /// None if it is Lt or Le, which no impl proves.
    fn wrong_header(&mut self, header: &ast::Bound) -> Option<Goal> {
        match self.res.name(&header.trait_name).map(|n| n.res) {
            Some(Res::Item(t)) if self.res.item(t).kind == ItemKind::Trait => {
                return Some(Goal {
                    tr: TraitRef::Item(t),
                    args: vec![GArg::Ty(Ty::Error); self.adt_params(t).len()],
                });
            }
            Some(Res::Builtin(b)) if b.kind() == BuiltinKind::Bound => return None,
            _ => {}
        }
        // The right trait may prove a - in them, or have a value where a type is
        // written. Its own name may be among them, as in [Rod Shape]
        let outer = std::mem::replace(&mut self.cx.values, Values::Held(Vec::new()));
        let mut args = Vec::new();
        for a in &header.args {
            let is_type = self.value_arg_shape(a).is_none() && !self.names_trait(a);
            args.push(GArg::Ty(if is_type { self.lower_ty(a) } else { Ty::Error }));
        }
        self.cx.values = outer;
        let tr = TraitRef::Error;
        Some(Goal { tr, args })
    }

    fn names_trait(&self, a: &ast::Type) -> bool {
        let ast::TypeKind::Name(n) = &a.kind else {
            return false;
        };
        matches!(self.res.name(n).map(|n| n.res),
            Some(Res::Item(t)) if self.res.item(t).kind == ItemKind::Trait)
    }

    /// Checks that each impl has the supertraits of its trait
    /// (`#supertraits_required`): each is a goal, proved from the impl's own
    /// bounds and the impls of the program. All of those have been read.
    ///
    /// The header is not in scope, or the impl would vouch for itself. Nor is it
    /// a goal being proved (`#goal_stack`), so the impl of a supertrait may count
    /// on this impl.
    pub(super) fn check_supertraits(&mut self) {
        let mut proved = Vec::new();
        let mut broken = Vec::new();
        for i in 0..self.impls.len() {
            let goals = self.supertrait_goals(i);
            if goals.is_empty() {
                continue;
            }
            let item = self.impls[i].item;
            let AstItem::Impl { header, .. } = &self.item_ast(item).kind else {
                unreachable!()
            };
            self.in_impl(i, |c, info| {
                let mut holds = true;
                let mut failed = Vec::new();
                for g in &goals {
                    holds &= c.prove_supertrait(info.header.tr, g, &mut failed, header.span);
                }
                if holds {
                    proved.push((i, goals));
                } else if c.breaks_a_fact(&info.header) {
                    broken.push(i);
                }
            });
        }
        // The types of such an impl may hold a value that its trait rules out,
        // as (- N 1) does where [Lt 0 N] fails. That follows from the report, so
        // the impl is refused, and so is one that counts on it for the same Lt.
        // All are checked before, or their order would decide what is reported.
        while !broken.is_empty() {
            for i in broken.drain(..) {
                self.impls[i].refused = true;
            }
            proved.retain(|(i, goals)| {
                let lost = self.in_impl(*i, |c, info| {
                    let holds = |g| match c.solver().find(g) {
                        Ok(found) => !matches!(found.proof, Proof::Meant),
                        Err(_) => false,
                    };
                    !goals.iter().all(holds) && c.breaks_a_fact(&info.header)
                });
                if lost {
                    broken.push(*i);
                }
                !lost
            });
        }
    }

    /// Runs `f` with an impl's bounds in scope.
    fn in_impl<T>(&mut self, i: usize, f: impl FnOnce(&mut Self, &ImplInfo) -> T) -> T {
        let info = self.impls[i].clone();
        let module = self.res.item(info.item).module;
        self.in_fresh_ctx(module, |c| {
            c.cx.generics.push(info.header.args.clone());
            for b in &info.bounds {
                c.push_listed(&info.forall, b.clone());
            }
            f(c, &info)
        })
    }

    /// The supertraits that an impl has to prove: the direct ones of its trait,
    /// at the header's types. None are looked at if a report leaves open what
    /// the header was meant to be, or which parameter a supertrait is about.
    fn supertrait_goals(&self, i: usize) -> Vec<Goal> {
        let ImplInfo { forall, header, .. } = &self.impls[i];
        let TraitRef::Item(t) = header.tr else {
            return Vec::new();
        };
        let info = &self.traits[&t];
        if info.supertraits.is_empty() {
            return Vec::new();
        }
        // #impl_value_arguments
        let inputs = match info.inputs_unknown() {
            true => header.args.len(),
            false => info.inputs,
        };
        let mut inputs = header.args[..inputs].iter();
        // #impl_parameters_in_header
        let mut free = HashSet::new();
        header.args.iter().for_each(|a| a.free_params(&mut free));
        // #no_reused_type_parameters
        let names: HashSet<&str> = info.params.iter().map(|p| self.params.name(*p)).collect();
        if inputs.any(|a| ty::expression(a).is_some())
            || forall.iter().any(|p| !free.contains(p))
            || names.len() < info.params.len()
        {
            return Vec::new();
        }
        self.required(header)
    }

    /// The direct supertraits of a goal, each once, without those that have a
    /// report elsewhere: one that the trait writes with an error or an
    /// expression, and an Lt or Le that gets an error from the goal.
    fn required(&self, g: &Goal) -> Vec<Goal> {
        let TraitRef::Item(t) = g.tr else {
            return Vec::new();
        };
        let mut goals = Vec::new();
        let filled = lookup::supertraits_of(&self.traits, g);
        for (written, goal) in self.traits[&t].supertraits.iter().zip(filled) {
            let wrong = |a: &GArg| a.has_error() || ty::expression(a).is_some();
            let is_fact = !matches!(goal.tr, TraitRef::Item(_));
            if written.tr != TraitRef::Error
                && !written.args.iter().any(wrong)
                && !(is_fact && goal.args.iter().any(GArg::has_error))
                && !goals.iter().any(|g| ty::same_goal(g, &goal, &self.traits))
            {
                goals.push(goal);
            }
        }
        goals
    }

    /// Whether an Lt or Le that a goal implies is not proved.
    fn breaks_a_fact(&self, g: &Goal) -> bool {
        !self.implied_facts(g).iter().all(|f| self.holds(f))
    }

    /// The Lt and Le that a goal implies, however far up (`#supertraits_implied`,
    /// `#lt_le_supertraits`).
    fn implied_facts(&self, g: &Goal) -> Vec<Goal> {
        let mut all = Vec::new();
        lookup::add_bound(&mut all, g.clone(), &self.traits, |g| self.required(g));
        all.retain(|g| matches!(g.tr, TraitRef::Lt | TraitRef::Le));
        all
    }

    /// Checks each impl entry: its type is the trait's, with the header's
    /// types in place of the trait's parameters (`#impl_method_types`), and
    /// its body is checked once against the impl's bounds.
    pub(super) fn check_impl_entries(&mut self, id: ItemId) {
        let Some(i) = self.impl_info(id) else {
            return;
        };
        let info = self.impls[i].clone();
        let TraitRef::Item(t) = info.header.tr else {
            return;
        };
        let tinfo = self.trait_info(t).clone();
        let module = self.res.item(id).module;
        let AstItem::Impl {
            entries, forall, ..
        } = &self.item_ast(id).kind
        else {
            unreachable!()
        };
        let s: ty::Subst = tinfo
            .params
            .iter()
            .copied()
            .zip(info.header.args.iter().cloned())
            .collect();
        let lost = ty::lost_values(&tinfo.params, &info.header.args);
        let tmodule = self.res.item(t).module;
        let tpath = self.module_path(tmodule);
        for (&mi, &ei) in &info.entries {
            let e = &entries[ei];
            let m = &tinfo.methods[mi];
            if let AstExpr::Intrinsic = e.value.kind {
                // #intrinsic: the compiler's operation for this method; name
                // resolution allows it only in the prelude
                let Some(op) = crate::builtins::intrinsic(&e.name.name) else {
                    self.error(
                        category::IMPL,
                        e.value.span,
                        format!("no intrinsic operation gives {}", e.name.name),
                    );
                    continue;
                };
                let ir = ir::Expr {
                    kind: ir::ExprKind::Func(ir::FnRef::Builtin {
                        id: op,
                        targs: Vec::new(),
                        own: 0,
                    }),
                    ty: Ty::Error,
                    span: e.value.span,
                };
                self.impl_entries.insert((id, ei), ir);
                continue;
            }
            let AstExpr::Fn(f) = &e.value.kind else {
                self.error(
                    category::IMPL,
                    e.value.span,
                    "an impl entry is name = {fn ...}",
                );
                continue;
            };
            // the method's own type, with the header's types filled in
            let own_forall: Vec<ParamId> = m.ty.forall[tinfo.params.len()..].to_vec();
            let want = FnTy {
                forall: own_forall,
                bounds: m.ty.bounds[1..].iter().map(|b| b.subst(&s)).collect(),
                params: m.ty.params.iter().map(|p| p.subst(&s)).collect(),
                optional: 0,
                output: m.ty.output.subst(&s),
            };
            let mut bounds = info.bounds.clone();
            // An Lt that is missing is reported at the header, and not again at each
            // - that needs it. One with no parameter, as [Lt 0 0], is no fact
            if info.refused && !self.supertrait_goals(i).is_empty() {
                let mut facts = self.implied_facts(&info.header);
                facts.retain(|g| {
                    let mut free = HashSet::new();
                    g.args.iter().for_each(|a| a.free_params(&mut free));
                    !free.is_empty()
                });
                bounds.extend(facts);
            }
            let ir = self.in_fresh_ctx(module, |c| {
                if let Some(fa) = forall {
                    for p in &fa.params {
                        let n = match p {
                            ast::TypeParam::Type(i) => i.name.clone(),
                            ast::TypeParam::Value { name, .. } => name.name.clone(),
                        };
                        c.cx.param_names.push(n);
                    }
                }
                for b in bounds {
                    c.push_listed(&info.forall, b);
                }
                let sig = c.fn_sig(f, e.value.span);
                let mut got = sig.ty.clone();
                got.optional = 0;
                let (got, mut want) = (Ty::Fn(Box::new(got)), Ty::Fn(Box::new(want)));
                // an error in the header leaves it unknown
                let mut free = HashSet::new();
                want.free_params(&mut free);
                if !free.is_disjoint(&lost) {
                    want = Ty::Error;
                }
                // no entry has a type that the header leaves nested, or gives a
                // value that does not fit (#nested_expressions_flatten,
                // #value_argument_fits_kind)
                let fault = ty::fault(&want).filter(|(_, e)| *e != ValError::Nested);
                // a value that does not fit may follow from what refused it
                if info.refused && fault.is_some() {
                    want = Ty::Error;
                }
                let want = c.flat(want, e.value.span);
                // an error is reported where it is
                if !got.has_error() && !want.has_error() && !ty::same(&got, &want, &c.traits) {
                    let w = c.show(&want);
                    c.error(
                        category::IMPL,
                        e.value.span,
                        format!("{} must be a {w}", e.name.name),
                    );
                }
                // optional parameters, and only those, have defaults
                let n = sig.params.len();
                for (k, p) in sig.params.iter().enumerate() {
                    let optional = k + m.ty.optional >= n;
                    if optional && !p.has_default {
                        c.error(
                            category::IMPL,
                            e.value.span,
                            format!(
                                "{} marks parameter {} optional; give it a default",
                                c.res.item(t).name,
                                k + 1
                            ),
                        );
                    } else if !optional && p.has_default {
                        c.error(
                            category::IMPL,
                            e.value.span,
                            format!(
                                "parameter {} is not optional, so it takes no default",
                                k + 1
                            ),
                        );
                    }
                }
                // #example_fn_path: the method's path, and the trait's
                // types as one group
                c.cx.generics.push(info.header.args.clone());
                c.cx.path = tpath.clone();
                c.cx.path.push(e.name.name.clone());
                c.cx.segments.push(HashMap::new());
                let def = c.fn_literal(f, &e.value, true);
                c.cx.segments.pop();
                ir::Expr {
                    kind: ir::ExprKind::Closure(Rc::new(def)),
                    ty: Ty::Fn(Box::new(sig.ty.clone())),
                    span: e.value.span,
                }
            });
            self.impl_entries.insert((id, ei), ir);
        }
    }
}
