//! A `let`, `const` or class that is used before its declaration has run, in
//! JavaScript:
//!
//! ```js
//! x; let x = 1;
//! function f(a = b, b) {}
//! ```
//!
//! This is seen only where the use is in the same function as the
//! declaration and before it: such a use never works. One in a closure may
//! run later, so it is not checked.

use std::collections::HashMap;

use swc_common::{BytePos, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// From where on a name can be used, and a part after that where it cannot:
/// the value in `let { a, b = a } = value` comes last but runs first.
type Names = HashMap<String, (BytePos, BytePos, BytePos)>;

/// `None` for the start of a function.
type Scope = Option<Names>;

const ALWAYS: (BytePos, BytePos, BytePos) = (BytePos(0), BytePos(0), BytePos(0));

#[derive(Default)]
struct Early {
    scopes: Vec<Scope>,
}

/// The names that a pattern declares.
#[derive(Default)]
struct Bound(Vec<(String, BytePos)>);

impl Visit for Bound {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.push((i.id.sym.to_string(), i.id.span.hi));
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.0.push((p.key.id.sym.to_string(), p.span.hi));
    }
    fn visit_assign_pat(&mut self, p: &ast::AssignPat) {
        let before = self.0.len();
        p.left.visit_with(self);
        if p.left.is_ident() {
            self.0[before..].iter_mut().for_each(|n| n.1 = p.span.hi);
        }
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
}

fn names_of(p: &ast::Pat) -> Vec<(String, BytePos)> {
    let mut names = Bound::default();
    p.visit_with(&mut names);
    names.0
}

/// Those of a pattern, of which each can be used after it.
fn put(scope: &mut Names, p: &ast::Pat) {
    scope.extend(names_of(p).into_iter().map(|(n, at)| (n, (at, BytePos(0), BytePos(0)))));
}

/// The same where a value that runs first ends at `end`.
fn put_value(scope: &mut Names, p: &ast::Pat, end: BytePos) {
    scope.extend(names_of(p).into_iter().map(|(n, at)| (n, (at, p.span().hi, end))));
}

/// `var`s are there from the start, and hide the names around them.
#[derive(Default)]
struct Vars(Names);

impl Visit for Vars {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        if v.kind == ast::VarDeclKind::Var {
            self.0.extend(v.decls.iter().flat_map(|d| names_of(&d.name)).map(|n| (n.0, ALWAYS)));
        }
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

fn declared<'a>(stmts: impl Iterator<Item = &'a ast::Stmt>) -> Names {
    let mut scope = HashMap::new();
    for s in stmts {
        match s {
            ast::Stmt::Decl(d) => decl(d, &mut scope),
            _ => {}
        }
    }
    scope
}

fn decl(d: &ast::Decl, scope: &mut Names) {
    match d {
        ast::Decl::Var(v) if v.kind != ast::VarDeclKind::Var => v.decls.iter().for_each(|d| put_value(scope, &d.name, d.span.hi)),
        ast::Decl::Class(c) => drop(scope.insert(c.ident.sym.to_string(), (c.class.span.hi, BytePos(0), BytePos(0)))),
        ast::Decl::Fn(f) => drop(scope.insert(f.ident.sym.to_string(), ALWAYS)),
        _ => {}
    }
}

impl Early {
    fn within<T: VisitMutWith<Self>>(&mut self, scope: Names, of: &mut T) {
        self.scopes.push(Some(scope));
        of.visit_mut_children_with(self);
        self.scopes.pop();
    }

    fn is_early(&self, i: &ast::Ident) -> bool {
        for s in self.scopes.iter().rev() {
            let Some(s) = s else { return false };
            if let Some((from, lo, hi)) = s.get(&*i.sym) {
                let at = i.span.lo;
                return at.0 != 0 && (at < *from || at >= *lo && at < *hi);
            }
        }
        false
    }

    fn body(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let mut vars = Vars::default();
        stmts.iter().for_each(|s| s.visit_with(&mut vars));
        vars.0.extend(declared(stmts.iter()));
        self.scopes.push(Some(vars.0));
        stmts.visit_mut_children_with(self);
        self.scopes.pop();
    }
}

fn throws(name: &str, span: Span) -> ast::Expr {
    super::this::call("__early", vec![super::records::text(name, span)], span)
}

impl VisitMut for Early {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.scopes.push(None);
        let mut params = HashMap::new();
        f.params.iter().for_each(|p| put(&mut params, &p.pat));
        self.scopes.push(Some(params));
        f.params.visit_mut_with(self);
        if let Some(b) = &mut f.body {
            self.body(&mut b.stmts);
        }
        self.scopes.truncate(self.scopes.len() - 2);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        self.scopes.push(None);
        let mut params = HashMap::new();
        f.params.iter().for_each(|p| put(&mut params, p));
        self.scopes.push(Some(params));
        f.params.visit_mut_with(self);
        match &mut *f.body {
            ast::ArrowFunctionBody::FunctionBody(b) => self.body(&mut b.stmts),
            ast::ArrowFunctionBody::Expr(e) => e.visit_mut_with(self),
        }
        self.scopes.truncate(self.scopes.len() - 2);
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        let scope = declared(b.stmts.iter());
        self.within(scope, b);
    }
    fn visit_mut_switch_stmt(&mut self, s: &mut ast::SwitchStmt) {
        s.discriminant.visit_mut_with(self);
        let scope = declared(s.cases.iter().flat_map(|c| &c.cons));
        self.scopes.push(Some(scope));
        s.cases.visit_mut_with(self);
        self.scopes.pop();
    }
    fn visit_mut_for_stmt(&mut self, f: &mut ast::ForStmt) {
        let mut scope = HashMap::new();
        if let Some(ast::VarDeclOrExpr::VarDecl(v)) = &f.init {
            decl(&ast::Decl::Var(v.clone()), &mut scope);
        }
        self.within(scope, f);
    }
    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        let scope = head(&f.left, f.right.span().hi);
        self.within(scope, f);
    }
    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        let scope = head(&f.left, f.right.span().hi);
        self.within(scope, f);
    }
    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        let mut scope = HashMap::new();
        c.param.iter().for_each(|p| put(&mut scope, p));
        self.within(scope, c);
    }
    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        let scope = f.ident.iter().map(|i| (i.sym.to_string(), ALWAYS)).collect();
        self.scopes.push(Some(scope));
        f.function.visit_mut_with(self);
        self.scopes.pop();
    }
    fn visit_mut_class_expr(&mut self, c: &mut ast::ClassExpr) {
        let scope = c.ident.iter().map(|i| (i.sym.to_string(), ALWAYS)).collect();
        self.scopes.push(Some(scope));
        c.class.visit_mut_with(self);
        self.scopes.pop();
    }
    /// These run when the class is there, or later.
    fn visit_mut_class_prop(&mut self, p: &mut ast::ClassProp) {
        p.key.visit_mut_with(self);
        self.scopes.push(None);
        p.value.visit_mut_with(self);
        self.scopes.pop();
    }
    fn visit_mut_private_prop(&mut self, p: &mut ast::PrivateProp) {
        self.scopes.push(None);
        p.value.visit_mut_with(self);
        self.scopes.pop();
    }
    fn visit_mut_static_block(&mut self, b: &mut ast::StaticBlock) {
        self.scopes.push(None);
        b.visit_mut_children_with(self);
        self.scopes.pop();
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        self.scopes.push(None);
        self.scopes.push(Some(HashMap::new()));
        if let Some(b) = &mut c.body {
            self.body(&mut b.stmts);
        }
        self.scopes.truncate(self.scopes.len() - 2);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if super::kinds::is_tag(e) {
            *e = tag(e.span());
            return;
        }
        e.visit_mut_children_with(self);
        match e {
            ast::Expr::Ident(i) if self.is_early(i) => *e = throws(&i.sym, i.span),
            ast::Expr::Assign(a) => {
                let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left else { return };
                if self.is_early(&i.id) {
                    let exprs = vec![a.right.clone(), Box::new(throws(&i.id.sym, a.span))];
                    *e = ast::Expr::Paren(ast::ParenExpr { span: a.span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span: a.span, exprs })) });
                }
            }
            _ => {}
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        p.visit_mut_children_with(self);
        if let ast::Prop::Shorthand(i) = p {
            if self.is_early(i) {
                let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(throws(&i.sym, i.span)) });
            }
        }
    }
}

