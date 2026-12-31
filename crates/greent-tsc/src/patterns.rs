//! Regular expressions in the compiler: string methods that take one, and
//! what a match gives. The engine is `__Pattern` in `library.ts`; a literal
//! `/a/g` is `new RegExp("a", "g")` (`desugar.rs`).

use std::collections::HashMap;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::arg;
use super::{strip, Compiler, Func, Ty, R};

/// The library's functions for a pattern that is written out: a new object,
/// and one that all calls share.
pub(super) const LITERAL: &str = "__pattern";
pub(super) const SHARED: &str = "__shared";

/// What is known of a pattern: how many groups it has, and the flag `g`.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Known {
    groups: usize,
    /// Whether a group has a name.
    named: bool,
    global: bool,
}

fn known(e: &ast::Expr) -> Option<Known> {
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = strip(e) else { return None };
    let text = |a: &ast::ExprOrSpread| match &*a.expr {
        ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    };
    if !matches!(&**f, ast::Expr::Ident(i) if matches!(&*i.sym, LITERAL | SHARED)) {
        return None;
    }
    let source = text(args.first()?)?;
    let flags = args.get(1).map_or(Some(String::new()), text)?;
    let s: Vec<char> = source.chars().collect();
    let (mut groups, mut named, mut inside, mut i) = (0, false, false, 0);
    while i < s.len() {
        match s[i] {
            '\\' => i += 1,
            '[' => inside = true,
            ']' => inside = false,
            '(' if !inside && (s.get(i + 1) != Some(&'?') || (s.get(i + 2) == Some(&'<') && !matches!(s.get(i + 3), Some('=' | '!')))) => {
                groups += 1;
                named |= s.get(i + 1) == Some(&'?');
            }
            _ => {}
        }
        i += 1;
    }
    Some(Known { groups, named, global: flags.contains('g') })
}

/// The variables that hold a literal, by name; a name with another meaning
/// somewhere in the program is `None`.
#[derive(Default)]
pub(super) struct Literals(HashMap<String, Option<Known>>);

impl Literals {
    /// `in_library`: whether the text there is the library's. What it calls
    /// its variables says nothing of the program's.
    pub(super) fn of(module: &ast::Module, in_library: impl Fn(Span) -> bool) -> Literals {
        let mut l = Literals::default();
        for i in &module.body {
            let library = match i {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))) => f.ident.sym.starts_with("__") && in_library(f.function.span),
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) => c.ident.sym.starts_with("__") && in_library(c.class.span),
                _ => false,
            };
            if !library {
                i.visit_with(&mut l);
            }
        }
        l
    }
}

impl Visit for Literals {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            let k = d.init.as_deref().and_then(known).filter(|_| v.kind == ast::VarDeclKind::Const);
            match (&d.name, k) {
                (ast::Pat::Ident(i), Some(k)) => {
                    self.0.entry(i.id.sym.to_string()).and_modify(|e| *e = e.filter(|e| *e == k)).or_insert(Some(k));
                }
                (name, _) => name.visit_with(self),
            }
            d.init.visit_with(self);
        }
    }

    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.insert(i.id.sym.to_string(), None);
    }
}

fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

