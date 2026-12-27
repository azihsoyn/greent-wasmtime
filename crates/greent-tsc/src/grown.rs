//! JavaScript's classes whose instances get properties with names that are
//! only known when the program runs, as in `Object.assign(this, options)` and
//! `this[k] = v`. They get a field with a table for those that the class does
//! not declare. The library (its lines that start with `//%g `) reads and
//! stores there, and such instances are `any` in the program, so that every
//! read of another name asks the library.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// The name of the field.
pub(super) const MORE: &str = "__more";

/// Whether a name that is only known at run time can be stored with `x[k]`.
fn computed(p: &ast::MemberProp) -> bool {
    matches!(p, ast::MemberProp::Computed(c) if !matches!(super::strip(&c.expr), ast::Expr::Lit(ast::Lit::Num(_))))
}

/// What `e` stores such names in: the `x` of `x[k] = v` or
/// `Object.assign(x, y)`.
fn target(e: &ast::Expr) -> Option<&ast::Expr> {
    match e {
        ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if computed(&m.prop) => Some(super::strip(&m.obj)),
            _ => None,
        },
        ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "assign") => match c.args.first() {
            Some(a) if a.spread.is_none() => Some(super::strip(&a.expr)),
            _ => None,
        },
        ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "defineProperty") => match &c.args[..] {
            [a, k, _] if a.spread.is_none() && k.spread.is_none() && !k.expr.is_lit() => Some(super::strip(&a.expr)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether methods or the constructor store such names in `this`.
struct Grows(bool);

impl Visit for Grows {
    fn visit_expr(&mut self, e: &ast::Expr) {
        if self.0 {
            return;
        }
        self.0 |= matches!(target(e), Some(ast::Expr::This(_)));
        e.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

#[derive(Default)]
struct Found {
    grown: HashSet<String>,
    parents: HashMap<String, String>,
    /// The classes of which a variable holds an instance.
    held: HashMap<String, HashSet<String>>,
    stored: HashSet<String>,
}

fn made(e: &ast::Expr) -> Option<String> {
    let ast::Expr::New(n) = e else { return None };
    let ast::Expr::Ident(i) = &*n.callee else { return None };
    Some(i.sym.to_string())
}

impl Visit for Found {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let name = c.ident.sym.to_string();
        if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
            self.parents.insert(name.clone(), p.sym.to_string());
        }
        let mut grows = Grows(false);
        for m in &c.class.body {
            match m {
                ast::ClassMember::Constructor(k) => k.body.visit_with(&mut grows),
                ast::ClassMember::Method(m) if !m.is_static => m.function.body.visit_with(&mut grows),
                ast::ClassMember::PrivateMethod(m) if !m.is_static => m.function.body.visit_with(&mut grows),
                ast::ClassMember::ClassProp(p) if !p.is_static => p.value.visit_with(&mut grows),
                _ => {}
            }
        }
        if grows.0 {
            self.grown.insert(name);
        }
        c.visit_children_with(self);
    }

    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(c)) = (&d.name, d.init.as_deref().and_then(made)) {
            self.held.entry(i.id.sym.to_string()).or_default().insert(c);
        }
        d.visit_children_with(self);
    }

    fn visit_expr(&mut self, e: &ast::Expr) {
        match target(e) {
            Some(ast::Expr::Ident(i)) => drop(self.stored.insert(i.sym.to_string())),
            Some(x) => self.grown.extend(made(x)),
            None => {}
        }
        e.visit_children_with(self);
    }
}

/// The classes with such instances, and those of them that get the field.
#[derive(Default)]
pub(super) struct Grown {
    pub(super) all: HashSet<String>,
    pub(super) own: HashSet<String>,
}

/// `given` are more classes with such instances, which the inference found.
pub(super) fn grown(files: &[Vec<ast::Stmt>], given: &HashSet<String>) -> Grown {
    let mut found = Found::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    let held: Vec<String> = found.stored.iter().filter_map(|x| found.held.get(x)).flatten().cloned().collect();
    found.grown.extend(held);
    found.grown.extend(given.iter().cloned());
    // Typed arrays have elements only.
    super::typed::names().filter(|n| !found.parents.contains_key(*n)).for_each(|n| _ = found.grown.remove(n));
    // Whether a class that `name` extends is one of them.
    let above = |name: &String| {
        let mut at = name;
        for _ in 0..found.parents.len() {
            let Some(p) = found.parents.get(at) else { return false };
            if found.grown.contains(p) {
                return true;
            }
            at = p;
        }
        false
    };
    let own = found.grown.iter().filter(|n| !above(n)).cloned().collect();
    let all = found.parents.keys().filter(|n| above(n)).chain(&found.grown).cloned().collect();
    Grown { all, own }
}

/// The statements of a constructor before the first that stores such a name,
/// or that calls the constructor of a class where that is done. What they
/// store become fields; the rest goes to the table, which keeps the order.
pub(super) fn before(c: &ast::Class, above: bool) -> &[ast::Stmt] {
    let body = c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { k.body.as_ref() } else { None });
    let Some(body) = body.filter(|_| !above) else { return &[] };
    let grows = |s: &ast::Stmt| {
        let mut grows = Grows(false);
        s.visit_with(&mut grows);
        grows.0
    };
    let n = body.stmts.iter().position(grows).unwrap_or(body.stmts.len());
    &body.stmts[..n]
}

struct Tables(bool);

impl Visit for Tables {
    fn visit_class_prop(&mut self, p: &ast::ClassProp) {
        self.0 |= matches!(&p.key, ast::PropName::Ident(n) if *n.sym == *MORE);
        p.visit_children_with(self);
    }
}

