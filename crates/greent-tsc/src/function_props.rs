//! `f.count = 1` for a function `f` of JavaScript: the property becomes a
//! variable next to the function. This needs every use of the property to be
//! `f.count`, so a function that is also used as a value keeps its properties,
//! which is an error later, if anything else has a property of that name.

use std::collections::{BTreeSet, HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// What every function has.
pub(super) const OF_ALL: [&str; 8] = ["apply", "bind", "call", "constructor", "length", "name", "prototype", "toString"];

/// The functions that the statements of a file, function or block declare.
#[derive(Default)]
struct Declared {
    functions: HashSet<String>,
    /// How often each name is declared, by anything.
    times: HashMap<String, usize>,
}

fn declares(s: &ast::Stmt) -> Option<&ast::Ident> {
    match s {
        ast::Stmt::Decl(ast::Decl::Fn(f)) => Some(&f.ident),
        ast::Stmt::Decl(ast::Decl::Var(v)) => match &v.decls[..] {
            [ast::VarDeclarator { name: ast::Pat::Ident(i), init: Some(e), .. }] if v.kind == ast::VarDeclKind::Const && matches!(&**e, ast::Expr::Arrow(_) | ast::Expr::Fn(_)) => Some(&i.id),
            _ => None,
        },
        _ => None,
    }
}

impl Visit for Declared {
    fn visit_stmt(&mut self, s: &ast::Stmt) {
        self.functions.extend(declares(s).map(|i| i.sym.to_string()));
        s.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        *self.times.entry(i.id.sym.to_string()).or_default() += 1;
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        *self.times.entry(f.ident.sym.to_string()).or_default() += 1;
        f.function.visit_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        *self.times.entry(c.ident.sym.to_string()).or_default() += 1;
        c.class.visit_with(self);
    }
}

#[derive(Default)]
struct Uses {
    /// The properties that are stored in, by the names of the variables.
    stored: HashMap<String, BTreeSet<String>>,
    /// Those that hold a function with a `this`.
    with_this: HashSet<String>,
    /// Variables that are used as values, and those with computed properties
    /// or whose properties are listed.
    values: HashSet<String>,
    computed: HashSet<String>,
    /// The names of properties of anything, with how often they are used, and
    /// how often as `x.name` for a variable `x`.
    names: HashMap<String, usize>,
    on: HashMap<(String, String), usize>,
}

impl Uses {
    fn store(&mut self, t: &ast::Expr) {
        if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = t {
            if let ast::Expr::Ident(o) = &**obj {
                self.stored.entry(o.sym.to_string()).or_default().insert(p.sym.to_string());
            }
        }
    }
}

impl Visit for Uses {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.store(&ast::Expr::Member(m.clone()));
            if let (ast::Expr::Ident(o), ast::Expr::Fn(f)) = (&*m.obj, &*a.right) {
                struct This(bool);
                impl Visit for This {
                    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
                        self.0 = true;
                    }
                }
                let mut this = This(false);
                f.visit_with(&mut this);
                if this.0 {
                    self.with_this.insert(o.sym.to_string());
                }
            }
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.store(super::strip(&u.arg));
        u.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        // `delete f.x`
        if let (ast::UnaryOp::Delete, ast::Expr::Member(m)) = (u.op, super::strip(&u.arg)) {
            self.computed.extend(m.obj.as_ident().map(|i| i.sym.to_string()));
        }
        u.visit_children_with(self);
    }
    fn visit_ident_name(&mut self, i: &ast::IdentName) {
        *self.names.entry(i.sym.to_string()).or_default() += 1;
    }
    // `{ clear: () => void }` in a type.
    fn visit_ts_property_signature(&mut self, p: &ast::TsPropertySignature) {
        self.names.extend(p.key.as_ident().map(|i| (i.sym.to_string(), usize::MAX / 2)));
        p.type_ann.visit_with(self);
    }
    fn visit_ts_method_signature(&mut self, p: &ast::TsMethodSignature) {
        self.names.extend(p.key.as_ident().map(|i| (i.sym.to_string(), usize::MAX / 2)));
        p.params.visit_with(self);
        p.type_ann.visit_with(self);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        *self.names.entry(s.value.to_string_lossy().into_owned()).or_default() += 1;
    }
    fn visit_object_pat_prop(&mut self, p: &ast::ObjectPatProp) {
        if let ast::ObjectPatProp::Assign(a) = p {
            *self.names.entry(a.key.id.sym.to_string()).or_default() += 1;
        }
        p.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            *self.names.entry(i.sym.to_string()).or_default() += 1;
        }
        p.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        let ast::Expr::Ident(o) = &*m.obj else { return m.visit_children_with(self) };
        match &m.prop {
            ast::MemberProp::Ident(p) => *self.on.entry((o.sym.to_string(), p.sym.to_string())).or_default() += 1,
            _ => _ = self.computed.insert(o.sym.to_string()),
        }
        m.prop.visit_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        // `console.log(f)` and `Object.keys(f)` show the properties.
        let shows = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(i) if matches!(&*i.sym, "console" | "Object" | "Reflect"))));
        if shows {
            self.computed.extend(c.args.iter().filter_map(|a| match super::strip(&a.expr) {
                ast::Expr::Ident(i) => Some(i.sym.to_string()),
                _ => None,
            }));
        }
        c.visit_children_with(self);
    }
    fn visit_callee(&mut self, c: &ast::Callee) {
        if !matches!(c, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(_))) {
            c.visit_children_with(self);
        }
    }
    fn visit_binding_ident(&mut self, _: &ast::BindingIdent) {}
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        f.function.visit_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.values.insert(i.sym.to_string());
    }
}