impl<'a> Compiler<'a> {
    /// Whether TypeScript reads `m[1]` with a match `m`.
    pub(super) fn is_group(&mut self, func: &mut Func, e: &ast::Expr) -> R<bool> {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(k), .. }) = super::strip(e) else { return Ok(false) };
        if self.in_javascript || func.name.starts_with("__") || !matches!(super::strip(&k.expr), ast::Expr::Lit(ast::Lit::Num(n)) if n.value > 0.0) {
            return Ok(false);
        }
        let ty = self.type_aside(func, obj)?;
        Ok(self.library_class(ty, "RegExpMatchArray").is_some())
    }

    pub(super) fn library_class(&self, ty: Ty, name: &str) -> Option<usize> {
        // A field that a class of the program with that name has not.
        let field = match name {
            "RegExp" => "pattern",
            "Date" => "__time",
            _ => "items",
        };
        match ty {
            Ty::Obj(c) if self.classes[c].name == name && self.field(c, field).is_some() => Some(c),
            _ => None,
        }
    }

    /// The class of a match or of its `indices`.
    fn match_class(&self, ty: Ty) -> Option<usize> {
        self.library_class(ty, "RegExpMatchArray").or_else(|| self.library_class(ty, "RegExpIndicesArray"))
    }

    pub(super) fn is_match(&self, ty: Ty) -> bool {
        self.match_class(ty).is_some()
    }

    /// The array of the groups of the match on the stack; other types stay.
    pub(super) fn match_items(&self, func: &mut Func, ty: Ty) -> Ty {
        let Some(c) = self.match_class(ty) else { return ty };
        let (i, items) = self.field(c, "items").expect("just checked");
        func.emit(&self.get_field(c, i));
        items
    }

    /// `s.match(re)` and the like, with the string on the stack; `None` if
    /// the first argument is no pattern.
    pub(super) fn pattern_method(&mut self, func: &mut Func, c: &ast::CallExpr, name: &ast::IdentName) -> R<Option<Ty>> {
        let method = &*name.sym;
        if !matches!(method, "match" | "matchAll" | "search" | "split" | "replace" | "replaceAll") {
            return Ok(None);
        }
        let Some(first) = c.args.first() else { return Ok(None) };
        let ty = self.aside(func, &first.expr)?.0;
        let mut args = c.args.clone();
        // One that has a method for this: `[Symbol.match](s: string)`.
        if let (Ty::Obj(c_), Some(key), false, false) = (ty, super::symbols::asked(if method == "replaceAll" { "replace" } else { method }), self.in_javascript, func.name.starts_with("__")) {
            let pattern = self.library_class(ty, "RegExp").is_some();
            let there = self.classes[c_].methods.contains_key(&key) || self.field(c_, &key).is_some();
            let written = pattern && (matches!(method, "replace" | "replaceAll" | "split") && !self.classes.iter().any(|k| k.methods.get(&key).is_some_and(|m| m.1 != c_)) || known_pattern(self, &first.expr).is_some());
            if there && !written {
                let string = format!("%on{}", func.label_ids);
                func.label_ids += 1;
                func.scopes.push(Default::default());
                self.bind_local(func, &string, Ty::Str);
                let of = ast::MemberExpr { span: c.span, obj: first.expr.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new(key.into(), c.span)) };
                let mut given = vec![arg(ident(&string, c.span))];
                given.extend(c.args[1..].iter().cloned());
                let call = ast::CallExpr { span: c.span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(of))), args: given, ..Default::default() };
                let got = self.call(func, &call);
                func.scopes.pop();
                return got.map(Some);
            }
        }
        if self.library_class(ty, "RegExp").is_none() {
            // A union with patterns in it, or any value.
            if matches!(ty, Ty::Union(_) | Ty::Any) && matches!(method, "split" | "replace" | "replaceAll" | "search") {
                let all = arg(ast::Expr::Lit(ast::Lit::Bool((method == "replaceAll").into())));
                args.extend(method.starts_with("replace").then_some(all));
                let f = if method.starts_with("replace") { "__replaceAny" } else if method == "split" { "__splitAny" } else { "__searchAny" };
                return self.library_call(func, c.span, f, Ty::Str, args, None).map(Some);
            }
            if matches!(method, "match" | "matchAll" | "search") && ty != Ty::Str && self.loose_arrays(func) {
                // It may be a pattern or anything else.
                let given = ast::ArrayLit { span: c.span, elems: args.into_iter().map(Some).collect() };
                return self.library_call(func, c.span, &format!("__any_{method}"), Ty::Str, vec![arg(ast::Expr::Array(given))], None).map(Some);
            }
            if !matches!(method, "match" | "matchAll" | "search") || ty != Ty::Str {
                return Ok(None);
            }
            // A string is a pattern here.
            let flags = arg(ast::Expr::Lit(ast::Lit::Str("g".into())));
            let mut given = vec![first.clone()];
            given.extend((method == "matchAll").then_some(flags));
            let new = ast::NewExpr { span: c.span, callee: Box::new(ident("RegExp", c.span)), args: Some(given), ..Default::default() };
            args[0] = arg(ast::Expr::New(new));
        }
        let known = known_pattern(self, &args[0].expr);
        let f = match method {
            "match" if known.is_some_and(|k| k.global) => "__re_matches".to_string(),
            "replace" | "replaceAll" => {
                let [_, by] = &mut args[..] else {
                    return self.err(c.span, format!("`{method}` takes 2 arguments here"));
                };
                // What replaces a match may be a string or a function.
                let literal = matches!(strip(&by.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_));
                let ty = if literal { Ty::Str } else { self.type_aside(func, &by.expr)? };
                // `(...a) => a[1]` gets the groups that there are.
                let all = |p: &ast::Pat| !matches!(p, ast::Pat::Ident(_));
                let all = match strip(&by.expr) {
                    ast::Expr::Arrow(f) => f.params.iter().any(all),
                    ast::Expr::Fn(f) => f.function.params.iter().any(|p| all(&p.pat)),
                    _ => false,
                };
                if self.loose_arrays(func) && (all || !matches!(ty, Ty::Str)) {
                    args.push(arg(ast::Expr::Lit(ast::Lit::Bool((method == "replaceAll").into()))));
                    return self.library_call(func, c.span, "__replaceAny", Ty::Str, args, None).map(Some);
                }
                // A function that is no literal is a variable that the one
                // made here captures.
                let made = !matches!(strip(&by.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_)) && matches!(self.aside(func, &by.expr)?.0, Ty::Fn(_));
                if made {
                    let name = format!("%by{}", func.label_ids);
                    func.label_ids += 1;
                    func.captured.insert(name.clone());
                    let ty = self.expr(func, &by.expr)?;
                    func.scopes.push(Default::default());
                    self.bind_local(func, &name, ty);
                    *by.expr = ident(&name, c.span);
                }
                if let Some(f) = self.replacer(func, &by.expr, known)? {
                    *by.expr = f;
                }
                if made {
                    args.insert(1, arg(ast::Expr::Lit(ast::Lit::Bool((method == "replaceAll").into()))));
                    let ty = self.library_call(func, c.span, "__re_replace", Ty::Str, args, None);
                    func.scopes.pop();
                    return ty.map(Some);
                }
                args.insert(1, arg(ast::Expr::Lit(ast::Lit::Bool((method == "replaceAll").into()))));
                "__re_replace".to_string()
            }
            _ => format!("__re_{method}"),
        };
        self.library_call(func, c.span, &f, Ty::Str, args, None).map(Some)
    }

    /// `(m) => f(m[0], m[1], ..., m.index, m.input)` for function `f`; for a
    /// literal its parameters are variables with these values.
    fn replacer(&mut self, func: &mut Func, f: &ast::Expr, known: Option<Known>) -> R<Option<ast::Expr>> {
        const MATCH: &str = "%match";
        let span = f.span();
        let of = |i: usize, number: bool| {
            let m = Box::new(ident(MATCH, span));
            let group = |i: usize| ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(ast::Expr::Lit(ast::Lit::Num((i as f64).into()))) });
            let named = |n: &str| ast::MemberProp::Ident(ast::IdentName::new(n.into(), span));
            let prop = match known {
                _ if number => named("index"),
                Some(k) if i > k.groups => named(["index", "input", "groups"][(i - k.groups - 1).min(2)]),
                _ => group(i),
            };
            ast::Expr::Member(ast::MemberExpr { span, obj: m, prop })
        };
        let (params, body): (Vec<ast::Pat>, _) = match strip(f) {
            ast::Expr::Arrow(a) => (a.params.clone(), (*a.body).clone()),
            ast::Expr::Fn(f) => {
                let Some(body) = f.function.body.clone() else { return Ok(None) };
                (f.function.params.iter().map(|p| p.pat.clone()).collect(), ast::ArrowFunctionBody::FunctionBody(body))
            }
            e => {
                let Ty::Fn(sig) = self.aside(func, e)?.0 else { return Ok(None) };
                let sig = self.sig_of(sig);
                let args = sig.params.iter().enumerate().map(|(i, t)| arg(of(i, *t == Ty::Num))).collect();
                let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(e.clone())), args, ..Default::default() };
                (Vec::new(), ast::ArrowFunctionBody::Expr(Box::new(ast::Expr::Call(call))))
            }
        };
        let mut stmts = Vec::new();
        for (i, p) in params.into_iter().enumerate() {
            // `(m, ...a) => ...`: the groups, the index, the text and the
            // object with the named groups.
            if let (ast::Pat::Rest(r), Some(k), false) = (&p, known, self.loose_arrays(func)) {
                let elems = (i..k.groups + if k.named { 4 } else { 3 }).map(|i| Some(arg(of(i, i == k.groups + 1)))).collect();
                let any = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
                let list = Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: any }));
                let mut name = (*r.arg).clone();
                if let ast::Pat::Ident(b) = &mut name {
                    b.type_ann = r.type_ann.clone().or(Some(Box::new(ast::TsTypeAnn { span, type_ann: list })));
                }
                let init = Some(Box::new(ast::Expr::Array(ast::ArrayLit { span, elems })));
                let decl = ast::VarDeclarator { span, name, init, definite: false };
                stmts.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![decl], ..Default::default() }))));
                continue;
            }
            let ast::Pat::Ident(p) = p else {
                return self.err(p.span(), "this parameter is not supported yet in a function that `replace` calls");
            };
            let number = matches!(&p.type_ann, Some(t) if matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNumberKeyword));
            let decl = ast::VarDeclarator { span, name: ast::Pat::Ident(p), init: Some(Box::new(of(i, number))), definite: false };
            stmts.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![decl], ..Default::default() }))));
        }
        let mut block = match body {
            ast::ArrowFunctionBody::Expr(e) => ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(e) })], ..Default::default() },
            ast::ArrowFunctionBody::FunctionBody(b) => b,
        };
        if self.loose_arrays(func) {
            block = as_texts(block);
        }
        stmts.append(&mut block.stmts);
        block.stmts = stmts;
        let ty = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ast::Ident::new_no_ctxt("RegExpMatchArray".into(), span)), type_params: None });
        let ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ty) }));
        let param = ast::Pat::Ident(ast::BindingIdent { id: ast::Ident::new_no_ctxt(MATCH.into(), span), type_ann: ann });
        Ok(Some(ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![param], body: Box::new(ast::ArrowFunctionBody::FunctionBody(block)), ..Default::default() })))
    }
}

