//! `call`, `apply` and `bind` in TypeScript. A function with a `this`
//! parameter that is only used through these becomes one that takes `this`
//! as its first parameter:
//!
//! ```ts
//! function hi(this: P, end: string) { return this.name + end; }
//! hi.call(p, "!"); hi.apply(p, ["!"]); const f = hi.bind(p);
//! ```

use std::collections::{HashMap, HashSet};

use swc_common::{EqIgnoreSpan, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};
use super::{Compiler, Func, Ty, R};

pub(super) const THIS: &str = "%this";

/// `f.call(x)` as `(f, "call")`.
fn applied(c: &ast::CallExpr) -> Option<(&ast::Expr, &str)> {
    let ast::Callee::Expr(m) = &c.callee else { return None };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**m else { return None };
    matches!(&*p.sym, "call" | "apply" | "bind").then_some((&**obj, &*p.sym))
}

/// The functions with a `this` parameter, and the names that are used in
/// another way or bound twice.
#[derive(Default)]
struct Uses {
    with: HashMap<String, ast::Function>,
    others: HashSet<String>,
    bound: HashMap<String, usize>,
}

impl Visit for Uses {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        let name = f.ident.sym.to_string();
        *self.bound.entry(name.clone()).or_default() += 1;
        if f.function.this_param.as_ref().is_some_and(|t| t.type_ann.is_some()) && f.function.type_params.is_none() && f.function.body.is_some() {
            self.with.insert(name, (*f.function).clone());
        }
        f.function.visit_with(self);
    }

    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        *self.bound.entry(b.id.sym.to_string()).or_default() += 1;
        b.type_ann.visit_with(self);
    }

    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        let fixed = |n: usize| c.args.iter().take(n).all(|a| a.spread.is_none());
        match applied(c) {
            Some((ast::Expr::Ident(_), how)) if !c.args.is_empty() && fixed(if how == "bind" { usize::MAX } else { 1 }) => c.args.visit_with(self),
            _ => c.visit_children_with(self),
        }
    }

    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        // `f.name` does not call it.
        if !matches!((&*m.obj, &m.prop), (ast::Expr::Ident(_), ast::MemberProp::Ident(p)) if &*p.sym == "name") {
            m.visit_children_with(self);
        }
    }

    // Any other use of a name, also in a type or as a shorthand.
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.others.insert(i.sym.to_string());
    }
}

/// `this` as a variable, but not that of functions inside.
struct Named;

impl VisitMut for Named {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            *e = ident(THIS, t.span);
            return;
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// Whether `p` is the parameter that `this` has become.
pub(super) fn is_this(p: &ast::Pat) -> bool {
    matches!(p, ast::Pat::Ident(i) if &*i.id.sym == THIS)
}

/// Whether a function is given a `this` of this type.
pub(super) fn given_this(t: Option<&ast::TsTypeAnn>) -> bool {
    use ast::TsKeywordTypeKind as K;
    t.is_some_and(|t| !matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if matches!(k.kind, K::TsVoidKeyword | K::TsUnknownKeyword | K::TsAnyKeyword | K::TsUndefinedKeyword))
        // What it is of has mostly none.
        && !matches!(&*t.type_ann, ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. }) if &*i.sym == "ThisParameterType"))
}

/// The same for the type of a function: `(this: any, x: X) => Y` can hold one
/// that uses its `this`.
pub(super) fn typed_this(t: Option<&ast::TsTypeAnn>) -> bool {
    given_this(t) || t.is_some_and(|t| matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword))
}

/// The function `e` with `this` as its first parameter, for a place that says
/// what it is; `None` if it has it.
pub(super) fn taking_this(e: &ast::Expr) -> Option<ast::Expr> {
    let mut e = e.clone();
    match &mut e {
        ast::Expr::Arrow(a) if !a.params.first().is_some_and(is_this) => {
            a.params.insert(0, ast::Pat::Ident(ast::Ident::new_no_ctxt(THIS.into(), a.span).into()));
        }
        ast::Expr::Fn(f) if !f.function.params.first().is_some_and(|p| is_this(&p.pat)) => {
            let f = &mut *f.function;
            f.params.iter_mut().for_each(|p| p.visit_mut_with(&mut Named));
            f.body.visit_mut_with(&mut Named);
            let pat = ast::Pat::Ident(ast::Ident::new_no_ctxt(THIS.into(), f.span).into());
            f.params.insert(0, ast::Param { span: f.span, decorators: Vec::new(), pat });
        }
        _ => return None,
    }
    Some(e)
}

