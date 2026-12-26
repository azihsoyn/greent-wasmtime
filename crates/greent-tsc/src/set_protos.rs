//! `Object.setPrototypeOf(x, p)` for objects and functions that are no
//! classes, in JavaScript: a record, and the table of a function's properties,
//! have a field for what they look in next (the lines of the library that start
//! with `//%z `).

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::ident;

/// The `A` of `A.prototype`.
fn of_prototype(e: &ast::Expr) -> Option<&ast::Ident> {
    match super::strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" => obj.as_ident(),
        _ => None,
    }
}

fn sets(c: &ast::CallExpr) -> Option<(&ast::Expr, &ast::Expr)> {
    match &c.args[..] {
        [a, b] if a.spread.is_none() && b.spread.is_none() && super::is_member(&c.callee, "Object", "setPrototypeOf") => Some((super::strip(&a.expr), super::strip(&b.expr))),
        _ => None,
    }
}

/// Whether a program sets the prototype of anything but a class.
pub(super) fn any(files: &[Vec<ast::Stmt>]) -> bool {
    #[derive(Default)]
    struct Find {
        classes: HashSet<String>,
        /// The names of what is set.
        found: Vec<Option<String>>,
    }
    impl Visit for Find {
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            self.classes.insert(c.ident.sym.to_string());
            c.class.visit_with(self);
        }
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if let Some((x, p)) = sets(c) {
                if !matches!(p, ast::Expr::Lit(ast::Lit::Null(_))) && of_prototype(x).is_none() && of_prototype(p).is_none() {
                    self.found.push(x.as_ident().map(|i| i.sym.to_string()));
                }
            }
            c.visit_children_with(self);
        }
    }
    let mut find = Find::default();
    files.iter().for_each(|f| f.visit_with(&mut find));
    find.found.iter().any(|x| !x.as_ref().is_some_and(|x| find.classes.contains(x)))
}

/// `function A() { return make(); }` with `Object.setPrototypeOf(x,
/// A.prototype)`: a function that is only called, so its prototype is an object
/// like any other, in a variable.
pub(super) fn plain(module: &mut ast::Module) {
    #[derive(Default)]
    struct Uses {
        set: HashSet<String>,
        /// Functions without `this`, with where their bodies start.
        functions: HashMap<String, Span>,
        times: HashMap<String, usize>,
        values: HashSet<String>,
    }
    struct This(bool);
    impl Visit for This {
        fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
            self.0 = true;
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_class(&mut self, _: &ast::Class) {}
    }
    impl Visit for Uses {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if let Some(a) = sets(c).and_then(|(x, p)| of_prototype(p).filter(|_| of_prototype(x).is_none())) {
                self.set.insert(a.sym.to_string());
            }
            c.visit_children_with(self);
        }
        fn visit_callee(&mut self, c: &ast::Callee) {
            if !matches!(c, ast::Callee::Expr(f) if f.is_ident()) {
                c.visit_children_with(self);
            }
        }
        fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
            *self.times.entry(f.ident.sym.to_string()).or_default() += 1;
            let mut this = This(false);
            f.function.visit_children_with(&mut this);
            if let (false, Some(body)) = (this.0, &f.function.body) {
                self.functions.insert(f.ident.sym.to_string(), body.span);
            }
            f.function.visit_with(self);
        }
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            *self.times.entry(c.ident.sym.to_string()).or_default() += 1;
            c.class.visit_with(self);
        }
        fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
            *self.times.entry(i.id.sym.to_string()).or_default() += 1;
        }
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            if !matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") || !m.obj.is_ident() {
                m.visit_children_with(self);
            }
        }
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.values.insert(i.sym.to_string());
        }
    }
    let mut uses = Uses::default();
    module.visit_with(&mut uses);
    let Uses { set, functions, times, values } = uses;
    let plain: HashMap<String, Span> = functions.into_iter().filter(|(f, _)| set.contains(f) && times.get(f) == Some(&1) && !values.contains(f)).collect();
    if plain.is_empty() {
        return;
    }
    struct Rewrite(HashMap<String, Span>);
    impl Rewrite {
        fn name(f: &str) -> String {
            format!("{f}%prototype")
        }
        fn variable(&self, s: &ast::Stmt) -> Option<ast::Stmt> {
            let ast::Stmt::Decl(ast::Decl::Fn(f)) = s else { return None };
            let span = *self.0.get(&*f.ident.sym)?;
            let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(Self::name(&f.ident.sym).into(), span).into());
            let init = Some(Box::new(ast::Expr::Object(ast::ObjectLit { span, props: Vec::new() })));
            let decls = vec![ast::VarDeclarator { span, name, init, definite: false }];
            Some(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls, ..Default::default() }))))
        }
    }
    impl VisitMut for Rewrite {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            if let Some(a) = of_prototype(e).filter(|a| self.0.contains_key(&*a.sym)) {
                *e = ident(&Self::name(&a.sym), e.span());
            }
        }
        fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
            stmts.visit_mut_children_with(self);
            let made: Vec<_> = stmts.iter().filter_map(|s| self.variable(s)).collect();
            stmts.splice(0..0, made);
        }
        fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
            items.visit_mut_children_with(self);
            let made: Vec<_> = items.iter().filter_map(|i| i.as_stmt().and_then(|s| self.variable(s))).map(ast::ModuleItem::Stmt).collect();
            items.splice(0..0, made);
        }
    }
    module.visit_mut_with(&mut Rewrite(plain));
}
