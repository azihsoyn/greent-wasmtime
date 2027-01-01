//! Classes of JavaScript whose parent is known only when the program runs:
//!
//! ```js
//! export default (Parser) => class Espree extends Parser { ... };
//! // (Parser) => __isBase(Parser, A) ? class Espree extends A { ... }
//! //   : __isBase(Parser, B) ? class Espree extends B { ... } : __noBase(Parser)
//! ```
//!
//! There is a copy of the class for each class that it may extend. These are
//! the ones that the program uses as values, which is known when all files
//! are joined, so they are joined again when there are more of them. A copy
//! can be the parent of another one. What is not among them throws an
//! error that says so.
//!
//! The constructor of a class that uses variables of a function takes these
//! first (`captures.rs`). A copy that extends one gets them from the value of
//! the class (`__baseEnv`).

use std::collections::{HashMap, HashSet};

use swc_common::{BytePos, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident, text};
use super::{strip, this::call};

/// Before the number of a class in `Bases::all`, as a name.
pub(super) const BASE: &str = "%base";
/// Stands for the variables that the constructor of the parent takes.
const ENV: &str = "__baseEnv";
/// The other arguments of a constructor that only passes them on.
const REST: &str = "%passed";
/// The classes of the language that can be extended.
const NATIVE: [&str; 14] = ["Object", "Error", "TypeError", "RangeError", "SyntaxError", "ReferenceError", "EvalError", "URIError", "Array", "Map", "Set", "Promise", "EventTarget", "Event"];
/// The most copies of one class, and how much source all may have together.
const MOST: usize = 24;
const SOURCE: usize = 1 << 20;
/// A copy can extend this many of the same class.
const TWICE: usize = 2;

/// A class: where its file has it, and which class it extends if it is a copy.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Base {
    Own { file: String, at: u32, over: Option<usize> },
    Native(String),
}

/// What the parent of a class can be, as far as the expression says.
#[derive(Clone, Default)]
struct Origin {
    /// Anything.
    any: bool,
    /// Classes by name.
    names: HashSet<String>,
    /// What the program stores in properties with these names.
    keys: HashSet<String>,
}

#[derive(Clone)]
struct Site {
    from: Origin,
    /// The methods that it calls with `super`.
    needs: HashSet<String>,
    /// How long its source is.
    size: usize,
}

#[derive(Default)]
pub(super) struct Bases {
    /// The classes, and whether their constructors take variables.
    all: Vec<(Base, bool)>,
    /// The classes that extend something unknown.
    sites: HashMap<(String, u32), Site>,
    /// What each may extend.
    of: HashMap<(String, u32), Vec<usize>>,
    /// Where the source of each copy starts and ends, and its parent.
    copies: Vec<(BytePos, BytePos, usize)>,
    /// Whether there is more than the files were read with.
    grown: bool,
}

impl Bases {
    pub(super) fn grown(&mut self) -> bool {
        std::mem::take(&mut self.grown)
    }

    pub(super) fn any(&self) -> bool {
        !self.sites.is_empty()
    }

    /// Which class is declared at `span`. `place` gives the file and the place in it.
    fn key(&self, span: Span, place: &dyn Fn(Span) -> Option<(String, u32)>) -> Option<Base> {
        let own = super::modules::original(span);
        let (file, at) = place(own)?;
        let over = self.copies.iter().find(|c| c.0 <= own.lo && own.lo <= c.1).map(|c| c.2);
        Some(Base::Own { file, at, over })
    }

    /// How many of class `n` and those above it are copies of the one at `site`.
    fn within(&self, n: usize, site: &(String, u32)) -> usize {
        let (mut at, mut times) = (Some(n), 0);
        while let Some(n) = at {
            let Base::Own { file, at: place, over } = &self.all[n].0 else { break };
            times += (*file == site.0 && *place == site.1) as usize;
            at = *over;
        }
        times
    }

    /// How many copies are above class `n`.
    fn depth(&self, n: usize) -> usize {
        match &self.all[n].0 {
            Base::Own { over: Some(o), .. } => 1 + self.depth(*o),
            _ => 0,
        }
    }
}

/// What a name is where a class is.
#[derive(Clone)]
enum Bind {
    Param,
    /// A variable with its first value, and whether it gets others.
    Var(Option<Box<ast::Expr>>, bool),
    Function,
    Other,
}

/// What a function declares, but not the functions inside.
#[derive(Default)]
struct Binds {
    names: HashMap<String, Bind>,
    assigned: HashSet<String>,
}

impl Visit for Binds {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        match &d.name {
            ast::Pat::Ident(i) => _ = self.names.insert(i.id.sym.to_string(), Bind::Var(d.init.clone(), false)),
            p => self.names.extend(super::nested::heads(p).into_iter().map(|n| (n, Bind::Var(None, false)))),
        }
        d.init.visit_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.names.insert(f.ident.sym.to_string(), Bind::Function);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.names.insert(c.ident.sym.to_string(), Bind::Other);
    }
    fn visit_import_decl(&mut self, i: &ast::ImportDecl) {
        self.names.extend(i.specifiers.iter().map(|s| (s.local().sym.to_string(), Bind::Other)));
    }
    fn visit_catch_clause(&mut self, c: &ast::CatchClause) {
        if let Some(p) = &c.param {
            self.names.extend(super::nested::heads(p).into_iter().map(|n| (n, Bind::Param)));
        }
        c.body.visit_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left {
            self.assigned.insert(i.id.sym.to_string());
        }
        a.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

impl Binds {
    fn done(mut self) -> HashMap<String, Bind> {
        for n in &self.assigned {
            if let Some(Bind::Var(_, more)) = self.names.get_mut(n) {
                *more = true;
            }
        }
        self.names
    }
}

fn binds(params: HashSet<String>, body: &impl VisitWith<Binds>) -> HashMap<String, Bind> {
    let mut b = Binds::default();
    b.names.extend(params.into_iter().map(|n| (n, Bind::Param)));
    body.visit_children_with(&mut b);
    b.done()
}

struct Expand<'a> {
    scopes: Vec<HashMap<String, Bind>>,
    file: &'a str,
    start: BytePos,
    bases: &'a mut Bases,
    again: &'a mut dyn FnMut() -> Option<(ast::Module, BytePos, BytePos)>,
    /// The name that a class without one gets.
    named: Option<ast::Ident>,
}

