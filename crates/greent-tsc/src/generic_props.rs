//! `const s = { list: <T>(x: T) => [x] }`: a field has one type, so a generic
//! function in an object that is only used as `s.list(...)` becomes the
//! function `s%list`.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::prop_name;

/// How the names of a file are used.
#[derive(Default)]
struct Uses {
    /// How often each is declared as a variable.
    times: HashMap<String, usize>,
    /// Those that are used in any way but `x.name`.
    values: HashSet<String>,
    /// `x.name` that is not called.
    read: HashSet<(String, String)>,
}

fn of(e: &ast::Expr) -> Option<(String, String)> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = e else { return None };
    let ast::Expr::Ident(o) = &**obj else { return None };
    Some((o.sym.to_string(), p.sym.to_string()))
}

impl Visit for Uses {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        *self.times.entry(b.id.sym.to_string()).or_default() += 1;
        b.type_ann.visit_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.values.insert(i.sym.to_string());
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        match of(&ast::Expr::Member(m.clone())) {
            Some(read) => _ = self.read.insert(read),
            None => m.visit_children_with(self),
        }
    }
    // `{ t: string }` and `(t: string) => void` as types use no `t`.
    fn visit_ts_property_signature(&mut self, p: &ast::TsPropertySignature) {
        if p.computed {
            p.key.visit_with(self);
        }
        p.type_ann.visit_with(self);
    }
    fn visit_ts_method_signature(&mut self, m: &ast::TsMethodSignature) {
        if m.computed {
            m.key.visit_with(self);
        }
        m.params.visit_with(self);
        m.type_ann.visit_with(self);
        m.type_params.visit_with(self);
    }
    // `typeof t.name` reads that one field.
    fn visit_ts_qualified_name(&mut self, q: &ast::TsQualifiedName) {
        match &q.left {
            ast::TsEntityName::Ident(o) => _ = self.read.insert((o.sym.to_string(), q.right.sym.to_string())),
            left => left.visit_with(self),
        }
    }
    fn visit_ts_fn_param(&mut self, p: &ast::TsFnParam) {
        match p {
            ast::TsFnParam::Ident(b) => b.type_ann.visit_with(self),
            p => p.visit_children_with(self),
        }
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if !matches!(&c.callee, ast::Callee::Expr(f) if of(f).is_some()) {
            c.callee.visit_with(self);
        }
        c.args.visit_with(self);
        c.type_args.visit_with(self);
    }
}

/// The generic function that a field is, as an arrow function.
fn generic(p: &ast::PropOrSpread) -> Option<(String, Box<ast::Expr>)> {
    let ast::PropOrSpread::Prop(p) = p else { return None };
    match &**p {
        ast::Prop::KeyValue(kv) => match super::strip(&kv.value) {
            ast::Expr::Arrow(a) if a.type_params.is_some() => Some((prop_name(&kv.key)?, kv.value.clone())),
            _ => None,
        },
        _ => None,
    }
}

struct Take<'u> {
    uses: &'u Uses,
    taken: HashSet<(String, String)>,
}

impl Take<'_> {
    /// Takes the functions out of the object that `d` declares.
    fn from(&mut self, v: &mut ast::VarDecl) -> Vec<ast::VarDecl> {
        let mut out = Vec::new();
        let ([d], ast::VarDeclKind::Const) = (&mut v.decls[..], v.kind) else { return out };
        let (ast::Pat::Ident(name), Some(init)) = (&d.name, &mut d.init) else { return out };
        let name = name.id.sym.to_string();
        let ast::Expr::Object(o) = &mut **init else { return out };
        if self.uses.values.contains(&name) || self.uses.times.get(&name) != Some(&1) {
            return out;
        }
        o.props.retain(|p| {
            let Some((prop, value)) = generic(p) else { return true };
            let key = (name.clone(), prop);
            if self.uses.read.contains(&key) {
                return true;
            }
            let span: Span = value.span();
            let to = ast::Pat::Ident(ast::Ident::new_no_ctxt(format!("{}%{}", key.0, key.1).into(), span).into());
            let d = ast::VarDeclarator { span, name: to, init: Some(value), definite: false };
            out.push(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() });
            self.taken.insert(key);
            false
        });
        out
    }
}

