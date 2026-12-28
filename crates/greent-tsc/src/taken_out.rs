//! `({ result }: Context) => result<number>("a")`, where `Context` has a
//! method `result<T>(id: string): T`: a generic method is no value (see
//! `generic_members.rs`), so the name stands for `c.result`, where `c` is the
//! whole object. The pattern is `const result = c.result;` here (`desugar.rs`).

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The names of the generic methods in types.
#[derive(Default)]
struct Generic(HashSet<String>);

impl Visit for Generic {
    fn visit_ts_type_element(&mut self, m: &ast::TsTypeElement) {
        let key = match m {
            ast::TsTypeElement::TsMethodSignature(m) if m.type_params.is_some() => Some(&m.key),
            ast::TsTypeElement::TsPropertySignature(p) => {
                let of = p.type_ann.as_ref().map(|t| super::strip_ts(&t.type_ann));
                matches!(of, Some(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f))) if f.type_params.is_some()).then_some(&p.key)
            }
            _ => None,
        };
        if let Some(ast::Expr::Ident(i)) = key.map(|k| &**k) {
            self.0.insert(i.sym.to_string());
        }
        m.visit_children_with(self);
    }
}

/// The names that are declared or assigned to.
#[derive(Default)]
struct Names(Vec<String>);

impl Visit for Names {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.push(i.id.sym.to_string());
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.0.push(p.key.id.sym.to_string());
        p.value.visit_with(self);
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Ident(i) = t {
            self.0.push(i.id.sym.to_string());
        }
        t.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0.push(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
}

/// Puts `of.key` where `name` is.
struct Swap {
    name: String,
    of: ast::MemberExpr,
}

impl VisitMut for Swap {
    // The key of a member is an expression too.
    fn visit_mut_ts_type_element(&mut self, _: &mut ast::TsTypeElement) {}
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Ident(i) if *i.sym == *self.name => *e = ast::Expr::Member(ast::MemberExpr { span: i.span, ..self.of.clone() }),
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        match p {
            ast::Prop::Shorthand(i) if *i.sym == *self.name => {
                let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Member(self.of.clone())) });
            }
            p => p.visit_mut_children_with(self),
        }
    }
}

struct TakenOut {
    generic: HashSet<String>,
}

impl TakenOut {
    /// The name and the read of `const result = c.result`.
    fn taken(&self, d: &ast::VarDeclarator) -> Option<Swap> {
        let (ast::Pat::Ident(name), Some(ast::Expr::Member(of))) = (&d.name, d.init.as_deref().map(super::strip)) else { return None };
        let ast::MemberProp::Ident(key) = &of.prop else { return None };
        (of.obj.is_ident() && name.type_ann.is_none() && self.generic.contains(&*key.sym)).then(|| Swap { name: name.id.sym.to_string(), of: of.clone() })
    }
}

impl VisitMut for TakenOut {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        all.visit_mut_children_with(self);
        for i in 0..all.len() {
            let (done, after) = all.split_at_mut(i + 1);
            let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut done[i] else { continue };
            if v.kind == ast::VarDeclKind::Var {
                continue;
            }
            for k in (0..v.decls.len()).rev() {
                let Some(mut swap) = self.taken(&v.decls[k]) else { continue };
                let mut names = Names::default();
                after.iter().for_each(|s| s.visit_with(&mut names));
                v.decls[k + 1..].iter().for_each(|d| d.visit_with(&mut names));
                let of = swap.of.obj.as_ident().map(|i| i.sym.to_string());
                if names.0.iter().any(|n| *n == swap.name || Some(n) == of.as_ref()) {
                    continue;
                }
                after.iter_mut().for_each(|s| s.visit_mut_with(&mut swap));
                v.decls[k + 1..].iter_mut().for_each(|d| d.init.visit_mut_with(&mut swap));
                v.decls.remove(k);
            }
            if v.decls.is_empty() {
                done[i] = ast::Stmt::Empty(ast::EmptyStmt { span: v.span });
            }
        }
    }
}

pub(super) fn rewrite(body: &mut [ast::ModuleItem]) {
    let mut generic = Generic::default();
    body.iter().for_each(|i| i.visit_with(&mut generic));
    if !generic.0.is_empty() {
        let mut all = TakenOut { generic: generic.0 };
        body.iter_mut().for_each(|i| i.visit_mut_with(&mut all));
        // Those of the file: a function above can use them too.
        for i in 0..body.len() {
            for k in 0.. {
                let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = &body[i] else { break };
                let Some(d) = v.decls.get(k) else { break };
                let Some(mut swap) = all.taken(d).filter(|_| v.kind != ast::VarDeclKind::Var) else { continue };
                let mut names = Names::default();
                body.iter().for_each(|i| i.visit_with(&mut names));
                let count = |n: &str| names.0.iter().filter(|m| *m == n).count();
                if count(&swap.name) != 1 || swap.of.obj.as_ident().is_none_or(|i| count(&i.sym) > 1) {
                    continue;
                }
                if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = &mut body[i] {
                    // It stays in place, so that the others keep their numbers.
                    v.decls[k].init = Some(swap.of.obj.clone());
                }
                body.iter_mut().for_each(|i| i.visit_mut_with(&mut swap));
            }
        }
    }
}
