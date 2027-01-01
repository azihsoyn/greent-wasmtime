//! Functions that extend the class they are given:
//! `const M = (B) => class extends B { ... }`. A class must be known when
//! compiling, so `M(A)` becomes a class of its own before the statement that
//! it is in, and `M` goes away. The body is taken from the file parsed again,
//! so each copy has spans of its own: types are kept by them.
//!
//! This is for functions at the top level of a file that are only called,
//! in that file, with the names of classes or with such calls. Other arguments
//! are given to constants that the class uses: `class extends N(A, "x") {}` is
//! `const name%1 = "x"; class N%1 extends A { .. name%1 .. } class extends N%1 {}`.
//! A function whose class has a parent that is no parameter is one of these if
//! something extends what it gives (`class extends f("x") {}`).

use std::collections::{HashMap, HashSet};

use swc_common::{BytePos, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::nested::Global;

/// More calls inside each other than this are left as they are.
const DEEPEST: usize = 16;

/// The function that a statement declares, with its name, parameters and class.
/// The functions in `extended` need no parameter as the parent.
fn mixin(d: &ast::Decl, extended: &HashSet<String>) -> Option<(String, Vec<Param>, Box<ast::Class>, String, Vec<String>)> {
    let name = |p: &ast::Pat| match p {
        ast::Pat::Ident(i) => Some(i.id.sym.to_string()),
        _ => None,
    };
    let param = |p: &ast::Pat| match p {
        ast::Pat::Ident(i) => Some(Param { name: i.clone(), default: None, parent: false }),
        ast::Pat::Assign(a) => Some(Param { name: a.left.as_ident()?.clone(), default: Some(a.right.clone()), parent: false }),
        _ => None,
    };
    let given = |stmts: &[ast::Stmt]| match stmts {
        [ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] => of_class(e),
        [ast::Stmt::Decl(ast::Decl::Class(c)), ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] => {
            matches!(&**e, ast::Expr::Ident(i) if i.sym == c.ident.sym).then(|| (c.class.clone(), c.ident.sym.to_string()))
        }
        _ => None,
    };
    let (own, mut params, (class, shown)) = match d {
        ast::Decl::Fn(f) if !f.function.is_async && !f.function.is_generator => {
            let params: Option<Vec<Param>> = f.function.params.iter().map(|p| param(&p.pat)).collect();
            (f.ident.sym.to_string(), params?, given(&f.function.body.as_ref()?.stmts)?)
        }
        ast::Decl::Var(v) if v.kind == ast::VarDeclKind::Const => {
            let [d] = &v.decls[..] else { return None };
            let own = name(&d.name)?;
            match bare(d.init.as_deref()?) {
                ast::Expr::Arrow(f) if !f.is_async => {
                    let params: Option<Vec<Param>> = f.params.iter().map(param).collect();
                    let class = match &*f.body {
                        ast::ArrowFunctionBody::Expr(e) => of_class(e),
                        ast::ArrowFunctionBody::FunctionBody(b) => given(&b.stmts),
                    };
                    (own, params?, class?)
                }
                ast::Expr::Fn(f) if !f.function.is_async && !f.function.is_generator => {
                    let params: Option<Vec<Param>> = f.function.params.iter().map(|p| param(&p.pat)).collect();
                    (own, params?, given(&f.function.body.as_ref()?.stmts)?)
                }
                _ => return None,
            }
        }
        _ => return None,
    };
    // What they are is in the types of the function, which goes away.
    let types = match d {
        ast::Decl::Fn(f) => f.function.type_params.as_deref(),
        ast::Decl::Var(v) => match v.decls[0].init.as_deref().map(bare) {
            Some(ast::Expr::Arrow(f)) => f.type_params.as_deref(),
            Some(ast::Expr::Fn(f)) => f.function.type_params.as_deref(),
            _ => None,
        },
        _ => None,
    };
    let own_types: Vec<String> = types.iter().flat_map(|t| &t.params).map(|p| p.name.sym.to_string()).collect();
    for p in &mut params {
        p.parent = class.super_class.as_deref().is_some_and(|s| uses(s, &[p.name.id.sym.to_string()]));
    }
    let extends = params.iter().any(|p| p.parent) || extended.contains(&own);
    extends.then_some((own, params, class, shown, own_types))
}

struct Param {
    name: ast::BindingIdent,
    default: Option<Box<ast::Expr>>,
    /// Whether it is used as the parent of the class.
    parent: bool,
}

fn bare(e: &ast::Expr) -> &ast::Expr {
    match e {
        ast::Expr::Paren(p) => bare(&p.expr),
        e => e,
    }
}

fn of_class(e: &ast::Expr) -> Option<(Box<ast::Class>, String)> {
    match bare(e) {
        ast::Expr::Class(c) => Some((c.class.clone(), c.ident.as_ref().map_or(String::new(), |i| i.sym.to_string()))),
        _ => None,
    }
}

/// Whether `e` has one of `names`.
fn uses(e: &ast::Expr, names: &[String]) -> bool {
    struct Uses<'a>(&'a [String], bool);
    impl Visit for Uses<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.1 |= self.0.iter().any(|n| **n == *i.sym);
        }
    }
    let mut found = Uses(names, false);
    e.visit_with(&mut found);
    found.1
}

