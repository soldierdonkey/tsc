//! The dependency pass: what each define uses, the cycles among defines,
//! and the order in which defines are evaluated
//! (`#define_dependencies`, `#define_evaluation_order`,
//! `#define_order_walk`, `#example_define_order`).
//!
//! The graph's nodes are the code that runs: a define's value, a struct's
//! or enum's field defaults (run by its constructor), a method's
//! auto-implemented body and an impl's entry. An edge is a mention. A call
//! of a trait's method is followed only into the impl lookup finds for it
//! (`#method_dependencies`), which is known only after the type pass, so
//! name resolution gives no edge for it: monomorphization adds each with
//! [`Dependencies::add_use`].
//!
//! A generic function runs different code for each instance
//! (`#monomorphization`), so each instance is a node of its own
//! ([`Dependencies::add_instance`]). It uses what its generic code mentions,
//! through an edge to that code's node, and the impls and instances its own
//! calls reach. So is each copy of a field's default, under the name of its
//! struct or enum: a method that a default calls is used only by the code that
//! fills that default in.

use std::collections::{HashMap, HashSet, VecDeque};

use syntax::ast::ItemKind as AstItem;
use syntax::diag::category;
use syntax::{Diagnostic, Project};

use crate::resolve::{ItemId, ItemKind, ModuleId, Owner, Resolution};

/// A node of the graph: code that runs, named by its owner, or one
/// instance of generic code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Node {
    Code(Owner),
    Instance(u32),
}

impl From<Owner> for Node {
    fn from(o: Owner) -> Node {
        Node::Code(o)
    }
}

/// The dependency graph of a project.
#[derive(Debug)]
pub struct Dependencies {
    /// The modules in the order they are taken (`#define_order_walk`):
    /// the prelude, then each module after the modules it imports, in the
    /// order of its mod forms, starting from the entry module.
    pub module_order: Vec<ModuleId>,
    nodes: Vec<Node>,
    index: HashMap<Node, usize>,
    /// Each node's uses, sorted by place, then by node.
    edges: Vec<Vec<usize>>,
    /// Each node's place: its module's place in `module_order`, its form's
    /// index in the module, then its entry.
    place: Vec<(usize, usize, usize)>,
    /// For a define, its item; `evaluated` says its value is not a fn
    /// literal, so evaluating it runs code.
    define: Vec<Option<ItemId>>,
    evaluated: Vec<bool>,
    /// How a cycle names each node.
    names: Vec<String>,
    instances: u32,
}

impl Dependencies {
    /// Builds the graph from the mentions name resolution found.
    pub fn new(project: &Project, res: &Resolution) -> Dependencies {
        let module_order = module_order(project, res);
        let mut rank = vec![usize::MAX; project.modules.len()];
        for (i, m) in module_order.iter().enumerate() {
            rank[m.0 as usize] = i;
        }
        let mut deps = Dependencies {
            module_order,
            nodes: Vec::new(),
            index: HashMap::new(),
            edges: Vec::new(),
            place: Vec::new(),
            define: Vec::new(),
            evaluated: Vec::new(),
            names: Vec::new(),
            instances: 0,
        };
        for (i, item) in res.items.iter().enumerate() {
            let id = ItemId(i as u32);
            let r = rank[item.module.0 as usize];
            match item.kind {
                ItemKind::Define { is_fn } => deps.add_node(
                    Owner::Item(id),
                    (r, item.index, 0),
                    Some(id),
                    !is_fn,
                    item.name.clone(),
                ),
                ItemKind::Struct | ItemKind::Enum => deps.add_node(
                    Owner::Item(id),
                    (r, item.index, 0),
                    None,
                    false,
                    item.name.clone(),
                ),
                ItemKind::Method { entry, .. } => deps.add_node(
                    Owner::TraitBody(id),
                    (r, item.index, entry + 1),
                    None,
                    false,
                    item.name.clone(),
                ),
                ItemKind::Impl => {
                    let module = &project.modules[item.module.0 as usize];
                    let AstItem::Impl { entries, .. } = &module.items[item.index].kind else {
                        unreachable!("an impl item is an impl form")
                    };
                    for (e, entry) in entries.iter().enumerate() {
                        deps.add_node(
                            Owner::ImplEntry(id, e),
                            (r, item.index, e + 1),
                            None,
                            false,
                            entry.name.name.clone(),
                        );
                    }
                }
                ItemKind::Alias | ItemKind::Trait => {}
            }
        }
        let mut owners: Vec<&Owner> = res.mentions.keys().collect();
        owners.sort();
        for owner in owners {
            for &item in &res.mentions[owner] {
                deps.add_use(*owner, Owner::Item(item));
            }
        }
        deps
    }