/// Whether a class has the field.
/// The names of variables and properties that get an array, and of those in
/// whose properties something is stored.
#[derive(Default)]
struct Lists {
    arrays: HashSet<String>,
    stored: HashSet<String>,
}

fn plain(e: &ast::Expr) -> &ast::Expr {
    match e {
        ast::Expr::Paren(p) => plain(&p.expr),
        ast::Expr::TsAs(a) => plain(&a.expr),
        e => e,
    }
}

fn last_name(e: &ast::Expr) -> Option<String> {
    match plain(e) {
        ast::Expr::Ident(i) => Some(i.sym.to_string()),
        ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => Some(p.sym.to_string()),
        _ => None,
    }
}

impl Lists {
    fn given(&mut self, name: Option<String>, value: &ast::Expr) {
        let array = match plain(value) {
            ast::Expr::Array(_) => true,
            ast::Expr::New(n) => matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Array"),
            _ => false,
        };
        if array {
            self.arrays.extend(name);
        }
    }
}

impl Visit for Lists {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) {
            self.given(Some(i.id.sym.to_string()), init);
        }
        d.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => self.given(Some(i.id.sym.to_string()), &a.right),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => {
                self.given(last_name(&ast::Expr::Member(m.clone())), &a.right);
                if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym != "length") {
                    self.stored.extend(last_name(&m.obj));
                }
            }
            _ => {}
        }
        a.visit_children_with(self);
    }
}

/// Whether arrays may have properties with names: the library keeps them in
/// the lines that start with `//%r `.
pub(super) fn on_lists(files: &[Vec<ast::Stmt>]) -> bool {
    let mut found = Lists::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.stored.iter().any(|n| found.arrays.contains(n))
}

pub(super) fn any(files: &[Vec<ast::Stmt>]) -> bool {
    let mut found = Tables(false);
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

/// Makes `this` an `any`, but for the members that the class has, and for
/// plain reads of others, which `member` takes from the table.
pub(super) struct Loose<'a>(pub(super) &'a dyn Fn(&str) -> bool);

impl VisitMut for Loose<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::This(t) => {
                let span = t.span;
                let type_ann = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
                *e = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(e.clone()), type_ann });
            }
            ast::Expr::Member(m) if matches!((&*m.obj, &m.prop), (ast::Expr::This(_), ast::MemberProp::Ident(_))) => {}
            e => e.visit_mut_children_with(self),
        }
    }

    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        match c {
            ast::Callee::Expr(e) => self.stored(e),
            c => c.visit_mut_children_with(self),
        }
    }

    fn visit_mut_pat(&mut self, p: &mut ast::Pat) {
        match p {
            ast::Pat::Expr(e) => self.stored(e),
            p => p.visit_mut_children_with(self),
        }
    }

    fn visit_mut_update_expr(&mut self, u: &mut ast::UpdateExpr) {
        self.stored(&mut u.arg);
    }

    fn visit_mut_unary_expr(&mut self, u: &mut ast::UnaryExpr) {
        if u.op == ast::UnaryOp::Delete { self.stored(&mut u.arg) } else { u.arg.visit_mut_with(self) }
    }

    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        let has = match &m.prop {
            ast::MemberProp::Ident(p) => (self.0)(&p.sym),
            ast::MemberProp::PrivateName(_) => true,
            ast::MemberProp::Computed(_) => false,
        };
        if matches!(&*m.obj, ast::Expr::This(_)) && has {
            return;
        }
        m.visit_mut_children_with(self);
    }

    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

impl Loose<'_> {
    /// `this.x` in a place where more is done with it than to read it.
    fn stored(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Member(m) => self.visit_mut_member_expr(m),
            e => e.visit_mut_with(self),
        }
    }
}

/// The setters of classes, by their names.
#[derive(Default)]
struct Setters(std::collections::BTreeMap<String, Vec<String>>);

impl Visit for Setters {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        for m in &c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let name = match &m.key {
                ast::PropName::Ident(p) => p.sym.to_string(),
                ast::PropName::Str(s) => s.value.to_string_lossy().into_owned(),
                _ => continue,
            };
            // `desugar.rs` may have renamed them.
            let name = match name.strip_prefix("set.") {
                Some(n) => n.to_string(),
                None if m.kind == ast::MethodKind::Setter => name,
                None => continue,
            };
            let plain = |n: &str| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
            if !m.is_static && plain(&name) {
                self.0.entry(name).or_default().push(c.ident.sym.to_string());
            }
        }
        c.visit_children_with(self);
    }
}

/// The library with the setters of the program's classes, for `x[k] = v`, in
/// the lines that start with `//%s `. `$C{n}` stands for the `n`th name that is
/// given: some cannot be written.
pub(super) fn with_setters(text: String, files: &[Vec<ast::Stmt>]) -> (String, Vec<String>) {
    let mut found = Setters::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    if found.0.is_empty() {
        return (text, Vec::new());
    }
    let mut classes = Vec::new();
    let mut cases = String::new();
    for (n, of) in found.0 {
        cases += &format!(" case \"{n}\":");
        for c in of {
            cases += &format!(" if (x instanceof $C{}) {{ x.{n} = v; return true; }}", classes.len());
            classes.push(c);
        }
        cases += " break;";
    }
    let f = format!("function __setterNamed(x: any, key: string, v: any): boolean {{ switch (key) {{{cases} }} return false; }}\n");
    (text.replace("//%s ", "") + &f, classes)
}
