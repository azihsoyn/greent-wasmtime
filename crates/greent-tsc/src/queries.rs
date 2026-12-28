//! `typeof x` as a type, where `x` is a constant or function of the file:
//! the type that its declaration shows. Of `as const`, the types of the
//! literals, so `(typeof NAMES)[number]` is `"a" | "b"`.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::desugar::shown_type;
use super::{strip_ts, Compiler, Func};

enum Shown {
    Type(ast::TsType),
    Value(ast::Expr),
}

pub(super) struct Queries {
    top: HashMap<String, Shown>,
    depth: usize,
    /// The constants whose whole type is asked for.
    asked: HashSet<String>,
    /// The generic classes.
    generic: HashSet<String>,
}

fn union(span: Span, types: Vec<ast::TsType>) -> ast::TsType {
    let mut all: Vec<Box<ast::TsType>> = Vec::new();
    for t in types {
        let same = |o: &Box<ast::TsType>| matches!((&**o, &t), (ast::TsType::TsKeywordType(a), ast::TsType::TsKeywordType(b)) if a.kind == b.kind);
        if !all.iter().any(same) {
            all.push(Box::new(t));
        }
    }
    if all.len() == 1 {
        return *all.pop().expect("one");
    }
    ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types: all }))
}

fn text_type(s: &str, span: Span) -> ast::TsType {
    ast::TsType::TsLitType(ast::TsLitType { span, lit: ast::TsLit::Str(ast::Str { span, value: s.into(), raw: None }) })
}

/// The strings of `"a" | "b"`.
fn names_of(t: &ast::TsType) -> Vec<String> {
    match strip_ts(t) {
        ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => u.types.iter().flat_map(|t| names_of(t)).collect(),
        ast::TsType::TsLitType(ast::TsLitType { lit: ast::TsLit::Str(s), .. }) => vec![s.value.to_string_lossy().into_owned()],
        _ => Vec::new(),
    }
}

/// Whether an object type has `name?: T`, which can also be `undefined`.
fn is_optional(t: &ast::TsType, name: &str) -> bool {
    let ast::TsType::TsTypeLit(l) = strip_ts(t) else { return false };
    l.members.iter().any(|m| matches!(m, ast::TsTypeElement::TsPropertySignature(p) if p.optional && matches!(&*p.key, ast::Expr::Ident(i) if *i.sym == *name)))
}