impl Expand<'_> {
    fn bind(&self, name: &str) -> Option<(&Bind, bool)> {
        self.scopes.iter().enumerate().rev().find_map(|(i, s)| s.get(name).map(|b| (b, i == 0)))
    }

    /// Whether nothing but the running program tells what `e`, which a class
    /// extends, is.
    fn unknown(&self, e: &ast::Expr, left: usize) -> bool {
        let inside = self.scopes.len() > 1;
        if left == 0 {
            return false;
        }
        match strip(e) {
            ast::Expr::Ident(i) => match self.bind(&i.sym) {
                Some((Bind::Param, _)) => true,
                Some((Bind::Var(None, _), top)) => !top,
                Some((Bind::Var(Some(v), _), top)) => match strip(v) {
                    ast::Expr::Class(_) | ast::Expr::Fn(_) => false,
                    ast::Expr::Call(_) if top => false,
                    v => self.unknown(v, left - 1),
                },
                _ => false,
            },
            ast::Expr::Member(m) => match strip(&m.obj) {
                ast::Expr::Ident(i) if matches!(self.bind(&i.sym), Some((Bind::Param, _))) => true,
                ast::Expr::This(_) => inside,
                // `const orig = minimatch;` of a function that has classes as
                // properties, or of a member of something.
                ast::Expr::Ident(i) if matches!(self.bind(&i.sym), Some((Bind::Var(Some(v), _), false)) if self.function(v, left - 1) || matches!(strip(v), ast::Expr::Member(_))) => true,
                o => self.unknown(o, left - 1),
            },
            ast::Expr::OptChain(_) => true,
            ast::Expr::Cond(c) => self.told(&c.cons) && self.told(&c.alt) || self.unknown(&c.cons, left - 1) || self.unknown(&c.alt, left - 1),
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) => self.unknown(&b.left, left - 1),
            ast::Expr::Call(c) => inside && !matches!(&c.callee, ast::Callee::Expr(f) if matches!(strip(f), ast::Expr::Ident(i) if &*i.sym == "require")),
            _ => false,
        }
    }

    /// Whether `e` is a function of the file.
    fn function(&self, e: &ast::Expr, left: usize) -> bool {
        match strip(e) {
            ast::Expr::Arrow(_) | ast::Expr::Fn(_) => true,
            ast::Expr::Ident(i) if left > 0 => match self.bind(&i.sym) {
                Some((Bind::Var(Some(v), _), _)) => self.function(v, left - 1),
                Some((Bind::Function, _)) => true,
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether `e` is a class of the program or of the language.
    fn told(&self, e: &ast::Expr) -> bool {
        matches!(strip(e), ast::Expr::Ident(i) if matches!(self.bind(&i.sym), Some((Bind::Other | Bind::Function, _))) || (self.bind(&i.sym).is_none() && NATIVE.contains(&&*i.sym)))
    }

    fn origin(&self, e: &ast::Expr, out: &mut Origin, left: usize) {
        if left == 0 {
            out.any = true;
            return;
        }
        match strip(e) {
            ast::Expr::Ident(i) => match self.bind(&i.sym) {
                Some((Bind::Var(Some(v), false), _)) if !v.is_class() => self.origin(v, out, left - 1),
                Some((Bind::Param | Bind::Var(..), _)) => out.any = true,
                None if &*i.sym == "undefined" => {}
                _ => _ = out.names.insert(i.sym.to_string()),
            },
            ast::Expr::Lit(ast::Lit::Null(_)) => {}
            ast::Expr::Cond(c) => {
                self.origin(&c.cons, out, left - 1);
                self.origin(&c.alt, out, left - 1);
            }
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) => {
                self.origin(&b.left, out, left - 1);
                self.origin(&b.right, out, left - 1);
            }
            ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => _ = out.keys.insert(p.sym.to_string()),
            ast::Expr::OptChain(o) => match &*o.base {
                ast::OptChainBase::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => _ = out.keys.insert(p.sym.to_string()),
                _ => out.any = true,
            },
            _ => out.any = true,
        }
    }

    /// Class `c` as one of its copies, if it extends something unknown.
    fn class(&mut self, c: &ast::Class, name: Option<ast::Ident>) -> Option<ast::Expr> {
        let parent = c.super_class.as_deref()?;
        if !self.unknown(parent, 8) || c.span.lo < self.start {
            return None;
        }
        let span = c.span;
        let site = (self.file.to_string(), (span.lo - self.start).0);
        let mut from = Origin::default();
        self.origin(parent, &mut from, 8);
        let mut needs = Supers::default();
        c.body.visit_with(&mut needs);
        self.bases.sites.insert(site.clone(), Site { from, needs: needs.0, size: (span.hi - span.lo).0 as usize });
        // The parent is asked for once.
        let value = match strip(parent) {
            ast::Expr::Ident(i) => i.clone(),
            _ => ast::Ident::new_no_ctxt("%parent".into(), span),
        };
        let mut out = call("__noBase", vec![ast::Expr::Ident(value.clone())], span);
        let bases = self.bases.of.get(&site).cloned().unwrap_or_default();
        for n in bases.into_iter().rev() {
            let Some((module, start, end)) = (self.again)() else { continue };
            let mut find = Find(start + BytePos(site.1), None);
            module.visit_with(&mut find);
            let Some(mut copy) = find.1 else { continue };
            self.bases.copies.push((start, end, n));
            let at = copy.span;
            let base = format!("{BASE}{n}");
            copy.super_class = Some(Box::new(ident(&base, at)));
            if self.bases.all[n].1 {
                env(&mut copy, &value);
            }
            let is = match &self.bases.all[n].0 {
                Base::Native(name) => ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(ast::Expr::Ident(value.clone())), right: Box::new(ident(name, span)) }),
                _ => call("__isBase", vec![ast::Expr::Ident(value.clone()), text(&base, span)], span),
            };
            let class = ast::Expr::Class(ast::ClassExpr { ident: name.clone().map(|n| ast::Ident { span: at, ..n }), class: Box::new(copy) });
            out = ast::Expr::Cond(ast::CondExpr { span, test: Box::new(is), cons: Box::new(class), alt: Box::new(out) });
        }
        if parent.is_ident() || strip(parent).is_ident() {
            return Some(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(out) }));
        }
        let f = ast::ArrowExpr { span: Span::new(span.lo + BytePos(1), span.hi), params: vec![ast::Pat::Ident(value.into())], body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(out))), ..Default::default() };
        let f = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(f)) });
        Some(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args: vec![arg(parent.clone())], ..Default::default() }))
    }

    fn within(&mut self, names: HashMap<String, Bind>, n: &mut impl VisitMutWith<Self>) {
        self.scopes.push(names);
        n.visit_mut_children_with(self);
        self.scopes.pop();
    }
}

