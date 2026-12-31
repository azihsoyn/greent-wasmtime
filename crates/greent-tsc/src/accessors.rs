//! `Object.defineProperties(P.prototype, about)` in JavaScript, as one
//! `Object.defineProperty` for each property. `about` is an object literal, or
//! a variable that is only used to build one:
//! `var about = { a: { configurable: true } }; about.a.get = function () {}`,
//! which is what Bublé makes of getters. Also the classes that Babel makes.

use std::collections::{HashMap, HashSet};

use swc_common::{BytePos, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::prop_name;
use super::records::{arg, ident};

fn literal(e: &ast::Expr) -> Option<&ast::ObjectLit> {
    if let ast::Expr::Object(o) = super::strip(e) { Some(o) } else { None }
}

fn member_name(m: &ast::MemberExpr) -> Option<String> {
    if let ast::MemberProp::Ident(p) = &m.prop { Some(p.sym.to_string()) } else { None }
}

/// `about`, `a`, `get` and the function in `about.a.get = function () {}`.
fn part(s: &ast::Stmt) -> Option<(String, String, String, &ast::Expr)> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Assign(a) = &*e.expr else { return None };
    let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return None };
    let (ast::Expr::Member(of), ast::AssignOp::Assign, ast::Expr::Fn(_)) = (&*m.obj, a.op, &*a.right) else { return None };
    let ast::Expr::Ident(about) = &*of.obj else { return None };
    Some((about.sym.to_string(), member_name(of)?, member_name(m)?, &a.right))
}

/// `P.prototype` and `about` in `Object.defineProperties(P.prototype, about)`.
fn defines(s: &ast::Stmt) -> Option<(&ast::Expr, &ast::Expr)> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Call(c) = &*e.expr else { return None };
    let [to, about] = &c.args[..] else { return None };
    let on_prototype = matches!(&*to.expr, ast::Expr::Member(m) if member_name(m).as_deref() == Some("prototype"));
    (on_prototype && super::is_member(&c.callee, "Object", "defineProperties")).then_some((&*to.expr, &*about.expr))
}

struct Count<'n>(&'n str, usize);

impl Visit for Count<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.1 += (*i.sym == *self.0) as usize;
    }
}

fn split(to: &ast::Expr, about: &ast::ObjectLit, out: &mut Vec<ast::Stmt>) -> Option<()> {
    let mut made = Vec::new();
    for p in &about.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let ast::Prop::KeyValue(kv) = &**p else { return None };
        let (span, name) = (kv.value.span(), prop_name(&kv.key)?);
        literal(&kv.value)?;
        let f = ast::MemberExpr { span, obj: Box::new(ident("Object", span)), prop: ast::MemberProp::Ident(ast::IdentName::new("defineProperty".into(), span)) };
        let key = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: name.into(), raw: None }));
        let args = vec![arg(to.clone()), arg(key), arg((*kv.value).clone())];
        let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(f))), args, ..Default::default() };
        made.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Call(call)) }));
    }
    out.extend(made);
    Some(())
}

/// The variables of `stmts` that only build such an object.
fn built(stmts: &[ast::Stmt]) -> HashMap<String, ast::ObjectLit> {
    let mut found = HashMap::new();
    for s in stmts {
        let Some(name) = defines(s).and_then(|(_, about)| if let ast::Expr::Ident(i) = about { Some(i.sym.to_string()) } else { None }) else { continue };
        let first = stmts.iter().find_map(|s| {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
            v.decls.iter().find(|d| matches!(&d.name, ast::Pat::Ident(i) if *i.id.sym == *name)).and_then(|d| literal(d.init.as_deref()?))
        });
        let Some(mut about) = first.cloned() else { continue };
        let parts: Vec<_> = stmts.iter().filter_map(part).filter(|p| p.0 == name).collect();
        let mut uses = Count(&name, 0);
        stmts.iter().for_each(|s| s.visit_with(&mut uses));
        // Its declaration, its parts and this statement.
        if uses.1 != parts.len() + 2 {
            continue;
        }
        let all = parts.iter().all(|(_, of, what, f)| {
            about.props.iter_mut().any(|p| {
                let ast::PropOrSpread::Prop(p) = p else { return false };
                let ast::Prop::KeyValue(kv) = &mut **p else { return false };
                if prop_name(&kv.key).as_ref() != Some(of) {
                    return false;
                }
                let ast::Expr::Object(o) = &mut *kv.value else { return false };
                let key = ast::PropName::Ident(ast::IdentName::new(what.as_str().into(), f.span()));
                o.props.push(ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new((*f).clone()) }))));
                true
            })
        });
        if all {
            found.insert(name, about);
        }
    }
    found
}

