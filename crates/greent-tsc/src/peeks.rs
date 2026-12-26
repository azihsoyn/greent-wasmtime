//! `peek() { return this.tokens[this.at]; }` in TypeScript: a call of it is
//! the read itself. Whether nothing may be there is then known from what the
//! caller does with it, as for `this.tokens[this.at] === ")"`.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// A function that only reads an element: its parameters, with the literals
/// that they are without an argument, and the read.
#[derive(Clone)]
struct Peek {
    params: Vec<(String, Option<ast::Expr>)>,
    read: ast::Expr,
}

/// The variables that an expression names, and whether it has anything that
/// cannot be moved to the place of a call.
#[derive(Default)]
struct Names {
    free: HashSet<String>,
    this: bool,
    other: bool,
}

impl Names {
    fn expr(&mut self, e: &ast::Expr) {
        match strip(e) {
            ast::Expr::Ident(i) => _ = self.free.insert(i.sym.to_string()),
            ast::Expr::This(_) => self.this = true,
            ast::Expr::Lit(ast::Lit::Num(_) | ast::Lit::Str(_)) => {}
            ast::Expr::Member(m) => {
                self.expr(&m.obj);
                if let ast::MemberProp::Computed(c) = &m.prop {
                    self.expr(&c.expr);
                }
            }
            ast::Expr::Bin(b) => {
                self.expr(&b.left);
                self.expr(&b.right);
            }
            ast::Expr::Update(u) => self.expr(&u.arg),
            _ => self.other = true,
        }
    }
}

fn may_be_missing(t: &Option<Box<ast::TsTypeAnn>>) -> bool {
    use ast::TsKeywordTypeKind as K;
    struct Nothing(bool);
    impl Visit for Nothing {
        fn visit_ts_keyword_type(&mut self, k: &ast::TsKeywordType) {
            self.0 |= matches!(k.kind, K::TsUndefinedKeyword | K::TsNullKeyword | K::TsAnyKeyword | K::TsUnknownKeyword);
        }
    }
    let mut n = Nothing(false);
    t.visit_with(&mut n);
    n.0
}

fn peek<'p>(params: impl Iterator<Item = &'p ast::Pat>, read: &ast::Expr) -> Option<Peek> {
    let read = strip(read);
    if !matches!(read, ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Computed(_), .. })) {
        return None;
    }
    let one = |p: &ast::Pat| match p {
        ast::Pat::Ident(b) => (!b.id.optional).then(|| (b.id.sym.to_string(), None)),
        ast::Pat::Assign(a) => match (&*a.left, strip(&a.right)) {
            (ast::Pat::Ident(b), e @ ast::Expr::Lit(ast::Lit::Num(_))) => Some((b.id.sym.to_string(), Some(e.clone()))),
            _ => None,
        },
        _ => None,
    };
    Some(Peek { params: params.map(one).collect::<Option<_>>()?, read: read.clone() })
}

fn returned(b: &[ast::Stmt]) -> Option<&ast::Expr> {
    match b {
        [ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] => Some(e),
        _ => None,
    }
}

fn of_function(f: &ast::Function) -> Option<Peek> {
    if f.is_async || f.is_generator || f.type_params.is_some() || may_be_missing(&f.return_type) {
        return None;
    }
    peek(f.params.iter().map(|p| &p.pat), returned(&f.body.as_ref()?.stmts)?)
}

/// `(k) => xs[at + k]`
fn of_value(e: &ast::Expr) -> Option<Peek> {
    let ast::Expr::Arrow(a) = strip(e) else { return None };
    if a.is_async || a.is_generator || a.type_params.is_some() || may_be_missing(&a.return_type) {
        return None;
    }
    let read = match &*a.body {
        ast::ArrowFunctionBody::Expr(e) => e,
        ast::ArrowFunctionBody::FunctionBody(b) => returned(&b.stmts)?,
    };
    peek(a.params.iter(), read)
}

/// Puts the arguments in place of the parameters.
struct Given<'p>(&'p HashMap<&'p str, ast::Expr>);

impl VisitMut for Given<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            if let Some(x) = self.0.get(&*i.sym) {
                *e = x.clone();
            }
            return;
        }
        e.visit_mut_children_with(self);
    }
}

impl Peek {
    fn call(&self, args: &[ast::ExprOrSpread]) -> Option<ast::Expr> {
        if args.len() > self.params.len() {
            return None;
        }
        let mut given = HashMap::new();
        for (i, (name, default)) in self.params.iter().enumerate() {
            let x = match args.get(i) {
                Some(ast::ExprOrSpread { spread: None, expr }) if matches!(strip(expr), ast::Expr::Ident(_) | ast::Expr::Lit(ast::Lit::Num(_))) => strip(expr).clone(),
                Some(_) => return None,
                None => default.clone()?,
            };
            given.insert(name.as_str(), x);
        }
        let mut read = self.read.clone();
        read.visit_mut_with(&mut Given(&given));
        Some(read)
    }