/// The fields of an object type and their types.
fn fields(t: &ast::TsType) -> Option<Vec<(String, &ast::TsType)>> {
    let ast::TsType::TsTypeLit(l) = strip_ts(t) else { return None };
    l.members
        .iter()
        .map(|m| match m {
            ast::TsTypeElement::TsPropertySignature(p) => match (&*p.key, &p.type_ann) {
                (ast::Expr::Ident(i), Some(t)) => Some((i.sym.to_string(), &*t.type_ann)),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The variables and functions that a declaration has, with what shows the
/// type of each.
fn shown(d: &ast::Decl) -> Vec<(String, Option<Shown>)> {
    match d {
        ast::Decl::Var(v) => v
            .decls
            .iter()
            .filter_map(|d| {
                let ast::Pat::Ident(b) = &d.name else { return None };
                let shown = match (&b.type_ann, &d.init) {
                    (Some(t), _) => Some(Shown::Type((*t.type_ann).clone())),
                    (None, Some(e)) => Some(Shown::Value((**e).clone())),
                    _ => None,
                };
                Some((b.id.sym.to_string(), shown))
            })
            .collect(),
        ast::Decl::Fn(f) => {
            let params = f.function.params.iter().map(|p| &p.pat);
            let t = f.function.return_type.as_ref().and_then(|ret| super::desugar::fn_type(params, &ret.type_ann, f.function.span));
            let t = t.map(|mut t| {
                if let ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(of)) = &mut t {
                    of.type_params = f.function.type_params.clone();
                }
                t
            });
            vec![(f.ident.sym.to_string(), t.map(Shown::Type))]
        }
        _ => Vec::new(),
    }
}

/// A parameter, with its type if it has one.
fn param(p: &ast::Pat) -> Option<(String, Option<Shown>)> {
    let ast::Pat::Ident(b) = p else { return None };
    Some((b.id.sym.to_string(), b.type_ann.as_ref().map(|t| Shown::Type((*t.type_ann).clone()))))
}

impl Queries {
    /// Visits `node`, where `names` hide those outside.
    fn inside<N: VisitMutWith<Self>>(&mut self, names: Vec<(String, Option<Shown>)>, node: &mut N, then: impl FnOnce(&mut Self, &mut N)) {
        let mut before = Vec::new();
        for (name, shown) in names {
            let asked = self.asked.remove(&name);
            let old = match shown {
                Some(s) => self.top.insert(name.clone(), s),
                None => self.top.remove(&name),
            };
            before.push((name, old, asked));
        }
        node.visit_mut_children_with(self);
        then(self, node);
        for (name, old, asked) in before.into_iter().rev() {
            self.asked.remove(&name);
            if asked {
                self.asked.insert(name.clone());
            }
            match old {
                Some(s) => self.top.insert(name, s),
                None => self.top.remove(&name),
            };
        }
    }

    /// For what functions and blocks declare.
    pub(super) fn locals(m: &ast::Module) -> Self {
        Self { top: HashMap::new(), depth: 0, asked: HashSet::new(), generic: generic(m) }
    }

    pub(super) fn new(m: &ast::Module) -> Self {
        let mut top = HashMap::new();
        for item in &m.body {
            let d = match item {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &e.decl,
                _ => continue,
            };
            top.extend(shown(d).into_iter().filter_map(|(n, s)| Some((n, s?))));
        }
        Self { top, depth: 0, asked: HashSet::new(), generic: generic(m) }
    }

    /// `const c = { ... } as const` with `typeof c` somewhere: its own type
    /// has the literals too, so it is written there.
    pub(super) fn annotate(&mut self, m: &mut ast::Module) {
        for item in &mut m.body {
            let d = match item {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &mut e.decl,
                _ => continue,
            };
            if let ast::Decl::Var(v) = d {
                self.annotate_var(v);
            }
        }
    }

    fn annotate_var(&mut self, v: &mut ast::VarDecl) {
        for d in &mut v.decls {
            let ast::Pat::Ident(b) = &mut d.name else { continue };
            let fixed = matches!(d.init.as_deref(), Some(ast::Expr::TsConstAssertion(a)) if a.expr.is_object());
            if fixed && b.type_ann.is_none() && self.asked.contains(&*b.id.sym) {
                b.type_ann = self.of_name(&b.id.sym).map(|t| Box::new(ast::TsTypeAnn { span: b.id.span, type_ann: Box::new(t) }));
            }
        }
    }

    fn of_name(&mut self, name: &str) -> Option<ast::TsType> {
        if self.depth > 20 {
            return None;
        }
        self.depth += 1;
        let t = match self.top.get(name) {
            Some(Shown::Type(t)) => Some(t.clone()),
            Some(Shown::Value(e)) => {
                let e = e.clone();
                self.of_value(&e, false)
            }
            None => None,
        };
        self.depth -= 1;
        t
    }

    /// `x` and `x.a.b`.
    fn of_entity(&mut self, n: &ast::TsEntityName) -> Option<ast::TsType> {
        match n {
            ast::TsEntityName::Ident(i) => self.of_name(&i.sym),
            ast::TsEntityName::TsQualifiedName(q) => {
                let of = self.of_entity(&q.left)?;
                let found = fields(&of)?.into_iter().find(|(n, _)| *n == *q.right.sym).map(|(_, t)| t.clone())?;
                if !is_optional(&of, &q.right.sym) {
                    return Some(found);
                }
                let span = q.right.span;
                Some(union(span, vec![found, ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUndefinedKeyword })]))
            }
        }
    }

    /// The type of `e`; `fixed` inside of `as const`.
    fn of_value(&mut self, e: &ast::Expr, fixed: bool) -> Option<ast::TsType> {
        let span = e.span();
        match super::strip(e) {
            ast::Expr::TsConstAssertion(a) => self.of_value(&a.expr, true),
            ast::Expr::TsSatisfies(a) => self.of_value(&a.expr, fixed),
            ast::Expr::Ident(i) => self.of_name(&i.sym),
            ast::Expr::Call(c) if ["freeze", "seal", "preventExtensions"].iter().any(|n| super::is_member(&c.callee, "Object", n)) && c.args.len() == 1 => self.of_value(&c.args[0].expr, fixed),
            ast::Expr::Lit(l) if fixed => {
                let lit = match l {
                    ast::Lit::Str(s) => ast::TsLit::Str(s.clone()),
                    ast::Lit::Num(n) => ast::TsLit::Number(n.clone()),
                    ast::Lit::Bool(b) => ast::TsLit::Bool(*b),
                    _ => return shown_type(e),
                };
                Some(ast::TsType::TsLitType(ast::TsLitType { span, lit }))
            }
            ast::Expr::Array(a) => {
                let of: Option<Vec<ast::TsType>> = a.elems.iter().map(|e| e.as_ref().filter(|e| e.spread.is_none()).and_then(|e| self.of_value(&e.expr, fixed))).collect();
                let of = of?;
                // A list of one kind is an array, as its value is.
                let kind = |t: &ast::TsType| match t {
                    ast::TsType::TsLitType(ast::TsLitType { lit, .. }) => std::mem::discriminant(lit).into(),
                    _ => None,
                };
                let plain = of.len() > 1 && kind(&of[0]).is_some() && of.iter().all(|t| kind(t) == kind(&of[0]));
                if fixed && !plain {
                    let elem_types = of.into_iter().map(|t| ast::TsTupleElement { span, label: None, ty: Box::new(t) }).collect();
                    return Some(ast::TsType::TsTupleType(ast::TsTupleType { span, elem_types }));
                }
                (!of.is_empty()).then(|| ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: Box::new(union(span, of)) }))
            }
            ast::Expr::Object(o) => {
                let mut members = Vec::new();
                for p in &o.props {
                    let ast::PropOrSpread::Prop(p) = p else { return None };
                    let (name, t) = match &**p {
                        ast::Prop::Shorthand(i) => (i.sym.to_string(), self.of_name(&i.sym)?),
                        ast::Prop::KeyValue(kv) => {
                            let name = match &kv.key {
                                ast::PropName::Ident(i) => i.sym.to_string(),
                                ast::PropName::Str(s) => s.value.to_string_lossy().into_owned(),
                                ast::PropName::Num(n) => n.value.to_string(),
                                _ => return None,
                            };
                            (name, self.of_value(&kv.value, fixed)?)
                        }
                        _ => return None,
                    };
                    members.push(ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature {
                        span,
                        readonly: false,
                        key: Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))),
                        computed: false,
                        optional: false,
                        type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(t) })),
                    }));
                }
                Some(ast::TsType::TsTypeLit(ast::TsTypeLit { span, members }))
            }
            // `new Set(["a", "b"])`: its text does not say of what.
            ast::Expr::New(n) if n.type_args.is_none() => {
                let ast::Expr::Ident(c) = &*n.callee else { return None };
                if self.generic.contains(&*c.sym) {
                    return None;
                }
                let args = match (&*c.sym, n.args.as_deref()) {
                    ("Set" | "Map", Some([a])) if a.spread.is_none() => match self.of_value(&a.expr, fixed)? {
                        ast::TsType::TsArrayType(a) if &*c.sym == "Set" => vec![a.elem_type],
                        ast::TsType::TsTupleType(t) if &*c.sym == "Set" && !t.elem_types.is_empty() => {
                            vec![Box::new(union(span, t.elem_types.into_iter().map(|e| *e.ty).collect()))]
                        }
                        _ => return None,
                    },
                    ("Set" | "Map" | "WeakSet" | "WeakMap" | "Array", _) => return None,
                    _ => return shown_type(e),
                };
                let type_params = Some(Box::new(ast::TsTypeParamInstantiation { span, params: args }));
                Some(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(c.clone()), type_params }))
            }
            e => shown_type(e),
        }
    }
}