impl VisitMut for Expand<'_> {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let names = binds(super::nested::heads(&f.params), &f.body);
        self.within(names, f);
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        let names = binds(super::nested::heads(&c.params), &c.body);
        self.within(names, c);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let names = binds(super::nested::heads(&f.params), &f.body);
        self.within(names, f);
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Class(ast::ClassExpr { ident: None, .. }))) = (&d.name, d.init.as_deref().map(strip)) {
            self.named = Some(i.id.clone());
        }
        d.visit_mut_children_with(self);
        self.named = None;
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Class(c) = e {
            let name = self.named.take().or_else(|| c.ident.clone());
            if let Some(new) = self.class(&c.class, name) {
                *e = new;
                return;
            }
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        if let ast::Stmt::Decl(ast::Decl::Class(c)) = s {
            if let Some(value) = self.class(&c.class, Some(c.ident.clone())) {
                let span = c.class.span;
                let d = ast::VarDeclarator { span, name: ast::Pat::Ident(c.ident.clone().into()), init: Some(Box::new(value)), definite: false };
                *s = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() })));
                return;
            }
        }
        s.visit_mut_children_with(self);
    }
}

/// The class at place `.0`.
struct Find(BytePos, Option<ast::Class>);

impl Visit for Find {
    fn visit_class(&mut self, c: &ast::Class) {
        if c.span.lo == self.0 {
            self.1 = Some(c.clone());
        } else if self.1.is_none() {
            c.visit_children_with(self);
        }
    }
}

/// The names in `super.m`.
#[derive(Default)]
struct Supers(HashSet<String>);

impl Visit for Supers {
    fn visit_super_prop_expr(&mut self, s: &ast::SuperPropExpr) {
        if let ast::SuperProp::Ident(p) = &s.prop {
            self.0.insert(p.sym.to_string());
        }
        s.visit_children_with(self);
    }
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Gives `super(...)` in `c` the variables of its parent, the value `of`.
fn env(c: &mut ast::Class, of: &ast::Ident) {
    struct Super<'a>(&'a ast::Ident);
    impl VisitMut for Super<'_> {
        fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
            c.visit_mut_children_with(self);
            if matches!(c.callee, ast::Callee::Super(_)) {
                c.args.insert(0, arg(call(ENV, vec![ast::Expr::Ident(self.0.clone())], c.span)));
            }
        }
        fn visit_mut_class(&mut self, _: &mut ast::Class) {}
        fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    }
    let has = |m: &ast::ClassMember| matches!(m, ast::ClassMember::Constructor(k) if k.body.is_some());
    if !c.body.iter().any(has) {
        // A place in the word `class`, where no function is.
        let span = Span::new(c.span.lo + BytePos(3), c.span.hi);
        let id = ast::Ident::new_no_ctxt(REST.into(), span);
        let rest = ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(id.clone().into())), type_ann: None });
        let args = vec![ast::ExprOrSpread { spread: Some(span), expr: Box::new(ast::Expr::Ident(id)) }];
        let up = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Super(ast::Super { span }), args, ..Default::default() });
        let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(up) })], ..Default::default() };
        c.body.insert(0, ast::ClassMember::Constructor(ast::Constructor {
            span,
            key: ast::PropName::Ident(ast::IdentName::new("constructor".into(), span)),
            params: vec![ast::ParamOrTsParamProp::Param(ast::Param { span, decorators: Vec::new(), pat: rest })],
            body: Some(body),
            ..Default::default()
        }));
    }
    for m in &mut c.body {
        if let ast::ClassMember::Constructor(k) = m {
            k.body.visit_mut_with(&mut Super(of));
        }
    }
}

