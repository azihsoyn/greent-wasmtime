//! Types and constructors as published packages write them, for old compilers
//! or to need no newer library:
//!
//! ```ts
//! type Key = typeof Symbol extends { readonly dispose: infer T } ? T : never;
//! type Disposable = { [K in Key & PropertyKey]: () => void };
//! const proto: typeof Late.prototype = Object.create(Late.prototype);
//! Object.setPrototypeOf(this, proto);
//! type Wildcard = typeof Search.wildcard;
//! ```

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{records::ident, strip, strip_ts};

fn named(name: ast::Ident) -> ast::TsType {
    ast::TsType::TsTypeRef(ast::TsTypeRef { span: name.span, type_name: ast::TsEntityName::Ident(name), type_params: None })
}

fn symbol(span: Span) -> ast::TsType {
    ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsSymbolKeyword })
}

/// `dispose` of `typeof Symbol extends { readonly dispose: infer T } ? T : never`.
fn known_symbol(c: &ast::TsConditionalType) -> Option<String> {
    let ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(of)), .. }) = strip_ts(&c.check_type) else { return None };
    let ast::TsType::TsTypeLit(l) = strip_ts(&c.extends_type) else { return None };
    let ([ast::TsTypeElement::TsPropertySignature(p)], "Symbol") = (&l.members[..], &*of.sym) else { return None };
    let ast::TsType::TsInferType(i) = strip_ts(&p.type_ann.as_ref()?.type_ann) else { return None };
    let gives = matches!(strip_ts(&c.true_type), ast::TsType::TsTypeRef(r) if r.type_name.as_ident().is_some_and(|n| n.sym == i.type_param.name.sym));
    let known = p.key.as_ident().map(|k| k.sym.to_string()).filter(|k| matches!(&**k, "dispose" | "asyncDispose" | "iterator" | "asyncIterator"));
    known.filter(|_| gives)
}

#[derive(Default)]
struct Found {
    /// The names for types of symbols that every program has here.
    keys: HashMap<String, String>,
    /// The types of static fields, by class and name.
    statics: HashMap<(String, String), ast::TsType>,
    classes: Vec<String>,
    /// The constants and static fields that are symbols, those of them that
    /// types name, and whether a type is any symbol.
    symbols: HashSet<String>,
    named: HashSet<String>,
    any: bool,
}

/// `W` or `C.wild`.
fn path(e: &ast::Expr) -> Option<String> {
    match strip(e) {
        ast::Expr::Ident(i) => Some(i.sym.to_string()),
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => obj.as_ident().map(|c| format!("{}.{}", c.sym, p.sym)),
        _ => None,
    }
}

fn makes_symbol(e: Option<&ast::Expr>) -> bool {
    matches!(e.map(strip), Some(ast::Expr::Call(c)) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("Symbol")))
}

impl Visit for Found {
    fn visit_ts_type_alias_decl(&mut self, t: &ast::TsTypeAliasDecl) {
        t.visit_children_with(self);
        let ast::TsType::TsConditionalType(c) = strip_ts(&t.type_ann) else { return };
        if let Some(k) = known_symbol(c) {
            self.keys.insert(t.id.sym.to_string(), k);
        }
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.class(&c.ident, &c.class);
        c.visit_children_with(self);
    }
    // `export default class C`
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        if let Some(i) = &c.ident {
            self.class(i, &c.class);
        }
        c.visit_children_with(self);
    }
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in v.decls.iter().filter(|d| v.kind == ast::VarDeclKind::Const && makes_symbol(d.init.as_deref())) {
            self.symbols.extend(d.name.as_ident().map(|i| i.id.sym.to_string()));
        }
        v.visit_children_with(self);
    }
    fn visit_ts_type_operator(&mut self, o: &ast::TsTypeOperator) {
        if o.op != ast::TsTypeOperatorOp::Unique {
            o.visit_children_with(self);
        }
    }
    fn visit_ts_keyword_type(&mut self, k: &ast::TsKeywordType) {
        self.any |= k.kind == ast::TsKeywordTypeKind::TsSymbolKeyword;
    }
    fn visit_ts_type_query(&mut self, q: &ast::TsTypeQuery) {
        self.named.extend(match &q.expr_name {
            ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(i)) => Some(i.sym.to_string()),
            ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::TsQualifiedName(n)) => n.left.as_ident().map(|c| format!("{}.{}", c.sym, n.right.sym)),
            _ => None,
        });
    }
}

impl Found {
    fn class(&mut self, name: &ast::Ident, c: &ast::Class) {
        self.classes.push(name.sym.to_string());
        for m in &c.body {
            let ast::ClassMember::ClassProp(p) = m else { continue };
            let (true, Some(k)) = (p.is_static, p.key.as_ident()) else { continue };
            let is_symbol = makes_symbol(p.value.as_deref());
            if is_symbol {
                self.symbols.insert(format!("{}.{}", name.sym, k.sym));
            }
            let ty = match &p.type_ann {
                Some(t) if matches!(&*t.type_ann, ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::Unique) => symbol(p.span),
                Some(t) => (*t.type_ann).clone(),
                None if is_symbol => symbol(p.span),
                None => continue,
            };
            self.statics.insert((name.sym.to_string(), k.sym.to_string()), ty);
        }
    }
}

/// `q === W` as `__isOnly(q, W)`, where `W` is the only symbol in the types
/// of the file: after it, `q` is no symbol.
struct Only(String);

impl VisitMut for Only {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Bin(b) = &*e else { return };
        let is = |e: &ast::Expr| path(e).is_some_and(|p| p == self.0);
        let (ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEqEq, false, true, Some(_)) = (b.op, is(&b.left), is(&b.right), path(&b.left)) else { return };
        let span = b.span;
        let args = [&b.left, &b.right].map(|e| ast::ExprOrSpread { spread: None, expr: e.clone() });
        let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident("__isOnly", span))), args: args.into(), ..Default::default() });
        *e = if b.op == ast::BinaryOp::EqEqEq { call } else { ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(call) }) };
    }
}

/// `Object.defineProperty(this, "name", { value: v })` in the constructor of
/// a class with a parent, mostly one of errors, as `this.name = v`.
fn named_here(s: &mut ast::Stmt) {
    let ast::Stmt::Expr(s) = s else { return };
    let ast::Expr::Call(c) = &*s.expr else { return };
    let [this, ast::ExprOrSpread { expr: key, .. }, ast::ExprOrSpread { expr: about, .. }] = &c.args[..] else { return };
    let own = super::is_member(&c.callee, "Object", "defineProperty") && this.expr.is_this();
    if !own || !matches!(strip(key), ast::Expr::Lit(ast::Lit::Str(k)) if k.value == *"name") {
        return;
    }
    let Some((value, _)) = super::prototypes::plain_value(strip(about)) else { return };
    let (span, prop) = (c.span, ast::MemberProp::Ident(ast::IdentName::new("name".into(), c.span)));
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { span, obj: this.expr.clone(), prop }));
    *s.expr = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) });
}

/// `Object.defineProperty(this, "k", { value: v, enumerable: true })` in the
/// constructor of a class that has a `k`, also as a method, as `this.k = v`.
struct OwnMembers(HashSet<String>);

impl OwnMembers {
    fn members(c: &ast::Class) -> Self {
        let name = |m: &ast::ClassMember| match m {
            ast::ClassMember::ClassProp(p) if !p.is_static => p.key.as_ident().map(|k| k.sym.to_string()),
            ast::ClassMember::Method(m) if !m.is_static && m.kind == ast::MethodKind::Method => m.key.as_ident().map(|k| k.sym.to_string()),
            _ => None,
        };
        Self(c.body.iter().filter_map(name).collect())
    }
}