/// `THERE(a, x)` is `x` as the type that the variable `a` has there.
pub(super) const THERE: &str = "%typeof ";

impl VisitMut for Queries {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        let names = all.iter().filter_map(|s| if let ast::Stmt::Decl(d) = s { Some(shown(d)) } else { None }).flatten().collect();
        self.inside(names, all, |this, all| {
            for s in all {
                if let ast::Stmt::Decl(ast::Decl::Var(v)) = s {
                    this.annotate_var(v);
                }
            }
        });
    }

    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let names = f.params.iter().filter_map(|p| param(&p.pat)).collect();
        self.inside(names, f, |_, _| {});
    }

    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let names = f.params.iter().filter_map(param).collect();
        self.inside(names, f, |_, _| {});
    }

    /// `b as typeof a`: what `a` is known to be there, which can be less than
    /// what it was declared as. It is `THERE(a, b)`, so that a closure has `a`.
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::TsAs(a) = e else { return };
        let ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. }) = &*a.type_ann else { return };
        let Some(name) = i.sym.strip_prefix(THERE) else { return };
        let args = vec![super::records::arg(super::records::ident(name, a.span)), super::records::arg((*a.expr).clone())];
        *e = ast::Expr::Call(ast::CallExpr { span: a.span, callee: ast::Callee::Expr(Box::new(super::records::ident(THERE, a.span))), args, ..Default::default() });
    }

    fn visit_mut_ts_as_expr(&mut self, a: &mut ast::TsAsExpr) {
        if let ast::TsType::TsTypeQuery(ast::TsTypeQuery { span, expr_name: ast::TsTypeQueryExpr::TsEntityName(n @ ast::TsEntityName::Ident(i)), type_args: None }) = strip_ts(&a.type_ann) {
            if matches!(self.of_entity(n), Some(ast::TsType::TsTypeRef(_) | ast::TsType::TsUnionOrIntersectionType(_))) {
                let there = super::library::type_named(&format!("{THERE}{}", i.sym), *span);
                a.expr.visit_mut_with(self);
                *a.type_ann = there;
                return;
            }
        }
        a.visit_mut_children_with(self);
    }

    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        // `ReturnType<typeof f>` knows more (`Compiler::ty`).
        let of_name = |t: &ast::TsType| matches!(t, ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(_)), .. }));
        if matches!(t, ast::TsType::TsTypeRef(r) if matches!(&r.type_name, ast::TsEntityName::Ident(i) if &*i.sym == "ReturnType")
            && r.type_params.as_ref().is_some_and(|p| p.params.iter().all(|t| of_name(t))))
        {
            return;
        }
        t.visit_mut_children_with(self);
        let new = match &*t {
            ast::TsType::TsTypeQuery(ast::TsTypeQuery { span, expr_name: ast::TsTypeQueryExpr::TsEntityName(n), type_args: None }) => {
                if let ast::TsEntityName::Ident(i) = n {
                    self.asked.insert(i.sym.to_string());
                }
                // `typeof a.b` is `(typeof a)["b"]`.
                self.of_entity(n).or_else(|| {
                    let ast::TsEntityName::TsQualifiedName(q) = n else { return None };
                    let of = ast::TsTypeQuery { span: *span, expr_name: ast::TsTypeQueryExpr::TsEntityName(q.left.clone()), type_args: None };
                    let index_type = Box::new(text_type(&q.right.sym, *span));
                    Some(ast::TsType::TsIndexedAccessType(ast::TsIndexedAccessType { span: *span, readonly: false, obj_type: Box::new(ast::TsType::TsTypeQuery(of)), index_type }))
                })
            }
            ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::KeyOf => fields(&o.type_ann).filter(|f| !f.is_empty()).map(|f| union(o.span, f.iter().map(|(n, _)| text_type(n, o.span)).collect())),
            ast::TsType::TsIndexedAccessType(x) => match (strip_ts(&x.obj_type), strip_ts(&x.index_type)) {
                (ast::TsType::TsTupleType(of), ast::TsType::TsKeywordType(k)) if k.kind == ast::TsKeywordTypeKind::TsNumberKeyword && !of.elem_types.is_empty() => {
                    Some(union(x.span, of.elem_types.iter().map(|e| (*e.ty).clone()).collect()))
                }
                (ast::TsType::TsArrayType(of), ast::TsType::TsKeywordType(k)) if k.kind == ast::TsKeywordTypeKind::TsNumberKeyword => Some((*of.elem_type).clone()),
                // `("a" | "b")[] | { ... }`: what each of them has there.
                (ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)), by)
                    if u.types.iter().all(|t| match strip_ts(t) {
                        ast::TsType::TsTupleType(_) | ast::TsType::TsArrayType(_) => matches!(by, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNumberKeyword),
                        t => fields(t).is_some(),
                    }) =>
                {
                    let each = |t: &Box<ast::TsType>| ast::TsType::TsIndexedAccessType(ast::TsIndexedAccessType { obj_type: t.clone(), ..x.clone() });
                    Some(union(x.span, u.types.iter().map(each).collect()))
                }
                (of, by) => fields(of).and_then(|f| {
                    let names: Vec<&ast::TsType> = match by {
                        ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => u.types.iter().map(|t| &**t).collect(),
                        t => vec![t],
                    };
                    let picked: Option<Vec<ast::TsType>> = names
                        .into_iter()
                        .map(|t| match strip_ts(t) {
                            ast::TsType::TsLitType(ast::TsLitType { lit: ast::TsLit::Str(s), .. }) => f.iter().find(|(n, _)| *n == s.value.to_string_lossy()).map(|(_, t)| (*t).clone()),
                            _ => None,
                        })
                        .collect();
                    let optional = names_of(by).iter().any(|n| is_optional(of, n));
                    picked.map(|mut p| {
                        if optional {
                            p.push(ast::TsType::TsKeywordType(ast::TsKeywordType { span: x.span, kind: ast::TsKeywordTypeKind::TsUndefinedKeyword }));
                        }
                        union(x.span, p)
                    })
                }),
            },
            _ => None,
        };
        if let Some(new) = new {
            *t = new;
            // A type that is written out can hold more of them.
            if self.depth < 20 {
                self.depth += 1;
                t.visit_mut_children_with(self);
                self.depth -= 1;
            }
        }
    }
}

