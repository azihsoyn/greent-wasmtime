//! `const api = { a() { ... api.b() ... }, b() { ... } }`: an object whose
//! methods use the variable that it is stored in, or a `new` whose arguments
//! do. The variable is declared first, and gets the type of what is stored in
//! it (`Compiler::evolving_type`). One with a type is split in `desugar.rs`.

use std::collections::HashSet;

use swc_common::DUMMY_SP;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// Looks for uses of a name in functions, but not in those that have a
/// variable of that name.
struct Later<'n> {
    name: &'n str,
    inside: bool,
    found: bool,
}

struct Binds<'n>(&'n str, bool);

impl Visit for Binds<'_> {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        self.1 |= *b.id.sym == *self.0;
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.1 |= *p.key.id.sym == *self.0;
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.1 |= *f.ident.sym == *self.0;
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.1 |= *c.ident.sym == *self.0;
    }
    // Those of other functions.
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
}

impl Later<'_> {
    fn function<N: for<'v> VisitWith<Binds<'v>> + VisitWith<Self>>(&mut self, f: &N) {
        let mut own = Binds(self.name, false);
        f.visit_children_with(&mut own);
        if !own.1 {
            let before = std::mem::replace(&mut self.inside, true);
            f.visit_children_with(self);
            self.inside = before;
        }
    }
}

impl Visit for Later<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.found |= self.inside && *i.sym == *self.name;
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.function(f);
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.function(f);
    }
    fn visit_getter_prop(&mut self, g: &ast::GetterProp) {
        self.function(g);
    }
    fn visit_setter_prop(&mut self, s: &ast::SetterProp) {
        self.function(s);
    }
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
}

/// Whether a function in `s` uses the variable `name` around it.
pub(super) fn used_inside(s: &ast::Stmt, name: &str) -> bool {
    let mut later = Later { name, inside: false, found: false };
    s.visit_with(&mut later);
    later.found
}

/// The object in `{ f: (x: A) => ... } satisfies T`, if `T` tells nothing
/// about it that it does not say itself.
fn satisfied(e: &ast::Expr) -> Option<&ast::Expr> {
    fn typed(p: &ast::Pat) -> bool {
        match p {
            ast::Pat::Ident(b) => b.type_ann.is_some(),
            ast::Pat::Array(a) => a.type_ann.is_some(),
            ast::Pat::Object(o) => o.type_ann.is_some(),
            ast::Pat::Rest(r) => r.type_ann.is_some(),
            ast::Pat::Assign(a) => typed(&a.left),
            _ => false,
        }
    }
    fn says(e: &ast::Expr) -> bool {
        match super::strip(e) {
            ast::Expr::Arrow(a) => a.params.iter().all(typed),
            ast::Expr::Fn(f) => f.function.params.iter().all(|p| typed(&p.pat)),
            ast::Expr::Lit(l) => !matches!(l, ast::Lit::Null(_)),
            ast::Expr::Object(o) => o.props.iter().all(|p| match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::KeyValue(kv) => says(&kv.value),
                    ast::Prop::Method(m) => m.function.params.iter().all(|p| typed(&p.pat)),
                    _ => false,
                },
                _ => false,
            }),
            _ => false,
        }
    }
    let ast::Expr::TsSatisfies(s) = e else { return None };
    Some(super::strip(&s.expr)).filter(|o| o.is_object() && says(o))
}

/// `{ add: (a, b) => a + b } satisfies Record<string, Op>`: each function gets
/// the types of its parameters from `Record<string, Op>["add"]`, so that the
/// object has a type of its own.
pub(super) struct Satisfied;