/// The properties by the names of the functions, and whether the file has types.
struct Rewrite(HashMap<String, BTreeSet<String>>, bool);

fn variable(f: &str, prop: &str) -> String {
    format!("{f}%{prop}")
}

impl Rewrite {
    fn of(&self, m: &ast::MemberExpr) -> Option<ast::Ident> {
        let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) else { return None };
        self.0.get(&*o.sym)?.contains(&*p.sym).then(|| ast::Ident::new_no_ctxt(variable(&o.sym, &p.sym).into(), m.span))
    }
}

impl Rewrite {
    /// `f%n = 0;`, the first store, as `let f%n = 0;`, which has a type.
    fn declare<'s>(&self, stmts: impl Iterator<Item = &'s mut ast::Stmt>) {
        let mut left: HashSet<String> = self.0.iter().flat_map(|(f, ps)| ps.iter().map(move |p| variable(f, p))).collect();
        for s in stmts {
            let ast::Stmt::Expr(ast::ExprStmt { expr, span }) = &*s else { continue };
            let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)), right, .. }) = &**expr else { continue };
            if left.remove(&*i.id.sym) {
                let d = ast::VarDeclarator { span: *span, name: ast::Pat::Ident(i.clone()), init: Some(right.clone()), definite: false };
                *s = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: *span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() })));
            }
        }
    }
}

impl VisitMut for Rewrite {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        if self.1 {
            return self.declare(stmts.iter_mut());
        }
        let mut decls = Vec::new();
        for i in stmts.iter().filter_map(declares) {
            for p in self.0.get(&*i.sym).into_iter().flatten() {
                let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(variable(&i.sym, p).into(), i.span).into());
                decls.push(ast::VarDeclarator { span: i.span, name, init: None, definite: false });
            }
        }
        let decl = |d: ast::VarDeclarator| ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: d.span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() })));
        stmts.splice(0..0, decls.into_iter().map(decl));
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Member(m) = e {
            if let Some(i) = self.of(m) {
                *e = ast::Expr::Ident(i);
                return;
            }
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_simple_assign_target(&mut self, t: &mut ast::SimpleAssignTarget) {
        if let ast::SimpleAssignTarget::Member(m) = t {
            if let Some(i) = self.of(m) {
                *t = ast::SimpleAssignTarget::Ident(i.into());
                return;
            }
        }
        t.visit_mut_children_with(self);
    }
}

