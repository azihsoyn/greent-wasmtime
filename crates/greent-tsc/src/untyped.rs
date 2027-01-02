//! Files of JavaScript: writes the types that the source leaves out, before
//! anything else looks at it.
//!
//! `infer.rs` finds what parameters, results, variables and fields can hold;
//! a class gets a field for each `this.x = ...` in it. One that holds values
//! of a single type gets that type, and the others are `any`. The parameters
//! of a function that a library calls are left to the call, which may say
//! what they are.

use std::collections::{HashMap, HashSet};

use super::infer::{self, at, member_name, Infer, Names, Set, Vars, BOOL, NULL, NUM, STR, UNDEF};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// Whether the file is JavaScript.
pub(super) fn is_javascript(name: &str) -> bool {
    [".js", ".mjs", ".cjs"].iter().any(|e| name.ends_with(e))
}

/// Whether the constructor of a class has `this.name = ...`, or the class a
/// field `name`.
pub(super) fn stores(c: &ast::Class, name: &str) -> bool {
    struct Stores<'n>(&'n str, bool);
    impl Visit for Stores<'_> {
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                self.1 |= matches!(&*m.obj, ast::Expr::This(_)) && member_prop(m) == self.0;
            }
            a.visit_children_with(self);
        }
    }
    let mut found = Stores(name, false);
    for m in &c.body {
        match m {
            ast::ClassMember::Constructor(k) => k.body.visit_with(&mut found),
            ast::ClassMember::ClassProp(p) => found.1 |= !p.is_static && member_name(&p.key).as_deref() == Some(name),
            _ => {}
        }
    }
    found.1
}

/// The names in `delete x.name`.
pub(super) fn deleted(files: &[Vec<ast::Stmt>]) -> HashSet<String> {
    #[derive(Default)]
    struct Deleted(HashSet<String>);
    impl Visit for Deleted {
        fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
            if let (ast::UnaryOp::Delete, ast::Expr::Member(m)) = (u.op, super::strip(&u.arg)) {
                if let ast::MemberProp::Ident(p) = &m.prop {
                    self.0.insert(p.sym.to_string());
                }
            }
            u.visit_children_with(self);
        }
    }
    let mut found = Deleted::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

/// `P` in `Object.create(P.prototype)`.
fn created_by(c: &ast::CallExpr) -> Option<String> {
    let a = c.args.first().filter(|_| super::is_member(&c.callee, "Object", "create"))?;
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(&a.expr) else { return None };
    obj.as_ident().filter(|_| &*p.sym == "prototype").map(|i| i.sym.to_string())
}

/// All of these: no constructor stores the fields of
/// such an instance.
pub(super) fn created(files: &[Vec<ast::Stmt>]) -> HashSet<String> {
    #[derive(Default)]
    struct Created(HashSet<String>);
    impl Visit for Created {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            self.0.extend(created_by(c));
            c.visit_children_with(self);
        }
    }
    let mut found = Created::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found.0
}

/// What is stored in instances of classes from outside, as in
/// `const p = new P(); p.x = 1`, by the names of the classes.
fn on_instances(files: &[Vec<ast::Stmt>]) -> HashMap<String, Vec<String>> {
    #[derive(Default)]
    struct Instances {
        held: HashMap<String, HashSet<String>>,
        stored: Vec<(String, String)>,
    }
    fn made(e: &ast::Expr) -> Option<String> {
        match e {
            ast::Expr::New(n) => n.callee.as_ident().map(|i| i.sym.to_string()),
            ast::Expr::Call(c) => created_by(c),
            _ => None,
        }
    }
    impl Visit for Instances {
        fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
            if let (ast::Pat::Ident(i), Some(c)) = (&d.name, d.init.as_deref().and_then(made)) {
                self.held.entry(i.id.sym.to_string()).or_default().insert(c);
            }
            d.visit_children_with(self);
        }
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                if let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                    self.stored.push((o.sym.to_string(), p.sym.to_string()));
                }
            }
            a.visit_children_with(self);
        }
    }
    let mut found = Instances::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for (of, x) in found.stored {
        for c in found.held.get(&of).into_iter().flatten() {
            let names = out.entry(c.clone()).or_default();
            if !names.contains(&x) {
                names.push(x.clone());
            }
        }
    }
    out
}

/// The names that a constructor stores in `this` whatever happens.
fn surely(c: &ast::Class) -> HashSet<String> {
    #[derive(Default)]
    struct Sure(Stored, bool);
    impl Visit for Sure {
        fn visit_stmt(&mut self, s: &ast::Stmt) {
            if !self.1 {
                s.visit_children_with(self);
                self.1 = super::makers::ends(s);
            }
        }
        fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
            if a.op == ast::AssignOp::Assign {
                self.0.visit_assign_expr(a);
            }
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
        fn visit_class(&mut self, _: &ast::Class) {}
        fn visit_if_stmt(&mut self, _: &ast::IfStmt) {}
        fn visit_switch_stmt(&mut self, _: &ast::SwitchStmt) {}
        fn visit_for_stmt(&mut self, _: &ast::ForStmt) {}
        fn visit_for_of_stmt(&mut self, _: &ast::ForOfStmt) {}
        fn visit_for_in_stmt(&mut self, _: &ast::ForInStmt) {}
        fn visit_while_stmt(&mut self, _: &ast::WhileStmt) {}
        fn visit_cond_expr(&mut self, _: &ast::CondExpr) {}
        fn visit_bin_expr(&mut self, _: &ast::BinExpr) {}
        fn visit_try_stmt(&mut self, t: &ast::TryStmt) {
            if t.handler.is_none() {
                t.block.visit_with(self);
            }
            t.finalizer.visit_with(self);
        }
    }
    let mut sure = Sure::default();
    for m in &c.body {
        if let ast::ClassMember::Constructor(k) = m {
            k.body.visit_with(&mut sure);
        }
    }
    sure.0 .0.into_iter().collect()
}

/// The names that the files store in errors that they made or caught, as in
/// `const e = new Error("x"); e.code = 1`: every error gets such a field.
pub(super) fn on_errors(files: &[Vec<ast::Stmt>]) -> Vec<String> {
    let found = errors(files);
    let names = found.stored.into_iter().filter(|(of, x)| found.held.contains(of) && !OF_ERRORS.contains(&&**x));
    names.map(|(_, x)| x).collect::<std::collections::BTreeSet<_>>().into_iter().collect()
}

/// What errors have.
pub(super) const OF_ERRORS: [&str; 5] = ["constructor", "name", "message", "stack", "cause"];

/// Whether the files make or catch errors that a variable holds.
fn held_errors(files: &[Vec<ast::Stmt>]) -> bool {
    !errors(files).held.is_empty()
}

/// The variables that hold errors, and what is stored in which variable.
#[derive(Default)]
struct Errors {
    held: HashSet<String>,
    stored: Vec<(String, String)>,
}

/// `new Error(...)`, or that of a class with such a name.
fn makes_error(e: &ast::Expr) -> bool {
    let f = match e {
        // `Object.create(TypeError.prototype)`
        ast::Expr::Call(c) if super::is_member(&c.callee, "Object", "create") => match c.args.first().map(|a| super::strip(&a.expr)) {
            Some(ast::Expr::Member(m)) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") => &m.obj,
            _ => return false,
        },
        ast::Expr::New(n) => &n.callee,
        ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) => f,
        _ => return false,
    };
    matches!(&**f, ast::Expr::Ident(i) if i.sym.ends_with("Error"))
}

impl Visit for Errors {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(true)) = (&d.name, d.init.as_deref().map(makes_error)) {
            self.held.insert(i.id.sym.to_string());
        }
        d.visit_children_with(self);
    }
    // The parameter in what `compiled::error_with` makes.
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        if i.id.sym.starts_with("%error") {
            self.held.insert(i.id.sym.to_string());
        }
    }
    fn visit_catch_clause(&mut self, c: &ast::CatchClause) {
        if let Some(ast::Pat::Ident(i)) = &c.param {
            self.held.insert(i.id.sym.to_string());
        }
        c.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ([x, k, _], true) = (&c.args[..], super::is_member(&c.callee, "Object", "defineProperty")) {
            if let (ast::Expr::Ident(o), ast::Expr::Lit(ast::Lit::Str(k))) = (&*x.expr, &*k.expr) {
                let k = k.value.to_string_lossy().into_owned();
                if ast::Ident::verify_symbol(&k).is_ok() {
                    self.stored.push((o.sym.to_string(), k));
                }
            }
        }
        c.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if makes_error(&a.right) => _ = self.held.insert(i.id.sym.to_string()),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => {
                if let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                    self.stored.push((o.sym.to_string(), p.sym.to_string()));
                }
            }
            _ => {}
        }
        a.visit_children_with(self);
    }
}

fn errors(files: &[Vec<ast::Stmt>]) -> Errors {
    let mut found = Errors::default();
    files.iter().for_each(|f| f.visit_with(&mut found));
    found
}

/// Takes the fields `names` out of the classes of errors in `body`, which have
/// them from `Error`. A class that says more about one keeps it, so `Error`
/// does not get it.
pub(super) fn from_error(body: &mut [ast::ModuleItem], names: &mut Vec<String>) {
    let class = |i: &ast::ModuleItem| if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i { Some(c.clone()) } else { None };
    let parent = |c: &ast::ClassDecl| if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() { Some(p.sym.to_string()) } else { None };
    let parents: HashMap<String, String> = body.iter().filter_map(class).filter_map(|c| Some((c.ident.sym.to_string(), parent(&c)?))).collect();
    let is_error = |name: &str| {
        let (mut at, mut far) = (name, 0);
        while let Some(p) = parents.get(at).filter(|_| far < 1000) {
            (at, far) = (p, far + 1);
        }
        far > 0 && at.ends_with("Error")
    };
    for c in body.iter().filter_map(class).filter(|c| is_error(&c.ident.sym)) {
        for m in &c.class.body {
            let taken = match m {
                ast::ClassMember::ClassProp(p) if !p.is_static && p.value.is_some() => member_name(&p.key),
                ast::ClassMember::Method(m) if !m.is_static => member_name(&m.key).map(|n| n.trim_start_matches("get.").trim_start_matches("set.").to_string()),
                _ => None,
            };
            names.retain(|n| Some(n) != taken.as_ref());
        }
    }
    for i in body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        if is_error(&c.ident.sym) {
            c.class.body.retain(|m| !matches!(m, ast::ClassMember::ClassProp(p) if !p.is_static && member_name(&p.key).is_some_and(|n| names.contains(&n))));
        }
    }
}

/// `this` outside functions and classes: the exports of a CommonJS module, of
/// which no property can be used here yet, or `undefined`.
pub(super) struct TopThis(pub(super) bool);

impl VisitMut for TopThis {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::This(t) if self.0 => *e = ast::Expr::Object(ast::ObjectLit { span: t.span, props: Vec::new() }),
            ast::Expr::This(t) => *e = ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), t.span)),
            ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::This(_)) => m.prop.visit_mut_with(self),
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// What is found while types are added.
pub(super) struct Added {
    /// Where the functions start that take a `this`.
    pub(super) taken: HashSet<u32>,
    /// Whether functions get a `this` where the program calls them.
    pub(super) gives_this: bool,
    /// Whether the names of methods can be computed.
    pub(super) by_name: bool,
    /// Whether these can be methods of arrays, strings and numbers.
    pub(super) on_values: bool,
    /// Whether the program needs `reflect.ts`.
    pub(super) reflects: bool,
    /// Whether functions that are values get properties.
    pub(super) in_functions: bool,
    /// Names that are stored in what can be an error.
    pub(super) on_errors: Vec<String>,
    /// New functions, with the names that they show.
    pub(super) names: Vec<(String, String)>,
}

