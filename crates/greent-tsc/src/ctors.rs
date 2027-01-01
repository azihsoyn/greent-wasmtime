//! Classes as values in TypeScript: a class that is given to a parameter,
//! stored or returned becomes a function that makes an instance, `C%new`.
//! `new (...) => T` and `typeof C` are the types of such functions, and
//! `new c()` of a variable calls it. `class_values.rs` does this for
//! JavaScript.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};

/// The function that makes an instance of class `name`.
fn maker(name: &str) -> String {
    format!("{name}%new")
}

fn any(span: Span) -> ast::TsType {
    ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword })
}

/// Puts `any` in place of the type parameters of a class.
struct Anys(Vec<String>);

impl VisitMut for Anys {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        if let ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(i), type_params: None }) = t {
            if self.0.iter().any(|n| *n == *i.sym) {
                *t = any(*span);
            }
        }
    }
}

/// `(message?: string, options?: ErrorOptions)`, if `name` is a class of
/// errors that the language has.
fn of_error(name: &str, span: Span) -> Option<Vec<ast::Pat>> {
    if !matches!(name, "Error" | "TypeError" | "RangeError" | "SyntaxError" | "ReferenceError" | "EvalError" | "URIError") {
        return None;
    }
    let of = |name: &str, t: ast::TsType| {
        let mut id = ast::Ident::new_no_ctxt(name.into(), span);
        id.optional = true;
        ast::Pat::Ident(ast::BindingIdent { id, type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) })) })
    };
    let text = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsStringKeyword });
    let unknown = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUnknownKeyword });
    // `{ cause?: unknown }`
    let cause = ast::TsPropertySignature {
        span,
        readonly: false,
        key: Box::new(ident("cause", span)),
        computed: false,
        optional: true,
        type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(unknown) })),
    };
    let options = ast::TsType::TsTypeLit(ast::TsTypeLit { span, members: vec![ast::TsTypeElement::TsPropertySignature(cause)] });
    Some(vec![of("message", text), of("options", options)])
}

/// The parameters of the constructor of `c`, or of the one that it inherits;
/// `None` if they cannot be copied.
pub(super) fn params(classes: &HashMap<String, ast::Class>, c: &ast::Class) -> Option<Vec<ast::Pat>> {
    let own = c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(k) = m { k.body.as_ref().map(|_| k) } else { None });
    let Some(k) = own else {
        return match c.super_class.as_deref() {
            None => Some(Vec::new()),
            Some(ast::Expr::Ident(p)) => match classes.get(&*p.sym) {
                Some(parent) => params(classes, parent),
                None => of_error(&p.sym, p.span),
            },
            _ => None,
        };
    };
    let typed = |p: &ast::ParamOrTsParamProp| match p {
        ast::ParamOrTsParamProp::Param(ast::Param { pat: pat @ ast::Pat::Ident(i), .. }) if i.type_ann.is_some() => Some(pat.clone()),
        ast::ParamOrTsParamProp::Param(ast::Param { pat: pat @ ast::Pat::Rest(r), .. }) if r.type_ann.is_some() => Some(pat.clone()),
        _ => None,
    };
    // `x = 1` is one that can be left out.
    let typed = |p: &ast::ParamOrTsParamProp| match p {
        ast::ParamOrTsParamProp::Param(ast::Param { pat: ast::Pat::Assign(a), .. }) => {
            use ast::{Lit, TsKeywordTypeKind as K};
            let ast::Pat::Ident(i) = &*a.left else { return None };
            let mut i = i.clone();
            i.id.optional = true;
            if i.type_ann.is_none() {
                let kind = match &*a.right {
                    ast::Expr::Lit(Lit::Num(_)) => K::TsNumberKeyword,
                    ast::Expr::Lit(Lit::Str(_)) => K::TsStringKeyword,
                    ast::Expr::Lit(Lit::Bool(_)) => K::TsBooleanKeyword,
                    _ => return None,
                };
                let ty = ast::TsType::TsKeywordType(ast::TsKeywordType { span: a.span, kind });
                i.type_ann = Some(Box::new(ast::TsTypeAnn { span: a.span, type_ann: Box::new(ty) }));
            }
            Some(ast::Pat::Ident(i))
        }
        p => typed(p),
    };
    let mut all: Vec<ast::Pat> = k.params.iter().map(typed).collect::<Option<_>>()?;
    let mut anys = Anys(c.type_params.iter().flat_map(|t| &t.params).map(|p| p.name.sym.to_string()).collect());
    all.iter_mut().for_each(|p| p.visit_mut_with(&mut anys));
    Some(all)
}