impl VisitMut for OwnMembers {
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    fn visit_mut_expr_stmt(&mut self, s: &mut ast::ExprStmt) {
        let ast::Expr::Call(c) = &*s.expr else { return };
        let [this, ast::ExprOrSpread { expr: key, .. }, ast::ExprOrSpread { expr: about, .. }] = &c.args[..] else { return };
        if !super::is_member(&c.callee, "Object", "defineProperty") || !this.expr.is_this() {
            return;
        }
        let (ast::Expr::Lit(ast::Lit::Str(key)), ast::Expr::Object(about)) = (strip(key), strip(about)) else { return };
        let Some(name) = self.0.iter().find(|n| key.value == *n.as_str()) else { return };
        let mut value = None;
        let mut shown = false;
        for p in &about.props {
            let ast::PropOrSpread::Prop(p) = p else { return };
            match &**p {
                ast::Prop::Shorthand(i) if &*i.sym == "value" => value = Some(Box::new(ast::Expr::Ident(i.clone()))),
                ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(k), value: v }) => match &*k.sym {
                    "value" => value = Some(v.clone()),
                    "enumerable" => shown = matches!(&**v, ast::Expr::Lit(ast::Lit::Bool(b)) if b.value),
                    "writable" | "configurable" => {}
                    _ => return,
                },
                _ => return,
            }
        }
        let (Some(right), true) = (value, shown) else { return };
        let span = c.span;
        let prop = ast::MemberProp::Ident(ast::IdentName::new(name.as_str().into(), span));
        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { span, obj: this.expr.clone(), prop }));
        *s.expr = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right });
    }
}

impl VisitMut for Found {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        match t {
            ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::TsQualifiedName(q)), type_args: None, .. }) => {
                let ast::TsEntityName::Ident(c) = &q.left else { return };
                if &*q.right.sym == "prototype" && self.classes.iter().any(|n| *n == *c.sym) {
                    *t = named(c.clone());
                } else if let Some(of) = self.statics.get(&(c.sym.to_string(), q.right.sym.to_string())) {
                    *t = of.clone();
                }
            }
            ast::TsType::TsConditionalType(c) if known_symbol(c).is_some() => *t = symbol(c.span),
            ast::TsType::TsMappedType(m) => {
                let (Some(of), Some(ann), None) = (m.type_param.constraint.as_deref(), &m.type_ann, &m.name_type) else { return };
                let name = |t: &ast::TsType| if let ast::TsType::TsTypeRef(r) = strip_ts(t) { r.type_name.as_ident().map(|n| n.sym.to_string()) } else { None };
                let own = |t: &ast::TsType| name(t).and_then(|n| self.keys.get(&n));
                let any = |t: &ast::TsType| name(t).as_deref() == Some("PropertyKey");
                let key = match strip_ts(of) {
                    ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(i)) => match &i.types[..] {
                        [a, b] if any(b) => own(a),
                        [a, b] if any(a) => own(b),
                        _ => None,
                    },
                    of => own(of),
                };
                let Some(key) = key else { return };
                let span = m.span;
                let key = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident("Symbol", span)), prop: ast::MemberProp::Ident(ast::IdentName::new(key.as_str().into(), span)) });
                let member = ast::TsPropertySignature {
                    span,
                    readonly: false,
                    key: Box::new(key),
                    computed: true,
                    optional: m.optional.is_some(),
                    type_ann: Some(Box::new(ast::TsTypeAnn { span, type_ann: ann.clone() })),
                };
                *t = ast::TsType::TsTypeLit(ast::TsTypeLit { span, members: vec![ast::TsTypeElement::TsPropertySignature(member)] });
            }
            _ => {}
        }
    }

    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        let mut defined = OwnMembers::members(c);
        for m in &mut c.body {
            if let ast::ClassMember::Constructor(ast::Constructor { body: Some(b), .. }) = m {
                b.visit_mut_with(&mut defined);
            }
        }
        if c.super_class.is_none() {
            return;
        }
        for m in &mut c.body {
            if let ast::ClassMember::Constructor(ast::Constructor { body: Some(b), .. }) = m {
                b.stmts.iter_mut().for_each(named_here);
            }
        }
    }

    /// `const p = Object.create(C.prototype); Object.setPrototypeOf(this, p);`
    /// in a constructor becomes `Object.setPrototypeOf(this, C.prototype);`.
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        c.visit_mut_children_with(self);
        let Some(b) = &mut c.body else { return };
        let mut i = 0;
        while i + 1 < b.stmts.len() {
            if let Some((name, of)) = created(&b.stmts[i]) {
                if sets(&mut b.stmts[i + 1], &name, of) {
                    b.stmts.remove(i);
                }
            }
            i += 1;
        }
    }
}

/// `p` and `C.prototype` of `const p = Object.create(C.prototype)`.
fn created(s: &ast::Stmt) -> Option<(String, Box<ast::Expr>)> {
    let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
    let [ast::VarDeclarator { name: ast::Pat::Ident(n), init: Some(e), .. }] = &v.decls[..] else { return None };
    let ast::Expr::Call(k) = strip(e) else { return None };
    if !super::is_member(&k.callee, "Object", "create") || k.args.len() != 1 {
        return None;
    }
    let of = &k.args[0].expr;
    let prototype = matches!(strip(of), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype"));
    prototype.then(|| (n.id.sym.to_string(), of.clone()))
}

/// Puts `of` into `Object.setPrototypeOf(this, name)`, if `s` is that.
fn sets(s: &mut ast::Stmt, name: &str, of: Box<ast::Expr>) -> bool {
    let ast::Stmt::Expr(s) = s else { return false };
    let ast::Expr::Call(k) = &mut *s.expr else { return false };
    let sets = super::is_member(&k.callee, "Object", "setPrototypeOf") && matches!(&k.args[..], [a, p] if a.expr.is_this() && p.expr.is_ident_ref_to(name));
    if sets {
        k.args[1].expr = of;
    }
    sets
}

/// `{ ...defaults, ...given }`, where `const defaults = { list: [], n: 1 }`:
/// nothing says what `list` is an array of but the place of the new object.
/// It becomes a constant, `const defaults%list = []`, which the new object
/// names once more, so the type is found as for other constants (`filled.rs`).
/// A `{}` is the same.
#[derive(Default)]
struct Empties {
    all: HashMap<String, Vec<ast::KeyValueProp>>,
    /// Those that an object literal spreads.
    spread: HashSet<String>,
}

impl Visit for Empties {
    fn visit_spread_element(&mut self, s: &ast::SpreadElement) {
        self.spread.extend(strip(&s.expr).as_ident().map(|i| i.sym.to_string()));
        s.visit_children_with(self);
    }
}

impl Empties {
    /// Takes the empty values out of the constants at the top.
    fn take(&mut self, m: &mut ast::Module) {
        for mut i in std::mem::take(&mut m.body) {
            let v = match &mut i {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) => Some(v),
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Var(v), .. })) => Some(v),
                _ => None,
            };
            let mut taken = Vec::new();
            for d in v.filter(|v| v.kind == ast::VarDeclKind::Const).into_iter().flat_map(|v| &mut v.decls) {
                let (ast::Pat::Ident(b), Some(ast::Expr::Object(o))) = (&d.name, d.init.as_deref_mut()) else { continue };
                if b.type_ann.is_some() || !self.spread.contains(&*b.id.sym) {
                    continue;
                }
                for p in &mut o.props {
                    let ast::PropOrSpread::Prop(p) = p else { continue };
                    let ast::Prop::KeyValue(kv) = &mut **p else { continue };
                    let empty = match strip(&kv.value) {
                        ast::Expr::Array(a) => a.elems.is_empty(),
                        ast::Expr::Object(o) => o.props.is_empty(),
                        _ => false,
                    };
                    let (ast::PropName::Ident(key), true) = (&kv.key, empty) else { continue };
                    let span = kv.value.span();
                    let name = format!("{}%{}", b.id.sym, key.sym);
                    let value = std::mem::replace(&mut *kv.value, ident(&name, span));
                    taken.push(ast::ModuleItem::Stmt(super::captures::constant(&name, value, span)));
                    self.all.entry(b.id.sym.to_string()).or_default().push(kv.clone());
                }
            }
            m.body.extend(taken);
            m.body.push(i);
        }
    }
}

impl VisitMut for Empties {
    fn visit_mut_object_lit(&mut self, o: &mut ast::ObjectLit) {
        o.visit_mut_children_with(self);
        let mut i = 0;
        while i < o.props.len() {
            if let ast::PropOrSpread::Spread(s) = &o.props[i] {
                if let Some(all) = strip(&s.expr).as_ident().and_then(|n| self.all.get(&*n.sym)) {
                    let new: Vec<_> = all.iter().map(|kv| ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(kv.clone())))).collect();
                    o.props.splice(i + 1..i + 1, new);
                }
            }
            i += 1;
        }
    }
}

