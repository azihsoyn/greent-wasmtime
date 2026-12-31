//! `Object.getPrototypeOf(x)`, `Object.prototype` and `x.constructor ===
//! Object` in TypeScript, which programs use to tell plain objects from
//! others. A prototype is an object of the library with the name of its class
//! (`__prototypeOf` in `library.ts`): it can be compared and asked for its own
//! prototype, but it has no members. `C.prototype` of a class is known without
//! one (`unions.rs`).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

fn member_of<'e>(e: &'e ast::Expr, name: &str) -> Option<&'e ast::Expr> {
    match super::strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == name => Some(obj),
        _ => None,
    }
}

fn is_object(e: &ast::Expr) -> bool {
    matches!(super::strip(e), ast::Expr::Ident(i) if &*i.sym == "Object")
}

/// `x` of `Object.getPrototypeOf(x)`.
fn asked(e: &ast::Expr) -> Option<&ast::Expr> {
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = super::strip(e) else { return None };
    let [ast::ExprOrSpread { spread: None, expr }] = &args[..] else { return None };
    let of = member_of(f, "getPrototypeOf")?;
    matches!(super::strip(of), ast::Expr::Ident(i) if matches!(&*i.sym, "Object" | "Reflect")).then_some(expr)
}

/// The classes of the file.
struct Kinds {
    classes: HashSet<String>,
    /// The constants that are only called with `.call`.
    held: HashMap<String, Held>,
}

/// What such a constant is.
#[derive(Clone, PartialEq)]
enum Held {
    /// `Uint8Array.prototype.set`, and the like for arrays and strings.
    Method(String),
    /// `Object.prototype.hasOwnProperty`
    HasOwn,
    /// The getter of `%TypedArray%.prototype[Symbol.toStringTag]`.
    Tag,
}

fn held(e: &ast::Expr) -> Option<Held> {
    if member_of(e, "hasOwnProperty").is_some_and(|o| member_of(o, "prototype").is_some_and(is_object)) {
        return Some(Held::HasOwn);
    }
    if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = bare(e) {
        let has = |i: &ast::Ident| matches!(&*i.sym, "Array" | "String") || super::typed::names().any(|n| *n == *i.sym);
        if member_of(obj, "prototype").is_some_and(|c| super::strip(c).as_ident().is_some_and(has)) {
            return Some(Held::Method(p.sym.to_string()));
        }
    }
    // `Object.getOwnPropertyDescriptor(x, Symbol.toStringTag)!.get!`
    let ast::Expr::Call(c) = bare(member_of(bare(e), "get")?) else { return None };
    let tag = |e: &ast::Expr| member_of(e, "toStringTag").is_some_and(|s| matches!(s, ast::Expr::Ident(i) if &*i.sym == "Symbol"));
    let fits = super::is_member(&c.callee, "Object", "getOwnPropertyDescriptor") && matches!(&c.args[..], [_, k] if tag(&k.expr));
    fits.then_some(Held::Tag)
}

/// Whether `e` is the getter of `%TypedArray%.prototype[Symbol.toStringTag]`,
/// taken from the prototype of the prototype of a new one or of `Uint8Array`.
pub(super) fn is_tag(e: &ast::Expr) -> bool {
    if !matches!(e, ast::Expr::Member(_)) || held(e) != Some(Held::Tag) {
        return false;
    }
    let typed = |i: &ast::Ident| super::typed::names().any(|n| *n == *i.sym);
    let Some(ast::Expr::Call(c)) = member_of(e, "get").map(bare) else { return false };
    let Some(inner) = asked(&c.args[0].expr) else { return false };
    let new = asked(inner).is_some_and(|x| matches!(bare(x), ast::Expr::New(n) if n.callee.as_ident().is_some_and(typed)));
    new || member_of(inner, "prototype").is_some_and(|c| c.as_ident().is_some_and(typed))
}

/// Whether `e` is `Uint8Array.prototype.set.call` or the like.
fn of_typed(e: &ast::Expr) -> bool {
    let of = |e: &ast::Expr| match bare(e) {
        ast::Expr::Member(m) => Some((*m.obj).clone()),
        _ => None,
    };
    let class = of(e).and_then(|e| of(&e)).and_then(|e| of(&e));
    class.is_some_and(|c| matches!(&c, ast::Expr::Ident(i) if super::typed::names().any(|n| *n == *i.sym)))
}

fn bare(e: &ast::Expr) -> &ast::Expr {
    match e {
        ast::Expr::Paren(p) => bare(&p.expr),
        ast::Expr::TsNonNull(n) => bare(&n.expr),
        e => e,
    }
}