/// Adds the types to the statements of all files of JavaScript. For
/// `outside`, see `infer`.
pub(super) fn add_types(files: &mut [Vec<ast::Stmt>], outside: Option<&HashSet<String>>, of_node: &super::own_methods::OfNode, prototypes: &mut dyn FnMut(&mut [Vec<ast::Stmt>])) -> Added {
    // A program can have methods with these names.
    let mut own = Own(HashSet::new());
    files.iter().for_each(|f| f.visit_with(&mut own));
    // Also those of Node's classes, such as `domain.bind(f)`.
    own.0.extend(["call", "apply", "bind"].into_iter().filter(|n| of_node.shapes.values().any(|c| c.0.contains_key(*n))).map(String::from));
    let mut extended = Extended(HashSet::new());
    super::base::once(files);
    super::asked_patterns::rewrite(files);
    super::replaced_statics::rewrite(files);
    super::known::first_of_two(files);
    super::open_functions::mark(files);
    super::arguments::rewrite(files);
    super::apply_lists::rewrite(files);
    super::error_options::rewrite(files);
    super::assigns::rewrite(files);
    super::prototypes::quoted(files);
    super::prototypes::like_arrays(files);
    super::grown::puts(files);
    super::by_name::rewrite(files, &super::undeclared::declared(files));
    super::prototypes::classes_of_all(files);
    super::js_statics::with_this(files);
    super::same_methods::rewrite(files);
    super::overrides::rewrite(files);
    super::rest_overrides::of_node(files, &of_node.shapes);
    let mut new_fields: Vec<_> = super::protos::forwarded(files).into_iter().collect();
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut super::prototypes::OnThis::default()));
    super::own_methods::rewrite(files, of_node);
    super::generator_methods::rewrite(files);
    super::makers::rewrite(files);
    super::lists::rewrite(files);
    super::grown::left(files);
    prototypes(files);
    super::open_functions::creates(files);
    let reflects = super::reflect::rewrite(files, super::set_protos::any(files) || super::open_functions::any(files) || super::builtin_protos::read(files));
    super::set_protos::instances(files);
    super::late_accessors::rewrite(files);
    super::bases::method_values(files);
    super::mixins::forward(files);
    super::templates::keep_raw(files);
    super::class_values::statics(files);
    super::function_props::rewrite(files);
    let in_functions = super::function_props::any(files);
    let names = super::class_values::methods(files);
    files.iter().for_each(|f| f.visit_with(&mut extended));
    let mut plainer = Plainer { declared: super::undeclared::declared(files), own: own.0, extended: extended.0, bare: HashSet::new(), this: super::this::take(files) };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut plainer));
    let mut by_name = HashSet::new();
    let mut unowned = std::collections::BTreeSet::new();
    let infer = loop {
        let mut i = infer::infer(files, outside, &plainer.bare, &by_name, &new_fields);
        if i.stored_by_name.is_subset(&by_name) && i.onto.iter().all(|n| new_fields.contains(n)) {
            // Their methods are functions like others now.
            if plainer.this.literals(files, &i.growing()) {
                continue;
            }
            break i;
        }
        unowned.append(&mut i.unowned);
        let onto = std::mem::take(&mut i.onto);
        i.add_onto(&mut new_fields, onto);
        by_name.extend(i.stored_by_name);
    };
    unowned.extend(infer.unowned.iter().cloned());
    let on_errors = if held_errors(files) { unowned.into_iter().filter(|x| ast::Ident::verify_symbol(x).is_ok() && !OF_ERRORS.contains(&&**x)).collect() } else { Vec::new() };
    let top = files.iter().flatten().filter_map(|s| match s {
        ast::Stmt::Decl(ast::Decl::Class(c)) => Some(c.ident.sym.to_string()),
        _ => None,
    });
    let mut top: HashSet<String> = top.collect();
    top.extend(infer.shapes().iter().map(|s| s.1.to_string()));
    let mut classes = Classes::default();
    files.iter().for_each(|f| f.visit_with(&mut classes));
    let line = classes.0.iter().filter_map(|(c, k)| Some((c.clone(), k.0.clone()?))).collect();
    let grown = super::grown::grown(files, &by_name);
    for f in files.iter() {
        f.visit_with(&mut Sooner { grown: &grown, classes: &mut classes.0 });
    }
    // `length` of a list is no field of its class.
    classes.0.insert(super::lists::LIST.into(), (None, HashSet::from(["length".to_string()]), Vec::new()));
    let mut onto = on_instances(files);
    for (class, x) in new_fields {
        let names = onto.entry(class).or_default();
        if !names.contains(&x) {
            names.push(x);
        }
    }
    onto.retain(|c, _| !grown.all.contains(c));
    let mut types = Types { infer, top, classes: classes.0, onto, deleted: deleted(files), created: created(files), grown };
    let shapes = types.shapes();
    for f in files.iter_mut() {
        types.vars(&[], f);
        f.visit_mut_with(&mut types);
        f.visit_mut_with(&mut Parents(&line));
    }
    super::grown_literals::rewrite(files);
    if super::base::on() {
        let declared = super::undeclared::declared(files);
        let mut made = super::made_lists::Made { array: !declared.contains("Array"), object: !declared.contains("Object") };
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut made));
    }
    if let Some(f) = files.first_mut() {
        f.extend(shapes);
    }
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Later(false)));
    if !super::undeclared::declared(files).contains("Object") {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut ObjectProto));
    }
    Added { gives_this: plainer.this.any(), taken: plainer.this.at, by_name: types.infer.by_name, on_values: types.infer.on_values, reflects, in_functions: in_functions || types.infer.in_functions, on_errors, names }
}

/// `Object.prototype` where nothing else knew what to do with it.
struct ObjectProto;

impl VisitMut for ObjectProto {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if matches!(e, ast::Expr::Member(m) if member_prop(m) == "prototype" && matches!(&*m.obj, ast::Expr::Ident(i) if &*i.sym == "Object")) {
            *e = super::this::call("__objectProto", Vec::new(), e.span());
        }
    }
}

/// Variables of functions that functions use before the variable has its
/// value: `const o = { f() { return o; } }` as `let o: any; o = { ... };`. An
/// arrow function that uses `this`, and that functions above it call, gets
/// its variable at the start of the block.
struct Later(bool);

/// Whether a function in `s` uses the variable `name`.
fn used_inside(s: &ast::Stmt, name: &str) -> bool {
    struct Inside<'n>(&'n str, bool);
    impl Visit for Inside<'_> {
        fn visit_function(&mut self, f: &ast::Function) {
            self.1 = self.1 || super::desugar::uses(f, self.0);
        }
        fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
            self.1 = self.1 || super::desugar::uses(f, self.0);
        }
    }
    let mut inside = Inside(name, false);
    s.visit_with(&mut inside);
    inside.1
}

impl Later {
    fn list(stmts: &mut Vec<ast::Stmt>) {
        let one = |d: ast::VarDeclarator, kind: ast::VarDeclKind| ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: d.span, kind, decls: vec![d], ..Default::default() })));
        let mut first = Vec::new();
        let mut out: Vec<ast::Stmt> = Vec::with_capacity(stmts.len());
        for s in stmts.drain(..) {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else {
                out.push(s);
                continue;
            };
            let late = |d: &ast::VarDeclarator| {
                let (ast::Pat::Ident(i), Some(init)) = (&d.name, d.init.as_deref()) else { return None };
                let name = i.id.sym.to_string();
                match super::strip(init) {
                    ast::Expr::Arrow(a) => {
                        let mut this = super::objects::ThisUsed::default();
                        a.visit_with(&mut this);
                        (this.0 && out.iter().any(|s| super::desugar::uses(s, &name))).then_some(true)
                    }
                    ast::Expr::Fn(_) => None,
                    init if super::calls_later(init, &name) => Some(false),
                    _ => out.iter().any(|s| used_inside(s, &name)).then_some(true),
                }
            };
            let found: Vec<Option<bool>> = v.decls.iter().map(late).collect();
            let var = v.kind == ast::VarDeclKind::Var;
            if found.iter().all(|f| f.is_none() || var && *f == Some(true)) {
                out.push(ast::Stmt::Decl(ast::Decl::Var(v)));
                continue;
            }
            for (mut d, found) in v.decls.into_iter().zip(found) {
                let Some(early) = found.filter(|early| !var || !early) else {
                    out.push(one(d, v.kind));
                    continue;
                };
                let ast::Pat::Ident(i) = &mut d.name else { unreachable!("it has a name") };
                i.type_ann = any(d.span);
                let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i.id.clone().into()));
                let right = d.init.take().expect("it has a value");
                let span = d.span;
                let set = Box::new(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right }));
                if early { &mut first } else { &mut out }.push(one(d, if var { v.kind } else { ast::VarDeclKind::Let }));
                out.push(ast::Stmt::Expr(ast::ExprStmt { span, expr: set }));
            }
        }
        *stmts = first;
        stmts.extend(out);
    }
}

impl VisitMut for Later {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let inside = self.0;
        self.0 = true;
        stmts.visit_mut_children_with(self);
        self.0 = inside;
        if inside {
            Self::list(stmts);
        }
    }
}

/// The names of the `var`s of `stmts`, a file of JavaScript, which are at its
/// top level wherever they are written.
pub(super) fn var_names(stmts: &[ast::Stmt], names: &mut HashSet<String>) {
    let mut found = Names::default();
    let mut vars = Vars::default();
    stmts.visit_with(&mut vars);
    vars.found.iter().for_each(|(p, _)| p.visit_with(&mut found));
    names.extend(found.0.iter().map(|i| i.sym.to_string()));
}

fn keyword(kind: ast::TsKeywordTypeKind, span: Span) -> Box<ast::TsType> {
    Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind }))
}

fn ann(kind: ast::TsKeywordTypeKind, span: Span) -> Option<Box<ast::TsTypeAnn>> {
    Some(Box::new(ast::TsTypeAnn { span, type_ann: keyword(kind, span) }))
}

fn any(span: Span) -> Option<Box<ast::TsTypeAnn>> {
    ann(ast::TsKeywordTypeKind::TsAnyKeyword, span)
}

/// `any` for the type parameters that `name` needs.
fn anys(name: &str, span: Span) -> Box<ast::TsTypeParamInstantiation> {
    let n = if matches!(name, "Map" | "WeakMap") { 2 } else { 1 };
    let params = (0..n).map(|_| keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span)).collect();
    Box::new(ast::TsTypeParamInstantiation { span, params })
}

fn named(name: &str, span: Span) -> Box<ast::TsType> {
    let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(name.into(), span));
    Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params: None }))
}

/// `t`, or null or undefined if `s` can be.
fn or_nothing(s: &Set, t: Box<ast::TsType>, span: Span) -> Box<ast::TsType> {
    use ast::TsKeywordTypeKind as K;
    let mut types = vec![t];
    types.extend((s.bits & NULL != 0).then(|| keyword(K::TsNullKeyword, span)));
    types.extend((s.bits & UNDEF != 0).then(|| keyword(K::TsUndefinedKeyword, span)));
    if types.len() == 1 {
        return types.remove(0);
    }
    Box::new(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types })))
}

/// `undefined`, as the table of an object that has got none yet.
pub(super) fn no_table(span: Span) -> ast::Expr {
    let type_ann = or_nothing(&Set { bits: UNDEF, ..Set::default() }, dictionary(span), span);
    let nothing = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span)));
    ast::Expr::TsAs(ast::TsAsExpr { span, expr: nothing, type_ann })
}

/// `{ [k: string]: any }`.
fn dictionary(span: Span) -> Box<ast::TsType> {
    let k = ast::BindingIdent { id: ast::Ident::new_no_ctxt("k".into(), span), type_ann: ann(ast::TsKeywordTypeKind::TsStringKeyword, span) };
    let index = ast::TsIndexSignature { span, params: vec![ast::TsFnParam::Ident(k)], type_ann: any(span), readonly: false, is_static: false };
    Box::new(ast::TsType::TsTypeLit(ast::TsTypeLit { span, members: vec![ast::TsTypeElement::TsIndexSignature(index)] }))
}

pub(super) fn as_dictionary(e: ast::Expr, span: Span) -> ast::Expr {
    ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(e), type_ann: dictionary(span) })) })
}

fn generic(name: &str, span: Span) -> Box<ast::TsType> {
    let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(name.into(), span));
    Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params: Some(anys(name, span)) }))
}

fn any_array(span: Span) -> Option<Box<ast::TsTypeAnn>> {
    let elem_type = keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span);
    Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type })) }))
}

/// What each class has and stores: its parent, the names of its members, and
/// the names in `this.x = ...`, in order.
#[derive(Default)]
struct Classes(HashMap<String, (Option<String>, HashSet<String>, Vec<String>)>);

impl Classes {
    /// Whether class `name` extends `parent`, perhaps through others.
    fn extends(&self, name: &str, parent: &str) -> bool {
        let mut at = name;
        for _ in 0..=self.0.len() {
            match self.0.get(at).and_then(|c| c.0.as_deref()) {
                Some(p) if p == parent => return true,
                Some(p) => at = p,
                None => return false,
            }
        }
        false
    }

    /// Whether a class that `name` extends has member `x`.
    fn inherits(&self, name: Option<&String>, x: &str) -> bool {
        let (mut at, mut seen) = (name.and_then(|n| self.0.get(n)).and_then(|c| c.0.clone()), 0);
        loop {
            if at.as_ref().is_some_and(|n| n.ends_with("Error") && !self.0.contains_key(n)) {
                // One of the library.
                return matches!(x, "name" | "message");
            }
            let Some((parent, has, stored)) = at.as_ref().and_then(|n| self.0.get(n)) else { return false };
            if has.contains(x) || stored.iter().any(|s| s == x) {
                return true;
            }
            seen += 1;
            if seen > self.0.len() {
                return false;
            }
            at = parent.clone();
        }
    }
}

/// The names stored in `this.x = ...`, but not in functions with their own
/// `this`.
#[derive(Default)]
pub(super) struct Stored(pub(super) Vec<String>);

impl Stored {
    fn member(&mut self, m: &ast::MemberExpr) {
        if let (ast::Expr::This(_), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
            if !self.0.iter().any(|n| *n == *p.sym) {
                self.0.push(p.sym.to_string());
            }
        }
    }
}

/// Finds the members that a pattern stores in.
struct InPattern<'a>(&'a mut Stored);

impl Visit for InPattern<'_> {
    fn visit_pat(&mut self, p: &ast::Pat) {
        match p {
            ast::Pat::Expr(e) => {
                if let ast::Expr::Member(m) = super::strip(e) {
                    self.0.member(m);
                }
            }
            p => p.visit_children_with(self),
        }
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
}

impl Visit for Stored {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        m.visit_children_with(self);
    }

    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.member(m);
        }
        if let ast::AssignTarget::Pat(p) = &a.left {
            // `[this.x, this.y] = ...`
            p.visit_with(&mut InPattern(self));
        }
        a.visit_children_with(self);
    }

    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// The names of the members that are declared, and those that are stored.
fn members(c: &ast::Class) -> (HashSet<String>, Vec<String>) {
    let (mut has, mut stored) = (HashSet::new(), Stored::default());
    for m in &c.body {
        match m {
            ast::ClassMember::Constructor(k) => k.body.iter().for_each(|b| b.visit_with(&mut stored)),
            ast::ClassMember::Method(m) if !m.is_static => {
                has.extend(member_name(&m.key));
                m.function.body.iter().for_each(|b| b.visit_with(&mut stored));
            }
            ast::ClassMember::ClassProp(p) if !p.is_static => {
                has.extend(member_name(&p.key));
                p.value.iter().for_each(|b| b.visit_with(&mut stored));
            }
            _ => {}
        }
    }
    (has, stored.0)
}

