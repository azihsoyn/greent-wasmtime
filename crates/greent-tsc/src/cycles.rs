//! Type aliases that name themselves.
//!
//! `type E = { k: "num"; v: number } | { k: "neg"; e: E }`: each object type
//! in it becomes an interface, which can name any type, and `E` is a union
//! of the interfaces. What names itself without an object type in between, as
//! `type Json = string | Json[]` does, is `unknown` there.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The types that a type names.
#[derive(Default)]
struct Named(HashSet<String>);

impl Visit for Named {
    fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
        if let ast::TsEntityName::Ident(i) = &r.type_name {
            self.0.insert(i.sym.to_string());
        }
        r.visit_children_with(self);
    }
}

/// Whether `from` leads to `to`.
fn leads(names: &HashMap<String, HashSet<String>>, from: &str, to: &str) -> bool {
    let (mut seen, mut todo) = (HashSet::new(), vec![from]);
    while let Some(n) = todo.pop() {
        for next in names.get(n).into_iter().flatten() {
            if next == to {
                return true;
            }
            if seen.insert(next) {
                todo.push(next);
            }
        }
    }
    false
}

/// Makes an interface of each object type.
struct Lift<'a> {
    alias: &'a ast::TsTypeAliasDecl,
    made: Vec<ast::TsInterfaceDecl>,
}

impl VisitMut for Lift<'_> {
    fn visit_mut_ts_conditional_type(&mut self, c: &mut ast::TsConditionalType) {
        c.check_type.visit_mut_with(self);
        c.true_type.visit_mut_with(self);
        c.false_type.visit_mut_with(self);
    }

    fn visit_mut_ts_type_ref(&mut self, r: &mut ast::TsTypeRef) {
        // The second type of these is no type of a value: it says which
        // members are meant.
        let picks = matches!(&r.type_name, ast::TsEntityName::Ident(i) if matches!(&*i.sym, "Extract" | "Exclude"));
        match &mut r.type_params {
            Some(p) if picks => p.params.iter_mut().take(1).for_each(|t| t.visit_mut_with(self)),
            p => p.visit_mut_with(self),
        }
    }

    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        let ast::TsType::TsTypeLit(l) = t else { return t.visit_mut_children_with(self) };
        if super::records::index_and_others(&l.members).is_some() {
            return t.visit_mut_children_with(self);
        }
        let (span, params) = (l.span, &self.alias.type_params);
        let id = ast::Ident::new_no_ctxt(format!("{}%{}", self.alias.id.sym, self.made.len()).into(), span);
        self.made.push(ast::TsInterfaceDecl {
            span,
            id: id.clone(),
            declare: false,
            type_params: params.clone(),
            extends: Vec::new(),
            body: ast::TsInterfaceBody { span, body: std::mem::take(&mut l.members) },
        });
        let args = params.as_ref().map(|p| {
            let name = |p: &ast::TsTypeParam| ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(p.name.clone()), type_params: None };
            let params = p.params.iter().map(|p| Box::new(ast::TsType::TsTypeRef(name(p)))).collect();
            Box::new(ast::TsTypeParamInstantiation { span, params })
        });
        *t = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(id), type_params: args });
    }
}

/// Makes `unknown` of the names that lead back to `alias`, inside of arrays,
/// tuples, records, functions and type arguments.
struct Cut<'a> {
    alias: &'a str,
    names: &'a HashMap<String, HashSet<String>>,
    inside: bool,
}

impl VisitMut for Cut<'_> {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        if let ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(i), .. }) = t {
            if self.inside && (*i.sym == *self.alias || leads(self.names, &i.sym, self.alias)) {
                *t = ast::TsType::TsKeywordType(ast::TsKeywordType { span: *span, kind: ast::TsKeywordTypeKind::TsUnknownKeyword });
                return;
            }
        }
        let before = self.inside;
        self.inside |= matches!(t, ast::TsType::TsFnOrConstructorType(_) | ast::TsType::TsArrayType(_) | ast::TsType::TsTupleType(_) | ast::TsType::TsTypeLit(_) | ast::TsType::TsTypeRef(_));
        // The elements of `B` in `[A, ...B]` are the tuple's own: it ends where
        // a condition says so.
        self.inside &= !matches!(t, ast::TsType::TsRestType(_));
        t.visit_mut_children_with(self);
        self.inside = before;
    }
}