/// Whether a property is stored in what the program calls or declares as a
/// function, or in what it gives to `Object.assign`.
pub(super) fn any(files: &[Vec<ast::Stmt>]) -> bool {
    /// What is called, and whether functions are stored as `x[k]`.
    #[derive(Default)]
    struct Called(HashSet<String>, bool);
    impl Visit for Called {
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                self.1 |= m.prop.is_computed() && matches!(super::strip(&a.right), ast::Expr::Arrow(_) | ast::Expr::Fn(_));
            }
            a.visit_children_with(self);
        }
        fn visit_callee(&mut self, c: &ast::Callee) {
            if let ast::Callee::Expr(f) = c {
                self.0.extend(last(f).map(str::to_string));
            }
            c.visit_children_with(self);
        }
    }
    let mut called = Called::default();
    files.iter().for_each(|f| f.visit_with(&mut called));
    let mut declared = Declared::default();
    files.iter().for_each(|f| f.visit_with(&mut declared));
    called.0.extend(declared.functions);
    // `Big = make(); new Big(1)`: a variable that holds a class.
    struct Made<'c>(&'c mut HashSet<String>, HashSet<String>);
    impl Visit for Made<'_> {
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            self.1.insert(c.ident.sym.to_string());
            c.class.visit_with(self);
        }
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if let (ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)), ast::Expr::Ident(c)) = (&a.left, super::strip(&a.right)) {
                if self.1.contains(&*c.sym) {
                    self.0.insert(i.id.sym.to_string());
                }
            }
            a.visit_children_with(self);
        }
        fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
            if let (ast::Pat::Ident(i), Some(ast::Expr::Ident(c))) = (&d.name, d.init.as_deref().map(super::strip)) {
                if self.1.contains(&*c.sym) {
                    self.0.insert(i.id.sym.to_string());
                }
            }
            d.visit_children_with(self);
        }
    }
    let mut made = Made(&mut called.0, HashSet::new());
    // The second time all classes are known.
    (0..2).for_each(|_| files.iter().for_each(|f| f.visit_with(&mut made)));
    /// `C[k] = v` for a class `C` stores in a function, too.
    #[derive(Default)]
    struct Classes(HashSet<String>);
    impl Visit for Classes {
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            self.0.insert(c.ident.sym.to_string());
            c.class.visit_with(self);
        }
    }
    let mut classes = Classes::default();
    files.iter().for_each(|f| f.visit_with(&mut classes));
    struct Stores<'f>(&'f Called, bool, &'f HashSet<String>);
    impl Stores<'_> {
        fn function(&self, e: &ast::Expr) -> bool {
            match last(e) {
                Some(n) => self.0 .0.contains(n),
                None => self.0 .1 && matches!(super::strip(e), ast::Expr::Member(m) if m.prop.is_computed()),
            }
        }
    }
    impl Visit for Stores<'_> {
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                let of_all = matches!(&m.prop, ast::MemberProp::Ident(p) if OF_ALL.contains(&&*p.sym));
                self.1 |= !of_all && self.function(&m.obj);
                // `f.prototype = C.prototype`
                self.1 |= matches!((&m.prop, &*m.obj), (ast::MemberProp::Ident(p), ast::Expr::Ident(i)) if &*p.sym == "prototype" && !self.2.contains(&*i.sym));
                // `f.toString = function () { ... }` of any variable.
                self.1 |= matches!((&m.prop, &*m.obj), (ast::MemberProp::Ident(p), ast::Expr::Ident(i)) if &*p.sym == "toString" && !self.2.contains(&*i.sym));
                self.1 |= m.prop.is_computed() && matches!(&*m.obj, ast::Expr::Ident(i) if self.2.contains(&*i.sym));
            }
            a.visit_children_with(self);
        }
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if let (true, Some(to)) = (super::is_member(&c.callee, "Object", "assign"), c.args.first()) {
                let to = super::strip(&to.expr);
                self.1 |= matches!(to, ast::Expr::Arrow(_) | ast::Expr::Fn(_)) || self.function(to);
            }
            if ["defineProperty", "defineProperties"].iter().any(|n| super::is_member(&c.callee, "Object", n) || super::is_member(&c.callee, "Reflect", n)) {
                let of_all = |a: &ast::ExprOrSpread| matches!(super::strip(&a.expr), ast::Expr::Lit(ast::Lit::Str(s)) if OF_ALL.contains(&&*s.value.to_string_lossy()) && !matches!(&*s.value.to_string_lossy(), "name" | "length"));
                // Those of classes are elsewhere.
                let to = c.args.first().map(|a| super::strip(&a.expr)).filter(|to| !matches!(to, ast::Expr::Ident(i) if self.2.contains(&*i.sym)));
                self.1 |= to.is_some_and(|to| self.function(to)) && !c.args.get(1).is_some_and(of_all);
                // Of any variable, as for `toString`, also by a name that is
                // only known later.
                let word = |a: &ast::ExprOrSpread| match super::strip(&a.expr) {
                    ast::Expr::Lit(ast::Lit::Str(s)) => matches!(&*s.value.to_string_lossy(), "name" | "length"),
                    k => matches!(k, ast::Expr::Ident(_)),
                };
                self.1 |= matches!(to, Some(ast::Expr::Ident(_))) && c.args.get(1).is_some_and(word);
                // `Object.defineProperty(C, "name", ...)` of a class.
                self.1 |= c.args.get(1).is_some_and(|a| matches!(super::strip(&a.expr), ast::Expr::Lit(ast::Lit::Str(s)) if s.value == *"name"));
            }
            c.visit_children_with(self);
        }
        // `Object[name](f, ...)` and the function itself as a value.
        fn visit_str(&mut self, s: &ast::Str) {
            self.1 |= s.value == *"defineProperty";
        }
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.1 |= &*i.sym == "$$Object_defineProperty";
        }
    }
    let mut stores = Stores(&called, false, &classes.0);
    files.iter().for_each(|f| f.visit_with(&mut stores));
    if stores.1 {
        return true;
    }
    let mut given = Given { functions: declared.times.keys().chain(&classes.0).cloned().collect(), ..Given::default() };
    given.functions.retain(|n| called.0.contains(n) || classes.0.contains(n));
    // The first time finds the functions.
    (0..2).for_each(|_| files.iter().for_each(|f| f.visit_with(&mut given)));
    given.stores
}

