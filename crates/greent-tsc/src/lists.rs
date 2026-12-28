//! JavaScript's classes that extend `Array`. They extend the library's
//! `__List` (`list.ts`), which holds an array, and get what makes another of
//! the same class: `__made`, for `map` and the like, and `from` and `of`.

use std::collections::HashSet;

use swc_common::{BytePos, Span};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

pub(super) const LIST: &str = "__List";

/// The same for the classes of TypeScript (`list_of.ts`).
pub(super) const LIST_OF: &str = "__ListOf";

/// `class L<T> extends Array<T>` of a TypeScript file.
struct Typed;

/// `x instanceof Array`, for these too, as `Array.isArray(x)`.
fn is_array(e: &mut ast::Expr) {
    let ast::Expr::Bin(b) = e else { return };
    if b.op != ast::BinaryOp::InstanceOf || !matches!(&*b.right, ast::Expr::Ident(i) if &*i.sym == "Array") {
        return;
    }
    let span = b.span;
    let prop = ast::MemberProp::Ident(ast::IdentName::new("isArray".into(), span));
    let f = ast::Expr::Member(ast::MemberExpr { span, obj: b.right.clone(), prop });
    let args = vec![ast::ExprOrSpread { spread: None, expr: b.left.clone() }];
    *e = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() });
}

impl VisitMut for Typed {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        is_array(e);
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        if let (Some(ast::Expr::Ident(p)), Some(_)) = (c.super_class.as_deref_mut(), &c.super_type_params) {
            if &*p.sym == "Array" {
                p.sym = LIST_OF.into();
            }
        }
    }
}

pub(super) fn typed(m: &mut ast::Module) {
    let mut found = Classes::default();
    m.visit_with(&mut found);
    if !found.1 && found.0.iter().any(|(_, p)| p == "Array") {
        m.visit_mut_with(&mut Typed);
    }
}

/// The classes that a program declares, with what they extend.
#[derive(Default)]
struct Classes(Vec<(String, String)>, bool);

impl Visit for Classes {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.1 |= &*c.ident.sym == "Array";
        if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
            self.0.push((c.ident.sym.to_string(), p.sym.to_string()));
        }
        c.visit_children_with(self);
    }
}

struct Extend {
    lists: HashSet<String>,
}

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

/// `name(params) { return new class().calls(params); }`
fn method(class: &ast::Ident, name: &str, params: &[&str], calls: Option<&str>, n: u32) -> ast::ClassMember {
    // Functions are told apart by where they start.
    let span = Span::new(class.span.lo - BytePos(n), class.span.lo);
    let rest = name == "of";
    let made = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ast::Expr::Ident(ident(&class.sym, span))), args: Some(Vec::new()), ..Default::default() });
    let value = match calls {
        None => made,
        Some(f) => {
            let prop = ast::MemberProp::Ident(ast::IdentName::new(f.into(), span));
            let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(made), prop })));
            let args = params.iter().map(|p| ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Ident(ident(p, span))) }).collect();
            ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() })
        }
    };
    let param = |p: &&str| {
        let pat = ast::Pat::Ident(ident(p, span).into());
        let pat = if rest { ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(pat), type_ann: None }) } else { pat };
        ast::Param { span, decorators: Vec::new(), pat }
    };
    let stmts = vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(value)) })];
    let body = ast::FunctionBody { span, stmts, ..Default::default() };
    let function = Box::new(ast::Function { span, params: params.iter().map(param).collect(), body: Some(body), ..Default::default() });
    let key = ast::PropName::Ident(ast::IdentName::new(name.into(), span));
    ast::ClassMember::Method(ast::ClassMethod { span, key, function, kind: ast::MethodKind::Method, is_static: calls.is_some(), ..Default::default() })
}

/// Gives a method that overrides one of `__List` the parameters of that.
fn same_params(f: &mut ast::Function, name: &str) {
    let count = match name {
        "push" | "unshift" | "concat" => 0,
        "at" | "map" | "filter" | "flatMap" | "flat" | "forEach" | "some" | "every" | "find" | "findIndex" | "findLast" | "findLastIndex" => 1,
        "includes" | "indexOf" | "lastIndexOf" | "join" | "sort" | "toSorted" => 1,
        "slice" | "with" => 2,
        "fill" => 3,
        _ => return,
    };
    let span = f.span;
    let plain = |p: &ast::Param| matches!(p.pat, ast::Pat::Ident(_));
    if count > 0 {
        while f.params.len() < count {
            let pat = ast::Pat::Ident(ident(&format!("%p{}", f.params.len()), span).into());
            f.params.push(ast::Param { span, decorators: Vec::new(), pat });
        }
        return;
    }
    if matches!(&f.params[..], [p] if matches!(p.pat, ast::Pat::Rest(_))) {
        return;
    }
    // `push(x, y) { ... }` as `push(...%xs) { let x = %xs[0], y = %xs[1]; ... }`.
    let given = std::mem::take(&mut f.params);
    let xs = || ident("%xs", span);
    let pat = ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(xs().into())), type_ann: None });
    f.params.push(ast::Param { span, decorators: Vec::new(), pat });
    let Some(body) = &mut f.body else { return };
    let at = |i: usize| {
        let n = ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None }));
        let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(n) });
        Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(xs())), prop }))
    };
    let decls = if given.iter().all(plain) {
        given.into_iter().enumerate().map(|(i, p)| ast::VarDeclarator { span, name: p.pat, init: Some(at(i)), definite: false }).collect()
    } else {
        let elems = given.into_iter().map(|p| Some(p.pat)).collect();
        let name = ast::Pat::Array(ast::ArrayPat { span, elems, optional: false, type_ann: None });
        vec![ast::VarDeclarator { span, name, init: Some(Box::new(ast::Expr::Ident(xs()))), definite: false }]
    };
    if decls.is_empty() {
        return;
    }
    let v = ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls, ..Default::default() };
    body.stmts.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(v))));
}

impl VisitMut for Extend {
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        c.visit_mut_children_with(self);
        if !self.lists.contains(&*c.ident.sym) {
            return;
        }
        if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref_mut() {
            if &*p.sym == "Array" {
                p.sym = LIST.into();
            }
        }
        for m in &mut c.class.body {
            if let ast::ClassMember::Method(m) = m {
                if let (false, ast::MethodKind::Method, ast::PropName::Ident(k)) = (m.is_static, m.kind, &m.key) {
                    same_params(&mut m.function, &k.sym);
                }
            }
        }
        c.class.body.push(method(&c.ident, "__made", &[], None, 1));
        let own = |name: &str, c: &ast::Class| c.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if m.is_static && matches!(&m.key, ast::PropName::Ident(k) if &*k.sym == name)));
        for (name, params, calls, n) in [("from", &["x", "f"][..], "__take", 2), ("of", &["xs"][..], "__fill", 3)] {
            if !own(name, &c.class) {
                c.class.body.push(method(&c.ident, name, params, Some(calls), n));
            }
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        is_array(e);
    }
}

/// Rewrites the files if a class of theirs extends `Array`.
pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let mut found = Classes::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    let Classes(all, own) = found;
    if own {
        return;
    }
    let mut lists = HashSet::new();
    loop {
        let more: Vec<String> = all.iter().filter(|(c, p)| (p == "Array" || lists.contains(p)) && !lists.contains(c)).map(|(c, _)| c.clone()).collect();
        if more.is_empty() {
            break;
        }
        lists.extend(more);
    }
    if !lists.is_empty() {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Extend { lists: lists.clone() }));
    }
}
