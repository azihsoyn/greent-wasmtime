//! `new (this.constructor as any)(a)` in a method: another instance of the
//! class that `this` is of. Each class that can be there gets a method that
//! makes one. The same for `(this.constructor as typeof A).id`, a static
//! member of that class, and for the class itself as a value.

use std::collections::{BTreeSet, HashMap, HashSet};

use swc_common::{Span, Spanned, DUMMY_SP};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};

/// The method for `n` arguments.
fn method(n: usize) -> String {
    format!("__again{n}")
}

/// `this.constructor`, also in parentheses or with a cast.
fn is_own(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::Paren(p) => is_own(&p.expr),
        ast::Expr::TsAs(a) => is_own(&a.expr),
        ast::Expr::TsNonNull(a) => is_own(&a.expr),
        ast::Expr::Member(m) => m.obj.is_this() && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor"),
        _ => false,
    }
}

/// How many arguments such a `new` has, if it is one.
fn made(e: &ast::Expr) -> Option<usize> {
    let ast::Expr::New(n) = e else { return None };
    let args = n.args.as_deref().unwrap_or(&[]);
    (is_own(&n.callee) && args.iter().all(|a| a.spread.is_none())).then_some(args.len())
}

/// The method that gives the class.
const CLASS: &str = "__class";

/// The method for the static member `name`, with or without a call.
fn of_class(name: &str, call: bool) -> String {
    if call { format!("__calls%{name}") } else { format!("__static%{name}") }
}

/// `id` of `(this.constructor as typeof A).id`.
fn static_of(e: &ast::Expr) -> Option<&ast::IdentName> {
    match e {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if !matches!(&*p.sym, "name" | "prototype") && is_own(obj) => Some(p),
        _ => None,
    }
}

/// `x` of `x.constructor === this.constructor`, and `this`.
fn both(b: &ast::BinExpr) -> Option<(&ast::Expr, &ast::Expr)> {
    let of = |e: &'_ ast::Expr| matches!(super::strip(e), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor"));
    let equal = matches!(b.op, ast::BinaryOp::EqEq | ast::BinaryOp::NotEq | ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq);
    (equal && of(&b.left) && of(&b.right) && (is_own(&b.left) || is_own(&b.right))).then_some((&*b.left, &*b.right))
}

/// The method that gives an object of the class without its constructor.
const BARE: &str = "__bareOne";

/// `Object.create(Object.getPrototypeOf(this))`, as `kinds.rs` leaves it, also
/// with `{}`.
fn is_bare(e: &ast::Expr) -> bool {
    let ast::Expr::Call(c) = e else { return false };
    let own = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Call(c) if matches!((&c.callee, &c.args[..]), (ast::Callee::Expr(f), [a]) if a.expr.is_this() && matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "__prototypeOf")));
    super::is_member(&c.callee, "Object", "create")
        && match &c.args[..] {
            [of] => own(&of.expr),
            [of, with] => own(&of.expr) && matches!(super::strip(&with.expr), ast::Expr::Object(o) if o.props.is_empty()),
            _ => false,
        }
}

/// What a class makes: the numbers of arguments, the static members that it
/// reads and calls, whether it uses the class as a value, and whether it makes
/// objects without the constructor.
#[derive(Default, Clone)]
struct Found(BTreeSet<usize>, BTreeSet<(String, bool)>, bool, bool);

impl Found {
    fn is_empty(&self) -> bool {
        self.0.is_empty() && self.1.is_empty() && !self.2 && !self.3
    }
}

impl Visit for Found {
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let Some(n) = made(e) {
            self.0.insert(n);
            if let ast::Expr::New(n) = e {
                n.args.visit_with(self);
            }
            return;
        }
        if is_bare(e) {
            self.3 = true;
            return;
        }
        if let Some(p) = static_of(e) {
            self.1.insert((p.sym.to_string(), false));
            return;
        }
        match e {
            ast::Expr::Call(c) => {
                if let ast::Callee::Expr(f) = &c.callee {
                    if let Some(p) = static_of(f) {
                        self.1.insert((p.sym.to_string(), true));
                        c.args.visit_with(self);
                        return;
                    }
                }
            }
            ast::Expr::Bin(b) => {
                // `this.constructor === A` is known without this.
                let plain = is_own(&b.left) || is_own(&b.right);
                if both(b).is_some() {
                    self.2 = true;
                    return;
                }
                if plain {
                    return;
                }
            }
            // `this.constructor.name`
            ast::Expr::Member(m) if is_own(&m.obj) => return m.prop.visit_with(self),
            e if is_own(e) => {
                self.2 = true;
                return;
            }
            _ => {}
        }
        e.visit_children_with(self);
    }
    // `this` is another one there.
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