impl Visit for Classes {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let parent = match c.class.super_class.as_deref() {
            Some(ast::Expr::Ident(i)) => Some(i.sym.to_string()),
            _ => None,
        };
        let (has, stored) = members(&c.class);
        self.0.insert(c.ident.sym.to_string(), (parent, has, stored));
        c.visit_children_with(self);
    }
}

/// Leaves out what classes with a table (`grown.rs`) do not store in fields.
struct Sooner<'a> {
    grown: &'a super::grown::Grown,
    classes: &'a mut HashMap<String, (Option<String>, HashSet<String>, Vec<String>)>,
}

impl Visit for Sooner<'_> {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let name = c.ident.sym.to_string();
        if self.grown.all.contains(&name) {
            let mut stored = Stored::default();
            super::grown::before(&c.class, !self.grown.own.contains(&name)).iter().for_each(|s| s.visit_with(&mut stored));
            if let Some(k) = self.classes.get_mut(&name) {
                k.2 = stored.0;
            }
        }
        c.visit_children_with(self);
    }
}

/// Whether a name is used.
struct Uses<'a> {
    name: &'a str,
    found: bool,
}

impl Visit for Uses<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.found |= *i.sym == *self.name;
    }
}

/// Whether a function returns a value.
#[derive(Default)]
struct Returns(bool);

impl Visit for Returns {
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.0 |= r.arg.is_some();
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Turns declarations of these `var`s into assignments.
struct Assigned<'a>(&'a HashSet<String>);

impl Assigned<'_> {
    fn has(&self, v: &ast::VarDecl) -> bool {
        let mut names = Names::default();
        v.decls.iter().for_each(|d| d.name.visit_with(&mut names));
        v.kind == ast::VarDeclKind::Var && names.0.iter().any(|n| self.0.contains(&*n.sym))
    }

    fn expr(&self, v: &ast::VarDecl) -> Option<Box<ast::Expr>> {
        let set = v.decls.iter().filter_map(|d| {
            let left = match &d.name {
                ast::Pat::Ident(i) => i.id.clone().into(),
                ast::Pat::Array(a) => ast::AssignTarget::Pat(ast::AssignTargetPat::Array(a.clone())),
                ast::Pat::Object(o) => ast::AssignTarget::Pat(ast::AssignTargetPat::Object(o.clone())),
                _ => return None,
            };
            Some(Box::new(ast::Expr::Assign(ast::AssignExpr { span: d.span, op: ast::AssignOp::Assign, left, right: d.init.clone()? })))
        });
        let mut exprs: Vec<Box<ast::Expr>> = set.collect();
        match exprs.len() {
            0 | 1 => exprs.pop(),
            _ => Some(Box::new(ast::Expr::Seq(ast::SeqExpr { span: v.span, exprs }))),
        }
    }
}

/// The names of each `var a, b`, but not those in functions.
#[derive(Default)]
struct Together(Vec<Vec<ast::Ident>>);

impl Visit for Together {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        if v.kind == ast::VarDeclKind::Var {
            let mut names = Names::default();
            v.decls.iter().for_each(|d| d.name.visit_with(&mut names));
            self.0.push(names.0);
        }
    }
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// All names, also in functions.
struct All<'n>(&'n mut Names);

impl Visit for All<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 .0.push(i.clone());
    }
}

impl VisitMut for Assigned<'_> {
    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        if let ast::Stmt::Decl(ast::Decl::Var(v)) = s {
            if self.has(v) {
                *s = match self.expr(v) {
                    Some(expr) => ast::Stmt::Expr(ast::ExprStmt { span: v.span, expr }),
                    None => ast::Stmt::Empty(ast::EmptyStmt { span: v.span }),
                };
            }
        }
    }

    fn visit_mut_for_stmt(&mut self, f: &mut ast::ForStmt) {
        f.body.visit_mut_with(self);
        if let Some(ast::VarDeclOrExpr::VarDecl(v)) = &f.init {
            if self.has(v) {
                f.init = self.expr(v).map(ast::VarDeclOrExpr::Expr);
            }
        }
    }

    fn visit_mut_for_head(&mut self, h: &mut ast::ForHead) {
        if let ast::ForHead::VarDecl(v) = h {
            if self.has(v) {
                *h = ast::ForHead::Pat(Box::new(v.decls[0].name.clone()));
            }
        }
    }

    fn visit_mut_expr(&mut self, _: &mut ast::Expr) {}
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

struct Types {
    infer: Infer,
    /// The classes that types can name.
    top: HashSet<String>,
    classes: HashMap<String, (Option<String>, HashSet<String>, Vec<String>)>,
    /// What is stored in the instances of classes from outside.
    onto: HashMap<String, Vec<String>>,
    /// The names of the properties that are deleted.
    deleted: HashSet<String>,
    /// The classes that have instances without their fields.
    created: HashSet<String>,
    /// The classes whose instances get other properties while the program runs.
    grown: super::grown::Grown,
}