/// `_createClass(C, [{ key: "a", value: function a() {} }], [...])`, a helper
/// of Babel, as a statement for each method and accessor of `C`.
fn created(s: &ast::Stmt, out: &mut Vec<ast::Stmt>) -> Option<()> {
    let (e, back) = match s {
        ast::Stmt::Expr(e) => (&e.expr, false),
        ast::Stmt::Return(r) => (r.arg.as_ref()?, true),
        _ => return None,
    };
    let ast::Expr::Call(c) = super::strip(e) else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    if !matches!(&**f, ast::Expr::Ident(i) if i.sym.trim_start_matches('_').starts_with("createClass")) {
        return None;
    }
    let of = c.args.first().filter(|a| a.expr.is_ident())?;
    let span = c.span;
    let member = |obj: ast::Expr, name: &str| ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
    let mut made = Vec::new();
    for (a, is_static) in c.args[1..].iter().zip([false, true]) {
        let list = match super::strip(&a.expr) {
            ast::Expr::Array(list) => list,
            ast::Expr::Lit(ast::Lit::Null(_)) => continue,
            _ => return None,
        };
        let to = || if is_static { (*of.expr).clone() } else { ast::Expr::Member(member((*of.expr).clone(), "prototype")) };
        for p in &list.elems {
            let about = literal(&p.as_ref()?.expr)?;
            let mut name = None;
            let mut value = None;
            let mut rest = Vec::new();
            for p in &about.props {
                let ast::PropOrSpread::Prop(one) = p else { return None };
                let ast::Prop::KeyValue(kv) = &**one else { return None };
                match prop_name(&kv.key)?.as_str() {
                    "key" => match &*kv.value {
                        ast::Expr::Lit(ast::Lit::Str(s)) => name = Some(s.value.as_str()?.to_string()),
                        _ => return None,
                    },
                    "value" => value = Some(kv.value.clone()),
                    _ => rest.push(p.clone()),
                }
            }
            let name = name?;
            let e = match value {
                Some(right) => {
                    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(member(to(), &name)));
                    ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right })
                }
                None => {
                    let key = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: name.into(), raw: None }));
                    let args = vec![arg(to()), arg(key), arg(ast::Expr::Object(ast::ObjectLit { span, props: rest }))];
                    let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(member(ident("Object", span), "defineProperty"))));
                    ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() })
                }
            };
            made.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) }));
        }
    }
    out.extend(made);
    if back {
        out.push(ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(of.expr.clone()) }));
    }
    Some(())
}

/// Gives `f` the statements of a file, and what it imports and exports. This
/// stays between the statements where it is: as an empty one with its number.
pub(super) fn statements(m: &mut ast::Module, f: impl FnOnce(Vec<ast::Stmt>, &mut dyn Iterator<Item = &ast::ModuleItem>) -> Vec<ast::Stmt>) {
    let mut others = Vec::new();
    let body = std::mem::take(&mut m.body).into_iter().map(|i| match i {
        ast::ModuleItem::Stmt(s) => s,
        i => {
            others.push(i);
            ast::Stmt::Empty(ast::EmptyStmt { span: Span::new(HELD, HELD + BytePos(others.len() as u32)) })
        }
    });
    let body = body.collect();
    let stmts = f(body, &mut others.iter());
    let mut others: Vec<_> = others.into_iter().map(Some).collect();
    let back = |s| match s {
        ast::Stmt::Empty(e) if e.span.lo == HELD => others[(e.span.hi - HELD).0 as usize - 1].take().expect("each is there once"),
        s => ast::ModuleItem::Stmt(s),
    };
    m.body = stmts.into_iter().map(back).collect();
}

/// Where nothing of the source is.
const HELD: BytePos = BytePos(u32::MAX - 1_000_000);

pub(super) struct Accessors;

/// `Object.defineProperties(F, { a: { get() {} }, b: { value: 1 } })` for a
/// function `F` of the same statements, or a variable that holds its
/// prototype, as a statement for each property. One with a value is stored.
fn of_function(s: &ast::Stmt, functions: &HashMap<String, Option<String>>, out: &mut Vec<ast::Stmt>) -> Option<()> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Call(c) = &*e.expr else { return None };
    let to = match c.args.first().map(|a| &*a.expr)? {
        ast::Expr::Ident(i) => match functions.get(&*i.sym)? {
            None => ast::Expr::Ident(i.clone()),
            Some(f) => ast::Expr::Member(ast::MemberExpr { span: i.span, obj: Box::new(ident(f, i.span)), prop: ast::MemberProp::Ident(ast::IdentName::new("prototype".into(), i.span)) }),
        },
        ast::Expr::Member(m) if member_name(m).as_deref() == Some("prototype") && matches!(&*m.obj, ast::Expr::Ident(i) if functions.get(&*i.sym) == Some(&None)) => ast::Expr::Member(m.clone()),
        _ => return None,
    };
    let mut all: Vec<(String, &ast::ObjectLit)> = Vec::new();
    match &c.args[1..] {
        [about] if super::is_member(&c.callee, "Object", "defineProperties") => {
            for p in &literal(&about.expr)?.props {
                let ast::PropOrSpread::Prop(p) = p else { return None };
                let ast::Prop::KeyValue(kv) = &**p else { return None };
                all.push((prop_name(&kv.key)?, literal(&kv.value)?));
            }
        }
        [key, about] if super::is_member(&c.callee, "Object", "defineProperty") => match &*key.expr {
            ast::Expr::Lit(ast::Lit::Str(s)) => all.push((s.value.as_str()?.to_string(), literal(&about.expr)?)),
            _ => return None,
        },
        _ => return None,
    }
    let mut made = Vec::new();
    for (name, about) in all {
        let span = about.span;
        let mut value = None;
        for p in &about.props {
            let ast::PropOrSpread::Prop(p) = p else { return None };
            match &**p {
                ast::Prop::KeyValue(kv) if prop_name(&kv.key).as_deref() == Some("value") => value = Some(kv.value.clone()),
                ast::Prop::Shorthand(i) if &*i.sym == "value" => value = Some(Box::new(ast::Expr::Ident(i.clone()))),
                _ => {}
            }
        }
        if matches!(&*name, "constructor" | "name" | "length" | "prototype") {
            return None;
        }
        let member = |obj: ast::Expr, name: &str| ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
        // A method that `for (k in x)` does not show stays as it is, and
        // `prototypes.rs` knows it.
        let plain = super::prototypes::plain_value(&ast::Expr::Object(about.clone()));
        let hidden = to.is_member() && matches!(plain, Some((ast::Expr::Fn(_), false)));
        let e = match value.filter(|_| !hidden) {
            Some(right) => {
                let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(member(to.clone(), &name)));
                ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right })
            }
            None => {
                let key = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: name.into(), raw: None }));
                let args = vec![arg(to.clone()), arg(key), arg(ast::Expr::Object(about.clone()))];
                let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(member(ident("Object", span), "defineProperty"))));
                ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() })
            }
        };
        made.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) }));
    }
    out.extend(made);
    Some(())
}