    fn add_node(
        &mut self,
        node: impl Into<Node>,
        place: (usize, usize, usize),
        define: Option<ItemId>,
        evaluated: bool,
        name: String,
    ) {
        let node = node.into();
        self.index.insert(node, self.nodes.len());
        self.nodes.push(node);
        self.edges.push(Vec::new());
        self.place.push(place);
        self.define.push(define);
        self.evaluated.push(evaluated);
        self.names.push(name);
    }

    /// Records that the code of `from` uses `to`. The type pass calls this
    /// for each call of a trait's method, with the impl entry, or the
    /// trait's own body, that lookup found (`#method_dependencies`).
    pub fn add_use(&mut self, from: impl Into<Node>, to: impl Into<Node>) {
        let (from, to) = (from.into(), to.into());
        let (Some(&f), Some(&t)) = (self.index.get(&from), self.index.get(&to)) else {
            return;
        };
        // generic code and its instances share a place, so the node tells
        // them apart
        let place = &self.place;
        let edges = &mut self.edges[f];
        if let Err(at) = edges.binary_search_by_key(&(place[t], t), |&n| (place[n], n)) {
            edges.insert(at, t);
        }
    }

    /// Adds a node for one instance of the generic code `of`. It uses what
    /// `of` mentions; [`Dependencies::add_use`] adds what its calls reach.
    pub fn add_instance(&mut self, of: impl Into<Node>) -> Node {
        let of = of.into();
        let node = Node::Instance(self.instances);
        self.instances += 1;
        let Some(&o) = self.index.get(&of) else {
            return node;
        };
        let (place, name) = (self.place[o], self.names[o].clone());
        self.add_node(node, place, None, false, name);
        self.add_use(node, of);
        node
    }

