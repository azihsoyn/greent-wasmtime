//! A `let` or `const` that a function reads before its declaration has run:
//!
//! ```js
//! const f = () => x; f(); const x = 1;
//! const stop = watch(() => stop());
//! ```
//!
//! `early.rs` has the uses that never work. Here the function can also run
//! later, so it asks: `(x%ready || __early("x"), x)`. Only functions that can
//! run before the declaration ask, as far as names tell: those whose name is
//! in a statement before it, or that are arguments of a call there.

use std::collections::{HashMap, HashSet};

use swc_common::{BytePos, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::ident;

/// A function, by where it starts, with what runs when it is called.
#[derive(Default)]
struct Code {
    /// The names in it, of variables and of properties.
    names: HashSet<String>,
    variables: HashSet<String>,
    /// The functions that are called where they are written, are arguments of
    /// a call or are given back.
    called: Vec<BytePos>,
}

/// All functions of some statements.
#[derive(Default)]
struct Functions {
    code: HashMap<BytePos, Code>,
    named: HashMap<String, Vec<BytePos>>,
    /// The code that is being read: that of a function, or the statement.
    now: Vec<Code>,
}

fn function_at(e: &ast::Expr) -> Option<BytePos> {
    match super::strip(e) {
        ast::Expr::Arrow(a) => Some(a.span.lo),
        ast::Expr::Fn(f) => Some(f.function.span.lo),
        _ => None,
    }
}

impl Functions {
    fn within(&mut self, at: BytePos, f: impl FnOnce(&mut Self)) {
        self.now.push(Code::default());
        f(self);
        let code = self.now.pop().expect("just pushed");
        self.code.insert(at, code);
    }
    fn top(&mut self) -> &mut Code {
        self.now.last_mut().expect("there is a statement")
    }
    fn name(&mut self, name: &str, e: &ast::Expr) {
        // Also those in a list or an object that has the name.
        match super::strip(e) {
            ast::Expr::Array(a) => a.elems.iter().flatten().for_each(|x| self.name(name, &x.expr)),
            ast::Expr::Object(o) => o.props.iter().for_each(|p| match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::KeyValue(p) => self.name(name, &p.value),
                    ast::Prop::Method(m) => self.named.entry(name.to_string()).or_default().push(m.function.span.lo),
                    _ => {}
                },
                _ => {}
            }),
            _ => {}
        }
        if let Some(at) = function_at(e) {
            self.named.entry(name.to_string()).or_default().push(at);
        }
    }
    fn called(&mut self, e: &ast::Expr) {
        if let Some(at) = function_at(e) {
            self.top().called.push(at);
        }
    }
}