/// `const f = () => {}; (f as any)[Symbol.dispose] = f; return f as T;`: `f`
/// is a `T` from the start, so it has a place for the property.
struct Later;

impl Later {
    fn of(name: &str, rest: &[ast::Stmt]) -> Option<ast::TsType> {
        struct Uses<'n>(&'n str, bool, Vec<ast::TsType>);
        let any = |t: &ast::TsType| matches!(strip_ts(t), ast::TsType::TsKeywordType(k) if matches!(k.kind, ast::TsKeywordTypeKind::TsAnyKeyword | ast::TsKeywordTypeKind::TsUnknownKeyword));
        impl Visit for Uses<'_> {
            fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
                if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
                    self.1 |= matches!(strip(&m.obj), ast::Expr::TsAs(o) if o.expr.is_ident_ref_to(self.0));
                }
                a.visit_children_with(self);
            }
            fn visit_ts_as_expr(&mut self, a: &ast::TsAsExpr) {
                if a.expr.is_ident_ref_to(self.0) {
                    self.2.push((*a.type_ann).clone());
                }
                a.visit_children_with(self);
            }
        }
        let mut uses = Uses(name, false, Vec::new());
        rest.iter().for_each(|s| s.visit_with(&mut uses));
        uses.2.retain(|t| !any(t));
        (uses.1 && uses.2.len() == 1).then(|| uses.2.remove(0))
    }
}

impl VisitMut for Later {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        all.visit_mut_children_with(self);
        for i in 0..all.len() {
            let (at, rest) = all[i..].split_first_mut().expect("there is one");
            let ast::Stmt::Decl(ast::Decl::Var(v)) = at else { continue };
            let (ast::VarDeclKind::Const, [ast::VarDeclarator { name: ast::Pat::Ident(b), init: Some(e), .. }]) = (v.kind, &mut v.decls[..]) else { continue };
            // A function: an arrow, or one with `bind`.
            let bound = matches!(strip(e), ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "bind"))));
            if b.type_ann.is_some() || !(bound || matches!(strip(e), ast::Expr::Arrow(_) | ast::Expr::Fn(_))) {
                continue;
            }
            if let Some(ty) = Later::of(&b.id.sym, rest) {
                *e = Box::new(ast::Expr::TsAs(ast::TsAsExpr { span: e.span(), expr: e.clone(), type_ann: Box::new(ty) }));
            }
        }
    }
}

/// `const getter = value as (prev?: T) => T`, where `value` may be no function
/// and `getter` is used only if it is one: the uses are casts of `value`, as a
/// cast of something else traps. `value` is never assigned.
struct LateCasts(std::collections::HashSet<String>);

/// The names that are declared somewhere inside.
#[derive(Default)]
struct Bound(Vec<String>);

impl Visit for Bound {
    // `x = 1` declares nothing.
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if !matches!(t, ast::SimpleAssignTarget::Ident(_)) {
            t.visit_children_with(self);
        }
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.push(i.id.sym.to_string());
    }
    fn visit_object_pat_prop(&mut self, p: &ast::ObjectPatProp) {
        if let ast::ObjectPatProp::Assign(a) = p {
            self.0.push(a.key.sym.to_string());
        }
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0.push(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.push(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
}

/// Whether `value` is another variable where `getter` is used, or `getter` is
/// declared again: the names, and the answer.
struct Clash<'c>(&'c str, &'c str, bool);

impl Clash<'_> {
    fn inside<N: VisitWith<Bound> + VisitWith<Names>>(&mut self, n: &N) {
        let (mut bound, mut names) = (Bound::default(), Names::default());
        n.visit_with(&mut bound);
        n.visit_with(&mut names);
        self.2 |= bound.0.iter().any(|b| b == self.1) && names.0.contains(self.0);
    }
}

impl Visit for Clash<'_> {
    // `x = 1` declares nothing.
    fn visit_simple_assign_target(&mut self, t: &ast::SimpleAssignTarget) {
        if !matches!(t, ast::SimpleAssignTarget::Ident(_)) {
            t.visit_children_with(self);
        }
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.2 |= *i.id.sym == *self.1;
    }
    fn visit_object_pat_prop(&mut self, p: &ast::ObjectPatProp) {
        self.2 |= matches!(p, ast::ObjectPatProp::Assign(a) if *a.key.sym == *self.1);
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.2 |= *f.ident.sym == *self.1;
        self.inside(&f.function);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.2 |= *c.ident.sym == *self.1;
        c.visit_children_with(self);
    }
    fn visit_function(&mut self, f: &ast::Function) {
        self.inside(f);
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.inside(f);
    }
}

/// Puts the cast in the place of the name.
struct Cast<'c>(&'c str, &'c ast::Expr);

impl VisitMut for Cast<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if matches!(e, ast::Expr::Ident(i) if *i.sym == *self.0) {
            *e = ast::Expr::Paren(ast::ParenExpr { span: e.span(), expr: Box::new(self.1.clone()) });
            return;
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if *i.sym == *self.0 {
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(i.clone().into()), value: Box::new(self.1.clone()) });
            }
            return;
        }
        p.visit_mut_children_with(self);
    }
}

impl VisitMut for LateCasts {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        all.visit_mut_children_with(self);
        let mut at = 0;
        while at < all.len() {
            let found = match &all[at] {
                ast::Stmt::Decl(ast::Decl::Var(v)) if v.kind == ast::VarDeclKind::Const => match &v.decls[..] {
                    [ast::VarDeclarator { name: ast::Pat::Ident(n), init: Some(e), .. }] if n.type_ann.is_none() => match strip(e) {
                        ast::Expr::TsAs(a) if matches!(strip_ts(&a.type_ann), ast::TsType::TsFnOrConstructorType(ast::TsFnOrConstructorType::TsFnType(_))) => match strip(&a.expr) {
                            ast::Expr::Ident(x) if !self.0.contains(&*x.sym) => Some((n.id.sym.to_string(), x.sym.to_string(), strip(e).clone())),
                            _ => None,
                        },
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            };
            let Some((name, of, cast)) = found else {
                at += 1;
                continue;
            };
            let mut bound = Bound::default();
            all[at + 1..].iter().for_each(|s| s.visit_with(&mut bound));
            // Functions before it may use the name too.
            let mut before = Names::default();
            all[..at].iter().for_each(|s| s.visit_with(&mut before));
            let mut clash = Clash(&name, &of, false);
            all[at + 1..].iter().for_each(|s| s.visit_with(&mut clash));
            if name == of || clash.2 || bound.0.contains(&name) || before.0.contains(&name) {
                at += 1;
                continue;
            }
            all.remove(at);
            all[at..].iter_mut().for_each(|s| s.visit_mut_with(&mut Cast(&name, &cast)));
        }
    }
}

#[derive(Default)]
struct Names(std::collections::HashSet<String>);

impl Visit for Names {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0.insert(i.sym.to_string());
    }
}

/// `while ((link = link.next!) !== undefined)` with a parameter `link: Link`:
/// it is `undefined` at the end, whatever its type says. The type becomes
/// `Link | undefined`, and each read `link!`.
struct Ends;

/// The variable in `(link = next!) !== undefined`.
fn ended(b: &ast::BinExpr) -> Option<&ast::AssignExpr> {
    if !matches!(b.op, ast::BinaryOp::EqEq | ast::BinaryOp::EqEqEq | ast::BinaryOp::NotEq | ast::BinaryOp::NotEqEq) {
        return None;
    }
    if !matches!(strip(&b.right), ast::Expr::Ident(i) if &*i.sym == "undefined") && !matches!(strip(&b.right), ast::Expr::Lit(ast::Lit::Null(_))) {
        return None;
    }
    match strip(&b.left) {
        ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign && a.left.as_ident().is_some() && matches!(strip(&a.right), ast::Expr::TsNonNull(_)) => Some(a),
        _ => None,
    }
}

#[derive(Default)]
struct Ended(std::collections::BTreeSet<String>);

impl Visit for Ended {
    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        if let Some(a) = ended(b) {
            self.0.insert(a.left.as_ident().expect("just seen").id.sym.to_string());
        }
        b.visit_children_with(self);
    }
}

struct Sure<'c>(&'c str);

impl Sure<'_> {
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(strip(e), ast::Expr::Ident(i) if *i.sym == *self.0)
    }
}