/// Puts the copies in `module`, whose source starts at `start`. `again` gives
/// the file parsed again, with the places where that source starts and ends.
pub(super) fn expand(module: &mut ast::Module, start: BytePos, file: &str, bases: &mut Bases, again: &mut dyn FnMut() -> Option<(ast::Module, BytePos, BytePos)>) {
    let mut top = Binds::default();
    module.visit_children_with(&mut top);
    let mut e = Expand { scopes: vec![top.done()], file, start, bases, again, named: None };
    module.visit_mut_children_with(&mut e);
}

/// The names that the program uses as values, and what it stores in
/// properties.
#[derive(Default)]
struct Values {
    used: HashSet<String>,
    /// The classes that `(...a) => new C(k, ...a)` stands for (`captures.rs`).
    made: HashSet<String>,
    stored: HashMap<String, Origin>,
    /// What variables begin with: `var B = A;`.
    begun: HashMap<String, HashSet<String>>,
    /// The class whose static member is visited.
    inside: Option<String>,
}

impl Values {
    fn store(&mut self, key: String, value: &ast::Expr) {
        let to = self.stored.entry(key).or_default();
        let mut value = strip(value);
        // `exports.A = exports.B = void 0`
        while let ast::Expr::Assign(a) = value {
            value = strip(&a.right);
        }
        match value {
            ast::Expr::Ident(i) => _ = to.names.insert(i.sym.trim_end_matches(super::captures::BOUND).to_string()),
            ast::Expr::Lit(_) | ast::Expr::Object(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Array(_) => {}
            ast::Expr::Unary(_) => {}
            _ => to.any = true,
        }
    }
}

impl Visit for Values {
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Ident(i) => _ = self.used.insert(i.sym.to_string()),
            ast::Expr::This(_) => self.used.extend(self.inside.clone()),
            ast::Expr::New(n) if n.callee.is_ident() => n.args.visit_with(self),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::InstanceOf && b.right.is_ident() => b.left.visit_with(self),
            ast::Expr::Member(m) if m.obj.is_ident() => m.prop.visit_with(self),
            e => e.visit_children_with(self),
        }
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        match p {
            ast::Prop::Shorthand(i) => {
                self.used.insert(i.sym.to_string());
                self.store(i.sym.to_string(), &ast::Expr::Ident(i.clone()));
            }
            ast::Prop::KeyValue(kv) => {
                if let Some(k) = super::objects::prop_name(&kv.key) {
                    self.store(k, &kv.value);
                }
            }
            _ => {}
        }
        p.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. })) = &a.left {
            self.store(p.sym.to_string(), &a.right);
        }
        a.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Arrow(f))) = (&d.name, d.init.as_deref()) {
            if i.id.sym.ends_with(super::captures::BOUND) {
                self.made.insert(i.id.sym.trim_end_matches(super::captures::BOUND).to_string());
                if let ast::ArrowFunctionBody::Expr(e) = &*f.body {
                    if let ast::Expr::New(ast::NewExpr { callee, .. }) = super::class_values::made(e) {
                        self.made.extend(callee.as_ident().map(|i| i.sym.to_string()));
                    }
                }
                return;
            }
        }
        if let (ast::Pat::Ident(i), Some(ast::Expr::Ident(v))) = (&d.name, d.init.as_deref().map(strip)) {
            self.begun.entry(i.id.sym.to_string()).or_default().insert(v.sym.trim_end_matches(super::captures::BOUND).to_string());
        }
        d.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        if !c.class.super_class.as_deref().is_some_and(|p| p.is_ident()) {
            c.class.super_class.visit_with(self);
        }
        for m in &c.class.body {
            let of_class = match m {
                ast::ClassMember::Method(m) => m.is_static,
                ast::ClassMember::ClassProp(p) => p.is_static,
                ast::ClassMember::StaticBlock(_) => true,
                _ => false,
            };
            self.inside = of_class.then(|| c.ident.sym.to_string());
            m.visit_with(self);
        }
        self.inside = None;
    }
}

fn classes(files: &[Vec<ast::Stmt>]) -> impl Iterator<Item = &ast::ClassDecl> {
    files.iter().flatten().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Class(c)) = s { Some(c) } else { None })
}

/// A constructor function with a prototype, which `prototypes.rs` makes a
/// class later: where it is, its methods and what it extends.
struct Older {
    span: Span,
    methods: HashSet<String>,
    parent: Option<String>,
}