/// The constants with such a value, and how often each name is there, is
/// declared, and is called with `.call`.
#[derive(Default)]
struct Uses {
    held: HashMap<String, Held>,
    all: HashMap<String, usize>,
    calls: HashMap<String, usize>,
}

/// `f` and the arguments of `f.call(x, a)`.
fn called(c: &ast::CallExpr) -> Option<&ast::Ident> {
    let ast::Callee::Expr(f) = &c.callee else { return None };
    member_of(f, "call")?.as_ident().filter(|_| c.args.iter().all(|a| a.spread.is_none()))
}

impl Visit for Uses {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const) {
            if let (ast::Pat::Ident(b), Some(h)) = (&d.name, d.init.as_deref().and_then(held)) {
                self.held.insert(b.id.sym.to_string(), h);
            }
        }
        v.visit_children_with(self);
    }
    // A type of the same name is something else.
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
    fn visit_ts_type_param_decl(&mut self, _: &ast::TsTypeParamDecl) {}
    fn visit_ts_interface_decl(&mut self, _: &ast::TsInterfaceDecl) {}
    fn visit_ts_type_alias_decl(&mut self, _: &ast::TsTypeAliasDecl) {}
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

impl Kinds {
    fn call(name: &str, args: Vec<ast::Expr>, like: &ast::Expr) -> ast::Expr {
        super::this::call(name, args, like.span())
    }
}

impl VisitMut for Kinds {
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let (ast::Pat::Ident(b), Some(init)) = (&d.name, &mut d.init) {
            if self.held.contains_key(&*b.id.sym) {
                // Its calls are all that is left of it.
                **init = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: init.span(), value: true }));
            }
        }
        d.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Call(c) = &*e {
            // Also `Uint8Array.prototype.set.call(x, y)`.
            let direct = match &c.callee {
                ast::Callee::Expr(f) => member_of(f, "call").and_then(held).filter(|h| matches!(h, Held::Method(_)) && c.args.iter().all(|a| a.spread.is_none())),
                _ => None,
            };
            let typed = direct.filter(|_| matches!(&c.callee, ast::Callee::Expr(f) if of_typed(f)));
            if let (Some(h), [x, more @ ..]) = (called(c).and_then(|f| self.held.get(&*f.sym)).cloned().or(typed), &c.args[..]) {
                if let Held::Method(name) = &h {
                    let obj = Box::new(ast::Expr::Paren(ast::ParenExpr { span: x.expr.span(), expr: x.expr.clone() }));
                    let f = ast::MemberExpr { span: c.span, obj, prop: ast::MemberProp::Ident(ast::IdentName::new(name.as_str().into(), c.span)) };
                    let mut call = ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), args: more.to_vec(), ..c.clone() };
                    call.visit_mut_with(self);
                    *e = ast::Expr::Call(call);
                    return;
                }
                let mut args = vec![(*x.expr).clone()];
                if h == Held::HasOwn {
                    args.extend(more.iter().take(1).map(|a| (*a.expr).clone()));
                }
                args.iter_mut().for_each(|a| a.visit_mut_with(self));
                *e = Self::call(if h == Held::HasOwn { "__ownHas" } else { "__typedTag" }, args, e);
                return;
            }
        }
        if let ast::Expr::Bin(b) = e {
            let equal = matches!(b.op, ast::BinaryOp::EqEq | ast::BinaryOp::EqEqEq);
            if equal || matches!(b.op, ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq) {
                let made = |x: &ast::Expr, of: &ast::Expr| member_of(x, "constructor").filter(|_| is_object(of)).cloned();
                if let Some(mut x) = made(&b.left, &b.right).or_else(|| made(&b.right, &b.left)) {
                    x.visit_mut_with(self);
                    let is = Self::call("__isPlain", vec![x], e);
                    *e = if equal { is } else { ast::Expr::Unary(ast::UnaryExpr { span: e.span(), op: ast::UnaryOp::Bang, arg: Box::new(is) }) };
                    return;
                }
                // `Object.getPrototypeOf(x) === C.prototype`
                let of_class = |e: &ast::Expr| member_of(e, "prototype").is_some_and(|c| !is_object(c));
                if (of_class(&b.left) && asked(&b.right).is_some()) || (of_class(&b.right) && asked(&b.left).is_some()) {
                    b.left.visit_mut_children_with(self);
                    b.right.visit_mut_children_with(self);
                    return;
                }
                // `p === C.prototype`
                for side in [&mut b.left, &mut b.right] {
                    let name = match member_of(side, "prototype").map(super::strip) {
                        Some(ast::Expr::Ident(i)) if self.classes.contains(&*i.sym) => ast::Str { span: i.span, value: i.sym.to_string().into(), raw: None },
                        _ => continue,
                    };
                    **side = Self::call("__kindNamed", vec![ast::Expr::Lit(ast::Lit::Str(name))], side);
                }
            }
        }
        if let Some(x) = asked(e) {
            let mut x = x.clone();
            x.visit_mut_with(self);
            *e = Self::call("__prototypeOf", vec![x], e);
            return;
        }
        if e.is_member() && member_of(e, "prototype").is_some_and(is_object) {
            *e = Self::call("__objectPrototype", Vec::new(), e);
            return;
        }
        // `Uint8Array.prototype`
        if let Some(ast::Expr::Ident(i)) = member_of(e, "prototype").map(super::strip) {
            if super::typed::names().any(|n| *n == *i.sym) {
                let name = ast::Str { span: i.span, value: i.sym.to_string().into(), raw: None };
                *e = Self::call("__kindNamed", vec![ast::Expr::Lit(ast::Lit::Str(name))], e);
                return;
            }
        }
        // `Object.getPrototypeOf` and `ArrayBuffer.isView` as values.
        let of = |name: &str, class: &str| member_of(e, name).is_some_and(|o| matches!(super::strip(o), ast::Expr::Ident(i) if &*i.sym == class));
        let value = if of("getPrototypeOf", "Object") { Some("__prototypeOf") } else if of("isView", "ArrayBuffer") { Some("__ArrayBuffer_isView") } else { None };
        if let Some(name) = value {
            let span = e.span();
            let x = ast::Ident::new_no_ctxt("%x".into(), span);
            let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(Self::call(name, vec![ast::Expr::Ident(x.clone())], e))));
            let any = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
            let param = ast::Pat::Ident(ast::BindingIdent { id: x, type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: any })) });
            *e = ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![param], body, ..Default::default() });
            return;
        }
        e.visit_mut_children_with(self);
    }

    // What is called is no value.
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        match c {
            ast::Callee::Expr(f) if f.is_member() => f.as_mut_member().expect("just checked").visit_mut_with(self),
            c => c.visit_mut_children_with(self),
        }
    }

    // `Object.prototype.toString`
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        let typed = |o: &ast::Expr| matches!(super::strip(o), ast::Expr::Ident(i) if super::typed::names().any(|n| *n == *i.sym));
        if !member_of(&m.obj, "prototype").is_some_and(|o| is_object(o) || typed(o)) {
            m.obj.visit_mut_with(self);
        }
        m.prop.visit_mut_with(self);
    }
}

