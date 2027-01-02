//! `this` of functions in JavaScript that are no methods of a class. The
//! caller leaves it in the variable `__this` of the library, but only if the
//! function takes it (`__giveThis`), and the function takes it first of all:
//! `const %this = __takeThis()`. Methods of an object literal know their
//! object, and are only rewritten if they can become methods of another.

use std::collections::{HashMap, HashSet};

use swc_common::{BytePos, Span};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// In the number of a function in `names.rs`: it takes its `this`.
pub(super) const TAKES: usize = 4 << 16;

/// Is in the table of functions if the JavaScript of the program calls no
/// function with a `this`: a method that is a value has to know its object.
pub(super) const NOT_GIVEN: u32 = u32::MAX - 11;
/// Where the functions are that the compiler makes around others, which take
/// a `this` to pass it on.
pub(super) const AROUND: Span = Span { lo: BytePos(u32::MAX - 9), hi: BytePos(u32::MAX - 9) };

pub(super) const NAME: &str = "%this";

pub(super) type Stored = HashMap<String, HashSet<Option<String>>>;

/// What a program does with methods.
#[derive(Default)]
struct Uses {
    /// The names of properties that are read and not called.
    values: HashSet<String>,
    /// Variables whose properties are copied to other objects, and whether
    /// those of other values are.
    copied: HashSet<String>,
    others: bool,
    /// Whether it goes through the keys of objects, which can copy any of
    /// them.
    keys: bool,
    /// The names that are stored in properties of a variable, with `None` for
    /// those that are computed.
    stored: Stored,
    /// The classes, the variables that each class is given, and those that
    /// classes from elsewhere are given.
    classes: HashSet<String>,
    given_to: HashMap<String, HashSet<String>>,
    given: HashSet<String>,
    /// Functions that are declared, with and without a `this`.
    with: HashSet<String>,
    without: HashSet<String>,
}

impl Uses {
    fn copies(&mut self, e: &ast::Expr) {
        match super::strip(e) {
            ast::Expr::Ident(i) => _ = self.copied.insert(i.sym.to_string()),
            ast::Expr::Object(_) | ast::Expr::Lit(_) => {}
            _ => self.others = true,
        }
    }
}

impl Visit for Uses {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.classes.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        if let ast::Expr::Ident(c) = super::strip(&n.callee) {
            let names = n.args.iter().flatten().filter_map(|a| super::strip(&a.expr).as_ident()).map(|i| i.sym.to_string());
            self.given_to.entry(c.sym.to_string()).or_default().extend(names);
        }
        n.visit_children_with(self);
    }
    fn visit_callee(&mut self, c: &ast::Callee) {
        match c {
            ast::Callee::Expr(f) => match &**f {
                ast::Expr::Member(m) => {
                    m.obj.visit_with(self);
                    if let ast::MemberProp::Computed(c) = &m.prop {
                        c.visit_with(self);
                    }
                }
                f => f.visit_with(self),
            },
            c => c.visit_children_with(self),
        }
    }
    fn visit_member_prop(&mut self, p: &ast::MemberProp) {
        if let ast::MemberProp::Ident(i) = p {
            self.values.insert(i.sym.to_string());
        }
        p.visit_children_with(self);
    }
    // A variable or parameter with the name of a function can hold any other.
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.with.insert(i.id.sym.to_string());
    }
    // What is stored in is not read.
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Member(m) => {
                if let ast::Expr::Ident(i) = super::strip(&m.obj) {
                    let key = match &m.prop {
                        ast::MemberProp::Ident(p) => Some(p.sym.to_string()),
                        ast::MemberProp::Computed(c) => match &*c.expr {
                            ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
                            _ => None,
                        },
                        ast::MemberProp::PrivateName(_) => None,
                    };
                    self.stored.entry(i.sym.to_string()).or_default().insert(key);
                }
                m.obj.visit_with(self);
                if let ast::MemberProp::Computed(c) = &m.prop {
                    c.visit_with(self);
                }
            }
            t => t.visit_children_with(self),
        }
    }
    fn visit_object_pat_prop(&mut self, p: &ast::ObjectPatProp) {
        match p {
            ast::ObjectPatProp::Assign(a) => _ = self.values.insert(a.key.id.sym.to_string()),
            ast::ObjectPatProp::KeyValue(kv) => self.values.extend(super::objects::prop_name(&kv.key)),
            ast::ObjectPatProp::Rest(_) => {}
        }
        p.visit_children_with(self);
    }
    fn visit_spread_element(&mut self, s: &ast::SpreadElement) {
        self.copies(&s.expr);
        s.visit_children_with(self);
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if ["assign", "create", "setPrototypeOf", "defineProperty", "defineProperties"].iter().any(|n| super::is_member(&c.callee, "Object", n)) {
            c.args.iter().for_each(|a| self.copies(&a.expr));
            // Another object is the `this` of the methods of these.
            self.others |= !super::is_member(&c.callee, "Object", "assign") && c.args.iter().any(|a| matches!(super::strip(&a.expr), ast::Expr::Object(_)));
        }
        self.keys |= ["keys", "entries", "getOwnPropertyNames", "getOwnPropertyDescriptor", "getOwnPropertyDescriptors"].iter().any(|n| super::is_member(&c.callee, "Object", n));
        c.visit_children_with(self);
    }
    fn visit_for_in_stmt(&mut self, s: &ast::ForInStmt) {
        self.keys = true;
        s.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        let to = if takes(&f.function) { &mut self.with } else { &mut self.without };
        to.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
}