impl VisitMut for Satisfied {
    fn visit_mut_ts_satisfies_expr(&mut self, s: &mut ast::TsSatisfiesExpr) {
        s.visit_mut_children_with(self);
        let mut e = &mut *s.expr;
        while let ast::Expr::Paren(ast::ParenExpr { expr, .. }) | ast::Expr::TsConstAssertion(ast::TsConstAssertion { expr, .. }) = e {
            e = expr;
        }
        let ast::Expr::Object(o) = e else { return };
        for p in &mut o.props {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            let ast::Prop::KeyValue(kv) = &mut **p else { continue };
            let Some(name) = super::objects::prop_name(&kv.key) else { continue };
            let untyped = |p: &ast::Pat| matches!(p, ast::Pat::Ident(b) if b.type_ann.is_none());
            if !matches!(super::strip(&kv.value), ast::Expr::Arrow(a) if a.params.iter().any(untyped)) {
                continue;
            }
            let span = s.span;
            let lit = ast::TsLit::Str(ast::Str { span, value: name.into(), raw: None });
            let index_type = Box::new(ast::TsType::TsLitType(ast::TsLitType { span, lit }));
            let type_ann = Box::new(ast::TsType::TsIndexedAccessType(ast::TsIndexedAccessType { span, readonly: false, obj_type: s.type_ann.clone(), index_type }));
            let expr = std::mem::replace(&mut kv.value, Box::new(ast::Expr::Invalid(ast::Invalid { span })));
            kv.value = Box::new(ast::Expr::TsSatisfies(ast::TsSatisfiesExpr { span, expr, type_ann }));
        }
    }
}

/// Whether `e` is a `new Sub((v) => ... sub.stop() ...)`, where the arguments
/// say what the type arguments are.
fn made(e: &ast::Expr, open: &HashSet<String>) -> bool {
    matches!(e, ast::Expr::New(n) if n.type_args.is_none() && n.callee.as_ident().is_some_and(|c| open.contains(&*c.sym)))
}

/// Classes that have type parameters, or may have, as they are of other files.
fn open(m: &ast::Module) -> HashSet<String> {
    let mut names = HashSet::new();
    for i in &m.body {
        let decl = match i {
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) if !i.src.value.to_string_lossy().starts_with("node:") => {
                names.extend(i.specifiers.iter().filter_map(|s| s.as_named()).map(|s| s.local.sym.to_string()));
                continue;
            }
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &e.decl,
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
            _ => continue,
        };
        if let Some(c) = decl.as_class().filter(|c| c.class.type_params.is_some()) {
            names.insert(c.ident.sym.to_string());
        }
    }
    names
}

/// The statement that stores the object, if `v` is to be split.
fn split(v: &mut ast::VarDecl, open: &HashSet<String>) -> Option<ast::Stmt> {
    let [d] = v.decls.as_mut_slice() else { return None };
    let ast::Pat::Ident(b) = &d.name else { return None };
    if v.kind != ast::VarDeclKind::Const || b.type_ann.is_some() || !d.init.as_deref().is_some_and(|e| e.is_object() || satisfied(e).is_some() || made(e, open)) {
        return None;
    }
    let mut later = Later { name: &b.id.sym, inside: false, found: false };
    d.init.visit_with(&mut later);
    if !later.found {
        return None;
    }
    let (left, right) = (ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(b.id.clone().into())), d.init.take()?);
    let right = satisfied(&right).cloned().map_or(right, Box::new);
    d.definite = true;
    v.kind = ast::VarDeclKind::Let;
    let set = ast::Expr::Assign(ast::AssignExpr { span: d.span, op: ast::AssignOp::Assign, left, right });
    Some(ast::Stmt::Expr(ast::ExprStmt { span: DUMMY_SP, expr: Box::new(set) }))
}

/// With the names that `open` gives.
struct OwnName(HashSet<String>);

pub(super) fn rewrite(m: &mut ast::Module) {
    let names = open(m);
    m.visit_mut_with(&mut OwnName(names));
}

impl VisitMut for OwnName {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        for i in (0..stmts.len()).rev() {
            let set = match &mut stmts[i] {
                ast::Stmt::Decl(ast::Decl::Var(v)) => split(v, &self.0),
                _ => None,
            };
            stmts.splice(i + 1..i + 1, set);
        }
        stmts.visit_mut_children_with(self);
    }
    fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
        for i in (0..items.len()).rev() {
            let set = match &mut items[i] {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) => split(v, &self.0),
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Var(v), .. })) => split(v, &self.0),
                _ => None,
            };
            items.splice(i + 1..i + 1, set.map(ast::ModuleItem::Stmt));
        }
        items.visit_mut_children_with(self);
    }
}
