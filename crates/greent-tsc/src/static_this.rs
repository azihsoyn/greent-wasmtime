//! `static make<T>(this: new () => T): T { return new this(); }`: what `this`
//! is depends on the class in `Kid.make()`. The method becomes a function that
//! takes the class, and the call becomes `Base.make%(Kid)`.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};

const CLASS: &str = "%class";
/// The type of what it makes, where the program does not say.
const MADE: &str = "%Made";

/// `this` of a method as the parameter `%class`.
struct This;

impl VisitMut for This {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            *e = ident(CLASS, t.span);
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

#[derive(Default)]
pub(super) struct Calls {
    /// The classes by name, with those they extend.
    parents: HashMap<String, Option<String>>,
    /// The functions for the methods, by class and name.
    made: HashMap<(String, String), String>,
    /// What these methods took, by class, for `static_values.rs`.
    pub(super) methods: Vec<(String, ast::ClassMethod)>,
}

impl VisitMut for Calls {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return };
        let ast::Expr::Ident(class) = &**obj else { return };
        let mut at = Some(class.sym.to_string());
        // A class that extends itself is an error elsewhere.
        for _ in 0..self.parents.len() {
            let Some(name) = at else { return };
            if let Some(f) = self.made.get(&(name.clone(), p.sym.to_string())) {
                c.args.insert(0, arg(ast::Expr::Ident(class.clone())));
                c.callee = ast::Callee::Expr(Box::new(ident(f, p.span)));
                return;
            }
            at = self.parents.get(&name).cloned().flatten();
        }
    }
}

/// The method as a function, if its `this` is a constructor.
fn function(class: &str, m: &mut ast::ClassMethod) -> Option<(String, ast::FnDecl)> {
    let ast::PropName::Ident(name) = &m.key else { return None };
    let this = m.function.this_param.as_ref().filter(|_| m.is_static && m.kind == ast::MethodKind::Method)?;
    if !matches!(super::strip_ts(&this.type_ann.as_ref()?.type_ann), ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsConstructorType(_))) {
        return None;
    }
    let (name, span) = (name.sym.to_string(), name.span);
    let mut f = m.function.clone();
    let id = ast::Ident::new_no_ctxt(CLASS.into(), span);
    let type_ann = f.this_param.take()?.type_ann;
    f.params.iter_mut().for_each(|p| p.visit_mut_with(&mut This));
    f.body.visit_mut_with(&mut This);
    f.params.insert(0, ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(ast::BindingIdent { id, type_ann }) });
    let ident = ast::Ident::new_no_ctxt(format!("{class}.{name}%").into(), span);
    Some((name, ast::FnDecl { ident, declare: false, function: f }))
}

/// `static make(n: number) { return new this(n); }`, as if it had
/// `<%T extends C>(this: new (n: number) => %T, ..)` for its class `C`, whose
/// constructor takes `given`.
fn infer(class: &ast::Ident, m: &mut ast::ClassMethod, given: &[ast::TsFnParam]) {
    struct Makes(bool);
    impl Visit for Makes {
        fn visit_new_expr(&mut self, n: &ast::NewExpr) {
            self.0 |= matches!(super::strip(&n.callee), ast::Expr::This(_));
            n.visit_children_with(self);
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_class(&mut self, _: &ast::Class) {}
    }
    let mut makes = Makes(false);
    m.function.body.visit_with(&mut makes);
    if !makes.0 || !m.is_static || m.kind != ast::MethodKind::Method || m.function.this_param.is_some() {
        return;
    }
    let span = m.span;
    let of = |name: &str| ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(name.into(), span)), type_params: None });
    let ann = |t| Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) });
    let param = ast::TsTypeParam { span, name: ast::Ident::new_no_ctxt(MADE.into(), span), is_in: false, is_out: false, is_const: false, constraint: Some(Box::new(of(&class.sym))), default: None };
    match &mut m.function.type_params {
        Some(all) => all.params.push(param),
        none => *none = Some(Box::new(ast::TsTypeParamDecl { span, params: vec![param] })),
    }
    let made = ast::TsConstructorType { span, params: given.to_vec(), type_params: None, type_ann: ann(of(MADE)), is_abstract: false };
    let this = ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsConstructorType(made));
    m.function.this_param = Some(Box::new(ast::TsThisParam { span, this_span: span, type_ann: Some(ann(this)) }));
}

