//! `new Map(xs.map((x) => [x.name, x]))` and `Object.fromEntries` of such a
//! list, in TypeScript: `[a, b]` is a pair there, which TypeScript sees from
//! what takes it. It becomes `__pair(a, b)` (`library.ts`).
//!
//! Other rewrites of TypeScript that need no types: `for (const x of a ?? [])`,
//! whose `[]` has no type of its own, and the types of setters' parameters.

use swc_common::EqIgnoreSpan;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::records::ident;

/// `[a, b]`, also with `as const`, as a pair.
fn pair(e: &mut ast::Expr) {
    match e {
        ast::Expr::Paren(p) => return pair(&mut p.expr),
        ast::Expr::TsConstAssertion(a) => {
            pair(&mut a.expr);
            if a.expr.is_call() {
                *e = (*a.expr).clone();
            }
            return;
        }
        ast::Expr::Array(_) => {}
        _ => return,
    }
    let ast::Expr::Array(a) = e else { return };
    if a.elems.len() == 2 && a.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none())) {
        let args = a.elems.drain(..).flatten().collect();
        let callee = ast::Callee::Expr(Box::new(ident("__pair", a.span)));
        *e = ast::Expr::Call(ast::CallExpr { span: a.span, callee, args, ..Default::default() });
    }
}

/// What a function itself returns.
struct Returns;

impl VisitMut for Returns {
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        if let Some(e) = &mut r.arg {
            pair(e);
        }
    }
    fn visit_mut_expr(&mut self, _: &mut ast::Expr) {}
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `xs.map((x) => [a, b])`
fn mapped(e: &mut ast::Expr) {
    match e {
        ast::Expr::Paren(p) => mapped(&mut p.expr),
        ast::Expr::Call(c) if c.type_args.is_none() => {
            let map = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "map")));
            let Some(ast::ExprOrSpread { spread: None, expr }) = c.args.first_mut().filter(|_| map) else { return };
            let ast::Expr::Arrow(f) = &mut **expr else { return };
            if f.return_type.is_some() {
                return;
            }
            match &mut *f.body {
                ast::ArrowFunctionBody::Expr(e) => pair(e),
                ast::ArrowFunctionBody::FunctionBody(b) => b.stmts.visit_mut_with(&mut Returns),
            }
        }
        _ => {}
    }
}

pub(super) struct Pairs;

/// `for (const x of a ?? []) ...` as `const t = a; if (t != null) for (const x of t) ...`.
fn if_there(s: &mut ast::Stmt) {
    let ast::Stmt::ForOf(f) = s else { return };
    let ast::Expr::Bin(b) = super::strip(&f.right) else { return };
    if b.op != ast::BinaryOp::NullishCoalescing || !matches!(super::strip(&b.right), ast::Expr::Array(a) if a.elems.is_empty()) {
        return;
    }
    let (span, list) = (f.span, b.left.clone());
    let t = format!("%list{}", span.lo.0);
    f.right = Box::new(ident(&t, span));
    let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(t.as_str().into(), span).into());
    let d = ast::VarDeclarator { span, name, init: Some(list), definite: false };
    let list = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() })));
    let null = Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span })));
    let test = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::NotEq, left: Box::new(ident(&t, span)), right: null }));
    let each = Box::new(std::mem::replace(s, ast::Stmt::Empty(ast::EmptyStmt { span })));
    let when = ast::Stmt::If(ast::IfStmt { span, test, cons: each, alt: None });
    *s = ast::Stmt::Block(ast::BlockStmt { span, stmts: vec![list, when], ..Default::default() });
}

/// `...(test ? { ...of } : {})`
pub(super) fn if_so(s: &ast::SpreadElement, test: &ast::Expr, of: &ast::Expr) -> ast::PropOrSpread {
    let span = s.dot3_token;
    let object = |props| Box::new(ast::Expr::Object(ast::ObjectLit { span, props }));
    let cons = match super::strip(of) {
        of @ ast::Expr::Object(_) => Box::new(of.clone()),
        of => object(vec![ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr: Box::new(of.clone()) })]),
    };
    let expr = Box::new(ast::Expr::Cond(ast::CondExpr { span, test: Box::new(test.clone()), cons, alt: object(Vec::new()) }));
    ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr })
}

impl VisitMut for Pairs {
    /// `{ ...(a && { b }) }`: what is false has no fields.
    fn visit_mut_object_lit(&mut self, o: &mut ast::ObjectLit) {
        o.visit_mut_children_with(self);
        for p in &mut o.props {
            let ast::PropOrSpread::Spread(s) = p else { continue };
            let ast::Expr::Bin(b) = super::strip(&s.expr) else { continue };
            if b.op == ast::BinaryOp::LogicalAnd {
                *p = if_so(s, &b.left, &b.right);
            }
        }
    }

    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        if_there(s);
    }

    // A label belongs to the loop itself.
    fn visit_mut_labeled_stmt(&mut self, l: &mut ast::LabeledStmt) {
        l.body.visit_mut_children_with(self);
    }

    /// `set x(v)` next to `get x(): T` takes a `T`.
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        let known: Vec<(ast::PropName, bool, Box<ast::TsTypeAnn>)> = c.body.iter().filter_map(|m| match m {
            ast::ClassMember::Method(m) if m.kind == ast::MethodKind::Getter => Some((m.key.clone(), m.is_static, m.function.return_type.clone()?)),
            _ => None,
        }).collect();
        for m in &mut c.body {
            let ast::ClassMember::Method(m) = m else { continue };
            if m.kind != ast::MethodKind::Setter {
                continue;
            }
            let Some(ast::Pat::Ident(b)) = m.function.params.first_mut().map(|p| &mut p.pat) else { continue };
            let same = |k: &&(ast::PropName, bool, Box<ast::TsTypeAnn>)| k.1 == m.is_static && k.0.eq_ignore_span(&m.key);
            if let (None, Some(k)) = (&b.type_ann, known.iter().find(same)) {
                b.type_ann = Some(k.2.clone());
            }
        }
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let first = match e {
            ast::Expr::New(n) if n.type_args.is_none() && matches!(&*n.callee, ast::Expr::Ident(i) if matches!(&*i.sym, "Map" | "WeakMap")) => n.args.as_mut().and_then(|a| a.first_mut()),
            ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "fromEntries") => c.args.first_mut(),
            _ => None,
        };
        if let Some(ast::ExprOrSpread { spread: None, expr }) = first {
            mapped(expr);
        }
    }
}