/// The function expression `e` as an arrow function, for a place where both
/// have the same `this`; `None` if it has its own `arguments` or name.
fn arrow_of(e: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::Fn(f) = super::strip(e) else { return None };
    let own = &f.function;
    let named = f.ident.as_ref().is_some_and(|n| super::desugar::uses(&own.body, &n.sym));
    if own.is_generator || named || super::desugar::uses(&own.body, "arguments") {
        return None;
    }
    Some(ast::Expr::Arrow(ast::ArrowExpr {
        span: own.span,
        ctxt: own.ctxt,
        params: own.params.iter().map(|p| p.pat.clone()).collect(),
        body: Box::new(ast::ArrowFunctionBody::FunctionBody(own.body.clone()?)),
        is_async: own.is_async,
        is_generator: false,
        type_params: own.type_params.clone(),
        return_type: own.return_type.clone(),
    }))
}

/// `function (this: T, x: X) {}` as a function with a parameter for `this`,
/// where it is no method of a class.
struct Taken;

impl VisitMut for Taken {
    // `xs.map(function (x) { return this.k * x; }, this)`: an arrow function
    // has the same `this`.
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        let of_list = matches!(&c.callee, ast::Callee::Expr(f) if matches!(super::strip(f), ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. })
            if matches!(&*p.sym, "map" | "forEach" | "filter" | "some" | "every" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flatMap")));
        if let (true, [f, this]) = (of_list, &mut c.args[..]) {
            if this.expr.is_this() && f.spread.is_none() {
                if let Some(arrow) = arrow_of(&f.expr) {
                    *f.expr = arrow;
                }
            }
        }
        c.visit_mut_children_with(self);
    }
    fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
        m.function.visit_mut_children_with(self);
    }
    fn visit_mut_private_method(&mut self, m: &mut ast::PrivateMethod) {
        m.function.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        if !f.this_param.as_ref().is_some_and(|t| given_this(t.type_ann.as_deref())) {
            return;
        }
        let this = f.this_param.take().expect("just looked at");
        f.params.iter_mut().for_each(|p| p.visit_mut_with(&mut Named));
        f.body.visit_mut_with(&mut Named);
        let ty = (*this.type_ann.expect("just looked at").type_ann).clone();
        f.params.insert(0, ast::Param { span: this.span, decorators: Vec::new(), pat: param(THIS, this.span, ty, false) });
    }
}

fn param(name: &str, span: Span, ty: ast::TsType, optional: bool) -> ast::Pat {
    let mut id = ast::Ident::new_no_ctxt(name.into(), span);
    id.optional = optional;
    ast::Pat::Ident(ast::BindingIdent { id, type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ty) })) })
}

fn arrow(params: Vec<ast::Pat>, body: ast::Expr, span: Span) -> ast::Expr {
    ast::Expr::Arrow(ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(body))), ..Default::default() })
}

fn call(f: ast::Expr, args: Vec<ast::ExprOrSpread>, span: Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args, ..Default::default() })
}

/// The arguments of `f.apply(x, args)` for `f` itself.
fn spread(args: &[ast::ExprOrSpread]) -> Vec<ast::ExprOrSpread> {
    args.iter().map(|a| ast::ExprOrSpread { spread: Some(a.expr.span()), expr: a.expr.clone() }).collect()
}

/// `f.bind(x, a)` for the function `f` with a `this` parameter, or `None` if
/// some parameter has no type.
fn bound(name: &ast::Ident, f: &ast::Function, c: &ast::CallExpr) -> Option<ast::Expr> {
    let span = c.span;
    let nothing = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsVoidKeyword });
    let ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ty)) = super::desugar::fn_type(f.params.iter().map(|p| &p.pat), &nothing, span)? else { return None };
    let given = c.args.len() - 1;
    if given > ty.params.len() {
        return None;
    }
    let mut outer = vec![param(THIS, span, (*f.this_param.as_ref()?.type_ann.as_ref()?.type_ann).clone(), false)];
    let (mut inner, mut args) = (Vec::new(), vec![arg(ident(THIS, span))]);
    for (i, p) in ty.params.iter().enumerate() {
        let ast::TsFnParam::Ident(b) = p else { return None };
        let name = format!("%b{i}");
        let p = param(&name, span, (*b.type_ann.as_ref()?.type_ann).clone(), b.id.optional);
        if i < given { outer.push(p) } else { inner.push(p) }
        args.push(arg(ident(&name, span)));
    }
    let whole = arrow(outer, arrow(inner, call(ast::Expr::Ident(name.clone()), args, span), span), span);
    Some(call(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(whole) }), c.args.clone(), span))
}