impl VisitMut for Take<'_> {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        let mut at = 0;
        while at < stmts.len() {
            if let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut stmts[at] {
                let new = self.from(v);
                let n = new.len();
                stmts.splice(at..at, new.into_iter().map(|v| ast::Stmt::Decl(ast::Decl::Var(Box::new(v)))));
                at += n;
            }
            at += 1;
        }
    }
    fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
        items.visit_mut_children_with(self);
        let mut at = 0;
        while at < items.len() {
            if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = &mut items[at] {
                let new = self.from(v);
                let n = new.len();
                items.splice(at..at, new.into_iter().map(|v| ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(Box::new(v))))));
                at += n;
            }
            at += 1;
        }
    }
}

/// Whether pattern `p` declares `name`.
fn declares(p: &ast::Pat, name: &str) -> bool {
    match p {
        ast::Pat::Ident(b) => *b.id.sym == *name,
        ast::Pat::Array(a) => a.elems.iter().flatten().any(|p| declares(p, name)),
        ast::Pat::Rest(r) => declares(&r.arg, name),
        ast::Pat::Assign(a) => declares(&a.left, name),
        ast::Pat::Object(o) => o.props.iter().any(|p| match p {
            ast::ObjectPatProp::KeyValue(kv) => declares(&kv.value, name),
            ast::ObjectPatProp::Assign(a) => *a.key.id.sym == *name,
            ast::ObjectPatProp::Rest(r) => declares(&r.arg, name),
        }),
        _ => false,
    }
}

fn declared(v: &ast::VarDecl, name: &str) -> bool {
    v.decls.iter().any(|d| declares(&d.name, name))
}

fn among(stmts: &[ast::Stmt], name: &str) -> bool {
    stmts.iter().any(|s| match s {
        ast::Stmt::Decl(ast::Decl::Var(v)) => declared(v, name),
        ast::Stmt::Decl(ast::Decl::Fn(f)) => *f.ident.sym == *name,
        ast::Stmt::Decl(ast::Decl::Class(c)) => *c.ident.sym == *name,
        _ => false,
    })
}

/// Whether there is a `var` with the name, outside of inner functions.
struct Hoisted<'n>(&'n str, bool);

impl Visit for Hoisted<'_> {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        self.1 |= v.kind == ast::VarDeclKind::Var && declared(v, self.0);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Gives the variable `name` of the file another name, which nothing in the
/// file hides.
struct Rename<'n> {
    name: &'n str,
    to: String,
}

impl Rename<'_> {
    fn new(&self, i: &ast::Ident) -> ast::Ident {
        ast::Ident::new_no_ctxt(self.to.as_str().into(), i.span)
    }
    fn hoisted(&self, body: &ast::FunctionBody) -> bool {
        let mut h = Hoisted(self.name, false);
        body.visit_with(&mut h);
        h.1
    }
    fn head(&self, h: &ast::ForHead) -> bool {
        matches!(h, ast::ForHead::VarDecl(v) if declared(v, self.name))
    }
}

