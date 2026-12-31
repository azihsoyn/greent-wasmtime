//! Files that webpack or browserify has joined into one, taken apart again: module `3` of
//! `a.js` is read as the file `a.js/3.js`, and `a.js` requires the first one.
//! The classes and variables of each are then those of a file, not of a
//! function.

use std::{cell::RefCell, collections::HashMap, path::{Path, PathBuf}, rc::Rc};

use swc_common::{BytePos, Span, Spanned, input::StringInput};
use swc_ecma_ast as ast;
use swc_ecma_parser::{Parser, Syntax};
use swc_ecma_visit::{Visit, VisitWith};

/// The name of webpack's own `require`.
const REQUIRE: &str = "__webpack_require__";
const PARAMS: [&str; 3] = ["module", "exports", REQUIRE];

/// The files of a bundle, by their places, and which is first.
struct Bundle {
    first: usize,
    files: Vec<Option<String>>,
}

fn is_name(e: &ast::Expr, name: &str) -> bool {
    matches!(super::strip(e), ast::Expr::Ident(i) if &*i.sym == name)
}

fn key(e: &ast::Expr) -> Option<String> {
    match super::strip(e) {
        ast::Expr::Lit(ast::Lit::Num(n)) => Some(n.value.to_string()),
        ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    }
}

fn names(f: &ast::Function) -> Option<Vec<&str>> {
    f.params.iter().map(|p| if let ast::Pat::Ident(i) = &p.pat { Some(&*i.id.sym) } else { None }).collect()
}

/// `f(a)`, for a function that is written there.
fn called(e: &ast::Expr) -> Option<(&ast::Function, &[ast::ExprOrSpread])> {
    let ast::Expr::Call(c) = super::strip(e) else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let ast::Expr::Fn(f) = super::strip(f) else { return None };
    Some((&f.function, &c.args))
}

/// What the file gives: `module.exports = x`, or the `x` of
/// `(function (root, factory) { ... })(this, function () { return x; })`.
fn value(m: &ast::Module) -> Option<&ast::Expr> {
    let mut all = m.body.iter().filter(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Empty(_))));
    let (Some(ast::ModuleItem::Stmt(ast::Stmt::Expr(e))), None) = (all.next(), all.next()) else { return None };
    if let ast::Expr::Assign(a) = super::strip(&e.expr) {
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)) = &a.left else { return None };
        let whole = is_name(&to.obj, "module") && matches!(&to.prop, ast::MemberProp::Ident(p) if &*p.sym == "exports");
        return whole.then_some(&*a.right);
    }
    let (f, [_, factory]) = called(&e.expr)? else { return None };
    if names(f)?.get(1) != Some(&"factory") {
        return None;
    }
    let ast::Expr::Fn(factory) = super::strip(&factory.expr) else { return None };
    let [ast::Stmt::Return(r)] = &factory.function.body.as_ref()?.stmts[..] else { return None };
    r.arg.as_deref().filter(|_| factory.function.params.is_empty())
}

/// The calls of webpack's `require` in a file, and whether that is all that is
/// done with it.
struct Requires<'k> {
    keys: &'k HashMap<String, usize>,
    calls: Vec<(Span, usize)>,
    known: bool,
}

impl Visit for Requires<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let (ast::Callee::Expr(f), [a]) = (&c.callee, &c.args[..]) {
            if is_name(f, REQUIRE) {
                match key(&a.expr).and_then(|k| self.keys.get(&k)) {
                    Some(&at) => self.calls.push((c.span, at)),
                    None => self.known = false,
                }
                return;
            }
        }
        c.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.known &= &*i.sym != REQUIRE;
    }
}

/// The key of the first file: `return __webpack_require__(0)`, or with
/// `__webpack_require__.s = 0`.
fn first(f: &ast::Function) -> Option<String> {
    let ast::Stmt::Return(r) = f.body.as_ref()?.stmts.last()? else { return None };
    let ast::Expr::Call(c) = super::strip(r.arg.as_deref()?) else { return None };
    let ([a], ast::Callee::Expr(f)) = (&c.args[..], &c.callee) else { return None };
    let to = match super::strip(&a.expr) {
        ast::Expr::Assign(s) => &*s.right,
        e => e,
    };
    key(to).filter(|_| is_name(f, REQUIRE))
}

fn at(p: BytePos) -> usize {
    (p.0 - 1) as usize
}

