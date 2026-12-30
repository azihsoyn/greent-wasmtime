//! `function getBuffer() { return globalThis.Buffer; }` in JavaScript: a call
//! of it is the class itself, as a class of the language is not a value that
//! has all its static members.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// The class that a function without parameters gives.
fn given(f: &ast::Function, own: &std::collections::HashSet<String>) -> Option<ast::Ident> {
    let ([], Some(body), false, false) = (&f.params[..], &f.body, f.is_async, f.is_generator) else { return None };
    let [ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] = &body.stmts[..] else { return None };
    let name = match strip(e) {
        ast::Expr::Ident(i) => i,
        ast::Expr::Member(m) => match (&*m.obj, &m.prop) {
            (ast::Expr::Ident(g), ast::MemberProp::Ident(p)) if &*g.sym == "globalThis" && !own.contains("globalThis") => &ast::Ident::from(p.clone()),
            _ => return None,
        },
        _ => return None,
    };
    let class = matches!(&*name.sym, "Buffer" | "Uint8Array" | "TextEncoder" | "TextDecoder" | "URL" | "URLSearchParams");
    (class && !own.contains(&*name.sym)).then(|| name.clone())
}

/// How often each of the functions is used, and how often it is called.
struct Uses<'g>(&'g HashMap<String, ast::Ident>, HashMap<String, (usize, usize)>);

impl Visit for Uses<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        if self.0.contains_key(&*i.sym) {
            self.1.entry(i.sym.to_string()).or_default().0 += 1;
        }
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        c.visit_children_with(self);
        if let Some(n) = called(c).filter(|n| self.0.contains_key(*n)) {
            self.1.entry(n.to_string()).or_default().1 += 1;
        }
    }
}

fn called(c: &ast::CallExpr) -> Option<&str> {
    match &c.callee {
        ast::Callee::Expr(f) if c.args.is_empty() => f.as_ident().map(|i| &*i.sym),
        _ => None,
    }
}

struct Put(HashMap<String, ast::Ident>);

impl VisitMut for Put {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = &*e else { return };
        if let Some(class) = called(c).and_then(|n| self.0.get(n)) {
            *e = ast::Expr::Ident(ast::Ident { span: c.span, ..class.clone() });
        }
    }
}

/// `"Buffer" in globalThis`, and `const { Buffer } = globalThis`.
struct Names<'n>(&'n std::collections::HashSet<String>, HashMap<String, usize>);

/// How often each name is declared.
#[derive(Default)]
struct Declared(HashMap<String, usize>);

impl Visit for Declared {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        *self.0.entry(i.id.sym.to_string()).or_default() += 1;
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        *self.0.entry(p.key.id.sym.to_string()).or_default() += 1;
        p.value.visit_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        *self.0.entry(f.ident.sym.to_string()).or_default() += 2;
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        *self.0.entry(c.ident.sym.to_string()).or_default() += 2;
        c.visit_children_with(self);
    }
}

impl Names<'_> {
    fn is_global(&self, e: &ast::Expr) -> bool {
        matches!(strip(e), ast::Expr::Ident(g) if matches!(&*g.sym, "globalThis" | "global") && !self.0.contains(&*g.sym))
    }
}

impl VisitMut for Names<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        // `globalThis?.process`
        if let ast::Expr::OptChain(ast::OptChainExpr { optional: true, base, .. }) = e {
            if let ast::OptChainBase::Member(m) = &**base {
                if self.is_global(&m.obj) {
                    *e = ast::Expr::Member(m.clone());
                }
            }
        }
        // `globalThis.process`, which is imported where its name is used.
        if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), span }) = &*e {
            if &*p.sym == "process" && self.is_global(obj) && !self.1.contains_key("process") && !self.0.contains("process") {
                *e = ast::Expr::Ident(ast::Ident::new_no_ctxt("process".into(), *span));
                return;
            }
        }
        let ast::Expr::Bin(b) = &*e else { return };
        if b.op == ast::BinaryOp::In && self.is_global(&b.right) {
            if matches!(strip(&b.left), ast::Expr::Lit(ast::Lit::Str(x)) if x.value.as_str().is_some_and(super::undeclared::of_node)) {
                *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: b.span, value: true }));
            }
        }
    }
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        v.visit_mut_children_with(self);
        let mut all = Vec::new();
        for mut d in std::mem::take(&mut v.decls) {
            if let (ast::Pat::Object(o), Some(true)) = (&mut d.name, d.init.as_deref().map(|e| self.is_global(e))) {
                if !matches!(o.props.last(), Some(ast::ObjectPatProp::Rest(_))) {
                    o.props.retain(|p| {
                        let (name, to) = match p {
                            ast::ObjectPatProp::KeyValue(kv) => (super::objects::prop_name(&kv.key), (*kv.value).clone()),
                            ast::ObjectPatProp::Assign(a) => (Some(a.key.id.sym.to_string()), ast::Pat::Ident(a.key.clone())),
                            ast::ObjectPatProp::Rest(_) => return true,
                        };
                        let Some(name) = name.filter(|n| super::undeclared::of_node(n)) else { return true };
                        let ast::Pat::Ident(id) = &to else { return true };
                        // `const { Buffer } = globalThis` changes nothing.
                        if *id.id.sym == *name && self.1.get(&name) == Some(&1) {
                            return false;
                        }
                        if self.0.contains(&name) {
                            return true;
                        }
                        let init = Some(Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), d.span))));
                        all.push(ast::VarDeclarator { span: d.span, name: to, init, definite: false });
                        false
                    });
                    if o.props.is_empty() {
                        continue;
                    }
                }
            }
            all.push(d);
        }
        v.decls = all;
    }
}

pub(super) fn rewrite(module: &mut ast::Module) {
    let own = super::undeclared::declared_in(module);
    let mut declared = Declared::default();
    module.visit_with(&mut declared);
    module.visit_mut_with(&mut Names(&own, declared.0));
    let mut found = HashMap::new();
    for i in &module.body {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) = i {
            if let Some(class) = given(&f.function, &own) {
                found.insert(f.ident.sym.to_string(), class);
            }
        }
    }
    if found.is_empty() {
        return;
    }
    let mut uses = Uses(&found, HashMap::new());
    module.visit_with(&mut uses);
    let uses = uses.1;
    // Its declaration is the only use that is no call.
    found.retain(|n, _| uses.get(n).is_some_and(|(all, calls)| *all == calls + 1));
    module.body.retain(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) if found.contains_key(&*f.ident.sym)));
    module.visit_mut_with(&mut Put(found));
}