/// `inherits(B, A)` with `function inherits(c, p) { c.super_ = p; }`: a store
/// in a function that is given to another one.
#[derive(Default)]
struct Given {
    /// The names of functions and classes.
    functions: HashSet<String>,
    /// The places of the parameters that functions store in.
    into: HashMap<String, BTreeSet<usize>>,
    stores: bool,
}

/// The names that a function stores properties in.
#[derive(Default)]
struct Into(HashSet<String>);

impl Visit for Into {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            let of_all = matches!(&m.prop, ast::MemberProp::Ident(p) if OF_ALL.contains(&&*p.sym));
            if let (ast::Expr::Ident(i), false) = (&*m.obj, of_all) {
                self.0.insert(i.sym.to_string());
            }
        }
        a.visit_children_with(self);
    }
}

impl Given {
    fn function<'p>(&mut self, name: &str, params: impl Iterator<Item = &'p ast::Pat>, body: &impl VisitWith<Into>) {
        let mut into = Into::default();
        body.visit_with(&mut into);
        let places = params.enumerate().filter(|(_, p)| matches!(p, ast::Pat::Ident(i) if into.0.contains(&*i.id.sym))).map(|(at, _)| at);
        self.into.entry(name.to_string()).or_default().extend(places);
    }
    fn value(&mut self, name: &str, e: &ast::Expr) {
        match super::strip(e) {
            ast::Expr::Fn(f) => self.function(name, f.function.params.iter().map(|p| &p.pat), &f.function.body),
            ast::Expr::Arrow(f) => self.function(name, f.params.iter(), &f.body),
            _ => {}
        }
    }
}

