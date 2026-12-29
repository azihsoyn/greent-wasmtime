//! The `name` and `length` of functions: a function without a name has that
//! of the variable or property it is first stored in.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

/// The name of each function that has one, and how many parameters come before
/// the first with a default value, by where the function starts; and the
/// latter by the names of declared functions. 65,536 times the kind is added
/// to the number: 1 for an async function, 2 for a generator, 3 for both.
#[derive(Default)]
pub(super) struct Functions(pub(super) HashMap<u32, (String, usize)>, pub(super) HashMap<String, usize>);

fn count<'p>(params: impl Iterator<Item = &'p ast::Pat>) -> usize {
    params.take_while(|p| !matches!(p, ast::Pat::Assign(_) | ast::Pat::Rest(_))).count()
}

impl Functions {
    fn add(&mut self, at: u32, name: &str, params: usize) {
        let new = self.0.entry(at).or_insert_with(|| (String::new(), params));
        if new.0.is_empty() {
            new.0 = name.to_string();
        }
    }

    fn function(&mut self, f: &ast::Function, name: &str) {
        let this = |p: &&ast::Pat| !matches!(p, ast::Pat::Ident(i) if &*i.id.sym == "this");
        let kind = f.is_async as usize + 2 * f.is_generator as usize;
        self.add(f.span.lo.0, name, count(f.params.iter().map(|p| &p.pat).filter(this)) + (kind << 16));
    }

    /// `name = value`
    fn stored(&mut self, name: &str, value: &ast::Expr) {
        match value {
            ast::Expr::Paren(p) => self.stored(name, &p.expr),
            ast::Expr::TsAs(a) => self.stored(name, &a.expr),
            ast::Expr::TsSatisfies(a) => self.stored(name, &a.expr),
            ast::Expr::TsNonNull(a) => self.stored(name, &a.expr),
            ast::Expr::Arrow(a) => {
                let bound = super::applied::of_bound(a, name).then(|| format!("bound {name}"));
                self.add(a.span.lo.0, bound.as_deref().unwrap_or(name), count(a.params.iter()) + ((a.is_async as usize) << 16));
            }
            ast::Expr::Fn(f) => self.function(&f.function, f.ident.as_ref().map_or(name, |i| &i.sym)),
            _ => {}
        }
    }
}

impl Visit for Functions {
    fn visit_expr(&mut self, e: &ast::Expr) {
        // Those that are stored nowhere come here first.
        e.visit_children_with(self);
        self.stored("", e);
        // `Math.max` as a value.
        if let ast::Expr::Member(ast::MemberExpr { span, obj, prop: ast::MemberProp::Ident(p) }) = e {
            if matches!(&**obj, ast::Expr::Ident(o) if matches!(&*o.sym, "Math" | "Object" | "JSON" | "Number" | "String" | "Array")) {
                let two = matches!(&*p.sym, "max" | "min" | "hypot" | "atan2" | "pow" | "imul" | "is" | "parse" | "parseInt");
                self.add(span.lo.0, &p.sym, 1 + two as usize);
            }
        }
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) {
            self.stored(&i.id.sym, init);
            // TypeScript makes some of these declarations.
            let known = match &**init {
                ast::Expr::Arrow(a) => self.0.get(&a.span.lo.0),
                ast::Expr::Fn(f) => self.0.get(&f.function.span.lo.0),
                _ => None,
            };
            if let Some(length) = known.map(|k| k.1) {
                self.1.entry(i.id.sym.to_string()).or_insert(length);
            }
        }
        d.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left {
            self.stored(&i.id.sym, &a.right);
        }
        a.visit_children_with(self);
    }
    fn visit_assign_pat(&mut self, a: &ast::AssignPat) {
        if let ast::Pat::Ident(i) = &*a.left {
            self.stored(&i.id.sym, &a.right);
        }
        a.visit_children_with(self);
    }
    fn visit_assign_pat_prop(&mut self, a: &ast::AssignPatProp) {
        if let Some(value) = &a.value {
            self.stored(&a.key.id.sym, value);
        }
        a.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        match p {
            ast::Prop::KeyValue(kv) => {
                if let Some(name) = super::objects::prop_name(&kv.key) {
                    self.stored(&name, &kv.value);
                }
            }
            ast::Prop::Method(m) => self.function(&m.function, &super::objects::prop_name(&m.key).unwrap_or_default()),
            _ => {}
        }
        p.visit_children_with(self);
    }
    fn visit_class_prop(&mut self, p: &ast::ClassProp) {
        if let (Some(name), Some(value)) = (super::objects::prop_name(&p.key), &p.value) {
            self.stored(&name, value);
        }
        p.visit_children_with(self);
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        self.function(&m.function, &super::objects::prop_name(&m.key).unwrap_or_default());
        m.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.function(&f.function, &f.ident.sym);
        self.1.insert(f.ident.sym.to_string(), self.0[&f.function.span.lo.0].1);
        f.visit_children_with(self);
    }
}

/// Names the functions that are stored under symbols, once the keys of those
/// are known (`symbols.rs`).
pub(super) struct UnderSymbols<'a>(pub(super) &'a mut Functions);

/// `[iterator]`, for the key of a symbol.
fn of_symbol(key: &ast::PropName) -> Option<String> {
    let ast::PropName::Ident(i) = key else { return None };
    let name = Some(super::symbols::description(&i.sym)).filter(|_| super::symbols::is_key(&i.sym))?;
    Some(if name.is_empty() { name } else { format!("[{name}]") })
}

impl Visit for UnderSymbols<'_> {
    fn visit_prop(&mut self, p: &ast::Prop) {
        match p {
            ast::Prop::KeyValue(kv) => of_symbol(&kv.key).iter().for_each(|n| self.0.stored(n, &kv.value)),
            ast::Prop::Method(m) => of_symbol(&m.key).iter().for_each(|n| self.0.function(&m.function, n)),
            _ => {}
        }
        p.visit_children_with(self);
    }
    fn visit_class_prop(&mut self, p: &ast::ClassProp) {
        if let (Some(name), Some(value)) = (of_symbol(&p.key), &p.value) {
            self.0.stored(&name, value);
        }
        p.visit_children_with(self);
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        of_symbol(&m.key).iter().for_each(|n| self.0.function(&m.function, n));
        m.visit_children_with(self);
    }
}
