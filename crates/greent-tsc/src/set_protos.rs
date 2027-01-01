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
        [a, b] if a.spread.is_none() && b.spread.is_none() && (super::is_member(&c.callee, "Object", "setPrototypeOf") || super::is_member(&c.callee, "Reflect", "setPrototypeOf")) => Some((super::strip(&a.expr), super::strip(&b.expr))),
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

/// `Object.setPrototypeOf(P.prototype, Promise.prototype)` for a class `P`
/// that extends nothing: its instances have what `P` has, and `x instanceof
/// Promise` holds for them, too.
pub(super) fn counted(files: &mut [Vec<ast::Stmt>]) {
    const OF: [&str; 10] = ["Promise", "Error", "Array", "Map", "Set", "WeakMap", "WeakSet", "Date", "RegExp", "EventTarget"];
    let mut classes = HashSet::new();
    let mut all: HashMap<String, Vec<String>> = HashMap::new();
    for s in files.iter().flatten() {
        match s {
            ast::Stmt::Decl(ast::Decl::Class(c)) if c.class.super_class.is_none() => _ = classes.insert(c.ident.sym.to_string()),
            ast::Stmt::Decl(ast::Decl::Class(c)) if OF.contains(&&*c.ident.sym) => return,
            _ => {}
        }
    }
    for s in files.iter().flatten() {
        let ast::Stmt::Expr(e) = s else { continue };
        let ast::Expr::Call(c) = super::strip(&e.expr) else { continue };
        let Some((Some(p), Some(q))) = sets(c).map(|(a, b)| (of_prototype(a), of_prototype(b))) else { continue };
        if classes.contains(&*p.sym) && OF.contains(&&*q.sym) {
            all.entry(q.sym.to_string()).or_default().push(p.sym.to_string());
        }
    }
    struct Asks(HashMap<String, Vec<String>>);
    impl VisitMut for Asks {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            let ast::Expr::Bin(b) = &*e else { return };
            let classes = match (b.op, &*b.right) {
                (ast::BinaryOp::InstanceOf, ast::Expr::Ident(q)) => self.0.get(&*q.sym),
                _ => None,
            };
            let Some(classes) = classes else { return };
            // The value is computed once.
            let span = b.span;
            let it = ident("%of", span);
            let any = |all: ast::Expr, right: ast::Expr| {
                let one = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: Box::new(it.clone()), right: Box::new(right) });
                ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::LogicalOr, left: Box::new(all), right: Box::new(one) })
            };
            let first = ast::Expr::Bin(ast::BinExpr { left: Box::new(it.clone()), ..b.clone() });
            let body = classes.iter().fold(first, |all, p| any(all, ident(p, span)));
            let arrow = ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![ast::Pat::Ident(ast::Ident::new_no_ctxt("%of".into(), span).into())], body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() });
            let callee = ast::Callee::Expr(Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(arrow) })));
            *e = ast::Expr::Call(ast::CallExpr { span, callee, args: vec![ast::ExprOrSpread { spread: None, expr: b.left.clone() }], ..Default::default() });
        }
    }
    if !all.is_empty() {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Asks(all.clone())));
    }
}

/// Drops `Object.setPrototypeOf(make.prototype, Function.prototype)`, where
/// `make` is no class: functions have what is there anyway.
pub(super) fn of_functions(files: &mut [Vec<ast::Stmt>]) {
    let nothing = |s: &ast::Stmt| match s {
        ast::Stmt::Expr(e) => matches!(super::strip(&e.expr), ast::Expr::Call(c) if sets(c).is_some_and(|(a, b)| matches!(a, ast::Expr::Ident(i) if i.sym.contains("%prototype")) && of_prototype(b).is_some_and(|f| &*f.sym == "Function"))),
        _ => false,
    };
    files.iter_mut().for_each(|f| f.retain(|s| !nothing(s)));
}

/// Whether `x.constructor.name` can be another name than that of the class of
/// `x` in the program: prototypes are given, or `Object.defineProperty(C,
/// "name", ...)` names classes.
pub(super) fn renamed(files: &[Vec<ast::Stmt>]) -> bool {
    struct Names(bool);
    impl Visit for Names {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            self.0 |= super::is_member(&c.callee, "Object", "defineProperty") && matches!(c.args.get(1).map(|a| super::strip(&a.expr)), Some(ast::Expr::Lit(ast::Lit::Str(s))) if &*s.value.to_string_lossy() == "name");
            c.visit_children_with(self);
        }
    }
    let mut names = Names(false);
    files.iter().for_each(|f| f.visit_with(&mut names));
    names.0 || any(files) || super::open_functions::any(files)
}

/// `x instanceof C` as `__endOfChain(x) instanceof C`, where objects can have an
/// instance of a class as their prototype: they are also instances of it.
pub(super) fn instances(files: &mut [Vec<ast::Stmt>]) {
    struct Classes(HashSet<String>);
    impl Visit for Classes {
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            self.0.insert(c.ident.sym.to_string());
            c.class.visit_with(self);
        }
    }
    struct Asks(HashSet<String>);
    impl VisitMut for Asks {
        fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
            b.visit_mut_children_with(self);
            if b.op == ast::BinaryOp::InstanceOf && matches!(&*b.right, ast::Expr::Ident(c) if self.0.contains(&*c.sym)) {
                b.left = Box::new(super::this::call("__endOfChain", vec![(*b.left).clone()], b.span));
            }
        }
    }
    if any(files) || super::open_functions::any(files) {
        let mut classes = Classes(HashSet::new());
        files.iter().for_each(|f| f.visit_with(&mut classes));
        let mut asks = Asks(classes.0);
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut asks));
    }
}
