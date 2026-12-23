//! Files of JavaScript that use `require` and `module.exports` get `import`
//! and `export` instead. An `import` runs before everything else in its file,
//! so a file may only be required before the first statement that does more
//! than declare something. What does not fit is an error.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

type Fail = (Span, String);

/// Whether a file uses `require`, `module` or `exports`, and does not declare
/// them.
struct Uses(bool);

impl Visit for Uses {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= matches!(&*i.sym, "require" | "module" | "exports" | "__dirname" | "__filename");
    }
}

fn ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(name.into(), span)
}

/// `m` in `require("m")`.
fn required(e: &ast::Expr) -> Option<&ast::Str> {
    let ast::Expr::Call(c) = e else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    match (&**f, &c.args[..]) {
        (ast::Expr::Ident(i), [ast::ExprOrSpread { spread: None, expr }]) if &*i.sym == "require" => match &**expr {
            ast::Expr::Lit(ast::Lit::Str(s)) => Some(s),
            _ => None,
        },
        _ => None,
    }
}

fn is_name(e: &ast::Expr, name: &str) -> bool {
    matches!(e, ast::Expr::Ident(i) if &*i.sym == name)
}

/// `of.name`
fn member(e: &ast::Expr) -> Option<(&ast::Expr, &ast::IdentName)> {
    match e {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => Some((obj, p)),
        _ => None,
    }
}

/// `module.exports` or `exports`.
fn all_exports(e: &ast::Expr) -> bool {
    is_name(e, "exports") || member(e).is_some_and(|(of, p)| is_name(of, "module") && &*p.sym == "exports")
}

/// `k` in `exports.k` and `module.exports.k`.
fn exported(e: &ast::Expr) -> Option<&ast::IdentName> {
    member(e).filter(|(of, _)| all_exports(of)).map(|(_, k)| k)
}

fn target(a: &ast::AssignExpr) -> Option<ast::Expr> {
    match &a.left {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if a.op == ast::AssignOp::Assign => Some(ast::Expr::Member(m.clone())),
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if a.op == ast::AssignOp::Assign => Some(ast::Expr::Ident(i.id.clone())),
        _ => None,
    }
}

/// Whether the test of `if (typeof module !== "undefined" && module.exports)`
/// is one that holds in such a file.
fn holds(e: &ast::Expr) -> bool {
    let known = |e: &ast::Expr| matches!(e, ast::Expr::Ident(i) if matches!(&*i.sym, "module" | "exports" | "require"));
    let kind = |e: &ast::Expr| matches!(e, ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && (known(&u.arg) || all_exports(&u.arg)));
    match e {
        ast::Expr::Paren(p) => holds(&p.expr),
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::LogicalAnd => holds(&b.left) && holds(&b.right),
        ast::Expr::Bin(b) => {
            let ast::Expr::Lit(ast::Lit::Str(s)) = &*b.right else { return false };
            let same = match b.op {
                ast::BinaryOp::EqEq | ast::BinaryOp::EqEqEq => true,
                ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq => false,
                _ => return false,
            };
            let of = match &*b.left {
                ast::Expr::Unary(u) if is_name(&u.arg, "require") => "function",
                _ => "object",
            };
            kind(&b.left) && (s.value == *of) == same
        }
        e => known(e) || all_exports(e),
    }
}

/// Whether a value is made without running code that could do more.
fn quiet(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::Lit(_) | ast::Expr::Ident(_) | ast::Expr::Fn(_) | ast::Expr::Arrow(_) | ast::Expr::Class(_) => true,
        ast::Expr::Member(m) => quiet(&m.obj),
        ast::Expr::Unary(u) => quiet(&u.arg),
        ast::Expr::Paren(p) => quiet(&p.expr),
        ast::Expr::Array(a) => a.elems.iter().flatten().all(|e| quiet(&e.expr)),
        ast::Expr::Object(o) => o.props.iter().all(|p| match p {
            ast::PropOrSpread::Prop(p) => !matches!(&**p, ast::Prop::KeyValue(kv) if !quiet(&kv.value)),
            ast::PropOrSpread::Spread(s) => quiet(&s.expr),
        }),
        ast::Expr::New(n) => matches!(&*n.callee, ast::Expr::Ident(i) if matches!(&*i.sym, "Map" | "Set" | "WeakMap" | "Array")) && n.args.iter().flatten().all(|a| quiet(&a.expr)),
        ast::Expr::Assign(a) => quiet(&a.right),
        e => required(e).is_some(),
    }
}