/// `n` times `any`, for the type parameters of a class.
fn all_any(n: usize, span: Span) -> Option<Box<ast::TsTypeParamInstantiation>> {
    (n > 0).then(|| Box::new(ast::TsTypeParamInstantiation { span, params: (0..n).map(|_| Box::new(any(span))).collect() }))
}

/// Class `name` with `n` type parameters.
fn class_type(name: &str, n: usize, span: Span) -> Box<ast::TsTypeAnn> {
    let class = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(name.into(), span)), type_params: all_any(n, span) });
    Box::new(ast::TsTypeAnn { span, type_ann: Box::new(class) })
}

/// `function C%new(a: A): C { return new C(a); }`
fn function(name: &str, (mut params, n): (Vec<ast::Pat>, usize), span: Span) -> ast::FnDecl {
    let mut args = Vec::new();
    for (i, p) in params.iter_mut().enumerate() {
        let id = ast::Ident::new_no_ctxt(format!("%p{i}").into(), span);
        match p {
            ast::Pat::Ident(b) => {
                let optional = b.id.optional;
                b.id = id.clone();
                b.id.optional = optional;
                args.push(arg(ast::Expr::Ident(id)));
            }
            ast::Pat::Rest(r) => {
                *r.arg = ast::Pat::Ident(id.clone().into());
                args.push(ast::ExprOrSpread { spread: Some(span), expr: Box::new(ast::Expr::Ident(id)) });
            }
            _ => unreachable!("`params` takes no others"),
        }
    }
    let made = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ident(name, span)), args: Some(args), type_args: all_any(n, span), ..Default::default() });
    let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(made)) })], ..Default::default() };
    let params = params.into_iter().map(|pat| ast::Param { span, decorators: Vec::new(), pat }).collect();
    let return_type = Some(class_type(name, n, span));
    let function = Box::new(ast::Function { span, params, body: Some(body), return_type, ..Default::default() });
    ast::FnDecl { ident: ast::Ident::new_no_ctxt(maker(name).into(), span), declare: false, function }
}

/// Whether the program has the type `PromiseConstructorLike`, for which
/// `Promise` can be a value.
#[derive(Default)]
struct Promises(bool);

impl Visit for Promises {
    fn visit_ts_type_ref(&mut self, t: &ast::TsTypeRef) {
        self.0 |= matches!(&t.type_name, ast::TsEntityName::Ident(i) if &*i.sym == "PromiseConstructorLike");
        t.visit_children_with(self);
    }
}

/// Uses classes as values, where one can be.
struct Values<'c> {
    /// Those that can be, with the parameters of their constructors and how
    /// many type parameters they have, which are `any` there.
    can: &'c HashMap<String, (Vec<ast::Pat>, usize)>,
    /// Those whose static members are read of a value (`static_values.rs`).
    with: &'c HashMap<String, BTreeSet<String>>,
    found: BTreeMap<String, Span>,
    promises: bool,
}