impl Types {
    /// Declares the types of the object literals.
    fn shapes(&self) -> Vec<ast::Stmt> {
        let declare = |(at, name, fields): (u32, &str, Vec<(&str, Set)>)| {
            let span = Span::new(swc_common::BytePos(at), swc_common::BytePos(at));
            let member = |(x, holds): (&str, Set)| {
                let key = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(x.into(), span)));
                ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature { span, readonly: false, key, computed: false, optional: false, type_ann: self.ann(&holds, span) })
            };
            ast::Stmt::Decl(ast::Decl::TsInterface(Box::new(ast::TsInterfaceDecl {
                span,
                id: ast::Ident::new_no_ctxt(name.into(), span),
                declare: false,
                type_params: None,
                extends: Vec::new(),
                body: ast::TsInterfaceBody { span, body: fields.into_iter().map(member).collect() },
            })))
        };
        self.infer.shapes().into_iter().map(declare).collect()
    }

    /// The type of what `s` holds, if it is one that is worth to know.
    fn known(&self, s: &Set, span: Span) -> Option<Box<ast::TsType>> {
        use ast::TsKeywordTypeKind as K;
        if !s.more.is_empty() {
            if s.bits & !(NULL | UNDEF) != 0 || s.holds_functions() {
                return None;
            }
            let mut types = Vec::new();
            for class in s.class.iter().chain(&s.more).copied().map(Some) {
                if self.infer.is_dictionary(class.expect("just made")) {
                    return None;
                }
                types.push(self.known(&Set { class, ..Set::default() }, span)?);
            }
            let union = ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types });
            return Some(or_nothing(s, Box::new(ast::TsType::TsUnionOrIntersectionType(union)), span));
        }
        if let Some(c) = s.class {
            let name = self.infer.class_name(c);
            if self.infer.is_dictionary(c) {
                return (s.bits & !(NULL | UNDEF) == 0 && !s.holds_functions() && self.infer.all_dictionaries(c)).then(|| or_nothing(s, dictionary(span), span));
            }
            if s.bits & !(NULL | UNDEF) != 0 || !(self.top.contains(name) || self.infer.is_typed(s)) || s.holds_functions() || self.grown.all.contains(name) {
                return None;
            }
            let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(name.into(), span));
            let class = Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params: None }));
            let mut types = vec![class];
            return Some(or_nothing(s, types.remove(0), span));
        }
        if s.holds_functions() {
            return None;
        }
        if let Some(elements) = self.infer.elements_of(s) {
            return Some(or_nothing(s, self.array(&elements, span), span));
        }
        match s.bits {
            NUM => Some(keyword(K::TsNumberKeyword, span)),
            STR => Some(keyword(K::TsStringKeyword, span)),
            BOOL => Some(keyword(K::TsBooleanKeyword, span)),
            b if b == NUM | UNDEF => Some(named(super::opt::NAME, span)),
            _ => None,
        }
    }

    /// The type of an array with these elements. Reading one past the end
    /// gives `undefined`, and so can one that was skipped.
    fn array(&self, elements: &Set, span: Span) -> Box<ast::TsType> {
        let elem_type = self.element(elements, span);
        Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type }))
    }

    fn element(&self, elements: &Set, span: Span) -> Box<ast::TsType> {
        let mut e = elements.clone();
        if e.bits != 0 || e.class.is_some() {
            e.bits |= UNDEF;
        }
        self.known(&e, span).unwrap_or_else(|| keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span))
    }

    fn ann(&self, s: &Set, span: Span) -> Option<Box<ast::TsTypeAnn>> {
        match self.known(s, span) {
            Some(type_ann) => Some(Box::new(ast::TsTypeAnn { span, type_ann })),
            None => any(span),
        }
    }

    /// Whether pattern `p` needs an `any` to take apart: what comes into it
    /// has a type, which does not have all that `p` asks for.
    fn unfit(&self, p: &ast::Pat, from: Option<&ast::Expr>, declares: bool) -> bool {
        let object = matches!(p, ast::Pat::Object(_)) && matches!(from, Some(ast::Expr::Object(_)));
        if !matches!(p, ast::Pat::Object(_) | ast::Pat::Array(_)) || matches!((p, from), (ast::Pat::Array(_), Some(ast::Expr::Array(_)))) {
            return false;
        }
        let v = self.infer.var(p.span().lo.0);
        (object || self.known(&v, p.span()).is_some()) && !self.infer.fits(p, &v, declares)
    }

    /// The type of a function that is called by its name only.
    fn function_type(&self, s: &Set, span: Span) -> Option<Box<ast::TsTypeAnn>> {
        let (params, result) = self.infer.function(s)?;
        let of = |s: &Set| self.known(s, span).unwrap_or_else(|| keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span));
        let params = params.iter().enumerate().map(|(i, p)| {
            let id = ast::Ident::new_no_ctxt(format!("p{i}").into(), span);
            ast::TsFnParam::Ident(ast::BindingIdent { id, type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: of(p) })) })
        });
        let gives = if result.bits == UNDEF && result.class.is_none() && !result.holds_functions() {
            keyword(ast::TsKeywordTypeKind::TsVoidKeyword, span)
        } else {
            of(&result)
        };
        let f = ast::TsFnType { span, params: params.collect(), type_params: None, type_ann: Box::new(ast::TsTypeAnn { span, type_ann: gives }) };
        Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f))) }))
    }

    fn param(&self, p: &mut ast::Pat) {
        let span = p.span();
        match p {
            ast::Pat::Ident(i) if i.type_ann.is_none() => i.type_ann = self.ann(&self.infer.var(at(&i.id)), span),
            p @ (ast::Pat::Object(_) | ast::Pat::Array(_)) => {
                let v = self.infer.var(span.lo.0);
                let to = if self.infer.fits(p, &v, true) { self.ann(&v, span) } else { any(span) };
                match p {
                    ast::Pat::Object(ast::ObjectPat { type_ann, .. }) | ast::Pat::Array(ast::ArrayPat { type_ann, .. }) if type_ann.is_none() => *type_ann = to,
                    _ => {}
                }
            }
            ast::Pat::Rest(r) if r.type_ann.is_none() => r.type_ann = any_array(span),
            ast::Pat::Assign(a) => self.param(&mut a.left),
            _ => {}
        }
    }

    /// A `var` that is declared more than once, or in a block, is declared
    /// at the start instead; one of a parameter's name is the parameter. Of
    /// functions with the same name, the last one stays.
    fn vars(&self, params: &[ast::Pat], stmts: &mut Vec<ast::Stmt>) {
        let mut vars = Vars::default();
        stmts.visit_with(&mut vars);
        vars.finish();
        let mut given = Names::default();
        params.iter().for_each(|p| p.visit_with(&mut given));
        let given: HashSet<String> = given.0.iter().map(|i| i.sym.to_string()).collect();
        let mut seen: Vec<(ast::Ident, bool)> = Vec::new();
        for (p, may_not_run) in &vars.found {
            let mut names = Names::default();
            p.visit_with(&mut names);
            for i in names.0 {
                match seen.iter_mut().find(|s| s.0.sym == i.sym) {
                    Some(s) => s.1 = true,
                    None => {
                        let twice = *may_not_run || given.contains(&*i.sym);
                        seen.push((i, twice));
                    }
                }
            }
        }
        // `for (var i = 0; ...) f();`, where an `f` before the loop uses `i`.
        let mut before = Names::default();
        for s in stmts.iter() {
            let mut one = s;
            while let ast::Stmt::Labeled(l) = one {
                one = &l.body;
            }
            if let ast::Stmt::For(ast::ForStmt { init: Some(ast::VarDeclOrExpr::VarDecl(v)), .. }) = one {
                let mut heads = Names::default();
                v.decls.iter().for_each(|d| d.name.visit_with(&mut heads));
                for s in seen.iter_mut().filter(|s| heads.0.iter().any(|i| i.sym == s.0.sym)) {
                    s.1 |= before.0.iter().any(|i| i.sym == s.0.sym);
                }
            }
            s.visit_with(&mut All(&mut before));
        }
        seen.retain(|s| s.1);
        if !seen.is_empty() {
            // All names of a declaration go the same way.
            let mut together = Together::default();
            stmts.visit_with(&mut together);
            loop {
                let before = seen.len();
                for names in &together.0 {
                    if names.iter().any(|i| seen.iter().any(|s| s.0.sym == i.sym)) {
                        for i in names {
                            if !seen.iter().any(|s| s.0.sym == i.sym) {
                                seen.push((i.clone(), true));
                            }
                        }
                    }
                }
                if seen.len() == before {
                    break;
                }
            }
            let names = seen.iter().map(|s| s.0.sym.to_string()).collect();
            stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut Assigned(&names)));
            let first = seen.into_iter().filter(|s| !given.contains(&*s.0.sym)).map(|(id, _)| {
                let span = id.span;
                let holds = self.infer.var(at(&id));
                let zero = match holds.bits {
                    _ if holds.class.is_some() || holds.holds_functions() => None,
                    NUM => Some(ast::Lit::Num(ast::Number { span, value: 0.0, raw: None })),
                    STR => Some(ast::Lit::Str(ast::Str { span, value: "".into(), raw: None })),
                    BOOL => Some(ast::Lit::Bool(ast::Bool { span, value: false })),
                    _ => None,
                };
                let type_ann = match (&zero, holds.bits & UNDEF) {
                    (None, 0) => any(span),
                    _ => self.ann(&holds, span),
                };
                let name = ast::Pat::Ident(ast::BindingIdent { id, type_ann });
                let init = zero.map(|z| Box::new(ast::Expr::Lit(z)));
                let decls = vec![ast::VarDeclarator { span, name, init, definite: false }];
                ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls, ..Default::default() })))
            });
            let first: Vec<ast::Stmt> = first.collect();
            stmts.splice(0..0, first);
        }
        // The others are declared once, by a statement that always runs. Only
        // functions made before it can use them, which `desugar.rs` handles
        // for `let`.
        let mut inside: HashSet<String> = HashSet::new();
        // What each function uses: one that is used before its declaration is
        // made there (`desugar.rs`).
        let mut functions: HashMap<String, HashSet<String>> = HashMap::new();
        for s in stmts.iter() {
            if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s {
                let mut names = Names::default();
                f.function.visit_with(&mut All(&mut names));
                functions.insert(f.ident.sym.to_string(), names.0.into_iter().map(|i| i.sym.to_string()).collect());
            }
        }
        let mut at = 0;
        while at < stmts.len() {
            let mut names = Names::default();
            stmts[at].visit_with(&mut All(&mut names));
            if let ast::Stmt::Decl(ast::Decl::Var(v)) = &stmts[at] {
                let mut heads = Names::default();
                v.decls.iter().for_each(|d| d.name.visit_with(&mut heads));
                let early = |i: &ast::Ident| inside.contains(&*i.sym) || v.decls.len() > 1 && names.0.iter().filter(|n| n.sym == i.sym).count() > 1;
                // `const next = attempt(f)`, where `f` is declared further
                // down and uses `next`.
                let mut through = HashSet::new();
                let mut todo: Vec<&String> = names.0.iter().filter_map(|n| functions.get(&*n.sym)).flatten().collect();
                while let Some(n) = todo.pop() {
                    if through.insert(n.clone()) {
                        todo.extend(functions.get(n).into_iter().flatten());
                    }
                }
                let own = heads.0.iter().any(|i| through.contains(&*i.sym));
                if v.kind == ast::VarDeclKind::Var && heads.0.iter().any(early) || own {
                    let one = |d: &ast::VarDeclarator| ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { kind: ast::VarDeclKind::Let, decls: vec![d.clone()], ..(**v).clone() })));
                    let split: Vec<ast::Stmt> = v.decls.iter().map(one).collect();
                    let n = split.len();
                    stmts.splice(at..=at, split);
                    at += n - 1;
                }
            }
            let mut found: Vec<String> = names.0.into_iter().map(|i| i.sym.to_string()).collect();
            while let Some(n) = found.pop() {
                if inside.insert(n.clone()) {
                    found.extend(functions.get(&n).into_iter().flatten().cloned());
                }
            }
            at += 1;
        }
        let mut later = HashSet::new();
        let mut keep: Vec<bool> = stmts.iter().rev().map(|s| if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s { later.insert(f.ident.sym.to_string()) } else { true }).collect();
        stmts.retain(|_| keep.pop().expect("one for each"));
    }

    /// The defaults of parameters that can hold anything are set in the
    /// body, as `undefined` can be one of the values that are given.
    fn defaults<'p>(&self, params: impl Iterator<Item = &'p mut ast::Pat>) -> Vec<ast::Stmt> {
        let mut out = Vec::new();
        for p in params {
            let ast::Pat::Assign(a) = p else { continue };
            let ast::Pat::Ident(i) = &*a.left else { continue };
            let holds = self.infer.var(at(&i.id));
            if holds.bits & UNDEF == 0 && self.known(&holds, a.span).is_some() {
                continue;
            }
            let (span, x) = (a.span, i.id.clone());
            let test = ast::Expr::Bin(ast::BinExpr {
                span,
                op: ast::BinaryOp::EqEqEq,
                left: Box::new(ast::Expr::Ident(x.clone())),
                right: Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span))),
            });
            let set = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left: x.into(), right: a.right.clone() });
            let cons = Box::new(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(set) }));
            out.push(ast::Stmt::If(ast::IfStmt { span, test: Box::new(test), cons, alt: None }));
            *p = ast::Pat::Ident(i.clone());
        }
        out
    }

    /// `{ a, b = 2 }` where what comes in has a type, but not all that is
    /// asked for: `a = from.a, b = from.b === undefined ? 2 : from.b`.
    fn apart(&self, p: &ast::Pat, from: &ast::Ident) -> Option<Vec<ast::VarDeclarator>> {
        let ast::Pat::Object(o) = p else { return None };
        let v = self.infer.var(o.span.lo.0);
        let has = self.infer.fields_of(&v)?;
        self.known(&v, o.span)?;
        let mut out = Vec::new();
        for p in &o.props {
            let (x, id, default) = match p {
                ast::ObjectPatProp::Assign(a) => (a.key.sym.to_string(), &a.key.id, a.value.as_ref()),
                ast::ObjectPatProp::KeyValue(kv) => match &*kv.value {
                    ast::Pat::Ident(i) => (super::objects::prop_name(&kv.key)?, &i.id, None),
                    ast::Pat::Assign(a) => (super::objects::prop_name(&kv.key)?, &a.left.as_ident()?.id, Some(&a.right)),
                    _ => return None,
                },
                ast::ObjectPatProp::Rest(_) => return None,
            };
            if infer::OF_ALL.contains(&&*x) {
                return None;
            }
            let span = id.span;
            let undefined = || Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span)));
            let read = Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(from.clone())), prop: ast::MemberProp::Ident(ast::IdentName::new(x.clone().into(), span)) }));
            let init = match (has.contains(&x), default) {
                (true, None) => read,
                (true, Some(d)) => {
                    let test = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: read.clone(), right: undefined() }));
                    Box::new(ast::Expr::Cond(ast::CondExpr { span, test, cons: d.clone(), alt: read }))
                }
                (false, d) => d.cloned().unwrap_or_else(undefined),
            };
            let name = ast::Pat::Ident(ast::BindingIdent { id: id.clone(), type_ann: self.ann(&self.infer.var(at(id)), span) });
            out.push(ast::VarDeclarator { span, name, init: Some(init), definite: false });
        }
        Some(out)
    }

    /// Takes the parameters that are patterns apart in the body.
    fn params_apart<'p>(&self, params: impl Iterator<Item = &'p mut ast::Pat>) -> Vec<ast::Stmt> {
        let mut out = Vec::new();
        for p in params {
            let span = p.span();
            if !matches!(p, ast::Pat::Object(o) if o.type_ann.is_none()) || !self.unfit(p, None, true) {
                continue;
            }
            let id = ast::Ident::new_no_ctxt(format!("%f{}", span.lo.0).into(), span);
            let Some(decls) = self.apart(p, &id) else { continue };
            let type_ann = self.ann(&self.infer.var(span.lo.0), span);
            *p = ast::Pat::Ident(ast::BindingIdent { id, type_ann });
            out.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls, ..Default::default() }))));
        }
        out
    }

    /// The parameters and the result of a function that is no argument.
    fn function(&self, f: &mut ast::Function) {
        let params: Vec<ast::Pat> = f.params.iter().map(|p| p.pat.clone()).collect();
        let mut first = self.defaults(f.params.iter_mut().map(|p| &mut p.pat));
        first.extend(self.params_apart(f.params.iter_mut().map(|p| &mut p.pat)));
        if let Some(b) = &mut f.body {
            self.vars(&params, &mut b.stmts);
            super::this::put_first(&mut b.stmts, first);
        }
        f.params.iter_mut().for_each(|p| self.param(&mut p.pat));
        let mut returns = Returns::default();
        f.body.iter().for_each(|b| b.visit_children_with(&mut returns));
        if f.return_type.is_some() {
            return;
        }
        let of = match (f.is_async, f.is_generator) {
            (true, true) => "AsyncGenerator",
            (false, true) => "Generator",
            (true, false) => "Promise",
            _ => {
                if returns.0 {
                    f.return_type = self.ann(&self.infer.result(at(f)), f.span);
                }
                return;
            }
        };
        let type_ann = generic(of, f.span);
        f.return_type = Some(Box::new(ast::TsTypeAnn { span: f.span, type_ann }));
    }

    fn class(&self, name: Option<&ast::Ident>, c: &mut ast::Class) {
        let place = name.map(|n| at(n));
        let field = |x: &str, span| place.map_or_else(|| any(span), |p| self.ann(&self.infer.field(p, x), span));
        let name = name.map(|n| n.sym.to_string());
        let name = name.as_ref();
        let (has, mut stored) = members(c);
        if let Some(n) = name.filter(|n| self.grown.all.contains(*n)) {
            stored = self.classes[n].2.clone();
        }
        let classes = Classes(self.classes.clone());
        let bare = name.is_some_and(|n| self.created.iter().any(|c| c == n || classes.extends(c, n)));
        for m in &mut c.body {
            if let ast::ClassMember::ClassProp(p) = m {
                // It is not there after `delete x.p`.
                p.declare |= !p.is_static && (bare || member_name(&p.key).is_some_and(|n| self.deleted.contains(&n)));
            }
        }
        let mut fields = Vec::new();
        let sure = surely(c);
        let below = |x: &String| {
            let own = |n: &String| self.classes.get(n).is_some_and(|c| c.1.contains(x) || c.1.contains(&format!("get.{x}")) || c.2.contains(x));
            name.is_some_and(|n| own(n) || self.classes.keys().any(|k| own(k) && classes.extends(k, n)))
        };
        let onto = name.and_then(|n| self.onto.get(n)).into_iter().flatten().filter(|x| !below(x)).cloned();
        for x in stored.into_iter().chain(onto.collect::<Vec<_>>()) {
            if has.contains(&x) || classes.inherits(name, &x) {
                continue;
            }
            fields.push(ast::ClassMember::ClassProp(ast::ClassProp {
                span: c.span,
                declare: bare || !sure.contains(&x) || self.deleted.contains(&x),
                type_ann: field(&x, c.span),
                key: ast::PropName::Ident(ast::IdentName::new(x.into(), c.span)),
                ..Default::default()
            }));
        }
        // Those that the class declares come first, as each object has them in
        // that order. Their values can store in the others.
        let declared = |m: &ast::ClassMember| matches!(m, ast::ClassMember::ClassProp(p) if !p.is_static);
        if let Some(last) = c.body.iter().rposition(declared) {
            let mut uses = ThisNow(false);
            c.body.iter().filter(|m| declared(m) || matches!(m, ast::ClassMember::PrivateProp(p) if !p.is_static)).for_each(|m| m.visit_with(&mut uses));
            for f in &mut fields {
                if let ast::ClassMember::ClassProp(p) = f {
                    p.declare |= uses.0;
                }
            }
            c.body.splice(last + 1..last + 1, std::mem::take(&mut fields));
        }
        let line = name.map(|n| self.grown.chain(n).join(",")).unwrap_or_default();
        let own = name.is_some_and(|n| self.grown.own.contains(n));
        if !own && name.is_some_and(|n| self.grown.protos.contains(n)) {
            // The field is there, and what it holds stays.
            let more = ast::Expr::Member(ast::MemberExpr { span: c.span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span: c.span })), prop: ast::MemberProp::Ident(ast::IdentName::new(super::grown::MORE.into(), c.span)) });
            let value = super::this::call("__moreTo", vec![more, super::records::text(&line, c.span), ast::Expr::This(ast::ThisExpr { span: c.span })], c.span);
            fields.push(ast::ClassMember::ClassProp(ast::ClassProp {
                span: c.span,
                value: Some(Box::new(value)),
                type_ann: Some(Box::new(ast::TsTypeAnn { span: c.span, type_ann: or_nothing(&Set { bits: UNDEF, ..Set::default() }, dictionary(c.span), c.span) })),
                key: ast::PropName::Ident(ast::IdentName::new(super::grown::MORE.into(), c.span)),
                ..Default::default()
            }));
        }
        if own {
            let table = or_nothing(&Set { bits: UNDEF, ..Set::default() }, dictionary(c.span), c.span);
            // What `P.prototype[k] = f` stores is found from there.
            // A function can store before it calls its parent: `this[k] = 1; P.call(this);`.
            let more = ast::Expr::Member(ast::MemberExpr { span: c.span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span: c.span })), prop: ast::MemberProp::Ident(ast::IdentName::new(super::grown::MORE.into(), c.span)) });
            let on = name.filter(|n| self.grown.protos.contains(*n)).map(|_| super::this::call("__moreTo", vec![more, super::records::text(&line, c.span), ast::Expr::This(ast::ThisExpr { span: c.span })], c.span));
            fields.push(ast::ClassMember::ClassProp(ast::ClassProp {
                span: c.span,
                declare: on.is_none(),
                value: on.map(Box::new),
                type_ann: Some(Box::new(ast::TsTypeAnn { span: c.span, type_ann: table })),
                key: ast::PropName::Ident(ast::IdentName::new(super::grown::MORE.into(), c.span)),
                ..Default::default()
            }));
        }
        c.body.splice(0..0, fields);
        if let Some(n) = name.filter(|n| self.grown.all.contains(*n)) {
            let has = |x: &str| {
                self.classes[n].1.contains(x) || self.classes[n].2.iter().any(|s| s == x) || classes.inherits(Some(n), x)
            };
            let mut loose = super::grown::Loose(&has);
            for m in &mut c.body {
                match m {
                    ast::ClassMember::Constructor(k) => k.body.visit_mut_with(&mut loose),
                    ast::ClassMember::Method(m) if !m.is_static => m.function.body.visit_mut_with(&mut loose),
                    ast::ClassMember::PrivateMethod(m) if !m.is_static => m.function.body.visit_mut_with(&mut loose),
                    ast::ClassMember::ClassProp(p) if !p.is_static => p.value.visit_mut_with(&mut loose),
                    ast::ClassMember::PrivateProp(p) if !p.is_static => p.value.visit_mut_with(&mut loose),
                    _ => {}
                }
            }
        }
        for m in &mut c.body {
            match m {
                ast::ClassMember::ClassProp(p) if p.type_ann.is_none() => {
                    p.type_ann = match member_name(&p.key) {
                        Some(x) if !p.is_static => field(&x, p.span),
                        _ => any(p.span),
                    };
                }
                ast::ClassMember::PrivateProp(p) if p.type_ann.is_none() => {
                    p.type_ann = if p.is_static { any(p.span) } else { field(&format!("#{}", p.key.name), p.span) };
                }
                ast::ClassMember::Constructor(k) => {
                    let params = k.params.iter_mut().filter_map(|p| if let ast::ParamOrTsParamProp::Param(p) = p { Some(&mut p.pat) } else { None });
                    let mut first = self.defaults(params);
                    let params = k.params.iter_mut().filter_map(|p| if let ast::ParamOrTsParamProp::Param(p) = p { Some(&mut p.pat) } else { None });
                    first.extend(self.params_apart(params));
                    if let Some(b) = &mut k.body {
                        b.stmts.splice(0..0, first);
                    }
                    for p in &mut k.params {
                        if let ast::ParamOrTsParamProp::Param(p) = p {
                            self.param(&mut p.pat);
                        }
                    }
                }
                ast::ClassMember::Method(m) => self.function(&mut m.function),
                ast::ClassMember::PrivateMethod(m) => self.function(&mut m.function),
                _ => {}
            }
        }
    }

    /// An argument of a call: what it is called with may be known there.
    fn argument(&mut self, a: &mut ast::ExprOrSpread) {
        match &mut *a.expr {
            ast::Expr::Arrow(f) if self.infer.escapes(at(f)) => {
                if let ast::ArrowFunctionBody::FunctionBody(b) = &mut *f.body {
                    self.vars(&f.params, &mut b.stmts);
                }
                // A default does not say what else can be given.
                let first = self.defaults(f.params.iter_mut());
                if !first.is_empty() {
                    before(f, first);
                }
                f.visit_mut_children_with(self);
            }
            // Its type has to say so, not what is found from the first value.
            ast::Expr::Fn(f) if f.function.is_generator => {
                self.function(&mut f.function);
                f.function.visit_mut_children_with(self);
            }
            ast::Expr::Fn(f) if self.infer.escapes(at(&f.function)) => {
                let params: Vec<ast::Pat> = f.function.params.iter().map(|p| p.pat.clone()).collect();
                let first = self.defaults(f.function.params.iter_mut().map(|p| &mut p.pat));
                if let Some(b) = &mut f.function.body {
                    self.vars(&params, &mut b.stmts);
                    super::this::put_first(&mut b.stmts, first);
                }
                f.function.visit_mut_children_with(self);
            }
            e => e.visit_mut_with(self),
        }
    }
}