fn quiet_stmt(s: &ast::Stmt) -> bool {
    match s {
        ast::Stmt::Decl(ast::Decl::Var(v)) => v.decls.iter().all(|d| d.init.as_deref().is_none_or(quiet)),
        ast::Stmt::Decl(_) | ast::Stmt::Empty(_) => true,
        ast::Stmt::Expr(e) => quiet(&e.expr),
        _ => false,
    }
}

/// What `const x = require("m")`, `const { a, b: c } = require("m")` and
/// `const x = require("m").a` import.
fn imported(d: &ast::VarDeclarator) -> Option<(ast::Str, Vec<ast::ImportSpecifier>)> {
    let span = d.span;
    let named = |local: &ast::BindingIdent, name: Option<&str>| {
        let imported = name.map(|n| ast::ModuleExportName::Ident(ident(n, span)));
        ast::ImportSpecifier::Named(ast::ImportNamedSpecifier { span, local: local.id.clone(), imported, is_type_only: false })
    };
    let init = d.init.as_deref()?;
    match (&d.name, required(init)) {
        (ast::Pat::Ident(i), Some(src)) => Some((src.clone(), vec![ast::ImportSpecifier::Default(ast::ImportDefaultSpecifier { span, local: i.id.clone() })])),
        (ast::Pat::Object(o), Some(src)) => {
            let names: Option<Vec<_>> = o
                .props
                .iter()
                .map(|p| match p {
                    ast::ObjectPatProp::Assign(a) if a.value.is_none() => Some(named(&a.key, None)),
                    ast::ObjectPatProp::KeyValue(kv) => match (super::objects::prop_name(&kv.key), &*kv.value) {
                        (Some(k), ast::Pat::Ident(i)) => Some(named(i, Some(&k))),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            Some((src.clone(), names?))
        }
        (ast::Pat::Ident(i), None) => {
            let (of, name) = member(init)?;
            Some((required(of)?.clone(), vec![named(i, Some(&name.sym))]))
        }
        _ => None,
    }
}

struct File<'p> {
    entry: bool,
    path: &'p Path,
    /// Its top-level names.
    declared: HashSet<String>,
    out: Vec<ast::ModuleItem>,
    /// The variable for each `exports.k`.
    exports: HashMap<String, String>,
    whole: bool,
    /// The names of modules that are required inside expressions.
    inline: HashMap<String, String>,
    /// Whether only declarations came before.
    first: bool,
    /// How many names functions and blocks import.
    inner: usize,
    in_function: bool,
    fail: Option<Fail>,
}

impl File<'_> {
    fn error(&mut self, span: Span, why: &str) {
        self.fail.get_or_insert((span, why.into()));
    }

    fn import(&mut self, span: Span, src: &ast::Str, specifiers: Vec<ast::ImportSpecifier>) {
        let name = src.value.to_string_lossy();
        if name.starts_with('.') && (!self.first || self.in_function) {
            self.error(span, "`require` of a file after other statements, or in a function, is not supported yet");
        }
        let d = ast::ImportDecl { span, specifiers, src: Box::new(src.clone()), type_only: false, with: None, phase: ast::ImportPhase::Evaluation };
        self.out.insert(0, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(d)));
    }

    fn export(&mut self, span: Span, local: &str, name: &str) {
        let of = |n: &str| ast::ModuleExportName::Ident(ident(n, span));
        let s = ast::ExportNamedSpecifier { span, orig: of(local), exported: Some(of(name)), is_type_only: false };
        let specifiers = vec![ast::ExportSpecifier::Named(s)];
        let d = ast::NamedExport { span, specifiers, src: None, type_only: false, with: None };
        self.out.push(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportNamed(d)));
    }

    fn push(&mut self, mut s: ast::Stmt) {
        s.visit_mut_with(self);
        self.out.push(ast::ModuleItem::Stmt(s));
    }

    /// `exports.name = value`, or all of the exports if `name` is "default".
    fn give(&mut self, span: Span, name: &str, value: Box<ast::Expr>) {
        if let Some(local) = self.exports.get(name) {
            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ident(local, span).into()));
            let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: value };
            return self.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(set)) }));
        }
        let mut local = format!("%{name}");
        match *value {
            ast::Expr::Ident(i) if self.declared.contains(&*i.sym) => local = i.sym.to_string(),
            ast::Expr::Class(c) => {
                let own = c.ident.as_ref().map(|i| i.sym.to_string()).filter(|n| !self.declared.contains(n));
                local = own.unwrap_or(local);
                self.push(ast::Stmt::Decl(ast::Decl::Class(ast::ClassDecl { ident: ident(&local, span), declare: false, class: c.class })));
            }
            value => {
                let d = ast::VarDeclarator { span, name: ast::Pat::Ident(ident(&local, span).into()), init: Some(Box::new(value)), definite: false };
                let v = ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() };
                self.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(v))));
            }
        }
        self.export(span, &local, name);
        self.exports.insert(name.into(), local);
    }

    /// `module.exports = { a, b: 1, c() {} }`
    fn give_all(&mut self, span: Span, value: Box<ast::Expr>) {
        if std::mem::replace(&mut self.whole, true) || !self.exports.is_empty() {
            return self.error(span, "`module.exports` is set after other exports");
        }
        let ast::Expr::Object(o) = *value else { return self.give(span, "default", value) };
        for p in o.props {
            let at = p.span();
            let ast::PropOrSpread::Prop(p) = p else { return self.error(at, "a spread in `module.exports` is not supported yet") };
            let (key, value) = match *p {
                ast::Prop::Shorthand(i) => (i.sym.to_string(), ast::Expr::Ident(i)),
                ast::Prop::KeyValue(kv) => match super::objects::prop_name(&kv.key) {
                    Some(k) => (k, *kv.value),
                    None => return self.error(at, "a computed name in `module.exports` is not supported yet"),
                },
                ast::Prop::Method(m) => match super::objects::prop_name(&m.key) {
                    Some(k) => (k, ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function })),
                    None => return self.error(at, "a computed name in `module.exports` is not supported yet"),
                },
                _ => return self.error(at, "a getter in `module.exports` is not supported yet"),
            };
            let mut this = This(false);
            if let ast::Expr::Fn(f) = &value {
                f.function.visit_children_with(&mut this);
            }
            if this.0 {
                return self.error(at, "`this` in a function in `module.exports` is not supported yet");
            }
            self.give(at, &key, Box::new(value));
        }
    }

    fn declarator(&mut self, kind: ast::VarDeclKind, d: ast::VarDeclarator) {
        match imported(&d) {
            Some((src, names)) => self.import(d.span, &src, names),
            None => self.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: d.span, kind, decls: vec![d], ..Default::default() })))),
        }
    }

    fn stmt(&mut self, s: ast::Stmt) {
        let still = self.first && quiet_stmt(&s);
        match s {
            ast::Stmt::Decl(ast::Decl::Var(v)) => {
                let kind = v.kind;
                v.decls.into_iter().for_each(|d| self.declarator(kind, d));
            }
            ast::Stmt::If(i) if holds(&i.test) => match *i.cons {
                ast::Stmt::Block(b) => b.stmts.into_iter().for_each(|s| self.stmt(s)),
                s => self.stmt(s),
            },
            ast::Stmt::Expr(e) => self.expr(e.span, e.expr),
            s => self.push(s),
        }
        self.first = still;
    }

    /// A statement that is an expression.
    fn expr(&mut self, span: Span, mut e: Box<ast::Expr>) {
        if let Some(src) = required(&e) {
            return self.import(span, &src.clone(), Vec::new());
        }
        // `Object.defineProperty(exports, "__esModule", { value: true })`
        if matches!(&*e, ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "defineProperty") && c.args.first().is_some_and(|a| all_exports(&a.expr))) {
            return;
        }
        if let ast::Expr::Assign(a) = &mut *e {
            let to = target(a);
            if to.as_ref().is_some_and(all_exports) {
                // `module.exports = exports = value`
                while let ast::Expr::Assign(b) = &mut *a.right {
                    if !target(b).as_ref().is_some_and(all_exports) {
                        break;
                    }
                    a.right = std::mem::replace(&mut b.right, Box::new(ast::Expr::Invalid(ast::Invalid { span })));
                }
                return self.give_all(span, a.right.clone());
            }
            if let Some(k) = to.as_ref().and_then(exported) {
                return match &*k.sym {
                    "__esModule" => {}
                    "default" => self.error(span, "`exports.default` is not supported yet"),
                    k => self.give(span, k, a.right.clone()),
                };
            }
        }
        self.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: e }));
    }
}