/// The body of a function of JavaScript whose result becomes a text, also if
/// it gives nothing.
pub(super) fn as_texts(mut b: ast::FunctionBody) -> ast::FunctionBody {
    struct Texts;
    fn text(e: Option<Box<ast::Expr>>, span: Span) -> Option<Box<ast::Expr>> {
        let Some(e) = e else { return Some(Box::new(ast::Expr::Lit(ast::Lit::Str("undefined".into())))) };
        if matches!(strip(&e), ast::Expr::Lit(ast::Lit::Str(_)) | ast::Expr::Tpl(_)) {
            return Some(e);
        }
        let quasi = || ast::TplElement { span, tail: false, cooked: Some("".into()), raw: "".into() };
        Some(Box::new(ast::Expr::Tpl(ast::Tpl { span, exprs: vec![e], quasis: vec![quasi(), ast::TplElement { tail: true, ..quasi() }] })))
    }
    impl VisitMut for Texts {
        fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
            r.arg = text(r.arg.take(), r.span);
        }
        fn visit_mut_function(&mut self, _: &mut ast::Function) {}
        fn visit_mut_class(&mut self, _: &mut ast::Class) {}
        fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    }
    b.stmts.visit_mut_with(&mut Texts);
    if !matches!(b.stmts.last(), Some(ast::Stmt::Return(_) | ast::Stmt::Throw(_))) {
        b.stmts.push(ast::Stmt::Return(ast::ReturnStmt { span: b.span, arg: text(None, b.span) }));
    }
    b
}

/// What is known of a pattern that is written out, or of a constant with one.
fn known_pattern(this: &Compiler, e: &ast::Expr) -> Option<Known> {
    match strip(e) {
        ast::Expr::Ident(i) => this.patterns.0.get(&*i.sym).copied().flatten(),
        e => known(e),
    }
}
