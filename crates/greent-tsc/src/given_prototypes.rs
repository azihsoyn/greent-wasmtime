//! `N.prototype.x = v;` right after `class N extends Base { ... }` in a
//! function of JavaScript, where the parent can be known only when the
//! program runs (`bases.rs`): the class gets the value itself, so that each
//! copy of it has one.
//!
//! ```js
//! class N extends Base { ... }
//! N.prototype.code = code; // class N extends Base { ... get code() { return code; } }
//! ```

use std::collections::HashSet;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{prototypes::prototype, strip};

/// The properties that the file stores in objects that are no prototypes.
#[derive(Default)]
struct Stored(HashSet<String>);

impl Visit for Stored {
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            if let (None, ast::MemberProp::Ident(p)) = (prototype(&m.obj), &m.prop) {
                self.0.insert(p.sym.to_string());
            }
        }
        t.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) = strip(&u.arg) {
            self.0.insert(p.sym.to_string());
        }
        u.visit_children_with(self);
    }
}

/// The functions in whose prototypes something stores by a name that is only
/// known later, and those with other stores there.
#[derive(Default)]
struct ByKey {
    found: HashSet<String>,
    others: HashSet<String>,
}

impl Visit for ByKey {
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            let to = ast::Expr::Member(m.clone());
            match (prototype(&m.obj), &m.prop) {
                (Some(p), ast::MemberProp::Computed(k)) if !strip(&k.expr).is_lit() => _ = self.found.insert(p.to_string()),
                (Some(p), _) => _ = self.others.insert(p.to_string()),
                _ => self.others.extend(prototype(&to).map(str::to_string)),
            }
        }
        t.visit_children_with(self);
    }
}

/// `M.prototype[k] = f` says that function `M` is a class, as
/// `M.prototype.constructor = M` does, which comes after it.
struct Classes(ByKey);

impl Classes {
    fn says(&self, name: &str, span: swc_common::Span) -> Option<ast::Stmt> {
        if !self.0.found.contains(name) || self.0.others.contains(name) {
            return None;
        }
        let member = |obj: ast::Expr, name: &str| ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
        let c = super::records::ident(name, span);
        let to = member(ast::Expr::Member(member(c.clone(), "prototype")), "constructor");
        let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)), right: Box::new(c) };
        Some(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(set)) }))
    }
}

fn function(s: &ast::Stmt) -> Option<(&str, swc_common::Span)> {
    match s {
        ast::Stmt::Decl(ast::Decl::Fn(f)) => Some((&f.ident.sym, f.ident.span)),
        _ => None,
    }
}

impl VisitMut for Classes {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        let mut at = 0;
        while at < stmts.len() {
            let says = function(&stmts[at]).and_then(|(name, span)| self.says(name, span));
            at += 1;
            if let Some(s) = says {
                stmts.insert(at, s);
                at += 1;
            }
        }
    }
    fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
        items.visit_mut_children_with(self);
        let mut at = 0;
        while at < items.len() {
            let says = items[at].as_stmt().and_then(function).and_then(|(name, span)| self.says(name, span));
            at += 1;
            if let Some(s) = says {
                items.insert(at, ast::ModuleItem::Stmt(s));
                at += 1;
            }
        }
    }
}

pub(super) fn rewrite(module: &mut ast::Module) {
    let mut by_key = ByKey::default();
    module.visit_with(&mut by_key);
    if by_key.found.iter().any(|n| !by_key.others.contains(n)) {
        module.visit_mut_with(&mut Classes(by_key));
    }
    /// Whether a class that extends something gets such a value.
    #[derive(Default)]
    struct Any(bool);
    impl Visit for Any {
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            self.0 |= prototype(&m.obj).is_some();
            m.visit_children_with(self);
        }
    }
    let mut any = Any::default();
    module.visit_with(&mut any);
    if !any.0 {
        return;
    }
    let mut stored = Stored::default();
    module.visit_with(&mut stored);
    let assigned = super::captures::assigned(&*module);
    module.visit_mut_with(&mut Given { stored: stored.0, assigned, params: HashSet::new() });
}

struct Given {
    stored: HashSet<String>,
    assigned: HashSet<String>,
    /// The parameters of the function.
    params: HashSet<String>,
}

/// What the functions in a statement assign.
#[derive(Default)]
struct Later(HashSet<String>);

