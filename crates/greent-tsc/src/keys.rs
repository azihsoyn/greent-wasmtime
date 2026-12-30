//! What `k` can be in `x[k]`, where its declaration tells: `k: "a" | "b"`, or
//! `k` goes through `["a", "b"] as const`. Only these fields give the type of
//! `x[k]`.

use std::collections::HashMap;
use std::rc::Rc;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{objects::literal_text, strip, Func, Ty, R};

#[derive(Clone)]
pub(super) enum Key {
    Type(Rc<ast::TsType>),
    /// As `Compiler::literals` writes them.
    Texts(Vec<String>),
    /// The variable is a list of these.
    List(Vec<String>),
    /// The variable is a `{ go: "go", .. } as const`: the texts by field.
    Object(HashMap<String, Vec<String>>),
    Unknown,
}

/// Those of a module, by where the key is.
pub(super) type Keys = HashMap<u32, Key>;

pub(super) fn of(module: &ast::Module) -> Keys {
    let mut f = Find { found: HashMap::new(), scopes: vec![HashMap::new()] };
    module.visit_with(&mut f);
    f.found
}

struct Find {
    found: Keys,
    scopes: Vec<HashMap<String, Key>>,
}

impl Find {
    fn inside(&mut self, f: impl FnOnce(&mut Self)) {
        self.scopes.push(HashMap::new());
        f(self);
        self.scopes.pop();
    }

    fn known(&self, name: &str) -> Key {
        self.scopes.iter().rev().find_map(|s| s.get(name)).cloned().unwrap_or(Key::Unknown)
    }

