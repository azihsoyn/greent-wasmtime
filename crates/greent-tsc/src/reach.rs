//! Which classes of a JavaScript program have instances that reach
//! `Object.defineProperty(x, ...)`, where `x` can come from anywhere: through
//! variables, arguments, results of functions and properties, which are told
//! apart only by their names. `grown.rs` gives these classes a place for more
//! properties.

use std::collections::{BTreeSet, HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::nested::{direct, heads, Vars};
use super::strip;

/// What a value can be.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Value {
    /// An instance of a class, and the class itself.
    Instance(usize),
    Class(usize),
    Function(usize),
    /// The prototype of a class.
    Prototype(usize),
}

/// A call: what is called, its arguments and result, and whether by `new`.
struct Call {
    of: usize,
    args: Vec<usize>,
    gives: usize,
    new: bool,
}

#[derive(Default)]
struct Function {
    params: Vec<usize>,
    gives: usize,
}

#[derive(Default)]
struct Reach {
    /// The variables of the functions around, the last ones first.
    scopes: Vec<HashMap<String, usize>>,
    props: HashMap<String, usize>,
    names: Vec<String>,
    classes: HashMap<String, usize>,
    functions: Vec<Function>,
    now: Vec<usize>,
    /// The class whose methods these are.
    this: Option<usize>,
    values: Vec<BTreeSet<Value>>,
    /// Where the values of each place go.
    to: Vec<Vec<usize>>,
    calls: Vec<Call>,
    targets: Vec<usize>,
    /// What gives the prototype of what: `Object.getPrototypeOf(x)` and
    /// `C.prototype`.
    protos: Vec<(usize, usize)>,
    /// The objects in which something is stored.
    stored: Vec<usize>,
}

impl Reach {
    fn place(&mut self) -> usize {
        self.values.push(BTreeSet::new());
        self.to.push(Vec::new());
        self.values.len() - 1
    }
    fn declare(&mut self, names: impl IntoIterator<Item = String>) {
        for n in names {
            if !self.scopes.last().is_some_and(|s| s.contains_key(&n)) {
                let at = self.place();
                self.scopes.last_mut().expect("the files have one").insert(n, at);
            }
        }
    }
    fn variable(&mut self, name: &str) -> usize {
        if let Some(&at) = self.scopes.iter().rev().find_map(|s| s.get(name)) {
            return at;
        }
        let at = self.place();
        self.scopes[0].insert(name.to_string(), at);
        at
    }
    fn prop(&mut self, name: &str) -> usize {
        if let Some(&at) = self.props.get(name) {
            return at;
        }
        let at = self.place();
        self.props.insert(name.to_string(), at);
        at
    }
    fn class(&mut self, name: &str) -> usize {
        if let Some(&n) = self.classes.get(name) {
            return n;
        }
        self.names.push(name.to_string());
        self.classes.insert(name.to_string(), self.names.len() - 1);
        self.names.len() - 1
    }
    fn flow(&mut self, from: usize, to: usize) {
        if from != to {
            self.to[from].push(to);
        }
    }

