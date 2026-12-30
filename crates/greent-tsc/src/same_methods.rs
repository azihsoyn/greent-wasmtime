//! `x.m === P.prototype.m` in JavaScript: whether `x` has the method `m` of
//! the class `P`. Methods are no values with an identity here, so it asks for
//! the class of `x`: an instance of the class that has that `m`, and not of
//! one below it that has another `m`.
//!
//! `["a", "b"].every(m => this[m] === P.prototype[m])` becomes one comparison
//! for each name first, also with `P.prototype` in a variable.
use super::{objects::prop_name, strip};
use std::collections::{HashMap, HashSet};
use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let mut all = Classes::default();
    files.iter().for_each(|f| f.visit_with(&mut all));
    if !all.prototypes {
        return;
    }
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Named));
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Same(&all)));
}

/// The `P` in `P.prototype`.
fn prototype(e: &ast::Expr) -> Option<&ast::Ident> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "prototype" => obj.as_ident(),
        _ => None,
    }
}

/// Whether something is a member of a prototype.
struct Has(bool);

impl Visit for Has {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.0 |= prototype(&m.obj).is_some();
        m.visit_children_with(self);
    }
}

#[derive(Default)]
struct Classes {
    /// The parent and the methods of each class, by name.
    classes: HashMap<String, (Option<String>, HashSet<String>)>,
    /// Methods of classes without a name or with a computed parent, and names
    /// that are stored in objects.
    unclear: HashSet<String>,
    /// Names that some object may have for itself.
    stored: HashSet<String>,
    prototypes: bool,
}

impl Classes {
    fn add(&mut self, name: Option<&ast::Ident>, c: &ast::Class) {
        let methods = c.body.iter().filter_map(|m| match m {
            ast::ClassMember::Method(m) if !m.is_static => prop_name(&m.key),
            _ => None,
        });
        for m in &c.body {
            if let ast::ClassMember::ClassProp(p) = m {
                self.unclear.extend(prop_name(&p.key).filter(|_| !p.is_static));
            }
        }
        let parent = c.super_class.as_deref().map(|p| p.as_ident().map(|i| i.sym.to_string()));
        match (name, parent) {
            (Some(n), parent @ (None | Some(Some(_)))) if !self.classes.contains_key(&*n.sym) => {
                self.classes.insert(n.sym.to_string(), (parent.flatten(), methods.collect()));
            }
            _ => self.unclear.extend(methods),
        }
    }

    /// The class that has the `m` of instances of `p`.
    fn owner(&self, p: &str, m: &str) -> Option<&str> {
        let (mut at, mut far) = (self.classes.get_key_value(p)?, 0);
        while !at.1 .1.contains(m) {
            at = self.classes.get_key_value(at.1 .0.as_deref()?)?;
            far += 1;
            if far > self.classes.len() {
                return None;
            }
        }
        Some(at.0)
    }

    /// The nearest classes below `p` that have another `m`, in order.
    fn below(&self, p: &str, m: &str) -> Vec<&str> {
        let mut found: Vec<&str> = self.classes.iter().filter(|(_, c)| c.1.contains(m)).filter(|(_, c)| c.0.as_deref().and_then(|q| self.owner(q, m)) == Some(p)).map(|(q, _)| &**q).collect();
        found.sort_unstable();
        found
    }
}

impl Visit for Classes {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.add(Some(&c.ident), &c.class);
        c.visit_children_with(self);
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        self.add(None, &c.class);
        c.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. })) = &a.left {
            // `this.m = this.m.bind(this)` hides the method of one object.
            let mut has = Has(false);
            a.right.visit_with(&mut has);
            let to = if has.0 || prototype(obj).is_some() { &mut self.unclear } else { &mut self.stored };
            to.insert(p.sym.to_string());
        }
        a.visit_children_with(self);
    }
    fn visit_key_value_prop(&mut self, kv: &ast::KeyValueProp) {
        // `{ m: P.prototype.m }`
        if matches!(strip(&kv.value), ast::Expr::Member(m) if prototype(&m.obj).is_some()) {
            self.unclear.extend(prop_name(&kv.key));
        }
        kv.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.prototypes |= matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype");
        m.visit_children_with(self);
    }
}