fn decl(i: &ast::ModuleItem) -> Option<&ast::Decl> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => Some(d),
        _ => None,
    }
}

/// As `decl`, and also `export const m = ...`.
fn any_decl(i: &ast::ModuleItem) -> Option<&ast::Decl> {
    match i {
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => Some(&e.decl),
        i => decl(i),
    }
}

/// `const a = 1, m = (x) => class ...` at the top level of a file as two
/// statements.
fn apart(module: &mut ast::Module) {
    for i in std::mem::take(&mut module.body) {
        match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.decls.len() > 1 => {
                for d in v.decls.iter().cloned() {
                    let own = ast::VarDecl { span: d.span, decls: vec![d], ..(*v).clone() };
                    module.body.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(Box::new(own)))));
                }
            }
            i => module.body.push(i),
        }
    }
}

/// Where the statement of each function is, from the start of the file, and
/// which of its parameters are parents and which can be left out.
type Mixins = HashMap<String, (BytePos, Vec<(bool, bool)>)>;

/// `m(A)`: the name of `m`, if this is all right.
fn applied<'a>(e: &'a ast::Expr, mixins: &Mixins) -> Option<(&'a str, &'a [ast::ExprOrSpread])> {
    let ast::Expr::Call(c) = bare(e) else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let ast::Expr::Ident(f) = bare(f) else { return None };
    let of = mixins.get(&*f.sym)?;
    let left_out = of.1.iter().skip(c.args.len()).all(|p| p.1);
    let fits = |(a, p): (&ast::ExprOrSpread, &(bool, bool))| a.spread.is_none() && (!p.0 || matches!(bare(&a.expr), ast::Expr::Ident(_) | ast::Expr::Class(_)) || applied(&a.expr, mixins).is_some());
    (left_out && c.args.len() <= of.1.len() && c.args.iter().zip(&of.1).all(fits)).then_some((&*f.sym, &c.args[..]))
}

/// How often each is named, less the calls that become classes.
struct Others<'a> {
    mixins: &'a Mixins,
    left: HashMap<String, i64>,
}

impl Visit for Others<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        if self.mixins.contains_key(&*i.sym) {
            *self.left.entry(i.sym.to_string()).or_default() += 1;
        }
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        // In `const M = (B) => class M extends B { .. }`, the name in the class
        // is the class.
        let own = c.ident.as_ref().map(|i| i.sym.to_string()).filter(|n| self.mixins.contains_key(n));
        let before = own.as_ref().map(|n| self.left.get(n).copied().unwrap_or(0));
        c.visit_children_with(self);
        if let (Some(n), Some(before)) = (own, before) {
            self.left.insert(n, before);
        }
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let (false, Some((name, _))) = (matches!(e, ast::Expr::Paren(_)), applied(e, self.mixins)) {
            *self.left.entry(name.to_string()).or_default() -= 1;
        }
        e.visit_children_with(self);
    }
}

/// A class that another file extends: what makes it, its name, and the
/// arguments.
pub(super) type Wanted = (String, String, Vec<ast::Expr>);

pub(super) fn copy_name(function: &str, number: usize) -> String {
    format!("{function}%w{number}")
}