/// `this`, but not that of functions inside.
struct Found(bool);

impl Visit for Found {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// The names `x` in `this.x`, but not in functions inside.
#[derive(Default)]
struct OfThis(HashSet<String>);

impl Visit for OfThis {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if let (ast::Expr::This(_), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
            self.0.insert(p.sym.to_string());
        }
        m.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Whether an object literal, the value of `name` if it has one, has methods
/// with a `this` and gets properties that are not written in it.
pub(super) fn grows(o: &ast::ObjectLit, stored: Option<&HashSet<Option<String>>>) -> bool {
    let mut own = HashSet::new();
    let mut used = OfThis::default();
    let mut methods = false;
    for p in &o.props {
        let ast::PropOrSpread::Prop(p) = p else { return false };
        let (key, body) = match &**p {
            ast::Prop::Shorthand(i) => (Some(i.sym.to_string()), None),
            ast::Prop::KeyValue(kv) => (super::objects::prop_name(&kv.key), if let ast::Expr::Fn(f) = &*kv.value { f.function.body.as_ref() } else { None }),
            ast::Prop::Method(m) => (super::objects::prop_name(&m.key), m.function.body.as_ref()),
            ast::Prop::Getter(g) => (super::objects::prop_name(&g.key), g.function.body.as_ref()),
            ast::Prop::Setter(s) => (super::objects::prop_name(&s.key), s.function.body.as_ref()),
            ast::Prop::Assign(_) => return false,
        };
        // Symbols are no names that could be missing.
        own.extend(key);
        if let Some(b) = body {
            let mut found = Found(false);
            b.visit_with(&mut found);
            methods |= found.0;
            b.visit_with(&mut used);
        }
    }
    methods && (used.0.iter().any(|x| !own.contains(x)) || stored.is_some_and(|s| s.iter().any(|x| x.as_ref().is_none_or(|x| !own.contains(x)))))
}

/// Puts `first`, which finds the parameters, before the others: after what
/// takes the `this`, as `(x = new Box()) => ...` calls something that has its own.
pub(super) fn put_first(stmts: &mut Vec<ast::Stmt>, first: Vec<ast::Stmt>) {
    let word = |s: &ast::Stmt| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Lit(ast::Lit::Str(_))));
    let words = stmts.iter().take_while(|s| word(s)).count();
    let takes = |s: &ast::Stmt| matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if matches!(&v.decls[..], [d] if matches!(d.init.as_deref(), Some(ast::Expr::Call(c)) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__takeThis")))));
    let at = if stmts.get(words).is_some_and(takes) { words + 1 } else { 0 };
    stmts.splice(at..at, first);
}

/// Whether a function uses its `this`.
pub(super) fn takes(f: &ast::Function) -> bool {
    let mut found = Found(false);
    f.params.visit_with(&mut found);
    f.body.visit_with(&mut found);
    found.0
}

/// Whether `take` has rewritten the function `e`.
pub(super) fn taken(e: &ast::Expr) -> bool {
    let ast::Expr::Fn(f) = e else { return false };
    let first = f.function.body.as_ref().and_then(|b| b.stmts.first());
    matches!(first, Some(ast::Stmt::Decl(ast::Decl::Var(v))) if matches!(&v.decls[..], [d] if matches!(&d.name, ast::Pat::Ident(i) if &*i.id.sym == NAME)))
}

/// What a program stores in properties of its variables.
pub(super) fn stored(files: &[Vec<ast::Stmt>]) -> Stored {
    let mut uses = Uses::default();
    files.iter().for_each(|f| f.visit_with(&mut uses));
    uses.stored
}

struct Named;

impl VisitMut for Named {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::This(t) => *e = ident(NAME, t.span),
            e => e.visit_mut_children_with(self),
        }
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

pub(super) fn call(name: &str, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    let args = args.into_iter().map(|e| ast::ExprOrSpread { spread: None, expr: Box::new(e) }).collect();
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(name, span))), args, ..Default::default() })
}