fn alias(item: &mut ast::ModuleItem) -> Option<&mut ast::TsTypeAliasDecl> {
    match item {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsTypeAlias(t))) => Some(t),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::TsTypeAlias(t), .. })) => Some(t),
        _ => None,
    }
}

/// `C<T>["f"]` in `C`, as the alias `C%f<T>`, where `f` is a field with a type.
struct Fields<'a> {
    of: &'a str,
    typed: HashSet<String>,
    used: HashSet<String>,
}

impl VisitMut for Fields<'_> {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let ast::TsType::TsIndexedAccessType(a) = &*t else { return };
        let (ast::TsType::TsTypeRef(r), ast::TsType::TsLitType(l)) = (super::strip_ts(&a.obj_type), super::strip_ts(&a.index_type)) else { return };
        let (ast::TsEntityName::Ident(of), ast::TsLit::Str(f)) = (&r.type_name, &l.lit) else { return };
        let name = f.value.to_string_lossy().into_owned();
        if *of.sym != *self.of || !self.typed.contains(&name) {
            return;
        }
        let id = ast::Ident::new_no_ctxt(format!("{}%{name}", self.of).into(), of.span);
        self.used.insert(name);
        *t = ast::TsType::TsTypeRef(ast::TsTypeRef { span: a.span, type_name: ast::TsEntityName::Ident(id), type_params: r.type_params.clone() });
    }
}

/// Makes an alias of the type of each field that the types in its own class
/// or interface name, as they can be part of themselves.
fn fields(m: &mut ast::Module) {
    /// The types of the fields, by name.
    fn typed(d: &mut ast::Decl) -> Vec<(String, &mut Box<ast::TsTypeAnn>)> {
        match d {
            ast::Decl::Class(c) => c
                .class
                .body
                .iter_mut()
                .filter_map(|f| if let ast::ClassMember::ClassProp(p) = f { Some((super::objects::prop_name(&p.key)?, p.type_ann.as_mut()?)) } else { None })
                .collect(),
            ast::Decl::TsInterface(t) => t
                .body
                .body
                .iter_mut()
                .filter_map(|f| match f {
                    ast::TsTypeElement::TsPropertySignature(p) => Some((p.key.as_ident()?.sym.to_string(), p.type_ann.as_mut()?)),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }
    let mut made = Vec::new();
    for i in &mut m.body {
        let d = match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &mut e.decl,
            _ => continue,
        };
        let (of, params) = match &*d {
            ast::Decl::Class(c) => (c.ident.clone(), c.class.type_params.clone()),
            ast::Decl::TsInterface(t) => (t.id.clone(), t.type_params.clone()),
            _ => continue,
        };
        let names = typed(d).into_iter().map(|f| f.0).collect();
        let mut all = Fields { of: &of.sym, typed: names, used: HashSet::new() };
        d.visit_mut_with(&mut all);
        let used = all.used;
        for (name, ann) in typed(d).into_iter().filter(|f| used.contains(&f.0)) {
            let span = ann.span;
            let id = ast::Ident::new_no_ctxt(format!("{}%{name}", of.sym).into(), span);
            let args = params.as_ref().map(|p| {
                let name = |p: &ast::TsTypeParam| ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(p.name.clone()), type_params: None };
                let params = p.params.iter().map(|p| Box::new(ast::TsType::TsTypeRef(name(p)))).collect();
                Box::new(ast::TsTypeParamInstantiation { span, params })
            });
            let named = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(id.clone()), type_params: args });
            let type_ann = std::mem::replace(&mut ann.type_ann, Box::new(named));
            made.push(ast::TsTypeAliasDecl { span, declare: false, id, type_params: params.clone(), type_ann });
        }
    }
    m.body.extend(made.into_iter().map(|a| ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsTypeAlias(Box::new(a))))));
}