/// Arguments that mean the same in any file, as text.
pub(super) fn key_of(args: &[ast::ExprOrSpread]) -> Option<String> {
    let mut key = String::new();
    for a in args {
        if a.spread.is_some() {
            return None;
        }
        key += &match super::strip(&a.expr) {
            ast::Expr::Lit(ast::Lit::Str(s)) => format!("{:?},", s.value),
            ast::Expr::Lit(ast::Lit::Num(n)) => format!("{},", n.value),
            ast::Expr::Lit(ast::Lit::Bool(b)) => format!("{},", b.value),
            ast::Expr::Lit(ast::Lit::Null(_)) => "null,".into(),
            ast::Expr::Tpl(t) if t.exprs.is_empty() => format!("{:?},", t.quasis[0].cooked),
            _ => return None,
        };
    }
    Some(key)
}

struct Expand<'a> {
    mixins: Mixins,
    /// Those that are also values: only what extends a class of theirs gets
    /// a class of its own.
    kept: HashSet<String>,
    /// Parses the file again: its statements, and where it starts.
    again: &'a mut dyn FnMut() -> Option<(ast::Module, BytePos)>,
    made: Vec<ast::Stmt>,
    extended: HashSet<String>,
    classes: HashSet<String>,
    names: Vec<(String, String)>,
    depth: usize,
}

impl Expand<'_> {
    /// `m(A)`, which `extended` says is the parent of a class, as the name of a class.
    fn apply(&mut self, e: &mut ast::Expr, extended: bool) {
        if self.depth >= DEEPEST {
            return;
        }
        let Some((name, args)) = applied(e, &self.mixins) else { return };
        if !extended && self.kept.contains(name) {
            return;
        }
        let name = name.to_string();
        let type_args = if let ast::Expr::Call(c) = bare(e) { c.type_args.clone() } else { None };
        let mut named = |e: &ast::Expr| match e {
            ast::Expr::Class(c) => {
                let (mut class, own) = (c.class.clone(), c.ident.as_ref().map_or(String::new(), |i| i.sym.to_string()));
                let new = format!("class%{}", class.span.lo.0);
                if !own.is_empty() {
                    class.visit_mut_with(&mut Global::one(&own, &new));
                }
                self.names.push((new.clone(), own));
                let ident = ast::Ident::new_no_ctxt(new.into(), class.span);
                self.made.push(ast::Stmt::Decl(ast::Decl::Class(ast::ClassDecl { ident: ident.clone(), declare: false, class })));
                ast::Expr::Ident(ident)
            }
            e => e.clone(),
        };
        let args: Vec<ast::Expr> = args.iter().map(|a| named(bare(&a.expr))).collect();
        if let Some(c) = self.class(&name, args, type_args.as_deref()) {
            *e = ast::Expr::Ident(c);
        }
    }

    fn class(&mut self, name: &str, args: Vec<ast::Expr>, type_args: Option<&ast::TsTypeParamInstantiation>) -> Option<ast::Ident> {
        let at = self.mixins.get(name)?.0;
        let (mut module, start) = (self.again)()?;
        apart(&mut module);
        let found = module.body.iter().filter_map(any_decl).find(|d| start_of(d) - start == at)?;
        let (_, mut params, mut class, shown, types) = mixin(found, &self.extended)?;
        match type_args {
            // `M<User>("users")`
            Some(given) if given.params.len() == types.len() => {
                let all: HashMap<String, &ast::TsType> = types.iter().cloned().zip(given.params.iter().map(|t| &**t)).collect();
                class.visit_mut_with(&mut super::type_maps::Put(all.clone()));
                params.iter_mut().for_each(|p| p.name.type_ann.visit_mut_with(&mut super::type_maps::Put(all.clone())));
            }
            _ if !types.is_empty() && !params.iter().any(|p| p.parent) => return None,
            // What they are is not known where the function is gone.
            _ => {
                for p in &mut params {
                    let mut free = super::nested::Free::default();
                    p.name.type_ann.visit_with(&mut free);
                    if types.iter().any(|t| free.names.contains(t)) {
                        p.name.type_ann = None;
                    }
                }
            }
        }
        let new = format!("{name}%{}", class.span.lo.0);
        let mut args = args.into_iter();
        for p in params {
            let own = p.name.id.sym.to_string();
            match (args.next(), p.default) {
                (Some(ast::Expr::Ident(a)), _) if p.parent || self.classes.contains(&*a.sym) => class.visit_mut_with(&mut Global::one(&own, &a.sym)),
                (a, default) => {
                    let (span, value) = (class.span, a.or(default.map(|d| *d))?);
                    let constant = format!("{own}%{}", span.lo.0);
                    class.visit_mut_with(&mut Global::one(&own, &constant));
                    let name = ast::BindingIdent { id: ast::Ident::new_no_ctxt(constant.into(), span), type_ann: p.name.type_ann };
                    let d = ast::VarDeclarator { span, name: ast::Pat::Ident(name), init: Some(Box::new(value)), definite: false };
                    self.made.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() }))));
                }
            }
        }
        if !shown.is_empty() {
            class.visit_mut_with(&mut Global::one(&shown, &new));
        }
        if matches!(class.super_class.as_deref(), Some(ast::Expr::Ident(i)) if &*i.sym == "Object") {
            // Every class extends it.
            class.super_class = None;
            for m in &mut class.body {
                if let ast::ClassMember::Constructor(ast::Constructor { body: Some(b), .. }) = m {
                    b.stmts.retain(|s| !matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_)))));
                }
            }
        }
        self.depth += 1;
        class.visit_mut_with(self);
        self.depth -= 1;
        self.names.push((new.clone(), shown));
        let ident = ast::Ident::new_no_ctxt(new.into(), class.span);
        self.made.push(ast::Stmt::Decl(ast::Decl::Class(ast::ClassDecl { ident: ident.clone(), declare: false, class })));
        Some(ident)
    }
}