struct Calls;

impl VisitMut for Calls {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let on_this = |name: String, args: Vec<ast::ExprOrSpread>, span: Span| {
            let this = Box::new(ast::Expr::This(ast::ThisExpr { span }));
            let callee = ast::Expr::Member(ast::MemberExpr { span, obj: this, prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) });
            ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args, ..Default::default() })
        };
        match e {
            ast::Expr::Call(c) => {
                if let Some((name, span)) = c.callee.as_expr().and_then(|f| static_of(f)).map(|p| (of_class(&p.sym, true), p.span)) {
                    let mut args = std::mem::take(&mut c.args);
                    args.visit_mut_with(self);
                    *e = on_this(name, args, span);
                    return;
                }
            }
            ast::Expr::Bin(b) if both(b).is_some() => {
                for side in [&mut b.left, &mut b.right] {
                    let ast::Expr::Member(m) = super::strip(side) else { unreachable!("as `both` says") };
                    let mut m = m.clone();
                    m.obj.visit_mut_with(self);
                    m.prop = ast::MemberProp::Ident(ast::IdentName::new(CLASS.into(), m.span));
                    **side = ast::Expr::Call(ast::CallExpr { span: m.span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(m))), ..Default::default() });
                }
                return;
            }
            ast::Expr::Bin(b) if is_own(&b.left) || is_own(&b.right) => return,
            _ => {}
        }
        if let Some((name, span)) = static_of(e).map(|p| (of_class(&p.sym, false), p.span)) {
            *e = on_this(name, Vec::new(), span);
            return;
        }
        if is_bare(e) {
            *e = on_this(BARE.into(), Vec::new(), swc_common::Spanned::span(e));
            return;
        }
        if let ast::Expr::Member(m) = e {
            if is_own(&m.obj) {
                return;
            }
        }
        if e.is_member() && is_own(e) {
            *e = on_this(CLASS.into(), Vec::new(), swc_common::Spanned::span(e));
            return;
        }
        if let (Some(n), ast::Expr::New(new)) = (made(e), &mut *e) {
            let this = Box::new(ast::Expr::This(ast::ThisExpr { span: new.span }));
            let prop = ast::MemberProp::Ident(ast::IdentName::new(method(n).into(), new.span));
            let callee = ast::Expr::Member(ast::MemberExpr { span: new.span, obj: this, prop });
            *e = ast::Expr::Call(ast::CallExpr { span: new.span, callee: ast::Callee::Expr(Box::new(callee)), args: new.args.take().unwrap_or_default(), ..Default::default() });
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

fn any(span: Span) -> Box<ast::TsTypeAnn> {
    let kind = ast::TsKeywordTypeKind::TsUnknownKeyword;
    Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind })) })
}

fn constructor(c: &ast::Class) -> Option<&ast::Constructor> {
    c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(c) = m { c.body.is_some().then_some(c) } else { None })
}

/// The types of the parameters of a constructor, and whether each can be left
/// out. `None` for one with others than plain names.
fn params(c: &ast::Constructor) -> Option<Vec<(Option<Box<ast::TsType>>, bool)>> {
    let type_of = |t: &Option<Box<ast::TsTypeAnn>>| t.as_ref().map(|t| t.type_ann.clone());
    c.params
        .iter()
        .map(|p| {
            let pat = match p {
                ast::ParamOrTsParamProp::Param(p) => &p.pat,
                ast::ParamOrTsParamProp::TsParamProp(p) => {
                    return Some(match &p.param {
                        ast::TsParamPropParam::Ident(b) => (type_of(&b.type_ann), b.id.optional),
                        ast::TsParamPropParam::Assign(a) => (a.left.as_ident().and_then(|b| type_of(&b.type_ann)), true),
                    })
                }
            };
            match pat {
                ast::Pat::Ident(b) => Some((type_of(&b.type_ann), b.id.optional)),
                ast::Pat::Assign(a) => match &*a.left {
                    ast::Pat::Ident(b) => Some((type_of(&b.type_ann), true)),
                    ast::Pat::Object(o) => Some((type_of(&o.type_ann), true)),
                    _ => None,
                },
                ast::Pat::Object(o) => Some((type_of(&o.type_ann), false)),
                _ => None,
            }
        })
        .collect()
}