pub(super) struct Taken {
    uses: Uses,
    /// Whether the next literal goes to a class from elsewhere, which can
    /// give its methods another `this`: `new Transform({ transform() {} })`.
    given: bool,
    /// Where the functions that take a `this` start.
    pub(super) at: HashSet<u32>,
    /// Whether methods of classes are such functions.
    methods: bool,
}

impl Taken {
    fn function(&mut self, f: &mut ast::Function) {
        if !takes(f) {
            return;
        }
        let span = f.span;
        self.at.insert(span.lo.0);
        let Some(body) = &mut f.body else { return };
        body.stmts.visit_mut_with(&mut Named);
        f.params.visit_mut_with(&mut Named);
        if f.is_generator {
            // Its body only starts at its first `next()`, so another one
            // around it takes the `this`.
            let stmts = std::mem::take(&mut body.stmts);
            let body_of = ast::FunctionBody { stmts, ..body.clone() };
            let inner = ast::Function { span, params: Vec::new(), body: Some(body_of), is_generator: true, is_async: f.is_async, ..Default::default() };
            let callee = ast::Callee::Expr(Box::new(ast::Expr::Fn(ast::FnExpr { ident: None, function: Box::new(inner) })));
            let made = ast::Expr::Call(ast::CallExpr { span, callee, ..Default::default() });
            body.stmts.push(ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(made)) }));
            f.is_generator = false;
            f.is_async = false;
        }
        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(NAME.into(), span).into());
        let d = ast::VarDeclarator { span, name, init: Some(Box::new(call("__takeThis", Vec::new(), span))), definite: false };
        let v = ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() };
        body.stmts.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(v))));
    }

    /// The methods of an object literal, the value of `name` if it has one.
    fn literal(&mut self, o: &mut ast::ObjectLit, name: Option<&str>) {
        let copied = match name {
            Some(n) => self.uses.copied.contains(n),
            None => self.uses.others || !self.uses.copied.is_empty(),
        };
        let read = |k: &ast::PropName| super::objects::prop_name(k).is_none_or(|k| self.uses.values.contains(&k));
        // With such a key it is a table, not an object of a class.
        let computed = |p: &ast::PropOrSpread| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if matches!(&kv.key, ast::PropName::Computed(k) if !matches!(&*k.expr, ast::Expr::Lit(_) | ast::Expr::Member(_)))));
        let given = std::mem::take(&mut self.given) || name.is_some_and(|n| self.uses.given.contains(n));
        // `q.m = f` gives one with getters, which has a type of its own,
        // another method.
        let own = o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(**p, ast::Prop::Getter(_) | ast::Prop::Setter(_))));
        let over = |k: &ast::PropName| super::objects::prop_name(k).is_some_and(|k| self.uses.stored.values().any(|s| s.contains(&Some(k.clone()))));
        let replaced = |p: &ast::PropOrSpread| match p {
            ast::PropOrSpread::Prop(p) => match &**p {
                ast::Prop::Method(m) => takes(&m.function) && over(&m.key),
                ast::Prop::KeyValue(kv) => matches!(&*kv.value, ast::Expr::Fn(f) if takes(&f.function)) && over(&kv.key),
                _ => false,
            },
            _ => false,
        };
        // On the base any object can be the prototype of another one.
        let loose = super::base::on()
            || copied
            || given
            || own && o.props.iter().any(replaced)
            || grows(o, name.and_then(|n| self.uses.stored.get(n)))
            || self.uses.keys
            || o.props.iter().any(computed)
            || o.props.iter().any(|p| match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::Method(m) => takes(&m.function) && read(&m.key),
                    ast::Prop::KeyValue(kv) => matches!(&*kv.value, ast::Expr::Fn(f) if takes(&f.function)) && read(&kv.key),
                    _ => false,
                },
                _ => false,
            });
        for p in &mut o.props {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            match &mut **p {
                ast::Prop::Method(m) if loose => self.function(&mut m.function),
                ast::Prop::KeyValue(kv) => {
                    if let (false, ast::Expr::Fn(f)) = (loose, &mut *kv.value) {
                        // It knows its object.
                        f.function.visit_mut_children_with(self);
                        continue;
                    }
                }
                _ => {}
            }
            p.visit_mut_children_with(self);
        }
    }

    /// Makes the methods of the object literals that start at these places
    /// take their `this`. Gives whether there were any.
    pub(super) fn literals(&mut self, files: &mut [Vec<ast::Stmt>], at: &HashSet<u32>) -> bool {
        struct Of<'t>(&'t mut Taken, &'t HashSet<u32>);
        impl VisitMut for Of<'_> {
            fn visit_mut_object_lit(&mut self, o: &mut ast::ObjectLit) {
                o.visit_mut_children_with(self);
                for p in o.props.iter_mut().filter(|_| self.1.contains(&o.span.lo.0)) {
                    match p {
                        ast::PropOrSpread::Prop(p) => match &mut **p {
                            ast::Prop::Method(m) => self.0.function(&mut m.function),
                            ast::Prop::KeyValue(kv) => match &mut *kv.value {
                                ast::Expr::Fn(f) => self.0.function(&mut f.function),
                                _ => {}
                            },
                            _ => {}
                        },
                        _ => {}
                    }
                }
            }
        }
        let before = self.at.len();
        if !at.is_empty() {
            files.iter_mut().for_each(|f| f.visit_mut_with(&mut Of(self, at)));
        }
        self.at.len() != before
    }

    /// Whether some function of the program takes a `this`.
    pub(super) fn any(&self) -> bool {
        self.methods || !self.at.is_empty()
    }

    /// Whether `f` is the name of a function that has no `this`.
    pub(super) fn without(&self, f: &ast::Expr) -> bool {
        matches!(f, ast::Expr::Ident(i) if self.uses.without.contains(&*i.sym) && !self.uses.with.contains(&*i.sym))
    }
}

