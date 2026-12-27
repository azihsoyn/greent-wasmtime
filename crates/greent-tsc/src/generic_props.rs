//! `const s = { list: <T>(x: T) => [x] }`: a field has one type, so a generic
//! function in an object that is only used as `s.list(...)` becomes the
//! function `s%list`.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::prop_name;

/// How the names of a file are used.
#[derive(Default)]
struct Uses {
    /// How often each is declared as a variable.
    times: HashMap<String, usize>,
    /// Those that are used in any way but `x.name`.
    values: HashSet<String>,
    /// `x.name` that is not called.
    read: HashSet<(String, String)>,
}

fn of(e: &ast::Expr) -> Option<(String, String)> {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = e else { return None };
    let ast::Expr::Ident(o) = &**obj else { return None };
    Some((o.sym.to_string(), p.sym.to_string()))
}

impl Visit for Uses {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        *self.times.entry(b.id.sym.to_string()).or_default() += 1;
        b.type_ann.visit_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.values.insert(i.sym.to_string());
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        match of(&ast::Expr::Member(m.clone())) {
            Some(read) => _ = self.read.insert(read),
            None => m.visit_children_with(self),
        }
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if !matches!(&c.callee, ast::Callee::Expr(f) if of(f).is_some()) {
            c.callee.visit_with(self);
        }
        c.args.visit_with(self);
        c.type_args.visit_with(self);
    }
}

/// The generic function that a field is, as an arrow function.
fn generic(p: &ast::PropOrSpread) -> Option<(String, Box<ast::Expr>)> {
    let ast::PropOrSpread::Prop(p) = p else { return None };
    match &**p {
        ast::Prop::KeyValue(kv) => match super::strip(&kv.value) {
            ast::Expr::Arrow(a) if a.type_params.is_some() => Some((prop_name(&kv.key)?, kv.value.clone())),
            _ => None,
        },
        _ => None,
    }
}

struct Take<'u> {
    uses: &'u Uses,
    taken: HashSet<(String, String)>,
}

impl Take<'_> {
    /// Takes the functions out of the object that `d` declares.
    fn from(&mut self, v: &mut ast::VarDecl) -> Vec<ast::VarDecl> {
        let mut out = Vec::new();
        let ([d], ast::VarDeclKind::Const) = (&mut v.decls[..], v.kind) else { return out };
        let (ast::Pat::Ident(name), Some(init)) = (&d.name, &mut d.init) else { return out };
        let name = name.id.sym.to_string();
        let ast::Expr::Object(o) = &mut **init else { return out };
        if self.uses.values.contains(&name) || self.uses.times.get(&name) != Some(&1) {
            return out;
        }
        o.props.retain(|p| {
            let Some((prop, value)) = generic(p) else { return true };
            let key = (name.clone(), prop);
            if self.uses.read.contains(&key) {
                return true;
            }
            let span: Span = value.span();
            let to = ast::Pat::Ident(ast::Ident::new_no_ctxt(format!("{}%{}", key.0, key.1).into(), span).into());
            let d = ast::VarDeclarator { span, name: to, init: Some(value), definite: false };
            out.push(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() });
            self.taken.insert(key);
            false
        });
        out
    }
}

impl VisitMut for Take<'_> {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        let mut at = 0;
        while at < stmts.len() {
            if let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut stmts[at] {
                let new = self.from(v);
                let n = new.len();
                stmts.splice(at..at, new.into_iter().map(|v| ast::Stmt::Decl(ast::Decl::Var(Box::new(v)))));
                at += n;
            }
            at += 1;
        }
    }
    fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
        items.visit_mut_children_with(self);
        let mut at = 0;
        while at < items.len() {
            if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = &mut items[at] {
                let new = self.from(v);
                let n = new.len();
                items.splice(at..at, new.into_iter().map(|v| ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(Box::new(v))))));
                at += n;
            }
            at += 1;
        }
    }
}

struct Call(HashSet<(String, String)>);

impl VisitMut for Call {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &mut c.callee else { return };
        if let Some(key) = of(f).filter(|k| self.0.contains(k)) {
            **f = ast::Expr::Ident(ast::Ident::new_no_ctxt(format!("{}%{}", key.0, key.1).into(), f.span()));
        }
    }
}

pub(super) fn lift(m: &mut ast::Module) {
    let mut uses = Uses::default();
    m.visit_with(&mut uses);
    let mut take = Take { uses: &uses, taken: HashSet::new() };
    m.visit_mut_with(&mut take);
    if !take.taken.is_empty() {
        m.visit_mut_with(&mut Call(take.taken));
    }
}