fn start_of(d: &ast::Decl) -> BytePos {
    use swc_common::Spanned;
    let span: Span = match d {
        // Another pass may have taken it apart from those before it.
        ast::Decl::Var(v) if v.decls.len() == 1 => v.decls[0].span,
        d => d.span(),
    };
    span.lo
}

impl VisitMut for Expand<'_> {
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let outer = std::mem::take(&mut self.made);
        f.visit_mut_children_with(self);
        let mut made = std::mem::replace(&mut self.made, outer);
        // `(x) => M(A, x)`: the constant for `x` belongs here.
        if made.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Var(_)))) {
            if let ast::ArrowFunctionBody::Expr(e) = &*f.body {
                made.push(ast::Stmt::Return(ast::ReturnStmt { span: f.span, arg: Some(e.clone()) }));
                *f.body = ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span: f.span, stmts: made, ..Default::default() });
                return;
            }
        }
        self.made.append(&mut made);
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        if let Some(e) = &mut c.super_class {
            self.apply(e, true);
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        self.apply(e, false);
    }
    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        n.visit_mut_children_with(self);
        // `new (M(A))()`
        if let (ast::Expr::Paren(_), ast::Expr::Ident(i)) = (&*n.callee, bare(&n.callee)) {
            n.callee = Box::new(ast::Expr::Ident(i.clone()));
        }
    }
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let outer = std::mem::take(&mut self.made);
        for mut s in std::mem::take(stmts) {
            s.visit_mut_with(self);
            stmts.append(&mut self.made);
            stmts.push(s);
        }
        self.made = outer;
    }
    fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
        for mut i in std::mem::take(items) {
            i.visit_mut_with(self);
            items.extend(self.made.drain(..).map(ast::ModuleItem::Stmt));
            items.push(i);
        }
    }
}

