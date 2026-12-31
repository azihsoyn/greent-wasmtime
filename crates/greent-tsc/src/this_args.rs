//! `xs.forEach(function (this: C, x) { this.add(x); }, c)`: what a method of
//! an array, `Map` or `Set` calls the function on.
//!
//! The function becomes an arrow function that names `c` itself:
//! `xs.forEach((x) => { c.add(x); })`. This is done where the argument is a
//! variable or `this`, and the file declares no such method of its own. For
//! `undefined`, and for an arrow function, the argument is left out.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The methods with such an argument.
const EACH: [&str; 10] = ["every", "filter", "find", "findIndex", "findLast", "findLastIndex", "flatMap", "forEach", "map", "some"];

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut own = Own(HashSet::new());
    m.visit_with(&mut own);
    m.visit_mut_with(&mut Calls(own.0, true));
}

/// Only `forEach.call(xs, f, c)`, in JavaScript: the rest is done at run time.
pub(super) fn borrowed(m: &mut ast::Module) {
    m.visit_mut_with(&mut Calls(HashSet::new(), false));
}

/// The methods that the file declares.
struct Own(HashSet<String>);

impl Own {
    fn add(&mut self, key: &ast::PropName) {
        if let ast::PropName::Ident(i) = key {
            self.0.insert(i.sym.to_string());
        }
    }
}

impl Visit for Own {
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        self.add(&m.key);
        m.visit_children_with(self);
    }
    fn visit_method_prop(&mut self, m: &ast::MethodProp) {
        self.add(&m.key);
        m.visit_children_with(self);
    }
    fn visit_ts_method_signature(&mut self, m: &ast::TsMethodSignature) {
        if let ast::Expr::Ident(i) = &*m.key {
            self.0.insert(i.sym.to_string());
        }
    }
}

/// Second, whether calls such as `xs.forEach(f, c)` are looked at, too.
struct Calls(HashSet<String>, bool);

impl VisitMut for Calls {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(callee) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(name), .. }) = &**callee else { return };
        // `Array.prototype.forEach.call(xs, f, c)`, and `forEach.call(xs, f, c)`
        // where `forEach` has that value.
        let called = &*name.sym == "call" && c.args.len() == 3 && c.args[0].spread.is_none() && of_arrays(callee);
        if !called && (!self.1 || !EACH.contains(&&*name.sym) || self.0.contains(&*name.sym)) {
            return;
        }
        let [ast::ExprOrSpread { spread: None, expr: f }, ast::ExprOrSpread { spread: None, expr: this }] = &mut c.args[usize::from(called)..] else { return };
        // An arrow function has no use for it.
        if matches!(&**this, ast::Expr::Ident(i) if &*i.sym == "undefined") || matches!((&**f, &**this), (ast::Expr::Arrow(_), ast::Expr::This(_) | ast::Expr::Ident(_))) {
            c.args.pop();
            return;
        }
        let to = match &**this {
            ast::Expr::This(_) => None,
            ast::Expr::Ident(i) => Some(i.clone()),
            _ => return,
        };
        let ast::Expr::Fn(ast::FnExpr { ident: None, function }) = &mut **f else { return };
        if function.is_generator || function.type_params.is_some() {
            return;
        }
        let mut names = Names { name: to.as_ref().map(|i| i.sym.to_string()), free: true };
        function.visit_with(&mut names);
        let Some(mut body) = function.body.take_if(|_| names.free) else { return };
        if let Some(to) = to {
            body.visit_mut_with(&mut Put(to));
        }
        let own = |p: &ast::Param| matches!(&p.pat, ast::Pat::Ident(b) if &*b.id.sym == "this");
        let arrow = ast::ArrowExpr {
            span: function.span,
            params: function.params.drain(..).filter(|p| !own(p)).map(|p| p.pat).collect(),
            body: Box::new(ast::ArrowFunctionBody::FunctionBody(body)),
            is_async: function.is_async,
            return_type: function.return_type.take(),
            ..Default::default()
        };
        **f = ast::Expr::Arrow(arrow);
        c.args.pop();
    }
}

/// Whether `e` is `f.call` for one of the methods.
fn of_arrays(e: &ast::Expr) -> bool {
    let ast::Expr::Member(m) = e else { return false };
    match &*m.obj {
        ast::Expr::Ident(i) => EACH.contains(&&*i.sym),
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => {
            let prototype = matches!(&**obj, ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" && matches!(&**obj, ast::Expr::Ident(a) if &*a.sym == "Array"));
            EACH.contains(&&*p.sym) && (prototype || matches!(&**obj, ast::Expr::Array(a) if a.elems.is_empty()))
        }
        _ => false,
    }
}

/// Whether the variable `name` means the same in the function as around it, and
/// the function has no use of `arguments`.
struct Names {
    name: Option<String>,
    free: bool,
}

impl Names {
    fn declared(&mut self, i: &ast::Ident) {
        self.free &= self.name.as_deref() != Some(&*i.sym);
    }
}

impl Visit for Names {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        // Also where it is stored to.
        self.declared(&b.id);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.declared(&p.key.id);
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.declared(&f.ident);
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.declared(&c.ident);
        c.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.free &= &*i.sym != "arguments";
    }
}

/// Puts a variable in the place of `this`, but not in functions with their own.
struct Put(ast::Ident);

impl VisitMut for Put {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            *e = ast::Expr::Ident(ast::Ident { span: t.span, ..self.0.clone() });
        } else {
            e.visit_mut_children_with(self);
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_getter_prop(&mut self, _: &mut ast::GetterProp) {}
    fn visit_mut_setter_prop(&mut self, _: &mut ast::SetterProp) {}
}