/// The parameters of a constructor as those of a type, if all have types.
fn taken(c: &ast::Class) -> Option<Option<Vec<ast::TsFnParam>>> {
    let k = c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { Some(k) } else { None })?;
    let one = |p: &ast::ParamOrTsParamProp| {
        let pat = match p {
            ast::ParamOrTsParamProp::Param(p) => p.pat.clone(),
            ast::ParamOrTsParamProp::TsParamProp(p) => match &p.param {
                ast::TsParamPropParam::Ident(b) => ast::Pat::Ident(b.clone()),
                ast::TsParamPropParam::Assign(a) => ast::Pat::Assign(a.clone()),
            },
        };
        match pat {
            ast::Pat::Ident(b) if b.type_ann.is_some() => Some(ast::TsFnParam::Ident(b)),
            ast::Pat::Rest(r) if r.type_ann.is_some() => Some(ast::TsFnParam::Rest(r)),
            ast::Pat::Assign(a) => {
                let ast::Pat::Ident(mut b) = *a.left else { return None };
                if b.type_ann.is_none() {
                    b.type_ann = Some(Box::new(ast::TsTypeAnn { span: a.span, type_ann: Box::new(super::mixins::of_default(&a.right)?) }));
                }
                b.id.optional = true;
                Some(ast::TsFnParam::Ident(b))
            }
            _ => None,
        }
    };
    Some(k.params.iter().map(one).collect())
}

/// `this` as the class itself.
struct Class<'c>(&'c str);

impl VisitMut for Class<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::This(t) = e {
            *e = ident(self.0, t.span);
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// Whether a function gives this class, and whether it gives anything else.
struct Gives<'c>(&'c str, bool, bool);

impl Visit for Gives<'_> {
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        let this = r.arg.as_deref().is_some_and(|a| matches!(super::strip(a), ast::Expr::Ident(i) if *i.sym == *self.0));
        self.1 |= this;
        self.2 |= !this;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// `R.add(a).add(b)` of static methods that end with `return this`, as
/// `(R.add(a), R).add(b)`: a class as a value has no static members.
struct Chains(std::collections::HashSet<(String, String)>);

impl Chains {
    /// The class that `e` gives, if it is a call of such a method.
    fn class(&self, e: &ast::Expr) -> Option<ast::Ident> {
        let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) = super::strip(e) else { return None };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return None };
        let class = match super::strip(obj) {
            ast::Expr::Ident(c) => c.clone(),
            e => self.class(e)?,
        };
        self.0.contains(&(class.sym.to_string(), p.sym.to_string())).then_some(class)
    }

    /// The calls in `e`, which gives a class, one after another.
    fn calls(&self, e: &ast::Expr, out: &mut Vec<Box<ast::Expr>>) {
        let ast::Expr::Call(c) = super::strip(e) else { return };
        let mut c = c.clone();
        if let ast::Callee::Expr(f) = &mut c.callee {
            if let ast::Expr::Member(m) = &mut **f {
                if let Some(class) = self.class(&m.obj) {
                    self.calls(&m.obj, out);
                    m.obj = Box::new(ast::Expr::Ident(class));
                }
            }
        }
        out.push(Box::new(ast::Expr::Call(c)));
    }
}

impl VisitMut for Chains {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let of = match &mut *e {
            ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) => f.as_mut_member(),
            ast::Expr::Member(m) => Some(m),
            _ => None,
        };
        if let Some((m, class)) = of.and_then(|m| self.class(&m.obj).map(|c| (m, c))) {
            let mut exprs = Vec::new();
            self.calls(&m.obj, &mut exprs);
            m.obj = Box::new(ast::Expr::Ident(class));
            let span = m.span;
            exprs.push(Box::new(e.clone()));
            *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Seq(ast::SeqExpr { span, exprs })) });
        }
        e.visit_mut_children_with(self);
    }
}