impl Values<'_> {
    fn value(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Paren(p) => self.value(&mut p.expr),
            // After the question whether its module is there (`tdz.rs`).
            ast::Expr::Seq(s) => s.exprs.last_mut().into_iter().for_each(|e| self.value(e)),
            ast::Expr::TsAs(a) => self.value(&mut a.expr),
            ast::Expr::TsSatisfies(a) => self.value(&mut a.expr),
            ast::Expr::Ident(i) if self.can.contains_key(&*i.sym) => {
                self.found.entry(i.sym.to_string()).or_insert(i.span);
                if self.with.contains_key(&*i.sym) {
                    let callee = ast::Callee::Expr(Box::new(ident(&super::static_values::value(&i.sym), i.span)));
                    *e = ast::Expr::Call(ast::CallExpr { span: i.span, callee, ..Default::default() });
                    return;
                }
                i.sym = maker(&i.sym).into();
            }
            ast::Expr::Ident(i) if self.promises && &*i.sym == "Promise" => i.sym = "__promiseMade".into(),
            _ => {}
        }
    }
}

impl VisitMut for Values<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        match e {
            // `C[k]`
            ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Computed(k) if !k.expr.is_lit()) && matches!(&*m.obj, ast::Expr::Ident(i) if self.with.contains_key(&*i.sym)) => self.value(&mut m.obj),
            ast::Expr::Assign(a) if matches!(a.op, ast::AssignOp::Assign | ast::AssignOp::NullishAssign | ast::AssignOp::OrAssign) => self.value(&mut a.right),
            ast::Expr::Cond(c) => {
                self.value(&mut c.cons);
                self.value(&mut c.alt);
            }
            // `!C` and `typeof (C as any)`; the kind of a name is known.
            ast::Expr::Unary(u) if matches!(u.op, ast::UnaryOp::Bang | ast::UnaryOp::TypeOf) && !u.arg.is_ident() => self.value(&mut u.arg),
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => self.value(&mut u.arg),
            // `c === C`, but `x.constructor === C` is known without it.
            ast::Expr::Bin(b) => {
                let compared = matches!(b.op, ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq | ast::BinaryOp::EqEq | ast::BinaryOp::NotEq);
                let constructor = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor"));
                if compared && !constructor(&b.left) && !constructor(&b.right) {
                    self.value(&mut b.left);
                    self.value(&mut b.right);
                } else if matches!(b.op, ast::BinaryOp::NullishCoalescing | ast::BinaryOp::LogicalOr | ast::BinaryOp::LogicalAnd) {
                    self.value(&mut b.left);
                    self.value(&mut b.right);
                }
            }
            _ => {}
        }
    }
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        // `A.make%(Kid)` (`static_this.rs`) makes a `Kid`: it takes the
        // function itself.
        if let (ast::Callee::Expr(f), Some(ast::ExprOrSpread { spread: None, expr })) = (&c.callee, c.args.first_mut()) {
            if let (ast::Expr::Ident(f), ast::Expr::Ident(i)) = (&**f, &mut **expr) {
                if f.sym.ends_with('%') && self.can.contains_key(&*i.sym) {
                    self.found.entry(i.sym.to_string()).or_insert(i.span);
                    i.sym = maker(&i.sym).into();
                }
            }
        }
        c.visit_mut_children_with(self);
    }
    fn visit_mut_expr_or_spread(&mut self, a: &mut ast::ExprOrSpread) {
        a.visit_mut_children_with(self);
        self.value(&mut a.expr);
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        d.visit_mut_children_with(self);
        if let Some(e) = &mut d.init {
            self.value(e);
        }
    }
    fn visit_mut_class_prop(&mut self, p: &mut ast::ClassProp) {
        p.visit_mut_children_with(self);
        if let Some(e) = &mut p.value {
            self.value(e);
        }
    }
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        r.visit_mut_children_with(self);
        if let Some(e) = &mut r.arg {
            self.value(e);
        }
    }
    fn visit_mut_arrow_function_body(&mut self, b: &mut ast::ArrowFunctionBody) {
        b.visit_mut_children_with(self);
        if let ast::ArrowFunctionBody::Expr(e) = b {
            self.value(e);
        }
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        p.visit_mut_children_with(self);
        if let ast::Prop::Shorthand(i) = p {
            if self.can.contains_key(&*i.sym) {
                let key = ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span));
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Ident(i.clone())) });
            }
        }
        if let ast::Prop::KeyValue(kv) = p {
            self.value(&mut kv.value);
        }
    }
    // `typeof C` is the type of the function.
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let ast::TsType::TsTypeQuery(ast::TsTypeQuery { span, expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(i)), .. }) = t else { return };
        let Some((params, n)) = self.can.get(&*i.sym) else { return };
        if self.with.contains_key(&*i.sym) {
            self.found.entry(i.sym.to_string()).or_insert(i.span);
            i.sym = super::static_values::class(&i.sym).into();
            *t = ast::TsType::TsTypeRef(ast::TsTypeRef { span: *span, type_name: ast::TsEntityName::Ident(i.clone()), type_params: None });
            return;
        }
        let f = ast::TsFnType { span: *span, params: params.iter().map(of_type).collect(), type_params: None, type_ann: class_type(&i.sym, *n, *span) };
        *t = ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f));
    }
}