    fn begin<'p>(&mut self, params: impl Iterator<Item = &'p ast::Pat> + Clone, own: impl IntoIterator<Item = String>) -> usize {
        self.scopes.push(HashMap::new());
        let gives = self.place();
        let mut places = Vec::new();
        for p in params.clone() {
            self.declare(heads(p));
            places.push(match p {
                ast::Pat::Ident(i) => self.variable(&i.id.sym),
                ast::Pat::Assign(a) => match &*a.left {
                    ast::Pat::Ident(i) => self.variable(&i.id.sym),
                    _ => self.place(),
                },
                _ => self.place(),
            });
        }
        self.declare(own);
        self.functions.push(Function { params: places, gives });
        self.now.push(gives);
        self.functions.len() - 1
    }
    fn end(&mut self) {
        self.now.pop();
        self.scopes.pop();
    }
    fn body(&mut self, stmts: &[ast::Stmt]) -> Vec<String> {
        let mut vars = Vars::default();
        stmts.visit_with(&mut vars);
        vars.0 .0.into_iter().chain(direct(stmts.iter())).collect()
    }
    fn function(&mut self, f: &ast::Function) -> usize {
        let own = f.body.as_ref().map_or(Vec::new(), |b| self.body(&b.stmts));
        let n = self.begin(f.params.iter().map(|p| &p.pat), own);
        f.params.iter().for_each(|p| self.defaults(&p.pat));
        f.body.visit_with(self);
        self.end();
        n
    }
    fn defaults(&mut self, p: &ast::Pat) {
        if let ast::Pat::Assign(a) = p {
            let from = self.value(&a.right);
            if let ast::Pat::Ident(i) = &*a.left {
                let to = self.variable(&i.id.sym);
                self.flow(from, to);
            }
        }
    }
    fn holds(&mut self, v: Value) -> usize {
        let at = self.place();
        self.values[at].insert(v);
        at
    }

    /// The place of what `e` gives, after what is in it.
    fn value(&mut self, e: &ast::Expr) -> usize {
        match strip(e) {
            ast::Expr::Ident(i) => self.variable(&i.sym),
            ast::Expr::This(_) => match self.this {
                Some(c) => self.holds(Value::Instance(c)),
                None => self.place(),
            },
            ast::Expr::Member(m) => {
                let of = self.value(&m.obj);
                if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") {
                    let gives = self.place();
                    self.protos.push((of, gives));
                    return gives;
                }
                match &m.prop {
                    ast::MemberProp::Ident(p) => self.prop(&p.sym),
                    ast::MemberProp::PrivateName(p) => self.prop(&p.name),
                    // An element is like the list.
                    ast::MemberProp::Computed(c) => {
                        self.value(&c.expr);
                        of
                    }
                }
            }
            ast::Expr::OptChain(o) => match &*o.base {
                ast::OptChainBase::Member(m) => self.value(&ast::Expr::Member(m.clone())),
                ast::OptChainBase::Call(c) => self.call(&c.callee, &c.args, false),
            },
            ast::Expr::Cond(c) => {
                self.value(&c.test);
                self.any([&*c.cons, &*c.alt])
            }
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::LogicalAnd | ast::BinaryOp::NullishCoalescing) => self.any([&*b.left, &*b.right]),
            ast::Expr::Array(a) => self.any(a.elems.iter().flatten().map(|e| &*e.expr)),
            ast::Expr::Await(a) => self.value(&a.arg),
            ast::Expr::Seq(s) => s.exprs.iter().map(|e| self.value(e)).last().unwrap_or(0),
            ast::Expr::Assign(a) => {
                let from = self.value(&a.right);
                match &a.left {
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => {
                        let to = self.variable(&i.id.sym);
                        self.flow(from, to);
                    }
                    ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => {
                        let of = self.value(&m.obj);
                        self.stored.push(of);
                        let to = match &m.prop {
                            ast::MemberProp::Ident(p) => self.prop(&p.sym),
                            ast::MemberProp::PrivateName(p) => self.prop(&p.name),
                            ast::MemberProp::Computed(c) => {
                                self.value(&c.expr);
                                of
                            }
                        };
                        self.flow(from, to);
                    }
                    other => other.visit_with(self),
                }
                from
            }
            ast::Expr::New(n) => self.call(&n.callee, n.args.as_deref().unwrap_or_default(), true),
            ast::Expr::Call(c) => {
                if super::is_member(&c.callee, "Object", "defineProperty") || super::is_member(&c.callee, "Object", "defineProperties") {
                    let args: Vec<usize> = c.args.iter().map(|a| self.value(&a.expr)).collect();
                    self.targets.extend(args.first());
                    return args.first().copied().unwrap_or(0);
                }
                if ["Object", "Reflect"].iter().any(|o| super::is_member(&c.callee, o, "getPrototypeOf")) {
                    let args: Vec<usize> = c.args.iter().map(|a| self.value(&a.expr)).collect();
                    let gives = self.place();
                    self.protos.extend(args.first().map(|&of| (of, gives)));
                    return gives;
                }
                match &c.callee {
                    ast::Callee::Expr(f) => self.call(f, &c.args, false),
                    _ => {
                        c.args.iter().for_each(|a| _ = self.value(&a.expr));
                        self.place()
                    }
                }
            }
            ast::Expr::Fn(f) => {
                let this = self.this.take();
                let n = self.function(&f.function);
                self.this = this;
                self.holds(Value::Function(n))
            }
            ast::Expr::Arrow(a) => {
                let own = match &*a.body {
                    ast::ArrowFunctionBody::FunctionBody(b) => self.body(&b.stmts),
                    _ => Vec::new(),
                };
                let n = self.begin(a.params.iter(), own);
                a.params.iter().for_each(|p| self.defaults(p));
                match &*a.body {
                    ast::ArrowFunctionBody::Expr(e) => {
                        let (from, to) = (self.value(e), self.functions[n].gives);
                        self.flow(from, to);
                    }
                    ast::ArrowFunctionBody::FunctionBody(b) => b.visit_with(self),
                }
                self.end();
                self.holds(Value::Function(n))
            }
            ast::Expr::Object(o) => {
                for p in &o.props {
                    let ast::PropOrSpread::Prop(p) = p else {
                        p.visit_children_with(self);
                        continue;
                    };
                    match &**p {
                        ast::Prop::KeyValue(kv) => {
                            let from = self.value(&kv.value);
                            if let Some(k) = super::objects::prop_name(&kv.key) {
                                let to = self.prop(&k);
                                self.flow(from, to);
                            }
                        }
                        ast::Prop::Shorthand(i) => {
                            let (from, to) = (self.variable(&i.sym), self.prop(&i.sym));
                            self.flow(from, to);
                        }
                        ast::Prop::Method(m) => self.method(&m.key, &m.function, false),
                        p => p.visit_children_with(self),
                    }
                }
                self.place()
            }
            e => {
                e.visit_children_with(self);
                self.place()
            }
        }
    }
    fn any<'e>(&mut self, all: impl IntoIterator<Item = &'e ast::Expr>) -> usize {
        let to = self.place();
        for e in all {
            let from = self.value(e);
            self.flow(from, to);
        }
        to
    }
    fn call(&mut self, f: &ast::Expr, args: &[ast::ExprOrSpread], new: bool) -> usize {
        // `f.call(x, a)`
        let (f, args) = match strip(f) {
            ast::Expr::Member(m) if !new && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "call") => {
                args.iter().take(1).for_each(|a| _ = self.value(&a.expr));
                (&*m.obj, args.get(1..).unwrap_or_default())
            }
            f => (f, args),
        };
        // The compiler's own name for `new f(...args)`.
        if let (ast::Expr::Ident(i), [of, given]) = (strip(f), args) {
            if &*i.sym == "__construct" {
                if let ast::Expr::Array(a) = strip(&given.expr) {
                    let all: Vec<ast::ExprOrSpread> = a.elems.iter().flatten().cloned().collect();
                    return self.call(&of.expr, &all, true);
                }
            }
        }
        let of = self.value(f);
        let args = args.iter().map(|a| self.value(&a.expr)).collect();
        let gives = self.place();
        self.calls.push(Call { of, args, gives, new });
        gives
    }
    fn method(&mut self, key: &ast::PropName, f: &ast::Function, gives: bool) {
        let n = self.function(f);
        if let Some(k) = super::objects::prop_name(key) {
            let to = self.prop(&k);
            if gives {
                let from = self.functions[n].gives;
                self.flow(from, to);
            } else {
                self.values[to].insert(Value::Function(n));
            }
        }
    }

    /// The classes of what reaches the targets, and those whose prototypes do
    /// or have something stored in them.
    fn solve(mut self) -> (HashSet<String>, HashSet<String>) {
        loop {
            let mut open: Vec<usize> = (0..self.values.len()).filter(|&at| !self.values[at].is_empty()).collect();
            while let Some(at) = open.pop() {
                for to in self.to[at].clone() {
                    let before = self.values[to].len();
                    let new: Vec<Value> = self.values[at].iter().copied().collect();
                    self.values[to].extend(new);
                    if self.values[to].len() > before {
                        open.push(to);
                    }
                }
            }
            let mut changed = false;
            for call in std::mem::take(&mut self.calls) {
                for v in self.values[call.of].clone() {
                    match v {
                        Value::Class(c) => changed |= call.new && self.values[call.gives].insert(Value::Instance(c)),
                        Value::Instance(_) | Value::Prototype(_) => {}
                        Value::Function(f) => {
                            let f = &self.functions[f];
                            let more: Vec<(usize, usize)> = call.args.iter().copied().zip(f.params.iter().copied()).chain([(f.gives, call.gives)]).collect();
                            for (from, to) in more {
                                if from != to && !self.to[from].contains(&to) {
                                    self.to[from].push(to);
                                    changed = true;
                                }
                            }
                        }
                    }
                }
                self.calls.push(call);
            }
            for &(of, gives) in &self.protos {
                for v in self.values[of].clone() {
                    if let Value::Instance(c) | Value::Class(c) = v {
                        changed |= self.values[gives].insert(Value::Prototype(c));
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let instance = |v: &Value| if let Value::Instance(c) = v { Some(self.names[*c].clone()) } else { None };
        let proto = |v: &Value| if let Value::Prototype(c) = v { Some(self.names[*c].clone()) } else { None };
        let protos = self.targets.iter().chain(&self.stored).flat_map(|&t| self.values[t].iter().filter_map(proto)).collect();
        (self.targets.iter().flat_map(|&t| self.values[t].iter().filter_map(instance)).collect(), protos)
    }
}

impl Visit for Reach {
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.value(e);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        let this = self.this.take();
        let n = self.function(&f.function);
        self.this = this;
        let at = self.variable(&f.ident.sym);
        self.values[at].insert(Value::Function(n));
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let (n, at) = (self.class(&c.ident.sym), self.variable(&c.ident.sym));
        self.values[at].insert(Value::Class(n));
        let this = self.this.replace(n);
        c.class.visit_with(self);
        self.this = this;
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        self.method(&m.key, &m.function, m.kind == ast::MethodKind::Getter);
    }
    fn visit_private_method(&mut self, m: &ast::PrivateMethod) {
        self.function(&m.function);
    }
    fn visit_constructor(&mut self, c: &ast::Constructor) {
        let own = c.body.as_ref().map_or(Vec::new(), |b| self.body(&b.stmts));
        let params: Vec<ast::Pat> = c.params.iter().filter_map(|p| p.as_param()).map(|p| p.pat.clone()).collect();
        self.begin(params.iter(), own);
        c.body.visit_with(self);
        self.end();
    }
    fn visit_class_prop(&mut self, p: &ast::ClassProp) {
        if let Some(e) = &p.value {
            let from = self.value(e);
            if let Some(k) = super::objects::prop_name(&p.key) {
                let to = self.prop(&k);
                self.flow(from, to);
            }
        }
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        let Some(e) = &d.init else { return };
        let from = self.value(e);
        match &d.name {
            ast::Pat::Ident(i) => {
                let to = self.variable(&i.id.sym);
                self.flow(from, to);
            }
            ast::Pat::Object(o) => {
                for p in &o.props {
                    match p {
                        ast::ObjectPatProp::Assign(a) => {
                            let (from, to) = (self.prop(&a.key.id.sym), self.variable(&a.key.id.sym));
                            self.flow(from, to);
                        }
                        ast::ObjectPatProp::KeyValue(kv) => {
                            if let (Some(k), ast::Pat::Ident(i)) = (super::objects::prop_name(&kv.key), &*kv.value) {
                                let (from, to) = (self.prop(&k), self.variable(&i.id.sym));
                                self.flow(from, to);
                            }
                        }
                        ast::ObjectPatProp::Rest(_) => {}
                    }
                }
            }
            _ => {}
        }
    }
    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        let from = self.value(&f.right);
        if let ast::ForHead::VarDecl(v) = &f.left {
            for n in heads(&**v) {
                let to = self.variable(&n);
                self.flow(from, to);
            }
        }
        f.body.visit_with(self);
    }
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        if let Some(e) = &r.arg {
            let from = self.value(e);
            if let Some(&to) = self.now.last() {
                self.flow(from, to);
            }
        }
    }
    /// A block has its own variables, but this can take them for those of the
    /// function: it only finds more.
    fn visit_block_stmt(&mut self, b: &ast::BlockStmt) {
        if !self.scopes.is_empty() {
            let own: Vec<String> = direct(b.stmts.iter()).into_iter().collect();
            self.scopes.push(HashMap::new());
            self.declare(own);
            b.visit_children_with(self);
            self.scopes.pop();
        }
    }
}