/// The functions that `stmts` declare and use the prototype of, and the
/// variables that hold these prototypes.
fn functions(stmts: &[ast::Stmt]) -> HashMap<String, Option<String>> {
    let mut found: HashMap<String, Option<String>> = stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s { Some((f.ident.sym.to_string(), None)) } else { None }).collect();
    for s in stmts {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
        for d in &v.decls {
            let (ast::Pat::Ident(i), Some(ast::Expr::Member(m))) = (&d.name, d.init.as_deref()) else { continue };
            let ast::Expr::Ident(of) = &*m.obj else { continue };
            if member_name(m).as_deref() == Some("prototype") && found.get(&*of.sym) == Some(&None) {
                found.insert(i.id.sym.to_string(), Some(of.sym.to_string()));
            }
        }
    }
    let mut has = Prototypes::default();
    stmts.visit_with(&mut has);
    found.retain(|n, of| of.is_some() || has.0.contains(n));
    found
}

/// The names in `P.prototype`.
#[derive(Default)]
struct Prototypes(std::collections::HashSet<String>);

impl Visit for Prototypes {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if let (Some("prototype"), ast::Expr::Ident(i)) = (member_name(m).as_deref(), &*m.obj) {
            self.0.insert(i.sym.to_string());
        }
        m.visit_children_with(self);
    }
}

/// `others` are the names that something besides `stmts` uses.
fn rewrite(stmts: Vec<ast::Stmt>, others: &HashSet<String>) -> Vec<ast::Stmt> {
    let defining = |s: &ast::Stmt| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(c) if ["defineProperty", "defineProperties"].iter().any(|n| super::is_member(&c.callee, "Object", n))));
    let all = if stmts.iter().any(defining) { stmts.clone() } else { Vec::new() };
    let mut functions = None;
    let mut split_up = Vec::with_capacity(stmts.len());
    for s in stmts {
        let done = if defining(&s) { of_function(&s, functions.get_or_insert_with(|| self::functions(&all)), &mut split_up) } else { created(&s, &mut split_up) };
        if done.is_none() {
            split_up.push(s);
        }
    }
    let stmts = split_up;
    if !stmts.iter().any(|s| defines(s).is_some()) {
        return stmts;
    }
    let mut built = built(&stmts);
    built.retain(|n, _| !others.contains(n));
    let mut out = Vec::with_capacity(stmts.len());
    for mut s in stmts {
        if part(&s).is_some_and(|p| built.contains_key(&p.0)) {
            continue;
        }
        if let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut s {
            v.decls.retain(|d| !matches!(&d.name, ast::Pat::Ident(i) if built.contains_key(&*i.id.sym)));
            if v.decls.is_empty() {
                continue;
            }
        }
        let done = defines(&s).and_then(|(to, about)| {
            let about = match about {
                ast::Expr::Ident(i) => built.get(&*i.sym)?,
                e => literal(e)?,
            };
            split(to, about, &mut out)
        });
        if done.is_none() {
            out.push(s);
        }
    }
    out
}

impl VisitMut for Accessors {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        *stmts = rewrite(std::mem::take(stmts), &HashSet::new());
        stmts.visit_mut_children_with(self);
    }
    fn visit_mut_module(&mut self, m: &mut ast::Module) {
        statements(m, |stmts, others| {
            let mut used = super::modules::Idents::default();
            others.for_each(|i| i.visit_with(&mut used));
            rewrite(stmts, &used.0)
        });
        m.visit_mut_children_with(self);
    }
}