impl Visit for Given {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.function(&f.ident.sym, f.function.params.iter().map(|p| &p.pat), &f.function.body);
        f.visit_children_with(self);
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(e)) = (&d.name, d.init.as_deref()) {
            self.value(&i.id.sym, e);
        }
        d.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. })) = &a.left {
            self.value(&p.sym, &a.right);
        }
        a.visit_children_with(self);
    }
    fn visit_key_value_prop(&mut self, p: &ast::KeyValueProp) {
        if let Some(name) = super::objects::prop_name(&p.key) {
            self.value(&name, &p.value);
        }
        p.visit_children_with(self);
    }
    fn visit_method_prop(&mut self, m: &ast::MethodProp) {
        if let Some(name) = super::objects::prop_name(&m.key) {
            self.function(&name, m.function.params.iter().map(|p| &p.pat), &m.function.body);
        }
        m.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            if let Some(places) = last(f).and_then(|n| self.into.get(n)) {
                let function = |a: &ast::ExprOrSpread| matches!(super::strip(&a.expr), ast::Expr::Ident(i) if self.functions.contains(&*i.sym));
                self.stores |= places.iter().filter_map(|&at| c.args.get(at)).any(function);
            }
        }
        c.visit_children_with(self);
    }
}

/// The `b` of `a.b`, or of `b`.
fn last(e: &ast::Expr) -> Option<&str> {
    match super::strip(e) {
        ast::Expr::Ident(i) => Some(&i.sym),
        ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => Some(&p.sym),
        _ => None,
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let mut uses = Uses::default();
    files.iter().for_each(|f| f.visit_with(&mut uses));
    if uses.stored.is_empty() {
        return;
    }
    let mut declared = Declared::default();
    files.iter().for_each(|f| f.visit_with(&mut declared));
    let all = apart(&uses, &declared);
    if !all.is_empty() {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Rewrite(all.clone(), false)));
    }
}

/// The same for a file of TypeScript, for functions that it does not export.
pub(super) fn typed(m: &mut ast::Module) {
    let (mut uses, mut declared) = (Uses::default(), Declared::default());
    m.visit_with(&mut uses);
    m.visit_with(&mut declared);
    let mut all = apart(&uses, &declared);
    // `f.n = 0;` stands next to `f`.
    struct Stores(HashSet<String>);
    impl Visit for Stores {
        fn visit_expr_stmt(&mut self, s: &ast::ExprStmt) {
            if let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), .. }) = &*s.expr {
                if let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                    self.0.insert(variable(&o.sym, &p.sym));
                }
            }
        }
        fn visit_expr(&mut self, _: &ast::Expr) {}
    }
    let mut stores = Stores(HashSet::new());
    m.visit_with(&mut stores);
    all.retain(|f, ps| ps.iter().all(|p| stores.0.contains(&variable(f, p))));
    // Another file may get the function as a value, and use its properties.
    let exports = |i: &ast::ModuleItem| i.as_module_decl().is_some_and(|d| !d.is_import() && !matches!(d, ast::ModuleDecl::ExportNamed(e) if e.specifiers.is_empty()));
    if m.body.iter().any(exports) {
        all.retain(|f, _| !uses.values.contains(f));
    }
    if !all.is_empty() {
        let mut rewrite = Rewrite(all, true);
        m.visit_mut_with(&mut rewrite);
        rewrite.declare(m.body.iter_mut().filter_map(|i| if let ast::ModuleItem::Stmt(s) = i { Some(s) } else { None }));
    }
    m.visit_mut_with(&mut Local);
}

/// `const f = () => v; f.set = (n) => { v = n; };` in a function, as
/// `const f = Object.assign(() => v, { set: (n) => { v = n; } })`.
struct Local;

/// A function that may be followed by `f.a = 1;`.
struct Candidate {
    name: String,
    /// Where it is among the statements.
    at: usize,
    /// The declaration that has become a `const`, until it has a property.
    from: Option<ast::FnDecl>,
}

