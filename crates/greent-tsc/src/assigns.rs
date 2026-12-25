//! `Object.assign(this, { a, b: 1 });` in JavaScript as `this.a = a;
//! this.b = 1;`, which makes no object to copy from. The stores come before
//! the next values are computed, so only values that cannot see it are taken.

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// Whether the program has something of its own with the name `Object`.
#[derive(Default)]
struct Own(bool);

impl Visit for Own {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0 |= &*i.id.sym == "Object";
    }

    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0 |= &*c.ident.sym == "Object";
        c.visit_children_with(self);
    }

    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0 |= &*f.ident.sym == "Object";
        f.visit_children_with(self);
    }
}

/// Whether computing `e` runs no code that could look at an object.
fn blind(e: &ast::Expr) -> bool {
    use ast::BinaryOp::{EqEqEq, LogicalAnd, LogicalOr, NotEqEq, NullishCoalescing};
    match strip(e) {
        ast::Expr::Ident(_) | ast::Expr::Lit(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_) => true,
        ast::Expr::Bin(b) => matches!(b.op, LogicalAnd | LogicalOr | NullishCoalescing | EqEqEq | NotEqEq) && blind(&b.left) && blind(&b.right),
        ast::Expr::Unary(u) => match u.op {
            ast::UnaryOp::Bang | ast::UnaryOp::Void | ast::UnaryOp::TypeOf => blind(&u.arg),
            ast::UnaryOp::Minus => matches!(strip(&u.arg), ast::Expr::Lit(_)),
            _ => false,
        },
        ast::Expr::Cond(c) => blind(&c.test) && blind(&c.cons) && blind(&c.alt),
        ast::Expr::Array(a) => a.elems.iter().all(|x| x.as_ref().is_some_and(|x| x.spread.is_none() && blind(&x.expr))),
        ast::Expr::Object(o) => o.props.iter().all(|p| match p {
            ast::PropOrSpread::Prop(p) => match &**p {
                ast::Prop::Shorthand(_) => true,
                ast::Prop::KeyValue(k) => !matches!(k.key, ast::PropName::Computed(_)) && blind(&k.value),
                _ => false,
            },
            _ => false,
        }),
        ast::Expr::New(n) => {
            matches!(strip(&n.callee), ast::Expr::Ident(i) if matches!(&*i.sym, "Map" | "Set" | "WeakMap" | "WeakSet")) && n.args.as_ref().is_none_or(|a| a.is_empty())
        }
        _ => false,
    }
}

/// The stores that a statement `Object.assign(this, { ... })` stands for.
fn stores(s: &ast::Stmt) -> Option<Vec<ast::Stmt>> {
    let ast::Stmt::Expr(s) = s else { return None };
    let ast::Expr::Call(c) = strip(&s.expr) else { return None };
    let [this, from] = &c.args[..] else { return None };
    if !super::is_member(&c.callee, "Object", "assign") || this.spread.is_some() || from.spread.is_some() {
        return None;
    }
    let (ast::Expr::This(this), ast::Expr::Object(o)) = (strip(&this.expr), strip(&from.expr)) else { return None };
    let store = |p: &ast::PropOrSpread| {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let (name, value) = match &**p {
            ast::Prop::Shorthand(i) => (ast::IdentName::new(i.sym.clone(), i.span), ast::Expr::Ident(i.clone())),
            ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(k), value }) if blind(value) && &*k.sym != "__proto__" => (k.clone(), (**value).clone()),
            _ => return None,
        };
        let span = name.span;
        let to = ast::MemberExpr { span, obj: Box::new(ast::Expr::This(*this)), prop: ast::MemberProp::Ident(name) };
        let to = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
        let expr = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left: to, right: Box::new(value) });
        Some(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(expr) }))
    };
    o.props.iter().map(store).collect()
}

struct Assigns;

impl VisitMut for Assigns {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        all.visit_mut_children_with(self);
        if all.iter().any(|s| stores(s).is_some()) {
            *all = std::mem::take(all).into_iter().flat_map(|s| stores(&s).unwrap_or_else(|| vec![s])).collect();
        }
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let mut own = Own::default();
    files.iter().for_each(|f| f.visit_with(&mut own));
    if !own.0 {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Assigns));
    }
}