impl Visit for Functions {
    fn visit_ident(&mut self, i: &ast::Ident) {
        let name = i.sym.to_string();
        self.top().variables.insert(name.clone());
        self.top().names.insert(name);
    }
    fn visit_ident_name(&mut self, i: &ast::IdentName) {
        self.top().names.insert(i.sym.to_string());
    }
    fn visit_ts_type_ann(&mut self, _: &ast::TsTypeAnn) {}
    fn visit_ts_interface_decl(&mut self, _: &ast::TsInterfaceDecl) {}
    fn visit_ts_type_alias_decl(&mut self, _: &ast::TsTypeAliasDecl) {}
    fn visit_ts_type(&mut self, _: &ast::TsType) {}
    fn visit_function(&mut self, f: &ast::Function) {
        self.within(f.span.lo, |me| f.visit_children_with(me));
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.within(a.span.lo, |me| {
            a.visit_children_with(me);
            if let ast::ArrowFunctionBody::Expr(e) = &*a.body {
                me.called(e);
            }
        });
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.named.entry(f.ident.sym.to_string()).or_default().push(f.function.span.lo);
        f.function.visit_with(self);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        c.super_class.visit_with(self);
        for m in &c.body {
            match m {
                ast::ClassMember::Method(m) => {
                    if let Some(n) = super::objects::prop_name(&m.key) {
                        self.named.entry(n).or_default().push(m.function.span.lo);
                    }
                    m.function.visit_with(self);
                }
                // That of any class: `new C()` has the name of the class, but
                // a class can be made through another name.
                ast::ClassMember::Constructor(k) => {
                    self.named.entry("%new".into()).or_default().push(k.span.lo);
                    self.within(k.span.lo, |me| k.visit_children_with(me));
                }
                ast::ClassMember::ClassProp(p) if !p.is_static => {
                    if let (Some(n), Some(v)) = (super::objects::prop_name(&p.key), &p.value) {
                        self.name(&n, v);
                    }
                    self.named.entry("%new".into()).or_default().push(p.span.lo);
                    self.within(p.span.lo, |me| p.value.visit_with(me));
                }
                m => m.visit_with(self),
            }
        }
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.top().names.insert("%new".into());
        n.visit_children_with(self);
        n.args.iter().flatten().for_each(|a| self.called(&a.expr));
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        c.visit_children_with(self);
        if let ast::Callee::Expr(f) = &c.callee {
            self.called(f);
            // `(function () { ... }).call(this)`
            if let ast::Expr::Member(m) = super::strip(f) {
                self.called(&m.obj);
            }
        }
        c.args.iter().for_each(|a| self.called(&a.expr));
    }
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        r.visit_children_with(self);
        r.arg.iter().for_each(|e| self.called(e));
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        // Its own name is not a use.
        if let ast::Pat::Ident(i) = &d.name {
            if let Some(v) = &d.init {
                self.name(&i.id.sym, v);
            }
        } else {
            d.name.visit_with(self);
        }
        d.init.visit_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(t) = &a.left {
            match t {
                ast::SimpleAssignTarget::Ident(i) => self.name(&i.id.sym, &a.right),
                ast::SimpleAssignTarget::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => self.name(&p.sym, &a.right),
                _ => {}
            }
        }
        // To be stored in is not a use.
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if a.op == ast::AssignOp::Assign => {
                m.obj.visit_with(self);
                if let ast::MemberProp::Computed(c) = &m.prop {
                    c.visit_with(self);
                }
            }
            left => left.visit_with(self),
        }
        a.right.visit_with(self);
    }
    fn visit_key_value_prop(&mut self, p: &ast::KeyValueProp) {
        if let Some(n) = super::objects::prop_name(&p.key) {
            self.name(&n, &p.value);
        }
        if let ast::PropName::Computed(c) = &p.key {
            c.visit_with(self);
        }
        p.value.visit_with(self);
    }
    fn visit_method_prop(&mut self, m: &ast::MethodProp) {
        if let Some(n) = super::objects::prop_name(&m.key) {
            self.named.entry(n).or_default().push(m.function.span.lo);
        }
        m.function.visit_with(self);
    }
}

/// The names that a declaration of this list makes, unless it is a `var`.
fn declared(d: &ast::Decl) -> Vec<String> {
    #[derive(Default)]
    struct Bound(Vec<String>);
    impl Visit for Bound {
        fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
            self.0.push(i.id.sym.to_string());
        }
        fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
            self.0.push(p.key.id.sym.to_string());
        }
        fn visit_expr(&mut self, _: &ast::Expr) {}
    }
    let mut bound = Bound::default();
    match d {
        ast::Decl::Var(v) if v.kind != ast::VarDeclKind::Var && !v.declare => {
            // `const Text = String;` is another name for a class.
            let names_class = |d: &&ast::VarDeclarator| d.init.as_deref().is_some_and(|e| matches!(super::strip(e), ast::Expr::Ident(i) if i.sym.starts_with(|c: char| c.is_ascii_uppercase())));
            v.decls.iter().filter(|d| !names_class(d)).for_each(|d| d.name.visit_with(&mut bound))
        }
        ast::Decl::Class(c) if !c.declare => bound.0.push(c.ident.sym.to_string()),
        _ => {}
    }
    bound.0
}