/// The members of generic interfaces and object types, by the type's name and
/// their own, with the type parameters. A name that is declared twice has none.
#[derive(Default)]
struct Generic(HashMap<String, Option<(Box<ast::TsTypeParamDecl>, HashMap<String, ast::TsType>)>>);

impl Generic {
    fn add(&mut self, name: &ast::Ident, params: Option<&Box<ast::TsTypeParamDecl>>, members: &[ast::TsTypeElement]) {
        let member = |m: &ast::TsTypeElement| match m {
            ast::TsTypeElement::TsPropertySignature(p) if !p.optional => Some((p.key.as_ident()?.sym.to_string(), (*p.type_ann.as_ref()?.type_ann).clone())),
            ast::TsTypeElement::TsMethodSignature(m) if !m.optional => {
                let f = ast::TsFnType { span: m.span, params: m.params.clone(), type_params: m.type_params.clone(), type_ann: m.type_ann.clone()? };
                Some((m.key.as_ident()?.sym.to_string(), ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f))))
            }
            _ => None,
        };
        let mut all = HashMap::new();
        let mut twice = HashSet::new();
        for (name, t) in members.iter().filter_map(member) {
            if all.insert(name.clone(), t).is_some() {
                twice.insert(name);
            }
        }
        all.retain(|name, _| !twice.contains(name));
        let new = params.map(|p| (p.clone(), all));
        self.0.entry(name.sym.to_string()).and_modify(|d| *d = None).or_insert(new);
    }
}

impl Visit for Generic {
    fn visit_ts_interface_decl(&mut self, t: &ast::TsInterfaceDecl) {
        self.add(&t.id, t.type_params.as_ref(), &t.body.body);
    }

    fn visit_ts_type_alias_decl(&mut self, t: &ast::TsTypeAliasDecl) {
        let members = if let ast::TsType::TsTypeLit(l) = super::strip_ts(&t.type_ann) { &l.members[..] } else { &[] };
        self.add(&t.id, t.type_params.as_ref(), members);
    }

    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.insert(c.ident.sym.to_string(), None);
        c.visit_children_with(self);
    }
}

/// `Task<T>["run"]` outside of `Task`, as the alias `Task%run<T>`: what a call
/// says of `T` can be read from it.
struct Members {
    of: Generic,
    made: BTreeMap<String, ast::TsTypeAliasDecl>,
}

impl VisitMut for Members {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let ast::TsType::TsIndexedAccessType(a) = &*t else { return };
        let (ast::TsType::TsTypeRef(r), ast::TsType::TsLitType(l)) = (super::strip_ts(&a.obj_type), super::strip_ts(&a.index_type)) else { return };
        let (ast::TsEntityName::Ident(of), ast::TsLit::Str(f), Some(_)) = (&r.type_name, &l.lit, &r.type_params) else { return };
        let Some(Some((params, members))) = self.of.0.get(&*of.sym) else { return };
        let Some(member) = members.get(&*f.value.to_string_lossy()) else { return };
        let span = a.span;
        let id = ast::Ident::new_no_ctxt(format!("{}%{}", of.sym, f.value.to_string_lossy()).into(), of.span);
        self.made.entry(id.sym.to_string()).or_insert_with(|| ast::TsTypeAliasDecl { span, declare: false, id: id.clone(), type_params: Some(params.clone()), type_ann: Box::new(member.clone()) });
        *t = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(id), type_params: r.type_params.clone() });
    }
}

fn members(m: &mut ast::Module) {
    let mut of = Generic::default();
    m.visit_with(&mut of);
    of.0.retain(|_, d| d.is_some());
    if of.0.is_empty() {
        return;
    }
    let mut all = Members { of, made: BTreeMap::new() };
    m.visit_mut_with(&mut all);
    // `fields` may have made it.
    for t in m.body.iter_mut().filter_map(alias) {
        all.made.remove(&*t.id.sym);
    }
    m.body.extend(all.made.into_values().map(|a| ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsTypeAlias(Box::new(a))))));
}