fn generic(m: &ast::Module) -> HashSet<String> {
    #[derive(Default)]
    struct Classes(HashSet<String>);
    impl Visit for Classes {
        fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
            if c.class.type_params.is_some() {
                self.0.insert(c.ident.sym.to_string());
            }
            c.class.visit_with(self);
        }
    }
    let mut classes = Classes::default();
    m.visit_with(&mut classes);
    classes.0
}

/// The names that are left in a `typeof x`.
pub(super) fn queried(m: &ast::Module) -> HashSet<String> {
    #[derive(Default)]
    struct Names(HashSet<String>);
    impl Visit for Names {
        fn visit_ts_type_query(&mut self, q: &ast::TsTypeQuery) {
            if let ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(i)) = &q.expr_name {
                self.0.insert(i.sym.to_string());
            }
        }
    }
    let mut names = Names::default();
    m.visit_with(&mut names);
    names.0
}

impl Compiler<'_> {
    /// `f` where the types can name the variables that `func` has here, as in
    /// `x as (typeof y)[]`. The others are those of the functions around it.
    pub(super) fn with_queried<T>(&mut self, func: &mut Func, f: impl FnOnce(&mut Self, &mut Func) -> T) -> T {
        let known: Vec<(String, super::Ty)> = self.queried.iter().filter_map(|n| Some((format!("%typeof {n}"), func.binding(n)?.1))).collect();
        if known.is_empty() {
            return f(self, func);
        }
        // Into the same one, as `literal_env` goes by their number.
        let new = self.type_env.borrow().is_empty();
        if new {
            self.type_env.borrow_mut().push(Default::default());
        }
        let at = self.type_env.borrow().len() - 1;
        let before: Vec<(String, Option<super::Ty>)> = known.into_iter().map(|(n, t)| (n.clone(), self.type_env.borrow_mut()[at].insert(n, t))).collect();
        let r = f(self, func);
        for (n, t) in before {
            match t {
                Some(t) => self.type_env.borrow_mut()[at].insert(n, t),
                None => self.type_env.borrow_mut()[at].remove(&n),
            };
        }
        if new {
            self.type_env.borrow_mut().pop();
        }
        r
    }
}