    /// The names of `p`; `alone` is what `p` is if it is a name without a type.
    fn declare(&mut self, p: &ast::Pat, alone: Key) {
        let scope = self.scopes.last_mut().expect("never empty");
        match p {
            ast::Pat::Ident(i) => {
                let object = matches!(alone, Key::Object(_)).then(|| alone.clone());
                let is = i.type_ann.as_ref().map_or(alone, |t| Key::Type(Rc::new((*t.type_ann).clone())));
                // The type of a constant with `as const` tells less than its value.
                let is = if let (Some(_), Some(o)) = (&i.type_ann, object) { o } else { is };
                scope.insert(i.id.sym.to_string(), is);
            }
            ast::Pat::Array(a) => a.elems.iter().flatten().for_each(|p| self.declare(p, Key::Unknown)),
            ast::Pat::Rest(r) => self.declare(&r.arg, Key::Unknown),
            ast::Pat::Assign(a) => self.declare(&a.left, Key::Unknown),
            ast::Pat::Object(o) => {
                for p in &o.props {
                    match p {
                        ast::ObjectPatProp::KeyValue(kv) => self.declare(&kv.value, Key::Unknown),
                        ast::ObjectPatProp::Rest(r) => self.declare(&r.arg, Key::Unknown),
                        ast::ObjectPatProp::Assign(a) => {
                            self.scopes.last_mut().expect("never empty").insert(a.key.id.sym.to_string(), Key::Unknown);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn key(&mut self, e: &ast::Expr) {
        // `x[KEYS.go]`
        if let ast::Expr::Member(ast::MemberExpr { span, obj, prop: ast::MemberProp::Ident(p) }) = strip(e) {
            let ast::Expr::Ident(o) = strip(obj) else { return };
            let Key::Object(fields) = self.known(&o.sym) else { return };
            if let Some(l) = fields.get(&*p.sym) {
                self.found.insert(span.lo.0, Key::Texts(l.clone()));
            }
            return;
        }
        let ast::Expr::Ident(i) = strip(e) else { return };
        if let k @ (Key::Type(_) | Key::Texts(_)) = self.known(&i.sym) {
            self.found.insert(i.span.lo.0, k);
        }
    }

    /// The strings of `["a", "b"] as const`, or of a variable that holds it.
    fn list(&self, e: &ast::Expr) -> Option<Vec<String>> {
        match strip(e) {
            ast::Expr::Ident(i) => match self.known(&i.sym) {
                Key::List(l) => Some(l),
                _ => None,
            },
            ast::Expr::TsConstAssertion(a) => {
                let ast::Expr::Array(a) = strip(&a.expr) else { return None };
                a.elems.iter().map(|e| e.as_ref().filter(|e| e.spread.is_none()).and_then(|e| literal_text(&e.expr))).collect()
            }
            _ => None,
        }
    }
}

/// The strings in `{ go: "go", stop: "stop" } as const`.
fn texts(e: &ast::Expr) -> Option<HashMap<String, Vec<String>>> {
    let ast::Expr::TsConstAssertion(a) = (match strip(e) {
        ast::Expr::TsSatisfies(s) => strip(&s.expr),
        e => e,
    }) else { return None };
    let ast::Expr::Object(o) = strip(&a.expr) else { return None };
    let field = |p: &ast::PropOrSpread| {
        let ast::Prop::KeyValue(kv) = &**p.as_prop()? else { return None };
        Some((super::objects::prop_name(&kv.key)?, either(&kv.value)?))
    };
    if o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Spread(_))) {
        return None;
    }
    Some(o.props.iter().filter_map(field).collect())
}

/// The strings that `row ? "w" : "h"` can be.
fn either(e: &ast::Expr) -> Option<Vec<String>> {
    match strip(e) {
        ast::Expr::Cond(c) => {
            let mut all = either(&c.cons)?;
            all.extend(either(&c.alt)?);
            Some(all)
        }
        e @ ast::Expr::Lit(ast::Lit::Str(_)) => literal_text(e).map(|t| vec![t]),
        _ => None,
    }
}

impl Visit for Find {
    fn visit_function(&mut self, f: &ast::Function) {
        self.inside(|this| {
            f.params.iter().for_each(|p| this.declare(&p.pat, Key::Unknown));
            f.visit_children_with(this);
        });
    }

    fn visit_constructor(&mut self, c: &ast::Constructor) {
        self.inside(|this| {
            for p in &c.params {
                match p {
                    ast::ParamOrTsParamProp::Param(p) => this.declare(&p.pat, Key::Unknown),
                    ast::ParamOrTsParamProp::TsParamProp(p) => match &p.param {
                        ast::TsParamPropParam::Ident(i) => this.declare(&ast::Pat::Ident(i.clone()), Key::Unknown),
                        ast::TsParamPropParam::Assign(a) => this.declare(&a.left, Key::Unknown),
                    },
                }
            }
            c.visit_children_with(this);
        });
    }

    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.inside(|this| {
            f.params.iter().for_each(|p| this.declare(p, Key::Unknown));
            f.visit_children_with(this);
        });
    }

    fn visit_block_stmt(&mut self, b: &ast::BlockStmt) {
        self.inside(|this| b.visit_children_with(this));
    }

    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        self.inside(|this| f.visit_children_with(this));
    }

    fn visit_for_in_stmt(&mut self, f: &ast::ForInStmt) {
        self.inside(|this| f.visit_children_with(this));
    }

    fn visit_catch_clause(&mut self, c: &ast::CatchClause) {
        self.inside(|this| {
            c.param.iter().for_each(|p| this.declare(p, Key::Unknown));
            c.visit_children_with(this);
        });
    }

    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        let list = self.list(&f.right);
        self.inside(|this| {
            f.right.visit_with(this);
            f.left.visit_with(this);
            if let (ast::ForHead::VarDecl(d), Some(list)) = (&f.left, list) {
                if let (ast::VarDeclKind::Const, [d]) = (d.kind, &d.decls[..]) {
                    this.declare(&d.name, Key::Texts(list));
                }
            }
            f.body.visit_with(this);
        });
    }

    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        v.visit_children_with(self);
        for d in &v.decls {
            let init = d.init.as_deref().filter(|_| v.kind == ast::VarDeclKind::Const);
            let is = match (init.and_then(|e| self.list(e)), init.map(strip)) {
                (Some(l), _) => Key::List(l),
                (None, Some(e @ ast::Expr::Cond(_))) => either(e).map_or(Key::Unknown, Key::Texts),
                (None, _) if init.and_then(texts).is_some() => Key::Object(init.and_then(texts).unwrap_or_default()),
                (None, Some(ast::Expr::TsConstAssertion(a))) => either(&a.expr).map_or(Key::Unknown, Key::Texts),
                (None, Some(e @ ast::Expr::Lit(ast::Lit::Str(_)))) if matches!(&d.name, ast::Pat::Ident(b) if b.type_ann.is_none()) => either(e).map_or(Key::Unknown, Key::Texts),
                _ => Key::Unknown,
            };
            self.declare(&d.name, is);
        }
    }

    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        // `get(o, k)`
        if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident()) {
            c.args.iter().filter(|a| strip(&a.expr).is_ident()).for_each(|a| self.key(&a.expr));
        }
        // `(["a", "b"] as const).map((k) => x[k])`
        let list = match &c.callee {
            ast::Callee::Expr(f) => match strip(f) {
                ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. })
                    if matches!(&*p.sym, "map" | "flatMap" | "forEach" | "filter" | "some" | "every" | "find") =>
                {
                    self.list(obj)
                }
                _ => None,
            },
            _ => None,
        };
        let (Some(list), Some(ast::Expr::Arrow(f))) = (list, c.args.first().map(|a| strip(&a.expr))) else { return c.visit_children_with(self) };
        c.callee.visit_with(self);
        self.inside(|this| {
            for (i, p) in f.params.iter().enumerate() {
                this.declare(p, if i == 0 { Key::Texts(list.clone()) } else { Key::Unknown });
            }
            f.body.visit_with(this);
        });
        c.args[1..].iter().for_each(|a| a.visit_with(self));
    }

    fn visit_prop_name(&mut self, p: &ast::PropName) {
        if let ast::PropName::Computed(c) = p {
            self.key(&c.expr);
        }
        p.visit_children_with(self);
    }

    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if let ast::MemberProp::Computed(c) = &m.prop {
            self.key(&c.expr);
        }
        m.visit_children_with(self);
    }
}