/// `constructor(...args) { super(...args); ... }`, which is common in such
/// classes, with the parameters of the constructor that it calls. So these
/// keep their types.
pub(super) fn forward(files: &mut [Vec<ast::Stmt>]) {
    /// The parent, and how many parameters a constructor has; `None` if there
    /// is one that is not known.
    type Known = HashMap<String, (Option<String>, Option<Option<usize>>)>;
    struct Uses<'a>(&'a str, usize);
    impl Visit for Uses<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.1 += (*i.sym == *self.0) as usize;
        }
    }
    let is_super = |s: &ast::Stmt, name: &str| match s {
        ast::Stmt::Expr(e) => match &*e.expr {
            ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_)) => {
                matches!(&c.args[..], [a] if a.spread.is_some() && matches!(&*a.expr, ast::Expr::Ident(i) if *i.sym == *name))
            }
            _ => false,
        },
        _ => false,
    };
    // The name of the rest parameter that is only given to `super`.
    let forwards = |c: &ast::Constructor| -> Option<String> {
        let [ast::ParamOrTsParamProp::Param(ast::Param { pat: ast::Pat::Rest(r), .. })] = &c.params[..] else { return None };
        let ast::Pat::Ident(name) = &*r.arg else { return None };
        let body = c.body.as_ref()?;
        let mut uses = Uses(&name.id.sym, 0);
        body.visit_with(&mut uses);
        (uses.1 == 1 && body.stmts.iter().any(|s| is_super(s, &name.id.sym))).then(|| name.id.sym.to_string())
    };
    let mut known = Known::new();
    let mut waiting = Vec::new();
    for s in files.iter().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let name = c.ident.sym.to_string();
        let parent = match c.class.super_class.as_deref() {
            Some(ast::Expr::Ident(p)) => Some(p.sym.to_string()),
            None => None,
            // Not a name: nothing is known of it.
            Some(_) => Some(String::new()),
        };
        let own = c.class.body.iter().find_map(|m| if let ast::ClassMember::Constructor(c) = m { Some(c) } else { None });
        let own = own.map(|k| {
            if forwards(k).is_some() {
                waiting.push(name.clone());
            }
            let fixed = k.params.iter().all(|p| matches!(p, ast::ParamOrTsParamProp::Param(p) if !matches!(p.pat, ast::Pat::Rest(_))));
            fixed.then_some(k.params.len())
        });
        known.insert(name, (parent, own));
    }
    let count = |of: &str| -> Option<usize> {
        let mut at = known.get(of)?.0.clone();
        for _ in 0..known.len() {
            let Some(name) = at else { return Some(0) };
            let (parent, own) = known.get(&name)?;
            match own {
                Some(Some(n)) => return Some(*n),
                Some(None) if !waiting.contains(&name) => return None,
                _ => at = parent.clone(),
            }
        }
        None
    };
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let Some(n) = waiting.contains(&c.ident.sym.to_string()).then(|| count(&c.ident.sym)).flatten() else { continue };
        for m in &mut c.class.body {
            let ast::ClassMember::Constructor(k) = m else { continue };
            let Some(name) = forwards(k) else { continue };
            let ast::ParamOrTsParamProp::Param(p) = &k.params[0] else { continue };
            // Each needs a place of its own.
            let span = p.span;
            if n as u32 > span.hi.0 - span.lo.0 {
                continue;
            }
            let own = |i: usize| ast::Ident::new_no_ctxt(format!("{name}%{i}").into(), Span::new(BytePos(span.lo.0 + i as u32), span.hi));
            let param = |i| ast::ParamOrTsParamProp::Param(ast::Param { span: own(i).span, decorators: Vec::new(), pat: ast::Pat::Ident(own(i).into()) });
            k.params = (0..n).map(param).collect();
            for s in k.body.iter_mut().flat_map(|b| &mut b.stmts).filter(|s| is_super(s, &name)) {
                let ast::Stmt::Expr(e) = s else { continue };
                if let ast::Expr::Call(c) = &mut *e.expr {
                    c.args = (0..n).map(|i| super::records::arg(ast::Expr::Ident(own(i)))).collect();
                }
            }
        }
    }
}

/// What is left to do in TypeScript, for the classes with these names:
/// `const M = mix(A)` is a name for one of them, and `constructor(...args:
/// any[]) { super(...args); }` takes what the parent takes, with its types.
pub(super) fn typed(module: &mut ast::Module, names: &[(String, String)]) {
    let made = |n: &str| names.iter().any(|(new, _)| new == n);
    let mut same = Vec::new();
    module.body.retain(|i| {
        let Some(ast::Decl::Var(v)) = decl(i) else { return true };
        let (ast::VarDeclKind::Const, [d]) = (v.kind, &v.decls[..]) else { return true };
        let (ast::Pat::Ident(b), Some(ast::Expr::Ident(c))) = (&d.name, d.init.as_deref().map(bare)) else { return true };
        if !made(&c.sym) || b.type_ann.is_some() {
            return true;
        }
        same.push((b.id.sym.to_string(), c.sym.to_string()));
        false
    });
    for (name, class) in &same {
        module.visit_mut_with(&mut Global::one(name, class));
    }
    without_members(module, &made);
    type Constructor = Option<Vec<ast::ParamOrTsParamProp>>;
    let mut known: HashMap<String, (Option<String>, Constructor)> = HashMap::new();
    for i in &mut module.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        let name = c.ident.sym.to_string();
        let parent = c.class.super_class.as_ref().and_then(|p| p.as_ident()).map(|p| p.sym.to_string());
        // What the parent takes; it is declared before.
        let mut above = parent.clone();
        let mut given: Constructor = Some(Vec::new());
        while let Some((next, own)) = above.as_ref().and_then(|p| known.get(p)) {
            if own.is_some() {
                given = own.clone();
                break;
            }
            above = next.clone();
        }
        if above.is_some() && !above.as_ref().is_some_and(|a| known.contains_key(a)) {
            given = None;
        }
        if made(&name) {
            c.class.body.retain_mut(|m| if let ast::ClassMember::Constructor(k) = m { !passes_on(k, given.as_deref()) } else { true });
        }
        let own = c.class.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k.params.clone()) } else { None });
        known.insert(name, (parent, own));
    }
}

