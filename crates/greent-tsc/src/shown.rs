//! `for...in` over an object whose prototype got its members by stores, in
//! JavaScript:
//!
//! ```js
//! function P() { this.a = 1; }
//! P.prototype.m = function () {};
//! for (const k in new P()) { ... } // a, m
//! ```
//!
//! `prototypes.rs` makes a class of `P`, and marks such members. Loops that
//! only take the object's own properties are left as they are.

use std::collections::HashMap;

use swc_common::{Spanned, DUMMY_SP};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

const SHOWN: &str = "__shownIn";

/// In a class, says that the prototype has a `constructor` that was stored.
pub(super) fn constructor() -> ast::ClassMember {
    ast::ClassMember::Empty(ast::EmptyStmt { span: DUMMY_SP })
}

/// Whether `e` asks for a property of the object itself.
fn asks_own(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd => asks_own(&b.left) || asks_own(&b.right),
        ast::Expr::Call(c) => {
            let ast::Callee::Expr(f) = &c.callee else { return false };
            let own = |n: &str| matches!(n, "hasOwn" | "hasOwnProperty" | "has" | "__hasOwn" | "hasOwnProp");
            match strip(f) {
                ast::Expr::Ident(i) => own(&i.sym),
                // `hasOwnProperty.call(x, k)`
                ast::Expr::Member(m) => match &m.prop {
                    ast::MemberProp::Ident(p) if &*p.sym == "call" => match strip(&m.obj) {
                        ast::Expr::Ident(i) => own(&i.sym),
                        ast::Expr::Member(m) => matches!(&m.prop, ast::MemberProp::Ident(p) if own(&p.sym)),
                        _ => false,
                    },
                    ast::MemberProp::Ident(p) => matches!(&*p.sym, "hasOwn" | "hasOwnProperty"),
                    _ => false,
                },
                _ => false,
            }
        }
        _ => false,
    }
}

/// Whether the loop does nothing with the others.
fn only_own(s: &ast::Stmt) -> bool {
    match s {
        ast::Stmt::Block(b) if b.stmts.len() == 1 => only_own(&b.stmts[0]),
        ast::Stmt::Block(b) => match b.stmts.first() {
            // `if (!own) continue;`
            Some(ast::Stmt::If(i)) => {
                let next = |s: &ast::Stmt| match s {
                    ast::Stmt::Continue(c) => c.label.is_none(),
                    ast::Stmt::Block(b) => matches!(&b.stmts[..], [ast::Stmt::Continue(c)] if c.label.is_none()),
                    _ => false,
                };
                matches!(strip(&i.test), ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang && matches!(strip(&u.arg), ast::Expr::Call(_)) && asks_own(&u.arg)) && next(&i.cons)
            }
            _ => false,
        },
        ast::Stmt::If(i) => i.alt.is_none() && asks_own(&i.test),
        _ => false,
    }
}

struct Loops(bool);

impl VisitMut for Loops {
    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        f.visit_mut_children_with(self);
        if only_own(&f.body) || matches!(strip(&f.right), ast::Expr::Object(_) | ast::Expr::Array(_)) {
            return;
        }
        self.0 = true;
        let span = f.right.span();
        let x = std::mem::replace(&mut f.right, Box::new(ast::Expr::Invalid(ast::Invalid { span })));
        f.right = Box::new(super::this::call(SHOWN, vec![*x], span));
    }
}

#[derive(Default)]
struct Classes {
    /// The parent of each, and the names that its prototype shows.
    all: HashMap<String, (Option<String>, Vec<String>)>,
    order: Vec<String>,
}

impl Visit for Classes {
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let mut names = Vec::new();
        for m in &c.class.body {
            let name = match m {
                ast::ClassMember::Method(m) if m.is_override && !m.is_static => {
                    // `%x` is a value that instances can hide (`proto_values.rs`).
                    let own = |n: String| if m.kind == ast::MethodKind::Getter { n.strip_prefix('%').map_or(n.clone(), str::to_string) } else { n };
                    let own = |n: String| own(n.strip_suffix(super::own_methods::OWN).map_or(n.clone(), str::to_string));
                    super::objects::prop_name(&m.key).map(own).filter(|n| !n.starts_with(['@', '%']))
                }
                ast::ClassMember::Empty(e) if e.span == DUMMY_SP => Some("constructor".to_string()),
                _ => None,
            };
            names.extend(name.filter(|n| !names.contains(n)));
        }
        let parent = match c.class.super_class.as_deref().map(strip) {
            Some(ast::Expr::Ident(i)) => Some(i.sym.to_string()),
            _ => None,
        };
        self.order.push(c.ident.sym.to_string());
        self.all.insert(c.ident.sym.to_string(), (parent, names));
    }
}

impl Classes {
    /// How many classes are above `c`, and the names of all.
    fn of(&self, c: &str) -> (usize, Vec<String>) {
        let (mut far, mut names, mut at) = (0, Vec::new(), Some(c));
        while let Some((parent, own)) = at.and_then(|c| self.all.get(c)).filter(|_| far < 100) {
            for n in own {
                if !names.contains(n) {
                    names.push(n.clone());
                }
            }
            far += 1;
            at = parent.as_deref();
        }
        (far, names)
    }
}

/// The source of the function that the loops then ask, with `$C0` and so on
/// for the classes.
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) -> Option<(String, Vec<String>)> {
    let mut classes = Classes::default();
    files.iter().for_each(|f| f.visit_with(&mut classes));
    let mut found: Vec<(usize, &String, Vec<String>)> = classes.order.iter().map(|c| (classes.of(c), c)).filter(|((_, n), _)| !n.is_empty()).map(|((far, n), c)| (far, c, n)).collect();
    // What prototypes get as the program runs (`grown.rs`).
    let late = super::grown::protos(files);
    if found.is_empty() && !late {
        return None;
    }
    let mut loops = Loops(false);
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut loops));
    if !loops.0 {
        return None;
    }
    // Those that extend others first.
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    let mut text = format!("function {SHOWN}(x: any): any {{\n");
    for (k, (_, _, names)) in found.iter().enumerate() {
        let names: Vec<String> = names.iter().map(|n| format!("{n:?}")).collect();
        text.push_str(&format!("  if (x instanceof $C{k}) return __withShown(x, [{}]{});\n", names.join(", "), if late { ".concat(__lateKeys(x))" } else { "" }));
    }
    if late {
        text.push_str("  const late = __lateKeys(x);\n  if (late.length > 0) return __withShown(x, late);\n");
    }
    text.push_str("  return x;\n}\n");
    Some((text, found.into_iter().map(|f| f.1.clone()).collect()))
}
