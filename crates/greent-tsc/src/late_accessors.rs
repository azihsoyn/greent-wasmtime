//! `Object.defineProperty(x, "k", { get() { ... } })` in JavaScript for an
//! instance of a class. The table with what the instance has besides its
//! class (`grown.rs`) keeps the getter, also where the class has a field `k`,
//! as every error has a `message`. So a program that does this asks the
//! library for every `o.k`, which looks in that table first (its lines that
//! start with `//%6 `).

use std::collections::{BTreeSet, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{records::text, strip, this::call};

const GET: &str = "__lateGet";
const SET: &str = "__lateSet";
/// Holds the names in the library.
pub(super) const NAMES: &str = "const __lateNames = \"";

/// What such calls name, and whether there is any.
#[derive(Default)]
struct Find {
    names: BTreeSet<String>,
    any: bool,
}

/// Whether what describes a property can have a getter or setter.
fn accessor(e: &ast::Expr) -> bool {
    let ast::Expr::Object(o) = strip(e) else { return true };
    o.props.iter().any(|p| match p {
        ast::PropOrSpread::Spread(_) => true,
        ast::PropOrSpread::Prop(p) => match &**p {
            ast::Prop::Shorthand(i) => matches!(&*i.sym, "get" | "set"),
            ast::Prop::KeyValue(kv) => matches!(super::objects::prop_name(&kv.key).as_deref(), None | Some("get" | "set")),
            ast::Prop::Method(m) => matches!(super::objects::prop_name(&m.key).as_deref(), None | Some("get" | "set")),
            _ => true,
        },
    })
}

impl Visit for Find {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        c.visit_children_with(self);
        if !super::is_member(&c.callee, "Object", "defineProperty") {
            return;
        }
        let [x, k, about] = &c.args[..] else { return };
        let known = match strip(&x.expr) {
            ast::Expr::Object(_) => true,
            // A prototype.
            ast::Expr::Member(m) => matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype"),
            // One in the literal that `reflect.rs` takes apart.
            ast::Expr::Call(c) => super::is_member(&c.callee, "Object", "defineProperty") || super::is_member(&c.callee, "Object", "assign"),
            ast::Expr::Ident(i) => matches!(&*i.sym, "exports" | "module" | "globalThis"),
            _ => false,
        };
        if known || !accessor(&about.expr) {
            return;
        }
        self.any = true;
        if let ast::Expr::Lit(ast::Lit::Str(s)) = strip(&k.expr) {
            self.names.insert(s.value.to_string_lossy().into_owned());
        } else {
            // It can be one that errors and all objects have.
            self.names.extend(["message", "name", "toString", "valueOf"].map(str::to_string));
        }
    }
}

/// The classes and functions of the program, whose members are others.
struct Declared(HashSet<String>);

impl Visit for Declared {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.insert(c.ident.sym.to_string());
        c.class.visit_with(self);
    }
}

struct Rewrite {
    names: BTreeSet<String>,
    classes: HashSet<String>,
    /// Whether this is in a constructor, but in no function there.
    makes: bool,
}