/// `return out as T`, where `out` is an object that the function made and
/// gave to nothing else, as `return (0, out) as T`: nothing can tell a copy of
/// it from itself.
struct Made;

/// `(0, out)`
pub(super) fn is_last_use(s: &ast::SeqExpr) -> bool {
    matches!(&s.exprs[..], [zero, out] if zero.is_lit() && out.is_ident())
}

impl Made {
    fn body(stmts: &mut [ast::Stmt]) {
        /// The variables that start as `{}`, and the names that are used for
        /// more than their properties.
        #[derive(Default)]
        struct Names {
            made: HashSet<String>,
            others: HashSet<String>,
        }
        impl Visit for Names {
            fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
                if let (ast::Pat::Ident(i), Some(ast::Expr::Object(o))) = (&d.name, d.init.as_deref().map(super::strip)) {
                    if o.props.is_empty() && self.made.insert(i.id.sym.to_string()) {
                        return;
                    }
                }
                d.visit_children_with(self);
            }
            fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
                if !m.obj.is_ident() {
                    m.obj.visit_with(self);
                }
                m.prop.visit_with(self);
            }
            // What the method gets as `this` could be kept.
            fn visit_callee(&mut self, c: &ast::Callee) {
                match c {
                    ast::Callee::Expr(e) => match &**e {
                        ast::Expr::Member(m) => m.visit_children_with(self),
                        e => e.visit_with(self),
                    },
                    c => c.visit_children_with(self),
                }
            }
            fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
                if !matches!(r.arg.as_deref(), Some(ast::Expr::TsAs(a)) if a.expr.is_ident()) {
                    r.visit_children_with(self);
                }
            }
            // It could be used after the function returned.
            fn visit_function(&mut self, f: &ast::Function) {
                f.visit_children_with(&mut All(&mut self.others));
            }
            fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
                f.visit_children_with(&mut All(&mut self.others));
            }
            fn visit_class(&mut self, c: &ast::Class) {
                c.visit_children_with(&mut All(&mut self.others));
            }
            fn visit_ident(&mut self, i: &ast::Ident) {
                self.others.insert(i.sym.to_string());
            }
        }
        struct All<'a>(&'a mut HashSet<String>);
        impl Visit for All<'_> {
            fn visit_ident(&mut self, i: &ast::Ident) {
                self.0.insert(i.sym.to_string());
            }
        }
        struct Returns(HashSet<String>);
        impl VisitMut for Returns {
            fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
                let Some(ast::Expr::TsAs(a)) = r.arg.as_deref_mut() else { return };
                if matches!(&*a.expr, ast::Expr::Ident(i) if self.0.contains(&*i.sym)) {
                    let span = a.expr.span();
                    let zero = Box::new(super::library::number(0.0, span));
                    let seq = ast::SeqExpr { span, exprs: vec![zero, a.expr.clone()] };
                    a.expr = Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(seq)) }));
                }
            }
            fn visit_mut_function(&mut self, _: &mut ast::Function) {}
            fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
            fn visit_mut_class(&mut self, _: &mut ast::Class) {}
        }
        let mut names = Names::default();
        stmts.iter().for_each(|s| s.visit_with(&mut names));
        names.made.retain(|n| !names.others.contains(n));
        if !names.made.is_empty() {
            let mut returns = Returns(names.made);
            stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut returns));
        }
    }
}

impl VisitMut for Made {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        if let Some(b) = &mut f.body {
            Made::body(&mut b.stmts);
        }
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        f.visit_mut_children_with(self);
        if let ast::ArrowFunctionBody::FunctionBody(b) = &mut *f.body {
            Made::body(&mut b.stmts);
        }
    }
}

struct Calls(HashMap<String, ast::Function>);