fn of_type(p: &ast::Pat) -> ast::TsFnParam {
    match p {
        ast::Pat::Ident(b) => ast::TsFnParam::Ident(b.clone()),
        ast::Pat::Rest(r) => ast::TsFnParam::Rest(r.clone()),
        _ => unreachable!("`params` takes no others"),
    }
}

/// `interface F { (a: A): R }` and `interface C { new (a: A): R }` as types of
/// functions.
struct Signatures;

fn signature(members: &[ast::TsTypeElement]) -> Option<ast::TsType> {
    let (span, params, ret) = match members {
        [ast::TsTypeElement::TsCallSignatureDecl(s)] if s.type_params.is_none() => (s.span, &s.params, s.type_ann.clone()?),
        // `new <T>(x: T) => Box<T>` makes a `Box<any>`.
        [ast::TsTypeElement::TsConstructSignatureDecl(s)] => {
            let mut s = s.clone();
            let mut anys = Anys(s.type_params.take().iter().flat_map(|t| &t.params).map(|p| p.name.sym.to_string()).collect());
            s.params.visit_mut_with(&mut anys);
            s.type_ann.visit_mut_with(&mut anys);
            let f = ast::TsFnType { span: s.span, params: s.params, type_params: None, type_ann: s.type_ann? };
            return Some(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)));
        }
        _ => return None,
    };
    let f = ast::TsFnType { span, params: params.clone(), type_params: None, type_ann: ret };
    Some(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)))
}

/// The function that `new (a: A): R` is, with type parameters as `any`.
fn as_call(s: &ast::TsConstructSignatureDecl) -> ast::TsCallSignatureDecl {
    let mut s = s.clone();
    let mut anys = Anys(s.type_params.take().iter().flat_map(|t| &t.params).map(|p| p.name.sym.to_string()).collect());
    s.params.visit_mut_with(&mut anys);
    s.type_ann.visit_mut_with(&mut anys);
    ast::TsCallSignatureDecl { span: s.span, params: s.params, type_ann: s.type_ann, type_params: None }
}

/// `{ new (a: A): R; zero: R }` is a function with a property `zero`.
fn with_members(members: &mut [ast::TsTypeElement]) {
    let called = |m: &&ast::TsTypeElement| matches!(m, ast::TsTypeElement::TsConstructSignatureDecl(_) | ast::TsTypeElement::TsCallSignatureDecl(_));
    if members.iter().filter(called).count() != 1 {
        return;
    }
    for m in members {
        if let ast::TsTypeElement::TsConstructSignatureDecl(s) = m {
            *m = ast::TsTypeElement::TsCallSignatureDecl(as_call(s));
        }
    }
}