impl VisitMut for Sure<'_> {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Bin(b) => {
                let own = ended(b).is_some_and(|a| *a.left.as_ident().expect("just seen").id.sym == *self.0);
                if let (true, ast::Expr::Paren(p)) = (own, &mut *b.left) {
                    if let ast::Expr::Assign(a) = &mut *p.expr {
                        a.right.visit_mut_with(self);
                        if let ast::Expr::TsNonNull(n) = &mut *a.right {
                            a.right = n.expr.clone();
                        }
                        return;
                    }
                }
                // `link === undefined`
                for (one, other) in [(&b.left, &b.right), (&b.right, &b.left)] {
                    if self.is(one) && (matches!(strip(other), ast::Expr::Ident(i) if &*i.sym == "undefined") || matches!(strip(other), ast::Expr::Lit(ast::Lit::Null(_)))) {
                        return;
                    }
                }
            }
            ast::Expr::Ident(i) if *i.sym == *self.0 => {
                *e = ast::Expr::TsNonNull(ast::TsNonNullExpr { span: i.span, expr: Box::new(ast::Expr::Ident(i.clone())) });
                return;
            }
            _ => {}
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_prop(&mut self, p: &mut ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            if *i.sym == *self.0 {
                let value = ast::Expr::TsNonNull(ast::TsNonNullExpr { span: i.span, expr: Box::new(ast::Expr::Ident(i.clone())) });
                *p = ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(i.clone().into()), value: Box::new(value) });
            }
            return;
        }
        p.visit_mut_children_with(self);
    }
}

impl VisitMut for Ends {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        let Some(body) = &mut f.body else { return };
        let mut ended = Ended::default();
        body.visit_with(&mut ended);
        for name in ended.0 {
            let mut bound = Bound::default();
            body.visit_with(&mut bound);
            let own = f.params.iter_mut().find_map(|p| match &mut p.pat {
                ast::Pat::Ident(b) if *b.id.sym == *name => b.type_ann.as_mut(),
                _ => None,
            });
            let (Some(t), false) = (own, bound.0.contains(&name)) else { continue };
            let span = t.span;
            let undefined = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUndefinedKeyword }));
            let given = Box::new(ast::TsType::TsParenthesizedType(ast::TsParenthesizedType { span, type_ann: t.type_ann.clone() }));
            let both = ast::TsUnionType { span, types: vec![given, undefined] };
            *t.type_ann = ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(both));
            body.visit_mut_with(&mut Sure(&name));
        }
    }
}

/// `const all = xs.reduce((all, x) => ({ ...all, [x]: f(x) }), {})`, where
/// nothing says what the object holds, as an object that `xs.forEach` stores
/// in: nobody can see the copies.
struct Gathered;

/// Whether `name` is only read as `name[k]`.
struct OnlyRead<'c>(&'c str, bool);

impl Visit for OnlyRead<'_> {
    fn visit_expr(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(c), .. }) if matches!(&**obj, ast::Expr::Ident(i) if *i.sym == *self.0) => c.visit_with(self),
            e => e.visit_children_with(self),
        }
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.1 &= *i.sym != *self.0;
    }
    // It may run later.
    fn visit_function(&mut self, _: &ast::Function) {
        self.1 = false;
    }
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {
        self.1 = false;
    }
    fn visit_assign_expr(&mut self, _: &ast::AssignExpr) {
        self.1 = false;
    }
    fn visit_update_expr(&mut self, _: &ast::UpdateExpr) {
        self.1 = false;
    }
}

fn gathered(e: &ast::Expr) -> Option<ast::Expr> {
    let ast::Expr::Call(c) = strip(e) else { return None };
    let ast::Callee::Expr(callee) = &c.callee else { return None };
    let ast::Expr::Member(m) = &**callee else { return None };
    let [f, init] = &c.args[..] else { return None };
    let reduces = matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "reduce") && c.type_args.is_none() && f.spread.is_none();
    if !reduces || !matches!(strip(&init.expr), ast::Expr::Object(o) if o.props.is_empty()) {
        return None;
    }
    let ast::Expr::Arrow(a) = strip(&f.expr) else { return None };
    let (Some((ast::Pat::Ident(all), rest)), ast::ArrowFunctionBody::Expr(value)) = (a.params.split_first(), &*a.body) else { return None };
    let ast::Expr::Object(o) = strip(value) else { return None };
    let [ast::PropOrSpread::Spread(s), ast::PropOrSpread::Prop(p)] = &o.props[..] else { return None };
    let ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Computed(key), value }) = &**p else { return None };
    let name = &*all.id.sym;
    let mut read = OnlyRead(name, true);
    key.visit_with(&mut read);
    value.visit_with(&mut read);
    m.obj.visit_with(&mut read);
    let own = matches!(strip(&s.expr), ast::Expr::Ident(i) if *i.sym == *name) && all.type_ann.is_none() && a.return_type.is_none();
    if !own || !read.1 || a.is_async || rest.is_empty() || rest.len() > 2 || !rest.iter().all(|p| p.is_ident()) {
        return None;
    }
    // `filled.rs` asks what comes first.
    let (span, first, then) = (c.span, all.id.span, key.span);
    // The constant that gets the object often has the same name.
    let (own, mut key, mut value) = (format!("{name}$all"), key.clone(), value.clone());
    key.visit_mut_with(&mut Cast(name, &ident(&own, then)));
    value.visit_mut_with(&mut Cast(name, &ident(&own, then)));
    let (name, all) = (&*own, ast::BindingIdent::from(ast::Ident::new_no_ctxt(own.as_str().into(), all.id.span)));
    let to = ast::MemberExpr { span, obj: Box::new(ident(name, then)), prop: ast::MemberProp::Computed(key) };
    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(to));
    let store = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: value });
    let body = |stmts: Vec<ast::Stmt>| Box::new(ast::ArrowFunctionBody::FunctionBody(ast::FunctionBody { span, stmts, ..Default::default() }));
    let stmt = |e: ast::Expr| ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(e) });
    let each = ast::Expr::Arrow(ast::ArrowExpr { span, params: rest.to_vec(), body: body(vec![stmt(store)]), ..Default::default() });
    let run = ast::MemberExpr { prop: ast::MemberProp::Ident(ast::IdentName::new("forEach".into(), span)), ..m.clone() };
    let run = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(run))), args: vec![super::records::arg(each)], ..Default::default() };
    let decl = ast::VarDeclarator { span: first, name: ast::Pat::Ident(all), init: Some(init.expr.clone()), definite: false };
    let decl = ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![decl], ..Default::default() };
    let gives = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ident(name, then))) });
    let made = ast::ArrowExpr { span, body: body(vec![ast::Stmt::Decl(ast::Decl::Var(Box::new(decl))), stmt(ast::Expr::Call(run)), gives]), ..Default::default() };
    let made = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Arrow(made)) });
    Some(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(made)), ..Default::default() }))
}

impl VisitMut for Gathered {
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        v.visit_mut_children_with(self);
        for d in v.decls.iter_mut().filter(|d| matches!(&d.name, ast::Pat::Ident(i) if i.type_ann.is_none())) {
            if let Some(e) = d.init.as_deref().and_then(gathered) {
                d.init = Some(Box::new(e));
            }
        }
    }
}

/// `interface Tree<T> extends Map<string, T | Tree<T>> { get(key: ""): T; ... }`,
/// which only says more about the methods of maps, as the type of the maps. A
/// value of it is made by `new Map()`.
struct Maps;

impl VisitMut for Maps {
    fn visit_mut_decl(&mut self, d: &mut ast::Decl) {
        d.visit_mut_children_with(self);
        let ast::Decl::TsInterface(i) = d else { return };
        let [of] = &i.extends[..] else { return };
        let ast::Expr::Ident(name) = &*of.expr else { return };
        let methods: &[&str] = match &*name.sym {
            "Map" => &["get", "set", "has", "delete", "clear", "forEach", "entries", "keys", "values"],
            "Set" => &["add", "has", "delete", "clear", "forEach", "entries", "keys", "values"],
            _ => return,
        };
        let known = |m: &ast::TsTypeElement| matches!(m, ast::TsTypeElement::TsMethodSignature(m) if !m.computed && matches!(&*m.key, ast::Expr::Ident(k) if methods.contains(&&*k.sym)));
        if i.body.body.is_empty() || of.type_args.is_none() || !i.body.body.iter().all(known) {
            return;
        }
        let of = ast::TsTypeRef { span: of.span, type_name: ast::TsEntityName::Ident(name.clone()), type_params: of.type_args.clone() };
        *d = ast::Decl::TsTypeAlias(Box::new(ast::TsTypeAliasDecl { span: i.span, declare: false, id: i.id.clone(), type_params: i.type_params.clone(), type_ann: Box::new(ast::TsType::TsTypeRef(of)) }));
    }
}

