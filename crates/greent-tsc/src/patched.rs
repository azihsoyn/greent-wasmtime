//! Methods that a JavaScript program stores in a prototype again, after it
//! can have used the older one:
//!
//! ```js
//! class A { m() { return 1; } }
//! const a = new A(); a.m();                       // 1
//! A.prototype.m = function () { return 2; };      // a.m() is 2 from here on
//! ```
//!
//! What is stored before any use is a member of the class (`prototypes.rs`),
//! wherever the statement is. This one is stored when the program gets there:
//! `A.prototype[__patches("m")] = ...`, which no pass takes for a known name.

use std::collections::{HashMap, HashSet};

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{prototypes::prototype, records::text, strip, this::call};

/// The constants that hold a text.
type Texts = HashMap<String, String>;

/// `P` and `m` in `P.prototype.m`, `P.prototype["m"]` and `P.prototype[k]`.
fn property(m: &ast::MemberExpr, texts: &Texts) -> Option<(String, String)> {
    let name = match &m.prop {
        ast::MemberProp::Ident(p) => p.sym.to_string(),
        ast::MemberProp::Computed(c) => match strip(&c.expr) {
            ast::Expr::Lit(ast::Lit::Str(s)) => s.value.as_str()?.to_string(),
            ast::Expr::Ident(i) => texts.get(&*i.sym)?.clone(),
            _ => return None,
        },
        _ => return None,
    };
    Some((prototype(&m.obj)?.to_string(), name)).filter(|(_, m)| !matches!(&**m, "constructor" | "__proto__"))
}

fn store(s: &ast::Stmt) -> Option<&ast::AssignExpr> {
    match s {
        ast::Stmt::Expr(e) => match strip(&e.expr) {
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => Some(a),
            _ => None,
        },
        _ => None,
    }
}

fn target(a: &ast::AssignExpr, texts: &Texts) -> Option<(String, String)> {
    match &a.left {
        ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => property(m, texts),
        _ => None,
    }
}

/// Whether a statement calls something when it runs, and the names it has.
#[derive(Default)]
struct Runs {
    calls: bool,
    names: HashSet<String>,
}

impl Visit for Runs {
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.calls = true;
        c.visit_children_with(self);
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.calls = true;
        n.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.names.insert(i.sym.to_string());
    }
}

/// The classes of the lists around, with the methods that they have.
#[derive(Default)]
struct Patched {
    around: Vec<HashMap<String, HashSet<String>>>,
    texts: Texts,
    /// What the file imports from other files. What those have is not known yet.
    imported: HashSet<String>,
}

fn methods(c: &ast::Class) -> HashSet<String> {
    c.body.iter().filter_map(|m| match m {
        ast::ClassMember::Method(m) if !m.is_static && m.kind == ast::MethodKind::Method => super::objects::prop_name(&m.key),
        _ => None,
    }).collect()
}

fn open(a: &mut ast::AssignExpr, texts: &Texts) {
    if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &mut a.left {
        let (span, name) = match &m.prop {
            ast::MemberProp::Ident(p) => (p.span, text(&p.sym, p.span)),
            ast::MemberProp::Computed(c) => (c.span, property(m, texts).map_or_else(|| (*c.expr).clone(), |p| text(&p.1, c.span))),
            _ => return,
        };
        m.prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(call("__patches", vec![name], span)) });
    }
}