/// `this.speak?.()` in a class that a mixin made is `undefined` if none of the
/// classes above and below it has a `speak`: the type that the mixin asks for
/// says that it may be missing.
fn without_members(module: &mut ast::Module, made: &impl Fn(&str) -> bool) {
    struct Without(HashSet<String>);
    impl Without {
        /// Whether `e` ends early because of a member that is missing.
        fn ends(&self, e: &ast::Expr) -> bool {
            match bare(e) {
                ast::Expr::OptChain(o) => {
                    let of = match &*o.base {
                        ast::OptChainBase::Call(c) => &c.callee,
                        ast::OptChainBase::Member(m) => &m.obj,
                    };
                    let missing = |e: &ast::Expr| match bare(e) {
                        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => obj.is_this() && !self.0.contains(&*p.sym),
                        _ => false,
                    };
                    o.optional && missing(of) || self.ends(of)
                }
                ast::Expr::Member(m) => self.ends(&m.obj),
                ast::Expr::Call(c) => c.callee.as_expr().is_some_and(|f| self.ends(f)),
                _ => false,
            }
        }
    }
    impl VisitMut for Without {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            if matches!(e, ast::Expr::OptChain(_)) && self.ends(e) {
                *e = ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), e.span()));
                return;
            }
            if let ast::Expr::Bin(b) = e {
                if b.op == ast::BinaryOp::NullishCoalescing && self.ends(&b.left) {
                    *e = std::mem::replace(&mut *b.right, ast::Expr::Invalid(ast::Invalid { span: b.span }));
                    return self.visit_mut_expr(e);
                }
            }
            e.visit_mut_children_with(self);
        }
        // They have a `this` of their own.
        fn visit_mut_function(&mut self, _: &mut ast::Function) {}
        fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    }
    let mut classes: HashMap<String, (Option<String>, HashSet<String>)> = HashMap::new();
    for i in &module.body {
        let Some(ast::Decl::Class(c)) = decl(i) else { continue };
        let parent = match c.class.super_class.as_deref().map(bare) {
            None => None,
            Some(ast::Expr::Ident(p)) => Some(p.sym.to_string()),
            // One that is not known has no entry.
            Some(_) => Some(String::new()),
        };
        let mut own = HashSet::new();
        for m in &c.class.body {
            let key = match m {
                ast::ClassMember::Method(m) => &m.key,
                ast::ClassMember::ClassProp(p) => &p.key,
                ast::ClassMember::Constructor(k) => {
                    for p in &k.params {
                        if let ast::ParamOrTsParamProp::TsParamProp(ast::TsParamProp { param: ast::TsParamPropParam::Ident(p), .. }) = p {
                            own.insert(p.id.sym.to_string());
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            own.extend(super::objects::prop_name(key));
        }
        classes.insert(c.ident.sym.to_string(), (parent, own));
    }
    // The classes from `name` up, if the file has them all.
    let above = |name: &str| {
        let (mut out, mut at) = (Vec::new(), Some(name.to_string()));
        while let Some(n) = at {
            let (parent, _) = classes.get(&n).filter(|_| !out.contains(&n))?;
            out.push(n);
            at = parent.clone();
        }
        Some(out)
    };
    for i in &mut module.body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        let name = c.ident.sym.to_string();
        if !made(&name) {
            continue;
        }
        let Some(mut related) = above(&name) else { continue };
        for k in classes.keys() {
            if let Some(up) = above(k).filter(|up| up.contains(&name)) {
                related.extend(up);
            }
        }
        let mut without = Without(related.iter().flat_map(|c| classes[c].1.iter().cloned()).collect());
        for m in &mut c.class.body {
            match m {
                ast::ClassMember::Method(m) if !m.is_static => m.function.visit_mut_children_with(&mut without),
                ast::ClassMember::ClassProp(p) if !p.is_static => p.value.visit_mut_with(&mut without),
                ast::ClassMember::Constructor(k) => k.body.visit_mut_with(&mut without),
                _ => {}
            }
        }
    }
}

/// The type of a parameter with this default, if it is plain to see.
pub(super) fn of_default(e: &ast::Expr) -> Option<ast::TsType> {
    let kind = match bare(e) {
        ast::Expr::Lit(ast::Lit::Num(_)) => ast::TsKeywordTypeKind::TsNumberKeyword,
        ast::Expr::Unary(u) if u.op == ast::UnaryOp::Minus && matches!(&*u.arg, ast::Expr::Lit(ast::Lit::Num(_))) => ast::TsKeywordTypeKind::TsNumberKeyword,
        ast::Expr::Lit(ast::Lit::Str(_)) | ast::Expr::Tpl(_) => ast::TsKeywordTypeKind::TsStringKeyword,
        ast::Expr::Lit(ast::Lit::Bool(_)) => ast::TsKeywordTypeKind::TsBooleanKeyword,
        _ => return None,
    };
    Some(ast::TsType::TsKeywordType(ast::TsKeywordType { span: swc_common::DUMMY_SP, kind }))
}

/// Gives `constructor(...args: any[])` the parameters of the parent, `given`,
/// if it only passes `args` on. Whether it does nothing else.
fn passes_on(k: &mut ast::Constructor, given: Option<&[ast::ParamOrTsParamProp]>) -> bool {
    let [ast::ParamOrTsParamProp::Param(ast::Param { pat: ast::Pat::Rest(r), .. })] = &k.params[..] else { return false };
    let place = r.span;
    let (Some(args), Some(body)) = (r.arg.as_ident().map(|a| a.id.sym.clone()), &mut k.body) else { return false };
    let is_call = |s: &ast::Stmt| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(c) if matches!(c.callee, ast::Callee::Super(_))
        && matches!(&c.args[..], [a] if a.spread.is_some() && matches!(&*a.expr, ast::Expr::Ident(i) if i.sym == args))));
    let Some(at) = body.stmts.iter().position(is_call) else { return false };
    if body.stmts.len() == 1 {
        return true;
    }
    let Some(given) = given else { return false };
    // Each needs a place of its own.
    if given.len() as u32 > place.hi.0 - place.lo.0 {
        return false;
    }
    let (mut params, mut passed) = (Vec::new(), Vec::new());
    for (i, p) in given.iter().enumerate() {
        let mut pat = match p {
            ast::ParamOrTsParamProp::Param(p) => p.pat.clone(),
            ast::ParamOrTsParamProp::TsParamProp(p) => match &p.param {
                ast::TsParamPropParam::Ident(b) => ast::Pat::Ident(b.clone()),
                ast::TsParamPropParam::Assign(a) => ast::Pat::Assign(a.clone()),
            },
        };
        // A default is the parent's to give.
        if let ast::Pat::Assign(a) = pat {
            pat = *a.left;
            if let ast::Pat::Ident(b) = &mut pat {
                b.id.optional = true;
                if b.type_ann.is_none() {
                    let Some(ty) = of_default(&a.right) else { return false };
                    b.type_ann = Some(Box::new(ast::TsTypeAnn { span: place, type_ann: Box::new(ty) }));
                }
            }
        }
        let span = Span::new(BytePos(place.lo.0 + i as u32), place.hi);
        let id = || ast::Ident::new_no_ctxt(format!("{args}%{i}").into(), span);
        let spread = match &mut pat {
            ast::Pat::Ident(b) => {
                let optional = b.id.optional;
                b.id = id();
                b.id.optional = optional;
                None
            }
            ast::Pat::Rest(r) => {
                *r.arg = ast::Pat::Ident(id().into());
                Some(span)
            }
            _ => return false,
        };
        params.push(ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat }));
        passed.push(ast::ExprOrSpread { spread, expr: Box::new(ast::Expr::Ident(id())) });
    }
    k.params = params;
    if let ast::Stmt::Expr(e) = &mut body.stmts[at] {
        if let ast::Expr::Call(c) = &mut *e.expr {
            c.args = passed;
        }
    }
    false
}