/// `this.size! += 1` as `this.size = this.size! + 1`, and `n!++;` like it.
struct SureTargets;

/// A name or `this.a.b`: reading it twice does nothing else.
fn steady(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Ident(_) | ast::Expr::This(_) => true,
        ast::Expr::Member(m) => !m.prop.is_computed() && steady(&m.obj),
        _ => false,
    }
}

fn counted(of: &ast::Expr, op: ast::BinaryOp, by: ast::Expr, span: swc_common::Span) -> Option<ast::Expr> {
    let left = match strip(of) {
        ast::Expr::Ident(i) => ast::SimpleAssignTarget::Ident(i.clone().into()),
        ast::Expr::Member(m) if steady(of) => ast::SimpleAssignTarget::Member(m.clone()),
        _ => return None,
    };
    let now = ast::Expr::TsNonNull(ast::TsNonNullExpr { span, expr: Box::new(of.clone()) });
    let value = ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(now), right: Box::new(by) });
    Some(ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(left), right: Box::new(value) }))
}

impl VisitMut for SureTargets {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Assign(a) = e else { return };
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::TsNonNull(n)) = &a.left else { return };
        let op = a.op.to_update().filter(|op| !matches!(op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing));
        if let Some(new) = op.and_then(|op| counted(&n.expr, op, (*a.right).clone(), a.span)) {
            *e = new;
        }
    }
    fn visit_mut_expr_stmt(&mut self, s: &mut ast::ExprStmt) {
        s.visit_mut_children_with(self);
        let ast::Expr::Update(u) = strip(&s.expr) else { return };
        let ast::Expr::TsNonNull(n) = strip(&u.arg) else { return };
        let one = ast::Expr::Lit(ast::Lit::Num(ast::Number { span: u.span, value: 1.0, raw: None }));
        let op = if u.op == ast::UpdateOp::PlusPlus { ast::BinaryOp::Add } else { ast::BinaryOp::Sub };
        if let Some(new) = counted(&n.expr, op, one, u.span) {
            *s.expr = new;
        }
    }
}

/// `const createMap = () => new Map()`, which does not say of what: each use
/// makes a map of the type that is wanted there. The functions by their names.
#[derive(Default)]
struct Makers(std::collections::HashMap<String, ast::Expr>);

/// The `new Map()` in `() => new Map()`.
fn maker(e: &ast::Expr) -> Option<&ast::Expr> {
    let ast::Expr::Arrow(a) = strip(e) else { return None };
    let ast::ArrowFunctionBody::Expr(made) = &*a.body else { return None };
    let ast::Expr::New(n) = strip(made) else { return None };
    let bare = a.params.is_empty() && !a.is_async && a.return_type.is_none() && n.type_args.is_none() && n.args.as_ref().is_none_or(|a| a.is_empty());
    let known = matches!(&*n.callee, ast::Expr::Ident(c) if matches!(&*c.sym, "Map" | "Set"));
    (bare && known).then(|| strip(made))
}

impl Makers {
    fn of(m: &ast::Module) -> Makers {
        let mut all = Makers::default();
        for i in &m.body {
            let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
            for d in v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const) {
                if let (ast::Pat::Ident(n), Some(e)) = (&d.name, d.init.as_deref()) {
                    if n.type_ann.is_none() && maker(e).is_some() {
                        all.0.insert(n.id.sym.to_string(), strip(e).clone());
                    }
                }
            }
        }
        if !all.0.is_empty() {
            let mut bound = Bound::default();
            m.visit_with(&mut bound);
            all.0.retain(|n, _| ["Map", "Set", n].iter().map(|n| bound.0.iter().filter(|b| b == n).count()).eq([0, 0, 1]));
        }
        all
    }
}

impl VisitMut for Makers {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        for a in &mut c.args {
            if let ast::Expr::Ident(i) = &*a.expr {
                if let Some(f) = self.0.get(&*i.sym) {
                    *a.expr = f.clone();
                }
            }
        }
        let ast::Callee::Expr(f) = &c.callee else { return };
        if let (ast::Expr::Ident(i), true) = (&**f, c.args.is_empty()) {
            if let Some(made) = self.0.get(&*i.sym).and_then(maker) {
                *e = made.clone();
            }
        }
    }
}

/// `each(fn: (value: T, all: List) => void)` in `class List<T = any>`: what
/// `fn` gets is the `List<T>` itself.
struct OwnTypes;

struct OwnType<'c> {
    name: &'c str,
    params: &'c [ast::TsTypeParam],
    /// Whether this is in the parameters of the type of a function.
    given: bool,
}

impl VisitMut for OwnType<'_> {
    fn visit_mut_ts_fn_type(&mut self, f: &mut ast::TsFnType) {
        let before = std::mem::replace(&mut self.given, true);
        f.params.visit_mut_with(self);
        self.given = before;
        f.type_ann.visit_mut_with(self);
    }
    fn visit_mut_ts_type_ref(&mut self, t: &mut ast::TsTypeRef) {
        t.visit_mut_children_with(self);
        if self.given && t.type_params.is_none() && t.type_name.as_ident().is_some_and(|i| *i.sym == *self.name) {
            let of = |p: &ast::TsTypeParam| Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span: t.span, type_name: ast::TsEntityName::Ident(p.name.clone()), type_params: None }));
            t.type_params = Some(Box::new(ast::TsTypeParamInstantiation { span: t.span, params: self.params.iter().map(of).collect() }));
        }
    }
}

fn own_types(name: &str, c: &mut ast::Class) {
    let Some(params) = c.type_params.clone().filter(|p| p.params.iter().all(|p| p.default.is_some())) else { return };
    for m in &mut c.body {
        let ast::ClassMember::Method(m) = m else { continue };
        if !m.is_static && m.function.type_params.is_none() {
            m.function.params.visit_mut_with(&mut OwnType { name, params: &params.params, given: false });
        }
    }
}

impl VisitMut for OwnTypes {
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        c.visit_mut_children_with(self);
        own_types(&c.ident.sym, &mut c.class);
    }
    // Also `export default class List<T = any>`.
    fn visit_mut_class_expr(&mut self, c: &mut ast::ClassExpr) {
        c.visit_mut_children_with(self);
        if let Some(name) = &c.ident {
            own_types(&name.sym, &mut c.class);
        }
    }
}

/// `const add = (x: object) => { Object.defineProperties(x, { ... }) }`, and
/// `const c: Omit<Context, "signal"> = { ... }; add(c); return c as Context;`:
/// the literal has these properties from the start.
struct Defined;

/// A property that such a function defines: its name, and its value or getter.
type Defines = Vec<(ast::PropName, Result<ast::Expr, ast::Expr>)>;

/// The name and the properties of such a function. They must be enumerable.
fn defines(s: &ast::Stmt) -> Option<(String, Defines)> {
    let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
    let [ast::VarDeclarator { name: ast::Pat::Ident(name), init: Some(init), .. }] = &v.decls[..] else { return None };
    let ast::Expr::Arrow(a) = strip(init) else { return None };
    let ([ast::Pat::Ident(x)], ast::ArrowFunctionBody::FunctionBody(b), false) = (&a.params[..], &*a.body, a.is_async) else { return None };
    let [ast::Stmt::Expr(ast::ExprStmt { expr, .. })] = &b.stmts[..] else { return None };
    let ast::Expr::Call(c) = strip(expr) else { return None };
    let [to, of] = &c.args[..] else { return None };
    let all = super::is_member(&c.callee, "Object", "defineProperties") && matches!(strip(&to.expr), ast::Expr::Ident(i) if i.sym == x.id.sym);
    let ast::Expr::Object(o) = strip(&of.expr) else { return None };
    if !all || v.kind != ast::VarDeclKind::Const || o.props.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for p in &o.props {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let ast::Prop::KeyValue(kv) = &**p else { return None };
        let ast::Expr::Object(about) = strip(&kv.value) else { return None };
        let part = |name: &str| {
            about.props.iter().find_map(|p| match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::KeyValue(kv) if matches!(&kv.key, ast::PropName::Ident(k) if &*k.sym == name) => Some(&*kv.value),
                    _ => None,
                },
                _ => None,
            })
        };
        let listed = matches!(part("enumerable"), Some(ast::Expr::Lit(ast::Lit::Bool(b))) if b.value);
        let value = match (part("value"), part("get")) {
            (Some(v), None) => Ok(v.clone()),
            (None, Some(g @ ast::Expr::Arrow(_))) => Err(g.clone()),
            _ => return None,
        };
        if !listed || about.props.len() != 2 {
            return None;
        }
        let mut read = Names::default();
        kv.visit_with(&mut read);
        if read.0.contains(&*x.id.sym) {
            return None;
        }
        out.push((kv.key.clone(), value));
    }
    Some((name.id.sym.to_string(), out))
}