fn decl_of(i: &ast::ModuleItem) -> Option<&ast::Decl> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => Some(d),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => Some(&e.decl),
        _ => None,
    }
}

/// `let a = 1, b = 2;` as two statements.
fn split(items: &mut Vec<ast::ModuleItem>) {
    let several = |i: &ast::ModuleItem| matches!(decl_of(i), Some(ast::Decl::Var(v)) if v.kind != ast::VarDeclKind::Var && v.decls.len() > 1);
    if !items.iter().any(several) {
        return;
    }
    for i in std::mem::take(items) {
        if !several(&i) {
            items.push(i);
            continue;
        }
        let Some(ast::Decl::Var(v)) = decl_of(&i) else { unreachable!() };
        for d in &v.decls {
            let one = ast::Decl::Var(Box::new(ast::VarDecl { decls: vec![d.clone()], ..(**v).clone() }));
            items.push(match &i {
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { span: e.span, decl: one })),
                _ => ast::ModuleItem::Stmt(ast::Stmt::Decl(one)),
            });
        }
    }
}

const READY: &str = "%ready";

/// `x` in `(x%ready || __early("x"), x)`: what tells the type of an
/// expression, or takes a special form of one, looks at that.
pub(super) fn asked(p: &ast::ParenExpr) -> Option<&ast::Expr> {
    let ast::Expr::Seq(s) = &*p.expr else { return None };
    let [q, x] = &s.exprs[..] else { return None };
    let asks = matches!(&**q, ast::Expr::Bin(ast::BinExpr { op: ast::BinaryOp::LogicalOr, left, .. }) if matches!(&**left, ast::Expr::Ident(i) if i.sym.ends_with(READY)));
    asks.then_some(&**x)
}

/// The name of the variable that says so of `name`.
pub(super) fn flag(name: &str) -> String {
    format!("{name}{READY}")
}

/// The variable that `p` asks about. `rest` marks it in the expression, too:
/// where only a part of that is compiled, the variable asks itself.
pub(super) fn name(p: &ast::ParenExpr) -> Option<&str> {
    asked(p)?;
    let ast::Expr::Seq(s) = &*p.expr else { return None };
    let ast::Expr::Bin(b) = &*s.exprs[0] else { return None };
    b.left.as_ident()?.sym.strip_suffix(READY)
}

pub(super) fn question(name: &str, span: Span) -> ast::Expr {
    let no = super::this::call("__early", vec![super::records::text(name, span)], span);
    ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::LogicalOr, left: Box::new(ident(&flag(name), span)), right: Box::new(no) })
}

/// Whether a function declares one of its own.
struct Declares<'n>(&'n str, bool);

impl Visit for Declares<'_> {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        // What is stored in is not declared.
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            m.visit_with(self);
        }
        a.right.visit_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.1 |= &*i.id.sym == self.0;
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.1 |= &*p.key.id.sym == self.0;
        p.value.visit_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.1 |= &*f.ident.sym == self.0;
        f.function.visit_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        self.1 |= f.ident.as_ref().is_some_and(|i| &*i.sym == self.0);
        f.function.visit_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.1 |= &*c.ident.sym == self.0;
        c.class.visit_with(self);
    }
}

/// Puts the question in front of the uses of `name` in some functions.
struct Ask<'n> {
    name: &'n str,
    at: &'n HashSet<BytePos>,
    /// Whether the code is that of one of these.
    here: bool,
    asked: bool,
    /// Whether it is a class of TypeScript, which the rest of the compiler
    /// knows by its name alone.
    class: bool,
}