impl VisitMut for Taken {
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        f.function.visit_mut_children_with(self);
        self.function(&mut f.function);
    }
    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        f.function.visit_mut_children_with(self);
        self.function(&mut f.function);
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(init)) = (&d.name, &mut d.init) {
            if let ast::Expr::Object(o) = &mut **init {
                return self.literal(o, Some(&i.id.sym));
            }
        }
        d.visit_mut_children_with(self);
    }
    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        n.callee.visit_mut_with(self);
        let elsewhere = matches!(super::strip(&n.callee), ast::Expr::Ident(c) if !self.uses.classes.contains(&*c.sym));
        for a in n.args.iter_mut().flatten() {
            self.given = elsewhere && a.expr.is_object();
            a.visit_mut_with(self);
        }
    }
    fn visit_mut_object_lit(&mut self, o: &mut ast::ObjectLit) {
        self.literal(o, None);
    }
}

/// Methods of classes that are read as values, by their names, apart from
/// what only asks whether they are there and `x.m.bind(x)`.
#[derive(Default)]
struct Reads {
    names: HashSet<String>,
    /// Whether there are computed names, the strings that these can be made
    /// of, and whether the program asks for the names of all methods.
    computed: bool,
    texts: HashSet<String>,
    all: bool,
}

impl Reads {
    /// `x.m` where only the truth of a value matters.
    fn asked(&mut self, e: &ast::Expr) {
        match super::strip(e) {
            ast::Expr::Member(m) if !m.prop.is_computed() => m.obj.visit_with(self),
            e => e.visit_with(self),
        }
    }
}

