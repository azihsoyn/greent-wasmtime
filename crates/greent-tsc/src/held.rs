//! `const both = a !== undefined && b !== undefined; if (both) ...`: a test
//! that a constant holds says the same of the variables where the constant is
//! tested, if they are not assigned again.

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{strip, Compiler, Func, Ty};

#[derive(Clone)]
pub(super) struct Held {
    name: String,
    /// Where the constant is, as `Compiler::var_key` says.
    key: String,
    test: std::rc::Rc<ast::Expr>,
    /// The variables that the test is about, and where they are.
    of: Vec<(String, String)>,
    /// The type of the constant where it is true, if that is less.
    truth: Option<Ty>,
}

/// The names in a test, and whether it does more than look at them.
#[derive(Default)]
struct Names(Vec<String>, bool);

impl Visit for Names {
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Ident(i) => self.0.push(i.sym.to_string()),
            ast::Expr::Assign(_) | ast::Expr::Update(_) | ast::Expr::Await(_) | ast::Expr::Yield(_) | ast::Expr::Class(_) => self.1 = true,
            // A variable of its own can have the name of another.
            ast::Expr::Arrow(_) | ast::Expr::Fn(_) => self.1 = true,
            _ => e.visit_children_with(self),
        }
    }
}

/// Whether `e` can say something of the variables in it.
fn tests(e: &ast::Expr) -> bool {
    use ast::BinaryOp as B;
    match strip(e) {
        ast::Expr::Bin(b) => matches!(b.op, B::LogicalAnd | B::LogicalOr | B::EqEq | B::EqEqEq | B::NotEq | B::NotEqEq | B::In | B::InstanceOf),
        ast::Expr::Unary(u) => u.op == ast::UnaryOp::Bang,
        // `isText(x)`, `Array.isArray(x)`
        ast::Expr::Call(c) => c.args.iter().any(|a| matches!(strip(&a.expr), ast::Expr::Ident(_))),
        _ => false,
    }
}

impl Compiler<'_> {
    /// Notes the test in `const name = test`.
    pub(super) fn note_held(&mut self, func: &mut Func, name: &str, kind: ast::VarDeclKind, d: &ast::VarDeclarator) {
        func.held.retain(|h| h.name != name);
        let ast::Pat::Ident(b) = &d.name else { return };
        if self.in_javascript || kind != ast::VarDeclKind::Const || b.type_ann.is_some() || func.name.starts_with("__") {
            return;
        }
        let Some(test) = d.init.as_deref().filter(|e| tests(e)) else { return };
        let mut names = Names::default();
        test.visit_with(&mut names);
        let (Some((key, ty)), false) = (self.var_key(func, name), names.1) else { return };
        let of: Vec<(String, String)> = names.0.into_iter().filter_map(|n| self.var_key(func, &n).map(|k| (n, k.0))).collect();
        if !of.is_empty() {
            let truth = self.right_type(func, test, ty);
            func.held.push(Held { name: name.into(), key, test: std::rc::Rc::new(test.clone()), of, truth });
        }
    }

    /// What the test in the constant `x` says where `x` is true, or with
    /// `negate`, false.
    pub(super) fn held_narrowings(&self, func: &Func, x: &ast::Expr, negate: bool, so_far: &[(String, Ty)]) -> Vec<(String, Ty)> {
        let ast::Expr::Ident(i) = strip(x) else { return Vec::new() };
        let Some(h) = func.held.iter().rev().find(|h| *h.name == *i.sym) else { return Vec::new() };
        let here = |name: &str, key: &str| self.var_key(func, name).is_some_and(|k| k.0 == key);
        // One that is assigned again may be another value now.
        let same = |(name, key): &(String, String)| {
            let once = match func.binding(name) {
                Some(_) => !func.assigned_inside.contains(name) && !self.spec.assigned.contains(&(func.name.clone(), key.clone())),
                None => self.constants.contains(name),
            };
            once && here(name, key)
        };
        if !here(&h.name, &h.key) || !h.of.iter().all(same) {
            return Vec::new();
        }
        let mut found = self.narrow_more(func, &h.test, negate, so_far);
        // A field may have another value now.
        found.retain(|(key, _)| h.of.iter().any(|o| o.1 == *key));
        found.extend(h.truth.filter(|_| !negate).map(|t| (h.key.clone(), t)));
        found
    }

    /// `n` of `const n = s && sizes.get(s)` is a number where it is true: the
    /// string is only there if it is empty.
    fn right_type(&mut self, func: &mut Func, test: &ast::Expr, ty: Ty) -> Option<Ty> {
        let (ast::Expr::Bin(b), Ty::Union(u)) = (strip(test), ty) else { return None };
        if b.op != ast::BinaryOp::LogicalAnd || self.is_unknown(ty) {
            return None;
        }
        let state = func.narrow.clone();
        func.narrow_to(self.narrowings(func, &b.left, false));
        let right = self.type_aside(func, &b.right);
        func.narrow = state;
        let right = match self.non_nullish(right.ok()?) {
            Ty::Int | Ty::Opt => Ty::Num,
            t => t,
        };
        self.members(u).contains(&right).then_some(right)
    }
}