impl VisitMut for Local {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        all.visit_mut_children_with(self);
        assigned(all);
        // A function that is called before its declaration can use one that is
        // declared further up, which must stay where it is then.
        let hoisted: Vec<ast::Stmt> = all.iter().filter(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Fn(_)))).cloned().collect();
        let mut out: Vec<ast::Stmt> = Vec::new();
        let mut open: Vec<Candidate> = Vec::new();
        for s in all.drain(..) {
            let to = open.iter().position(|c| store(&s, Some(&c.name)).is_some());
            if let Some(k) = to {
                let at = open[k].at;
                let next = at + 1 == out.len();
                let moves = open[k].from.is_none() && !used(&out[at + 1..], &open[k].name) && !used(&hoisted, &open[k].name);
                if next || moves {
                    let (name, value) = store(&s, Some(&open[k].name)).expect("just checked");
                    let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut out[at] else { unreachable!("it declares the function") };
                    let init = v.decls[0].init.as_mut().expect("the function");
                    if add(init, name, value, &open[k].name) {
                        if let ast::Pat::Ident(b) = &mut v.decls[0].name {
                            b.type_ann = None;
                        }
                        open[k].from = None;
                        if !next {
                            let s = out.remove(at);
                            out.push(s);
                            open.iter_mut().filter(|c| c.at > at).for_each(|c| c.at -= 1);
                            open[k].at = out.len() - 1;
                        }
                        continue;
                    }
                }
            }
            // Those that it uses have no more, and those that were declared
            // stand just before.
            let one = [s];
            open.retain(|c| {
                let done = c.from.is_some() || used(&one, &c.name);
                if let (true, Some(d)) = (done, &c.from) {
                    out[c.at] = ast::Stmt::Decl(ast::Decl::Fn(d.clone()));
                }
                !done
            });
            let [s] = one;
            // `function f() {}` just before `f.a = 1;` as a `const`.
            let mut from = None;
            let s = match s {
                ast::Stmt::Decl(ast::Decl::Fn(d)) if !d.declare && !used(&out, &d.ident.sym) => {
                    let init = Box::new(ast::Expr::Fn(ast::FnExpr { ident: None, function: d.function.clone() }));
                    from = Some(d.clone());
                    let decl = ast::VarDeclarator { span: d.ident.span, name: ast::Pat::Ident(d.ident.clone().into()), init: Some(init), definite: false };
                    ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: d.ident.span, kind: ast::VarDeclKind::Const, decls: vec![decl], ..Default::default() })))
                }
                s => s,
            };
            if let ast::Stmt::Decl(ast::Decl::Var(v)) = &s {
                if let (ast::VarDeclKind::Const, [ast::VarDeclarator { name: ast::Pat::Ident(b), init: Some(e), .. }]) = (v.kind, &v.decls[..]) {
                    let any = |t: &ast::TsTypeAnn| matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword);
                    if b.type_ann.as_deref().is_none_or(any) && matches!(super::strip(e), ast::Expr::Arrow(_) | ast::Expr::Fn(_)) {
                        open.push(Candidate { name: b.id.sym.to_string(), at: out.len(), from });
                    }
                }
            }
            out.push(s);
        }
        for c in open {
            if let Some(d) = c.from {
                out[c.at] = ast::Stmt::Decl(ast::Decl::Fn(d));
            }
        }
        *all = out.into_iter().flat_map(own_used).collect();
    }
}