#[derive(Default)]
struct Classes(HashSet<String>);

impl Visit for Classes {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
}

/// Rewrites them in a file that declares `own`.
pub(super) fn rewrite(m: &mut ast::Module, own: &HashSet<String>) {
    if !own.contains("Object") {
        let mut classes = Classes::default();
        m.visit_with(&mut classes);
        let mut uses = Uses::default();
        m.visit_with(&mut uses);
        // Once where it is declared.
        uses.held.retain(|n, _| uses.all[n] == uses.calls.get(n).copied().unwrap_or(0) + 1);
        m.visit_mut_with(&mut Kinds { classes: classes.0, held: uses.held });
    }
}

/// The same in a file of JavaScript that has a constant for the prototype of
/// typed arrays: `const PROTO = Uint8Array.prototype;`.
pub(super) fn in_javascript(m: &mut ast::Module, own: &HashSet<String>) {
    #[derive(Default)]
    struct Finds(bool);
    impl Visit for Finds {
        fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
            let typed = |c: &ast::Expr| super::strip(c).as_ident().is_some_and(|i| super::typed::names().any(|n| *n == *i.sym));
            self.0 |= d.init.as_deref().is_some_and(|e| member_of(e, "prototype").is_some_and(typed));
            d.visit_children_with(self);
        }
    }
    let mut finds = Finds::default();
    m.visit_with(&mut finds);
    if finds.0 {
        rewrite(m, own);
    }
}

/// Whether the program asks for a prototype.
#[derive(Default)]
struct Asks(bool);

impl Visit for Asks {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= &*i.sym == "__prototypeOf";
    }
}

/// What the library's `__parentName` does: the names of the classes that those
/// of `body` extend. `shown` gives the names that the source has.
pub(super) fn parents(body: &[ast::ModuleItem], shown: &dyn Fn(&str) -> String) -> String {
    let mut asks = Asks::default();
    body.iter().for_each(|i| i.visit_with(&mut asks));
    let mut out = String::new();
    if asks.0 {
        for i in body {
            let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
            if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
                let (name, above) = (shown(&c.ident.sym), shown(&p.sym));
                // An error that got fields of its own is still an `Error`.
                if name != above {
                    let _ = write!(out, " if (name === {name:?}) return {above:?};");
                }
            }
        }
    }
    out
}