impl VisitMut for Rename<'_> {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        if !f.params.iter().any(|p| declares(&p.pat, self.name)) && !f.body.as_ref().is_some_and(|b| self.hoisted(b) || among(&b.stmts, self.name)) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let inside = matches!(&*f.body, ast::ArrowFunctionBody::FunctionBody(b) if self.hoisted(b) || among(&b.stmts, self.name));
        if !f.params.iter().any(|p| declares(p, self.name)) && !inside {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        if !among(&b.stmts, self.name) {
            b.visit_mut_children_with(self);
        }
    }
    fn visit_mut_switch_stmt(&mut self, s: &mut ast::SwitchStmt) {
        s.discriminant.visit_mut_with(self);
        if !s.cases.iter().any(|c| among(&c.cons, self.name)) {
            s.cases.visit_mut_with(self);
        }
    }
    fn visit_mut_for_stmt(&mut self, f: &mut ast::ForStmt) {
        if !matches!(&f.init, Some(ast::VarDeclOrExpr::VarDecl(v)) if declared(v, self.name)) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        if !self.head(&f.left) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        if !self.head(&f.left) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        if !c.param.as_ref().is_some_and(|p| declares(p, self.name)) {
            c.visit_mut_children_with(self);
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Ident(i) if *i.sym == *self.name => *i = self.new(i),
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        match p {
            ast::Prop::Shorthand(i) if *i.sym == *self.name => {
                let (key, value) = (ast::PropName::Ident(i.clone().into()), Box::new(ast::Expr::Ident(self.new(i))));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value });
            }
            p => p.visit_mut_children_with(self),
        }
    }
    fn visit_mut_ts_type_query(&mut self, q: &mut ast::TsTypeQuery) {
        fn first(e: &mut ast::TsEntityName) -> &mut ast::Ident {
            match e {
                ast::TsEntityName::Ident(i) => i,
                ast::TsEntityName::TsQualifiedName(q) => first(&mut q.left),
            }
        }
        if let ast::TsTypeQueryExpr::TsEntityName(e) = &mut q.expr_name {
            let i = first(e);
            if *i.sym == *self.name {
                *i = self.new(i);
            }
        }
        q.type_args.visit_mut_with(self);
    }
    // The keys of types.
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        if p.computed {
            p.key.visit_mut_with(self);
        }
        p.type_ann.visit_mut_with(self);
    }
    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        if m.computed {
            m.key.visit_mut_with(self);
        }
        m.params.visit_mut_with(self);
        m.type_ann.visit_mut_with(self);
        m.type_params.visit_mut_with(self);
    }
}

/// Gives tables with generic functions whose names are also those of other
/// variables, as in `const t = { list: <T>(x: T) => [x] }` next to a `t` in a
/// function, names of their own.
fn apart(m: &mut ast::Module, uses: &Uses) -> bool {
    let table = |i: &ast::ModuleItem| {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { return None };
        let ([d], ast::VarDeclKind::Const) = (&v.decls[..], v.kind) else { return None };
        let (ast::Pat::Ident(n), Some(ast::Expr::Object(o))) = (&d.name, d.init.as_deref()) else { return None };
        o.props.iter().any(|p| generic(p).is_some()).then(|| n.id.sym.to_string())
    };
    let hidden = |n: &String| uses.times.get(n).is_some_and(|t| *t > 1);
    let names: Vec<String> = m.body.iter().filter_map(table).filter(hidden).collect();
    let exports = m.body.iter().any(|i| matches!(i, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportNamed(e)) if e.src.is_none()));
    if names.is_empty() || exports {
        return false;
    }
    for name in &names {
        let mut rename = Rename { name, to: format!("{name}%table") };
        for i in &mut m.body {
            if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i {
                for d in &mut v.decls {
                    if let ast::Pat::Ident(b) = &mut d.name {
                        if *b.id.sym == **name {
                            b.id = rename.new(&b.id);
                        }
                    }
                }
            }
            i.visit_mut_with(&mut rename);
        }
    }
    true
}

struct Call(HashSet<(String, String)>);

impl VisitMut for Call {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &mut c.callee else { return };
        if let Some(key) = of(f).filter(|k| self.0.contains(k)) {
            **f = ast::Expr::Ident(ast::Ident::new_no_ctxt(format!("{}%{}", key.0, key.1).into(), f.span()));
        }
    }
}

pub(super) fn lift(m: &mut ast::Module) {
    let mut uses = Uses::default();
    m.visit_with(&mut uses);
    if apart(m, &uses) {
        uses = Uses::default();
        m.visit_with(&mut uses);
    }
    let mut take = Take { uses: &uses, taken: HashSet::new() };
    m.visit_mut_with(&mut take);
    if !take.taken.is_empty() {
        m.visit_mut_with(&mut Call(take.taken));
    }
}