impl Ask<'_> {
    fn within(&mut self, at: BytePos, own: bool, f: impl FnOnce(&mut Self)) {
        if own {
            return;
        }
        let before = std::mem::replace(&mut self.here, self.at.contains(&at));
        f(self);
        self.here = before;
    }

    fn declares(&self, n: &impl for<'v> VisitWith<Declares<'v>>) -> bool {
        let mut own = Declares(self.name, false);
        n.visit_with(&mut own);
        own.1
    }

    /// Whether what `e` evaluates first is the variable, with a use of it as
    /// a function, an object or a target that stays as it is.
    fn begins(&self, e: &ast::Expr) -> bool {
        match e {
            ast::Expr::Ident(i) => &*i.sym == self.name,
            ast::Expr::Member(m) => self.begins(&m.obj),
            ast::Expr::Call(c) => matches!(&c.callee, ast::Callee::Expr(f) if self.begins(f)),
            ast::Expr::New(n) => self.begins(&n.callee),
            ast::Expr::OptChain(o) => match &*o.base {
                ast::OptChainBase::Member(m) => self.begins(&m.obj),
                ast::OptChainBase::Call(c) => self.begins(&c.callee),
            },
            ast::Expr::TsNonNull(n) => self.begins(&n.expr),
            ast::Expr::Paren(p) => self.begins(&p.expr),
            ast::Expr::Update(u) => self.begins(&u.arg),
            ast::Expr::Unary(u) => matches!(u.op, ast::UnaryOp::Delete | ast::UnaryOp::TypeOf) && self.begins(&u.arg),
            ast::Expr::Assign(a) => match &a.left {
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => a.op != ast::AssignOp::Assign && &*i.id.sym == self.name,
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.begins(&m.obj),
                _ => false,
            },
            _ => false,
        }
    }

    /// The rest of such an expression: arguments and computed names.
    fn rest(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Member(m) => {
                self.rest(&mut m.obj);
                m.prop.visit_mut_with(self);
            }
            ast::Expr::Call(c) => {
                if let ast::Callee::Expr(f) = &mut c.callee {
                    self.rest(f);
                }
                c.args.visit_mut_with(self);
            }
            ast::Expr::New(n) => {
                self.rest(&mut n.callee);
                n.args.visit_mut_with(self);
            }
            ast::Expr::OptChain(o) => match &mut *o.base {
                ast::OptChainBase::Member(m) => {
                    self.rest(&mut m.obj);
                    m.prop.visit_mut_with(self);
                }
                ast::OptChainBase::Call(c) => {
                    self.rest(&mut c.callee);
                    c.args.visit_mut_with(self);
                }
            },
            ast::Expr::TsNonNull(n) => self.rest(&mut n.expr),
            ast::Expr::Paren(p) => self.rest(&mut p.expr),
            ast::Expr::Update(u) => self.rest(&mut u.arg),
            ast::Expr::Unary(u) => self.rest(&mut u.arg),
            ast::Expr::Assign(a) => {
                if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &mut a.left {
                    self.rest(&mut m.obj);
                    m.prop.visit_mut_with(self);
                }
                a.right.visit_mut_with(self);
            }
            ast::Expr::Ident(i) => i.optional |= &*i.sym == self.name,
            _ => {}
        }
    }

    fn question(&mut self, span: Span) -> Box<ast::Expr> {
        self.asked = true;
        Box::new(question(self.name, span))
    }

    fn put(&mut self, e: &mut ast::Expr) {
        let span = e.span();
        let exprs = vec![self.question(span), Box::new(e.take_expr())];
        *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span, exprs })) });
    }
}

trait TakeExpr {
    fn take_expr(&mut self) -> ast::Expr;
}

impl TakeExpr for ast::Expr {
    fn take_expr(&mut self) -> ast::Expr {
        std::mem::replace(self, ast::Expr::Invalid(ast::Invalid { span: swc_common::DUMMY_SP }))
    }
}