/// `this`, but not that of functions inside.
struct This(bool);

impl Visit for This {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// What is left inside statements.
impl VisitMut for File<'_> {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let was = std::mem::replace(&mut self.in_function, true);
        f.visit_mut_children_with(self);
        self.in_function = was;
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let was = std::mem::replace(&mut self.in_function, true);
        f.visit_mut_children_with(self);
        self.in_function = was;
    }

    /// `const x = require("m")` in a function or block: the import gets a name
    /// that is used nowhere else.
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let mut names = Vec::new();
        for s in stmts.iter_mut() {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
            for d in std::mem::take(&mut v.decls) {
                let Some((src, mut specifiers)) = imported(&d) else {
                    v.decls.push(d);
                    continue;
                };
                for s in &mut specifiers {
                    let (ast::ImportSpecifier::Default(ast::ImportDefaultSpecifier { local, .. }) | ast::ImportSpecifier::Named(ast::ImportNamedSpecifier { local, .. })) = s else { continue };
                    let name = local.sym.to_string();
                    let new = format!("{name}%{}", self.inner);
                    self.inner += 1;
                    local.sym = new.as_str().into();
                    if let ast::ImportSpecifier::Named(n) = s {
                        n.imported.get_or_insert(ast::ModuleExportName::Ident(ident(&name, n.span)));
                    }
                    names.push((name, new));
                }
                self.import(d.span, &src, specifiers);
            }
            if v.decls.is_empty() {
                *s = ast::Stmt::Empty(ast::EmptyStmt { span: v.span });
            }
        }
        for (name, new) in names {
            stmts.visit_mut_with(&mut super::nested::Global(&name, &new));
        }
        stmts.visit_mut_children_with(self);
    }

    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            let e = ast::Expr::Member(m.clone());
            if let Some(k) = exported(&e) {
                match self.exports.get(&*k.sym) {
                    Some(local) => *t = ast::SimpleAssignTarget::Ident(ident(local, m.span).into()),
                    None => self.error(m.span, "an export that is first set inside a statement is not supported yet"),
                }
                return;
            }
        }
        t.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let span = e.span();
        if let Some(src) = required(e).cloned() {
            let name = src.value.to_string_lossy().into_owned();
            let local = match self.inline.get(&name) {
                Some(l) => l.clone(),
                None => {
                    let local = format!("%require{}", self.inline.len());
                    self.import(span, &src, vec![ast::ImportSpecifier::Default(ast::ImportDefaultSpecifier { span, local: ident(&local, span) })]);
                    self.inline.insert(name, local.clone());
                    local
                }
            };
            *e = ast::Expr::Ident(ident(&local, span));
            return;
        }
        // `require.main === module`
        if let ast::Expr::Bin(b) = e {
            if matches!(b.op, ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq) && is_name(&b.right, "module") && member(&b.left).is_some_and(|(of, p)| is_name(of, "require") && &*p.sym == "main") {
                *e = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: self.entry }));
                return;
            }
        }
        if let Some(k) = exported(e) {
            match self.exports.get(&*k.sym) {
                Some(local) => *e = ast::Expr::Ident(ident(local, span)),
                None => self.error(span, "an export that is not set yet is read"),
            }
            return;
        }
        if let ast::Expr::Ident(i) = e {
            if self.declared.contains(&*i.sym) {
                return;
            }
            let whole = std::path::absolute(self.path).unwrap_or(self.path.to_path_buf());
            match &*i.sym {
                "__filename" => *e = super::records::text(&whole.to_string_lossy(), span),
                "__dirname" => *e = super::records::text(&whole.parent().unwrap_or(&whole).to_string_lossy(), span),
                "require" | "module" | "exports" => self.error(span, "this use of `require`, `module` or `exports` is not supported yet"),
                _ => {}
            }
            return;
        }
        e.visit_mut_children_with(self);
    }
}