fn older(files: &[Vec<ast::Stmt>]) -> HashMap<String, Older> {
    use super::prototypes::{function, parent_said, prototype};
    let mut all: HashMap<String, Older> = files.iter().flatten().filter_map(function).map(|(i, f)| (i.sym.to_string(), Older { span: f.span, methods: HashSet::new(), parent: None })).collect();
    // `var pp = P.prototype;`
    let mut of: HashMap<String, String> = HashMap::new();
    for s in files.iter().flatten() {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
        for d in &v.decls {
            if let (ast::Pat::Ident(i), Some(p)) = (&d.name, d.init.as_deref().and_then(|e| prototype(strip(e)))) {
                of.insert(i.id.sym.to_string(), p.to_string());
            }
        }
    }
    let mut meant: HashSet<String> = of.values().cloned().collect();
    for s in files.iter().flatten() {
        if let Some((p, q)) = parent_said(s) {
            meant.extend([p.clone(), q.clone()]);
            if let Some(p) = all.get_mut(&p) {
                p.parent = Some(q);
            }
        }
        let ast::Stmt::Expr(e) = s else { continue };
        // `Object.defineProperties(P.prototype, about)`
        if let ast::Expr::Call(c) = strip(&e.expr) {
            let defines = ["defineProperty", "defineProperties"].iter().any(|n| super::is_member(&c.callee, "Object", n));
            if let Some(x) = c.args.first().filter(|_| defines).map(|x| strip(&x.expr)) {
                meant.extend(prototype(x).map(str::to_string).or_else(|| of.get(&*x.as_ident()?.sym).cloned()));
            }
            continue;
        }
        let ast::Expr::Assign(a) = strip(&e.expr) else { continue };
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { continue };
        if let (Some(p), ast::Expr::Object(o)) = (prototype(&ast::Expr::Member(m.clone())), strip(&a.right)) {
            meant.insert(p.to_string());
            if let Some(p) = all.get_mut(p) {
                p.methods.extend(o.props.iter().filter_map(|m| if let ast::PropOrSpread::Prop(m) = m { Some(m) } else { None }).filter_map(|m| match &**m {
                    ast::Prop::KeyValue(kv) => super::objects::prop_name(&kv.key),
                    ast::Prop::Method(m) => super::objects::prop_name(&m.key),
                    _ => None,
                }));
            }
            continue;
        }
        let Some(p) = prototype(&m.obj).map(str::to_string).or_else(|| of.get(&*m.obj.as_ident()?.sym).cloned()) else { continue };
        if let (Some(all), ast::MemberProp::Ident(k)) = (all.get_mut(&p), &m.prop) {
            all.methods.insert(k.sym.to_string());
        }
        meant.insert(p);
    }
    all.retain(|n, _| meant.contains(n));
    all
}

/// Whether class `name`, or one that it extends, has method `m`.
fn has(by_name: &HashMap<&str, &ast::ClassDecl>, older: &HashMap<String, Older>, name: &str, m: &str) -> bool {
    let mut at = name.to_string();
    for _ in 0..1000 {
        if let Some(f) = older.get(&at) {
            if f.methods.contains(m) {
                return true;
            }
            at = f.parent.clone().unwrap_or("Object".into());
            continue;
        }
        let Some(c) = by_name.get(&*at) else {
            if at.starts_with(BASE) {
                return true;
            }
            return super::by_name::methods(&at, true).contains(&m) || matches!(m, "toString" | "hasOwnProperty" | "valueOf" | "constructor");
        };
        let is = |x: &ast::ClassMember| matches!(x, ast::ClassMember::Method(x) if super::objects::prop_name(&x.key).as_deref() == Some(m));
        if c.class.body.iter().any(is) {
            return true;
        }
        match c.class.super_class.as_deref().map(strip) {
            Some(ast::Expr::Ident(p)) => at = p.sym.to_string(),
            Some(_) => return true,
            None => at = "Object".into(),
        }
    }
    false
}

/// Finds what the classes of the joined `files` may extend. `shown` gives the
/// name that the source has for a class.
pub(super) fn find(files: &[Vec<ast::Stmt>], bases: &mut Bases, place: &dyn Fn(Span) -> Option<(String, u32)>, shown: &dyn Fn(&str) -> String) {
    if bases.sites.is_empty() {
        return;
    }
    let mut values = Values::default();
    files.iter().for_each(|f| f.visit_with(&mut values));
    let by_name: HashMap<&str, &ast::ClassDecl> = classes(files).map(|c| (&*c.ident.sym, c)).collect();
    let plain = |n: &str| n.split(super::captures::MARK).next().unwrap_or(n).to_string();
    // Those that are values, by number.
    let mut found: Vec<(usize, String)> = Vec::new();
    for c in classes(files) {
        let name = c.ident.sym.to_string();
        if !values.used.contains(&name) && !values.made.contains(&name) {
            continue;
        }
        let Some(key) = bases.key(c.class.span, place) else { continue };
        let env = super::captures::taken(&c.class) > 0;
        let n = match bases.all.iter().position(|b| b.0 == key) {
            Some(n) => {
                if bases.all[n].1 != env {
                    bases.all[n].1 = env;
                    bases.grown = true;
                }
                n
            }
            None => {
                bases.all.push((key, env));
                bases.all.len() - 1
            }
        };
        found.push((n, name));
    }
    let older = older(files);
    let mut functions: Vec<(&String, &Older)> = older.iter().filter(|(n, _)| values.used.contains(*n)).collect();
    functions.sort_by_key(|f| f.1.span.lo);
    for (name, f) in functions {
        let Some(key) = bases.key(f.span, place) else { continue };
        let n = bases.all.iter().position(|b| b.0 == key).unwrap_or_else(|| {
            bases.all.push((key, false));
            bases.all.len() - 1
        });
        found.push((n, name.clone()));
    }
    for name in NATIVE.iter().filter(|n| values.used.contains(**n) && !by_name.contains_key(**n)) {
        let key = Base::Native(name.to_string());
        let n = bases.all.iter().position(|b| b.0 == key).unwrap_or_else(|| {
            bases.all.push((key, false));
            bases.all.len() - 1
        });
        found.push((n, name.to_string()));
    }
    // One that has none of the methods that are called is not meant, but others
    // can be checked for as the program runs.
    let named: HashMap<String, &ast::ClassDecl> = found.iter().filter_map(|(n, name)| Some((format!("{BASE}{n}"), *by_name.get(&**name)?))).collect();
    let mut by_name = by_name.clone();
    by_name.extend(named.iter().map(|(n, c)| (&**n, *c)));
    let fits_methods = |site: &Site, name: &str| site.needs.is_empty() || site.needs.iter().any(|m| has(&by_name, &older, name, m));
    let mut sites: Vec<(&(String, u32), &Site)> = bases.sites.iter().collect();
    sites.sort_by_key(|s| s.0.clone());
    let mut all: Vec<((String, u32), usize, usize, bool)> = Vec::new();
    for (key, site) in sites {
        // What is stored in the properties that it is read from.
        let mut from = site.from.clone();
        for k in &site.from.keys {
            if let Some(o) = values.stored.get(k) {
                from.any |= o.any;
                from.names.extend(o.names.iter().cloned());
            }
        }
        let mut next: Vec<String> = from.names.iter().cloned().collect();
        while let Some(n) = next.pop() {
            for v in values.begun.get(&n).into_iter().flatten() {
                if from.names.insert(v.clone()) {
                    next.push(v.clone());
                }
            }
        }
        let names: HashSet<String> = from.names.iter().map(|n| plain(&shown(n))).collect();
        for (n, name) in &found {
            let named = names.contains(&plain(&shown(name))) || from.names.contains(name);
            if (named || from.any) && bases.within(*n, key) < TWICE && fits_methods(site, name) {
                all.push((key.clone(), *n, site.size, !named));
            }
        }
    }
    // Those that are named, and those with the fewest copies above them, first.
    all.sort_by_key(|(key, n, _, guessed)| (*guessed, bases.depth(*n), *n, key.clone()));
    let mut left = SOURCE.saturating_sub(bases.of.iter().map(|(k, of)| of.len() * bases.sites.get(k).map_or(0, |s| s.size)).sum());
    for (key, n, size, _) in all {
        let of = bases.of.entry(key).or_default();
        if of.contains(&n) || of.len() >= MOST || size > left {
            continue;
        }
        left -= size;
        of.push(n);
        bases.grown = true;
    }
}