/// `function (this: unknown, ...a: A) { return f.apply(this, a); }`: a function
/// value has no `this` here, so what is handed on makes no difference.
fn hands_on(f: &mut ast::Function, with: &HashMap<String, ast::Function>) {
    use ast::TsKeywordTypeKind as K;
    struct Handed<'a>(&'a HashMap<String, ast::Function>);
    impl VisitMut for Handed<'_> {
        fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
            c.visit_mut_children_with(self);
            let value = applied(c).is_some_and(|(f, _)| match super::strip(f) {
                ast::Expr::Ident(i) => !self.0.contains_key(&*i.sym),
                // `(wrap(f) as any).apply(this, a)`
                ast::Expr::TsAs(a) => matches!(super::strip(&a.expr), ast::Expr::Call(_)),
                f => f.is_call(),
            });
            if !value {
                return;
            }
            if let Some(a) = c.args.first_mut().filter(|a| a.spread.is_none() && a.expr.is_this()) {
                *a.expr = ident("undefined", a.expr.span());
            }
        }
        fn visit_mut_function(&mut self, _: &mut ast::Function) {}
        fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    }
    let any = |t: &ast::TsType| matches!(t, ast::TsType::TsKeywordType(k) if matches!(k.kind, K::TsUnknownKeyword | K::TsAnyKeyword));
    if f.this_param.as_ref().is_some_and(|t| t.type_ann.as_ref().is_some_and(|t| any(&t.type_ann))) {
        f.body.visit_mut_with(&mut Handed(with));
    }
}

impl VisitMut for Calls {
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.function.visit_mut_children_with(self);
        if !self.0.contains_key(&*f.ident.sym) {
            return;
        }
        let Some(this) = f.function.this_param.take() else { return };
        f.function.params.iter_mut().for_each(|p| p.visit_mut_with(&mut Named));
        f.function.body.visit_mut_with(&mut Named);
        let ty = (*this.type_ann.expect("it has a type").type_ann).clone();
        f.function.params.insert(0, ast::Param { span: this.span, decorators: Vec::new(), pat: param(THIS, this.span, ty, false) });
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Fn(f) = e {
            hands_on(&mut f.function, &self.0);
        }
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        // `Object.create(null)` as `{}`.
        if super::is_member(&c.callee, "Object", "create") && matches!(&c.args[..], [a] if matches!(&*a.expr, ast::Expr::Lit(ast::Lit::Null(_)))) {
            *e = ast::Expr::Object(ast::ObjectLit { span: c.span, props: Vec::new() });
            return;
        }
        let Some((f, how)) = applied(c) else { return };
        let new = match f {
            ast::Expr::Ident(i) if self.0.contains_key(&*i.sym) => match how {
                "call" => Some(call(f.clone(), c.args.clone(), c.span)),
                "apply" => Some(call(f.clone(), c.args[..1].iter().cloned().chain(spread(&c.args[1..])).collect(), c.span)),
                _ => bound(i, &self.0[&*i.sym], c),
            },
            // `Math.max.apply(null, xs)`
            ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(o) if matches!(&*o.sym, "Math" | "String")) && how != "bind" => {
                let nothing = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Lit(ast::Lit::Null(_)) | ast::Expr::Ident(_) | ast::Expr::This(_));
                match c.args.split_first() {
                    Some((x, rest)) if nothing(&x.expr) => Some(call(f.clone(), if how == "call" { rest.to_vec() } else { spread(rest) }, c.span)),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(new) = new {
            *e = new;
        }
    }
}

/// Constructors with `this.m = this.m.bind(this)` for a method `m`: it is a
/// field that holds a function, which calls the method under another name.
#[derive(Default)]
struct Classes {
    /// The classes with what they extend and the names of their members.
    all: HashMap<String, (Option<String>, HashSet<String>)>,
}

impl Visit for Classes {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        c.class.visit_children_with(self);
        let parent = c.class.super_class.as_ref().map(|s| if let ast::Expr::Ident(i) = &**s { i.sym.to_string() } else { String::new() });
        let names = c.class.body.iter().filter_map(|m| match m {
            ast::ClassMember::Method(m) => super::objects::prop_name(&m.key),
            ast::ClassMember::ClassProp(p) => super::objects::prop_name(&p.key),
            _ => None,
        });
        self.all.insert(c.ident.sym.to_string(), (parent, names.collect()));
    }
}

impl Classes {
    fn extends(&self, class: &str, other: &str) -> bool {
        let mut at = class;
        for _ in 0..self.all.len() {
            match self.all.get(at) {
                Some((Some(p), _)) if p == other => return true,
                Some((Some(p), _)) => at = p,
                _ => break,
            }
        }
        false
    }