/// `__again1(a0: unknown): unknown { return new C(a0 as A); }`
fn again(name: &str, class: &ast::Class, n: usize, takes: &Option<Vec<(Option<Box<ast::TsType>>, bool)>>) -> ast::ClassMember {
    let span = DUMMY_SP;
    let args = |takes: &Vec<(Option<Box<ast::TsType>>, bool)>| {
        (0..n)
            .map(|i| {
                let given = ident(&format!("a{i}"), span);
                arg(match &takes[i].0 {
                    Some(t) => ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(given), type_ann: t.clone() }),
                    None => given,
                })
            })
            .collect()
    };
    let fits = takes.as_ref().filter(|t| !class.is_abstract && t.len() >= n && t[n..].iter().all(|p| p.1));
    let stmt = match fits {
        Some(takes) => {
            let own = class.type_params.as_ref().map(|p| {
                let params = p.params.iter().map(|p| Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(p.name.clone()), type_params: None }))).collect();
                Box::new(ast::TsTypeParamInstantiation { span, params })
            });
            let new = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ident(name, span)), args: Some(args(takes)), type_args: own, ..Default::default() });
            ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(new)) })
        }
        None => {
            let text = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: "this class cannot be made again with these arguments".into(), raw: None }));
            let new = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ident("TypeError", span)), args: Some(vec![arg(text)]), ..Default::default() });
            ast::Stmt::Throw(ast::ThrowStmt { span, arg: Box::new(new) })
        }
    };
    let param = |i: usize| {
        let id = ast::Ident::new_no_ctxt(format!("a{i}").into(), span);
        ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(ast::BindingIdent { id, type_ann: Some(any(span)) }) }
    };
    let function = Box::new(ast::Function {
        span,
        params: (0..n).map(param).collect(),
        body: Some(ast::FunctionBody { span, stmts: vec![stmt], ..Default::default() }),
        return_type: Some(any(span)),
        ..Default::default()
    });
    let key = ast::PropName::Ident(ast::IdentName::new(method(n).into(), span));
    ast::ClassMember::Method(ast::ClassMethod { span, key, function, kind: ast::MethodKind::Method, ..Default::default() })
}

/// `__class(): unknown { return C; }`, or that of a static member. `like`: the
/// member as the class that has it declares it.
fn gives(name: &str, member: &str, call: bool, like: Option<&ast::ClassMember>) -> Option<ast::ClassMember> {
    let span = DUMMY_SP;
    let class = ident(name, span);
    let of = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(class.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(member.into(), span)) });
    let (params, value, ty) = match (like, call) {
        _ if member.is_empty() => (Vec::new(), class, Some(any(span))),
        (Some(ast::ClassMember::Method(m)), true) if m.kind == ast::MethodKind::Method && m.function.type_params.is_none() => {
            let mut args = Vec::new();
            for p in &m.function.params {
                let pat = match &p.pat {
                    ast::Pat::Assign(a) => &a.left,
                    p => p,
                };
                match pat {
                    ast::Pat::Ident(b) => args.push(arg(ident(&b.id.sym, span))),
                    ast::Pat::Rest(r) => args.push(ast::ExprOrSpread { spread: Some(span), expr: Box::new(ident(&r.arg.as_ident()?.id.sym, span)) }),
                    _ => return None,
                }
            }
            let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(of)), args, ..Default::default() });
            (m.function.params.clone(), call, m.function.return_type.clone())
        }
        (Some(ast::ClassMember::ClassProp(p)), false) => (Vec::new(), of, p.type_ann.clone()),
        (Some(ast::ClassMember::Method(m)), false) if m.kind == ast::MethodKind::Getter => (Vec::new(), of, m.function.return_type.clone()),
        _ => return None,
    };
    let none = matches!(ty.as_ref().map(|t| &*t.type_ann), Some(ast::TsType::TsKeywordType(k)) if k.kind == ast::TsKeywordTypeKind::TsVoidKeyword);
    let stmt = if none { ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(value) }) } else { ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(value)) }) };
    let function = Box::new(ast::Function { span, params, body: Some(ast::FunctionBody { span, stmts: vec![stmt], ..Default::default() }), return_type: ty, ..Default::default() });
    let key = if member.is_empty() { CLASS.to_string() } else { of_class(member, call) };
    let key = ast::PropName::Ident(ast::IdentName::new(key.into(), span));
    Some(ast::ClassMember::Method(ast::ClassMethod { span, key, function, kind: ast::MethodKind::Method, ..Default::default() }))
}