/// The class and the text of `C.prototype.name = "Name"`.
fn names_errors(s: &ast::Stmt) -> Option<(String, &ast::Expr)> {
    let ast::Stmt::Expr(s) = s else { return None };
    let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), right, .. }) = &*s.expr else { return None };
    let ast::Expr::Member(of) = &*m.obj else { return None };
    let is = |p: &ast::MemberProp, n: &str| matches!(p, ast::MemberProp::Ident(p) if *p.sym == *n);
    let class = of.obj.as_ident().filter(|_| is(&m.prop, "name") && is(&of.prop, "prototype") && right.is_lit())?;
    Some((class.sym.to_string(), right))
}

/// Takes these statements out, for classes that are errors.
struct Taken<'e> {
    errors: &'e std::collections::HashSet<String>,
    names: HashMap<String, ast::Expr>,
}

impl Taken<'_> {
    fn keeps(&mut self, s: &ast::Stmt) -> bool {
        let Some((class, name)) = names_errors(s).filter(|(c, _)| self.errors.contains(c)) else { return true };
        self.names.insert(class, name.clone());
        false
    }
}

impl VisitMut for Taken<'_> {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        all.visit_mut_children_with(self);
        all.retain(|s| self.keeps(s));
    }
    fn visit_mut_module_items(&mut self, all: &mut Vec<ast::ModuleItem>) {
        all.visit_mut_children_with(self);
        all.retain(|i| i.as_stmt().is_none_or(|s| self.keeps(s)));
    }
}

/// What a static method does with its `this`.
#[derive(Default)]
struct Uses {
    this: bool,
    /// `new this()`, `this.#x` or `super.make()`.
    other: bool,
    /// The fields in `this.n = 1`, which each class needs to have itself.
    stores: Vec<String>,
}

impl Uses {
    fn store(&mut self, to: Option<&ast::MemberExpr>, uses: bool) {
        match to.map(|m| (super::strip(&m.obj), &m.prop)) {
            Some((ast::Expr::This(_), ast::MemberProp::Ident(p))) => self.stores.push(p.sym.to_string()),
            // `this.list[i] = x` is a store in the list.
            Some((o, _)) if matches!(o, ast::Expr::Member(_)) => {}
            _ => self.other |= uses,
        }
    }
}