impl VisitMut for Ask<'_> {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let own = self.declares(&*f);
        self.within(f.span.lo, own, |me| f.visit_mut_children_with(me));
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        let own = self.declares(&*a);
        self.within(a.span.lo, own, |me| a.visit_mut_children_with(me));
    }
    /// A block, loop or `catch` with another variable of that name.
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        if !b.stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(d) if self.declares(d))) {
            b.visit_mut_children_with(self);
        }
    }
    fn visit_mut_switch_stmt(&mut self, s: &mut ast::SwitchStmt) {
        if !s.cases.iter().flat_map(|c| &c.cons).any(|s| matches!(s, ast::Stmt::Decl(d) if self.declares(d))) {
            s.visit_mut_children_with(self);
        }
    }
    fn visit_mut_for_stmt(&mut self, f: &mut ast::ForStmt) {
        if !matches!(&f.init, Some(ast::VarDeclOrExpr::VarDecl(v)) if self.declares(&**v)) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        if !matches!(&f.left, ast::ForHead::VarDecl(v) if self.declares(&**v)) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        if !matches!(&f.left, ast::ForHead::VarDecl(v) if self.declares(&**v)) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        if !c.param.as_ref().is_some_and(|p| self.declares(p)) {
            c.visit_mut_children_with(self);
        }
    }
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        // Its name is there in all of the class itself.
        if &*c.ident.sym != self.name {
            c.class.visit_mut_with(self);
        }
    }
    fn visit_mut_class_expr(&mut self, c: &mut ast::ClassExpr) {
        if c.ident.as_ref().is_none_or(|i| &*i.sym != self.name) {
            c.class.visit_mut_with(self);
        }
    }
    fn visit_mut_constructor(&mut self, k: &mut ast::Constructor) {
        let own = self.declares(&*k);
        self.within(k.span.lo, own, |me| k.visit_mut_children_with(me));
    }
    fn visit_mut_class_prop(&mut self, p: &mut ast::ClassProp) {
        if p.is_static {
            return p.visit_mut_children_with(self);
        }
        let own = self.declares(&p.value);
        self.within(p.span.lo, own, |me| p.value.visit_mut_with(me));
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if self.here && self.begins(e) && !(self.class && e.is_ident()) {
            self.rest(e);
            return self.put(e);
        }
        // `v instanceof x` needs the name itself.
        if let (ast::Expr::Bin(b), true) = (&mut *e, self.here) {
            if b.op == ast::BinaryOp::InstanceOf && self.begins(&b.right) {
                b.left.visit_mut_with(self);
                self.rest(&mut b.right);
                return self.put(e);
            }
        }
        e.visit_mut_children_with(self);
        // `x = 1` runs the right side first.
        if let (ast::Expr::Assign(a), true) = (&mut *e, self.here) {
            if matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if &*i.id.sym == self.name) {
                let span = a.span;
                let no = self.question(span);
                let value = ast::Expr::Paren(ast::ParenExpr { span, expr: a.right.clone() });
                // `x = (v = value, question, v)` needs a variable: a value that
                // has no effect of its own can come after.
                if matches!(&*a.right, ast::Expr::Lit(_) | ast::Expr::Ident(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_)) {
                    a.right = Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span, exprs: vec![no, Box::new(value)] })) }));
                }
            }
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let (ast::Prop::Shorthand(i), true) = (&*p, self.here) {
            if &*i.sym == self.name {
                let mut value = ast::Expr::Ident(i.clone());
                let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
                self.rest(&mut value);
                self.put(&mut value);
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(value) });
                return;
            }
        }
        p.visit_mut_children_with(self);
    }
}

/// All lists of statements.
struct Lists {
    typescript: bool,
}