    /// The variables outside it that it reads, if it can be moved.
    fn outside(&self) -> Option<(HashSet<String>, bool)> {
        let mut names = Names::default();
        names.expr(&self.read);
        self.params.iter().for_each(|p| _ = names.free.remove(&p.0));
        // A parameter that is stored in is a variable of its own.
        struct Stored<'p>(&'p Peek, bool);
        impl Visit for Stored<'_> {
            fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
                self.1 |= matches!(strip(&u.arg), ast::Expr::Ident(i) if self.0.params.iter().any(|p| *p.0 == *i.sym));
            }
        }
        let mut stored = Stored(self, false);
        self.read.visit_with(&mut stored);
        (!names.other && !stored.1).then_some((names.free, names.this))
    }
}

fn key_of(k: &ast::PropName) -> Option<String> {
    if let ast::PropName::Ident(i) = k { Some(i.sym.to_string()) } else { None }
}

/// The calls `this.peek()` in a class.
struct Own<'p>(&'p HashMap<String, Peek>);

impl VisitMut for Own<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, type_args: None, .. }) = e else { return };
        let ast::Expr::Member(m) = &**f else { return };
        let name = match (&*m.obj, &m.prop) {
            (ast::Expr::This(_), ast::MemberProp::Ident(p)) => p.sym.to_string(),
            (ast::Expr::This(_), ast::MemberProp::PrivateName(p)) => format!("#{}", p.name),
            _ => return,
        };
        if let Some(read) = self.0.get(&name).and_then(|p| p.call(args)) {
            *e = read;
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// What the subclasses in the file define: the class above, and the names.
#[derive(Default)]
struct Below(HashMap<String, HashSet<String>>, HashSet<String>);

impl Visit for Below {
    fn visit_class(&mut self, c: &ast::Class) {
        match c.super_class.as_deref() {
            Some(ast::Expr::Ident(p)) => {
                let names = c.body.iter().filter_map(|m| match m {
                    ast::ClassMember::Method(m) => key_of(&m.key),
                    ast::ClassMember::ClassProp(p) => key_of(&p.key),
                    _ => None,
                });
                self.0.entry(p.sym.to_string()).or_default().extend(names);
                // Also what is under those.
                self.1.insert(p.sym.to_string());
            }
            // `extends Mixin(C)`
            Some(_) => _ = self.0.entry(String::new()).or_default(),
            None => {}
        }
        c.visit_children_with(self);
    }
}

struct Classes<'b> {
    below: &'b Below,
    exported: &'b HashSet<String>,
}

impl Classes<'_> {
    fn class(&self, name: Option<&str>, c: &mut ast::Class) {
        let mut peeks = HashMap::new();
        // Another class could have its own.
        let open = name.is_none_or(|n| self.exported.contains(n) || self.below.1.contains(n)) || self.below.0.contains_key("");
        for m in &c.body {
            let (name, m) = match m {
                ast::ClassMember::Method(m) if !m.is_static && m.kind == ast::MethodKind::Method && !m.is_abstract => {
                    let Some(name) = key_of(&m.key) else { continue };
                    if open && m.accessibility != Some(ast::Accessibility::Private) {
                        continue;
                    }
                    (name, &m.function)
                }
                ast::ClassMember::PrivateMethod(m) if !m.is_static && m.kind == ast::MethodKind::Method => (format!("#{}", m.key.name), &m.function),
                _ => continue,
            };
            let Some(p) = of_function(m) else { continue };
            if p.outside().is_some_and(|(free, this)| this && free.is_empty()) {
                peeks.insert(name, p);
            }
        }
        if peeks.is_empty() {
            return;
        }
        for m in &mut c.body {
            match m {
                ast::ClassMember::Method(m) if !m.is_static => {
                    m.function.params.visit_mut_with(&mut Own(&peeks));
                    m.function.body.visit_mut_children_with(&mut Own(&peeks));
                }
                ast::ClassMember::PrivateMethod(m) if !m.is_static => {
                    m.function.params.visit_mut_with(&mut Own(&peeks));
                    m.function.body.visit_mut_children_with(&mut Own(&peeks));
                }
                ast::ClassMember::Constructor(k) => k.body.visit_mut_children_with(&mut Own(&peeks)),
                ast::ClassMember::ClassProp(p) if !p.is_static => p.value.visit_mut_with(&mut Own(&peeks)),
                ast::ClassMember::PrivateProp(p) if !p.is_static => p.value.visit_mut_with(&mut Own(&peeks)),
                _ => {}
            }
        }
    }
}