impl Visit for Uses {
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.this = true;
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.other |= matches!(super::strip(&n.callee), ast::Expr::This(_));
        n.visit_children_with(self);
    }
    fn visit_private_name(&mut self, _: &ast::PrivateName) {
        self.other = true;
    }
    fn visit_super_prop_expr(&mut self, _: &ast::SuperPropExpr) {
        self.other = true;
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        let mut left = Uses::default();
        a.left.visit_with(&mut left);
        self.store(if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left { Some(m) } else { None }, left.this);
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        let mut arg = Uses::default();
        u.arg.visit_with(&mut arg);
        self.store(super::strip(&u.arg).as_member(), arg.this);
        u.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        let mut arg = Uses::default();
        u.arg.visit_with(&mut arg);
        self.other |= u.op == ast::UnaryOp::Delete && arg.this;
        u.visit_children_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// Gives each class its own copy of the static methods that it takes from
/// another one and that use `this`, which is the class that they are called
/// on. The names of the methods for which that was done, by class.
fn copies(body: &mut [ast::ModuleItem], parents: &HashMap<String, String>) -> std::collections::HashSet<(String, String)> {
    let mut found: HashMap<String, Vec<ast::ClassMethod>> = HashMap::new();
    let mut own: std::collections::HashSet<(String, String)> = Default::default();
    let mut stores = Vec::new();
    // Classes whose static methods call those of the one above with `super`.
    let mut above = false;
    let mut order = Vec::new();
    for i in body.iter() {
        let Some(c) = i.as_stmt().and_then(|s| s.as_decl()).and_then(|d| d.as_class()) else { continue };
        let class = c.ident.sym.to_string();
        order.push(class.clone());
        for m in &c.class.body {
            let (key, m) = match m {
                ast::ClassMember::Method(m) if m.is_static => (&m.key, Some(m)),
                ast::ClassMember::ClassProp(p) if p.is_static => (&p.key, None),
                _ => continue,
            };
            let Some(name) = super::objects::prop_name(key) else { continue };
            own.insert((class.clone(), name));
            let Some(m) = m else { continue };
            struct Super(bool);
            impl Visit for Super {
                fn visit_super_prop_expr(&mut self, _: &ast::SuperPropExpr) {
                    self.0 = true;
                }
            }
            let mut calls = Super(false);
            m.function.body.visit_with(&mut calls);
            above |= calls.0;
            let mut uses = Uses::default();
            m.function.params.iter().for_each(|p| p.visit_with(&mut uses));
            m.function.body.visit_with(&mut uses);
            // One of a getter and a setter would hide the other.
            let alone = m.kind == ast::MethodKind::Method || m.kind == ast::MethodKind::Getter && !c.class.body.iter().any(|o| matches!(o, ast::ClassMember::Method(o) if o.is_static && o.kind == ast::MethodKind::Setter && super::objects::prop_name(&o.key) == super::objects::prop_name(&m.key)));
            if uses.this && !uses.other && m.function.this_param.is_none() && alone {
                stores.extend(uses.stores.into_iter().filter_map(|f| Some((class.clone(), super::objects::prop_name(&m.key)?, f))));
                found.entry(class.clone()).or_default().push(m.clone());
            }
        }
    }
    // `this.n++` in a class without an `n` of its own would give it one.
    for (of, method, field) in stores {
        let under = |c: &String| {
            let mut at = Some(c);
            (0..=parents.len()).any(|_| {
                let is = at == Some(&of);
                at = at.and_then(|c| parents.get(c));
                is
            })
        };
        if order.iter().filter(|c| under(c)).any(|c| !own.contains(&(c.clone(), field.clone()))) {
            if let Some(all) = found.get_mut(&of) {
                all.retain(|m| super::objects::prop_name(&m.key).as_ref() != Some(&method));
            }
        }
    }
    let mut done = std::collections::HashSet::new();
    if above || found.is_empty() {
        return done;
    }
    done.extend(found.iter().flat_map(|(c, all)| all.iter().filter_map(|m| Some((c.clone(), super::objects::prop_name(&m.key)?)))));
    let mut added: HashMap<String, Vec<ast::ClassMethod>> = HashMap::new();
    let declared = own.clone();
    for class in &order {
        let mut at = parents.get(class);
        for _ in 0..parents.len() {
            let Some(above) = at else { break };
            for m in found.get(above).into_iter().flatten() {
                let Some(name) = super::objects::prop_name(&m.key) else { continue };
                if own.insert((class.clone(), name.clone())) {
                    done.insert((class.clone(), name));
                    added.entry(class.clone()).or_default().push(m.clone());
                }
            }
            // What stands between hides what is above it.
            let names: Vec<String> = declared.iter().filter(|(c, _)| c == above).map(|(_, n)| n.clone()).collect();
            own.extend(names.into_iter().map(|n| (class.clone(), n)));
            at = parents.get(above);
        }
    }
    for i in body.iter_mut() {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        c.class.body.extend(added.remove(&*c.ident.sym).into_iter().flatten().map(ast::ClassMember::Method));
    }
    done
}

/// Names the class in place of the `this` that is one: in static blocks, and in
/// static methods of classes that no other class extends, or that have copies.
fn classes(body: &mut Vec<ast::ModuleItem>) {
    let of = |i: &ast::ModuleItem| {
        let c = i.as_stmt()?.as_decl()?.as_class()?;
        Some((c.ident.sym.to_string(), c.class.super_class.as_ref()?.as_ident()?.sym.to_string()))
    };
    let parents: HashMap<String, String> = body.iter().filter_map(of).collect();
    let extended: std::collections::HashSet<String> = parents.values().cloned().collect();
    // Others would get a field that `Object.keys` shows.
    let errors: std::collections::HashSet<String> = (parents.keys())
        .filter(|k| {
            let mut at = Some(*k);
            (0..parents.len()).any(|_| {
                at = at.and_then(|c| parents.get(c));
                at.is_some_and(|c| super::error_fields::ERRORS.contains(&&**c))
            })
        })
        .cloned()
        .collect();
    let copied = copies(body, &parents);
    let has_copy = |class: &str, key: &ast::PropName| super::objects::prop_name(key).is_some_and(|n| copied.contains(&(class.to_string(), n)));
    let mut chains = Chains(Default::default());
    let mut names: HashMap<String, ast::Expr> = HashMap::new();
    for i in body.iter_mut() {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        let class = c.ident.sym.to_string();
        for m in &mut c.class.body {
            match m {
                ast::ClassMember::StaticBlock(b) => {
                    b.body.visit_mut_with(&mut Class(&class));
                    b.body.stmts.retain(|s| match names_errors(s).filter(|(c, _)| *c == class && errors.contains(c)) {
                        Some((_, name)) => {
                            names.insert(class.clone(), name.clone());
                            false
                        }
                        None => true,
                    });
                }
                ast::ClassMember::Method(m) if m.is_static && m.function.this_param.is_none() && (!extended.contains(&class) || has_copy(&class, &m.key)) => {
                    m.function.params.iter_mut().for_each(|p| p.visit_mut_with(&mut Class(&class)));
                    m.function.body.visit_mut_with(&mut Class(&class));
                    let mut gives = Gives(&class, false, false);
                    m.function.body.visit_with(&mut gives);
                    if let (Gives(_, true, false), ast::PropName::Ident(name)) = (gives, &m.key) {
                        if !m.function.is_async && !m.function.is_generator {
                            chains.0.insert((class.clone(), name.sym.to_string()));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut taken = Taken { errors: &errors, names };
    if !errors.is_empty() {
        body.visit_mut_with(&mut taken);
    }
    let mut names = taken.names;
    for i in body.iter_mut() {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        if let Some(name) = names.remove(&*c.ident.sym) {
            let key = ast::PropName::Ident(ast::IdentName::new("name".into(), c.class.span));
            c.class.body.push(ast::ClassMember::ClassProp(ast::ClassProp { span: c.class.span, key, value: Some(Box::new(name)), ..Default::default() }));
        }
    }
    if !chains.0.is_empty() {
        body.iter_mut().for_each(|i| i.visit_mut_with(&mut chains));
    }
}

/// Method `m`, whose `this` is a constructor, without its types of what that
/// makes, if it has no other type parameters.
fn plain(m: &ast::ClassMethod) -> Option<ast::ClassMethod> {
    struct Names<'n>(&'n str, bool);
    impl Visit for Names<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.1 |= *i.sym == *self.0;
        }
    }
    let mut m = m.clone();
    m.function.this_param.take()?;
    let all = m.function.type_params.take().map_or(Vec::new(), |t| t.params);
    let [of] = &all[..] else { return None };
    let mut names = Names(&of.name.sym, false);
    m.function.params.visit_with(&mut names);
    m.function.return_type = None;
    (!names.1).then_some(m)
}

/// Takes these methods out of the classes of a program.
pub(super) fn rewrite(body: &mut Vec<ast::ModuleItem>) -> Calls {
    classes(body);
    let mut calls = Calls::default();
    let mut functions = Vec::new();
    // What the constructor of each class takes.
    let mut given: HashMap<String, Option<Vec<ast::TsFnParam>>> = HashMap::new();
    for i in body.iter_mut() {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        let class = c.ident.sym.to_string();
        let parent = c.class.super_class.as_ref().and_then(|s| s.as_ident()).map(|s| s.sym.to_string());
        let takes = match (taken(&c.class), &parent) {
            (Some(own), _) => own,
            (None, Some(p)) => given.get(p).cloned().flatten(),
            (None, None) if c.class.super_class.is_none() => Some(Vec::new()),
            _ => None,
        };
        if let Some(takes) = &takes {
            for m in &mut c.class.body {
                if let ast::ClassMember::Method(m) = m {
                    infer(&c.ident, m, takes);
                }
            }
        }
        given.insert(class.clone(), takes);
        calls.parents.insert(class.clone(), parent);
        c.class.body.retain_mut(|m| {
            let stub = if let ast::ClassMember::Method(m) = m { plain(m) } else { None };
            let Some((name, f)) = (if let ast::ClassMember::Method(m) = m { function(&class, m) } else { None }) else { return true };
            calls.made.insert((class.clone(), name), f.ident.sym.to_string());
            calls.methods.extend(stub.map(|m| (class.clone(), m)));
            functions.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))));
            false
        });
    }
    if !functions.is_empty() {
        body.append(&mut functions);
        body.iter_mut().for_each(|i| i.visit_mut_with(&mut calls));
    }
    calls
}