/// `const f = Object.assign(() => f.make(), { make: () => 1 })`, whose `f` is
/// not there yet where its type is looked for, as `const f%make = () => 1;`
/// and an `f` of that.
fn own_used(mut s: ast::Stmt) -> Vec<ast::Stmt> {
    /// `f.p` inside of functions, for these `p`; whether `f` has another use.
    struct Own<'f>(&'f str, Vec<String>, bool);
    impl VisitMut for Own<'_> {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), span }) = e {
                if matches!(&**obj, ast::Expr::Ident(i) if &*i.sym == self.0) && self.1.iter().any(|n| **n == *p.sym) {
                    *e = ast::Expr::Ident(ast::Ident::new_no_ctxt(variable(self.0, &p.sym).into(), *span));
                    return;
                }
            }
            e.visit_mut_children_with(self);
        }
        fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
            self.2 |= &*i.sym == self.0;
        }
    }
    let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut s else { return vec![s] };
    let [ast::VarDeclarator { name: ast::Pat::Ident(b), init: Some(init), .. }] = &mut v.decls[..] else { return vec![s] };
    let f = b.id.sym.to_string();
    let ast::Expr::Call(c) = &**init else { return vec![s] };
    let [ast::ExprOrSpread { expr: own, .. }, ast::ExprOrSpread { expr: props, .. }] = &c.args[..] else { return vec![s] };
    let ast::Expr::Object(o) = &**props else { return vec![s] };
    let itself = ast::Stmt::Expr(ast::ExprStmt { span: c.span, expr: init.clone() });
    if !super::is_member(&c.callee, "Object", "assign") || !used(&[itself], &f) {
        return vec![s];
    }
    let made = |p: &ast::PropOrSpread| {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(k), value }) = &**p else { return None };
        matches!(super::strip(value), ast::Expr::Arrow(_)).then(|| (k.clone(), value.clone()))
    };
    let functions: Vec<_> = o.props.iter().filter_map(made).collect();
    let (mut own, mut o) = (own.clone(), o.clone());
    let mut uses = Own(&f, functions.iter().map(|p| p.0.sym.to_string()).collect(), false);
    own.visit_mut_with(&mut uses);
    o.visit_mut_with(&mut uses);
    if uses.2 {
        return vec![s];
    }
    let mut out = Vec::new();
    for p in &mut o.props {
        let Some((k, value)) = made(p) else { continue };
        let ast::PropOrSpread::Prop(p) = p else { continue };
        let ast::Prop::KeyValue(p) = &mut **p else { continue };
        let id = ast::Ident::new_no_ctxt(variable(&f, &k.sym).into(), k.span);
        p.value = Box::new(ast::Expr::Ident(id.clone()));
        let decl = ast::VarDeclarator { span: k.span, name: ast::Pat::Ident(id.into()), init: Some(value), definite: false };
        out.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: k.span, kind: ast::VarDeclKind::Const, decls: vec![decl], ..Default::default() }))));
    }
    if let ast::Expr::Call(c) = &mut **init {
        c.args[0].expr = own;
        *c.args[1].expr = ast::Expr::Object(o);
    }
    out.push(s);
    out
}

/// `Object.assign(f, p); return f as T;` of a function `f` that `all` declare
/// as `return Object.assign(f, p) as T;`.
fn assigned(all: &mut Vec<ast::Stmt>) {
    let [.., ast::Stmt::Expr(e), ast::Stmt::Return(ast::ReturnStmt { arg: Some(r), .. })] = &all[..] else { return };
    let ast::Expr::Call(c) = &*e.expr else { return };
    let (true, Some(ast::ExprOrSpread { spread: None, expr })) = (super::is_member(&c.callee, "Object", "assign"), c.args.first()) else { return };
    let ast::Expr::Ident(f) = &**expr else { return };
    let given = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Ident(i) if i.sym == f.sym);
    let fits = given(r) || matches!(super::strip(r), ast::Expr::TsAs(a) if given(&a.expr));
    if !fits || !all.iter().any(|s| declares(s).is_some_and(|i| i.sym == f.sym)) {
        return;
    }
    let call = e.expr.clone();
    all.remove(all.len() - 2);
    let Some(ast::Stmt::Return(ast::ReturnStmt { arg: Some(r), .. })) = all.last_mut() else { unreachable!("just checked") };
    let mut plain = super::strip(r).clone();
    match &mut plain {
        ast::Expr::TsAs(a) => a.expr = call,
        e => *e = *call,
    }
    **r = plain;
}

/// Whether `stmts` name `f`.
fn used(stmts: &[ast::Stmt], f: &str) -> bool {
    struct Named<'f>(&'f str, bool);
    impl Visit for Named<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.1 |= &*i.sym == self.0;
        }
    }
    let mut named = Named(f, false);
    stmts.visit_with(&mut named);
    named.1
}

/// The name and the value in `f.name = value;`.
fn store(s: &ast::Stmt, f: Option<&str>) -> Option<(ast::IdentName, Box<ast::Expr>)> {
    let ast::Stmt::Expr(ast::ExprStmt { expr, .. }) = s else { return None };
    let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), right, .. }) = &**expr else { return None };
    let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) else { return None };
    (Some(&*o.sym) == f && !OF_ALL.contains(&&*p.sym)).then(|| (p.clone(), right.clone()))
}