    /// Reports each cycle that reaches a define whose value is not a fn
    /// literal (`#define_dependencies`). A cycle only through function
    /// bodies is not one (`#no_hidden_cycles`).
    ///
    /// Each group of defines that need each other is reported once, at
    /// the last such define in file order. The message names the shortest
    /// cycle from it back to itself. Which define a message starts from is
    /// part of a report's wording, which is open (`#open_error_categories`).
    pub fn check(&self, res: &Resolution) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        let mut reported = vec![false; self.nodes.len()];
        let mut candidates: Vec<usize> = (0..self.nodes.len())
            .filter(|&n| self.evaluated[n])
            .collect();
        candidates.sort_by_key(|&n| std::cmp::Reverse(self.place[n]));
        for x in candidates {
            if reported[x] {
                continue;
            }
            let Some(cycle) = self.shortest_cycle(x) else {
                continue;
            };
            let forward = self.reach(&[x], false);
            let backward = self.reach(&[x], true);
            for n in 0..self.nodes.len() {
                if forward[n] && backward[n] {
                    reported[n] = true;
                }
            }
            // an instance's step into its own generic code names it once
            let mut names: Vec<&str> = Vec::new();
            for (k, &n) in cycle.iter().enumerate() {
                let into_code = k > 0
                    && matches!(self.nodes[cycle[k - 1]], Node::Instance(_))
                    && self.names[cycle[k - 1]] == self.names[n];
                if !into_code {
                    names.push(self.names[n].as_str());
                }
            }
            let span = res
                .item(self.define[x].expect("only defines are evaluated"))
                .span;
            diagnostics.push(Diagnostic::error(
                category::CYCLE,
                span,
                format!("cycle {}", names.join(" -> ")),
            ));
        }
        diagnostics
    }

    /// The shortest path from `x` back to itself, both ends included.
    fn shortest_cycle(&self, x: usize) -> Option<Vec<usize>> {
        let mut parent: Vec<Option<usize>> = vec![None; self.nodes.len()];
        let mut seen = vec![false; self.nodes.len()];
        seen[x] = true;
        let mut queue = VecDeque::from([x]);
        while let Some(n) = queue.pop_front() {
            for &m in &self.edges[n] {
                if m == x {
                    let mut back = Vec::new();
                    let mut at = n;
                    while at != x {
                        back.push(at);
                        at = parent[at].expect("a node on the walk has a parent");
                    }
                    let mut cycle = vec![x];
                    cycle.extend(back.into_iter().rev());
                    cycle.push(x);
                    return Some(cycle);
                }
                if !seen[m] {
                    seen[m] = true;
                    parent[m] = Some(n);
                    queue.push_back(m);
                }
            }
        }
        None
    }

    /// The nodes reachable from `from`, following edges forward, or
    /// backward when `backward`.
    fn reach(&self, from: &[usize], backward: bool) -> Vec<bool> {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack: Vec<usize> = from.to_vec();
        while let Some(n) = stack.pop() {
            let next: Vec<usize> = if backward {
                (0..self.nodes.len())
                    .filter(|&m| self.edges[m].contains(&n))
                    .collect()
            } else {
                self.edges[n].clone()
            };
            for m in next {
                if !seen[m] {
                    seen[m] = true;
                    stack.push(m);
                }
            }
        }
        seen
    }

    /// What a node uses: the defines it mentions, followed through every
    /// function body it reaches but not into another define's evaluated
    /// value, which is that define's own use (`#define_dependencies`). In
    /// file order.
    fn uses(&self, n: usize) -> Vec<usize> {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![n];
        let mut found = Vec::new();
        while let Some(at) = stack.pop() {
            for &m in &self.edges[at] {
                if seen[m] {
                    continue;
                }
                seen[m] = true;
                if self.define[m].is_some() && m != n {
                    found.push(m);
                }
                if !self.evaluated[m] {
                    stack.push(m);
                }
            }
        }
        found.sort_by_key(|&m| self.place[m]);
        found
    }

    /// Every define, in the order they are evaluated (`#define_order_walk`):
    /// in file order, module by module, each after the defines it uses that
    /// are not evaluated yet, those in file order too.
    pub fn order(&self) -> Vec<ItemId> {
        let mut defines: Vec<usize> = (0..self.nodes.len())
            .filter(|&n| self.define[n].is_some())
            .collect();
        defines.sort_by_key(|&n| self.place[n]);
        // 0: not taken, 1: on the walk, 2: evaluated
        let mut state = vec![0u8; self.nodes.len()];
        let mut order = Vec::new();
        for d in defines {
            if state[d] != 0 {
                continue;
            }
            state[d] = 1;
            let mut stack = vec![(d, self.uses(d), 0usize)];
            while let Some((n, uses, i)) = stack.last_mut() {
                if let Some(&u) = uses.get(*i) {
                    *i += 1;
                    if state[u] == 0 {
                        state[u] = 1;
                        let next = self.uses(u);
                        stack.push((u, next, 0));
                    }
                } else {
                    let n = *n;
                    state[n] = 2;
                    order.push(self.define[n].expect("only defines are walked"));
                    stack.pop();
                }
            }
        }
        order
    }

    /// The defines a doc example evaluates before its first line: those its
    /// code mentions, `roots`, and everything they use, in the order the
    /// program evaluates them (`#example_define_order`).
    pub fn order_for<N: Into<Node> + Copy>(&self, roots: &[N]) -> Vec<ItemId> {
        let from: Vec<usize> = roots
            .iter()
            .filter_map(|r| self.index.get(&(*r).into()).copied())
            .collect();
        let mut needed = self.reach(&from, false);
        for &n in &from {
            needed[n] = true;
        }
        let wanted: HashSet<ItemId> = (0..self.nodes.len())
            .filter(|&n| needed[n])
            .filter_map(|n| self.define[n])
            .collect();
        self.order()
            .into_iter()
            .filter(|d| wanted.contains(d))
            .collect()
    }
}

/// The modules in the order they are taken: from the entry module, each
/// after the modules its mod forms import, in the order of the forms
/// (`#define_order_walk`). Imports have no cycles (`#import_cycles`); if
/// they do, that error is already reported, and a module on the walk is
/// not taken twice.
fn module_order(project: &Project, res: &Resolution) -> Vec<ModuleId> {
    let n = project.modules.len();
    let mut state = vec![0u8; n];
    let mut order = Vec::new();
    // the prelude first, as if prepended to the program (#prelude_module)
    let starts = res.prelude.map(|m| m.0 as usize).into_iter().chain(0..n);
    for start in starts {
        if state[start] != 0 {
            continue;
        }
        state[start] = 1;
        let mut stack = vec![(ModuleId(start as u32), 0usize)];
        while let Some(top) = stack.last_mut() {
            let (m, i) = *top;
            top.1 += 1;
            match res.modules[m.0 as usize].imports.get(i) {
                Some(&(target, _)) => {
                    if state[target.0 as usize] == 0 {
                        state[target.0 as usize] = 1;
                        stack.push((target, 0));
                    }
                }
                None => {
                    state[m.0 as usize] = 2;
                    order.push(m);
                    stack.pop();
                }
            }
        }
    }
    order
}