    /// Whether a class above or below has the member too.
    fn shared(&self, class: &str, member: &str) -> bool {
        self.all.iter().any(|(c, (_, names))| names.contains(member) && (self.extends(class, c) || self.extends(c, class)))
    }
}

/// `this.m === C.prototype.m` in the constructor of `C` that binds `m`, which
/// nothing extends with another `m`: it is the same until then.
struct Unbound<'n>(&'n str, &'n str);

impl VisitMut for Unbound<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Bin(b) = &*e else { return };
        let same = match b.op {
            ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq => true,
            ast::BinaryOp::NotEqEq | ast::BinaryOp::NotEq => false,
            _ => return,
        };
        let own = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if obj.is_this() && *p.sym == *self.1);
        let there = |e: &ast::Expr| super::compared::of_prototype(e) == Some((self.0, self.1));
        if own(&b.left) && there(&b.right) || own(&b.right) && there(&b.left) {
            *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: b.span, value: same }));
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `m` for `this.m = this.m.bind(this)`.
fn binds(s: &ast::Stmt) -> Option<String> {
    let ast::Stmt::Expr(ast::ExprStmt { expr, .. }) = s else { return None };
    let ast::Expr::Assign(a) = &**expr else { return None };
    let (ast::AssignOp::Assign, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)), ast::Expr::Call(c)) = (a.op, &a.left, &*a.right) else { return None };
    let (Some((f, "bind")), [this]) = (applied(c), &c.args[..]) else { return None };
    let ast::MemberProp::Ident(p) = &to.prop else { return None };
    (to.obj.is_this() && this.expr.is_this() && ast::Expr::Member(to.clone()).eq_ignore_span(f)).then(|| p.sym.to_string())
}

/// `this.name();`, or `super.name();`
fn calls_own(s: &ast::Stmt, name: &str, above: bool) -> bool {
    let ast::Stmt::Expr(ast::ExprStmt { expr, .. }) = s else { return false };
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = &**expr else { return false };
    args.is_empty()
        && match &**f {
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => !above && obj.is_this() && *p.sym == *name,
            ast::Expr::SuperProp(ast::SuperPropExpr { prop: ast::SuperProp::Ident(p), .. }) => above && *p.sym == *name,
            _ => false,
        }
}

/// Whether this is the function that `Classes` makes for method `name`.
pub(super) fn of_bound(f: &ast::ArrowExpr, name: &str) -> bool {
    let ast::ArrowFunctionBody::Expr(e) = &*f.body else { return false };
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(m), .. }) = &**e else { return false };
    matches!(&**m, ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) if p.sym.strip_prefix('%') == Some(name))
}