impl VisitMut for Types {
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        self.function(&mut f.function);
        f.visit_mut_children_with(self);
    }

    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        self.function(&mut f.function);
        f.visit_mut_children_with(self);
    }

    fn visit_mut_setter_prop(&mut self, s: &mut ast::SetterProp) {
        self.function(&mut s.function);
        s.visit_mut_children_with(self);
    }

    fn visit_mut_method_prop(&mut self, m: &mut ast::MethodProp) {
        self.function(&mut m.function);
        m.visit_mut_children_with(self);
    }

    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        if let ast::ArrowFunctionBody::FunctionBody(b) = &mut *f.body {
            self.vars(&f.params, &mut b.stmts);
        }
        let mut first = self.defaults(f.params.iter_mut());
        first.extend(self.params_apart(f.params.iter_mut()));
        if !first.is_empty() {
            before(f, first);
        }
        f.params.iter_mut().for_each(|p| self.param(p));
        f.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let unfit = matches!(e, ast::Expr::Assign(a) if matches!(&a.left, ast::AssignTarget::Pat(p) if self.unfit(&p.clone().into(), Some(&a.right), false)));
        e.visit_mut_children_with(self);
        if let ast::Expr::Assign(a) = e {
            if unfit {
                let (span, expr) = (a.span, a.right.clone());
                let type_ann = keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span);
                *a.right = ast::Expr::TsAs(ast::TsAsExpr { span, expr, type_ann });
            }
        }
        if let ast::Expr::Object(o) = e {
            let span = o.span;
            let made = self.infer.shape(span.lo.0).map(|name| named(name, span));
            let Some(type_ann) = made.or_else(|| self.infer.makes_dictionary(span.lo.0).then(|| dictionary(span))) else { return };
            let expr = Box::new(std::mem::replace(e, ast::Expr::Invalid(ast::Invalid { span })));
            *e = ast::Expr::TsAs(ast::TsAsExpr { span, expr, type_ann });
            return;
        }
        if matches!(e, ast::Expr::New(n) if matches!(&*n.callee, ast::Expr::Ident(i) if self.grown.all.contains(&*i.sym))) {
            let span = e.span();
            *e = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(e.clone()), type_ann: keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span) });
            return;
        }
        if let ast::Expr::Call(c) = e {
            // An array of strings that gets other values, too.
            let other = |s: infer::Set| s.bits & !(infer::STR | infer::UNDEF) != 0 || s.class.is_some() || s.holds_functions() || !s.arrays.is_empty();
            if infer::texts_at(c).and_then(|at| self.infer.elements(at)).is_some_and(other) {
                let span = c.span;
                *e = super::this::call("__looseTexts", vec![e.clone()], span);
            }
            return;
        }
        let ast::Expr::Array(a) = e else { return };
        let Some(elements) = self.infer.elements(at(a)) else { return };
        let span = a.span;
        let type_ann = self.array(&elements, span);
        let expr = Box::new(std::mem::replace(e, ast::Expr::Invalid(ast::Invalid { span })));
        *e = ast::Expr::TsAs(ast::TsAsExpr { span, expr, type_ann });
    }

    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        if let (ast::Callee::Expr(f), None) = (&c.callee, &c.type_args) {
            if let ast::Expr::Member(m) = &**f {
                // Only `map` has a type argument for what it makes.
                let maps = matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "map") || infer::texts_at(c).is_none();
                // And these have none at all.
                let none = matches!(&m.prop, ast::MemberProp::Ident(p) if matches!(&*p.sym, "forEach" | "some" | "every" | "find" | "findIndex" | "findLast" | "findLastIndex"));
                if let Some(elements) = self.infer.elements(infer::map_at(m)).filter(|_| maps && !none) {
                    let params = vec![self.element(&elements, c.span)];
                    c.type_args = Some(Box::new(ast::TsTypeParamInstantiation { span: c.span, params }));
                }
            }
        }
        c.callee.visit_mut_with(self);
        // What the library calls a function with (`base.rs`): a list of any
        // type would be made anew for each call.
        const LISTS: [&str; 7] = ["__construct", "__superNew", "__superCall", "__callThis", "__bridged", "__initOf", "__reflectConstruct"];
        let lists = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if LISTS.contains(&&*i.sym)));
        for a in &mut c.args {
            if let (true, ast::Expr::Array(l)) = (lists, &mut *a.expr) {
                l.visit_mut_children_with(self);
                let (span, any) = (l.span, keyword(ast::TsKeywordTypeKind::TsAnyKeyword, l.span));
                let type_ann = Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: any }));
                let expr = Box::new(std::mem::replace(&mut *a.expr, ast::Expr::Invalid(ast::Invalid { span })));
                *a.expr = ast::Expr::TsAs(ast::TsAsExpr { span, expr, type_ann });
                continue;
            }
            self.argument(a);
        }
    }

    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        c.param.iter_mut().for_each(|p| self.param(p));
        c.visit_mut_children_with(self);
    }

    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        if let (ast::Expr::Ident(i), None) = (&*n.callee, &n.type_args) {
            if let ("Array", Some(elements)) = (&*i.sym, self.infer.elements(at(n))) {
                let params = vec![self.element(&elements, n.span)];
                n.type_args = Some(Box::new(ast::TsTypeParamInstantiation { span: n.span, params }));
            } else if matches!(&*i.sym, "Map" | "Set" | "WeakMap" | "WeakSet" | "Array" | "Promise") {
                n.type_args = Some(anys(&i.sym, n.span));
            }
        }
        n.callee.visit_mut_with(self);
        n.args.iter_mut().flatten().for_each(|a| self.argument(a));
    }

    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        self.class(Some(&c.ident), &mut c.class);
        c.visit_mut_children_with(self);
    }

    fn visit_mut_class_expr(&mut self, c: &mut ast::ClassExpr) {
        self.class(None, &mut c.class);
        c.visit_mut_children_with(self);
    }

    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        f.right.visit_mut_with(self);
        f.body.visit_mut_with(self);
    }

    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        let unfit = match &f.left {
            ast::ForHead::VarDecl(v) => self.unfit(&v.decls[0].name, None, true),
            ast::ForHead::Pat(p) => self.unfit(p, None, false),
            _ => false,
        };
        if unfit {
            let (span, expr) = (f.right.span(), f.right.clone());
            f.right = Box::new(ast::Expr::TsAs(ast::TsAsExpr { span, expr, type_ann: keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span) }));
        }
        f.right.visit_mut_with(self);
        f.body.visit_mut_with(self);
    }

    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        for d in std::mem::take(&mut v.decls) {
            let span = d.span;
            if matches!(d.name, ast::Pat::Object(_)) && d.init.is_some() && self.unfit(&d.name, d.init.as_deref(), true) {
                let id = ast::Ident::new_no_ctxt(format!("%f{}", span.lo.0).into(), span);
                if let Some(names) = self.apart(&d.name, &id) {
                    let type_ann = self.ann(&self.infer.var(d.name.span().lo.0), span);
                    v.decls.push(ast::VarDeclarator { span, name: ast::Pat::Ident(ast::BindingIdent { id, type_ann }), init: d.init, definite: false });
                    v.decls.extend(names);
                    continue;
                }
            }
            v.decls.push(d);
        }
        for d in &mut v.decls {
            let span = d.span;
            if self.unfit(&d.name, d.init.as_deref(), true) {
                if let ast::Pat::Object(ast::ObjectPat { type_ann, .. }) | ast::Pat::Array(ast::ArrayPat { type_ann, .. }) = &mut d.name {
                    *type_ann = type_ann.take().or_else(|| any(span));
                }
            }
            let ast::Pat::Ident(i) = &mut d.name else { continue };
            if i.type_ann.is_some() {
                continue;
            }
            let holds = self.infer.var(at(&i.id));
            if let Some(type_ann) = self.known(&holds, span) {
                i.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann }));
                continue;
            }
            // A constant is what its value is, but an object or array can
            // get more, and other, members.
            // A function that calls itself by the name needs its type first.
            let grows = match d.init.as_deref() {
                None | Some(ast::Expr::Object(_) | ast::Expr::Array(_) | ast::Expr::Lit(ast::Lit::Null(_))) => true,
                Some(ast::Expr::Ident(i)) if &*i.sym == "undefined" => true,
                // Also `const f = memo((n) => f(n - 1))`.
                Some(e) => {
                    let mut uses = Uses { name: &i.id.sym, found: false };
                    e.visit_with(&mut uses);
                    uses.found
                }
            };
            if v.kind != ast::VarDeclKind::Const || grows {
                i.type_ann = self.function_type(&holds, span).or_else(|| any(span));
            }
        }
        v.visit_mut_children_with(self);
    }
}

/// Writes some calls the way that the rest of the compiler knows:
/// `Array(n)` as `new Array(n)`, functions in object literals as methods, and
/// `Math.max.apply(null, xs)` as
/// `Math.max(...xs)`.
struct Plainer {
    /// The names of variables, functions and classes.
    declared: HashSet<String>,
    /// The names that the program itself declares, also those of members.
    own: HashSet<String>,
    /// The names of the classes that others extend.
    extended: HashSet<String>,
    this: super::this::Taken,
    /// Where `Object.create(null)` was.
    bare: HashSet<u32>,
}

/// Whether an expression uses `this` when it is evaluated.
struct ThisNow(bool);

impl Visit for ThisNow {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Finds the names that a program declares, also those of members.
struct Own(HashSet<String>);

impl Visit for Own {
    fn visit_prop_name(&mut self, n: &ast::PropName) {
        self.0.extend(member_name(n));
        n.visit_children_with(self);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.insert(i.id.sym.to_string());
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
    /// A method on the common base (`base.rs`).
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if super::base::on() {
            self.0.extend(super::primitives::defined_key(c));
        }
        c.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            if let ast::MemberProp::Ident(p) = &m.prop {
                self.0.insert(p.sym.to_string());
            }
        }
        a.visit_children_with(self);
    }
}

