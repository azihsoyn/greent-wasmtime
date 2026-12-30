//! Constants that name the strings and numbers which tell the members of a
//! union apart:
//!
//! ```ts
//! const ADD = "add";
//! type Action = { type: typeof ADD; n: number } | ...;
//! switch (action.type) { case ADD: ... }
//! ```
//!
//! The rest of the compiler looks for literals there, so the names become
//! their values: in types, in `case`s, in comparisons, and as fields of object
//! literals. The same goes for the members of `const Kind = { ... } as const`.
//! This runs for each file, and again for the whole program, for constants of
//! other files.

use std::collections::{HashMap, HashSet};

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

#[derive(Default)]
struct Names {
    /// The constants, by name.
    values: HashMap<String, ast::Lit>,
    /// The members of the constant objects.
    members: HashMap<String, HashMap<String, ast::Lit>>,
    /// The constants with the names of methods: `class C { [K]() { ... } }`.
    keys: HashSet<String>,
}

/// Finds those.
struct Keys<'n>(&'n mut HashSet<String>);

impl Visit for Keys<'_> {
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        if let ast::PropName::Computed(c) = &m.key {
            self.0.extend(strip(&c.expr).as_ident().map(|i| i.sym.to_string()));
        }
        m.visit_children_with(self);
    }
}

fn literal(e: &ast::Expr) -> Option<&ast::Lit> {
    match strip(e) {
        ast::Expr::Lit(l @ (ast::Lit::Str(_) | ast::Lit::Num(_))) => Some(l),
        ast::Expr::TsConstAssertion(a) => literal(&a.expr),
        _ => None,
    }
}

impl Names {
    fn add(&mut self, v: &ast::VarDecl) {
        if v.kind != ast::VarDeclKind::Const {
            return;
        }
        for d in &v.decls {
            let (ast::Pat::Ident(name), Some(init)) = (&d.name, d.init.as_deref()) else { continue };
            // `const x: number = 1` is any number.
            if name.type_ann.as_ref().is_some_and(|t| !t.type_ann.is_ts_lit_type()) {
                continue;
            }
            let name = name.id.sym.to_string();
            if let Some(l) = literal(init) {
                self.values.insert(name, l.clone());
            } else if let ast::Expr::TsConstAssertion(a) = strip(init) {
                let ast::Expr::Object(o) = strip(&a.expr) else { continue };
                let member = |p: &ast::PropOrSpread| {
                    let ast::PropOrSpread::Prop(p) = p else { return None };
                    let ast::Prop::KeyValue(kv) = &**p else { return None };
                    let key = match &kv.key {
                        ast::PropName::Ident(i) => i.sym.to_string(),
                        ast::PropName::Str(s) => s.value.to_string_lossy().into_owned(),
                        _ => return None,
                    };
                    Some((key, literal(&kv.value)?.clone()))
                };
                if let Some(all) = o.props.iter().map(member).collect::<Option<HashMap<_, _>>>() {
                    self.members.insert(name, all);
                }
            }
        }
    }

    fn named(&self, e: &ast::Expr) -> Option<ast::Lit> {
        match strip(e) {
            // One that could be read before it is there says so (`tdz.rs`).
            ast::Expr::Ident(i) if i.optional => None,
            ast::Expr::Ident(i) => self.values.get(&*i.sym).cloned(),
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => {
                let ast::Expr::Ident(i) = strip(obj) else { return None };
                if i.optional {
                    return None;
                }
                self.members.get(&*i.sym)?.get(&*p.sym).cloned()
            }
            _ => None,
        }
    }

    fn put(&self, e: &mut ast::Expr) {
        if let Some(mut l) = self.named(e) {
            l.set_span(e.span());
            *e = ast::Expr::Lit(l);
        }
    }
}

/// Finds the constants, also those of functions and blocks: a name that is
/// declared once means the same everywhere.
struct Constants<'n>(&'n mut Names);

impl Visit for Constants<'_> {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        self.0.add(v);
        v.visit_children_with(self);
    }
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
}

/// How often each name is declared, wherever that is.
#[derive(Default)]
struct Declared(HashSet<String>, HashSet<String>);

impl Declared {
    fn add(&mut self, i: &ast::Ident) {
        if !self.0.insert(i.sym.to_string()) {
            self.1.insert(i.sym.to_string());
        }
    }
}