/// The text in `body`, with these calls as those of the files of the bundle.
fn with_requires(text: &str, body: &ast::FunctionBody, calls: Vec<(Span, usize)>) -> String {
    let (mut file, mut from) = (String::new(), at(body.span().lo) + 1);
    for (span, to) in calls {
        file.push_str(&text[from..at(span.lo)]);
        file.push_str(&format!("require(\"./{to}.js\")"));
        from = at(span.hi);
    }
    file.push_str(&text[from..at(body.span().hi) - 1]);
    file
}

fn split(text: &str) -> Option<Bundle> {
    if !text.contains("__webpack_require__(") {
        return None;
    }
    let end = BytePos(1 + text.len() as u32);
    let module = Parser::new(Syntax::default(), StringInput::new(text, BytePos(1), end), None).parse_module().ok()?;
    let (runs, [all]) = called(value(&module)?)? else { return None };
    let files: Vec<(String, Option<&ast::Function>)> = match super::strip(&all.expr) {
        ast::Expr::Array(a) => a.elems.iter().enumerate().map(|(i, e)| match e {
            None => Some((i.to_string(), None)),
            Some(e) => match super::strip(&e.expr) {
                ast::Expr::Fn(f) => Some((i.to_string(), Some(&*f.function))),
                _ => None,
            },
        }).collect::<Option<_>>()?,
        ast::Expr::Object(o) => o.props.iter().map(|p| {
            let ast::PropOrSpread::Prop(p) = p else { return None };
            match &**p {
                ast::Prop::KeyValue(kv) => match super::strip(&kv.value) {
                    ast::Expr::Fn(f) => Some((super::objects::prop_name(&kv.key)?, Some(&*f.function))),
                    _ => None,
                },
                _ => None,
            }
        }).collect::<Option<_>>()?,
        _ => return None,
    };
    let keys: HashMap<String, usize> = files.iter().enumerate().map(|(i, f)| (f.0.clone(), i)).collect();
    let first = *keys.get(&first(runs)?)?;
    let mut out = Vec::new();
    for (_, f) in &files {
        let Some(f) = f else {
            out.push(None);
            continue;
        };
        if names(f)?.iter().zip(PARAMS).any(|(n, p)| *n != p) || f.params.len() > PARAMS.len() {
            return None;
        }
        let body = f.body.as_ref()?;
        let mut requires = Requires { keys: &keys, calls: Vec::new(), known: true };
        body.visit_with(&mut requires);
        if !requires.known {
            return None;
        }
        out.push(Some(with_requires(text, body, requires.calls)));
    }
    Some(Bundle { first, files: out })
}

/// The `require("x")` of a file in a bundle of browserify that are of others in
/// it, by `{ "x": 2 }`.
struct Mapped<'k> {
    map: HashMap<String, Option<usize>>,
    keys: &'k HashMap<String, usize>,
    calls: Vec<(Span, usize)>,
    known: bool,
}

impl Visit for Mapped<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let (ast::Callee::Expr(f), [a]) = (&c.callee, &c.args[..]) {
            if is_name(f, "require") {
                match key(&a.expr) {
                    Some(k) => match self.map.get(&k) {
                        Some(Some(at)) => self.calls.push((c.span, *at)),
                        // One that is not in the bundle.
                        _ => self.known &= !k.starts_with('.') && !self.keys.contains_key(&k),
                    },
                    None => self.known = false,
                }
                return;
            }
        }
        c.visit_children_with(self);
    }
}

/// `{ 1: [function (require, module, exports) { ... }, { "./b": 2 }], 2: ... }`
/// and `[1]` of `prelude({ ... }, {}, [1])`, also in `prelude(...)(1)`.
fn joined(e: &ast::Expr) -> Option<(&ast::ObjectLit, String)> {
    let ast::Expr::Call(c) = super::strip(e) else { return None };
    let ast::Callee::Expr(callee) = &c.callee else { return None };
    match &c.args[..] {
        [one] => joined(callee).map(|(o, first)| (o, key(&one.expr).unwrap_or(first))),
        [all, cache, entries] => {
            let (ast::Expr::Object(all), ast::Expr::Object(cache), ast::Expr::Array(entries)) = (super::strip(&all.expr), super::strip(&cache.expr), super::strip(&entries.expr)) else { return None };
            let [Some(entry)] = &entries.elems[..] else { return None };
            cache.props.is_empty().then_some((all, key(&entry.expr)?))
        }
        _ => None,
    }
}