/// Puts `with` in place of the variable `name`, and `x[name]` as `x.with` for
/// a string.
struct Put<'a> {
    name: &'a str,
    with: ast::Expr,
}

impl VisitMut for Put<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if matches!(e, ast::Expr::Ident(i) if &*i.sym == self.name) {
            *e = self.with.clone();
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if &*i.sym == self.name {
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(i.clone().into()), value: Box::new(self.with.clone()) });
                return;
            }
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        if let (ast::MemberProp::Computed(c), ast::Expr::Lit(ast::Lit::Str(s))) = (&m.prop, &self.with) {
            if matches!(strip(&c.expr), ast::Expr::Ident(i) if &*i.sym == self.name) {
                if let Some(s) = s.value.as_str() {
                    m.prop = ast::MemberProp::Ident(ast::IdentName::new(s.into(), c.span));
                }
            }
        }
        m.visit_mut_children_with(self);
    }
}

/// How often a name is declared, and whether something stores in it.
struct Bound<'a> {
    name: &'a str,
    declared: usize,
    stored: bool,
}

impl Visit for Bound<'_> {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.declared += usize::from(&*i.id.sym == self.name);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.declared += usize::from(&*p.key.id.sym == self.name);
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.declared += usize::from(&*f.ident.sym == self.name);
        f.visit_children_with(self);
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        self.stored |= matches!(t, ast::SimpleAssignTarget::Ident(i) if &*i.id.sym == self.name);
        t.visit_children_with(self);
    }
}

/// `let proto = P.prototype;` and `[...].every(m => ...)`.
struct Named;

impl VisitMut for Named {
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        let mut at = 0;
        while at < b.stmts.len() {
            let found = match &b.stmts[at] {
                ast::Stmt::Decl(ast::Decl::Var(v)) => match &v.decls[..] {
                    [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(init), .. }] if prototype(init).is_some() => Some((i.id.sym.to_string(), (**init).clone())),
                    _ => None,
                },
                _ => None,
            };
            let Some((name, with)) = found else {
                at += 1;
                continue;
            };
            let mut bound = Bound { name: &name, declared: 0, stored: false };
            b.visit_with(&mut bound);
            if bound.declared == 1 && !bound.stored {
                b.stmts.remove(at);
                b.visit_mut_with(&mut Put { name: &name, with });
            } else {
                at += 1;
            }
        }
        b.visit_mut_children_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let Some(new) = each(e) {
            *e = new;
        }
    }
}

/// Whether something in an expression is `P.prototype[name]`.
struct Reads<'a>(&'a str, bool);

impl Visit for Reads<'_> {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.1 |= prototype(&m.obj).is_some() && matches!(&m.prop, ast::MemberProp::Computed(c) if matches!(strip(&c.expr), ast::Expr::Ident(i) if &*i.sym == self.0));
        m.visit_children_with(self);
    }
}

fn each(e: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(f), args, .. }) = e else { return None };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(how), .. }) = strip(f) else { return None };
    let op = match &*how.sym {
        "every" => ast::BinaryOp::LogicalAnd,
        "some" => ast::BinaryOp::LogicalOr,
        _ => return None,
    };
    let (ast::Expr::Array(names), [f]) = (strip(obj), &args[..]) else { return None };
    let ast::Expr::Arrow(f) = strip(&f.expr) else { return None };
    let ([ast::Pat::Ident(x)], ast::ArrowFunctionBody::Expr(body)) = (&f.params[..], &*f.body) else { return None };
    let mut reads = Reads(&x.id.sym, false);
    body.visit_with(&mut reads);
    if !reads.1 {
        return None;
    }
    let mut all = Vec::new();
    for n in &names.elems {
        let ast::Expr::Lit(ast::Lit::Str(_)) = &*n.as_ref()?.expr else { return None };
        let mut one = (**body).clone();
        one.visit_mut_with(&mut Put { name: &x.id.sym, with: (*n.as_ref()?.expr).clone() });
        all.push(one);
    }
    let all = all.into_iter().reduce(|a, b| ast::Expr::Bin(ast::BinExpr { span: *span, op, left: Box::new(a), right: Box::new(b) }))?;
    Some(ast::Expr::Paren(ast::ParenExpr { span: *span, expr: Box::new(all) }))
}