/// The name in `x.name`, or nothing.
pub(super) fn member_prop(m: &ast::MemberExpr) -> &str {
    match &m.prop {
        ast::MemberProp::Ident(p) => &p.sym,
        _ => "",
    }
}

/// `String(e)`.
fn as_string(e: &mut Box<ast::Expr>) {
    let span = e.span();
    let callee = ast::Callee::Expr(Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("String".into(), span))));
    let args = vec![ast::ExprOrSpread { spread: None, expr: e.clone() }];
    **e = ast::Expr::Call(ast::CallExpr { span, callee, args, ..Default::default() });
}

/// Makes a function return strings.
struct Strings;

impl VisitMut for Strings {
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        r.arg.iter_mut().for_each(as_string);
    }
    fn visit_mut_expr(&mut self, _: &mut ast::Expr) {}
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// Whether `a` and `b` are the same name or `this`.
/// Whether `e` is `(x = value)` for the variable `x`, as compilers write it in
/// `(x = f()).push.apply(x, list)`.
fn stores_in(e: &ast::Expr, x: &ast::Expr) -> bool {
    let (ast::Expr::Assign(a), ast::Expr::Ident(x)) = (super::strip(e), x) else { return false };
    a.op == ast::AssignOp::Assign && matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if i.id.sym == x.sym)
}

pub(super) fn same_name(a: &ast::Expr, b: &ast::Expr) -> bool {
    match (a, b) {
        (ast::Expr::This(_), ast::Expr::This(_)) => true,
        (ast::Expr::Ident(a), ast::Expr::Ident(b)) => a.sym == b.sym,
        (ast::Expr::Member(a), ast::Expr::Member(b)) => {
            matches!((&a.prop, &b.prop), (ast::MemberProp::Ident(a), ast::MemberProp::Ident(b)) if a.sym == b.sym) && same_name(&a.obj, &b.obj)
        }
        _ => false,
    }
}

/// Finds `arguments` in a function, and gives it another name.
struct Arguments(bool);

impl VisitMut for Arguments {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if &*i.sym == "arguments" {
            i.sym = "%args".into();
            self.0 = true;
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `function f(a) { arguments }` as `function f(...args) { var a = args[0]; }`.
pub(super) fn with_arguments(params: Vec<ast::Pat>, body: &mut Option<ast::FunctionBody>, span: Span) -> Result<ast::Pat, Vec<ast::Pat>> {
    let mut found = Arguments(false);
    let Some(body) = body else { return Err(params) };
    body.visit_mut_with(&mut found);
    if !found.0 {
        return Err(params);
    }
    let args = ast::Ident::new_no_ctxt("%args".into(), span);
    let mut decls = Vec::new();
    for (i, p) in params.into_iter().enumerate() {
        let at = ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None }));
        let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(at) });
        let given = Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(args.clone())), prop }));
        let (name, init) = match p {
            ast::Pat::Assign(a) => {
                let undefined = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span)));
                let test = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: given.clone(), right: undefined }));
                (*a.left, Box::new(ast::Expr::Cond(ast::CondExpr { span, test, cons: a.right, alt: given })))
            }
            // `...r` is what is left of them.
            ast::Pat::Rest(r) => {
                let slice = ast::MemberProp::Ident(ast::IdentName::new("slice".into(), span));
                let callee = ast::Callee::Expr(Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(args.clone())), prop: slice })));
                let from = ast::ExprOrSpread { spread: None, expr: Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None }))) };
                (*r.arg, Box::new(ast::Expr::Call(ast::CallExpr { span, callee, args: vec![from], ..Default::default() })))
            }
            p => (p, given),
        };
        decls.push(ast::VarDeclarator { span: name.span(), name, init: Some(init), definite: false });
    }
    if !decls.is_empty() {
        let v = ast::VarDecl { span, kind: ast::VarDeclKind::Var, decls, ..Default::default() };
        super::this::put_first(&mut body.stmts, vec![ast::Stmt::Decl(ast::Decl::Var(Box::new(v)))]);
    }
    Ok(ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(args.into())), type_ann: any_array(span) }))
}

/// Puts statements before the body of a function.
fn before(f: &mut ast::ArrowExpr, mut first: Vec<ast::Stmt>) {
    match &mut *f.body {
        ast::ArrowFunctionBody::FunctionBody(b) => super::this::put_first(&mut b.stmts, first),
        ast::ArrowFunctionBody::Expr(e) => {
            first.push(ast::Stmt::Return(ast::ReturnStmt { span: f.span, arg: Some(e.clone()) }));
            *f.body = ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span: f.span, stmts: first, ..Default::default() });
        }
    }
}

/// `new this()` as `new P()`.
struct Made<'p>(&'p ast::Ident);

impl VisitMut for Made<'_> {
    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        n.visit_mut_children_with(self);
        if matches!(&*n.callee, ast::Expr::This(_)) {
            *n.callee = ast::Expr::Ident(self.0.clone());
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `extends Map` as `extends Map<any, any>`. What overrides a method of `Map`
/// or `Set` gets its types. Has the parents of classes.
struct Parents<'a>(&'a HashMap<String, String>);

/// The types of the arguments of a method of `Map` or `Set`, which are any,
/// and of its result.
fn overridden(of: &str, method: &str, span: Span) -> Option<(usize, Box<ast::TsType>)> {
    use ast::TsKeywordTypeKind as K;
    let any = || keyword(K::TsAnyKeyword, span);
    let own = |n: usize| {
        let params = Some(Box::new(ast::TsTypeParamInstantiation { span, params: (0..n).map(|_| any()).collect() }));
        let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(of.into(), span));
        Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params: params }))
    };
    Some(match (of, method) {
        ("Map", "get") => (1, any()),
        ("Map", "set") => (2, own(2)),
        ("Set", "add") => (1, own(1)),
        ("Map" | "Set", "has" | "delete") => (1, keyword(K::TsBooleanKeyword, span)),
        ("Map" | "Set", "clear") => (0, keyword(K::TsVoidKeyword, span)),
        _ => return None,
    })
}

impl VisitMut for Parents<'_> {
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        let Some(ast::Expr::Ident(i)) = c.super_class.as_deref() else { return };
        let mut root = &*i.sym;
        for _ in 0..1000 {
            match self.0.get(root) {
                Some(p) => root = p,
                None => break,
            }
        }
        let has = |c: &ast::Class, name: &str| c.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if !m.is_static && member_name(&m.key).as_deref() == Some(name)));
        if root.ends_with("Error") && ["message", "name"].iter().any(|x| has(c, x)) && !has(c, "toString") {
            // The one of `Error` asks no getters.
            let span = c.span;
            let this = |name: &str| {
                let prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), span));
                ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::This(ast::ThisExpr { span })), prop })
            };
            let value = super::this::call("__errorLine", vec![this("name"), this("message")], span);
            let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(value)) })], ..Default::default() };
            let function = Box::new(ast::Function { span, body: Some(body), ..Default::default() });
            let key = ast::PropName::Ident(ast::IdentName::new("toString".into(), span));
            c.body.push(ast::ClassMember::Method(ast::ClassMethod { span, key, function, kind: ast::MethodKind::Method, ..Default::default() }));
        }
        for m in &mut c.body {
            let ast::ClassMember::Method(m) = m else { continue };
            if m.is_static || m.kind != ast::MethodKind::Method {
                continue;
            }
            let name = member_name(&m.key);
            if name.as_deref() == Some("toString") && m.function.params.is_empty() && !m.function.is_async && !m.function.is_generator {
                // So does the one that it overrides.
                m.function.return_type = Some(Box::new(ast::TsTypeAnn { span: m.span, type_ann: keyword(ast::TsKeywordTypeKind::TsStringKeyword, m.span) }));
                m.function.body.iter_mut().for_each(|b| b.stmts.visit_mut_with(&mut Strings));
                continue;
            }
            let Some((n, ret)) = name.and_then(|k| overridden(root, &k, m.span)) else { continue };
            // With other parameters it is an error (`classes.rs`).
            if m.function.params.len() == n {
                for p in &mut m.function.params {
                    if let ast::Pat::Ident(p) = &mut p.pat {
                        p.type_ann = ann(ast::TsKeywordTypeKind::TsAnyKeyword, m.span);
                    }
                }
                m.function.return_type = Some(Box::new(ast::TsTypeAnn { span: m.span, type_ann: ret }));
            }
        }
        let n = match &*i.sym {
            "Map" | "WeakMap" => 2,
            "Set" | "WeakSet" => 1,
            _ => return,
        };
        if c.super_type_params.is_none() {
            let params = (0..n).map(|_| keyword(ast::TsKeywordTypeKind::TsAnyKeyword, i.span)).collect();
            c.super_type_params = Some(Box::new(ast::TsTypeParamInstantiation { span: i.span, params }));
        }
    }
}

/// The names of the classes that others extend.
struct Extended(HashSet<String>);

impl Visit for Extended {
    fn visit_class(&mut self, c: &ast::Class) {
        if let Some(ast::Expr::Ident(i)) = c.super_class.as_deref() {
            self.0.insert(i.sym.to_string());
        }
        c.visit_children_with(self);
    }
}