impl Visit for Declared {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.add(&i.id);
        i.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.add(&f.ident);
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.add(&c.ident);
        c.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        f.ident.iter().for_each(|i| self.add(i));
        f.visit_children_with(self);
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        c.ident.iter().for_each(|i| self.add(i));
        c.visit_children_with(self);
    }
    // The names of the parameters in a type declare nothing.
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
}

impl Names {
    fn key(&self, e: &ast::Expr) -> Option<ast::IdentName> {
        let ast::Expr::Ident(i) = strip(e) else { return None };
        match self.values.get(&*i.sym).filter(|_| self.keys.contains(&*i.sym)) {
            Some(ast::Lit::Str(s)) => Some(ast::IdentName::new(s.value.as_str()?.into(), i.span)),
            _ => None,
        }
    }
}

impl VisitMut for Names {
    fn visit_mut_prop_name(&mut self, p: &mut ast::PropName) {
        p.visit_mut_children_with(self);
        if let ast::PropName::Computed(c) = p {
            if let Some(s) = self.key(&c.expr) {
                *p = ast::PropName::Ident(s);
            }
        }
    }
    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        p.visit_mut_children_with(self);
        if let ast::MemberProp::Computed(c) = p {
            if let Some(s) = self.key(&c.expr) {
                *p = ast::MemberProp::Ident(s);
            }
        }
    }
    fn visit_mut_switch_case(&mut self, c: &mut ast::SwitchCase) {
        if let Some(t) = &mut c.test {
            self.put(t);
        }
        c.visit_mut_children_with(self);
    }
    fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
        use ast::BinaryOp as B;
        if matches!(b.op, B::EqEqEq | B::NotEqEq | B::EqEq | B::NotEq) {
            // Two constants are compared as they are.
            match (self.named(&b.left), self.named(&b.right)) {
                (Some(_), None) if literal(&b.right).is_none() => self.put(&mut b.left),
                (None, Some(_)) if literal(&b.left).is_none() => self.put(&mut b.right),
                _ => {}
            }
        }
        b.visit_mut_children_with(self);
    }
    fn visit_mut_key_value_prop(&mut self, p: &mut ast::KeyValueProp) {
        self.put(&mut p.value);
        p.visit_mut_children_with(self);
    }
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let ast::TsType::TsTypeQuery(q) = t else { return };
        let ast::TsTypeQueryExpr::TsEntityName(name) = &q.expr_name else { return };
        let found = match name {
            ast::TsEntityName::Ident(i) => self.values.get(&*i.sym),
            ast::TsEntityName::TsQualifiedName(n) => match &n.left {
                ast::TsEntityName::Ident(i) => self.members.get(&*i.sym).and_then(|all| all.get(&*n.right.sym)),
                _ => None,
            },
        };
        let lit = match found {
            Some(ast::Lit::Str(s)) => ast::TsLit::Str(s.clone()),
            Some(ast::Lit::Num(n)) => ast::TsLit::Number(n.clone()),
            _ => return,
        };
        *t = ast::TsType::TsLitType(ast::TsLitType { span: q.span, lit });
    }
}

/// `scripts` are the files of JavaScript, if there are any.
pub(super) fn rewrite(body: &mut [ast::ModuleItem], scripts: &mut [Vec<ast::Stmt>]) {
    let mut names = Names::default();
    body.iter().for_each(|i| i.visit_with(&mut Constants(&mut names)));
    scripts.iter().for_each(|f| f.visit_with(&mut Constants(&mut names)));
    if names.values.is_empty() && names.members.is_empty() {
        return;
    }
    // One that something else hides somewhere stays.
    let mut declared = Declared::default();
    body.iter().for_each(|i| i.visit_with(&mut declared));
    scripts.iter().for_each(|f| f.visit_with(&mut declared));
    names.values.retain(|n, _| !declared.1.contains(n));
    names.members.retain(|n, _| !declared.1.contains(n));
    let mut keys = HashSet::new();
    body.iter().for_each(|i| i.visit_with(&mut Keys(&mut keys)));
    names.keys = keys;
    body.iter_mut().for_each(|i| i.visit_mut_with(&mut names));
    scripts.iter_mut().for_each(|f| f.visit_mut_with(&mut names));
}