impl Lists {
    fn list(&mut self, items: &mut Vec<ast::ModuleItem>) {
        let declares = |i: &ast::ModuleItem| decl_of(i).is_some_and(|d| matches!(d, ast::Decl::Class(_)) || matches!(d, ast::Decl::Var(v) if v.kind != ast::VarDeclKind::Var));
        if !items.iter().any(declares) {
            return;
        }
        let mut all = Functions::default();
        let mut own = Vec::new();
        for i in items.iter() {
            all.now.push(Code::default());
            i.visit_with(&mut all);
            own.push(all.now.pop().expect("just pushed"));
        }
        // A declaration's names that functions which can run before its end
        // read.
        let (mut reached, mut seen) = (HashSet::new(), HashSet::new());
        let mut early: Vec<(String, HashSet<BytePos>)> = Vec::new();
        for (i, code) in items.iter().zip(&own) {
            let mut left: Vec<&Code> = vec![code];
            while let Some(c) = left.pop() {
                let by_name = c.names.iter().filter(|n| seen.insert((*n).clone())).filter_map(|n| all.named.get(n)).flatten();
                for at in by_name.chain(&c.called) {
                    if reached.insert(*at) {
                        left.extend(all.code.get(at));
                    }
                }
            }
            for name in decl_of(i).map(declared).unwrap_or_default() {
                let at: HashSet<BytePos> = reached.iter().filter(|at| all.code.get(at).is_some_and(|c| c.variables.contains(&name))).copied().collect();
                if !at.is_empty() {
                    early.push((name, at));
                }
            }
        }
        if early.is_empty() {
            return;
        }
        split(items);
        for (name, at) in early {
            let mut ask = Ask { name: &name, at: &at, here: false, asked: false, class: self.typescript && items.iter().any(|i| matches!(decl_of(i), Some(ast::Decl::Class(c)) if *c.ident.sym == *name)) };
            items.visit_mut_with(&mut ask);
            if !ask.asked {
                continue;
            }
            let Some(k) = items.iter().position(|i| decl_of(i).is_some_and(|d| declared(d).contains(&name))) else { continue };
            // The inference knows variables by where they are: no other name is
            // right after this one.
            let end = items[k].span_lo_of(&name);
            let span = Span::new(end, end);
            let no = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: false }));
            let yes = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true }));
            let target = ast::Ident::new_no_ctxt(format!("{name}{READY}").into(), span);
            let made = ast::VarDeclarator { span, name: ast::Pat::Ident(target.clone().into()), init: Some(Box::new(no)), definite: false };
            let made = ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![made], ..Default::default() };
            let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(target.into())), right: Box::new(yes) };
            items.insert(k + 1, ast::ModuleItem::Stmt(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(set)) })));
            let first = items.iter().position(|i| !matches!(i, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(_))) && !matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Expr(e)) if e.expr.is_lit())).unwrap_or(0);
            items.insert(first, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(Box::new(made)))));
        }
    }

    fn stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let mut items = std::mem::take(stmts).into_iter().map(ast::ModuleItem::Stmt).collect();
        self.list(&mut items);
        *stmts = items.into_iter().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }).collect();
    }
}

trait EndOf {
    fn span_lo_of(&self, name: &str) -> BytePos;
}

impl EndOf for ast::ModuleItem {
    /// Where the name that this declares ends.
    fn span_lo_of(&self, name: &str) -> BytePos {
        struct End<'n>(&'n str, BytePos);
        impl Visit for End<'_> {
            fn visit_ident(&mut self, i: &ast::Ident) {
                if &*i.sym == self.0 && self.1 == BytePos(0) {
                    self.1 = i.span.hi;
                }
            }
        }
        let mut end = End(name, BytePos(0));
        self.visit_with(&mut end);
        end.1
    }
}

impl VisitMut for Lists {
    fn visit_mut_module(&mut self, m: &mut ast::Module) {
        m.visit_mut_children_with(self);
        self.list(&mut m.body);
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        b.visit_mut_children_with(self);
        self.stmts(&mut b.stmts);
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        b.visit_mut_children_with(self);
        self.stmts(&mut b.stmts);
    }
}

pub(super) fn rewrite(module: &mut ast::Module, typescript: bool) {
    module.visit_mut_with(&mut Lists { typescript });
}