/// Rewrites the type aliases of a file that name themselves.
pub(super) fn rewrite(m: &mut ast::Module) {
    fields(m);
    members(m);
    let mut names: HashMap<String, HashSet<String>> = HashMap::new();
    let used = |t: &ast::TsTypeAliasDecl| {
        let mut n = Named::default();
        t.type_ann.visit_with(&mut n);
        n.0
    };
    for t in m.body.iter_mut().filter_map(alias) {
        names.insert(t.id.sym.to_string(), used(t));
    }
    let own: Vec<String> = names.keys().filter(|n| leads(&names, n, n)).cloned().collect();
    if own.is_empty() {
        return;
    }
    let mut made = Vec::new();
    for t in m.body.iter_mut().filter_map(alias).filter(|t| own.iter().any(|o| *o == *t.id.sym)) {
        // `type L = { next: L | null }` declares an object type already.
        if !matches!(super::strip_ts(&t.type_ann), ast::TsType::TsTypeLit(_)) {
            let from = t.clone();
            let mut lift = Lift { alias: &from, made: Vec::new() };
            t.type_ann.visit_mut_with(&mut lift);
            made.append(&mut lift.made);
        }
        names.insert(t.id.sym.to_string(), used(t));
    }
    let mut cut = HashSet::new();
    for t in m.body.iter_mut().filter_map(alias) {
        let name = t.id.sym.to_string();
        let object = matches!(super::strip_ts(&t.type_ann), ast::TsType::TsTypeLit(l) if super::records::index_and_others(&l.members).is_none());
        if !object && leads(&names, &name, &name) {
            cut.insert(name.clone());
            t.type_ann.visit_mut_with(&mut Cut { alias: &name, names: &names, inside: false });
            names.insert(name, used(t));
        }
    }
    m.body.extend(made.into_iter().map(|i| ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsInterface(Box::new(i))))));
    if !cut.is_empty() {
        SEEN.set(true);
        m.visit_mut_with(&mut Outside { cut: &cut, on: EVERYWHERE.get(), inside: false });
    }
}

thread_local! {
    /// Whether `Json[]` is an `unknown[]` outside of `type Json = .. | Json[]`
    /// too. It is one inside, and the two are not the same type. As values of
    /// the type `Json` can be tested for more than `unknown` ones, this is for
    /// programs that do not compile otherwise.
    static EVERYWHERE: Cell<bool> = const { Cell::new(false) };
    /// Whether there was such an alias.
    static SEEN: Cell<bool> = const { Cell::new(false) };
}

/// Sets whether the next files take `Json[]` as `unknown[]` everywhere, and
/// gives whether that made a difference for the last ones.
pub(super) fn everywhere(on: bool) -> bool {
    EVERYWHERE.set(on);
    SEEN.replace(false)
}

/// `Cut` for types that are not in an alias: those of `x is Json[]`, which are
/// compared with the members of `Json`, and all if `on`.
struct Outside<'a> {
    cut: &'a HashSet<String>,
    on: bool,
    inside: bool,
}

impl VisitMut for Outside<'_> {
    fn visit_mut_ts_type_predicate(&mut self, p: &mut ast::TsTypePredicate) {
        let before = std::mem::replace(&mut self.on, true);
        p.visit_mut_children_with(self);
        self.on = before;
    }

    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        if let ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(i), type_params: None }) = t {
            if self.on && self.inside && self.cut.contains(&*i.sym) {
                *t = ast::TsType::TsKeywordType(ast::TsKeywordType { span: *span, kind: ast::TsKeywordTypeKind::TsUnknownKeyword });
            }
            return;
        }
        let inside = match t {
            ast::TsType::TsArrayType(_) | ast::TsType::TsTupleType(_) => true,
            ast::TsType::TsTypeLit(l) => super::records::index_and_others(&l.members).is_some(),
            ast::TsType::TsTypeRef(r) => matches!(&r.type_name, ast::TsEntityName::Ident(i) if matches!(&*i.sym, "Array" | "ReadonlyArray" | "Record")),
            ast::TsType::TsFnOrConstructorType(_) => false,
            _ => self.inside,
        };
        let before = std::mem::replace(&mut self.inside, inside);
        t.visit_mut_children_with(self);
        self.inside = before;
    }
}
