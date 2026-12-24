//! Methods of the language that JavaScript calls by a computed name, or
//! through a variable: `console[level](x)`, `Math[f](x)`, and
//! `const slice = Array.prototype.slice; slice.call(x)`.

use std::collections::{BTreeSet, HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident, text};

/// `X.prototype.name` of a class that the language has.
fn borrowed(e: &ast::Expr) -> bool {
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(_), .. }) = super::strip(e) else { return false };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**obj else { return false };
    &*p.sym == "prototype" && matches!(&**obj, ast::Expr::Ident(c) if matches!(&*c.sym, "Object" | "Array" | "String"))
}

/// The variables that hold such a method, with how often each name is there,
/// and how often it is only the object of `.call` or `.apply`.
#[derive(Default)]
struct Aliases {
    of: HashMap<String, ast::Expr>,
    all: HashMap<String, usize>,
    calls: HashMap<String, usize>,
}

fn called(c: &ast::CallExpr) -> Option<&ast::Ident> {
    let ast::Callee::Expr(f) = &c.callee else { return None };
    match &**f {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if matches!(&*p.sym, "call" | "apply") => obj.as_ident(),
        _ => None,
    }
}

impl Visit for Aliases {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) {
            if borrowed(init) {
                self.of.insert(i.id.sym.to_string(), super::strip(init).clone());
            }
        }
        d.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        *self.all.entry(i.sym.to_string()).or_default() += 1;
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let Some(i) = called(c) {
            *self.calls.entry(i.sym.to_string()).or_default() += 1;
        }
        c.visit_children_with(self);
    }
}

struct Inline(HashMap<String, ast::Expr>);

impl VisitMut for Inline {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let Some(of) = called(c).and_then(|i| self.0.get(&*i.sym)).cloned() else { return };
        if let ast::Callee::Expr(f) = &mut c.callee {
            if let ast::Expr::Member(m) = &mut **f {
                *m.obj = of;
            }
        }
    }
    fn visit_mut_var_declarators(&mut self, ds: &mut Vec<ast::VarDeclarator>) {
        ds.retain(|d| !matches!(&d.name, ast::Pat::Ident(i) if self.0.contains_key(&*i.id.sym)));
        ds.visit_mut_children_with(self);
    }
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        stmts.retain(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.is_empty()));
    }
}

/// The strings of the program.
#[derive(Default)]
struct Texts(BTreeSet<String>);

impl Visit for Texts {
    fn visit_str(&mut self, s: &ast::Str) {
        self.0.insert(s.value.to_string_lossy().into_owned());
    }
    fn visit_prop_name(&mut self, n: &ast::PropName) {
        if let ast::PropName::Ident(i) = n {
            self.0.insert(i.sym.to_string());
        }
        n.visit_children_with(self);
    }
}

const MATH: [&str; 35] = [
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atan2", "atanh", "cbrt", "ceil", "clz32", "cos", "cosh", "exp", "expm1", "floor", "fround", "hypot", "imul", "log", "log10", "log1p", "log2",
    "max", "min", "pow", "random", "round", "sign", "sin", "sinh", "sqrt", "tan", "tanh", "trunc",
];
const CONSOLE: [&str; 5] = ["log", "info", "debug", "error", "warn"];

struct Computed<'n> {
    texts: BTreeSet<String>,
    own: &'n HashSet<String>,
}

fn any(span: Span) -> Option<Box<ast::TsTypeAnn>> {
    let kind = ast::TsKeywordTypeKind::TsAnyKeyword;
    Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind })) }))
}

impl VisitMut for Computed<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(key), .. }) = &**f else { return };
        let ast::Expr::Ident(of) = &**obj else { return };
        if self.own.contains(&*of.sym) || c.args.iter().any(|a| a.spread.is_some()) {
            return;
        }
        let names: &[&str] = match &*of.sym {
            "console" => &CONSOLE,
            "Math" => &MATH,
            _ => return,
        };
        let names: Vec<&str> = names.iter().copied().filter(|n| self.texts.contains(*n) || (1..n.len()).any(|i| self.texts.contains(&n[..i]) && self.texts.contains(&n[i..]))).collect();
        if names.is_empty() {
            return;
        }
        // `((k, a0) => k === "log" ? console.log(a0) : (void 0)())(key, x)`
        let span = c.span;
        let params: Vec<String> = std::iter::once("%k".to_string()).chain((0..c.args.len()).map(|i| format!("%k{i}"))).collect();
        let call = |f: ast::Expr, most: usize| ast::Expr::Call(ast::CallExpr {
            span,
            callee: ast::Callee::Expr(Box::new(f)),
            args: params[1..].iter().take(most).map(|p| arg(ident(p, span))).collect(),
            ..Default::default()
        });
        let zero = Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: 0.0, raw: None })));
        let mut body = call(ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Void, arg: zero }), 0);
        for n in names.iter().rev() {
            let f = ast::MemberExpr { span, obj: obj.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new((*n).into(), span)) };
            let most = match *n {
                _ if &*of.sym == "console" => usize::MAX,
                "max" | "min" | "hypot" => usize::MAX,
                "atan2" | "pow" | "imul" => 2,
                "random" => 0,
                _ => 1,
            };
            let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(ident("%k", span)), right: Box::new(text(n, span)) };
            body = ast::Expr::Cond(ast::CondExpr { span, test: Box::new(ast::Expr::Bin(test)), cons: Box::new(call(ast::Expr::Member(f), most)), alt: Box::new(body) });
        }
        let params = params.iter().map(|p| ast::Pat::Ident(ast::BindingIdent { id: ast::Ident::new_no_ctxt(p.as_str().into(), span), type_ann: any(span) })).collect();
        let f = ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() };
        let mut args = vec![arg((*key.expr).clone())];
        args.append(&mut c.args);
        let callee = ast::Callee::Expr(Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(f)) })));
        *e = ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() });
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>], own: &HashSet<String>) {
    for f in files.iter_mut() {
        let mut aliases = Aliases::default();
        f.visit_with(&mut aliases);
        let Aliases { mut of, all, calls } = aliases;
        // Its declaration is the only other place.
        of.retain(|n, _| all.get(n) == Some(&(calls.get(n).copied().unwrap_or(0) + 1)));
        if !of.is_empty() {
            f.visit_mut_with(&mut Inline(of));
        }
    }
    let mut texts = Texts::default();
    files.iter().for_each(|f| f.visit_with(&mut texts));
    let mut computed = Computed { texts: texts.0, own };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut computed));
}
