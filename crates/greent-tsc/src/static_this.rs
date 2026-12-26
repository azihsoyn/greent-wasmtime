//! `static make<T>(this: new () => T): T { return new this(); }`: what `this`
//! is depends on the class in `Kid.make()`. The method becomes a function that
//! takes the class, and the call becomes `Base.make%(Kid)`.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::records::{arg, ident};

const CLASS: &str = "%class";

/// `this` of a method as the parameter `%class`.
struct This;

impl VisitMut for This {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            *e = ident(CLASS, t.span);
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

struct Calls {
    /// The classes by name, with those they extend.
    parents: HashMap<String, Option<String>>,
    /// The functions for the methods, by class and name.
    made: HashMap<(String, String), String>,
}

impl VisitMut for Calls {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return };
        let ast::Expr::Ident(class) = &**obj else { return };
        let mut at = Some(class.sym.to_string());
        // A class that extends itself is an error elsewhere.
        for _ in 0..self.parents.len() {
            let Some(name) = at else { return };
            if let Some(f) = self.made.get(&(name.clone(), p.sym.to_string())) {
                c.args.insert(0, arg(ast::Expr::Ident(class.clone())));
                c.callee = ast::Callee::Expr(Box::new(ident(f, p.span)));
                return;
            }
            at = self.parents.get(&name).cloned().flatten();
        }
    }
}

/// The method as a function, if its `this` is a constructor.
fn function(class: &str, m: &mut ast::ClassMethod) -> Option<(String, ast::FnDecl)> {
    let ast::PropName::Ident(name) = &m.key else { return None };
    let this = m.function.this_param.as_ref().filter(|_| m.is_static && m.kind == ast::MethodKind::Method)?;
    if !matches!(super::strip_ts(&this.type_ann.as_ref()?.type_ann), ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsConstructorType(_))) {
        return None;
    }
    let (name, span) = (name.sym.to_string(), name.span);
    let mut f = m.function.clone();
    let id = ast::Ident::new_no_ctxt(CLASS.into(), span);
    let type_ann = f.this_param.take()?.type_ann;
    f.params.iter_mut().for_each(|p| p.visit_mut_with(&mut This));
    f.body.visit_mut_with(&mut This);
    f.params.insert(0, ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(ast::BindingIdent { id, type_ann }) });
    let ident = ast::Ident::new_no_ctxt(format!("{class}.{name}%").into(), span);
    Some((name, ast::FnDecl { ident, declare: false, function: f }))
}

/// Takes these methods out of the classes of a program.
pub(super) fn rewrite(body: &mut Vec<ast::ModuleItem>) {
    let mut calls = Calls { parents: HashMap::new(), made: HashMap::new() };
    let mut functions = Vec::new();
    for i in body.iter_mut() {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        let class = c.ident.sym.to_string();
        let parent = c.class.super_class.as_ref().and_then(|s| s.as_ident()).map(|s| s.sym.to_string());
        calls.parents.insert(class.clone(), parent);
        c.class.body.retain_mut(|m| {
            let Some((name, f)) = (if let ast::ClassMember::Method(m) = m { function(&class, m) } else { None }) else { return true };
            calls.made.insert((class.clone(), name), f.ident.sym.to_string());
            functions.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))));
            false
        });
    }
    if !functions.is_empty() {
        body.append(&mut functions);
        body.iter_mut().for_each(|i| i.visit_mut_with(&mut calls));
    }
}
