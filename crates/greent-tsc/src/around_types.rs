//! Classes and types in generic functions of TypeScript that use the type
//! parameters around them. They take those as parameters of their own, so that
//! they can go to the top level (`nested.rs`):
//!
//! ```ts
//! function f<T>(x: T) { class A { v: T = x; } return new A(); }
//! // function f<T>(x: T) { class A<T> { v: T = x; } return new A<T>(); }
//! ```
//!
//! A class that uses variables around it (`captures.rs`) takes them, too, as
//! the types of the variables can depend on them.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith, VisitWith};

use super::nested::{bound, Free};

fn free(n: &impl VisitWith<Free>) -> HashSet<String> {
    let mut f = Free::default();
    n.visit_with(&mut f);
    f.names
}

/// Adds those of `more` to `all` whose names are not there yet.
pub(super) fn join(all: &mut Vec<ast::TsTypeParam>, more: &Option<Box<ast::TsTypeParamDecl>>) {
    for p in more.iter().flat_map(|p| &p.params) {
        all.retain(|a| a.name.sym != p.name.sym);
        all.push(p.clone());
    }
}

/// Gives the uses of the type `.0` the arguments `.1`, before their own.
struct Give<'n>(&'n str, &'n [ast::TsTypeParam]);

impl Give<'_> {
    fn args(&self, args: &mut Option<Box<ast::TsTypeParamInstantiation>>, span: swc_common::Span) {
        let args = args.get_or_insert_with(|| Box::new(ast::TsTypeParamInstantiation { span, params: Vec::new() }));
        let of = |p: &ast::TsTypeParam| {
            let name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(p.name.sym.clone(), span));
            Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: name, type_params: None }))
        };
        args.params.splice(0..0, self.1.iter().map(of));
    }
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(e, ast::Expr::Ident(i) if *i.sym == *self.0)
    }
}

impl VisitMut for Give<'_> {
    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        n.visit_mut_children_with(self);
        if self.is(&n.callee) {
            self.args(&mut n.type_args, n.span);
        }
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        if c.super_class.as_deref().is_some_and(|e| self.is(e)) {
            self.args(&mut c.super_type_params, c.span);
        }
    }
    fn visit_mut_ts_expr_with_type_args(&mut self, e: &mut ast::TsExprWithTypeArgs) {
        e.visit_mut_children_with(self);
        if self.is(&e.expr) {
            self.args(&mut e.type_args, e.span);
        }
    }
    fn visit_mut_ts_type_ref(&mut self, t: &mut ast::TsTypeRef) {
        t.visit_mut_children_with(self);
        if matches!(&t.type_name, ast::TsEntityName::Ident(i) if *i.sym == *self.0) {
            self.args(&mut t.type_params, t.span);
        }
    }
}

#[derive(Default)]
pub(super) struct AroundTypes {
    /// The type parameters around, and all that is declared there.
    types: Vec<ast::TsTypeParam>,
    names: Vec<HashSet<String>>,
    /// The new names of classes that were values, and the old ones.
    pub(super) renamed: Vec<(String, String)>,
}

impl AroundTypes {
    fn within(&mut self, types: &Option<Box<ast::TsTypeParamDecl>>, names: HashSet<String>, n: &mut impl VisitMutWith<Self>) {
        let before = self.types.clone();
        join(&mut self.types, types);
        self.names.push(names);
        n.visit_mut_children_with(self);
        self.names.pop();
        self.types = before;
    }

    fn list(&mut self, stmts: &mut Vec<ast::Stmt>) {
        if self.types.is_empty() {
            return;
        }
        super::nested::values_declared(stmts, &mut self.renamed);
        // One that uses another needs what that one needs.
        let mut found: Vec<String> = Vec::new();
        loop {
            let before = found.len();
            for s in stmts.iter() {
                let ast::Stmt::Decl(d) = s else { continue };
                let (name, class) = match d {
                    ast::Decl::Class(c) => (&c.ident.sym, true),
                    ast::Decl::TsInterface(i) => (&i.id.sym, false),
                    ast::Decl::TsTypeAlias(t) => (&t.id.sym, false),
                    _ => continue,
                };
                if found.iter().any(|f| **f == **name) {
                    continue;
                }
                let uses = free(d);
                let types = self.types.iter().any(|t| uses.contains(&*t.name.sym)) || found.iter().any(|f| uses.contains(f));
                let local = |n: &String| **n != **name && self.names.iter().any(|a| a.contains(n)) && !is_type(stmts, n);
                if types || class && uses.iter().any(local) {
                    found.push(name.to_string());
                }
            }
            if found.len() == before {
                break;
            }
        }
        for name in &found {
            for s in stmts.iter_mut() {
                s.visit_mut_with(&mut Give(name, &self.types));
                let ast::Stmt::Decl(d) = s else { continue };
                let (own, span) = match d {
                    ast::Decl::Class(c) if *c.ident.sym == **name => (&mut c.class.type_params, c.class.span),
                    ast::Decl::TsInterface(i) if *i.id.sym == **name => (&mut i.type_params, i.span),
                    ast::Decl::TsTypeAlias(t) if *t.id.sym == **name => (&mut t.type_params, t.span),
                    _ => continue,
                };
                let own = own.get_or_insert_with(|| Box::new(ast::TsTypeParamDecl { span, params: Vec::new() }));
                let plain = |p: &ast::TsTypeParam| ast::TsTypeParam { is_const: false, is_in: false, is_out: false, default: None, ..p.clone() };
                own.params.splice(0..0, self.types.iter().map(plain));
            }
        }
    }
}

/// Whether `stmts` declare `n` as a class or type.
fn is_type(stmts: &[ast::Stmt], n: &str) -> bool {
    stmts.iter().any(|s| match s {
        ast::Stmt::Decl(ast::Decl::Class(c)) => *c.ident.sym == *n,
        ast::Stmt::Decl(ast::Decl::TsInterface(i)) => *i.id.sym == *n,
        ast::Stmt::Decl(ast::Decl::TsTypeAlias(t)) => *t.id.sym == *n,
        _ => false,
    })
}

impl VisitMut for AroundTypes {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.within(&f.type_params.clone(), bound(f), f);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        if !self.types.is_empty() || f.type_params.is_some() {
            super::nested::returned(f, &mut self.renamed);
        }
        self.within(&f.type_params.clone(), bound(f), f);
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        self.within(&None, bound(c), c);
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        self.within(&c.type_params.clone(), HashSet::new(), c);
    }
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        self.list(stmts);
        stmts.visit_mut_children_with(self);
    }
}