/// `__bareOne(): any { return Object.create(C.prototype) as C<T>; }`
fn bare(name: &str, class: &ast::Class) -> ast::ClassMethod {
    let span = DUMMY_SP;
    let of = |e: ast::Expr, p: &str| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(e), prop: ast::MemberProp::Ident(ast::IdentName::new(p.into(), span)) });
    let callee = ast::Callee::Expr(Box::new(of(ident("Object", span), "create")));
    let made = ast::Expr::Call(ast::CallExpr { span, callee, args: vec![arg(of(ident(name, span), "prototype"))], ..Default::default() });
    let own = class.type_params.as_ref().map(|p| {
        let params = p.params.iter().map(|p| Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(p.name.clone()), type_params: None }))).collect();
        Box::new(ast::TsTypeParamInstantiation { span, params })
    });
    let ty = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(name.into(), span)), type_params: own });
    let made = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(made), type_ann: Box::new(ty) });
    let stmts = vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(made)) })];
    let function = Box::new(ast::Function { span, body: Some(ast::FunctionBody { span, stmts, ..Default::default() }), return_type: Some(any(span)), ..Default::default() });
    ast::ClassMethod { span, key: ast::PropName::Ident(ast::IdentName::new(BARE.into(), span)), function, kind: ast::MethodKind::Method, ..Default::default() }
}

fn static_named<'c>(c: &'c ast::Class, name: &str) -> Option<&'c ast::ClassMember> {
    c.body.iter().find(|m| match m {
        ast::ClassMember::Method(m) => m.is_static && super::objects::prop_name(&m.key).as_deref() == Some(name),
        ast::ClassMember::ClassProp(p) => p.is_static && super::objects::prop_name(&p.key).as_deref() == Some(name),
        _ => false,
    })
}

fn class_mut(i: &mut ast::ModuleItem) -> Option<&mut ast::ClassDecl> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) => Some(c),
        _ => None,
    }
}

/// Rewrites them in the whole program. Whether that uses a `TypeError`.
/// `const C = this.constructor as typeof A;` in a method, of which only the
/// members are used and instances are made: each `C` becomes its value.
fn unnamed(b: &mut ast::FunctionBody) {
    /// How often a variable is there, and how often as such a use outside of
    /// functions that have a `this` of their own.
    struct Uses<'n>(&'n str, usize, usize);
    impl Uses<'_> {
        fn own(&mut self, e: &ast::Expr) {
            self.2 += matches!(e, ast::Expr::Ident(i) if *i.sym == *self.0) as usize;
        }
    }
    impl Visit for Uses<'_> {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.1 += (*i.sym == *self.0) as usize;
        }
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            self.own(&m.obj);
            m.visit_children_with(self);
        }
        fn visit_new_expr(&mut self, n: &ast::NewExpr) {
            self.own(&n.callee);
            n.visit_children_with(self);
        }
        fn visit_function(&mut self, f: &ast::Function) {
            let before = self.2;
            f.visit_children_with(self);
            self.2 = before;
        }
        fn visit_class(&mut self, c: &ast::Class) {
            let before = self.2;
            c.visit_children_with(self);
            self.2 = before;
        }
    }
    struct Put<'n>(&'n str, &'n ast::Expr);
    impl VisitMut for Put<'_> {
        fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
            e.visit_mut_children_with(self);
            if matches!(e, ast::Expr::Ident(i) if *i.sym == *self.0) {
                *e = ast::Expr::Paren(ast::ParenExpr { span: self.1.span(), expr: Box::new(self.1.clone()) });
            }
        }
    }
    let mut at = 0;
    while at < b.stmts.len() {
        let found = match &b.stmts[at] {
            ast::Stmt::Decl(ast::Decl::Var(v)) if v.kind == ast::VarDeclKind::Const => match &v.decls[..] {
                [ast::VarDeclarator { name: ast::Pat::Ident(n), init: Some(e), .. }] if n.type_ann.is_none() && is_own(e) => Some((n.id.sym.to_string(), (**e).clone())),
                _ => None,
            },
            _ => None,
        };
        at += 1;
        let Some((name, value)) = found else { continue };
        let mut uses = Uses(&name, 0, 0);
        b.stmts.visit_with(&mut uses);
        // Its declaration is one more.
        if uses.1 == uses.2 + 1 {
            at -= 1;
            b.stmts.remove(at);
            b.stmts.visit_mut_with(&mut Put(&name, &value));
        }
    }
}