/// Puts the properties into the literals.
struct Defining<'d>(&'d str, &'d Defines);

impl VisitMut for Defining<'_> {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        all.visit_mut_children_with(self);
        let mut at = 0;
        while at + 2 < all.len() {
            if let Some(made) = self.joined(&all[at..at + 3]) {
                all.splice(at..at + 3, made);
            }
            at += 1;
        }
    }
}

impl Defining<'_> {
    fn joined(&self, three: &[ast::Stmt]) -> Option<Vec<ast::Stmt>> {
        let [ast::Stmt::Decl(ast::Decl::Var(v)), ast::Stmt::Expr(call), ast::Stmt::Return(ret)] = three else { return None };
        let [ast::VarDeclarator { name: ast::Pat::Ident(x), init: Some(init), .. }] = &v.decls[..] else { return None };
        let is = |e: &ast::Expr, name: &str| matches!(strip(e), ast::Expr::Ident(i) if *i.sym == *name);
        let ast::Expr::Object(o) = strip(init) else { return None };
        let ast::Expr::Call(c) = strip(&call.expr) else { return None };
        let ast::Expr::TsAs(cast) = strip(ret.arg.as_deref()?) else { return None };
        let calls = matches!(&c.callee, ast::Callee::Expr(f) if is(f, self.0)) && matches!(&c.args[..], [a] if is(&a.expr, &x.id.sym));
        if !calls || !is(&cast.expr, &x.id.sym) {
            return None;
        }
        let (span, mut o, mut out) = (o.span, o.clone(), Vec::new());
        for (i, (key, value)) in self.1.iter().enumerate() {
            let prop = match value {
                Ok(v) => ast::Prop::KeyValue(ast::KeyValueProp { key: key.clone(), value: Box::new(v.clone()) }),
                // The function stays outside: its `this` is that of the code
                // around it.
                Err(get) => {
                    let name = format!("{}$get{i}", self.0);
                    let id = ast::BindingIdent::from(ast::Ident::new_no_ctxt(name.as_str().into(), span));
                    let decl = ast::VarDeclarator { span, name: ast::Pat::Ident(id), init: Some(Box::new(get.clone())), definite: false };
                    out.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![decl], ..Default::default() }))));
                    let read = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(&name, span))), ..Default::default() };
                    let give = ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(ast::Expr::Call(read))) });
                    ast::Prop::Getter(ast::GetterProp { span, key: key.clone(), function: Box::new(ast::Function { span, body: Some(ast::FunctionBody { span, stmts: vec![give], ..Default::default() }), ..Default::default() }) })
                }
            };
            o.props.push(ast::PropOrSpread::Prop(Box::new(prop)));
        }
        let made = ast::TsAsExpr { expr: Box::new(ast::Expr::Object(o)), ..cast.clone() };
        out.push(ast::Stmt::Return(ast::ReturnStmt { span: ret.span, arg: Some(Box::new(ast::Expr::TsAs(made))) }));
        Some(out)
    }
}

impl VisitMut for Defined {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        let mut at = 0;
        while at < all.len() {
            if let Some((name, props)) = defines(&all[at]) {
                let mut bound = Bound::default();
                all.visit_with(&mut bound);
                if bound.0.iter().filter(|b| **b == name).count() == 1 {
                    all[at + 1..].iter_mut().for_each(|s| s.visit_mut_with(&mut Defining(&name, &props)));
                    let mut used = Names::default();
                    all[at + 1..].iter().for_each(|s| s.visit_with(&mut used));
                    if !used.0.contains(&name) {
                        all.remove(at);
                        continue;
                    }
                }
            }
            at += 1;
        }
        all.visit_mut_children_with(self);
    }
}

/// `Object.defineProperties(x, ...)` of an `x: object` or `x: T`, any object at
/// all, only throws yet: packages have it where they seldom come.
#[derive(Default)]
struct DefinesOnAny(Vec<HashSet<String>>);

impl VisitMut for DefinesOnAny {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let types: HashSet<&str> = f.type_params.iter().flat_map(|t| t.params.iter().map(|p| &*p.name.sym)).collect();
        let any = |t: &ast::TsType| match super::strip_ts(t) {
            ast::TsType::TsKeywordType(k) => k.kind == ast::TsKeywordTypeKind::TsObjectKeyword,
            ast::TsType::TsTypeRef(r) => matches!(&r.type_name, ast::TsEntityName::Ident(i) if types.contains(&*i.sym)),
            _ => false,
        };
        let params = f.params.iter().filter_map(|p| match &p.pat {
            ast::Pat::Ident(b) if b.type_ann.as_ref().is_some_and(|t| any(&t.type_ann)) => Some(b.id.sym.to_string()),
            _ => None,
        });
        let params = params.collect();
        self.0.push(params);
        f.visit_mut_children_with(self);
        self.0.pop();
    }
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let on = super::is_member(&c.callee, "Object", "defineProperties") && matches!(&c.args[..], [x, _] if matches!(strip(&x.expr), ast::Expr::Ident(i) if self.0.last().is_some_and(|p| p.contains(&*i.sym))));
        if on {
            c.callee = ast::Callee::Expr(Box::new(ident("__definesOf", c.span)));
            c.args.truncate(1);
        }
    }
}

/// `result: Result = undefined!` of a class is `result!: Result`.
struct LaterFields;

impl VisitMut for LaterFields {
    fn visit_mut_class_member(&mut self, m: &mut ast::ClassMember) {
        m.visit_mut_children_with(self);
        let (value, definite, typed) = match m {
            ast::ClassMember::ClassProp(p) => (&mut p.value, &mut p.definite, p.type_ann.is_some()),
            ast::ClassMember::PrivateProp(p) => (&mut p.value, &mut p.definite, p.type_ann.is_some()),
            _ => return,
        };
        let later = matches!(value.as_deref().map(strip), Some(ast::Expr::TsNonNull(n)) if matches!(strip(&n.expr), ast::Expr::Ident(i) if &*i.sym == "undefined"));
        if later && typed {
            (*value, *definite) = (None, true);
        }
    }
}

/// `Object.getOwnPropertySymbols(x)`
struct Symbols;

impl VisitMut for Symbols {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = e else { return };
        if super::is_member(&c.callee, "Object", "getOwnPropertySymbols") && c.args.len() == 1 && c.args[0].spread.is_none() {
            let span = c.span;
            let elem_type = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsSymbolKeyword }));
            let type_ann = Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type }));
            let expr = Box::new(super::this::call("__symbolsOf", vec![(*c.args[0].expr).clone()], span));
            let list = ast::Expr::TsAs(ast::TsAsExpr { span, expr, type_ann });
            *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(list) });
        }
    }
}

/// `Maybe<{}>`: a `{}` is also a number or a string.
struct Something;