fn head(h: &ast::ForHead, from: BytePos) -> Names {
    let mut scope = HashMap::new();
    if let ast::ForHead::VarDecl(v) = h {
        if v.kind != ast::VarDeclKind::Var {
            v.decls.iter().for_each(|d| put_value(&mut scope, &d.name, from));
        }
    }
    scope
}

/// The getter of `%TypedArray%.prototype[Symbol.toStringTag]`, which programs
/// call with a value to ask for its kind.
fn tag(span: Span) -> ast::Expr {
    let of = super::this::call("__typedTag", vec![ast::Expr::This(ast::ThisExpr { span })], span);
    let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(of)) })], ..Default::default() };
    ast::Expr::Fn(ast::FnExpr { ident: None, function: Box::new(ast::Function { span, body: Some(body), ..Default::default() }) })
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut scope = HashMap::new();
    let mut vars = Vars::default();
    for i in &m.body {
        match i {
            ast::ModuleItem::Stmt(s) => {
                s.visit_with(&mut vars);
                scope.extend(declared(std::iter::once(s)));
            }
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => decl(&e.decl, &mut scope),
            _ => {}
        }
    }
    vars.0.extend(scope);
    let mut early = Early { scopes: vec![Some(vars.0)] };
    m.visit_mut_children_with(&mut early);
}