pub(super) fn rewrite(body: &mut [ast::ModuleItem]) -> bool {
    // What each class makes, and what it extends.
    let mut makes: HashMap<String, Found> = HashMap::new();
    let mut all_classes: HashMap<String, ast::Class> = HashMap::new();
    let mut parents: HashMap<String, String> = HashMap::new();
    let mut takes: HashMap<String, Option<Vec<(Option<Box<ast::TsType>>, bool)>>> = HashMap::new();
    for i in body.iter_mut() {
        let Some(c) = class_mut(i) else { continue };
        for m in &mut c.class.body {
            if let ast::ClassMember::Method(ast::ClassMethod { is_static: false, function, .. }) = m {
                function.body.iter_mut().for_each(unnamed);
            }
        }
        let name = c.ident.sym.to_string();
        if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
            parents.insert(name.clone(), p.sym.to_string());
        }
        if let Some(own) = constructor(&c.class) {
            takes.insert(name.clone(), params(own));
        }
        let mut found = Found::default();
        for m in c.class.body.iter().filter_map(|m| if let ast::ClassMember::Method(m) = m { Some(m) } else { None }).filter(|m| !m.is_static) {
            m.function.body.visit_with(&mut found);
        }
        all_classes.insert(name.clone(), (*c.class).clone());
        if !found.is_empty() {
            makes.insert(name, found);
        }
    }
    if makes.is_empty() {
        return false;
    }
    let above = |name: &str| {
        let mut all = vec![name.to_string()];
        let mut seen: HashSet<String> = HashSet::new();
        while let Some(p) = parents.get(all.last().expect("has the class")) {
            if !seen.insert(p.clone()) {
                break;
            }
            all.push(p.clone());
        }
        all
    };
    for i in body.iter_mut() {
        let Some(c) = class_mut(i) else { continue };
        let line = above(&c.ident.sym);
        let wanted: BTreeSet<usize> = line.iter().filter_map(|n| makes.get(n)).flat_map(|f| &f.0).copied().collect();
        let statics: BTreeSet<&(String, bool)> = line.iter().filter_map(|n| makes.get(n)).flat_map(|f| &f.1).collect();
        for (member, call) in statics {
            let like = line.iter().find_map(|n| static_named(all_classes.get(n)?, member));
            let has = line.iter().find(|n| all_classes.get(*n).is_some_and(|c| static_named(c, member).is_some()));
            c.class.body.extend(has.and_then(|has| gives(has, member, *call, like)));
        }
        if line.iter().filter_map(|n| makes.get(n)).any(|f| f.3) {
            let mut m = bare(&c.ident.sym, &c.class);
            if c.class.is_abstract {
                m.is_abstract = true;
                m.function.body = None;
            }
            c.class.body.push(ast::ClassMember::Method(m));
        }
        // An abstract class has no objects of its own, but its methods ask.
        if line.iter().filter_map(|n| makes.get(n)).any(|f| f.2) && !c.class.is_abstract && c.class.type_params.is_none() {
            c.class.body.extend(gives(&c.ident.sym, "", false, None));
        } else if c.class.is_abstract && makes.get(&*c.ident.sym).is_some_and(|f| f.2) {
            let mut m = gives(&c.ident.sym, "", false, None);
            if let Some(ast::ClassMember::Method(m)) = &mut m {
                m.is_abstract = true;
                m.function.body = None;
            }
            c.class.body.extend(m);
        }
        // One without a constructor has that of its parent, whose types may
        // name the parent's type parameters.
        let from = line.iter().position(|n| takes.contains_key(n));
        let mut of = from.map_or(Some(Vec::new()), |i| takes[&line[i]].clone());
        if from != Some(0) {
            of.iter_mut().flatten().for_each(|p| p.0 = None);
        }
        for n in wanted {
            let m = again(&c.ident.sym, &c.class, n, &of);
            c.class.body.push(m);
        }
        for m in &mut c.class.body {
            if let ast::ClassMember::Method(m) = m {
                if !m.is_static {
                    m.function.body.visit_mut_with(&mut Calls);
                }
            }
        }
    }
    true
}
