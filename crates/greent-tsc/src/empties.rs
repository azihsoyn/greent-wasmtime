//! `v.a = []` where `v.a` is `unknown`, and `(v.a as string[]).push("x")`: a
//! cast to an array of another type makes a new one, so what the program
//! pushes would be lost. The array is made as a `string[]` in the first place.

use std::collections::{HashMap, HashSet};

use swc_common::{EqIgnoreSpan, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::strip;

fn is_or(op: ast::AssignOp) -> bool {
    matches!(op, ast::AssignOp::NullishAssign | ast::AssignOp::OrAssign)
}

fn is_literal(e: &ast::Expr) -> bool {
    matches!(strip(e), ast::Expr::Array(_) | ast::Expr::Object(_))
}

#[derive(Default)]
struct Found {
    /// The type that each place is cast to; `None` if there are several.
    casts: HashMap<String, Option<Box<ast::TsType>>>,
    /// The array and object literals, and where they go.
    made: Vec<(u32, String)>,
    /// The names that the blocks and functions around this declare.
    scopes: Vec<(usize, HashSet<String>)>,
    count: usize,
}

/// The names in patterns, and those that statements declare.
#[derive(Default)]
struct Names(HashSet<String>);

impl Visit for Names {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        self.0.insert(b.id.sym.to_string());
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
}

fn names<N: VisitWith<Names> + ?Sized>(n: &N) -> HashSet<String> {
    let mut all = Names::default();
    n.visit_with(&mut all);
    all.0
}

impl Found {
    /// A name, and which declaration it is of.
    fn name(&self, name: &str) -> String {
        let of = self.scopes.iter().rev().find_map(|s| s.1.contains(name).then_some(s.0)).unwrap_or(0);
        format!("{name}@{of}")
    }

    fn scope(&mut self, names: HashSet<String>, visit: impl FnOnce(&mut Self)) {
        self.count += 1;
        self.scopes.push((self.count, names));
        visit(self);
        self.scopes.pop();
    }

    /// Where a value is kept, as a text: `v.a`, `this.all[]` for any key, `m()`
    /// for what a `Map` holds.
    fn place(&self, e: &ast::Expr) -> Option<String> {
        match strip(e) {
            ast::Expr::Ident(i) => Some(self.name(&i.sym)),
            ast::Expr::This(_) => Some(self.name("this")),
            ast::Expr::TsNonNull(n) => self.place(&n.expr),
            ast::Expr::TsAs(a) => self.place(&a.expr),
            ast::Expr::Assign(a) if is_or(a.op) => self.target(&a.left),
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::NullishCoalescing | ast::BinaryOp::LogicalOr) => self.place(&b.left),
            ast::Expr::Member(m) => self.member(m),
            ast::Expr::Call(c) => match &c.callee {
                ast::Callee::Expr(f) => match strip(f) {
                    ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == "get" && c.args.len() == 1 => Some(format!("{}()", self.place(obj)?)),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    fn member(&self, m: &ast::MemberExpr) -> Option<String> {
        let of = self.place(&m.obj)?;
        Some(match &m.prop {
            ast::MemberProp::Ident(p) => format!("{of}.{}", p.sym),
            ast::MemberProp::PrivateName(p) => format!("{of}.#{}", p.name),
            ast::MemberProp::Computed(_) => format!("{of}[]"),
        })
    }

    fn target(&self, t: &ast::AssignTarget) -> Option<String> {
        match t {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => Some(self.name(&i.id.sym)),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.member(m),
            _ => None,
        }
    }

    fn put(&mut self, e: &ast::Expr, at: Option<String>) {
        if let (true, Some(at)) = (is_literal(e), at) {
            self.made.push((strip(e).span().lo.0, at));
        }
    }
}

impl Visit for Found {
    fn visit_stmts(&mut self, all: &[ast::Stmt]) {
        let own = all.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Var(v)) = s { Some(names(&**v)) } else { None }).flatten().collect();
        self.scope(own, |f| all.iter().for_each(|s| s.visit_with(f)));
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.scope(names(&f.params), |v| f.visit_children_with(v));
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.scope(names(&f.params), |v| f.visit_children_with(v));
    }
    fn visit_constructor(&mut self, f: &ast::Constructor) {
        self.scope(names(&f.params), |v| f.visit_children_with(v));
    }
    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        self.scope(names(&f.left), |v| f.visit_children_with(v));
    }
    fn visit_for_in_stmt(&mut self, f: &ast::ForInStmt) {
        self.scope(names(&f.left), |v| f.visit_children_with(v));
    }
    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        self.scope(names(&f.init), |v| f.visit_children_with(v));
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.scope(HashSet::from(["this".to_string()]), |v| c.visit_children_with(v));
    }
    fn visit_ts_as_expr(&mut self, a: &ast::TsAsExpr) {
        // `as T[]`, `as Record<string, T>`, `as User`
        let kind = |t: &ast::TsType| match t {
            ast::TsType::TsArrayType(a) => !matches!(&*a.elem_type, ast::TsType::TsKeywordType(k) if matches!(k.kind, ast::TsKeywordTypeKind::TsAnyKeyword | ast::TsKeywordTypeKind::TsUnknownKeyword)),
            ast::TsType::TsTypeRef(_) | ast::TsType::TsTypeLit(_) => true,
            _ => false,
        };
        // `m.get(k) as T[] | undefined`
        let mut ty = super::strip_ts(&a.type_ann);
        if let ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) = ty {
            let mut all = u.types.iter().filter(|t| !matches!(&***t, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsUndefinedKeyword));
            if let (Some(one), None) = (all.next(), all.next()) {
                ty = super::strip_ts(one);
            }
        }
        if let (true, Some(at)) = (kind(ty), self.place(&a.expr)) {
            let one = self.casts.entry(at).or_insert_with(|| Some(Box::new(ty.clone())));
            if one.as_ref().is_some_and(|t| !t.eq_ignore_span(&Box::new(ty.clone()))) {
                *one = None;
            }
        }
        a.visit_children_with(self);
    }
    // `const v: Record<string, unknown> = { a: [] }`
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(b), Some(ast::Expr::Object(o))) = (&d.name, d.init.as_deref().map(strip)) {
            for p in &o.props {
                let ast::PropOrSpread::Prop(p) = p else { continue };
                let ast::Prop::KeyValue(kv) = &**p else { continue };
                if let Some(name) = super::objects::prop_name(&kv.key) {
                    self.put(&kv.value, Some(format!("{}.{name}", self.name(&b.id.sym))));
                }
            }
        }
        d.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if a.op == ast::AssignOp::Assign || is_or(a.op) {
            self.put(&a.right, self.target(&a.left));
        }
        a.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let (ast::Callee::Expr(f), [_, v]) = (&c.callee, &c.args[..]) {
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(f) {
                if &*p.sym == "set" {
                    self.put(&v.expr, self.place(obj).map(|o| format!("{o}()")));
                }
            }
        }
        c.visit_children_with(self);
    }
}

/// The types of such literals, by where these are.
pub(super) fn types(m: &ast::Module) -> HashMap<u32, Box<ast::TsType>> {
    let mut f = Found::default();
    m.visit_with(&mut f);
    f.made.into_iter().filter_map(|(at, to)| Some((at, f.casts.get(&to)?.clone()?))).collect()
}