impl Visit for Later {
    fn visit_function(&mut self, f: &ast::Function) {
        self.0.extend(super::captures::assigned(f));
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.0.extend(super::captures::assigned(f));
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.0.extend(super::captures::assigned(c));
    }
}

/// The class that `s` declares as `name`, if it extends something.
fn class(s: &mut ast::Stmt) -> Option<(String, &mut ast::Class)> {
    match s {
        ast::Stmt::Decl(ast::Decl::Class(c)) => Some((c.ident.sym.to_string(), &mut *c.class)),
        ast::Stmt::Decl(ast::Decl::Var(v)) => {
            let [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(init), .. }] = &mut v.decls[..] else { return None };
            match &mut **init {
                ast::Expr::Class(c) => Some((i.id.sym.to_string(), &mut *c.class)),
                _ => None,
            }
        }
        _ => None,
    }
    .filter(|(_, c)| c.super_class.is_some())
}

impl Given {
    /// Whether `e` gives the same each time.
    fn stays(&self, e: &ast::Expr, settled: &HashSet<String>) -> bool {
        match strip(e) {
            ast::Expr::Lit(l) => !matches!(l, ast::Lit::Regex(_)),
            ast::Expr::Ident(i) => !self.assigned.contains(&*i.sym) || settled.contains(&*i.sym),
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => obj.is_ident() && self.stays(obj, settled) && !self.stored.contains(&*p.sym),
            _ => false,
        }
    }

    /// What `N.prototype.x = v;` adds to class `N`.
    fn member(&self, s: &ast::Stmt, n: &str, settled: &HashSet<String>) -> Option<ast::ClassMember> {
        let ast::Stmt::Expr(e) = s else { return None };
        let ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), right }) = strip(&e.expr) else { return None };
        let ast::MemberProp::Ident(x) = &m.prop else { return None };
        if prototype(&m.obj) != Some(n) || matches!(&*x.sym, "constructor" | "__proto__") || self.stored.contains(&*x.sym) {
            return None;
        }
        let (kind, function) = match strip(right) {
            ast::Expr::Fn(f) if f.ident.is_none() => (ast::MethodKind::Method, f.function.clone()),
            v if self.stays(v, settled) => {
                let span = v.span();
                let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(v.clone())) })], ..Default::default() };
                (ast::MethodKind::Getter, Box::new(ast::Function { span, body: Some(body), ..Default::default() }))
            }
            _ => return None,
        };
        Some(ast::ClassMember::Method(ast::ClassMethod { span: *span, key: ast::PropName::Ident(x.clone()), function, kind, ..Default::default() }))
    }
}

impl VisitMut for Given {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let params = std::mem::replace(&mut self.params, super::nested::heads(&f.params));
        f.visit_mut_children_with(self);
        self.params = params;
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let params = std::mem::replace(&mut self.params, super::nested::heads(&f.params));
        f.visit_mut_children_with(self);
        self.params = params;
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        b.visit_mut_children_with(self);
        let mut at = 0;
        while at < b.stmts.len() {
            at += 1;
            let Some((n, _)) = class(&mut b.stmts[at - 1]) else { continue };
            if b.stmts.get(at).and_then(|s| self.member(s, &n, &self.params)).is_none() {
                continue;
            }
            // The parameters that have their last value here:
            // `if (!Base) Base = Error;` came before.
            let mut later = Later(super::captures::assigned(&b.stmts[at - 1..]));
            b.stmts[..at - 1].iter().for_each(|s| s.visit_with(&mut later));
            let settled = self.params.difference(&later.0).cloned().collect();
            let found: Vec<ast::ClassMember> = b.stmts[at..].iter().map_while(|s| self.member(s, &n, &settled)).collect();
            let count = found.len();
            let (_, c) = class(&mut b.stmts[at - 1]).expect("it was there");
            // Nothing that the class has already, and nothing twice.
            let name = |m: &ast::ClassMember| match m {
                ast::ClassMember::Method(m) if !m.is_static => super::objects::prop_name(&m.key),
                ast::ClassMember::ClassProp(p) if !p.is_static => super::objects::prop_name(&p.key),
                _ => None,
            };
            let mut names: HashSet<String> = c.body.iter().filter_map(name).collect();
            if count == 0 || !found.iter().filter_map(name).all(|x| names.insert(x)) {
                continue;
            }
            c.body.extend(found);
            b.stmts.drain(at..at + count);
        }
    }
}