/// The files of a bundle of browserify:
/// `(function (f) { ... module.exports = f() ... })(function () { return prelude(...)(1); })`,
/// or only the call of the prelude.
fn browserify(text: &str) -> Option<Bundle> {
    if !text.contains("Cannot find module '") || !text.contains("MODULE_NOT_FOUND") {
        return None;
    }
    let end = BytePos(1 + text.len() as u32);
    let module = Parser::new(Syntax::default(), StringInput::new(text, BytePos(1), end), None).parse_module().ok()?;
    let mut all = module.body.iter().filter(|i| !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Empty(_))));
    let (Some(ast::ModuleItem::Stmt(ast::Stmt::Expr(e))), None) = (all.next(), all.next()) else { return None };
    let whole = match super::strip(&e.expr) {
        ast::Expr::Assign(a) => match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)) if is_name(&to.obj, "module") => &*a.right,
            _ => return None,
        },
        e => e,
    };
    let (files, first) = joined(whole).or_else(|| {
        let (f, [factory]) = called(whole)? else { return None };
        let ast::Expr::Fn(factory) = super::strip(&factory.expr) else { return None };
        let [name] = names(f)?[..] else { return None };
        let start = text[at(f.span.lo)..at(f.span.hi)].split_whitespace().collect::<String>();
        let ast::Stmt::Return(r) = factory.function.body.as_ref()?.stmts.last()? else { return None };
        joined(r.arg.as_deref()?).filter(|_| start.contains(&format!("module.exports={name}()")) && factory.function.params.is_empty())
    })?;
    let mut found = Vec::new();
    for p in &files.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let ast::Prop::KeyValue(kv) = &**p else { return None };
        let ast::Expr::Array(two) = super::strip(&kv.value) else { return None };
        let [Some(f), Some(map)] = &two.elems[..] else { return None };
        let (ast::Expr::Fn(f), ast::Expr::Object(map)) = (super::strip(&f.expr), super::strip(&map.expr)) else { return None };
        if names(&f.function)?.iter().zip(["require", "module", "exports"]).any(|(n, p)| *n != p) || f.function.params.len() > 3 {
            return None;
        }
        found.push((super::objects::prop_name(&kv.key)?, f.function.body.as_ref()?, map));
    }
    let keys: HashMap<String, usize> = found.iter().enumerate().map(|(i, f)| (f.0.clone(), i)).collect();
    let mut out = Vec::new();
    for (_, body, map) in &found {
        let mut to = HashMap::new();
        for p in &map.props {
            let ast::PropOrSpread::Prop(p) = p else { return None };
            let ast::Prop::KeyValue(kv) = &**p else { return None };
            to.insert(super::objects::prop_name(&kv.key)?, key(&kv.value).and_then(|k| keys.get(&k).copied()));
        }
        let mut requires = Mapped { map: to, keys: &keys, calls: Vec::new(), known: true };
        body.visit_with(&mut requires);
        if !requires.known {
            return None;
        }
        out.push(Some(with_requires(text, body, requires.calls)));
    }
    Some(Bundle { first: *keys.get(&first)?, files: out })
}

/// Reads files, and those that are in bundles.
pub(super) struct Bundles<'a> {
    load: super::modules::Load<'a>,
    known: RefCell<HashMap<PathBuf, Option<Rc<Bundle>>>>,
}

impl<'a> Bundles<'a> {
    pub(super) fn new(load: super::modules::Load<'a>) -> Self {
        Bundles { load, known: Default::default() }
    }

    fn bundle(&self, path: &Path, text: &str) -> Option<Rc<Bundle>> {
        if let Some(b) = self.known.borrow().get(path) {
            return b.clone();
        }
        let found = path.extension().filter(|e| *e == "js" || *e == "cjs").and_then(|_| split(text).or_else(|| browserify(text))).map(Rc::new);
        self.known.borrow_mut().insert(path.to_path_buf(), found.clone());
        found
    }

    pub(super) fn read(&self, path: &Path) -> Option<String> {
        if let Some(text) = (self.load)(path) {
            return Some(match self.bundle(path, &text) {
                Some(b) => format!("module.exports = require(\"./{}/{}.js\");", path.file_name()?.to_string_lossy(), b.first),
                None => text,
            });
        }
        let of = path.parent().filter(|p| self.known.borrow().get(*p).is_some_and(Option::is_some))?;
        let b = self.known.borrow().get(of).cloned()??;
        let at: usize = path.file_name()?.to_str()?.strip_suffix(".js")?.parse().ok()?;
        b.files.get(at)?.clone()
    }
}