/// Gives the classes that `%base3` stands for their names.
struct Named<'a>(&'a HashMap<String, String>);

impl VisitMut for Named<'_> {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if let Some(n) = self.0.get(&*i.sym) {
            i.sym = n.as_str().into();
        }
    }
    fn visit_mut_str(&mut self, s: &mut ast::Str) {
        if let Some(n) = s.value.as_str().and_then(|v| self.0.get(v)) {
            s.value = n.as_str().into();
            s.raw = None;
        }
    }
}

/// `__giveEnv(C%bound, [k])` after the function that a class is as a value.
struct Gives<'a>(&'a HashMap<String, usize>, &'a HashMap<String, ast::Expr>);

impl VisitMut for Gives<'_> {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        let mut at = 0;
        while at < stmts.len() {
            for s in self.after(&stmts[at]) {
                stmts.insert(at + 1, s);
                at += 1;
            }
            at += 1;
        }
    }
}

impl Gives<'_> {
    fn after(&self, s: &ast::Stmt) -> Vec<ast::Stmt> {
        self.calls(s).unwrap_or_default().into_iter().map(|e| ast::Stmt::Expr(ast::ExprStmt { span: s.span(), expr: Box::new(e) })).collect()
    }

    fn calls(&self, s: &ast::Stmt) -> Option<Vec<ast::Expr>> {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
        let [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(e), span, .. }] = &v.decls[..] else { return None };
        let ast::Expr::Arrow(a) = &**e else { return None };
        if !i.id.sym.ends_with(super::captures::BOUND) {
            return None;
        }
        let ast::ArrowFunctionBody::Expr(e) = &*a.body else { return None };
        let ast::Expr::New(ast::NewExpr { callee, args: Some(args), .. }) = super::class_values::made(e) else { return None };
        let class = &*callee.as_ident()?.sym;
        let mut out = Vec::new();
        if let Some(up) = self.1.get(class) {
            out.push(call("__giveUp", vec![ident(&i.id.sym, *span), up.clone()], *span));
        }
        let Some(&n) = self.0.get(class) else { return Some(out) };
        let env = ast::Expr::Array(ast::ArrayLit { span: *span, elems: args.iter().take(n).cloned().map(Some).collect() });
        out.push(call("__giveEnv", vec![ident(&i.id.sym, *span), env], *span));
        Some(out)
    }
}