impl VisitMut for Classes<'_> {
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        c.class.visit_mut_children_with(self);
        self.class(Some(&c.ident.sym), &mut c.class);
    }
}

/// How often each name is declared, in functions inside too.
#[derive(Default)]
struct Declared(HashMap<String, usize>);

impl Visit for Declared {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        *self.0.entry(b.id.sym.to_string()).or_default() += 1;
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        *self.0.entry(p.key.sym.to_string()).or_default() += 1;
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        *self.0.entry(f.ident.sym.to_string()).or_default() += 1;
        f.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        if let Some(i) = &f.ident {
            *self.0.entry(i.sym.to_string()).or_default() += 1;
        }
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        *self.0.entry(c.ident.sym.to_string()).or_default() += 1;
        c.visit_children_with(self);
    }
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
}

/// The calls `peek()` in the block that declares it.
struct Calls<'p>(&'p HashMap<String, Peek>);

impl VisitMut for Calls<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, type_args: None, .. }) = e else { return };
        let ast::Expr::Ident(i) = &**f else { return };
        if let Some(read) = self.0.get(&*i.sym).and_then(|p| p.call(args)) {
            *e = read;
        }
    }
}

struct Blocks;

impl Blocks {
    fn block<N: VisitMutWith<Blocks> + for<'p> VisitMutWith<Calls<'p>> + VisitWith<Declared>>(stmts: &mut [N], decl: impl Fn(&N) -> Option<&ast::Decl>) {
        let mut found: Vec<(String, Peek)> = Vec::new();
        let mut heads = Declared::default();
        for d in stmts.iter().filter_map(&decl) {
            match d {
                ast::Decl::Fn(f) => {
                    *heads.0.entry(f.ident.sym.to_string()).or_default() += 1;
                    found.extend(of_function(&f.function).map(|p| (f.ident.sym.to_string(), p)));
                }
                ast::Decl::Var(v) => {
                    for d in &v.decls {
                        d.name.visit_with(&mut heads);
                        if let (ast::VarDeclKind::Const, ast::Pat::Ident(b), Some(init)) = (v.kind, &d.name, &d.init) {
                            if b.type_ann.is_none() {
                                found.extend(of_value(init).map(|p| (b.id.sym.to_string(), p)));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if found.is_empty() {
            return;
        }
        let mut all = Declared::default();
        stmts.iter().for_each(|s| s.visit_with(&mut all));
        let seen = |n: &str| (all.0.get(n).copied().unwrap_or(0), heads.0.get(n).copied().unwrap_or(0));
        // Each name means the same at every call.
        found.retain(|(name, p)| {
            seen(name) == (1, 1) && p.outside().is_some_and(|(free, this)| !this && !free.is_empty() && free.iter().all(|n| matches!(seen(n), (0, 0) | (1, 1))))
        });
        let peeks: HashMap<String, Peek> = found.into_iter().collect();
        if !peeks.is_empty() {
            stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut Calls(&peeks)));
        }
    }
}

fn of_stmt(s: &ast::Stmt) -> Option<&ast::Decl> {
    if let ast::Stmt::Decl(d) = s { Some(d) } else { None }
}

impl VisitMut for Blocks {
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        b.visit_mut_children_with(self);
        Self::block(&mut b.stmts, of_stmt);
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        b.visit_mut_children_with(self);
        Self::block(&mut b.stmts, of_stmt);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut below = Below::default();
    m.visit_with(&mut below);
    let mut exported = HashSet::new();
    for i in &m.body {
        let ast::ModuleItem::ModuleDecl(d) = i else { continue };
        match d {
            ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Class(c), .. }) => _ = exported.insert(c.ident.sym.to_string()),
            ast::ModuleDecl::ExportNamed(e) => {
                for s in &e.specifiers {
                    if let ast::ExportSpecifier::Named(ast::ExportNamedSpecifier { orig: ast::ModuleExportName::Ident(i), .. }) = s {
                        exported.insert(i.sym.to_string());
                    }
                }
            }
            ast::ModuleDecl::ExportDefaultExpr(e) => {
                if let ast::Expr::Ident(i) = strip(&e.expr) {
                    exported.insert(i.sym.to_string());
                }
            }
            _ => {}
        }
    }
    m.visit_mut_with(&mut Classes { below: &below, exported: &exported });
    m.visit_mut_with(&mut Blocks);
    Blocks::block(&mut m.body, |i| match i {
        ast::ModuleItem::Stmt(s) => of_stmt(s),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => Some(&e.decl),
        _ => None,
    });
}