impl Plainer {
    /// How many arguments a function of the language takes that is no value
    /// here, 0 for any number.
    fn takes(&self, e: &ast::Expr) -> Option<usize> {
        match e {
            ast::Expr::Ident(i) if !self.declared.contains(&*i.sym) => match &*i.sym {
                "parseInt" => Some(2),
                "parseFloat" | "isNaN" | "isFinite" | "encodeURIComponent" | "decodeURIComponent" | "encodeURI" | "decodeURI" | "escape" | "unescape" | "atob" | "btoa" => Some(1),
                _ => None,
            },
            ast::Expr::Member(m) => match &*m.obj {
                ast::Expr::Ident(o) if !self.declared.contains(&*o.sym) => match (&*o.sym, member_prop(m)) {
                    ("Math", "max" | "min" | "hypot") | ("String", "fromCharCode") => Some(0),
                    ("Math", "atan2" | "pow" | "imul") | ("Number", "parseInt") => Some(2),
                    ("Math", "random") => None,
                    ("Math", f) if f.starts_with(|c: char| c.is_ascii_lowercase()) => Some(1),
                    ("Object", "keys" | "values" | "entries" | "fromEntries" | "freeze") => Some(1),
                    ("Object", "is") => Some(2),
                    ("JSON", "stringify" | "parse") | ("Array", "isArray") => Some(1),
                    ("Number", "isInteger" | "isNaN" | "isFinite" | "isSafeInteger" | "parseFloat") => Some(1),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    /// `Array.isArray(...xs)` as `Array.isArray([...xs][0])`: such functions
    /// of the language are compiled with each of their arguments.
    fn each_of(&self, c: &ast::CallExpr) -> Option<ast::Expr> {
        let ast::Callee::Expr(f) = &c.callee else { return None };
        if !c.args.iter().any(|a| a.spread.is_some()) {
            return None;
        }
        if super::is_member(&c.callee, "Object", "assign") && !self.declared.contains("Object") && c.args[0].spread.is_some() {
            let span = c.span;
            // `Object.assign(xs[0], ...xs.slice(1))`, whose objects are known.
            if let ([a], ast::Expr::Ident(xs)) = (&c.args[..], super::strip(&c.args[0].expr)) {
                let of = |prop: ast::MemberProp| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ast::Expr::Ident(xs.clone())), prop });
                let first = of(ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(super::library::number(0.0, span)) }));
                let slice = ast::Callee::Expr(Box::new(of(ast::MemberProp::Ident(ast::IdentName::new("slice".into(), span)))));
                let left = ast::Expr::Call(ast::CallExpr { span, callee: slice, args: vec![super::records::arg(super::library::number(1.0, span))], ..Default::default() });
                let args = vec![super::records::arg(first), ast::ExprOrSpread { expr: Box::new(left), ..a.clone() }];
                return Some(ast::Expr::Call(ast::CallExpr { args, ..c.clone() }));
            }
            let all = ast::Expr::Array(ast::ArrayLit { span: c.span, elems: c.args.iter().cloned().map(Some).collect() });
            return Some(super::this::call("__assignList", vec![all], c.span));
        }
        let n = match &**f {
            ast::Expr::Ident(i) if self.declared.contains(&*i.sym) => return None,
            ast::Expr::Ident(i) if matches!(&*i.sym, "String" | "Number" | "Boolean" | "BigInt" | "Symbol") => 1,
            f if super::is_member(&c.callee, "JSON", "stringify") && self.takes(f).is_some() => 3,
            f if super::is_member(&c.callee, "JSON", "parse") && self.takes(f).is_some() => 2,
            f if super::is_member(&c.callee, "Array", "from") && !self.declared.contains("Array") && f.is_member() => 2,
            f => self.takes(f).filter(|n| *n > 0)?,
        };
        let span = c.span;
        let all = ast::Expr::Array(ast::ArrayLit { span, elems: c.args.iter().cloned().map(Some).collect() });
        let quiet = c.args.iter().all(|a| matches!(super::strip(&a.expr), ast::Expr::Ident(_) | ast::Expr::Lit(_)));
        // The list is made once for each.
        if n > 1 && !quiet {
            return None;
        }
        // `String()` is not `String(undefined)`.
        let bare = matches!(&**f, ast::Expr::Ident(i) if matches!(&*i.sym, "String" | "Number"));
        let at = |i: usize| super::this::call(if bare { "__firstOr" } else { "__nthOf" }, vec![all.clone(), if bare { super::records::text(&f.as_ident().expect("just checked").sym, span) } else { super::library::number(i as f64, span) }], span);
        let args = (0..n).map(|i| super::records::arg(at(i))).collect();
        Some(ast::Expr::Call(ast::CallExpr { args, ..c.clone() }))
    }

    /// `f.call(t, 1)` as `f(1)`, `f.apply(t, xs)` as `f(...xs)`, and
    /// `f.bind(t, 1)` as `(...a) => f(1, ...a)`, where `f` has no use for
    /// `t`: it is the object that `f` is read from, or `f` is a name, as only
    /// methods have a `this`.
    fn with_this(&self, c: &mut ast::CallExpr) -> Option<ast::Expr> {
        let ast::Callee::Expr(callee) = &c.callee else { return None };
        let ast::Expr::Member(m) = &**callee else { return None };
        let ast::MemberProp::Ident(how) = &m.prop else { return None };
        let how = &*how.sym;
        // `Array.prototype.slice.call(x)` whatever other methods there are.
        let known = |e: &ast::Expr| match e {
            ast::Expr::Member(f) => match &*f.obj {
                ast::Expr::Array(a) => a.elems.is_empty(),
                ast::Expr::Member(p) => member_prop(p) == "prototype" && matches!(&*p.obj, ast::Expr::Ident(i) if super::by_name::methods(&i.sym, true).contains(&&*member_prop(f)) && !self.declared.contains(&*i.sym)),
                _ => false,
            },
            _ => false,
        };
        // `xs.push.apply(xs, ys)`
        let of_array = |f: &ast::Expr| match (f, c.args.first()) {
            (ast::Expr::Member(f), Some(a)) => super::by_name::methods("Array", true).contains(&&*member_prop(f)) && plain(&f.obj) && same_name(&a.expr, &f.obj),
            _ => false,
        };
        if !matches!(how, "call" | "apply" | "bind") || self.own.contains(how) && !known(&m.obj) && !of_array(&m.obj) {
            return None;
        }
        if c.args.iter().any(|a| a.spread.is_some()) {
            // `f.bind(t, ...xs)`
            if how != "bind" || c.args[0].spread.is_some() {
                return None;
            }
            let elems = c.args[1..].iter().cloned().map(Some).collect();
            let first = ast::Expr::Array(ast::ArrayLit { span: c.span, elems });
            return Some(super::this::call("__bindThis", vec![(*m.obj).clone(), (*c.args[0].expr).clone(), first], c.span));
        }
        let this = c.args.first().map(|a| &*a.expr);
        // `[].slice.call(x, 1)` as `x.slice(1)`, and what an object is.
        if let (ast::Expr::Member(f), "call" | "apply", Some(this)) = (&*m.obj, how, this) {
            let of = match &*f.obj {
                ast::Expr::Array(a) if a.elems.is_empty() => "Array",
                ast::Expr::Object(o) if o.props.is_empty() => "Object",
                ast::Expr::Member(p) if member_prop(p) == "prototype" => match &*p.obj {
                    ast::Expr::Ident(i) if !self.declared.contains(&*i.sym) => &*i.sym,
                    _ => "",
                },
                _ => "",
            };
            if let ("Object", "hasOwnProperty" | "propertyIsEnumerable", ast::Expr::Member(p), Some(name)) = (of, &*member_prop(f), this, c.args.get(1)) {
                if member_prop(p) == "prototype" && matches!(&*p.obj, ast::Expr::Ident(i) if &*i.sym == "Object" && !self.declared.contains(&*i.sym)) {
                    let has = if member_prop(f) == "hasOwnProperty" { "__ofObject" } else { "__never" };
                    return Some(super::this::call(has, vec![(*name.expr).clone()], c.span));
                }
            }
            // Of any object, also one with a method of that name.
            if let ("Object", "hasOwnProperty" | "propertyIsEnumerable", "call", [_, _]) = (of, &*member_prop(f), how, &c.args[..]) {
                let on = |name: &str| ast::IdentName::new(name.into(), f.span);
                let object = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("Object".into(), f.span)));
                let has = ast::Expr::Member(ast::MemberExpr { span: f.span, obj: object, prop: ast::MemberProp::Ident(on("hasOwn")) });
                return Some(ast::Expr::Call(ast::CallExpr { span: c.span, callee: ast::Callee::Expr(Box::new(has)), args: c.args.clone(), ..Default::default() }));
            }
            let callee = match (of, member_prop(f)) {
                ("Object", "toString") => Some(ast::Expr::Ident(ast::Ident::new_no_ctxt("__tag".into(), f.span))),
                // Those that change an array only work on one here.
                ("Array", "at" | "every" | "filter" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flatMap" | "forEach" | "includes" | "indexOf" | "join" | "lastIndexOf" | "map" | "reduce" | "reduceRight" | "slice" | "some") => {
                    let obj = Box::new(super::this::call("__arrayLike", vec![this.clone()], f.span));
                    Some(ast::Expr::Member(ast::MemberExpr { span: f.span, obj, prop: f.prop.clone() }))
                }
                // On an array, or on an object with a length.
                ("Array", "push" | "pop" | "shift" | "unshift") => {
                    let mut args = c.args[1..].to_vec();
                    if how == "apply" {
                        if args.len() > 1 {
                            return None;
                        }
                        args.iter_mut().for_each(|a| a.spread = Some(c.span));
                    }
                    let name = super::records::text(&member_prop(f), f.span);
                    let first = [name, this.clone()].map(super::records::arg);
                    let callee = ast::Callee::Expr(Box::new(super::records::ident("__onLike", f.span)));
                    return Some(ast::Expr::Call(ast::CallExpr { span: c.span, callee, args: first.into_iter().chain(args).collect(), ..Default::default() }));
                }
                // These only work on their own class.
                ("String" | "Number" | "Boolean" | "Symbol", "valueOf" | "toString") | ("Map" | "Set" | "WeakMap" | "WeakSet" | "Date", _) if super::builtin_protos::branded(of, this).is_some() => {
                    let is = super::builtin_protos::branded(of, this).expect("it was there");
                    let obj = Box::new(super::this::call("__branded", vec![this.clone(), is, super::records::text(of, f.span), super::records::text(&member_prop(f), f.span)], f.span));
                    Some(ast::Expr::Member(ast::MemberExpr { span: f.span, obj, prop: f.prop.clone() }))
                }
                ("Array" | "String" | "RegExp" | "Symbol" | "Map" | "Set" | "WeakMap" | "WeakSet" | "Date" | "Number" | "Boolean" | "Promise" | "Uint8Array", _) | ("Object", "hasOwnProperty") => Some(ast::Expr::Member(ast::MemberExpr { span: f.span, obj: Box::new(this.clone()), prop: f.prop.clone() })),
                _ => None,
            };
            if let Some(callee) = callee {
                let from = !matches!(callee, ast::Expr::Ident(_)) as usize;
                let mut args = c.args[from..].to_vec();
                if how == "apply" {
                    if from == 0 || args.len() > 1 {
                        return None;
                    }
                    args.iter_mut().for_each(|a| a.spread = Some(c.span));
                }
                return Some(ast::Expr::Call(ast::CallExpr { span: c.span, callee: ast::Callee::Expr(Box::new(callee)), args, ..Default::default() }));
            }
        }
        let of = |f: &ast::MemberExpr| this.is_some_and(|t| plain(&f.obj) && same_name(t, &f.obj) || stores_in(&f.obj, t));
        let same = matches!(&*m.obj, ast::Expr::Member(f) if of(f));
        // Bound, it is called later without its object.
        let same = same && how != "bind";
        let fits = match &*m.obj {
            ast::Expr::Ident(_) => this.is_none_or(|t| plain(t) || matches!(t, ast::Expr::Lit(_))),
            f if self.takes(f).is_some() => true,
            ast::Expr::Member(f) => of(f) && (how != "bind" || plain(&f.obj)),
            _ => false,
        };
        if how == "bind" && c.args.len() == 1 && matches!(&*m.obj, ast::Expr::Member(f) if of(f) && plain(&f.obj)) {
            return Some(super::this::call(super::method_objects::BOUND, vec![(*m.obj).clone()], c.span));
        }
        // A function that is computed, such as `(o.f ?? o.g).bind(o)`.
        let computed = !fits && how == "bind" && !matches!(&*m.obj, ast::Expr::Ident(_));
        if computed || self.this.any() && !same && self.takes(&m.obj).is_none() && !self.this.without(&m.obj) {
            // The function may take its `this`.
            let span = c.span;
            let mut args = c.args.iter().map(|a| (*a.expr).clone());
            let this = args.next().unwrap_or_else(|| ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span)));
            let array = |all: Vec<ast::Expr>| {
                let elems = all.into_iter().map(|e| Some(ast::ExprOrSpread { spread: None, expr: Box::new(e) })).collect();
                ast::Expr::Array(ast::ArrayLit { span, elems })
            };
            let (name, args) = match how {
                "call" => ("__callThis", array(args.collect())),
                "apply" => ("__callThis", args.next().map_or(array(Vec::new()), |list| super::this::call("__itemsOf", vec![list], m.span))),
                _ => ("__bindThis", array(args.collect())),
            };
            return Some(super::this::call(name, vec![(*m.obj).clone(), this, args], span));
        }
        if !fits {
            return None;
        }
        let (span, f) = (c.span, m.obj.clone());
        let mut args: Vec<ast::ExprOrSpread> = c.args.iter().skip(1).cloned().collect();
        let call = |args| ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(f.clone()), args, ..Default::default() });
        match how {
            "call" => Some(call(args)),
            "apply" => {
                args.truncate(1);
                args.iter_mut().for_each(|a| a.spread = Some(span));
                Some(call(args))
            }
            _ if args.is_empty() => Some((*f).clone()),
            _ if args.iter().all(|a| plain(&a.expr) || matches!(&*a.expr, ast::Expr::Lit(_))) => {
                let id = ast::Ident::new_no_ctxt("%a".into(), span);
                args.push(ast::ExprOrSpread { spread: Some(span), expr: Box::new(ast::Expr::Ident(id.clone())) });
                let rest = ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(id.into())), type_ann: any_array(span) });
                let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(call(args))));
                Some(ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![rest], body, ..Default::default() }))
            }
            // The arguments are computed now.
            "bind" => {
                let elems = args.into_iter().map(Some).collect();
                let this = ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span));
                Some(super::this::call("__bindThis", vec![*f, this, ast::Expr::Array(ast::ArrayLit { span, elems })], span))
            }
            _ => None,
        }
    }
}

/// Whether `e` can be computed twice.
pub(super) fn plain(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::Ident(_) | ast::Expr::This(_) => true,
        ast::Expr::Member(m) => plain(&m.obj) && matches!(m.prop, ast::MemberProp::Ident(_) | ast::MemberProp::PrivateName(_)),
        _ => false,
    }
}

impl VisitMut for Plainer {
    /// `[1, , 3]` as `[1, __hole(), 3]` (`gaps.rs`).
    fn visit_mut_array_lit(&mut self, a: &mut ast::ArrayLit) {
        for x in a.elems.iter_mut().filter(|x| x.is_none()) {
            *x = Some(super::records::arg(super::this::call("__hole", Vec::new(), a.span)));
        }
        a.visit_mut_children_with(self);
    }