impl Rewrite {
    fn of(&self, m: &ast::MemberExpr) -> Option<String> {
        let ast::MemberProp::Ident(p) = &m.prop else { return None };
        let other = matches!(&*m.obj, ast::Expr::Ident(i) if self.classes.contains(&*i.sym) || super::known::kind(&i.sym).is_some());
        // `C.prototype.k` is the method.
        let other = other || matches!(&*m.obj, ast::Expr::Member(of) if matches!(&of.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype"));
        (!other && self.names.contains(&*p.sym)).then(|| p.sym.to_string())
    }
}

impl VisitMut for Rewrite {
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        let before = std::mem::replace(&mut self.makes, true);
        c.visit_mut_children_with(self);
        self.makes = before;
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let before = std::mem::replace(&mut self.makes, false);
        f.visit_mut_children_with(self);
        self.makes = before;
    }
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        match c {
            // `o.k()`
            ast::Callee::Expr(f) => match &mut **f {
                ast::Expr::Member(m) => {
                    m.obj.visit_mut_with(self);
                    m.prop.visit_mut_with(self);
                }
                f => f.visit_mut_with(self),
            },
            c => c.visit_mut_children_with(self),
        }
    }
    fn visit_mut_unary_expr(&mut self, u: &mut ast::UnaryExpr) {
        match (u.op, &mut *u.arg) {
            (ast::UnaryOp::Delete, ast::Expr::Member(m)) => m.obj.visit_mut_with(self),
            _ => u.visit_mut_children_with(self),
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let span = e.span();
        let key = |k: &str| text(k, span);
        let plain = |x: &ast::Expr| matches!(x, ast::Expr::Ident(_) | ast::Expr::This(_));
        // `new` if `x` has a late `k`, and what is there otherwise. The
        // inference needs that to find the fields of classes.
        let either = |x: &ast::Expr, k: &str, new: ast::Expr, old: ast::Expr| {
            let test = Box::new(call("__lateHas", vec![x.clone(), key(k)], span));
            ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Cond(ast::CondExpr { span, test, cons: Box::new(new), alt: Box::new(old) })) })
        };
        // Once, in a variable: `(x => ...)(e)`.
        let once = |x: &ast::Expr, body: &dyn Fn(&ast::Expr) -> ast::Expr| {
            if plain(x) {
                return body(x);
            }
            let id = ast::Ident::new_no_ctxt("x$late".into(), span);
            let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(body(&ast::Expr::Ident(id.clone())))));
            let f = ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![ast::Pat::Ident(id.into())], body, ..Default::default() });
            let callee = ast::Callee::Expr(Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(f) })));
            ast::Expr::Call(ast::CallExpr { span, callee, args: vec![x.clone().into()], ..Default::default() })
        };
        let new = match &*e {
            // `o.k(...)`
            ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) => match strip(f) {
                ast::Expr::Member(m) => self.of(m).filter(|_| plain(&m.obj) || !waits(args)).map(|k| {
                    once(&m.obj, &|x| {
                        let mut old = e.clone();
                        if let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) = &mut old {
                            **f = ast::Expr::Member(ast::MemberExpr { obj: Box::new(x.clone()), ..m.clone() });
                        }
                        let elems = args.iter().cloned().map(Some).collect();
                        either(x, &k, call("__lateCall", vec![x.clone(), key(&k), ast::Expr::Array(ast::ArrayLit { span, elems })], span), old)
                    })
                }),
                _ => None,
            },
            ast::Expr::Member(m) => self.of(m).map(|k| {
                let new = |x: &ast::Expr| call(GET, vec![x.clone(), key(&k)], span);
                if plain(&m.obj) { either(&m.obj, &k, new(&m.obj), e.clone()) } else { new(&m.obj) }
            }),
            ast::Expr::Assign(a) => match &a.left {
                // The fields that a constructor gives values are those of the
                // class (`untyped.rs`).
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if self.makes && m.obj.is_this() => None,
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.of(m).filter(|_| plain(&m.obj) || !waits(&[a.right.clone().into()])).and_then(|k| {
                    let op = match a.op {
                        ast::AssignOp::Assign => None,
                        op => Some(op.to_update()?),
                    };
                    Some(once(&m.obj, &|x| {
                        let value = match op {
                            None => (*a.right).clone(),
                            Some(op) => {
                                let left = Box::new(call(GET, vec![x.clone(), key(&k)], span));
                                ast::Expr::Bin(ast::BinExpr { span, op, left, right: a.right.clone() })
                            }
                        };
                        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj: Box::new(x.clone()), ..m.clone() }));
                        let old = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Assign(ast::AssignExpr { left, ..a.clone() })) });
                        either(x, &k, call(SET, vec![x.clone(), key(&k), value], span), old)
                    }))
                }),
                _ => None,
            },
            _ => None,
        };
        if let Some(new) = new {
            *e = new;
        }
    }
}

/// Whether there is an `await` or `yield`, which cannot go into a function.
fn waits(args: &[ast::ExprOrSpread]) -> bool {
    struct Waits(bool);
    impl Visit for Waits {
        fn visit_await_expr(&mut self, _: &ast::AwaitExpr) {
            self.0 = true;
        }
        fn visit_yield_expr(&mut self, _: &ast::YieldExpr) {
            self.0 = true;
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    }
    let mut waits = Waits(false);
    args.visit_with(&mut waits);
    waits.0
}

/// Rewrites the uses of such names. Gives the names, or `None` if the program
/// defines no such property.
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) -> bool {
    let mut find = Find::default();
    files.iter().for_each(|f| f.visit_with(&mut find));
    if !find.any {
        return false;
    }
    let mut classes = Declared(HashSet::new());
    files.iter().for_each(|f| f.visit_with(&mut classes));
    if !find.names.is_empty() {
        let mut rewrite = Rewrite { names: find.names.clone(), classes: classes.0, makes: false };
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut rewrite));
    }
    // The library finds the names in the program.
    let span = Span::default();
    let names: String = find.names.iter().map(|n| format!("{n},")).collect();
    if let Some(first) = files.first_mut() {
        first.insert(0, ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(text(&format!("{MARK}{names}"), span)) }));
    }
    true
}

const MARK: &str = "%late,";

/// The names, if the program has been rewritten.
pub(super) fn names(files: &[Vec<ast::Stmt>]) -> Option<String> {
    files.iter().flatten().find_map(|s| {
        let ast::Stmt::Expr(e) = s else { return None };
        let ast::Expr::Lit(ast::Lit::Str(s)) = &*e.expr else { return None };
        s.value.to_string_lossy().strip_prefix("%late").map(str::to_string)
    })
}
