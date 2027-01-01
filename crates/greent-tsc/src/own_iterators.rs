//! `class A extends Iterator` in JavaScript, `Iterator.from(x)` and
//! `x instanceof Iterator`. Such a class gets the methods of iterators as its
//! own ones, which go through an iterator of the library.

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::{objects::prop_name, strip, typed_proxies::parsed};

/// The method `$isIterator` says that an object is of such a class.
const TEST: &str = "(((x) => __isIterator(x) || __kind(x) === 7 && x.$isIterator !== undefined)())";

pub(super) const METHODS: &str = r#"class {
    [Symbol.iterator]() { return this; }
    map(f) { return __iteratorFrom(this).map(f); }
    filter(f) { return __iteratorFrom(this).filter(f); }
    flatMap(f) { return __iteratorFrom(this).flatMap(f); }
    take(n) { return __iteratorFrom(this).take(n); }
    drop(n) { return __iteratorFrom(this).drop(n); }
    some(f) { return __iteratorFrom(this).some(f); }
    every(f) { return __iteratorFrom(this).every(f); }
    find(f) { return __iteratorFrom(this).find(f); }
    forEach(f) { __iteratorFrom(this).forEach(f); }
    toArray() { return __iteratorFrom(this).toArray(); }
    reduce(f, ...a) { return a.length > 0 ? __iteratorFrom(this).reduce(f, a[0]) : __iteratorFrom(this).reduce(f); }
    $isIterator() { return true; }
}"#;

struct Iterators;

fn is_iterator(e: &ast::Expr) -> bool {
    matches!(strip(e), ast::Expr::Ident(i) if &*i.sym == "Iterator")
}

fn is_super(s: &ast::Stmt) -> bool {
    matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Super(_), .. })))
}

/// The name of a member, also `[Symbol.iterator]`.
fn name(m: &ast::ClassMember) -> Option<String> {
    match m {
        ast::ClassMember::Method(ast::ClassMethod { key: ast::PropName::Computed(k), is_static: false, .. }) => match strip(&k.expr) {
            ast::Expr::Member(m) if super::is_member(&ast::Callee::Expr(Box::new(ast::Expr::Member(m.clone()))), "Symbol", "iterator") => Some("[iterator]".into()),
            _ => None,
        },
        ast::ClassMember::Method(m) if !m.is_static => prop_name(&m.key),
        ast::ClassMember::ClassProp(p) if !p.is_static => prop_name(&p.key),
        _ => None,
    }
}

impl VisitMut for Iterators {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        if !c.super_class.as_deref().is_some_and(is_iterator) {
            return;
        }
        for m in &mut c.body {
            if let ast::ClassMember::Constructor(ast::Constructor { body: Some(b), .. }) = m {
                b.stmts.retain(|s| !is_super(s));
            }
        }
        c.super_class = None;
        let own: Vec<String> = c.body.iter().filter_map(name).collect();
        let ast::Expr::Class(more) = parsed(METHODS, c.span) else { return };
        c.body.extend(more.class.body.into_iter().filter(|m| !name(m).is_some_and(|n| own.contains(&n))));
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        match e {
            ast::Expr::Call(c) if super::is_member(&c.callee, "Iterator", "from") && c.args.len() == 1 => {
                c.callee = ast::Callee::Expr(Box::new(super::records::ident("__iteratorFrom", c.span)));
            }
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && is_iterator(&b.right) => {
                let ast::Expr::Paren(mut test) = parsed(TEST, b.span) else { return };
                if let ast::Expr::Call(c) = &mut *test.expr {
                    c.args = vec![super::records::arg((*b.left).clone())];
                }
                *e = ast::Expr::Paren(test);
            }
            _ => {}
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    if !super::undeclared::declared_in(m).contains("Iterator") {
        m.visit_mut_with(&mut Iterators);
    }
}