    /// `const { log } = console` as `const log = console.log`, and the same
    /// for `Math` and others that are no objects here.
    fn visit_mut_var_declarators(&mut self, ds: &mut Vec<ast::VarDeclarator>) {
        for d in std::mem::take(ds) {
            let names = match (&d.name, d.init.as_deref()) {
                (ast::Pat::Object(o), Some(ast::Expr::Ident(c))) if matches!(&*c.sym, "console" | "Math" | "Object" | "JSON" | "Number") && !self.own.contains(&*c.sym) => {
                    let name = |p: &ast::ObjectPatProp| match p {
                        ast::ObjectPatProp::Assign(a) if a.value.is_none() => Some((a.key.sym.to_string(), a.key.id.clone())),
                        ast::ObjectPatProp::KeyValue(kv) => Some((member_name(&kv.key)?, kv.value.as_ident()?.id.clone())),
                        _ => None,
                    };
                    o.props.iter().map(name).collect::<Option<Vec<_>>>()
                }
                _ => None,
            };
            let Some(names) = names else {
                ds.push(d);
                continue;
            };
            let of = d.init.expect("just checked");
            ds.extend(names.into_iter().map(|(x, id)| {
                let span = id.span;
                let init = ast::MemberExpr { span, obj: of.clone(), prop: ast::MemberProp::Ident(ast::IdentName::new(x.into(), span)) };
                ast::VarDeclarator { span, name: ast::Pat::Ident(id.into()), init: Some(Box::new(ast::Expr::Member(init))), definite: false }
            }));
        }
        ds.visit_mut_children_with(self);
    }

    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        p.visit_mut_children_with(self);
        // `f: function () {}` is the method `f() {}`, which has a `this`.
        let ast::Prop::KeyValue(kv) = p else { return };
        if let ast::Expr::Fn(ast::FnExpr { ident, function }) = &mut *kv.value {
            if ident.as_ref().is_some_and(|i| super::desugar::uses(&**function, &i.sym)) {
                return;
            }
            *p = ast::Prop::Method(ast::MethodProp { key: kv.key.clone(), function: std::mem::take(function) });
        }
    }

    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        // `x["name"](a)` as `x.name(a)`.
        if let ast::Callee::Expr(f) = c {
            if let ast::Expr::Member(m) = &mut **f {
                let name = match &m.prop {
                    ast::MemberProp::Computed(k) => match &*k.expr {
                        ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
                        _ => None,
                    },
                    _ => None,
                };
                let plain = |n: &String| n.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$') && n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$');
                if let Some(name) = name.filter(plain) {
                    m.prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), m.prop.span()));
                }
            }
        }
        if !matches!(c, ast::Callee::Expr(f) if super::desugar::is_console(f) || self.takes(f).is_some()) {
            c.visit_mut_children_with(self);
        }
    }

    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let pats = f.params.iter().map(|p| p.pat.clone()).collect();
        if let Ok(rest) = with_arguments(pats, &mut f.body, f.span) {
            f.params = vec![ast::Param { span: f.span, decorators: Vec::new(), pat: rest }];
        }
        f.visit_mut_children_with(self);
    }

    /// `new this()` in a static method makes what the class makes, if no
    /// other class has the method.
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        if !self.extended.contains(&*c.ident.sym) {
            for m in &mut c.class.body {
                match m {
                    ast::ClassMember::Method(m) if m.is_static => m.function.body.visit_mut_with(&mut Made(&c.ident)),
                    _ => {}
                }
            }
        }
        c.visit_mut_children_with(self);
    }

    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        let pats = c.params.iter().filter_map(|p| match p {
            ast::ParamOrTsParamProp::Param(p) => Some(p.pat.clone()),
            _ => None,
        });
        if let Ok(rest) = with_arguments(pats.collect(), &mut c.body, c.span) {
            c.params = vec![ast::ParamOrTsParamProp::Param(ast::Param { span: c.span, decorators: Vec::new(), pat: rest })];
        }
        c.visit_mut_children_with(self);
    }

    /// `catch ({ message }) { ... }` as `catch (e) { const { message } = e; ... }`.
    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        if let Some(p @ (ast::Pat::Object(_) | ast::Pat::Array(_))) = &mut c.param {
            let span = p.span();
            let id = ast::Ident::new_no_ctxt(format!("%c{}", span.lo.0).into(), span);
            let name = std::mem::replace(p, ast::Pat::Ident(id.clone().into()));
            let d = ast::VarDeclarator { span, name, init: Some(Box::new(ast::Expr::Ident(id))), definite: false };
            let v = ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() };
            c.body.stmts.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(v))));
        }
        c.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::Object(o) = e {
            if super::idle::bare(o) {
                self.bare.insert(o.span.lo.0);
            }
        }
        super::desugar::reflect(e);
        // A method that is read from an object always has its `this`, so
        // `this.f = this.f.bind(this)` does nothing.
        if let ast::Expr::Assign(a) = e {
            if let (ast::AssignOp::Assign, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to)), ast::Expr::Call(c)) = (a.op, &a.left, &*a.right) {
                let bound = match &c.callee {
                    ast::Callee::Expr(f) => match &**f {
                        ast::Expr::Member(m) if c.args.len() == 1 && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "bind") => Some(&m.obj),
                        _ => None,
                    },
                    _ => None,
                };
                let same = !super::base::on() && bound.is_some_and(|f| same_name(&ast::Expr::Member(to.clone()), f) && self.own.contains(member_prop(to)));
                if same && same_name(&to.obj, &c.args[0].expr) {
                    *e = ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), a.span));
                    return;
                }
            }
        }
        if super::desugar::is_console(e) {
            // As a value, it takes any number of arguments.
            let (span, id) = (e.span(), ast::Ident::new_no_ctxt("%a".into(), e.span()));
            let all = ast::ExprOrSpread { spread: Some(span), expr: Box::new(ast::Expr::Ident(id.clone())) };
            let callee = ast::Callee::Expr(Box::new(e.clone()));
            let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(ast::Expr::Call(ast::CallExpr { span, callee, args: vec![all], ..Default::default() }))));
            let rest = ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(id.into())), type_ann: any_array(span) });
            *e = ast::Expr::Arrow(ast::ArrowExpr { span, params: vec![rest], body, ..Default::default() });
            return;
        }
        while let ast::Expr::Call(c) = e {
            let Some(new) = self.with_this(c) else { break };
            *e = new;
        }
        if let ast::Expr::Call(c) = e {
            if let Some(new) = self.each_of(c) {
                *e = new;
            }
        }
        // `Math.max` as `(...a) => Math.max(...a)`, and `parseInt` as
        // `(a, b) => parseInt(a, b)`.
        if let Some(n) = self.takes(e) {
            let span = e.span();
            let name = |i: usize| ast::Ident::new_no_ctxt(format!("%a{i}").into(), span);
            let args = (0..n.max(1)).map(|i| ast::ExprOrSpread { spread: (n == 0).then_some(span), expr: Box::new(ast::Expr::Ident(name(i))) }).collect();
            let params = match n {
                0 => vec![ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(name(0).into())), type_ann: any_array(span) })],
                n => (0..n).map(|i| ast::Pat::Ident(name(i).into())).collect(),
            };
            let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(e.clone())), args, ..Default::default() };
            let body = Box::new(ast::ArrowFunctionBody::Expr(Box::new(ast::Expr::Call(call))));
            *e = ast::Expr::Arrow(ast::ArrowExpr { span, params, body, ..Default::default() });
            return;
        }
        // A name that is nowhere declared has no type.
        if let ast::Expr::Unary(ast::UnaryExpr { op: ast::UnaryOp::TypeOf, arg, span }) = e {
            if self.takes(arg).is_some() {
                *e = super::records::text("function", *span);
                return;
            }
            if let ast::Expr::Ident(i) = &**arg {
                let what = match &*i.sym {
                    n if self.declared.contains(n) => None,
                    "globalThis" | "process" | "Intl" | "JSON" | "Math" | "Reflect" | "Atomics" | "console" | "performance" => Some("object"),
                    "Object" | "Function" | "Array" | "String" | "Number" | "Boolean" | "Symbol" | "BigInt" | "Proxy" | "Promise" | "Date" | "RegExp" | "Map" | "Set" | "WeakMap" | "WeakSet"
                    | "WeakRef" | "Error" | "TypeError" | "RangeError" | "SyntaxError" | "ArrayBuffer" | "DataView" | "Uint8Array" | "Float64Array" | "Int32Array" | "BigInt64Array" | "BigUint64Array" | "Buffer" | "URL" | "URLSearchParams"
                    | "TextEncoder" | "TextDecoder" | "AbortController" | "AbortSignal" | "EventTarget" | "Event" | "CustomEvent" | "structuredClone" | "queueMicrotask" | "setTimeout" | "setInterval" | "setImmediate" | "clearTimeout" | "clearInterval" => Some("function"),
                    _ => None,
                };
                if let Some(what) = what {
                    *e = super::records::text(what, *span);
                    return;
                }
            }
        }
        e.visit_mut_children_with(self);
        // `x.f?.(1)` as `x.f == null ? undefined : x.f(1)`.
        if let ast::Expr::OptChain(o) = e {
            let ast::OptChainBase::Call(c) = &mut *o.base else { return };
            if !o.optional || !matches!(&*c.callee, ast::Expr::Member(m) if plain(&m.obj)) {
                return;
            }
            let span = o.span;
            let null = Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span })));
            let test = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEq, left: c.callee.clone(), right: null }));
            let cons = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span)));
            let args = std::mem::take(&mut c.args);
            let alt = Box::new(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(c.callee.clone()), args, ..Default::default() }));
            *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Cond(ast::CondExpr { span, test, cons, alt })) });
            return;
        }
        let ast::Expr::Call(c) = e else { return };
        // `xs.forEach(f, t)`: `f` gets `t` as its `this`.
        if let (true, ast::Callee::Expr(f), [_, _]) = (self.this.any(), &c.callee, &c.args[..]) {
            let each = |m: &ast::MemberExpr| matches!(member_prop(m), "forEach" | "map" | "filter" | "some" | "every" | "find" | "findIndex" | "flatMap") && !self.own.contains(member_prop(m));
            // A class of the program has such a method, too: `xs.map(this.f, this)`
            // is the same for both with a function that knows its object.
            let named = matches!(&**f, ast::Expr::Member(m) if matches!(member_prop(m), "forEach" | "map" | "filter" | "some" | "every" | "find" | "findIndex" | "flatMap") && !each(m));
            if named && matches!(&*c.args[0].expr, ast::Expr::Member(f) if plain(&f.obj) && same_name(&c.args[1].expr, &f.obj)) {
                let f = &mut c.args[0].expr;
                **f = super::this::call(super::method_objects::BOUND, vec![(**f).clone()], f.span());
            } else if named && super::base::on() && !matches!(&*c.args[0].expr, ast::Expr::Arrow(_)) && c.args.iter().all(|a| a.spread.is_none()) {
                // Which of them it is shows when it runs.
                let ast::Expr::Member(m) = &**f else { unreachable!() };
                let args = [&m.obj, &c.args[0].expr, &c.args[1].expr].map(|e| (**e).clone()).to_vec();
                *e = super::this::call(&format!("__each_{}", member_prop(m)), args, c.span);
                return;
            }
            if matches!(&**f, ast::Expr::Member(m) if each(m)) && !matches!(&*c.args[0].expr, ast::Expr::Arrow(_)) {
                let (this, span) = (*c.args.pop().expect("two").expr, c.span);
                let f = &mut c.args[0].expr;
                **f = super::this::call("__bindThis", vec![(**f).clone(), this, ast::Expr::Array(ast::ArrayLit { span, elems: Vec::new() })], f.span());
            }
        }
        // `s.replace(x, f)` puts what `f` gives there as a string.
        if let (ast::Callee::Expr(f), [_, by]) = (&c.callee, &mut c.args[..]) {
            if matches!(&**f, ast::Expr::Member(m) if matches!(member_prop(m), "replace" | "replaceAll")) {
                match &mut *by.expr {
                    ast::Expr::Arrow(f) => match &mut *f.body {
                        ast::ArrowFunctionBody::Expr(e) => as_string(e),
                        ast::ArrowFunctionBody::FunctionBody(b) => b.stmts.visit_mut_with(&mut Strings),
                    },
                    ast::Expr::Fn(f) => f.function.body.iter_mut().for_each(|b| b.stmts.visit_mut_with(&mut Strings)),
                    _ => {}
                }
            }
        }
        let ast::Callee::Expr(f) = &mut c.callee else { return };
        if super::is_member(&ast::Callee::Expr(f.clone()), "Object", "getOwnPropertyNames") {
            **f = ast::Expr::Ident(ast::Ident::new_no_ctxt("__ownNames".into(), f.span()));
        }
        // `Array.from({ length: n })` as `new Array(n).fill(undefined)`.
        if let (true, [ast::ExprOrSpread { spread: None, expr }]) = (super::is_member(&c.callee, "Array", "from"), &c.args[..]) {
            if let ast::Expr::Object(ast::ObjectLit { props, .. }) = &**expr {
                if let [ast::PropOrSpread::Prop(p)] = &props[..] {
                    let n = match &**p {
                        ast::Prop::KeyValue(kv) if member_name(&kv.key).as_deref() == Some("length") => Some(kv.value.clone()),
                        ast::Prop::Shorthand(i) if &*i.sym == "length" => Some(Box::new(ast::Expr::Ident(i.clone()))),
                        _ => None,
                    };
                    if let Some(n) = n {
                        // By the span the types of each are known.
                        let (whole, span) = (c.span, expr.span());
                        let id = |n: &str| Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(n.into(), span)));
                        let new = ast::NewExpr { span, callee: id("Array"), args: Some(vec![ast::ExprOrSpread { spread: None, expr: n }]), ..Default::default() };
                        let from = match &c.callee {
                            ast::Callee::Expr(f) => f.as_member().map_or(whole, |m| m.prop.span()),
                            _ => whole,
                        };
                        let prop = ast::MemberProp::Ident(ast::IdentName::new("fill".into(), from));
                        let fill = ast::MemberExpr { span: whole, obj: Box::new(ast::Expr::New(new)), prop };
                        let args = vec![ast::ExprOrSpread { spread: None, expr: id("undefined") }];
                        *e = ast::Expr::Call(ast::CallExpr { span: whole, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(fill))), args, ..Default::default() });
                        return;
                    }
                }
            }
        }
        if super::is_member(&c.callee, "Object", "getOwnPropertySymbols") && c.args.len() == 1 && c.args[0].spread.is_none() {
            *e = super::this::call("__symbolsOf", vec![(*c.args[0].expr).clone()], c.span);
            return;
        }
        let ast::Callee::Expr(f) = &c.callee else { return };
        // `Object.create(null)` as `{}`, and see below.
        if super::is_member(&c.callee, "Object", "create") && matches!(&c.args[..], [a] if matches!(&*a.expr, ast::Expr::Lit(ast::Lit::Null(_)))) {
            self.bare.insert(c.span.lo.0);
            *e = ast::Expr::Object(ast::ObjectLit { span: c.span, props: Vec::new() });
            return;
        }
        match &**f {
            ast::Expr::Ident(i) if &*i.sym == "Array" => {
                *e = ast::Expr::New(ast::NewExpr { span: c.span, callee: f.clone(), args: Some(std::mem::take(&mut c.args)), ..Default::default() });
            }
            ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "apply") && c.args.len() == 2 && c.args.iter().all(|a| a.spread.is_none()) => {
                if matches!(&*m.obj, ast::Expr::Member(g) if matches!(&*g.obj, ast::Expr::Ident(i) if &*i.sym == "Math")) {
                    let xs = c.args.remove(1);
                    c.args = vec![ast::ExprOrSpread { spread: Some(c.span), expr: xs.expr }];
                    c.callee = ast::Callee::Expr(m.obj.clone());
                }
            }
            _ => {}
        }
    }
}