impl Visit for Reads {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            if let ast::Expr::Member(m) = super::strip(f) {
                match (super::strip(&m.obj), &m.prop, &c.args[..]) {
                    (ast::Expr::Member(of), ast::MemberProp::Ident(p), [a]) if &*p.sym == "bind" && super::untyped::plain(&of.obj) && super::untyped::same_name(&a.expr, &of.obj) => {}
                    _ => m.obj.visit_with(self),
                }
                m.prop.visit_with_computed(self);
                c.args.visit_with(self);
                return;
            }
        }
        c.visit_children_with(self);
    }
    fn visit_member_prop(&mut self, p: &ast::MemberProp) {
        if let ast::MemberProp::Ident(i) = p {
            self.names.insert(i.sym.to_string());
            self.all |= matches!(&*i.sym, "getOwnPropertyNames" | "ownKeys");
        }
        p.visit_children_with(self);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        self.texts.insert(s.value.to_string_lossy().into_owned());
    }
    fn visit_tpl_element(&mut self, t: &ast::TplElement) {
        self.texts.insert(t.raw.to_string());
    }
    fn visit_computed_prop_name(&mut self, c: &ast::ComputedPropName) {
        self.computed |= !matches!(super::strip(&c.expr), ast::Expr::Lit(_) | ast::Expr::Update(_));
        c.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        match p {
            ast::Prop::Shorthand(i) => _ = self.texts.insert(i.sym.to_string()),
            ast::Prop::KeyValue(kv) => self.texts.extend(super::objects::prop_name(&kv.key)),
            ast::Prop::Method(m) => self.texts.extend(super::objects::prop_name(&m.key)),
            _ => {}
        }
        p.visit_children_with(self);
    }
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        match t {
            ast::SimpleAssignTarget::Member(m) => {
                m.obj.visit_with(self);
                m.prop.visit_with_computed(self);
            }
            t => t.visit_children_with(self),
        }
    }
    fn visit_object_pat_prop(&mut self, p: &ast::ObjectPatProp) {
        match p {
            ast::ObjectPatProp::Assign(a) => _ = self.names.insert(a.key.id.sym.to_string()),
            ast::ObjectPatProp::KeyValue(kv) => self.names.extend(super::objects::prop_name(&kv.key)),
            ast::ObjectPatProp::Rest(_) => {}
        }
        p.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        match u.op {
            ast::UnaryOp::TypeOf | ast::UnaryOp::Bang => self.asked(&u.arg),
            _ => u.visit_children_with(self),
        }
    }
    fn visit_if_stmt(&mut self, i: &ast::IfStmt) {
        self.asked(&i.test);
        i.cons.visit_with(self);
        i.alt.visit_with(self);
    }
    fn visit_cond_expr(&mut self, c: &ast::CondExpr) {
        self.asked(&c.test);
        c.cons.visit_with(self);
        c.alt.visit_with(self);
    }
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        match b.op {
            ast::BinaryOp::LogicalAnd => {
                self.asked(&b.left);
                b.right.visit_with(self);
            }
            _ => b.visit_children_with(self),
        }
    }
}

trait Computed {
    fn visit_with_computed(&self, v: &mut Reads);
}

impl Computed for ast::MemberProp {
    fn visit_with_computed(&self, v: &mut Reads) {
        if let ast::MemberProp::Computed(c) = self {
            c.visit_with(v);
        }
    }
}

/// Whether some method of a class that uses its `this` is a value.
fn methods(files: &[Vec<ast::Stmt>]) -> bool {
    struct Methods(HashSet<String>);
    impl Visit for Methods {
        fn visit_class_method(&mut self, m: &ast::ClassMethod) {
            if !m.is_static && m.kind == ast::MethodKind::Method && takes(&m.function) {
                self.0.extend(super::objects::prop_name(&m.key));
            }
            m.visit_children_with(self);
        }
    }
    /// `Writable.prototype.pipe` of a class of a module of Node.
    struct Prototypes(bool);
    impl Visit for Prototypes {
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            if let (ast::Expr::Member(of), true) = (super::strip(&m.obj), m.prop.is_ident()) {
                let prototype = matches!(&of.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype");
                self.0 |= prototype && matches!(&*of.obj, ast::Expr::Ident(i) if !super::undeclared::of_node(&i.sym));
            }
            m.visit_children_with(self);
        }
        // What is stored there is found elsewhere.
        fn visit_simple_assign_target(&mut self, _: &ast::SimpleAssignTarget) {}
    }
    let mut prototypes = Prototypes(false);
    files.iter().for_each(|f| f.visit_with(&mut prototypes));
    if prototypes.0 {
        return true;
    }
    let mut all = Methods(HashSet::new());
    files.iter().for_each(|f| f.visit_with(&mut all));
    let mut reads = Reads::default();
    files.iter().for_each(|f| f.visit_with(&mut reads));
    let part = |rest: Option<&str>| rest.is_some_and(|r| !r.is_empty() && reads.texts.contains(r));
    let by_name = |m: &str| reads.all || reads.texts.contains(m) || (1..m.len()).filter(|&i| m.is_char_boundary(i)).any(|i| part(m.get(..i)) || part(m.get(i..)));
    all.0.iter().any(|m| reads.names.contains(m) || reads.computed && by_name(m))
}

/// Rewrites the functions of the files.
pub(super) fn take(files: &mut [Vec<ast::Stmt>]) -> Taken {
    let mut uses = Uses::default();
    files.iter().for_each(|f| f.visit_with(&mut uses));
    let given = uses.given_to.iter().filter(|(c, _)| !uses.classes.contains(*c)).flat_map(|(_, names)| names.iter().cloned()).collect();
    uses.given = given;
    let mut taken = Taken { uses, given: false, at: HashSet::new(), methods: methods(files) };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut taken));
    taken
}