/// Puts the names of the classes in the joined `files`.
pub(super) fn resolve(files: &mut [Vec<ast::Stmt>], bases: &Bases, place: &dyn Fn(Span) -> Option<(String, u32)>) {
    if bases.of.is_empty() {
        return;
    }
    let mut names = HashMap::new();
    for c in classes(files) {
        if let Some(n) = bases.key(c.class.span, place).and_then(|k| bases.all.iter().position(|b| b.0 == k)) {
            names.entry(format!("{BASE}{n}")).or_insert(c.ident.sym.to_string());
        }
    }
    let functions = older(files);
    for (name, f) in &functions {
        if let Some(n) = bases.key(f.span, place).and_then(|k| bases.all.iter().position(|b| b.0 == k)) {
            names.entry(format!("{BASE}{n}")).or_insert(name.clone());
        }
    }
    for (n, (b, _)) in bases.all.iter().enumerate() {
        if let Base::Native(name) = b {
            names.insert(format!("{BASE}{n}"), name.clone());
        }
    }
    let object = bases.all.iter().position(|b| b.0 == Base::Native("Object".into())).map(|n| format!("{BASE}{n}"));
    let extends = |c: &&ast::ClassDecl| object.is_some() && c.class.super_class.as_deref().and_then(|p| p.as_ident()).map(|p| p.sym.to_string()) == object;
    let mut of_object: HashSet<BytePos> = classes(files).filter(extends).map(|c| c.class.span.lo).collect();
    // One that is not in the program any more: nothing is a value of it, so
    // this copy is never made.
    let gone = |c: &&ast::ClassDecl| c.class.super_class.as_deref().and_then(|p| p.as_ident()).is_some_and(|p| p.sym.starts_with(BASE) && !names.contains_key(&*p.sym));
    of_object.extend(classes(files).filter(gone).map(|c| c.class.span.lo));
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Named(&names)));
    // `super.m` where the parent has no `m`.
    let copies: Vec<(BytePos, HashSet<String>)> = {
        let by_name: HashMap<&str, &ast::ClassDecl> = classes(files).map(|c| (&*c.ident.sym, c)).collect();
        let of = |c: &ast::ClassDecl| {
            let parent = c.class.super_class.as_deref()?.as_ident()?;
            if !names.values().any(|n| *n == *parent.sym) {
                return None;
            }
            let mut supers = Supers::default();
            c.class.body.visit_with(&mut supers);
            let none: HashSet<String> = supers.0.into_iter().filter(|m| !has(&by_name, &functions, &parent.sym, m)).collect();
            (!none.is_empty()).then_some((c.class.span.lo, none))
        };
        classes(files).filter_map(of).collect()
    };
    for s in files.iter_mut().flatten() {
        if let ast::Stmt::Decl(ast::Decl::Class(c)) = s {
            if let Some((_, none)) = copies.iter().find(|x| x.0 == c.class.span.lo) {
                c.class.body.visit_mut_with(&mut NoMethod(none));
            }
            if of_object.contains(&c.class.span.lo) {
                c.class.super_class = None;
                c.class.body.iter_mut().for_each(|m| m.visit_mut_with(&mut NoSuper));
            }
        }
    }
    // What the constructors of those with variables take.
    let taken: HashMap<String, (usize, Option<usize>)> = classes(files)
        .filter_map(|c| {
            let n = super::captures::taken(&c.class);
            let k = c.class.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k) } else { None })?;
            let rest = matches!(k.params.last(), Some(ast::ParamOrTsParamProp::Param(p)) if matches!(p.pat, ast::Pat::Rest(_)));
            (n > 0).then(|| (c.ident.sym.to_string(), (n, (!rest).then(|| k.params.len() - n))))
        })
        .collect();
    let mut given = HashMap::new();
    // The values that classes extend, in the functions that make those.
    let mut ups = HashMap::new();
    // A parent comes before the classes that extend it.
    let mut after: HashMap<String, Option<usize>> = HashMap::new();
    for _ in 0..bases.all.len() + 1 {
        let mut again = false;
        for s in files.iter_mut().flatten() {
            let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
            let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() else { continue };
            let parent = p.sym.to_string();
            let Some((n, params)) = taken.get(&parent).copied() else { continue };
            let params = after.get(&parent).copied().unwrap_or(params);
            for m in &mut c.class.body {
                let ast::ClassMember::Constructor(k) = m else { continue };
                let mut put = Env { n, params, of: None, span: k.span };
                k.body.visit_mut_with(&mut put);
                let Some(up) = put.of else { continue };
                ups.insert(c.ident.sym.to_string(), up);
                given.insert(parent.clone(), n);
                again = true;
                if let (Some(ast::ParamOrTsParamProp::Param(p)), Some(n)) = (k.params.last(), params) {
                    if matches!(&p.pat, ast::Pat::Rest(r) if matches!(&*r.arg, ast::Pat::Ident(i) if &*i.id.sym == REST)) {
                        k.params.pop();
                        k.params.extend((0..n).map(|i| {
                            let id = passed(i, k.span);
                            ast::ParamOrTsParamProp::Param(ast::Param { span: id.span, decorators: Vec::new(), pat: ast::Pat::Ident(id.into()) })
                        }));
                        after.insert(c.ident.sym.to_string(), Some(n));
                    }
                }
            }
        }
        if !again {
            break;
        }
    }
    files.iter_mut().flatten().for_each(|s| s.visit_mut_with(&mut GivesTop(&given, &ups)));
}

/// `Gives` in the functions of a statement.
struct GivesTop<'a>(&'a HashMap<String, usize>, &'a HashMap<String, ast::Expr>);

impl VisitMut for GivesTop<'_> {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_with(&mut Gives(self.0, self.1));
    }
}

fn passed(i: usize, span: Span) -> ast::Ident {
    ast::Ident::new_no_ctxt(format!("%p{i}").into(), Span::new(span.lo + BytePos(1 + i as u32), span.hi))
}

/// The variables in place of `__baseEnv(P)`, and the parameters in that of
/// `...%passed`.
struct Env {
    n: usize,
    params: Option<usize>,
    of: Option<ast::Expr>,
    span: Span,
}

impl VisitMut for Env {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        if !matches!(c.callee, ast::Callee::Super(_)) {
            return;
        }
        let of = match c.args.first().map(|a| &*a.expr) {
            Some(ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. })) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == ENV) => args[0].clone(),
            _ => return,
        };
        self.of = Some((*of.expr).clone());
        let number = |i: usize| arg(ast::Expr::Lit(ast::Lit::Num(ast::Number { span: c.span, value: i as f64, raw: None })));
        let all: Vec<_> = (0..self.n)
            .map(|i| {
                let args = vec![of.clone(), number(i)];
                arg(ast::Expr::Call(ast::CallExpr { span: c.span, callee: ast::Callee::Expr(Box::new(ident("__envOf", c.span))), args, ..Default::default() }))
            })
            .collect();
        c.args.splice(0..1, all);
        let whole = matches!(c.args.last(), Some(a) if a.spread.is_some() && matches!(&*a.expr, ast::Expr::Ident(i) if &*i.sym == REST));
        if let (true, Some(n)) = (whole, self.params) {
            c.args.pop();
            c.args.extend((0..n).map(|i| arg(ast::Expr::Ident(passed(i, self.span)))));
        }
    }
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// Whether the program asks for the names of classes that are values.
pub(super) fn asks(files: &[Vec<ast::Stmt>]) -> bool {
    struct Asks(bool);
    impl Visit for Asks {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.0 |= matches!(&*i.sym, "__isBase" | "__noBase");
        }
    }
    let mut a = Asks(false);
    files.iter().for_each(|f| f.visit_with(&mut a));
    a.0
}