impl VisitMut for Signatures {
    fn visit_mut_ts_interface_body(&mut self, b: &mut ast::TsInterfaceBody) {
        b.visit_mut_children_with(self);
        if b.body.len() > 1 {
            with_members(&mut b.body);
        }
    }
    fn visit_mut_ts_type_lit(&mut self, l: &mut ast::TsTypeLit) {
        l.visit_mut_children_with(self);
        if l.members.len() > 1 {
            with_members(&mut l.members);
        }
    }
    fn visit_mut_decl(&mut self, d: &mut ast::Decl) {
        d.visit_mut_children_with(self);
        let ast::Decl::TsInterface(i) = d else { return };
        if !i.extends.is_empty() {
            with_members(&mut i.body.body);
            return;
        }
        let Some(t) = signature(&i.body.body) else { return };
        *d = ast::Decl::TsTypeAlias(Box::new(ast::TsTypeAliasDecl { span: i.span, declare: false, id: i.id.clone(), type_params: i.type_params.clone(), type_ann: Box::new(t) }));
    }
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let f = match t {
            ast::TsType::TsTypeLit(l) => signature(&l.members),
            // `new (a: A) => R`
            ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsConstructorType(f)) => {
                let f = ast::TsFnType { span: f.span, params: f.params.clone(), type_params: f.type_params.clone(), type_ann: f.type_ann.clone() };
                Some(ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(f)))
            }
            _ => None,
        };
        if let Some(f) = f {
            *t = f;
        }
    }
}

/// Makes types of functions of those of constructors.
pub(super) fn types(body: &mut [ast::ModuleItem]) {
    body.iter_mut().for_each(|i| i.visit_mut_with(&mut Signatures));
    // `interface Op<T, R> extends Unary<A<T>, A<R>> {}` of such a type.
    let mut functions = HashSet::new();
    for i in body.iter() {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsTypeAlias(a))) = i {
            if a.type_ann.is_ts_fn_or_constructor_type() {
                functions.insert(a.id.sym.to_string());
            }
        }
    }
    loop {
        let before = functions.len();
        for i in body.iter_mut() {
            let ast::ModuleItem::Stmt(ast::Stmt::Decl(d @ ast::Decl::TsInterface(_))) = i else { continue };
            let ast::Decl::TsInterface(i) = &*d else { unreachable!("just matched") };
            let ([of], true) = (&i.extends[..], i.body.body.is_empty()) else { continue };
            let ast::Expr::Ident(p) = &*of.expr else { continue };
            if functions.contains(&*p.sym) {
                let of = ast::TsType::TsTypeRef(ast::TsTypeRef { span: of.span, type_name: ast::TsEntityName::Ident(p.clone()), type_params: of.type_args.clone() });
                functions.insert(i.id.sym.to_string());
                *d = ast::Decl::TsTypeAlias(Box::new(ast::TsTypeAliasDecl { span: i.span, declare: false, id: i.id.clone(), type_params: i.type_params.clone(), type_ann: Box::new(of) }));
            }
        }
        if functions.len() == before {
            break;
        }
    }
}

/// The type that is written for a plain parameter.
pub(super) fn annotation(p: &ast::Pat) -> Option<&ast::TsType> {
    p.as_ident()?.type_ann.as_ref().map(|t| &*t.type_ann)
}

/// The names of variables and parameters.
#[derive(Default)]
struct Bound(HashSet<String>);

impl Visit for Bound {
    fn visit_binding_ident(&mut self, b: &ast::BindingIdent) {
        self.0.insert(b.id.sym.to_string());
    }
}

/// `C.make%(C)` as `C.make%(C%new)`.
struct Given<'n>(&'n str);

impl VisitMut for Given<'_> {
    fn visit_mut_expr_or_spread(&mut self, a: &mut ast::ExprOrSpread) {
        a.visit_mut_children_with(self);
        if let ast::Expr::Ident(i) = &mut *a.expr {
            if *i.sym == *self.0 {
                i.sym = maker(self.0).into();
            }
        }
    }
}

/// What is known of the functions that are made.
#[derive(Default)]
pub(super) struct Made {
    /// Whether `Promise` can be a value.
    pub(super) promises: bool,
    /// Whether they can throw a `TypeError`.
    pub(super) throws: bool,
    /// Their names, how many parameters they have, and those of the classes.
    pub(super) functions: Vec<(String, usize, String)>,
    /// What the library's `__classIs` and `__classMember` do. `$C{n}` stands
    /// for `classes[n - named]` (`rewrite`).
    pub(super) is: String,
    pub(super) member: String,
    pub(super) classes: Vec<String>,
}