impl VisitMut for Something {
    fn visit_mut_ts_type_param_instantiation(&mut self, p: &mut ast::TsTypeParamInstantiation) {
        p.visit_mut_children_with(self);
        for t in &mut p.params {
            if let ast::TsType::TsTypeLit(ast::TsTypeLit { span, members }) = &**t {
                if members.is_empty() {
                    **t = ast::TsType::TsKeywordType(ast::TsKeywordType { span: *span, kind: ast::TsKeywordTypeKind::TsUnknownKeyword });
                }
            }
        }
    }
    // `<T extends {}>`
    fn visit_mut_ts_type_param(&mut self, p: &mut ast::TsTypeParam) {
        p.visit_mut_children_with(self);
        if let Some(ast::TsType::TsTypeLit(l)) = p.constraint.as_deref() {
            if l.members.is_empty() {
                p.constraint = Some(Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span: l.span, kind: ast::TsKeywordTypeKind::TsUnknownKeyword })));
            }
        }
    }
    fn visit_mut_ts_type_ref(&mut self, r: &mut ast::TsTypeRef) {
        // `Partial<{}>` and the like ask for its members.
        let utility = matches!(&r.type_name, ast::TsEntityName::Ident(i) if matches!(&*i.sym, "Partial" | "Required" | "Readonly" | "Pick" | "Omit" | "Record" | "NonNullable" | "Exclude" | "Extract"));
        match &mut r.type_params {
            Some(p) if utility => p.visit_mut_children_with(self),
            p => p.visit_mut_with(self),
        }
    }
}

/// The declaration in `i`, exported or not.
fn declaration(i: &mut ast::ModuleItem) -> Option<&mut ast::Decl> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => Some(d),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => Some(&mut e.decl),
        _ => None,
    }
}

/// How often each name is used, as a type or a value.
#[derive(Default)]
struct Named {
    types: HashMap<String, usize>,
    values: HashSet<String>,
}

impl Visit for Named {
    fn visit_ts_entity_name(&mut self, n: &ast::TsEntityName) {
        if let ast::TsEntityName::Ident(i) = n {
            *self.types.entry(i.sym.to_string()).or_default() += 1;
        }
        n.visit_children_with(self);
    }
    fn visit_ts_expr_with_type_args(&mut self, e: &ast::TsExprWithTypeArgs) {
        if let ast::Expr::Ident(i) = &*e.expr {
            *self.types.entry(i.sym.to_string()).or_default() += 1;
        }
        e.type_args.visit_with(self);
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            self.values.insert(i.sym.to_string());
        }
        e.visit_children_with(self);
    }
}

/// `export const Maybe: MaybeConstructor = Impl as MaybeConstructor;` of a
/// class `Impl` and an interface with its `new (...)` and static methods: the
/// class by another name. `declare class Tagged { private readonly [tag]: "a" }`,
/// which only types name, is an interface.
fn constructors(m: &mut ast::Module) -> Vec<(String, String)> {
    let mut names = Vec::new();
    // `declare const tag: unique symbol; interface I<T> { [tag]: T }`: no
    // object has such a field.
    let mut tags = HashSet::new();
    for d in m.body.iter_mut().filter_map(declaration) {
        if let ast::Decl::Var(v) = d {
            let unique = |t: &ast::TsType| matches!(t, ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::Unique);
            let names = v.decls.iter().filter(|_| v.declare).filter_map(|d| d.name.as_ident()).filter(|b| b.type_ann.as_ref().is_some_and(|t| unique(&t.type_ann)));
            tags.extend(names.map(|b| b.id.sym.to_string()));
        }
    }
    for d in m.body.iter_mut().filter_map(declaration) {
        if let ast::Decl::TsInterface(i) = d {
            i.body.body.retain(|m| !matches!(m, ast::TsTypeElement::TsPropertySignature(p) if p.computed && p.key.as_ident().is_some_and(|k| tags.contains(&*k.sym))));
        }
    }
    let mut named = Named::default();
    m.visit_with(&mut named);
    let (mut classes, mut makers) = (HashSet::new(), HashSet::new());
    for d in m.body.iter_mut().filter_map(declaration) {
        match d {
            ast::Decl::Class(c) if !c.declare => {
                classes.insert(c.ident.sym.to_string());
                // `declare readonly [tag]: T;` is only there for the types.
                c.class.body.retain(|m| !matches!(m, ast::ClassMember::ClassProp(p) if p.declare && !p.is_static && p.key.is_computed()));
            }
            ast::Decl::TsInterface(i) if i.extends.is_empty() => {
                let made = i.body.body.len() > 1 && i.body.body.iter().any(|m| m.is_ts_construct_signature_decl());
                // `{ ok: typeof Impl.ok }`
                let member = |m: &ast::TsTypeElement| matches!(m, ast::TsTypeElement::TsPropertySignature(p) if p.type_ann.as_ref().is_some_and(|t| matches!(&*t.type_ann, ast::TsType::TsTypeQuery(q) if matches!(&q.expr_name, ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::TsQualifiedName(_))))));
                if made || !i.body.body.is_empty() && i.body.body.iter().all(member) {
                    makers.insert(i.id.sym.to_string());
                }
            }
            _ => {}
        }
    }
    let mut done: HashMap<String, usize> = HashMap::new();
    for d in m.body.iter_mut().filter_map(declaration) {
        if let ast::Decl::Class(c) = d {
            let fields = c.class.super_class.is_none() && c.class.type_params.is_none() && c.class.body.iter().all(|m| matches!(m, ast::ClassMember::ClassProp(p) if !p.is_static));
            if !c.declare || !fields || named.values.contains(&*c.ident.sym) {
                continue;
            }
            let member = |m: &ast::ClassMember| {
                let ast::ClassMember::ClassProp(p) = m else { return None };
                let ast::PropName::Ident(k) = &p.key else { return None };
                let key = Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(k.sym.clone(), k.span)));
                Some(ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature { span: p.span, readonly: p.readonly, key, computed: false, optional: p.is_optional, type_ann: p.type_ann.clone() }))
            };
            let body = ast::TsInterfaceBody { span: c.class.span, body: c.class.body.iter().filter_map(member).collect() };
            *d = ast::Decl::TsInterface(Box::new(ast::TsInterfaceDecl { span: c.class.span, id: c.ident.clone(), declare: false, type_params: None, extends: Vec::new(), body }));
            continue;
        }
        let ast::Decl::Var(v) = d else { continue };
        for d in v.decls.iter_mut().filter(|_| v.kind == ast::VarDeclKind::Const) {
            let (ast::Pat::Ident(name), Some(init)) = (&mut d.name, &mut d.init) else { continue };
            let maker = |t: &ast::TsType| matches!(t, ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) if makers.contains(&*i.sym)).then(|| t.as_ts_type_ref().and_then(|r| r.type_name.as_ident()).map(|i| i.sym.to_string())).flatten();
            let ann = name.type_ann.as_ref().and_then(|t| maker(&t.type_ann));
            let (cast, class) = match strip(init) {
                ast::Expr::TsAs(a) => (maker(&a.type_ann), strip(&a.expr)),
                e => (None, e),
            };
            let Some(class) = class.as_ident().filter(|c| classes.contains(&*c.sym) && (ann.is_some() || cast.is_some())).cloned() else { continue };
            ann.into_iter().chain(cast).for_each(|i| *done.entry(i).or_default() += 1);
            name.type_ann = None;
            names.push((name.id.sym.to_string(), class.sym.to_string()));
            *init = Box::new(ast::Expr::Ident(class));
        }
    }
    // Nothing else names the interface: what it has is not looked at.
    for d in m.body.iter_mut().filter_map(declaration) {
        if let ast::Decl::TsInterface(i) = d {
            if done.get(&*i.id.sym).is_some_and(|n| named.types.get(&*i.id.sym) == Some(n)) {
                i.type_params = None;
                i.body.body.clear();
            }
        }
    }
    names
}

/// The names that `m` declares, in any scope, and how often.
#[derive(Default)]
struct Declares(HashMap<String, usize>);

impl Declares {
    fn add(&mut self, i: &ast::Ident) {
        *self.0.entry(i.sym.to_string()).or_default() += 1;
    }
}

impl Visit for Declares {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.add(&i.id);
        i.visit_children_with(self);
    }
    fn visit_ts_type_param(&mut self, p: &ast::TsTypeParam) {
        self.add(&p.name);
        p.visit_children_with(self);
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.add(&p.key.id);
        p.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.add(&f.ident);
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.add(&c.ident);
        c.visit_children_with(self);
    }
    fn visit_fn_expr(&mut self, f: &ast::FnExpr) {
        f.ident.iter().for_each(|i| self.add(i));
        f.visit_children_with(self);
    }
    fn visit_class_expr(&mut self, c: &ast::ClassExpr) {
        c.ident.iter().for_each(|i| self.add(i));
        c.visit_children_with(self);
    }
    fn visit_import_decl(&mut self, d: &ast::ImportDecl) {
        d.specifiers.iter().for_each(|s| self.add(s.local()));
    }
}