/// Adds a property to `Object.assign(function, { .. })`, unless its value uses
/// the function before it is there.
fn add(init: &mut Box<ast::Expr>, name: ast::IdentName, value: Box<ast::Expr>, f: &str) -> bool {
    struct Uses<'f>(&'f str, bool);
    impl Visit for Uses<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.1 |= &*i.sym == self.0;
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    }
    let mut uses = Uses(f, false);
    value.visit_with(&mut uses);
    if uses.1 {
        return false;
    }
    let span = name.span;
    let prop = ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(name), value })));
    if let ast::Expr::Call(c) = &mut **init {
        let ast::Expr::Object(o) = &mut *c.args[1].expr else { unreachable!("as made below") };
        o.props.push(prop);
        return true;
    }
    let object = ast::Expr::Object(ast::ObjectLit { span, props: vec![prop] });
    let assign = ast::MemberExpr { span, obj: Box::new(super::records::ident("Object", span)), prop: ast::MemberProp::Ident(ast::IdentName::new("assign".into(), span)) };
    let args = vec![super::records::arg((**init).clone()), super::records::arg(object)];
    *init = Box::new(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(assign))), args, ..Default::default() }));
    true
}

/// Whether TypeScript can have functions with fields of their own as values.
pub(super) struct WithFields(pub(super) bool);

impl Visit for WithFields {
    fn visit_ts_call_signature_decl(&mut self, _: &ast::TsCallSignatureDecl) {
        self.0 = true;
    }
    fn visit_ts_method_signature(&mut self, m: &ast::TsMethodSignature) {
        // A generic function (`generic_members.rs`).
        self.0 |= matches!(&*m.key, ast::Expr::Ident(k) if &*k.sym == super::objects::CALL);
        m.visit_children_with(self);
    }
    fn visit_ts_intersection_type(&mut self, t: &ast::TsIntersectionType) {
        self.0 |= t.types.iter().any(|t| matches!(super::strip_ts(t), ast::TsType::TsFnOrConstructorType(_)));
        t.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.0 |= super::is_member(&c.callee, "Object", "assign") && !matches!(c.args.first().map(|a| super::strip(&a.expr)), Some(ast::Expr::Object(_)));
        c.visit_children_with(self);
    }
}

/// The functions whose properties can be variables.
fn apart(uses: &Uses, declared: &Declared) -> HashMap<String, BTreeSet<String>> {
    let fits = |f: &String, props: &BTreeSet<String>| {
        let only = |p: &String| uses.names.get(p) == uses.on.get(&(f.clone(), p.clone()));
        declared.functions.contains(f)
            && declared.times.get(f) == Some(&1)
            && !uses.computed.contains(f)
            && !uses.with_this.contains(f)
            && !props.iter().any(|p| OF_ALL.contains(&p.as_str()))
            && (!uses.values.contains(f) || props.iter().all(only))
    };
    uses.stored.iter().filter(|(f, p)| fits(f, p)).map(|(f, p)| (f.clone(), p.clone())).collect()
}

/// Whether a TypeScript program may give a function properties as an `any`:
/// `function f(h: any) { h.size = 1; }`.
pub(super) fn given_as_any(body: &[ast::ModuleItem]) -> bool {
    #[derive(Default)]
    struct Given {
        any: HashSet<String>,
        stored: HashSet<String>,
    }
    impl Given {
        fn stores(&mut self, e: &ast::Expr) {
            self.stored.extend(super::strip(e).as_ident().map(|i| i.sym.to_string()));
        }
    }
    impl Visit for Given {
        fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
            let any = |t: &ast::TsTypeAnn| matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword);
            if b.type_ann.as_deref().is_some_and(any) {
                self.any.insert(b.id.sym.to_string());
            }
            b.visit_children_with(self);
        }
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                self.stores(&m.obj);
            }
            a.visit_children_with(self);
        }
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            if let (true, Some(to)) = (super::is_member(&c.callee, "Object", "assign"), c.args.first()) {
                self.stores(&to.expr);
            }
            c.visit_children_with(self);
        }
    }
    let mut given = Given::default();
    body.iter().for_each(|i| i.visit_with(&mut given));
    given.any.iter().any(|n| given.stored.contains(n))
}