impl VisitMut for Classes {
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        c.visit_mut_children_with(self);
        let span = c.class.span;
        let make = c.class.body.iter().find_map(|m| match m {
            ast::ClassMember::Constructor(ast::Constructor { body: Some(b), .. }) => Some(&b.stmts[..]),
            _ => None,
        });
        let mut bound: Vec<String> = make.iter().flat_map(|b| b.iter().filter_map(binds)).collect();
        // `this.bindMethods()`, a method that does only that.
        for m in &c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let (ast::PropName::Ident(name), Some(b), false) = (&m.key, &m.function.body, m.is_static) else { continue };
            let above = b.stmts.iter().any(|s| calls_own(s, &name.sym, true));
            let called = above || make.is_some_and(|b| b.iter().any(|s| calls_own(s, &name.sym, false)));
            if called && m.function.params.is_empty() && b.stmts.iter().all(|s| calls_own(s, &name.sym, true) || binds(s).is_some()) {
                bound.extend(b.stmts.iter().filter_map(binds));
            }
        }
        for name in bound {
            if self.shared(&c.ident.sym, &name) {
                continue;
            }
            let is = |m: &ast::ClassMember| matches!(m, ast::ClassMember::Method(k) if !k.is_static && k.kind == ast::MethodKind::Method && super::objects::prop_name(&k.key).as_deref() == Some(&*name));
            let mut found = c.class.body.iter_mut().filter(|m| is(m));
            let (Some(ast::ClassMember::Method(m)), None) = (found.next(), found.next()) else { continue };
            let nothing = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsVoidKeyword });
            let f = &m.function;
            if f.type_params.is_some() {
                continue;
            }
            let Some(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(ty))) = super::desugar::fn_type(f.params.iter().map(|p| &p.pat), &nothing, span) else { continue };
            let (mut params, mut args) = (Vec::new(), Vec::new());
            for (i, p) in ty.params.into_iter().enumerate() {
                let own = format!("%b{i}");
                match p {
                    ast::TsFnParam::Ident(b) => params.push(param(&own, span, *b.type_ann.expect("checked by `fn_type`").type_ann, b.id.optional)),
                    ast::TsFnParam::Rest(mut r) => {
                        r.arg = Box::new(ast::Pat::Ident(ast::Ident::new_no_ctxt(own.as_str().into(), span).into()));
                        params.push(ast::Pat::Rest(r));
                        args.extend(spread(&[arg(ident(&own, span))]));
                        continue;
                    }
                    _ => unreachable!("not made by `fn_type`"),
                }
                args.push(arg(ident(&own, span)));
            }
            let (at, hidden) = (m.span, format!("%{name}"));
            m.key = ast::PropName::Ident(ast::IdentName::new(hidden.as_str().into(), at));
            let method = ast::MemberExpr { span: at, obj: Box::new(ast::Expr::This(ast::ThisExpr { span: at })), prop: ast::MemberProp::Ident(ast::IdentName::new(hidden.into(), at)) };
            // Functions are named by where they start, and the method starts at
            // `at`.
            let inside = Span::new(at.lo + swc_common::BytePos(1), at.hi);
            let value = arrow(params, call(ast::Expr::Member(method), args, at), inside);
            let key = ast::PropName::Ident(ast::IdentName::new(name.as_str().into(), at));
            c.class.body.push(ast::ClassMember::ClassProp(ast::ClassProp { span: at, key, value: Some(Box::new(value)), ..Default::default() }));
            for m in &mut c.class.body {
                let body = match m {
                    ast::ClassMember::Constructor(k) => k.body.as_mut().map(|b| &mut b.stmts),
                    ast::ClassMember::Method(k) => k.function.body.as_mut().map(|b| &mut b.stmts),
                    _ => None,
                };
                if let Some(b) = body {
                    b.retain(|s| binds(s).as_ref() != Some(&name));
                    b.visit_mut_with(&mut Unbound(&c.ident.sym, &name));
                }
            }
        }
    }
}

/// `super.close.call(this, x)` as `super.close(x)`.
struct Supers;

impl VisitMut for Supers {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &mut c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return };
        let (ast::Expr::SuperProp(_), [this, rest @ ..]) = (super::strip(obj), &c.args[..]) else { return };
        if !super::strip(&this.expr).is_this() || this.spread.is_some() {
            return;
        }
        let args = match (&*p.sym, rest) {
            ("call", rest) => rest.to_vec(),
            ("apply", []) => Vec::new(),
            ("apply", [list]) => vec![ast::ExprOrSpread { spread: Some(list.span()), expr: list.expr.clone() }],
            _ => return,
        };
        let method = Box::new(super::strip(obj).clone());
        *f = method;
        c.args = args;
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Supers);
    m.visit_mut_with(&mut Made);
    let mut classes = Classes::default();
    m.visit_with(&mut classes);
    m.visit_mut_with(&mut classes);
    let mut uses = Uses::default();
    m.visit_with(&mut uses);
    let Uses { mut with, others, bound: names } = uses;
    with.retain(|n, _| !others.contains(n) && names[n] == 1);
    // One whose `bind` cannot be written keeps its `this`.
    struct Bound<'f>(&'f HashMap<String, ast::Function>, HashSet<String>);
    impl Visit for Bound<'_> {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            c.visit_children_with(self);
            if let Some((ast::Expr::Ident(i), "bind")) = applied(c) {
                if self.0.get(&*i.sym).is_some_and(|f| bound(i, f, c).is_none()) {
                    self.1.insert(i.sym.to_string());
                }
            }
        }
    }
    let mut not = Bound(&with, HashSet::new());
    m.visit_with(&mut not);
    let not = not.1;
    with.retain(|n, _| !not.contains(n));
    m.visit_mut_with(&mut Calls(with));
    m.visit_mut_with(&mut Taken);
}