/// Takes `super(...)` out of a class that extends `Object`.
struct NoSuper;

impl VisitMut for NoSuper {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Super(_), span, .. }) = e {
            *e = ident("undefined", *span);
        }
    }
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `super.m` for the names `.0`, which the parent does not have.
struct NoMethod<'a>(&'a HashSet<String>);

impl VisitMut for NoMethod<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match &mut *e {
            ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) if matches!(&**f, ast::Expr::SuperProp(_)) => args.visit_mut_with(self),
            e => e.visit_mut_children_with(self),
        }
        let of = |e: &ast::Expr| match e {
            ast::Expr::SuperProp(ast::SuperPropExpr { prop: ast::SuperProp::Ident(p), .. }) if self.0.contains(&*p.sym) => Some(p.sym.to_string()),
            _ => None,
        };
        let span = e.span();
        let new = match &*e {
            ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) => of(f).map(|m| call("__notThere", vec![text(&format!("(intermediate value).{m}"), span)], span)),
            e => of(e).map(|_| ident("undefined", span)),
        };
        if let Some(new) = new {
            *e = new;
        }
    }
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `class A extends Object` as `class A`.
pub(super) fn of_object(module: &mut ast::Module) {
    if super::undeclared::declared_in(module).contains("Object") {
        return;
    }
    struct OfObject;
    impl VisitMut for OfObject {
        fn visit_mut_class(&mut self, c: &mut ast::Class) {
            if matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if &*i.sym == "Object") {
                c.super_class = None;
                c.body.iter_mut().for_each(|m| m.visit_mut_with(&mut NoSuper));
            }
            c.visit_mut_children_with(self);
        }
    }
    module.visit_mut_with(&mut OfObject);
}

/// `super.m` that is not called as `P.prototype.m`, for a method that `P`, the
/// class above, has.
pub(super) fn method_values(files: &mut [Vec<ast::Stmt>]) {
    struct Reads<'a>(&'a str, &'a dyn Fn(&str) -> Option<bool>);
    impl VisitMut for Reads<'_> {
        fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
            if !matches!(c, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::SuperProp(_))) {
                c.visit_mut_children_with(self);
            }
        }
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            if let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), span, .. }) = &*e {
                if let ast::Expr::SuperProp(ast::SuperPropExpr { prop: ast::SuperProp::Ident(m), .. }) = &**f {
                    if (self.1)(&m.sym) == Some(false) {
                        *e = call("__notThere", vec![text(&format!("(intermediate value).{}", m.sym), *span)], *span);
                    }
                }
                return;
            }
            let ast::Expr::SuperProp(s) = &*e else { return };
            let ast::SuperProp::Ident(m) = &s.prop else { return };
            match (self.1)(&m.sym) {
                None => return,
                Some(false) => {
                    *e = ident("undefined", s.span);
                    return;
                }
                Some(true) => {}
            }
            let of = |obj: ast::Expr, prop: ast::IdentName| ast::Expr::Member(ast::MemberExpr { span: s.span, obj: Box::new(obj), prop: ast::MemberProp::Ident(prop) });
            *e = of(of(ident(self.0, s.span), ast::IdentName::new("prototype".into(), s.span)), m.clone());
        }
        fn visit_mut_simple_assign_target(&mut self, _: &mut ast::SimpleAssignTarget) {}
        fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    }
    // The methods of each class, and what it extends.
    let mut all: HashMap<String, (HashSet<String>, HashSet<String>, Option<String>)> = HashMap::new();
    for c in classes(files) {
        let named = |m: &ast::ClassMember, method: bool| match m {
            ast::ClassMember::Method(m) if !m.is_static && (m.kind == ast::MethodKind::Method) == method => super::objects::prop_name(&m.key),
            _ => None,
        };
        let names = |method: bool| c.class.body.iter().filter_map(|m| named(m, method)).collect();
        // One that is no name: nothing is known of what is above.
        let parent = c.class.super_class.as_deref().map(|p| strip(p).as_ident().map_or(String::new(), |p| p.sym.to_string()));
        all.insert(c.ident.sym.to_string(), (names(true), names(false), parent));
    }
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let Some(parent) = c.class.super_class.as_deref().and_then(|p| strip(p).as_ident()).map(|p| p.sym.to_string()) else { continue };
        let mut supers = Supers::default();
        c.class.body.visit_with(&mut supers);
        if supers.0.is_empty() {
            continue;
        }
        let has = |m: &str| {
            let mut at = Some(&parent);
            for _ in 0..all.len() + 1 {
                let (methods, others, up) = all.get(at?)?;
                if methods.contains(m) {
                    return Some(true);
                }
                if others.contains(m) {
                    return None;
                }
                if up.is_none() {
                    return super::by_name::methods("Object", true).contains(&m).then_some(()).map_or(Some(false), |_| None);
                }
                at = up.as_ref();
            }
            None
        };
        for m in &mut c.class.body {
            let is_static = match m {
                ast::ClassMember::Method(m) => m.is_static,
                ast::ClassMember::ClassProp(p) => p.is_static,
                ast::ClassMember::StaticBlock(_) => true,
                _ => false,
            };
            if !is_static {
                m.visit_mut_with(&mut Reads(&parent, &has));
            }
        }
    }
}