/// `x` in `x[Symbol.matchAll] === RegExp.prototype[Symbol.matchAll]`: whether
/// a regular expression has the methods of all, as no class extends `RegExp`.
fn of_regexp(of: &ast::Expr, x: &ast::Expr) -> Option<ast::Expr> {
    fn symbol(e: &ast::Expr) -> Option<(&ast::Expr, &str)> {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(k), .. }) = strip(e) else { return None };
        let ast::Expr::Member(ast::MemberExpr { obj: s, prop: ast::MemberProp::Ident(name), .. }) = strip(&k.expr) else { return None };
        (s.is_ident_ref_to("Symbol") && matches!(&*name.sym, "match" | "matchAll" | "replace" | "search" | "split")).then_some((&**obj, &*name.sym))
    }
    let ((of, a), (x, b)) = (symbol(of)?, symbol(x)?);
    (a == b && prototype(of).is_some_and(|p| &*p.sym == "RegExp") && prototype(x).is_none()).then(|| x.clone())
}

/// Those comparisons of a file as `x instanceof RegExp`.
pub(super) struct OfRegExp;

impl VisitMut for OfRegExp {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let span = e.span();
        let ast::Expr::Bin(b) = e else { return };
        let same = match b.op {
            ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq => true,
            ast::BinaryOp::NotEqEq | ast::BinaryOp::NotEq => false,
            _ => return,
        };
        let Some(x) = of_regexp(&b.right, &b.left).or_else(|| of_regexp(&b.left, &b.right)) else { return };
        let is = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: Box::new(x), right: Box::new(super::records::ident("RegExp", span)) });
        let is = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(is) });
        *e = if same { is } else { ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(is) }) };
    }
}

struct Same<'c>(&'c Classes);

impl Same<'_> {
    /// `x`, and the test for it, of `x.m === P.prototype.m`.
    fn test(&self, of: &ast::Expr, x: &ast::Expr, span: Span) -> Option<ast::Expr> {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(m), .. }) = strip(of) else { return None };
        let p = prototype(obj)?;
        let ast::Expr::Member(ast::MemberExpr { obj: x, prop: ast::MemberProp::Ident(n), .. }) = strip(x) else { return None };
        if n.sym != m.sym || !super::untyped::plain(x) || prototype(x).is_some() || self.0.unclear.contains(&*m.sym) {
            return None;
        }
        let owner = self.0.owner(&p.sym, &m.sym)?;
        let is = |q: &str| {
            let right = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(q.into(), span)));
            ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: x.clone(), right })
        };
        let paren = |e| Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(e) }));
        let mut test = is(owner);
        for q in self.0.below(owner, &m.sym) {
            let not = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: paren(is(q)) });
            test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::LogicalAnd, left: Box::new(test), right: Box::new(not) });
        }
        if self.0.stored.contains(&*m.sym) {
            let ident = |n: &str| Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(n.into(), span)));
            let callee = ast::MemberExpr { span, obj: ident("Object"), prop: ast::MemberProp::Ident(ast::IdentName::new("hasOwn".into(), span)) };
            let args = [(**x).clone(), super::records::text(&m.sym, span)].map(super::records::arg).to_vec();
            let has = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(callee))), args, ..Default::default() });
            let not = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(has) });
            test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::LogicalAnd, left: Box::new(test), right: Box::new(not) });
        }
        Some(*paren(test))
    }
}

impl VisitMut for Same<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let span = e.span();
        let ast::Expr::Bin(b) = e else { return };
        let same = match b.op {
            ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq => true,
            ast::BinaryOp::NotEqEq | ast::BinaryOp::NotEq => false,
            _ => return,
        };
        let Some(test) = self.test(&b.right, &b.left, span).or_else(|| self.test(&b.left, &b.right, span)) else { return };
        *e = if same { test } else { ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(test) }) };
    }
}