/// The names of these classes.
pub(super) fn defined(files: &[Vec<ast::Stmt>]) -> HashSet<String> {
    solved(files, false).0
}

/// The classes whose prototypes, as `Object.getPrototypeOf(x)` gives them, get
/// something.
pub(super) fn opened(files: &[Vec<ast::Stmt>]) -> HashSet<String> {
    solved(files, true).1
}

fn solved(files: &[Vec<ast::Stmt>], protos: bool) -> (HashSet<String>, HashSet<String>) {
    struct Gets(bool);
    impl Visit for Gets {
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            self.0 |= matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "getPrototypeOf");
            m.visit_children_with(self);
        }
    }
    struct Asks(bool);
    impl Visit for Asks {
        fn visit_call_expr(&mut self, c: &ast::CallExpr) {
            let defines = ["defineProperty", "defineProperties"].iter().any(|n| super::is_member(&c.callee, "Object", n));
            self.0 |= defines && matches!(c.args.first().map(|a| strip(&a.expr)), Some(e) if !matches!(e, ast::Expr::This(_) | ast::Expr::Object(_)));
            c.visit_children_with(self);
        }
    }
    let mut asks = Asks(false);
    files.iter().for_each(|f| f.visit_with(&mut asks));
    if !asks.0 && !protos {
        return Default::default();
    }
    if protos {
        let mut gets = Gets(false);
        files.iter().for_each(|f| f.visit_with(&mut gets));
        if !gets.0 {
            return Default::default();
        }
    }
    let mut reach = Reach { scopes: vec![HashMap::new()], ..Default::default() };
    reach.place();
    for f in files {
        let own = reach.body(f);
        reach.declare(own);
    }
    files.iter().for_each(|f| f.visit_with(&mut reach));
    reach.solve()
}