/// The name of a static field that everyone sees.
fn public(m: &ast::ClassMember) -> Option<String> {
    match m {
        ast::ClassMember::ClassProp(ast::ClassProp { is_static: true, declare: false, key: ast::PropName::Ident(k), .. }) if !k.sym.starts_with('#') => Some(k.sym.to_string()),
        _ => None,
    }
}

/// Rewrites the statements of a program; `shown` gives the names that the
/// source has. `scripts` are the classes of JavaScript files, which stay. The
/// classes get numbers from `first` on, and `$C{named}` is the first of them.
pub(super) fn rewrite(body: &mut Vec<ast::ModuleItem>, shown: &dyn Fn(&str) -> String, scripts: &HashSet<String>, first: usize, named: usize, calls: &mut super::static_this::Calls) -> Made {
    let mut classes = HashMap::new();
    for i in body.iter() {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i {
            classes.insert(c.ident.sym.to_string(), (*c.class).clone());
        }
    }
    for (c, m) in std::mem::take(&mut calls.methods) {
        if let Some(c) = classes.get_mut(&c) {
            c.body.push(ast::ClassMember::Method(m));
        }
    }
    let mut promises = Promises::default();
    body.iter().for_each(|i| i.visit_with(&mut promises));
    if classes.is_empty() && !promises.0 {
        return Made::default();
    }
    let mut bound = Bound::default();
    body.iter().for_each(|i| i.visit_with(&mut bound));
    let plain = |(name, c): (&String, &ast::Class)| {
        let ok = !c.is_abstract && !scripts.contains(name) && !bound.0.contains(name);
        ok.then(|| params(&classes, c)).flatten().map(|p| (name.clone(), (p, c.type_params.as_ref().map_or(0, |t| t.params.len()))))
    };
    let can: HashMap<String, (Vec<ast::Pat>, usize)> = classes.iter().filter_map(plain).collect();
    let with = super::static_values::wanted(body, &classes);
    let mut values = Values { can: &can, with: &with, found: BTreeMap::new(), promises: promises.0 };
    body.iter_mut().for_each(|i| i.visit_mut_with(&mut values));
    let found = values.found;
    let mut made = Made { promises: promises.0, ..Made::default() };
    let names: HashSet<String> = found.keys().cloned().collect();
    for (i, (name, span)) in found.iter().enumerate() {
        let (n, at) = (first + i, named + i);
        let params = can[name].clone();
        let needed = params.0.iter().take_while(|p| matches!(p, ast::Pat::Ident(i) if !i.id.optional)).count();
        made.functions.push((maker(name), needed, shown(name)));
        let extends = match classes[name].super_class.as_deref() {
            Some(ast::Expr::Ident(p)) => format!(" extends {}", shown(&p.sym)),
            _ => String::new(),
        };
        let _ = write!(made.is, " if (n === {n}) return x instanceof $C{at};");
        let _ = write!(made.member, " if (n === {n} && key === \"%extends\") return \"{extends}\";");
        let fields: String = classes[name].body.iter().filter_map(public).map(|f| format!("{f}: $C{at}.{f}, ")).collect();
        if !fields.is_empty() {
            let _ = write!(made.member, " if (n === {n} && key === \"%fields\") return {{ {fields} }};");
        }
        made.classes.push(name.clone());
        if with.contains_key(name) {
            made.throws = true;
            let types = params.0.iter().map(of_type).collect();
            let [one, value, mut class] = super::static_values::made(name, &classes, &with, &names, types, class_type(name, params.1, *span), &maker(name), *span);
            class.visit_mut_with(calls);
            class.visit_mut_with(&mut Given(name));
            body.insert(0, one);
            body.extend([value, class]);
        }
        let f = function(name, params, *span);
        body.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Fn(f))));
    }
    made
}
