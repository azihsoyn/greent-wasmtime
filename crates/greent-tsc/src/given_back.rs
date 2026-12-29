//! A constructor of TypeScript that gives another object: `return NOTHING as
//! Maybe<T>;`. The class then has an empty constructor, and a function of its
//! own does what the constructor did, for each `new`.

use std::collections::{HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::ident;

/// What stands for `this` in the function.
const OWN: &str = "%own";

/// The function that makes a `name`.
fn maker(name: &str) -> String {
    format!("{name}%given")
}

/// Whether a constructor returns something.
struct Gives(bool);

impl Visit for Gives {
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.0 |= r.arg.is_some();
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

fn constructor(c: &mut ast::Class) -> Option<&mut ast::Constructor> {
    c.body.iter_mut().find_map(|m| match m {
        ast::ClassMember::Constructor(c) if c.body.is_some() => Some(c),
        _ => None,
    })
}

/// The classes that are more than `new C()`, `C.m`, `x instanceof C` and a
/// type somewhere, or that others extend; and how often each is declared.
#[derive(Default)]
struct Uses {
    values: HashSet<String>,
    declared: HashMap<String, usize>,
}

impl Visit for Uses {
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Ident(i) => _ = self.values.insert(i.sym.to_string()),
            ast::Expr::New(n) if n.callee.is_ident() => {
                n.type_args.visit_with(self);
                n.args.visit_with(self);
            }
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && b.right.is_ident() => b.left.visit_with(self),
            ast::Expr::Member(m) if m.obj.is_ident() => m.prop.visit_with(self),
            e => e.visit_children_with(self),
        }
    }
    fn visit_class(&mut self, c: &ast::Class) {
        c.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            self.values.insert(i.sym.to_string());
        }
        p.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        *self.declared.entry(c.ident.sym.to_string()).or_default() += 1;
        c.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        *self.declared.entry(i.id.sym.to_string()).or_default() += 1;
        i.visit_children_with(self);
    }
}

/// `this` of the constructor, and a `return` without a value.
struct Own;

impl VisitMut for Own {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            *e = ident(OWN, t.span);
            return;
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        r.visit_mut_children_with(self);
        // `return none;`, where `none` can be `undefined` for its type.
        let own = Box::new(ident(OWN, r.span));
        r.arg = Some(match r.arg.take() {
            None => own,
            Some(e) if matches!(super::strip(&e), ast::Expr::Ident(_) | ast::Expr::Member(_)) => Box::new(ast::Expr::Bin(ast::BinExpr { span: r.span, op: ast::BinaryOp::NullishCoalescing, left: e, right: own })),
            Some(e) => e,
        });
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        a.visit_mut_children_with(&mut OnlyThis);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

struct OnlyThis;

impl VisitMut for OnlyThis {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            *e = ident(OWN, t.span);
            return;
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

struct Calls<'n>(&'n HashSet<String>);

impl VisitMut for Calls<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::New(n) = e else { return };
        let Some(name) = n.callee.as_ident().map(|i| i.sym.to_string()).filter(|c| self.0.contains(c)) else { return };
        let callee = ast::Callee::Expr(Box::new(ident(&maker(&name), n.span)));
        *e = ast::Expr::Call(ast::CallExpr { span: n.span, callee, args: n.args.take().unwrap_or_default(), type_args: n.type_args.take(), ..Default::default() });
    }
}

/// `C<A, B>` in class `C<A, B>`.
fn itself(c: &ast::ClassDecl, span: Span) -> (Option<Box<ast::TsTypeParamInstantiation>>, ast::TsType) {
    let named = |i: &ast::Ident, type_params| ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(i.clone()), type_params });
    let args = c.class.type_params.as_ref().map(|p| Box::new(ast::TsTypeParamInstantiation { span, params: p.params.iter().map(|p| Box::new(named(&p.name, None))).collect() }));
    (args.clone(), named(&c.ident, args))
}

pub(super) fn rewrite(body: &mut Vec<ast::ModuleItem>) {
    let mut found: HashSet<String> = HashSet::new();
    for i in body.iter_mut() {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        if c.class.super_class.is_none() {
            let mut gives = Gives(false);
            constructor(&mut c.class).iter().for_each(|k| k.body.visit_with(&mut gives));
            if gives.0 {
                found.insert(c.ident.sym.to_string());
            }
        }
    }
    if found.is_empty() {
        return;
    }
    let mut uses = Uses::default();
    body.iter().for_each(|i| i.visit_with(&mut uses));
    found.retain(|n| !uses.values.contains(n) && uses.declared.get(n) == Some(&1));
    body.iter_mut().for_each(|i| i.visit_mut_with(&mut Calls(&found)));
    let mut at = 0;
    while at < body.len() {
        at += 1;
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = &mut body[at - 1] else { continue };
        if !found.contains(&*c.ident.sym) {
            continue;
        }
        let k = constructor(&mut c.class).expect("as `found` says");
        let span = k.span;
        let params: Vec<ast::Param> = std::mem::take(&mut k.params).into_iter().filter_map(|p| p.param()).collect();
        let mut block = k.body.replace(Default::default()).expect("as `constructor` says");
        // The signatures of an overloaded constructor.
        c.class.body.retain(|m| !matches!(m, ast::ClassMember::Constructor(k) if k.body.is_none()));
        for m in &mut c.class.body {
            if let ast::ClassMember::ClassProp(p) = m {
                p.definite |= !p.is_static && p.value.is_none() && !p.is_optional;
            }
        }
        let (args, ty) = itself(c, span);
        block.visit_mut_with(&mut Own);
        let callee = Box::new(ast::Expr::Ident(c.ident.clone()));
        let new = ast::Expr::New(ast::NewExpr { span, callee, args: Some(Vec::new()), type_args: args, ..Default::default() });
        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(OWN.into(), span).into());
        let own = ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![ast::VarDeclarator { span, name, init: Some(Box::new(new)), definite: false }], ..Default::default() };
        block.stmts.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(own))));
        block.stmts.push(ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ident(OWN, span))) }));
        let return_type = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ty) }));
        let function = ast::Function { params, span, body: Some(block), type_params: c.class.type_params.clone(), return_type, ..Default::default() };
        let f = ast::FnDecl { ident: ast::Ident::new_no_ctxt(maker(&c.ident.sym).into(), span), declare: false, function: Box::new(function) };
        body.insert(at, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))));
        at += 1;
    }
}