/// Rewrites a file. Gives whether it is one with `require` or
/// `module.exports`.
pub(super) fn to_modules(m: &mut ast::Module, path: &Path, entry: bool) -> Result<bool, Fail> {
    let mut uses = Uses(false);
    m.visit_with(&mut uses);
    if !uses.0 || m.body.iter().any(|i| matches!(i, ast::ModuleItem::ModuleDecl(_))) {
        return Ok(false);
    }
    let stmts: Vec<ast::Stmt> = std::mem::take(&mut m.body).into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }).collect();
    let mut declared = HashSet::new();
    for s in &stmts {
        if let ast::Stmt::Decl(d) = s {
            super::modules::declared(d, &mut declared);
        }
    }
    super::untyped::var_names(&stmts, &mut declared);
    let mut f = File {
        entry,
        path,
        declared,
        out: Vec::new(),
        exports: HashMap::new(),
        whole: false,
        inline: HashMap::new(),
        first: true,
        inner: 0,
        in_function: false,
        fail: None,
    };
    if ["require", "module", "exports"].iter().any(|n| f.declared.contains(*n)) {
        m.body = stmts.into_iter().map(ast::ModuleItem::Stmt).collect();
        return Ok(false);
    }
    stmts.into_iter().for_each(|s| f.stmt(s));
    match f.fail {
        Some(e) => Err(e),
        None => {
            // They were put in front one by one.
            let n = f.out.iter().take_while(|i| matches!(i, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(_)))).count();
            f.out[..n].reverse();
            m.body = f.out;
            Ok(true)
        }
    }
}