/// Makes the classes. Gives their names, and what the program calls them.
pub(super) fn expand(module: &mut ast::Module, start: BytePos, again: &mut dyn FnMut() -> Option<(ast::Module, BytePos)>, javascript: bool, wanted: &[Wanted]) -> Vec<(String, String)> {
    // Those of which something extends what they give; all classes, and what
    // is imported, which can be one.
    #[derive(Default)]
    struct Extended(HashSet<String>, HashSet<String>);
    impl Visit for Extended {
        fn visit_class(&mut self, c: &ast::Class) {
            if let Some(ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. })) = c.super_class.as_deref().map(bare) {
                if let ast::Expr::Ident(f) = bare(f) {
                    self.0.insert(f.sym.to_string());
                }
            }
            c.visit_children_with(self);
        }
        fn visit_import_decl(&mut self, i: &ast::ImportDecl) {
            for s in &i.specifiers {
                self.1.insert(s.local().sym.to_string());
            }
        }
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            self.1.insert(c.ident.sym.to_string());
            c.visit_children_with(self);
        }
    }
    let mut extended = Extended::default();
    module.visit_with(&mut extended);
    let Extended(mut extended, classes) = extended;
    extended.extend(wanted.iter().map(|w| w.0.clone()));
    if !extended.is_empty() {
        apart(module);
    }
    let mut mixins: Mixins = HashMap::new();
    let mut kept: HashSet<String> = HashSet::new();
    for i in &module.body {
        let own = decl(i).is_some();
        let Some(d) = any_decl(i).filter(|_| own || javascript) else { continue };
        if let Some((name, params, ..)) = mixin(d, &extended) {
            if wanted.iter().any(|w| w.0 == name) && params.iter().all(|p| !p.parent) {
                kept.insert(name.clone());
            }
            if !own {
                if !extended.contains(&name) || params.iter().any(|p| p.parent) {
                    continue;
                }
                kept.insert(name.clone());
            }
            mixins.insert(name, (start_of(d) - start, params.iter().map(|p| (p.parent, p.default.is_some() || p.name.id.optional)).collect()));
        }
    }
    // One that is also a value stays, and with it what it calls.
    while !mixins.is_empty() {
        let mut others = Others { mixins: &mixins, left: HashMap::new() };
        module.visit_with(&mut others);
        // Its own name is there once.
        let mut stay: Vec<String> = others.left.into_iter().filter(|(n, times)| *times != 1 && !kept.contains(n)).map(|(name, _)| name).collect();
        // In JavaScript its classes can still have copies.
        stay.retain(|n| {
            let copied = javascript && extended.contains(n) && !mixins[n].1.iter().any(|p| p.0);
            if copied {
                kept.insert(n.clone());
            }
            !copied
        });
        if stay.is_empty() {
            break;
        }
        mixins.retain(|n, _| !stay.contains(n));
    }
    if mixins.is_empty() {
        return Vec::new();
    }
    module.body.retain(|i| !decl(i).is_some_and(|d| mixins.iter().any(|(n, m)| !kept.contains(n) && m.0 == start_of(d) - start)));
    let mut expand = Expand { mixins, kept, again, made: Vec::new(), extended, classes, names: Vec::new(), depth: 0 };
    module.visit_mut_with(&mut expand);
    for (function, name, args) in wanted {
        if !expand.kept.contains(function) || !expand.mixins.contains_key(function) {
            continue;
        }
        if expand.class(function, args.clone(), None).is_some() {
            if let (Some(ast::Stmt::Decl(ast::Decl::Class(c))), Some(names)) = (expand.made.last_mut(), expand.names.last_mut()) {
                let old = std::mem::replace(&mut c.ident.sym, name.as_str().into());
                names.0.clone_from(name);
                c.class.visit_mut_with(&mut Global::one(&old, name));
            }
        }
        module.body.extend(expand.made.drain(..).map(ast::ModuleItem::Stmt));
    }
    expand.names
}