impl Compiler<'_> {
    /// `f.call(x, a)`, `f.apply(x, [a])` and `f.bind(x, a)` for the closure on
    /// the stack, of function type `f`, that has no `this`.
    pub(super) fn applied_call(&mut self, func: &mut Func, c: &ast::CallExpr, how: &str, f: usize) -> R<Ty> {
        let args = match c.args.split_first() {
            Some(_) if self.sig_of(f).this => &c.args[..],
            Some((this, rest)) if this.spread.is_none() => {
                if self.takes_this() && how == "bind" && rest.is_empty() {
                    let unknown = self.unknown();
                    self.coerce(func, c.span, unknown, Ty::Fn(f))?;
                    let none = arg(ast::Expr::Array(ast::ArrayLit { span: c.span, elems: Vec::new() }));
                    let got = self.library_call(func, c.span, "__bindThis", unknown, vec![this.clone(), none], None)?;
                    self.coerce(func, c.span, unknown, got)?;
                    self.coerce(func, c.span, Ty::Fn(f), unknown)?;
                    return Ok(Ty::Fn(f));
                }
                if self.takes_this() && how != "bind" {
                    // A method that was read as a value may be the function.
                    let t = func.temp(Ty::Fn(f));
                    func.emit(&format!("local.set {t}"));
                    let of = self.expr(func, &this.expr)?;
                    if of == Ty::Void {
                        func.emit("global.get $undef");
                    }
                    let of = if of == Ty::Void { Ty::Undef } else { of };
                    let x = func.temp(of);
                    func.emit(&format!("local.set {x}\nlocal.get {t}"));
                    func.this_given = Some((x, of));
                    rest
                } else {
                    self.effect(func, &this.expr)?;
                    rest
                }
            }
            Some(_) => return self.err(c.span, "a spread for `this` is not supported yet"),
            None => &[],
        };
        match how {
            "call" => return self.call_closure(func, c.span, f, "", args),
            "apply" if self.sig_of(f).this => {
                let args: Vec<_> = args[..1].iter().cloned().chain(spread(&args[1..])).collect();
                return self.call_closure(func, c.span, f, "", &args);
            }
            "apply" => return self.call_closure(func, c.span, f, "", &spread(args)),
            _ => {}
        }
        let sig = self.sig_of(f);
        func.scopes.push(HashMap::new());
        let of = format!("%f{}", func.label_ids);
        func.label_ids += 1;
        func.captured.insert(of.clone());
        self.bind_local(func, &of, Ty::Fn(f));
        let r = self.bound_call(func, c, args, &sig, ident(&of, c.span));
        func.scopes.pop();
        r
    }

    /// `o.m.bind(o)`, `o.m.call(o, x)` and `o.m.apply(o, [x])`.
    pub(super) fn applied_method(&mut self, func: &mut Func, c: &ast::CallExpr, f: &ast::Expr, how: &str) -> R<Option<Ty>> {
        let (ast::Expr::Member(m), "call" | "apply" | "bind", false, [this, args @ ..]) = (super::strip(f), how, self.in_javascript, &c.args[..]) else { return Ok(None) };
        let ast::MemberProp::Ident(p) = &m.prop else { return Ok(None) };
        if !super::untyped::plain(&m.obj) || !m.obj.eq_ignore_span(&this.expr) {
            return Ok(None);
        }
        // `xs.push.bind(xs)`
        if let ("bind", Ok(ty @ Ty::Arr(k)), []) = (how, self.type_aside(func, &m.obj), args) {
            let (rest, of) = match &*p.sym {
                "push" | "unshift" => (true, ty),
                "includes" | "indexOf" | "lastIndexOf" | "at" => (false, if &*p.sym == "at" { Ty::Num } else { self.elem(k) }),
                _ => return Ok(None),
            };
            let (span, own) = (c.span, "%item");
            let ast::Pat::Ident(x) = param(own, span, super::library::type_named(own, span), false) else { unreachable!("made by `param`") };
            let (params, given) = if rest {
                let inner = Box::new(ast::Pat::Ident(x.id.into()));
                (vec![ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: inner, type_ann: x.type_ann })], spread(&[arg(ident(own, span))]))
            } else {
                (vec![ast::Pat::Ident(x)], vec![arg(ident(own, span))])
            };
            let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
            env.insert(own.into(), of);
            func.scopes.push(HashMap::new());
            let list = format!("%f{}", func.label_ids);
            func.label_ids += 1;
            func.captured.insert(list.clone());
            self.expr(func, &m.obj)?;
            self.bind_local(func, &list, ty);
            self.type_env.borrow_mut().push(env);
            let method = ast::Expr::Member(ast::MemberExpr { span: m.span, obj: Box::new(ident(&list, span)), prop: m.prop.clone() });
            let r = self.expr(func, &arrow(params, call(method, given, span), span));
            self.type_env.borrow_mut().pop();
            func.scopes.pop();
            return r.map(Some);
        }
        let Ok(ty @ Ty::Obj(k)) = self.type_aside(func, &m.obj) else { return Ok(None) };
        let Some(sig) = self.classes[k].methods.get(&*p.sym).map(|m| m.0.clone()) else { return Ok(None) };
        match how {
            "call" => return self.expr(func, &call(f.clone(), args.to_vec(), c.span)).map(Some),
            "apply" => return self.expr(func, &call(f.clone(), spread(args), c.span)).map(Some),
            _ => {}
        }
        func.scopes.push(HashMap::new());
        let of = format!("%f{}", func.label_ids);
        func.label_ids += 1;
        func.captured.insert(of.clone());
        self.expr(func, &m.obj)?;
        self.bind_local(func, &of, ty);
        let method = ast::MemberExpr { span: m.span, obj: Box::new(ident(&of, c.span)), prop: m.prop.clone() };
        let r = self.bound_call(func, c, args, &sig, ast::Expr::Member(method));
        func.scopes.pop();
        r.map(Some)
    }

    /// `(b) => f(a, b)` for the function `f` of signature `sig` with the first
    /// arguments given.
    fn bound_call(&mut self, func: &mut Func, c: &ast::CallExpr, args: &[ast::ExprOrSpread], sig: &super::Sig, f: ast::Expr) -> R<Ty> {
        if !sig.rest && args.len() > sig.params.len() || args.iter().any(|a| a.spread.is_some()) {
            return self.err(c.span, "this use of `bind` is not supported yet");
        }
        // Those that the rest parameter takes, as an array.
        let more = args.len().saturating_sub(sig.params.len().saturating_sub(1));
        let (args, more) = if sig.rest && more > 0 { args.split_at(args.len() - more) } else { (args, &[][..]) };
        let n = func.label_ids;
        func.label_ids += 1;
        let (mut params, mut all) = (Vec::new(), Vec::new());
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        for (i, ty) in sig.params.iter().enumerate() {
            let name = format!("%b{n}_{i}");
            let ty = if *ty == Ty::Int { Ty::Num } else { *ty };
            match args.get(i) {
                Some(a) => {
                    let got = self.expr_hint(func, &a.expr, Some(ty))?;
                    self.coerce(func, a.expr.span(), ty, got)?;
                    func.captured.insert(name.clone());
                    self.bind_local(func, &name, ty);
                }
                None => {
                    env.insert(name.clone(), ty);
                    let p = param(&name, c.span, super::library::type_named(&name, c.span), false);
                    if sig.rest && i + 1 == sig.params.len() {
                        if !more.is_empty() {
                            let first = format!("{name}_first");
                            let got = self.expr_hint(func, &super::library::array_lit(more, c.span), Some(ty))?;
                            self.coerce(func, c.span, ty, got)?;
                            func.captured.insert(first.clone());
                            self.bind_local(func, &first, ty);
                            all.extend(spread(&[arg(ident(&first, c.span))]));
                        }
                        let ast::Pat::Ident(p) = p else { unreachable!("made by `param`") };
                        let inner = Box::new(ast::Pat::Ident(p.id.into()));
                        params.push(ast::Pat::Rest(ast::RestPat { span: c.span, dot3_token: c.span, arg: inner, type_ann: p.type_ann }));
                        all.extend(spread(&[arg(ident(&name, c.span))]));
                        continue;
                    }
                    params.push(p);
                }
            }
            all.push(arg(ident(&name, c.span)));
        }
        self.type_env.borrow_mut().push(env);
        let name = match applied(c).map(|(f, _)| super::strip(f)) {
            Some(ast::Expr::Ident(i)) => i.sym.to_string(),
            Some(ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. })) => p.sym.to_string(),
            _ => String::new(),
        };
        // What starts at the same place can have a name of its own.
        let own = self.functions.insert(c.span.lo.0, (format!("bound {name}"), params.len()));
        let r = self.expr(func, &arrow(params, call(f, all, c.span), c.span));
        match own {
            Some(own) => self.functions.insert(c.span.lo.0, own),
            None => self.functions.remove(&c.span.lo.0),
        };
        self.type_env.borrow_mut().pop();
        r
    }
}
