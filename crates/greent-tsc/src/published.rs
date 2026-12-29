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

pub(super) fn rewrite(m: &mut ast::Module) {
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
}
