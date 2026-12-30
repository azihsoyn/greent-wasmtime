//! `f.apply(x, args)` in JavaScript, where `args` can be `undefined` or
//! `null`: then `f` gets no arguments. It becomes `f.apply(x, args ?? [])`,
//! before anything looks at the calls. Not done where the name is always a
//! list, or if the program has a method `apply` of its own that takes two.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{objects::prop_name, strip};

fn makes(p: &ast::MemberProp) -> bool {
    matches!(p, ast::MemberProp::Ident(p) if super::fresh_lists::MAKES.contains(&&*p.sym))
}

/// Whether `e` is always a list.
fn list(e: &ast::Expr) -> bool {
    let array = |e: &ast::Expr| matches!(e, ast::Expr::Ident(i) if &*i.sym == "Array");
    match strip(e) {
        ast::Expr::Array(_) => true,
        ast::Expr::Ident(i) => &*i.sym == "arguments",
        ast::Expr::New(n) => array(&n.callee),
        ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) => match &**f {
            ast::Expr::Member(m) if makes(&m.prop) => true,
            // `Array.from(x)`, `[].slice.call(arguments, 1)`
            ast::Expr::Member(m) => array(&m.obj) || matches!(&*m.obj, ast::Expr::Member(g) if makes(&g.prop)),
            f => array(f),
        },
        _ => false,
    }
}

/// The names that hold something else, or nothing yet, somewhere.
#[derive(Default)]
struct Names {
    lists: HashSet<String>,
    others: HashSet<String>,
    /// Whether the program has an `apply(x, y)`.
    own: bool,
    /// Whether what is visited may not run.
    maybe: bool,
}

impl Names {
    fn inside<N: VisitWith<Names> + ?Sized>(&mut self, n: &N, maybe: bool) {
        let before = std::mem::replace(&mut self.maybe, maybe);
        n.visit_children_with(self);
        self.maybe = before;
    }
    fn method(&mut self, name: Option<&str>, params: Option<usize>) {
        self.own |= name == Some("apply") && params.is_none_or(|n| n < 3);
    }
}

fn params(e: &ast::Expr) -> Option<usize> {
    match strip(e) {
        ast::Expr::Fn(f) => Some(f.function.params.len()),
        ast::Expr::Arrow(a) => Some(a.params.len()),
        _ => None,
    }
}

impl Visit for Names {
    fn visit_pat(&mut self, p: &ast::Pat) {
        match p {
            ast::Pat::Ident(b) => {
                self.others.insert(b.id.sym.to_string());
            }
            ast::Pat::Rest(r) => match &*r.arg {
                ast::Pat::Ident(b) => {
                    self.lists.insert(b.id.sym.to_string());
                }
                p => p.visit_with(self),
            },
            p => p.visit_children_with(self),
        }
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.others.insert(p.key.id.sym.to_string());
        p.visit_children_with(self);
    }
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            match (&d.name, &d.init) {
                (ast::Pat::Ident(b), Some(init)) if list(init) && !(self.maybe && v.kind == ast::VarDeclKind::Var) => {
                    self.lists.insert(b.id.sym.to_string());
                }
                (p, _) => p.visit_with(self),
            }
            d.init.visit_with(self);
        }
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(b)) => {
                if a.op != ast::AssignOp::Assign || !list(&a.right) {
                    self.others.insert(b.id.sym.to_string());
                }
            }
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => {
                if let ast::MemberProp::Ident(p) = &m.prop {
                    self.method(Some(&p.sym), params(&a.right));
                }
                a.left.visit_with(self);
            }
            to => to.visit_with(self),
        }
        a.right.visit_with(self);
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        self.method(prop_name(&m.key).as_deref(), Some(m.function.params.len()));
        m.visit_children_with(self);
    }
    fn visit_class_prop(&mut self, p: &ast::ClassProp) {
        self.method(prop_name(&p.key).as_deref(), p.value.as_deref().and_then(params));
        p.visit_children_with(self);
    }
    fn visit_method_prop(&mut self, m: &ast::MethodProp) {
        self.method(prop_name(&m.key).as_deref(), Some(m.function.params.len()));
        m.visit_children_with(self);
    }
    fn visit_key_value_prop(&mut self, p: &ast::KeyValueProp) {
        self.method(prop_name(&p.key).as_deref(), params(&p.value));
        p.visit_children_with(self);
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.inside(f, false);
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.inside(a, false);
    }
    fn visit_if_stmt(&mut self, s: &ast::IfStmt) {
        self.inside(s, true);
    }
    fn visit_switch_stmt(&mut self, s: &ast::SwitchStmt) {
        self.inside(s, true);
    }
    fn visit_try_stmt(&mut self, s: &ast::TryStmt) {
        self.inside(s, true);
    }
    fn visit_while_stmt(&mut self, s: &ast::WhileStmt) {
        self.inside(s, true);
    }
    fn visit_for_stmt(&mut self, s: &ast::ForStmt) {
        s.init.visit_with(self);
        s.test.visit_with(self);
        s.update.visit_with(self);
        self.inside(&s.body, true);
    }
    fn visit_for_in_stmt(&mut self, s: &ast::ForInStmt) {
        self.inside(s, true);
    }
    fn visit_for_of_stmt(&mut self, s: &ast::ForOfStmt) {
        self.inside(s, true);
    }
}

struct Lists(Names);

impl VisitMut for Lists {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &c.callee else { return };
        if !matches!(strip(f), ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "apply") {
            return;
        }
        let [this, given] = &mut c.args[..] else { return };
        if this.spread.is_some() || given.spread.is_some() || list(&given.expr) {
            return;
        }
        let maybe = match strip(&given.expr) {
            ast::Expr::Ident(i) => !self.0.lists.contains(&*i.sym) || self.0.others.contains(&*i.sym),
            _ => true,
        };
        if maybe {
            let span = c.span;
            let none = Box::new(ast::Expr::Array(ast::ArrayLit { span, elems: Vec::new() }));
            let either = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::NullishCoalescing, left: given.expr.clone(), right: none });
            given.expr = Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(either) }));
        }
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let mut own = false;
    let mut found: Vec<Names> = Vec::new();
    for f in files.iter() {
        let mut names = Names::default();
        f.visit_with(&mut names);
        own |= names.own;
        found.push(names);
    }
    if !own {
        files.iter_mut().zip(found).for_each(|(f, names)| f.visit_mut_with(&mut Lists(names)));
    }
}