impl Patched {
    fn list(&mut self, stmts: &mut [&mut ast::Stmt]) {
        // What each class has so far, and after which statement.
        let mut has: HashMap<String, HashMap<String, usize>> = HashMap::new();
        let mut parents: HashMap<String, String> = HashMap::new();
        for s in stmts.iter() {
            match &**s {
                ast::Stmt::Decl(ast::Decl::Fn(f)) => _ = has.entry(f.ident.sym.to_string()).or_default(),
                ast::Stmt::Decl(ast::Decl::Class(c)) => {
                    has.entry(c.ident.sym.to_string()).or_default();
                    if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
                        parents.insert(c.ident.sym.to_string(), p.sym.to_string());
                    }
                }
                _ => {}
            }
        }
        let stores = |s: &&mut ast::Stmt| store(s).and_then(|a| target(a, &self.texts)).is_some_and(|(p, _)| has.contains_key(&p));
        // A class and those that it extends.
        let line = |class: &str| {
            let mut out = vec![class.to_string()];
            while let Some(p) = parents.get(&out[out.len() - 1]).filter(|p| !out.contains(p)) {
                out.push(p.clone());
            }
            out
        };
        if has.is_empty() {
            return self.around.push(HashMap::new());
        }
        let twice = stmts.iter().any(stores);
        let (mut used, mut last): (HashSet<String>, Option<usize>) = (HashSet::new(), None);
        for (at, s) in stmts.iter_mut().enumerate().filter(|_| twice) {
            if let ast::Stmt::Decl(ast::Decl::Class(c)) = &**s {
                let own = methods(&c.class);
                has.get_mut(&*c.ident.sym).expect("it is there").extend(own.into_iter().map(|m| (m, at)));
                continue;
            }
            let to = store(s).and_then(|a| target(a, &self.texts)).filter(|t| has.contains_key(&t.0));
            if let Some((p, m)) = to {
                let ast::Stmt::Expr(e) = &mut **s else { continue };
                let ast::Expr::Assign(a) = &mut *e.expr else { continue };
                let before = line(&p).iter().find_map(|c| has.get(c)?.get(&m).copied());
                has.get_mut(&p).expect("just seen").insert(m, at);
                // By itself, or as the parent of another.
                let uses = || used.contains(&p) || parents.keys().any(|c| used.contains(c) && line(c).contains(&p));
                if before.is_some_and(|b| last.is_some_and(|l| l > b)) && !a.right.is_lit() && uses() {
                    open(a, &self.texts);
                }
                continue;
            }
            let mut runs = Runs::default();
            s.visit_with(&mut runs);
            if runs.calls {
                last = Some(at);
            }
            used.extend(runs.names);
        }
        // For the functions inside: what the whole list gives them.
        let mut all: HashMap<String, HashSet<String>> = HashMap::new();
        for s in stmts.iter() {
            match &**s {
                ast::Stmt::Decl(ast::Decl::Class(c)) => all.entry(c.ident.sym.to_string()).or_default().extend(methods(&c.class)),
                ast::Stmt::Decl(ast::Decl::Fn(f)) => _ = all.entry(f.ident.sym.to_string()).or_default(),
                _ => {}
            }
        }
        // `P.prototype = { m() { ... } }`
        for a in stmts.iter().filter_map(|s| store(s)) {
            let (ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), ast::Expr::Object(o)) = (&a.left, strip(&a.right)) else { continue };
            let to = ast::Expr::Member(m.clone());
            let Some(of) = prototype(&to).and_then(|p| all.get_mut(p)) else { continue };
            of.extend(o.props.iter().filter_map(|p| match p.as_prop().map(|p| &**p) {
                Some(ast::Prop::Method(m)) => super::objects::prop_name(&m.key),
                Some(ast::Prop::KeyValue(k)) if matches!(strip(&k.value), ast::Expr::Fn(_)) => super::objects::prop_name(&k.key),
                _ => None,
            }));
        }
        for (p, m) in stmts.iter().filter_map(|s| store(s).and_then(|a| target(a, &self.texts))) {
            if let Some(of) = all.get_mut(&p) {
                of.insert(m);
            }
        }
        self.around.push(all);
    }
}

impl VisitMut for Patched {
    /// `P.prototype["m"]` of a class with an `m` is read as `P.prototype.m`.
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Member(m) = e else { return };
        let Some((p, name)) = property(m, &self.texts).filter(|_| m.prop.is_computed()) else { return };
        if self.around.iter().rev().find_map(|l| l.get(&p)).is_some_and(|of| of.contains(&name)) {
            m.prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), m.prop.span()));
        }
    }
    fn visit_mut_module(&mut self, m: &mut ast::Module) {
        for i in m.body.iter().filter_map(|i| i.as_module_decl()?.as_import()) {
            if i.src.value.as_str().is_some_and(|s| !super::modules::is_node_module(s)) {
                self.imported.extend(i.specifiers.iter().filter(|s| !s.is_namespace()).map(|s| s.local().sym.to_string()));
            }
        }
        for d in m.body.iter().filter_map(|i| i.as_stmt()?.as_decl()?.as_var()).filter(|v| v.kind == ast::VarDeclKind::Const).flat_map(|v| &v.decls) {
            if let (ast::Pat::Ident(i), Some(ast::Expr::Lit(ast::Lit::Str(s)))) = (&d.name, d.init.as_deref()) {
                self.texts.extend(s.value.as_str().map(|s| (i.id.sym.to_string(), s.to_string())));
            }
        }
        let mut stmts: Vec<&mut ast::Stmt> = m.body.iter_mut().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }).collect();
        self.list(&mut stmts);
        m.visit_mut_children_with(self);
        self.around.pop();
    }
    fn visit_mut_function_body(&mut self, b: &mut ast::FunctionBody) {
        // A store in a class of a list around.
        for s in &mut b.stmts {
            let known = store(s).and_then(|a| target(a, &self.texts)).is_some_and(|(p, m)| match self.around.iter().rev().find_map(|l| l.get(&p)) {
                Some(of) => of.contains(&m),
                None => self.imported.contains(&p),
            });
            if let (true, ast::Stmt::Expr(e)) = (known, &mut *s) {
                if let ast::Expr::Assign(a) = &mut *e.expr {
                    open(a, &self.texts);
                }
            }
        }
        let mut stmts: Vec<&mut ast::Stmt> = b.stmts.iter_mut().collect();
        self.list(&mut stmts);
        b.visit_mut_children_with(self);
        self.around.pop();
    }
}

pub(super) fn rewrite(module: &mut ast::Module) {
    module.visit_mut_with(&mut Patched::default());
}

/// The methods that the program replaces so.
pub(super) fn names(files: &[Vec<ast::Stmt>]) -> HashSet<String> {
    struct Names(HashSet<String>);
    impl Visit for Names {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__patches")) {
                if let Some(ast::Expr::Lit(ast::Lit::Str(s))) = c.args.first().map(|a| &*a.expr) {
                    self.0.insert(s.value.to_string_lossy().into_owned());
                }
            }
            c.visit_children_with(self);
        }
    }
    let mut names = Names(HashSet::new());
    files.iter().for_each(|f| f.visit_with(&mut names));
    names.0
}