impl super::Compiler<'_> {
    /// The literals that key `e` can be; none if that is not known.
    pub(super) fn key_texts(&self, e: &ast::Expr) -> Vec<String> {
        match strip(e) {
            ast::Expr::Ident(i) if !self.in_javascript => match self.keys.get(&i.span.lo.0) {
                Some(Key::Type(t)) => {
                    let mut all = self.literals(t, 0);
                    all.extend(self.class_keys(t));
                    all
                }
                Some(Key::Texts(l)) => l.clone(),
                _ => Vec::new(),
            },
            ast::Expr::Member(m) if !self.in_javascript => match self.keys.get(&m.span.lo.0) {
                Some(Key::Texts(l)) => l.clone(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// `{ [k]: v }` as `{ go: v }` after `const k = "go"`.
    pub(super) fn known_names(&self, o: &ast::ObjectLit) -> Option<ast::ObjectLit> {
        if self.in_javascript {
            return None;
        }
        let name = |key: &ast::PropName| {
            let ast::PropName::Computed(c) = key else { return None };
            match &self.key_texts(&c.expr)[..] {
                [t] if t.starts_with('s') => Some(ast::PropName::Str(ast::Str { span: c.span, value: t[1..].into(), raw: None })),
                _ => None,
            }
        };
        let (mut out, mut any) = (o.clone(), false);
        for p in &mut out.props {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            let key = match &mut **p {
                ast::Prop::KeyValue(kv) => &mut kv.key,
                ast::Prop::Method(m) => &mut m.key,
                _ => continue,
            };
            if let Some(known) = name(key) {
                (*key, any) = (known, true);
            }
        }
        any.then_some(out)
    }

    /// `{ ...o, [k]: v }` of an object type: a copy whose field `k` is then
    /// stored. Without an expected type it has that of `o`, if `k` is known to
    /// be one of its fields.
    pub(super) fn keyed_literal(&mut self, func: &mut Func, o: &ast::ObjectLit, hint: Option<Ty>) -> R<Option<Ty>> {
        fn key(p: &ast::PropOrSpread) -> Option<&ast::Expr> {
            let ast::PropOrSpread::Prop(p) = p else { return None };
            let ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Computed(c), .. }) = &**p else { return None };
            (!matches!(strip(&c.expr), ast::Expr::Lit(_))).then_some(&*c.expr)
        }
        let Some(from) = o.props.iter().position(|p| key(p).is_some()).filter(|_| !self.in_javascript) else { return Ok(None) };
        let (first, rest) = o.props.split_at(from);
        let object = |this: &Self, t: Ty| matches!(t, Ty::Obj(c) if this.classes[c].object.is_some() && this.named(c).next().is_some()) && this.record_value(t).is_none();
        let ty = match (hint, first) {
            (Some(t), _) => t,
            (None, [ast::PropOrSpread::Spread(s), ..]) => {
                let t = self.type_aside(func, &s.expr)?;
                let Ty::Obj(c) = t else { return Ok(None) };
                let known = |e: &ast::Expr| {
                    let texts = self.key_texts(e);
                    !texts.is_empty() && texts.iter().all(|t| self.field(c, &t[1..]).is_some())
                };
                if !rest.iter().filter_map(key).all(known) {
                    return Ok(None);
                }
                t
            }
            _ => return Ok(None),
        };
        if !object(self, ty) {
            return Ok(None);
        }
        let mut stores = Vec::new();
        for p in rest {
            let ast::PropOrSpread::Prop(p) = p else { return Ok(None) };
            let (span, prop, value) = match &**p {
                ast::Prop::KeyValue(kv) => {
                    let prop = match &kv.key {
                        ast::PropName::Computed(c) => ast::MemberProp::Computed(c.clone()),
                        ast::PropName::Ident(i) => ast::MemberProp::Ident(i.clone()),
                        _ => return Ok(None),
                    };
                    (o.span, prop, (*kv.value).clone())
                }
                ast::Prop::Shorthand(i) => (i.span, ast::MemberProp::Ident(ast::IdentName::new(i.sym.clone(), i.span)), ast::Expr::Ident(i.clone())),
                _ => return Ok(None),
            };
            stores.push((span, prop, value));
        }
        let first = ast::ObjectLit { span: o.span, props: first.to_vec() };
        self.object_lit(func, &first, Some(ty))?;
        self.with_value(func, o.span, ty, |this, func, x| {
            for (span, prop, value) in stores {
                let place = ast::MemberExpr { span, obj: Box::new(x.clone()), prop };
                let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(place));
                this.assign(func, &ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) }, false)?;
            }
            this.expr(func, &x)
        })?;
        Ok(Some(ty))
    }

    /// The names of the getters and methods that `keyof C` has.
    fn class_keys(&self, t: &ast::TsType) -> Vec<String> {
        let o = match super::strip_ts(t) {
            ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::KeyOf => o,
            // `type K = keyof C`
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) => {
                return match self.aliases.get(&*i.sym) {
                    Some(a) if a.type_params.is_none() && matches!(super::strip_ts(&a.type_ann), ast::TsType::TsTypeOperator(_)) => self.class_keys(&a.type_ann),
                    _ => Vec::new(),
                };
            }
            _ => return Vec::new(),
        };
        let Ok(Ty::Obj(c)) = self.ty(&o.type_ann) else { return Vec::new() };
        let mut all = Vec::new();
        for k in std::iter::successors(Some(c), |&k| self.classes[k].parent).filter(|&k| self.classes[k].object.is_none()) {
            for m in &self.classes[k].decl.body {
                let ast::ClassMember::Method(m) = m else { continue };
                if m.is_static || matches!(m.accessibility, Some(ast::Accessibility::Private | ast::Accessibility::Protected)) {
                    continue;
                }
                let Some(name) = super::objects::prop_name(&m.key).filter(|n| !n.starts_with(['#', '%'])) else { continue };
                let name = name.strip_prefix("get.").unwrap_or(&name);
                if !name.starts_with("set.") {
                    all.push(format!("s{name}"));
                }
            }
        }
        all.sort();
        all.dedup();
        all
    }

    /// The getters and methods of class `c` that `x[prop]` can be, in
    /// TypeScript. Methods only where the names are known that the key can be.
    pub(super) fn keyed_members(&self, c: usize, prop: &ast::MemberProp) -> Vec<String> {
        let ast::MemberProp::Computed(p) = prop else { return Vec::new() };
        if self.in_javascript || self.classes[c].object.is_some() || self.is_tuple(c) {
            return Vec::new();
        }
        let texts = self.key_texts(&p.expr);
        let has = |n: &str| self.classes[c].methods.contains_key(n) && self.field(c, n).is_none();
        if !texts.is_empty() {
            return texts.iter().map(|t| t[1..].to_string()).filter(|n| has(n) || has(&format!("get.{n}"))).collect();
        }
        let shown = |n: &&str| !n.starts_with(['#', '%', '.']) && !n.starts_with("__") && !n.starts_with("Symbol.");
        let mut all: Vec<String> = self.classes[c].methods.keys().filter_map(|n| n.strip_prefix("get.")).filter(shown).map(String::from).collect();
        all.sort();
        all
    }

    /// The types of the fields of class `c` that `x[prop]` can be.
    pub(super) fn keyed_fields(&self, c: usize, prop: &ast::MemberProp) -> Vec<Ty> {
        let fields: Vec<&(String, Ty)> = self.named(c).collect();
        let texts = match prop {
            ast::MemberProp::Computed(p) => self.key_texts(&p.expr),
            _ => Vec::new(),
        };
        // What is no field can be a getter, or be missing.
        let known: Option<Vec<Ty>> = texts.iter().map(|t| fields.iter().find(|f| *f.0 == t[1..]).map(|f| f.1)).collect();
        let types = known.filter(|k| !k.is_empty()).unwrap_or_else(|| fields.iter().map(|f| f.1).collect());
        // The value is found as an `unknown`, where all numbers are f64.
        types.into_iter().map(|t| if t == Ty::Int { Ty::Num } else { t }).collect()
    }
}