/// Whether `t` is the type `name<A, B>` for one of `names`, with just the
/// parameters `own`, or a union of such types.
fn is_one_of(t: &ast::TsType, own: &[String], names: &HashSet<String>) -> bool {
    match t {
        ast::TsType::TsParenthesizedType(p) => is_one_of(&p.type_ann, own, names),
        ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => u.types.iter().all(|t| is_one_of(t, own, names)),
        ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params, .. }) => {
            let given: Vec<_> = type_params.iter().flat_map(|p| &p.params).collect();
            let same = |(t, n): (&&Box<ast::TsType>, &String)| matches!(&***t, ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) if &*i.sym == n);
            names.contains(&*i.sym) && given.len() == own.len() && given.iter().zip(own).all(same)
        }
        _ => false,
    }
}

fn param_names(p: &Option<Box<ast::TsTypeParamDecl>>) -> Vec<String> {
    p.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()).collect()
}

/// A class that the file only shows by another name, `export const M = C;`,
/// has that name, also where `type M<T>` is no more than `C<T>`. Gives each
/// new name with the one in the source.
fn shown_as(m: &mut ast::Module, names: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut declares = Declares::default();
    m.visit_with(&mut declares);
    let mut done: Vec<(String, String)> = Vec::new();
    for (new, old) in names {
        let once = |n: &String| declares.0.get(n) == Some(&1);
        let exported = m.body.iter().any(|i| match i {
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => matches!(&e.decl, ast::Decl::Class(c) if *c.ident.sym == *old),
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportNamed(e)) => e.src.is_none() && e.specifiers.iter().any(|s| matches!(s, ast::ExportSpecifier::Named(n) if n.orig.atom().as_str() == old)),
            _ => false,
        });
        let is_const = |d: &ast::Decl| matches!(d, ast::Decl::Var(v) if v.decls.len() == 1 && matches!(&v.decls[0].name, ast::Pat::Ident(b) if *b.id.sym == *new));
        if exported || !once(&new) || !once(&old) || done.iter().any(|(_, o)| *o == old) || !m.body.iter_mut().filter_map(declaration).any(|d| is_const(d)) {
            continue;
        }
        // The types that are the class with the same parameters.
        let mut same = HashSet::from([old.clone()]);
        let mut fits = true;
        for _ in 0..3 {
            for d in m.body.iter_mut().filter_map(declaration) {
                match d {
                    ast::Decl::TsTypeAlias(a) => {
                        let is = is_one_of(&a.type_ann, &param_names(&a.type_params), &same);
                        fits &= *a.id.sym != *new || is || same.len() == 1;
                        if is {
                            same.insert(a.id.sym.to_string());
                        }
                    }
                    ast::Decl::TsInterface(i) => fits &= *i.id.sym != *new,
                    _ => {}
                }
            }
        }
        let typed = m.body.iter_mut().filter_map(declaration).any(|d| matches!(d, ast::Decl::TsTypeAlias(a) if *a.id.sym == *new));
        if !fits || typed && !same.contains(&new) {
            continue;
        }
        let shows = m.body.iter().any(|i| matches!(i, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) if is_const(&e.decl)));
        m.body.retain_mut(|i| !declaration(i).is_some_and(|d| is_const(d) || matches!(d, ast::Decl::TsTypeAlias(a) if *a.id.sym == *new)));
        m.visit_mut_with(&mut super::nested::Global::one(&old, &new));
        for i in &mut m.body {
            if let ast::ModuleItem::Stmt(ast::Stmt::Decl(d @ ast::Decl::Class(_))) = i {
                if shows && d.as_class().is_some_and(|c| *c.ident.sym == *new) {
                    let (span, decl) = (swc_common::Spanned::span(d), d.clone());
                    *i = ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { span, decl }));
                }
            }
        }
        done.push((new, old));
    }
    done
}

/// `interface Ok<T> extends Omit<Impl<T>, "error"> { isOk: true; ... }` of a
/// class `Impl` that has every member which the interface names: what a cast
/// of an `Impl` gives, so it is the class. `Ok<T> | Err<T>` is one type then.
fn faces(m: &mut ast::Module) {
    let mut classes: HashMap<String, HashSet<String>> = HashMap::new();
    for d in m.body.iter_mut().filter_map(declaration) {
        if let ast::Decl::Class(c) = d {
            let name = |m: &ast::ClassMember| match m {
                ast::ClassMember::Method(m) if !m.is_static => m.key.as_ident().map(|k| k.sym.to_string()),
                ast::ClassMember::ClassProp(p) if !p.is_static => p.key.as_ident().map(|k| k.sym.to_string()),
                _ => None,
            };
            if !c.declare {
                classes.insert(c.ident.sym.to_string(), c.class.body.iter().filter_map(name).collect());
            }
        }
    }
    // `Omit<C, "a">` as `C`
    let omits = |e: &ast::TsExprWithTypeArgs| {
        let of = e.type_args.as_ref().filter(|_| e.expr.as_ident().is_some_and(|n| &*n.sym == "Omit"))?;
        matches!(&of.params[..], [_, _]).then(|| of.params[0].clone())
    };
    let class_of = |t: &ast::TsType| match t {
        ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(c), .. }) => Some(c.sym.to_string()),
        _ => None,
    };
    let mut shown = HashSet::new();
    for d in m.body.iter_mut().filter_map(declaration) {
        if let ast::Decl::TsInterface(i) = d {
            shown.extend(i.extends.iter().filter_map(omits).filter_map(|t| class_of(&t)));
        }
    }
    for d in m.body.iter_mut().filter_map(declaration) {
        let ast::Decl::TsInterface(i) = d else { continue };
        let [e] = &i.extends[..] else { continue };
        // Beside such an interface, one that `extends Impl<T>`.
        let whole = || {
            let c = e.expr.as_ident().filter(|c| shown.contains(&*c.sym))?;
            Some(Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span: e.span, type_name: ast::TsEntityName::Ident(c.clone()), type_params: e.type_args.clone() })))
        };
        let Some(of) = omits(e).or_else(whole) else { continue };
        let Some(c) = class_of(&of) else { continue };
        let Some(has) = classes.get(&c) else { continue };
        let named = |m: &ast::TsTypeElement| {
            let key = match m {
                ast::TsTypeElement::TsPropertySignature(p) => &p.key,
                ast::TsTypeElement::TsMethodSignature(m) => &m.key,
                _ => return false,
            };
            key.as_ident().is_some_and(|k| has.contains(&*k.sym))
        };
        if i.body.body.iter().all(named) {
            let (id, type_params, type_ann) = (i.id.clone(), i.type_params.clone(), of);
            *d = ast::Decl::TsTypeAlias(Box::new(ast::TsTypeAliasDecl { span: i.span, declare: false, id, type_params, type_ann }));
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) -> Vec<(String, String)> {
    m.visit_mut_with(&mut Something);
    let names = constructors(m);
    faces(m);
    let names = shown_as(m, names);
    m.visit_mut_with(&mut Symbols);
    m.visit_mut_with(&mut Maps);
    let mut makers = Makers::of(m);
    if !makers.0.is_empty() {
        m.visit_mut_with(&mut makers);
    }
    m.visit_mut_with(&mut LaterFields);
    m.visit_mut_with(&mut OwnTypes);
    m.visit_mut_with(&mut Defined);
    m.visit_mut_with(&mut DefinesOnAny::default());
    m.visit_mut_with(&mut SureTargets);
    m.visit_mut_with(&mut Ends);
    m.visit_mut_with(&mut Gathered);
    let assigned = super::captures::assigned(m);
    m.visit_mut_with(&mut LateCasts(assigned));
    let mut empties = Empties::default();
    m.visit_with(&mut empties);
    if !empties.spread.is_empty() {
        empties.take(m);
        m.visit_mut_with(&mut empties);
    }
    m.visit_mut_with(&mut Later);
    let mut found = Found::default();
    m.visit_with(&mut found);
    let mut only = found.named.intersection(&found.symbols);
    if let (Some(name), None, false) = (only.next(), only.next(), found.any) {
        m.visit_mut_with(&mut Only(name.clone()));
    }
    m.visit_mut_with(&mut found);
    names
}
