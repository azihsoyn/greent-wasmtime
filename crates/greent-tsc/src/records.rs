//! Objects used as dictionaries: `Record<string, V>` and `{ [k: string]: V }`
//! are the library's class `__Record<V>`. Also `in`, `delete`, `Object.keys`
//! and the like, which work on object types too, and the types made from
//! others (`Partial<T>`, `keyof T`, `T[K]`).

use std::collections::{BTreeSet, HashMap, HashSet};

use swc_common::{EqIgnoreSpan, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::objects::{field_name, Member};
use super::{strip, Compiler, Func, R, Ty};

const RECORD: &str = "__Record";
const NAMED: &str = "__Named";
/// A proxy of a record (`typed_proxies.rs`).
pub(super) const PROXIED: &str = "__ProxiedRecord";

/// What objects, functions, lists, maps, sets, promises and dates have from
/// their prototypes. `__inherits` in `library.ts` says which has what.
const INHERITED: &str = "constructor hasOwnProperty isPrototypeOf propertyIsEnumerable toLocaleString toString valueOf __proto__ __defineGetter__ __defineSetter__ __lookupGetter__ __lookupSetter__ apply bind call at concat copyWithin entries every fill filter find findIndex findLast findLastIndex flat flatMap forEach includes indexOf join keys lastIndexOf map pop push reduce reduceRight reverse shift slice some sort splice toReversed toSorted toSpliced unshift values with get set has add delete clear size then catch finally getTime toISOString toJSON message name stack exec test source flags global";

/// What a read of an element or key that may not be there gives.
#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Missing {
    /// It traps: the program takes the value for one that is there.
    #[default]
    Trap,
    /// For keys only: `undefined`.
    Key,
    /// `undefined`, for elements too.
    Undefined,
    /// For strings in an array: `null` (`Spec::lost_strings`).
    Lost,
    /// For numbers in an array, where `undefined` counts as NaN: NaN.
    NaN,
    /// For numbers in an array: `undefined`, as an `Opt`.
    Mark,
    /// For elements: any value that is false, with the element's type.
    False,
    /// For elements: any value that is true, with the element's type.
    True,
    /// As with `False`, for elements that cannot be `null` or `undefined`, with code
    /// in `Func::present` that tells whether the element was there; for
    /// others, `undefined`.
    Flag,
}

pub(super) fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

pub(super) fn arg(e: ast::Expr) -> ast::ExprOrSpread {
    ast::ExprOrSpread { spread: None, expr: Box::new(e) }
}

pub(super) fn text(s: &str, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: s.into(), raw: None }))
}

fn dot(obj: ast::Expr, name: &str, span: Span) -> ast::Expr {
    ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj), prop: ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(text(name, span)) }) })
}

/// `e` as a property key: a string.
pub(super) fn key_of(p: &ast::MemberProp, span: Span) -> Option<ast::Expr> {
    match p {
        ast::MemberProp::Ident(i) => Some(text(&i.sym, span)),
        ast::MemberProp::Computed(c) => Some(as_text((*c.expr).clone(), span)),
        ast::MemberProp::PrivateName(_) => None,
    }
}

/// The `raw` text in a template that is the name of a property.
pub(super) const AS_KEY: &str = "%key";

fn as_text(e: ast::Expr, span: Span) -> ast::Expr {
    if matches!(strip(&e), ast::Expr::Lit(ast::Lit::Str(_))) {
        return e;
    }
    let part = || ast::TplElement { span, tail: false, cooked: Some("".into()), raw: AS_KEY.into() };
    ast::Expr::Tpl(ast::Tpl { span, exprs: vec![Box::new(e)], quasis: vec![part(), part()] })
}

/// Whether it names one of the fields that the class of records has.
pub(super) fn own_field(p: &ast::MemberProp) -> bool {
    matches!(p, ast::MemberProp::Ident(p) if matches!(&*p.sym, "__map" | "__shape" | "__items" | "__proxied_of" | "__proxied_by" | "__special" | "__isUnder" | "__closed" | "__bare" | "__behind" | "__late" | "__taken" | "__under" | "__above" | "__level" | "__env" | "__self" | "__up" | "__plainAt"))
}

fn literal_key(k: &ast::PropName, span: Span) -> Option<ast::Expr> {
    Some(match k {
        ast::PropName::Ident(i) => text(&i.sym, span),
        ast::PropName::Str(s) => ast::Expr::Lit(ast::Lit::Str(s.clone())),
        ast::PropName::Num(n) => as_text(ast::Expr::Lit(ast::Lit::Num(n.clone())), span),
        ast::PropName::Computed(c) => as_text((*c.expr).clone(), span),
        ast::PropName::BigInt(_) => return None,
    })
}

/// The type of the values, if `members` are only `[k: string]: V`.
pub(super) fn index_signature(members: &[ast::TsTypeElement]) -> Option<&ast::TsType> {
    match members {
        [ast::TsTypeElement::TsIndexSignature(i)] => i.type_ann.as_ref().map(|t| &*t.type_ann),
        _ => None,
    }
}

/// The type of the values, if `members` have `[k: string]: V`, and the others.
pub(super) fn index_and_others(members: &[ast::TsTypeElement]) -> Option<(&ast::TsType, Vec<ast::TsTypeElement>)> {
    let is = |m: &ast::TsTypeElement| matches!(m, ast::TsTypeElement::TsIndexSignature(_));
    let one = members.iter().find(|m| is(m))?;
    let others = members.iter().filter(|m| !is(m)).cloned().collect();
    index_signature(std::slice::from_ref(one)).map(|t| (t, others))
}

/// The variables that code compares with `undefined` (or `== null`), and those it
/// has as conditions: a variable that starts as `r[k]` may then hold
/// `undefined`, though TypeScript gives it the type of the values.
#[derive(Clone, Default)]
pub(super) struct Tested {
    nullish: HashSet<String>,
    truthy: HashSet<String>,
    /// Those that are returned.
    returned: HashSet<String>,
    /// Those that hold `xs[i]` when the code goes on to compare `i` with
    /// `xs.length`: they may be past the end, and are then not used.
    early: HashSet<String>,
}

/// The variable of `const x = xs[i]` in `s`, if the next statement tests the
/// length of `xs`.
fn read_early<'s>(s: &'s ast::Stmt, next: &ast::Stmt) -> Option<&'s ast::Ident> {
    struct Length<'e>(&'e ast::Expr, bool);
    impl Visit for Length<'_> {
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            self.1 |= matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "length") && strip(&m.obj).eq_ignore_span(self.0);
            m.visit_children_with(self);
        }
    }
    let (ast::Stmt::Decl(ast::Decl::Var(v)), ast::Stmt::If(i)) = (s, next) else { return None };
    let [ast::VarDeclarator { name: ast::Pat::Ident(name), init: Some(init), .. }] = &v.decls[..] else { return None };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. }) = strip(init) else { return None };
    let mut length = Length(strip(obj), false);
    i.test.visit_with(&mut length);
    length.1.then_some(&name.id)
}

impl Tested {
    pub(super) fn returned(&self, name: &str) -> bool {
        self.returned.contains(name)
    }

    pub(super) fn early(&self, name: &str) -> bool {
        self.early.contains(name)
    }

    pub(super) fn missing(&self, name: &str) -> Missing {
        if self.nullish.contains(name) || self.truthy.contains(name) {
            Missing::Undefined
        } else {
            Missing::Trap
        }
    }

    fn test(&mut self, e: &ast::Expr) {
        match strip(e) {
            ast::Expr::Ident(i) => drop(self.truthy.insert(i.sym.to_string())),
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr) => self.test(&b.right),
            _ => {}
        }
    }

    fn compare(&mut self, e: &ast::Expr) {
        if let ast::Expr::Ident(i) = strip(e) {
            self.nullish.insert(i.sym.to_string());
        }
    }
}

impl Visit for Tested {
    fn visit_stmts(&mut self, all: &[ast::Stmt]) {
        self.early.extend(all.windows(2).filter_map(|w| read_early(&w[0], &w[1])).map(|i| i.sym.to_string()));
        all.visit_children_with(self);
    }

    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        if !f.ident.sym.starts_with("__") {
            f.visit_children_with(self);
        }
    }

    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        if let Some((x, _, _, undefined)) = super::values::nullish_test(b) {
            // `x !== null` alone says nothing of `undefined`: after it, `x`
            // has the type without null.
            if undefined {
                self.compare(x);
            }
        } else if let Some((x, name, _)) = super::unions::typeof_test(b) {
            if name == "undefined" {
                self.compare(x);
            }
        } else if b.op == ast::BinaryOp::NullishCoalescing {
            self.compare(&b.left);
        } else if matches!(b.op, ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr) {
            self.test(&b.left);
        }
        b.visit_children_with(self);
    }

    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        if let Some(ast::Expr::Ident(i)) = r.arg.as_deref().map(strip) {
            self.returned.insert(i.sym.to_string());
        }
        r.visit_children_with(self);
    }

    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        if u.op == ast::UnaryOp::Bang {
            self.test(&u.arg);
        }
        u.visit_children_with(self);
    }

    fn visit_if_stmt(&mut self, i: &ast::IfStmt) {
        self.test(&i.test);
        i.visit_children_with(self);
    }

    fn visit_while_stmt(&mut self, w: &ast::WhileStmt) {
        self.test(&w.test);
        w.visit_children_with(self);
    }

    fn visit_cond_expr(&mut self, c: &ast::CondExpr) {
        self.test(&c.test);
        c.visit_children_with(self);
    }

    fn visit_opt_chain_expr(&mut self, o: &ast::OptChainExpr) {
        match (&*o.base, o.optional) {
            (ast::OptChainBase::Member(m), true) => self.compare(&m.obj),
            (ast::OptChainBase::Call(c), true) => self.compare(&c.callee),
            _ => {}
        }
        o.visit_children_with(self);
    }
}

/// A loop over the indexes of an array: `for (let i = 1; i < xs.length - 1; i++)`.
pub(super) struct Each {
    pub(super) i: String,
    pub(super) xs: ast::Expr,
    /// How far below and above `i` there is an element: 1 and 1.
    below: f64,
    above: f64,
}

fn literal(e: &ast::Expr) -> Option<f64> {
    match strip(e) {
        ast::Expr::Lit(ast::Lit::Num(n)) => Some(n.value),
        _ => None,
    }
}

/// Whether `m` is `xs[i]`, or a neighbour such as `xs[i + 1]`, in a loop over
/// `xs` where it is there.
pub(super) fn in_loop(func: &Func, m: &ast::MemberExpr) -> bool {
    let ast::MemberProp::Computed(c) = &m.prop else { return false };
    let (i, by) = match strip(&c.expr) {
        ast::Expr::Ident(i) => (i, 0.0),
        ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::Add | ast::BinaryOp::Sub) => match (strip(&b.left), literal(&b.right)) {
            (ast::Expr::Ident(i), Some(n)) => (i, if b.op == ast::BinaryOp::Add { n } else { -n }),
            _ => return false,
        },
        _ => return false,
    };
    func.each_of.iter().flatten().any(|e| *i.sym == *e.i && -e.below <= by && by <= e.above && swc_common::EqIgnoreSpan::eq_ignore_span(&e.xs, &*m.obj))
}

pub(super) fn each_of(f: &ast::ForStmt) -> Option<Each> {
    let ast::Expr::Bin(ast::BinExpr { op: ast::BinaryOp::Lt, left, right, .. }) = strip(f.test.as_deref()?) else { return None };
    let ast::Expr::Ident(i) = strip(left) else { return None };
    let (of, above) = match strip(right) {
        ast::Expr::Bin(b) if b.op == ast::BinaryOp::Sub => (strip(&b.left), literal(&b.right)?),
        of => (of, 0.0),
    };
    let ast::Expr::Member(m) = of else { return None };
    if !matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "length") {
        return None;
    }
    let start = match &f.init {
        Some(ast::VarDeclOrExpr::VarDecl(v)) => v.decls.iter().find(|d| matches!(&d.name, ast::Pat::Ident(n) if n.id.sym == i.sym)).and_then(|d| literal(d.init.as_deref()?)),
        _ => None,
    };
    // It only counts up.
    let up = matches!(f.update.as_deref(), Some(ast::Expr::Update(u)) if u.op == ast::UpdateOp::PlusPlus);
    Some(Each { i: i.sym.to_string(), xs: (*m.obj).clone(), below: start.filter(|_| up).unwrap_or(0.0), above })
}

impl<'a> Compiler<'a> {
    /// The value a variable starts with, of type `ann` if it has one.
    pub(super) fn init(&mut self, func: &mut Func, e: &ast::Expr, ann: Option<Ty>, missing: Missing) -> R<Ty> {
        if ann.is_none() && matches!(strip(e), ast::Expr::Member(_)) {
            return self.expr_missing(func, e, missing);
        }
        if ann.is_none() && (matches!(strip(e), ast::Expr::Cond(_)) || matches!(strip(e), ast::Expr::Bin(_)) && !func.name.starts_with("__")) {
            self.missing_in(func, e, missing);
        }
        if let Some(want) = ann {
            if let Some(ty) = self.typed_json(func, e, want)? {
                return Ok(ty);
            }
        }
        let any = ann.is_some_and(|t| self.is_unknown(t));
        let loose = std::mem::replace(&mut self.loose, any);
        let r = self.expr_hint(func, e, ann);
        self.loose = loose;
        r
    }

    /// `missing` for `e`, which is compiled next and is a read or a `?:` of
    /// reads.
    pub(super) fn missing_in(&self, func: &mut Func, e: &ast::Expr, missing: Missing) {
        // The others are for tests, whose reads have no `undefined`.
        let missing = if missing == Missing::Undefined && !self.in_javascript { missing } else { Missing::Trap };
        match strip(e) {
            ast::Expr::Member(_) => func.missing = missing,
            ast::Expr::Cond(_) => func.arms_missing = missing,
            // The right side of `given ?? xs[i]`.
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::LogicalAnd | ast::BinaryOp::NullishCoalescing) => func.arms_missing = missing,
            _ => {}
        }
    }

    fn any_record(&self) -> bool {
        self.class_instances.keys().any(|k| k.0 == RECORD)
    }

    /// `Record<string, V>`.
    pub(super) fn record(&self, span: Span, value: Ty) -> R<Ty> {
        self.wanted.borrow_mut().insert(RECORD.into());
        self.instance_with(span, "`Record`", (RECORD.into(), vec![self.ty_key(value)])).map(Ty::Obj)
    }

    /// `V`, if `ty` is a `Record<string, V>`.
    pub(super) fn record_value(&self, ty: Ty) -> Option<Ty> {
        let Ty::Obj(c) = ty else { return None };
        match &self.classes[c].generic {
            Some((g, args)) if g == RECORD || g == NAMED || g == PROXIED => args.first().copied(),
            _ => None,
        }
    }

    /// `Record<string, V> & { a: A }`: a record that knows the types of some
    /// properties.
    pub(super) fn named_record(&self, span: Span, values: Vec<Ty>, members: Vec<super::objects::Member>) -> R<Ty> {
        let mut value = self.union_of(values);
        let others = value;
        for m in &members {
            let there = match m.ty {
                Ty::Opt => Ty::Num,
                Ty::Undef => continue,
                t => self.non_nullish_undefined(t),
            };
            if !self.is_unknown(value) && !self.assignable(value, there) {
                value = self.union_of(vec![value, there]);
            }
        }
        let record = self.record(span, value)?;
        if members.is_empty() {
            return Ok(record);
        }
        let shape = self.shape(span, members)?;
        self.wanted.borrow_mut().insert(NAMED.into());
        let mut key = vec![self.ty_key(value), self.ty_key(shape)];
        if others != value && !self.in_javascript {
            key.push(self.ty_key(others));
        }
        self.instance_with(span, "`Record`", (NAMED.into(), key)).map(Ty::Obj)
    }

    /// The type of the other properties of record `ty`, if those that it knows
    /// have values of more types: `string` for a `Record<string, string> &
    /// { children?: Child[] }`.
    fn others_of(&self, ty: Ty) -> Option<Ty> {
        let Ty::Obj(c) = ty else { return None };
        match &self.classes[c].generic {
            Some((g, args)) if g == NAMED => args.get(2).copied(),
            _ => None,
        }
    }

    /// The object type with the properties that record `ty` knows.
    pub(super) fn named_of(&self, ty: Ty) -> Option<usize> {
        let Ty::Obj(c) = ty else { return None };
        match &self.classes[c].generic {
            Some((g, args)) if g == NAMED => args.get(1).and_then(|s| if let Ty::Obj(s) = s { Some(*s) } else { None }),
            _ => None,
        }
    }

    /// The type that property `key` of record `ty` has by its name.
    fn named_field(&self, ty: Ty, key: &ast::Expr) -> Option<Ty> {
        let ast::Expr::Lit(ast::Lit::Str(s)) = strip(key) else { return None };
        self.field(self.named_of(ty)?, &s.value.to_string_lossy()).map(|f| if f.1 == Ty::Int { Ty::Num } else { f.1 })
    }

    /// The class whose wasm type the objects of class `c` have.
    pub(super) fn wasm_class(&self, c: usize) -> usize {
        match (&self.classes[c].generic, self.classes[c].parent) {
            (Some((g, _)), Some(p)) if g == NAMED => p,
            _ => c,
        }
    }

    /// Whether objects can be of class `c` and of none that extends it.
    pub(super) fn leaf(&self, c: usize) -> bool {
        self.wasm_class(c) == c && !(0..self.classes.len()).any(|k| self.classes[k].parent == Some(c) && self.wasm_class(k) == k)
    }

    /// `value` for a property of type `ty`, in a local.
    fn named_value(&mut self, func: &mut Func, value: &ast::Expr, ty: Ty) -> R<ast::Expr> {
        let loose = std::mem::replace(&mut self.loose, false);
        let got = self.init(func, value, Some(ty), Missing::Trap)?;
        // One that is not `undefined` fits where the values cannot be.
        let ty = match ty {
            _ if self.takes_undefined(got) || self.is_unknown(got) => ty,
            Ty::Opt => Ty::Num,
            _ => self.non_nullish_undefined(ty),
        };
        self.pass(func, value.span(), ty, got)?;
        self.loose = loose;
        let name = format!("%rv{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &name, ty);
        Ok(ident(&name, value.span()))
    }

    /// Compiles `e`; if it reads a key or an element, `missing` says what it
    /// gives where there is none.
    /// The record that the object literal of a variable without a type is, as
    /// it is used as one (`Spec::record_vars`).
    pub(super) fn record_var(&mut self, func: &mut Func, name: &str, d: &ast::VarDeclarator) -> Option<Ty> {
        let mut all: Vec<(String, super::TyKey)> = self.spec.record_vars.get(name)?.iter().cloned().collect();
        let init = match strip(d.init.as_deref()?) {
            ast::Expr::TsConstAssertion(c) => strip(&c.expr),
            e => e,
        };
        // Other variables can have the same name: they have other types.
        if matches!(init, ast::Expr::Object(_) | ast::Expr::Array(_)) {
            if let Ok(own) = self.type_aside(func, init) {
                let own = self.tn(own);
                all.retain(|(of, _)| *of == own);
            }
        }
        let fits = |o: &ast::ObjectLit, t: Ty| {
            let Ty::Obj(c) = t else { return false };
            let name = |p: &ast::PropOrSpread| match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                    ast::Prop::KeyValue(kv) => super::objects::prop_name(&kv.key),
                    ast::Prop::Method(m) => super::objects::prop_name(&m.key),
                    _ => None,
                },
                ast::PropOrSpread::Spread(_) => None,
            };
            self.record_value(t).is_some() || o.props.iter().filter_map(name).all(|n| self.field(c, &n).is_some() || self.classes[c].methods.contains_key(&n))
        };
        all.iter().map(|(_, k)| self.key_ty(k)).find(|t| match (init, t) {
            (ast::Expr::Object(o), t) => fits(o, *t),
            (ast::Expr::Array(a), Ty::Arr(k)) => a.elems.iter().flatten().all(|e| !matches!(strip(&e.expr), ast::Expr::Object(o) if !fits(o, self.elem(*k)))),
            _ => false,
        })
    }

    /// Notes that the variable `e` goes where a record is expected.
    pub(super) fn wants_record(&self, func: &Func, e: &ast::Expr, want: Ty) {
        let ast::Expr::Ident(i) = strip(e) else { return };
        let mut one = self.non_nullish(want);
        if self.in_javascript || func.name.starts_with("__") {
            return;
        }
        let Some(ty) = func.binding(&i.sym).map(|b| b.1).or_else(|| self.globals.get(&*i.sym).copied()) else { return };
        if self.record_value(one).is_none() {
            // `{ tag: "a", kids: [{ tag: "b", kids: [] }] }` is no `Node` by
            // itself, as its parts have types of their own.
            let named = |t: Ty| matches!(t, Ty::Obj(c) if matches!(self.classes[c].object, Some(super::objects::Object::Decl(..))));
            if let Ty::Union(u) = one {
                let all: Vec<Ty> = self.members(u).into_iter().filter(|t| matches!(t, Ty::Obj(_))).collect();
                let [t] = all[..] else { return };
                one = t;
            }
            let own = |t: Ty| matches!(t, Ty::Obj(c) if self.classes[c].object.is_some() && !self.is_tuple(c));
            let fits = match (one, ty) {
                (Ty::Arr(a), Ty::Arr(b)) => named(self.elem(a)) && own(self.elem(b)),
                (a, b) => named(a) && own(b),
            };
            if fits && !self.assignable(want, ty) {
                let key = self.ty_key(one);
                self.record_vars.borrow_mut().entry(i.sym.to_string()).or_default().insert((self.tn(ty), key));
            }
            return;
        }
        if self.record_value(ty).is_none() && matches!(ty, Ty::Obj(c) if self.classes[c].object.is_some() && !self.is_tuple(c)) {
            let key = self.ty_key(one);
            self.record_vars.borrow_mut().entry(i.sym.to_string()).or_default().insert((self.tn(ty), key));
        }
    }

    pub(super) fn expr_missing(&mut self, func: &mut Func, e: &ast::Expr, missing: Missing) -> R<Ty> {
        if matches!(strip(e), ast::Expr::Member(_)) {
            func.missing = missing;
        }
        // `const [, a, b] = match; console.log(b)`
        if missing == Missing::Undefined && matches!(strip(e), ast::Expr::Ident(i) if self.is_perhaps(func, &i.sym)) {
            return Ok(self.expr_raw(func, e)?.0);
        }
        let r = self.expr(func, e);
        func.missing = Missing::Trap;
        r
    }

    /// Whether `e` is a `table[x]` of a record of numbers in TypeScript.
    pub(super) fn may_lack(&mut self, func: &mut Func, e: &ast::Expr) -> bool {
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. }) = strip(e) else { return false };
        !self.in_javascript && !func.name.starts_with("__") && self.type_aside(func, obj).is_ok_and(|t| self.record_value(t) == Some(Ty::Num))
    }

    /// `a[i] === "x"` in TypeScript, where nothing need be at `i`: what the
    /// read gives then, which is not the literal.
    pub(super) fn beside_literal(&self, func: &Func, b: &ast::BinExpr) -> Option<Missing> {
        use ast::BinaryOp as B;
        if !matches!(b.op, B::EqEqEq | B::EqEq | B::NotEqEq | B::NotEq) || self.in_javascript || func.name.starts_with("__") {
            return None;
        }
        if !matches!(strip(&b.left), ast::Expr::Member(m) if m.prop.is_computed()) {
            return None;
        }
        match strip(&b.right) {
            ast::Expr::Lit(ast::Lit::Str(s)) => Some(if s.value.is_empty() { Missing::True } else { Missing::False }),
            ast::Expr::Lit(ast::Lit::Num(n)) => Some(if n.value == 0.0 { Missing::True } else { Missing::False }),
            _ => None,
        }
    }

    /// `words[i] === word` in TypeScript, where nothing need be at `i`: false.
    pub(super) fn beside_string(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Option<Ty>> {
        use ast::BinaryOp as B;
        if !matches!(b.op, B::EqEqEq | B::NotEqEq) || self.in_javascript || func.name.starts_with("__") {
            return Ok(None);
        }
        let read = |e: &ast::Expr| matches!(strip(e), ast::Expr::Member(m) if m.prop.is_computed());
        let plain = |e: &ast::Expr| matches!(strip(e), ast::Expr::Ident(_)) || matches!(strip(e), ast::Expr::Member(m) if m.prop.is_ident() && matches!(&*m.obj, ast::Expr::Ident(_) | ast::Expr::This(_)));
        let (item, other) = match (read(&b.left), read(&b.right)) {
            (true, false) if plain(&b.right) => (&b.left, &b.right),
            // Not where the read changes the other side.
            (false, true) if matches!(strip(&b.left), ast::Expr::Ident(_)) => (&b.right, &b.left),
            _ => return Ok(None),
        };
        let ast::Expr::Member(m) = strip(item) else { unreachable!("as `read` says") };
        // In a loop over them, one is there.
        if in_loop(func, m) {
            return Ok(None);
        }
        let k = match self.type_aside(func, &m.obj) {
            // One with holes tests more.
            Ok(Ty::Arr(k)) if self.elem(k) == Ty::Str && !(self.spec.holes && self.grows(k)) => k,
            _ => return Ok(None),
        };
        if !matches!(self.type_aside(func, other), Ok(Ty::Str)) {
            return Ok(None);
        }
        let ast::MemberProp::Computed(at) = &m.prop else { unreachable!("as `read` says") };
        let obj = self.expr(func, &m.obj)?;
        let v = func.temp(obj);
        func.emit(&format!("local.set {v}"));
        let i = match self.element_index(func, &at.expr)? {
            Some((i, _)) => i,
            None => {
                self.index(func, &at.expr)?;
                let i = func.temp(Ty::Int);
                func.emit(&format!("local.set {i}"));
                i
            }
        };
        let (len, items) = if self.grows(k) {
            (format!("struct.get $V{k} 1"), format!("\nstruct.get $V{k} 0"))
        } else {
            ("array.len".into(), String::new())
        };
        func.emit(&format!("local.get {i}\nlocal.get {v}\n{len}\ni32.lt_u\nif (result i32)\nlocal.get {v}{items}\nlocal.get {i}\narray.get $A{k}"));
        func.scopes.push(Default::default());
        let name = format!("%item{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &name, Ty::Str);
        let same = ast::BinExpr { left: Box::new(ident(&name, b.span)), right: other.clone(), ..b.clone() };
        let ty = self.expr(func, &ast::Expr::Bin(same));
        func.scopes.pop();
        if self.lost_strings() {
            // The other one can be missing, too.
            func.emit("else");
            self.expr(func, other)?;
            func.emit(if b.op == B::NotEqEq { "ref.is_null\ni32.eqz\nend" } else { "ref.is_null\nend" });
            return ty.map(Some);
        }
        func.emit(&format!("else\ni32.const {}\nend", i32::from(b.op == B::NotEqEq)));
        ty.map(Some)
    }

    /// `r[key]` with `r`, a record of `value`s, on the stack.
    pub(super) fn record_read(&mut self, func: &mut Func, m: &ast::MemberExpr, obj: Ty, value: Ty, missing: Missing) -> R<Ty> {
        let Some(key) = key_of(&m.prop, m.span) else { return self.err(m.span, "this property is not supported yet") };
        let named = self.named_field(obj, &key);
        let literal = matches!(strip(&key), ast::Expr::Lit(ast::Lit::Str(_)));
        let ty = self.accessor(func, m.span, obj, "__get", vec![arg(key)])?;
        if let Some(field) = named {
            if ty != Ty::Opt || !field.numeric() && field != Ty::Opt {
                self.take(func, field);
            }
            return Ok(field);
        }
        // Only for a name: another key can be one of those that it knows.
        let value = match self.others_of(obj).filter(|_| literal) {
            Some(others) if missing != Missing::Trap => {
                let to = self.optional(others);
                self.from_union(func, to);
                return Ok(to);
            }
            Some(others) => others,
            None => value,
        };
        if missing != Missing::Trap {
            return Ok(ty);
        }
        if ty != value {
            self.from_union(func, value);
        }
        Ok(value)
    }

    /// `a[i]` with array `a` in local `v` and `i` in local `i`, for an `i`
    /// that may be past the end.
    pub(super) fn element_or(&mut self, func: &mut Func, k: usize, v: &str, i: &str, missing: Missing) -> Ty {
        let elem = self.elem(k);
        let holes = self.spec.holes && self.grows(k);
        let (len, items) = if self.grows(k) {
            (format!("struct.get $V{k} 1"), format!("\nstruct.get $V{k} 0"))
        } else {
            ("array.len".into(), String::new())
        };
        let flag = missing == Missing::Flag && matches!(elem, Ty::Num | Ty::Int | Ty::Bool | Ty::Str);
        // `undefined` is false as it is.
        let missing = if elem == Ty::Opt { Missing::Undefined } else { missing };
        let mut there = format!("local.get {i}\nlocal.get {v}\n{len}\ni32.lt_u\n");
        if flag || holes && elem == Ty::Str && matches!(missing, Missing::True | Missing::False) {
            let is = match elem {
                Ty::Num => "i64.reinterpret_f64\ni64.const 0x7ff8000000000001\ni64.ne",
                _ => "ref.is_null\ni32.eqz",
            };
            if holes && matches!(elem, Ty::Num | Ty::Str) {
                there.push_str(&format!("if (result i32)\nlocal.get {v}{items}\nlocal.get {i}\narray.get $A{k}\n{is}\nelse\ni32.const 0\nend\n"));
            }
            if flag {
                func.present = Some(there.clone());
            }
        }
        let one = missing == Missing::True && matches!(elem, Ty::Num | Ty::Int | Ty::Bool | Ty::Str);
        let nan = missing == Missing::NaN && elem == Ty::Num;
        let lost = missing == Missing::Lost && elem == Ty::Str;
        if missing == Missing::Mark && elem == Ty::Num {
            func.emit(&format!("{there}if (result f64)\nlocal.get {v}{items}\nlocal.get {i}\narray.get $A{k}\nelse\n{}\nend", self.undefined_of(Ty::Opt)));
            return Ty::Opt;
        }
        let typed = flag || one || nan || lost || missing == Missing::False;
        let ty = if typed { elem } else { self.optional(elem) };
        func.emit(&format!("{there}if (result {})", self.wt(ty)));
        func.emit(&format!("local.get {v}{items}\nlocal.get {i}\narray.get $A{k}\nelse"));
        if typed {
            if lost {
                func.emit("ref.null none");
            } else if elem == Ty::Str {
                self.string_units(func, if one { vec![0] } else { Vec::new() });
            } else if nan {
                func.emit("f64.const nan");
            } else if one {
                func.emit(if elem == Ty::Num { "f64.const 1" } else { "i32.const 1" });
            } else {
                func.emit(self.zero(elem));
            }
            func.emit("end");
            return ty;
        }
        // The element is turned into the union before the `else`.
        let at = func.code.len() - "else\n".len();
        // One that a store further away left out is `undefined`, too.
        if holes && matches!(elem, Ty::Num) {
            func.code.insert_str(at, "call $opt_box\n");
        } else if (holes && elem == Ty::Str || (holes || self.spec.blanks) && matches!(elem, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_))) && !self.spec.nullable.contains(&self.tn(elem)) {
            let t = func.temp(elem);
            let code = format!("local.tee {t}\nref.is_null\nif (result eqref)\nglobal.get $undef\nelse\nlocal.get {t}\nend\n");
            func.code.insert_str(at, &code);
        } else if !matches!(elem, Ty::Union(_) | Ty::Opt) {
            func.code.insert_str(at, super::unions::to_union_code(elem));
        }
        func.emit(self.undefined_of(ty));
        func.emit("end");
        ty
    }

    /// `o[k]` with object `o` of type `c` on the stack and a `k` that is not
    /// known here: one of its fields.
    pub(super) fn field_by_key(&mut self, func: &mut Func, m: &ast::MemberExpr, c: usize, missing: Missing) -> R<Ty> {
        let key = key_of(&m.prop, m.span).expect("not a private name");
        if self.loose_arrays(func) && self.classes[c].object.is_none() && !self.classes[c].name.starts_with(super::infer::SHAPE) {
            // It can be the name of a method, too.
            return self.any_element(func, m.span, &key, Ty::Obj(c));
        }
        let own = self.keyed_members(c, &m.prop);
        if !own.is_empty() {
            return self.member_by_key(func, m, c, own, missing);
        }
        let types = self.keyed_fields(c, &m.prop);
        if types.is_empty() {
            return self.err(m.span, format!("`{}` has no fields", self.classes[c].shown));
        }
        let value = self.union_of(types);
        if missing == Missing::Trap && !self.in_javascript && !func.name.starts_with("__") && self.is_tuple(c) {
            if let ast::MemberProp::Computed(k) = &m.prop {
                if matches!(self.type_aside(func, &k.expr)?, Ty::Num | Ty::Int) {
                    return self.tuple_at(func, m.span, &k.expr, c, value);
                }
            }
        }
        self.library_call(func, m.span, "__fieldOf", Ty::Obj(c), vec![arg(key)], None)?;
        if missing != Missing::Trap {
            return Ok(self.optional(value));
        }
        self.from_union(func, value);
        Ok(value)
    }

    /// The same where the key can be the name of a getter or method, `names`:
    /// it is compared with each of them.
    fn member_by_key(&mut self, func: &mut Func, m: &ast::MemberExpr, c: usize, names: Vec<String>, missing: Missing) -> R<Ty> {
        let (span, key) = (m.span, key_of(&m.prop, m.span).expect("not a private name"));
        self.with_value(func, span, Ty::Obj(c), |this, func, of| {
            let read = |n: &String| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(of.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(n.as_str().into(), span)) });
            let mut types = this.keyed_fields(c, &m.prop);
            let fields = !types.is_empty();
            for n in &names {
                let ty = this.type_aside(func, &read(n))?;
                types.push(if ty == Ty::Int { Ty::Num } else { ty });
            }
            let value = this.union_of(types);
            let value = if missing == Missing::Trap { value } else { this.optional(value) };
            let ty = this.expr(func, &key)?;
            let name = format!("%k{}", func.label_ids);
            func.label_ids += 1;
            this.bind_local(func, &name, ty);
            let key = ident(&name, span);
            for n in &names {
                let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(key.clone()), right: Box::new(text(n, span)) };
                this.cond(func, &ast::Expr::Bin(test))?;
                func.emit(&format!("if (result {})", this.wt(value)));
                let got = this.expr(func, &read(n))?;
                this.coerce(func, span, value, got)?;
                func.emit("else");
            }
            if fields {
                this.expr(func, &of)?;
                this.library_call(func, span, "__fieldOf", Ty::Obj(c), vec![arg(key)], None)?;
                this.from_union(func, value);
            } else if missing == Missing::Trap {
                func.emit("unreachable");
            } else {
                func.emit(this.undefined_of(value));
            }
            names.iter().for_each(|_| func.emit("end"));
            Ok(value)
        })
    }

    /// `pair[i]`, where `i` is a number, for the pair on the stack: one that
    /// names no element traps.
    fn tuple_at(&mut self, func: &mut Func, span: Span, i: &ast::Expr, c: usize, value: Ty) -> R<Ty> {
        let n = self.classes[c].fields.len();
        self.with_value(func, span, Ty::Obj(c), |this, func, of| {
            let ty = this.expr(func, i)?;
            let key = format!("%k{}", func.label_ids);
            func.label_ids += 1;
            this.bind_local(func, &key, ty);
            let key = ident(&key, span);
            for i in 0..n {
                let at = || Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None })));
                let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(key.clone()), right: at() };
                this.cond(func, &ast::Expr::Bin(test))?;
                func.emit(&format!("if (result {})", this.wt(value)));
                let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: at() });
                let got = this.expr(func, &ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(of.clone()), prop }))?;
                this.coerce(func, span, value, got)?;
                func.emit("else");
            }
            func.emit("unreachable");
            (0..n).for_each(|_| func.emit("end"));
            Ok(value)
        })
    }

    /// `w[kind](v)`, where `w` is of a class and `kind` a string that is not
    /// known here: a call of the method that has the name, compiled for each
    /// one that takes the arguments. TypeScript has seen that no other can be
    /// meant.
    pub(super) fn method_by_key(&mut self, func: &mut Func, c: &ast::CallExpr, callee: &ast::Expr) -> R<Option<Ty>> {
        let ast::Expr::Member(m) = strip(callee) else { return Ok(None) };
        if self.in_javascript || func.name.starts_with("__") || !Self::dynamic_key(m) || c.args.iter().any(|a| a.spread.is_some()) {
            return Ok(None);
        }
        let Ok(of @ Ty::Obj(id)) = self.type_aside(func, &m.obj) else { return Ok(None) };
        let function = |t: &Ty| matches!(t, Ty::Fn(_));
        if self.classes[id].object.is_some() || self.record_value(of).is_some() || self.is_typed(of) || self.classes[id].name.starts_with("__") || self.named(id).any(|f| function(&f.1)) {
            return Ok(None);
        }
        let plain = |n: &String| n.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$') && !n.starts_with("__") && !n.contains("__g") && !n.contains('.') && *n != "constructor";
        let mut names: Vec<String> = self.classes[id].methods.keys().filter(|n| plain(n)).cloned().collect();
        names.sort();
        if names.is_empty() {
            return Ok(None);
        }
        let span = m.span;
        self.bound(func, m, |this, func, of, key| {
            // The arguments are computed once.
            let mut args = Vec::new();
            for a in &c.args {
                if matches!(strip(&a.expr), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Object(_) | ast::Expr::Array(_) | ast::Expr::Lit(_) | ast::Expr::Ident(_)) {
                    args.push(a.clone());
                    continue;
                }
                let name = format!("%a{}", func.label_ids);
                func.label_ids += 1;
                let ty = this.expr(func, &a.expr)?;
                this.bind_local(func, &name, ty);
                args.push(arg(ident(&name, a.expr.span())));
            }
            let call = |name: &str| {
                let member = ast::MemberExpr { span, obj: Box::new(of.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(name.into(), span)) };
                ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(Box::new(ast::Expr::Member(member))), args: args.clone(), ..c.clone() })
            };
            let helper = |name: &str, x: ast::Expr| ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(name, span))), args: vec![arg(x)], ..Default::default() });
            let mut error = None;
            let mut e = helper(super::desugar::NEVER, helper("__notThere", key.clone()));
            let mut found = false;
            for n in names.iter().rev() {
                let one = call(n);
                if let Err(e) = this.type_aside(func, &one) {
                    error.get_or_insert(e);
                    continue;
                }
                found = true;
                let test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(key.clone()), right: Box::new(text(n, span)) });
                e = ast::Expr::Cond(ast::CondExpr { span, test: Box::new(test), cons: Box::new(one), alt: Box::new(e) });
            }
            match error {
                Some(e) if !found => Err(e),
                _ => this.expr(func, &e).map(Some),
            }
        })
    }

    /// `r[key] = value`, `r[key] += value` and the like, for a record `r`;
    /// `None` if `m` is not of one.
    pub(super) fn record_assign(&mut self, func: &mut Func, m: &ast::MemberExpr, op: Option<ast::BinaryOp>, right: &ast::Expr, keep: bool) -> R<Option<Ty>> {
        if !matches!(m.prop, ast::MemberProp::Computed(_) | ast::MemberProp::Ident(_)) {
            return Ok(None);
        }
        if let Some(of) = self.unknown_behind_record(func, m) {
            if let Some(op) = op {
                return self.assign_op(func, m.span, &ast::Expr::Member(m.clone()), op, right, keep).map(Some);
            }
            // As the value that it is, not as the record that a test told.
            let before = func.narrow.clone();
            if let Some((key, _)) = self.path(func, &of) {
                func.narrow.retain(|(k, _)| *k != key);
            }
            let name = format!("%u{}", func.label_ids);
            func.label_ids += 1;
            func.scopes.push(HashMap::new());
            let ty = self.expr(func, &of)?;
            func.narrow = before;
            self.bind_local(func, &name, ty);
            let r = self.any_assign(func, m.span, &ast::MemberExpr { obj: Box::new(ident(&name, m.span)), ..m.clone() }, None, right, keep);
            func.scopes.pop();
            return r;
        }
        if let Some(m) = self.behind_record(func, m) {
            // `(o as Record<string, unknown>)["x"] = v`
            if let ast::MemberProp::Ident(_) = m.prop {
                let ty = self.type_aside(func, &ast::Expr::Member(m.clone()))?;
                let before = self.type_env.borrow().last().cloned().unwrap_or_default();
                let mut env = before.clone();
                env.insert("%field".into(), ty);
                self.type_env.borrow_mut().push(env);
                let given = ast::TsAsExpr { span: m.span, expr: Box::new(right.clone()), type_ann: Box::new(super::library::type_named("%field", m.span)) };
                let r = match op {
                    Some(op) => self.assign_op(func, m.span, &ast::Expr::Member(m), op, right, keep),
                    None => {
                        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m.clone()));
                        self.assign(func, &ast::AssignExpr { span: m.span, op: ast::AssignOp::Assign, left, right: Box::new(ast::Expr::TsAs(given)) }, keep)
                    }
                };
                self.type_env.borrow_mut().pop();
                return r.map(Some);
            }
            return self.record_assign(func, &m, op, right, keep);
        }
        if let Some(c) = self.by_key(func, m)? {
            return self.store_by_key(func, m, c, op, right, keep).map(Some);
        }
        if !self.any_record() || own_field(&m.prop) {
            return Ok(None);
        }
        let of = self.type_aside(func, &m.obj)?;
        let Some(value) = self.record_value(of) else { return Ok(None) };
        let any = self.is_unknown(value);
        let loose = std::mem::replace(&mut self.loose, any);
        let at = key_of(&m.prop, m.span);
        let named = at.as_ref().and_then(|k| self.named_field(of, k));
        // `(r[k] ??= []).push(x)`: what is stored is there, though the type of
        // the values has `undefined`.
        let there = keep && !any && !self.in_javascript && self.non_nullish(value) != value && matches!(op, None | Some(ast::BinaryOp::NullishCoalescing | ast::BinaryOp::LogicalOr)) && self.sure_value(func, right);
        let r = self.bound(func, m, |this, func, of, key| {
            let right = match op {
                None => right.clone(),
                Some(op) => {
                    let key = at.filter(|_| named.is_some()).unwrap_or_else(|| key.clone());
                    let prop = ast::MemberProp::Computed(ast::ComputedPropName { span: m.span, expr: Box::new(key) });
                    let left = Box::new(ast::Expr::Member(ast::MemberExpr { span: m.span, obj: Box::new(of.clone()), prop }));
                    ast::Expr::Bin(ast::BinExpr { span: m.span, op, left, right: Box::new(right.clone()) })
                }
            };
            let right = match named {
                Some(field) => this.named_value(func, &right, field)?,
                _ => right,
            };
            let ty = this.expr(func, of)?;
            let ty = this.holder(func, of, ty, &m.prop, true)?;
            let ty = this.accessor(func, m.span, ty, "__put", vec![arg(key.clone()), arg(right)])?;
            if !keep {
                func.emit("drop");
                return Ok(Some(Ty::Void));
            }
            debug_assert!(ty == value);
            if there {
                let ty = this.non_nullish(value);
                this.from_union(func, ty);
                return Ok(Some(ty));
            }
            Ok(Some(ty))
        });
        self.loose = loose;
        r
    }

    /// The class of `o` in `o[k]` in TypeScript, where `k` is a string that is
    /// not known here, and `o` no record.
    fn by_key(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<Option<usize>> {
        let ast::MemberProp::Computed(k) = &m.prop else { return Ok(None) };
        if self.in_javascript || func.name.starts_with("__") || matches!(strip(&k.expr), ast::Expr::Lit(_)) {
            return Ok(None);
        }
        let strings = self.has_strings(func, &k.expr)?;
        let of = self.type_aside(func, &m.obj)?;
        Ok(match of {
            // `pair[i] = v`
            Ty::Obj(c) if self.is_tuple(c) && !strings && self.named(c).next().is_some() => matches!(self.type_aside(func, &k.expr)?, Ty::Num | Ty::Int).then_some(c),
            _ if !strings => None,
            Ty::Obj(c) if self.record_value(of).is_none() && !self.is_tuple(c) && self.named(c).next().is_some() => Some(c),
            _ => None,
        })
    }

    /// After `o[k] = right` or `o[k] ??= right`: if `right` is there, `o[k]` is.
    pub(super) fn stored_by_key(&mut self, func: &mut Func, m: &ast::MemberExpr, op: Option<ast::BinaryOp>, right: &ast::Expr) {
        if self.in_javascript || func.name.starts_with("__") {
            return;
        }
        super::narrow::forget_elements(func);
        if !matches!(op, None | Some(ast::BinaryOp::NullishCoalescing | ast::BinaryOp::LogicalOr)) {
            return;
        }
        let Some((key, ty)) = self.member_path(func, m).filter(|(k, _)| k.ends_with(']')) else { return };
        let there = self.non_nullish(ty);
        if there != ty && self.sure_value(func, right) {
            func.narrow_to(vec![(key, there)]);
        }
    }

    /// Whether `e` is never `null` or `undefined` by its type.
    fn sure_value(&mut self, func: &mut Func, e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Array(_) | ast::Expr::Object(_) => true,
            e => matches!(self.type_aside(func, e), Ok(t) if t != Ty::Void && t != Ty::Opt && !self.is_unknown(t) && !t.nullish() && self.non_nullish(t) == t),
        }
    }

    fn has_strings(&mut self, func: &mut Func, e: &ast::Expr) -> R<bool> {
        Ok(self.type_aside(func, e)? == Ty::Str)
    }

    /// `o[k] = v`, or with an operator, for an object of class `c`: a store in
    /// the field that has the name, compiled for each one.
    fn store_by_key(&mut self, func: &mut Func, m: &ast::MemberExpr, c: usize, op: Option<ast::BinaryOp>, right: &ast::Expr, keep: bool) -> R<Ty> {
        let span = m.span;
        // The fields of a tuple are numbers.
        let tuple = self.is_tuple(c);
        let named = |f: &str| match f.parse::<f64>() {
            Ok(value) if tuple => ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value, raw: None })),
            _ => text(f, span),
        };
        let wide = |t: Ty| if t == Ty::Int { Ty::Num } else { t };
        let fields: Vec<(String, Ty)> = self.named(c).map(|f| (f.0.clone(), wide(f.1))).collect();
        let all = self.union_of(fields.iter().map(|f| f.1).collect());
        // `run[k] = (...args) => ...`, where the functions of the fields take
        // different arguments: one is made for the field that `k` names.
        let made = super::desugar::uncast(right);
        let functions: BTreeSet<usize> = fields.iter().filter_map(|f| if let Ty::Fn(f) = self.non_nullish(f.1) { Some(f) } else { None }).collect();
        if op.is_none() && !keep && functions.len() > 1 && matches!(made, ast::Expr::Arrow(_) | ast::Expr::Fn(_)) {
            return self.bound(func, m, |this, func, of, key| {
                for (field, _) in &fields {
                    let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(key.clone()), right: Box::new(named(field)) };
                    this.cond(func, &ast::Expr::Bin(test))?;
                    func.emit("if");
                    let place = ast::MemberExpr { span, obj: Box::new(of.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(field.as_str().into(), span)) };
                    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(place));
                    let store = ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(made.clone()) };
                    let (before, scopes) = (func.code.len(), func.scopes.len());
                    if this.assign(func, &store, false).is_err() {
                        // So `k` is not the name of this one.
                        func.code.truncate(before);
                        func.scopes.truncate(scopes);
                        func.emit("unreachable");
                    }
                    func.emit("else");
                }
                func.emit("unreachable");
                fields.iter().for_each(|_| func.emit("end"));
                Ok(Ty::Void)
            });
        }
        if let Some(op @ (ast::BinaryOp::NullishCoalescing | ast::BinaryOp::LogicalOr | ast::BinaryOp::LogicalAnd)) = op {
            // The value is only computed where it is stored: once for each
            // field. `(o[k] ??= []).push(x)`: it is there then, though the
            // types of the fields have `undefined`.
            let there = op != ast::BinaryOp::LogicalAnd && self.sure_value(func, right);
            let result = if there { self.non_nullish(all) } else { all };
            return self.bound(func, m, |this, func, of, key| {
                let kept = keep.then(|| func.temp(result));
                let mut failed = Vec::new();
                for (field, _) in &fields {
                    let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(key.clone()), right: Box::new(named(field)) };
                    this.cond(func, &ast::Expr::Bin(test))?;
                    func.emit("if");
                    let place = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(of.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(field.as_str().into(), span)) });
                    let (before, scopes, narrow) = (func.code.len(), func.scopes.len(), func.narrow.clone());
                    let done = this.assign_op(func, span, &place, op, right, false).and_then(|_| {
                        if let Some(kept) = &kept {
                            let now = if there { ast::Expr::TsNonNull(ast::TsNonNullExpr { span, expr: Box::new(place) }) } else { place };
                            let now = this.expr(func, &now)?;
                            this.coerce(func, span, result, now)?;
                            func.emit(&format!("local.set {kept}"));
                        }
                        Ok(())
                    });
                    func.narrow = narrow;
                    if let Err(e) = done {
                        // So `k` is not the name of this one.
                        func.code.truncate(before);
                        func.scopes.truncate(scopes);
                        func.emit("unreachable");
                        failed.push(e);
                    }
                    func.emit("else");
                }
                if failed.len() == fields.len() {
                    return Err(failed.swap_remove(0));
                }
                func.emit("unreachable");
                fields.iter().for_each(|_| func.emit("end"));
                let Some(kept) = kept else { return Ok(Ty::Void) };
                func.emit(&format!("local.get {kept}"));
                Ok(result)
            });
        }
        self.bound(func, m, |this, func, of, key| {
            let hint = op.is_none().then_some(all);
            let got = match this.expr_hint(func, right, hint)? {
                Ty::Int => {
                    func.emit("f64.convert_i32_s");
                    Ty::Num
                }
                t => t,
            };
            let n = func.label_ids;
            func.label_ids += 1;
            let (name, part) = (format!("%v{n}"), format!("%p{n}"));
            this.bind_local(func, &name, got);
            let result = keep.then(|| func.temp(all));
            for (field, ty) in &fields {
                let test = ast::BinExpr { span, op: ast::BinaryOp::EqEqEq, left: Box::new(key.clone()), right: Box::new(named(field)) };
                this.cond(func, &ast::Expr::Bin(test))?;
                func.emit("if");
                let place = ast::MemberExpr { span, obj: Box::new(of.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(field.as_str().into(), span)) };
                // The program says that the value is one for the field it names.
                let given = match got {
                    _ if op.is_none() && this.is_unknown(got) && !this.is_unknown(*ty) => *ty,
                    Ty::Union(u) if op.is_none() && !this.assignable(*ty, got) => {
                        let parts = match *ty {
                            Ty::Union(t) => this.members(t),
                            Ty::Opt => vec![Ty::Num, Ty::Undef],
                            t => vec![t],
                        };
                        let all = this.members(u);
                        let both: Vec<Ty> = parts.iter().copied().filter(|p| all.contains(p)).collect();
                        if both.len() == parts.len() {
                            *ty
                        } else if both.is_empty() {
                            got
                        } else {
                            // A `number` of a `number | boolean` for an `a?: number`.
                            this.union_of(both)
                        }
                    }
                    _ => got,
                };
                let before = func.code.len();
                func.scopes.push(HashMap::new());
                let done = this.expr(func, &ident(&name, span)).and_then(|_| {
                    if given != got && this.is_unknown(got) {
                        this.take(func, given);
                    } else if given != got {
                        this.from_union(func, given);
                    }
                    this.bind_local(func, &part, given);
                    let value = match op {
                        None => ident(&part, span),
                        Some(op) => ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(ast::Expr::Member(place.clone())), right: Box::new(ident(&part, span)) }),
                    };
                    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(place.clone()));
                    let store = ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: Box::new(value) };
                    this.assign(func, &store, false)?;
                    if let Some(result) = &result {
                        let now = this.expr(func, &ast::Expr::Member(place.clone()))?;
                        this.coerce(func, span, all, now)?;
                        func.emit(&format!("local.set {result}"));
                    }
                    Ok(())
                });
                func.scopes.pop();
                if done.is_err() {
                    // So `k` is not the name of this one.
                    func.code.truncate(before);
                    func.emit("unreachable");
                }
                func.emit("else");
            }
            func.emit("unreachable");
            fields.iter().for_each(|_| func.emit("end"));
            let Some(result) = result else { return Ok(Ty::Void) };
            func.emit(&format!("local.get {result}"));
            Ok(all)
        })
    }

    /// `u` for `(u as Record<string, unknown>)[k]`, and for `u[k]` after a
    /// test that `u` is such a record, where `u` can be any value.
    fn unknown_behind_record(&mut self, func: &mut Func, m: &ast::MemberExpr) -> Option<ast::Expr> {
        if self.in_javascript || func.name.starts_with("__") {
            return None;
        }
        match strip(&m.obj) {
            ast::Expr::TsAs(a) if self.ty(&a.type_ann).is_ok_and(|t| self.record_value(t).is_some()) => {
                let of = super::desugar::uncast(&m.obj);
                let plain = matches!(of, ast::Expr::Ident(_) | ast::Expr::This(_) | ast::Expr::Member(_));
                let whole = self.path(func, of).is_some_and(|(_, t)| self.is_unknown(t));
                (plain && (whole || self.type_aside(func, of).is_ok_and(|t| self.is_unknown(t)))).then(|| of.clone())
            }
            of @ (ast::Expr::Ident(_) | ast::Expr::Member(_)) => {
                let (key, whole) = self.path(func, of)?;
                let told = func.narrowed(&key)?;
                (self.is_unknown(whole) && !self.is_unknown(told) && self.record_value(self.non_nullish(told)).is_some()).then(|| of.clone())
            }
            _ => None,
        }
    }

    /// `o[k]` for `(o as Record<string, unknown>)[k]`, where `o` is an object
    /// with fields: the record would be a copy, and a store in it be lost.
    fn behind_record(&mut self, func: &mut Func, m: &ast::MemberExpr) -> Option<ast::MemberExpr> {
        let ast::Expr::TsAs(_) = strip(&m.obj) else { return None };
        if self.in_javascript || func.name.starts_with("__") {
            return None;
        }
        let of = super::desugar::uncast(&m.obj);
        let Ok(Ty::Obj(c)) = self.type_aside(func, of) else { return None };
        if self.record_value(Ty::Obj(c)).is_some() || self.is_tuple(c) || self.named(c).next().is_none() {
            return None;
        }
        let as_record = match strip(&m.obj) {
            ast::Expr::TsAs(a) => self.ty(&a.type_ann).is_ok_and(|t| self.record_value(t).is_some()),
            _ => false,
        };
        let prop = match &m.prop {
            ast::MemberProp::Computed(k) => match strip(&k.expr) {
                ast::Expr::Lit(ast::Lit::Str(s)) => ast::MemberProp::Ident(ast::IdentName::new(s.value.to_string_lossy().into_owned().into(), k.span)),
                _ => m.prop.clone(),
            },
            p => p.clone(),
        };
        let there = !matches!(&prop, ast::MemberProp::Ident(p) if self.field(c, &p.sym).is_none());
        (as_record && there).then(|| ast::MemberExpr { span: m.span, obj: Box::new(of.clone()), prop })
    }

    /// `r[key]++` and the like.
    pub(super) fn record_update(&mut self, func: &mut Func, m: &ast::MemberExpr, u: &ast::UpdateExpr, keep: bool) -> R<Option<Ty>> {
        let op = if u.op == ast::UpdateOp::PlusPlus { ast::BinaryOp::Add } else { ast::BinaryOp::Sub };
        let one = ast::Expr::Lit(ast::Lit::Num(ast::Number { span: u.span, value: 1.0, raw: None }));
        if u.prefix || !keep {
            return self.record_assign(func, m, Some(op), &one, keep);
        }
        let keyed = self.by_key(func, m)?.is_some();
        if !self.any_record() && !keyed {
            return Ok(None);
        }
        let of = self.type_aside(func, &m.obj)?;
        if self.record_value(of).is_none() && !keyed {
            return Ok(None);
        }
        // Not the copy that the cast makes.
        let behind = self.unknown_behind_record(func, m).is_some() || self.behind_record(func, m).is_some();
        self.bound(func, m, |this, func, of, key| {
            let of = if behind { &*m.obj } else { of };
            let prop = ast::MemberProp::Computed(ast::ComputedPropName { span: m.span, expr: Box::new(key.clone()) });
            let place = ast::MemberExpr { span: m.span, obj: Box::new(of.clone()), prop };
            let ty = this.expr(func, &ast::Expr::Member(place.clone()))?;
            this.record_assign(func, &place, Some(op), &one, false)?;
            Ok(Some(ty))
        })
    }

    /// Runs `f` with the object and the key of `m` each in a variable.
    fn bound<T>(&mut self, func: &mut Func, m: &ast::MemberExpr, f: impl FnOnce(&mut Self, &mut Func, &ast::Expr, &ast::Expr) -> R<T>) -> R<T> {
        let n = func.label_ids;
        func.label_ids += 1;
        let (of, key) = (format!("%r{n}"), format!("%k{n}"));
        func.scopes.push(HashMap::new());
        let ty = self.expr(func, &m.obj)?;
        self.bind_local(func, &of, ty);
        let k = match &m.prop {
            // The fields of a tuple are numbers.
            ast::MemberProp::Computed(k) if matches!(ty, Ty::Obj(c) if self.is_tuple(c)) && !self.in_javascript => (*k.expr).clone(),
            p => key_of(p, m.span).expect("not a private name"),
        };
        let ty = self.expr(func, &k)?;
        self.bind_local(func, &key, ty);
        let r = f(self, func, &ident(&of, m.span), &ident(&key, m.span));
        func.scopes.pop();
        r
    }

    /// The type of `e`, which is compiled again later.
    pub(super) fn type_aside(&mut self, func: &mut Func, e: &ast::Expr) -> R<Ty> {
        let s = self.snapshot();
        self.probing += 1;
        let r = self.aside(func, e);
        self.probing -= 1;
        self.restore(s);
        Ok(r?.0)
    }

    /// The type of the record in a `Record<string, V> | undefined`.
    fn maybe_record(&self, ty: Ty) -> Option<Ty> {
        let rest = self.non_nullish(ty);
        (matches!(ty, Ty::Union(_)) && rest != ty && self.record_value(rest).is_some()).then_some(rest)
    }

    /// Whether a value of this type is one of several objects.
    fn several(&self, ty: Ty) -> bool {
        let Ty::Union(u) = ty else { return false };
        let all = self.members(u);
        all.iter().filter(|t| matches!(t, Ty::Obj(_))).count() > 1 && all.iter().all(|t| matches!(t, Ty::Obj(_) | Ty::Undef | Ty::Null))
    }

    /// Whether a literal without a type expected of it is a record: it has
    /// keys that are not known here.
    pub(super) fn record_literal_type(&mut self, func: &mut Func, o: &ast::ObjectLit) -> R<Option<Ty>> {
        let computed = |p: &ast::PropOrSpread| match p {
            ast::PropOrSpread::Prop(p) => matches!(&**p, ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Computed(c), .. }) | ast::Prop::Method(ast::MethodProp { key: ast::PropName::Computed(c), .. })
                if !matches!(strip(&c.expr), ast::Expr::Lit(_))),
            _ => false,
        };
        let mut is = o.props.iter().any(computed);
        if !is {
            for p in &o.props {
                if let ast::PropOrSpread::Spread(s) = p {
                    let ty = self.type_aside(func, &s.expr)?;
                    let ty = self.maybe_record(ty).unwrap_or(ty);
                    is |= self.record_value(ty).is_some() || self.is_unknown(ty) || self.has_elements(ty) || self.several(ty);
                }
            }
        }
        if !is {
            return Ok(None);
        }
        let mut types = Vec::new();
        for p in &o.props {
            let ty = match p {
                ast::PropOrSpread::Spread(s) => {
                    let ty = self.type_aside(func, &s.expr)?;
                    let ty = self.maybe_record(ty).unwrap_or(ty);
                    match (self.record_value(ty), ty) {
                        (Some(v), _) => v,
                        (_, t) if self.is_unknown(t) && self.in_javascript => t,
                        // An `object` holds anything.
                        (_, t) if self.is_unknown(t) => self.unknown(),
                        (_, t) if self.has_elements(t) || self.several(t) => self.unknown(),
                        (None, Ty::Obj(c)) => {
                            types.extend(self.named(c).map(|f| f.1));
                            continue;
                        }
                        _ => return self.err(s.span(), format!("{} cannot be spread into a record yet", self.tn(ty))),
                    }
                }
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::KeyValue(kv) => self.type_aside(func, &kv.value)?,
                    ast::Prop::Shorthand(i) => self.type_aside(func, &ast::Expr::Ident(i.clone()))?,
                    // Not a getter or setter (`desugar.rs`).
                    ast::Prop::Method(m) if self.loose_arrays(func) && !matches!(&m.key, ast::PropName::Ident(k) if k.sym.starts_with("get.") || k.sym.starts_with("set.")) => self.unknown(),
                    // Its type is that of the function.
                    ast::Prop::Method(m) if !self.in_javascript && m.key.is_computed() && !super::closures::own_this(o) => {
                        self.type_aside(func, &ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() }))?
                    }
                    p => return self.err(p.span(), "this is not supported in a record yet"),
                },
            };
            types.push(ty);
        }
        let value = self.union_of(types);
        self.record(o.span, value).map(Some)
    }

    /// `{ a: 1, [k]: 2, ...r }` as record `ty`.
    pub(super) fn record_lit(&mut self, func: &mut Func, o: &ast::ObjectLit, ty: Ty) -> R<Ty> {
        let Ty::Obj(c) = ty else { unreachable!() };
        self.impure(func);
        let name = self.classes[self.wasm_class(c)].name.clone();
        self.spec.made.insert(name.clone());
        if !self.bare_literals.contains(&o.span.lo.0) {
            if let Some(got) = self.quick_literal(func, o, ty)? {
                return Ok(got);
            }
        }
        func.emit(&format!("call $new_{name}"));
        func.scopes.push(HashMap::new());
        let of = format!("%r{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &of, ty);
        let this = |span| ident(&of, span);
        if self.bare_literals.contains(&o.span.lo.0) {
            if let Some((at, _)) = self.field(c, "__bare") {
                self.expr(func, &this(o.span))?;
                func.emit(&format!("i32.const 1\nstruct.set ${} {at}", self.cname(c)));
            }
        }
        let any = self.record_value(ty).is_some_and(|t| self.is_unknown(t));
        let loose = std::mem::replace(&mut self.loose, any);
        for p in &o.props {
            let span = p.span();
            let (key, value) = match p {
                ast::PropOrSpread::Spread(s) => {
                    let got = self.expr(func, &s.expr)?;
                    let from = format!("%r{}", func.label_ids);
                    func.label_ids += 1;
                    self.bind_local(func, &from, got);
                    // `...options.define`, which may be `undefined`: nothing.
                    let maybe = self.maybe_record(got);
                    let got = maybe.unwrap_or(got);
                    if maybe.is_some() {
                        let all = self.expr(func, &ident(&from, span))?;
                        let x = func.temp(all);
                        func.emit(&format!("local.tee {x}"));
                        self.test_nullish(func, all, true, true);
                        func.emit(&format!("i32.eqz\nif\nlocal.get {x}"));
                        self.from_union(func, got);
                        self.bind_local(func, &from, got);
                    }
                    if let (Some(of), Some(value)) = (self.record_value(got), self.record_value(ty)) {
                        if of != value && self.assignable(value, of) {
                            let wide = self.library_of(func, span, "__recordAs", vec![ident(&from, span)], &[value, of])?;
                            self.bind_local(func, &from, wide);
                        }
                        self.expr(func, &this(span))?;
                        self.accessor(func, span, ty, "__copy", vec![arg(ident(&from, span))])?;
                        if maybe.is_some() {
                            func.emit("end");
                        }
                        continue;
                    }
                    let fields = matches!(got, Ty::Obj(g) if !self.named(g).any(|f| self.takes_undefined(f.1) || self.begun(g, &f.0)));
                    if self.is_unknown(got) || (any && (!fields || self.has_elements(got) || matches!(got, Ty::Obj(g) if !self.in_javascript && (self.field(g, super::grown::MORE).is_some() || !self.wider(g).is_empty())))) {
                        if !any {
                            // As a record of what this one holds.
                            self.expr(func, &ident(&from, span))?;
                            self.take(func, ty);
                            let taken = format!("%r{}", func.label_ids);
                            func.label_ids += 1;
                            self.bind_local(func, &taken, ty);
                            self.expr(func, &this(span))?;
                            self.accessor(func, span, ty, "__copy", vec![arg(ident(&taken, span))])?;
                            continue;
                        }
                        self.expr(func, &this(span))?;
                        self.library_call(func, span, "__spreadInto", ty, vec![arg(ident(&from, span))], None)?;
                        continue;
                    }
                    let Ty::Obj(g) = got else { return self.err(span, format!("{} cannot be spread into a record yet", self.tn(got))) };
                    for (f, t) in self.classes[g].fields.clone() {
                        if (f.starts_with("__") || f == super::objects::CALL || self.marked(g, &f) || self.inner(g, &f)) && self.hidden(g, &f) {
                            continue;
                        }
                        let mut value = dot(ident(&from, span), &f, span);
                        let optional = self.takes_undefined(t) || self.begun(g, &f);
                        if optional {
                            let (left, right) = (Box::new(value.clone()), Box::new(ident("undefined", span)));
                            self.cond(func, &ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::NotEqEq, left, right }))?;
                            func.emit("if");
                            func.labels.push(super::Label::Other);
                            value = ast::Expr::TsNonNull(ast::TsNonNullExpr { span, expr: Box::new(value) });
                        }
                        self.expr(func, &this(span))?;
                        self.accessor(func, span, ty, "__put", vec![arg(text(&f, span)), arg(value)])?;
                        func.emit("drop");
                        if optional {
                            func.labels.pop();
                            func.emit("end");
                        }
                    }
                    continue;
                }
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::KeyValue(kv) => (literal_key(&kv.key, span), (*kv.value).clone()),
                    ast::Prop::Shorthand(i) => (Some(text(&i.sym, span)), ast::Expr::Ident(i.clone())),
                    ast::Prop::Method(m) => {
                        (literal_key(&m.key, span), ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() }))
                    }
                    _ => (None, this(span)),
                },
            };
            let Some(key) = key else { return self.err(span, "this is not supported in a record yet") };
            let value = match self.named_field(ty, &key) {
                Some(field) => self.named_value(func, &value, field)?,
                None => value,
            };
            self.expr(func, &this(span))?;
            self.accessor(func, span, ty, "__put", vec![arg(key), arg(value)])?;
            func.emit("drop");
        }
        self.loose = loose;
        self.expr(func, &this(o.span))?;
        func.scopes.pop();
        Ok(ty)
    }

    /// `key in x`.
    pub(super) fn has_key(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Ty> {
        let literal = match strip(&b.left) {
            ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().to_string()),
            ast::Expr::Lit(_) => Some(String::new()),
            _ => None,
        };
        if func.name.starts_with("__") || literal.as_ref().is_some_and(|k| !INHERITED.split(' ').any(|n| n == k)) || !self.decls.contains_key("__inherits") {
            return self.has_own_key(func, b);
        }
        // `k in x`, also for what comes from the prototype of `x`.
        let ty = self.expr(func, &b.right)?;
        self.with_value(func, b.span, ty, |this, func, x| {
            func.scopes.push(Default::default());
            let key = if literal.is_some() {
                (*b.left).clone()
            } else {
                let name = format!("%in{}", func.label_ids);
                func.label_ids += 1;
                let got = this.expr(func, &as_text((*b.left).clone(), b.span))?;
                this.bind_local(func, &name, got);
                ident(&name, b.span)
            };
            let own = ast::BinExpr { left: Box::new(key.clone()), right: Box::new(x.clone()), ..b.clone() };
            this.has_own_key(func, &own)?;
            func.emit("if (result i32)\ni32.const 1\nelse");
            let got = this.expr(func, &x)?;
            this.library_call(func, b.span, if this.record_value(ty).is_some() { "__recordInherits" } else { "__inherits" }, got, vec![arg(key.clone())], None)?;
            // The methods of classes, for a key that is only known when it runs.
            if literal.is_none() && this.record_value(ty).is_none() {
                for (c, names) in this.named_methods(ty) {
                    func.emit("if (result i32)\ni32.const 1\nelse");
                    let got = this.expr(func, &x)?;
                    let unknown = this.unknown();
                    this.coerce(func, b.span, unknown, got)?;
                    this.test_any(func, &[Ty::Obj(c)]);
                    func.emit("if (result i32)");
                    this.expr(func, &key)?;
                    this.library_call(func, b.span, "__inNames", Ty::Str, vec![arg(text(&names, b.span))], None)?;
                    func.emit("else\ni32.const 0\nend\nend");
                }
            }
            func.emit("end");
            func.scopes.pop();
            Ok(Ty::Bool)
        })
    }

    /// `x`, and `k` as an expression, if `e` is an `x[k]` that can give a
    /// method from the prototype of `x`, which is of any type.
    pub(super) fn may_inherit(&mut self, func: &mut Func, e: &ast::Expr) -> Option<(ast::Expr, ast::Expr)> {
        let ast::Expr::Member(m) = super::desugar::uncast(e) else { return None };
        let x = super::desugar::uncast(&m.obj);
        let key = match &m.prop {
            ast::MemberProp::Ident(p) => text(&p.sym, p.span),
            ast::MemberProp::Computed(c) => strip(&c.expr).clone(),
            ast::MemberProp::PrivateName(_) => return None,
        };
        let named = match &key {
            ast::Expr::Lit(ast::Lit::Str(s)) => INHERITED.split(' ').any(|n| *n == *s.value.to_string_lossy()),
            ast::Expr::Ident(i) => func.binding(&i.sym).is_some(),
            _ => false,
        };
        let fits = named && x.is_ident() && !self.in_javascript && !func.name.starts_with("__") && matches!(self.type_aside(func, x), Ok(t) if self.is_unknown(t) || t == Ty::Any);
        fits.then(|| (x.clone(), key))
    }

    /// `typeof x[k]`, whose value is on the stack, for an `x` of any type:
    /// a method that `x` has from its prototype is a function.
    pub(super) fn type_of_inherited(&mut self, func: &mut Func, e: &ast::Expr, ty: Ty) -> R<Ty> {
        let Some((x, key)) = self.may_inherit(func, e).filter(|_| ty == Ty::Str) else { return Ok(ty) };
        let span = e.span();
        func.scopes.push(Default::default());
        let name = format!("%type{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &name, ty);
        let is = |op, l: ast::Expr, r: ast::Expr| ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(l), right: Box::new(r) });
        let object = is(ast::BinaryOp::EqEqEq, ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::TypeOf, arg: Box::new(x.clone()) }), text("object", span));
        let own = super::this::call("__hasKey", vec![x.clone(), as_text(key.clone(), span)], span);
        let own = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg: Box::new(own) });
        let and = |l, r| is(ast::BinaryOp::LogicalAnd, l, r);
        let missing = is(ast::BinaryOp::EqEqEq, ident(&name, span), text("undefined", span));
        let test = and(and(and(missing, object), own), is(ast::BinaryOp::In, key, x.clone()));
        let all = ast::CondExpr { span, test: Box::new(test), cons: Box::new(text("function", span)), alt: Box::new(ident(&name, span)) };
        let got = self.expr(func, &ast::Expr::Cond(all));
        func.scopes.pop();
        got
    }

    /// The classes of the program that a `ty` can be, each with the names of
    /// its methods and accessors, and of those above it: " go stop ".
    fn named_methods(&self, ty: Ty) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        for (id, c) in self.classes.iter().enumerate() {
            let own = c.object.is_none() && !c.name.starts_with("__") && !(self.at)(c.decl.span).starts_with("library.ts") && self.record_value(Ty::Obj(id)).is_none();
            let fits = match ty {
                Ty::Obj(of) => self.classes[of].object.is_some() || self.subclass(of, id) || self.subclass(id, of),
                _ => true,
            };
            if !own || !fits {
                continue;
            }
            let (mut names, mut at) = (std::collections::BTreeSet::new(), Some(id));
            while let Some(k) = at {
                for m in &self.classes[k].decl.body {
                    if let ast::ClassMember::Method(ast::ClassMethod { key: ast::PropName::Ident(k), is_static: false, .. }) = m {
                        let k = k.sym.strip_prefix("get.").or(k.sym.strip_prefix("set.")).unwrap_or(&k.sym);
                        if k.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') {
                            names.insert(k.to_string());
                        }
                    }
                }
                at = self.classes[k].parent;
            }
            if !names.is_empty() {
                out.push((id, format!(" {} ", names.into_iter().collect::<Vec<_>>().join(" "))));
            }
        }
        out
    }

    fn has_own_key(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Ty> {
        let mut ty = self.expr(func, &b.right)?;
        let kept = |me: &Self, c: usize| me.field(c, super::grown::MORE).is_some() || me.is_opaque(c) && me.decls.contains_key("__putOnList") || me.classes[c].methods.contains_key("__lacks");
        if matches!(ty, Ty::Obj(c) if kept(self, c)) && self.loose_arrays(func) {
            let unknown = self.unknown();
            self.coerce(func, b.span, unknown, ty)?;
            ty = unknown;
        }
        // Only objects have properties to ask for.
        if self.is_unknown(ty) && !func.name.starts_with("__") && matches!(strip(&b.left), ast::Expr::Lit(ast::Lit::Str(_)) | ast::Expr::Ident(_)) {
            ty = self.library_call(func, b.span, "__holder", ty, vec![arg(as_text((*b.left).clone(), b.span))], None)?;
        }
        if self.record_value(ty).is_some() && !self.sets_prototypes() {
            return self.accessor(func, b.span, ty, "__has", vec![arg(as_text((*b.left).clone(), b.span))]);
        }
        if let (Ty::Obj(c), true) = (ty, matches!(strip(&b.left), ast::Expr::Lit(ast::Lit::Str(s)) if s.value == *"cause")) {
            if let (true, Some((i, _))) = (self.hidden(c, "cause"), self.field(c, "cause")) {
                func.emit(&format!("struct.get ${} {i}\nref.test (ref $Und)\ni32.eqz", self.cname(c)));
                return Ok(Ty::Bool);
            }
        }
        // `"extra" in p` of the one kind of object that `p` can be.
        if let (Ty::Obj(c), ast::Expr::Lit(ast::Lit::Str(s)), false) = (ty, strip(&b.left), self.in_javascript) {
            let name = s.value.to_string_lossy();
            if let Some((i, t @ Ty::Union(_))) = self.field(c, &name).filter(|_| !self.open(c) && self.leaf(c) && self.classes[c].object.is_some()) {
                if self.can_lack(c, &name, t) && !self.begun(c, &name) {
                    func.emit(&format!("struct.get ${} {i}\nglobal.get $undef\nref.eq\ni32.eqz", self.cname(c)));
                    return Ok(Ty::Bool);
                }
            }
        }
        // A name that some types always have and the others never.
        if let ast::Expr::Lit(ast::Lit::Str(s)) = strip(&b.left) {
            let name = s.value.to_string_lossy();
            let members = if let Ty::Union(u) = ty { self.members(u) } else { vec![ty] };
            let known: Option<Vec<bool>> = members.iter().map(|m| self.always_has(*m, &name)).collect();
            if let (Some(known), Ty::Obj(_)) = (&known, ty) {
                func.emit(&format!("drop\ni32.const {}", known[0] as i32));
                return Ok(Ty::Bool);
            }
            if let Some(known) = known {
                let hits: Vec<Ty> = members.into_iter().zip(known).filter(|m| m.1).map(|m| m.0).collect();
                self.test_any(func, &hits);
                return Ok(Ty::Bool);
            }
        }
        // `"extra" in p`, where the class of the object tells.
        if let (ast::Expr::Lit(ast::Lit::Str(s)), false, false) = (strip(&b.left), self.in_javascript, func.name.starts_with("__")) {
            let name = s.value.to_string_lossy().to_string();
            if let Some((has, lacks)) = self.told_by_class(ty, &name) {
                let unknown = self.unknown();
                self.coerce(func, b.span, unknown, ty)?;
                let (x, id) = (func.temp(unknown), func.temp(Ty::Int));
                func.emit(&format!("local.tee {x}\nref.test (ref $O)\nif (result i32)\nlocal.get {x}\nref.cast (ref $O)\nstruct.get $O 0{}\nelse\ni32.const -1\nend\nlocal.set {id}", self.class_number()));
                let is = |ids: &[usize]| ids.iter().enumerate().map(|(i, c)| format!("local.get {id}\ni32.const {c}\ni32.eq\n{}", if i > 0 { "i32.or\n" } else { "" })).collect::<String>();
                for (ids, answer) in [(&has, 1), (&lacks, 0)] {
                    if !ids.is_empty() {
                        func.emit(&format!("{}if (result i32)\ni32.const {answer}\nelse", is(ids)));
                    }
                }
                func.emit(&format!("local.get {x}"));
                self.library_call(func, b.span, self.has_in(), unknown, vec![arg(text(&name, b.span))], None)?;
                [&has, &lacks].iter().filter(|ids| !ids.is_empty()).for_each(|_| func.emit("end"));
                return Ok(Ty::Bool);
            }
        }
        // What a class has a getter or method for, which is on its prototype.
        if let (ast::Expr::Lit(ast::Lit::Str(s)), false) = (strip(&b.left), func.name.starts_with("__")) {
            let name = s.value.to_string_lossy();
            let on = |c: usize| self.classes[c].object.is_none() && !self.classes[c].name.starts_with("__") && self.classes[c].methods.contains_key(&*name) || self.has_accessor(c, &format!("get.{name}"));
            // What a class of the library has as a field is a getter in JavaScript.
            let kept = |c: usize| self.is_opaque(c) && self.field(c, &name).is_some() && matches!(&*name, "length" | "buffer" | "byteOffset" | "byteLength" | "source" | "flags" | "lastIndex");
            let ids: Vec<Ty> = (0..self.classes.len()).filter(|c| self.record_value(Ty::Obj(*c)).is_none() && (self.field(*c, &name).is_none() && on(*c) || kept(*c))).map(Ty::Obj).collect();
            if !ids.is_empty() && (self.is_unknown(ty) || ty == Ty::Any) {
                let unknown = self.unknown();
                self.coerce(func, b.span, unknown, ty)?;
                let x = func.temp(unknown);
                func.emit(&format!("local.tee {x}"));
                self.test_any(func, &ids);
                func.emit(&format!("if (result i32)\ni32.const 1\nelse\nlocal.get {x}"));
                self.library_call(func, b.span, self.has_in(), unknown, vec![arg(text(&name, b.span))], None)?;
                func.emit("end");
                return Ok(Ty::Bool);
            }
        }
        // A method is there too, on the prototype.
        let method = !func.name.starts_with("__") && !matches!(strip(&b.left), ast::Expr::Lit(_)) && !self.is_tuple_or_list(ty);
        let has = if method { "__inAny" } else if self.has_in() != "__hasKey" { self.has_in() } else if matches!(ty, Ty::Fn(_)) || self.is_unknown(ty) && self.top_vars.contains_key("__class0") { "__within" } else { "__hasKey" };
        self.library_call(func, b.span, has, ty, vec![arg(as_text((*b.left).clone(), b.span))], None)
    }

    /// Whether prototypes get members as the program runs (`grown.rs`).
    fn late(&self) -> bool {
        self.decls.contains_key("__isLate")
    }

    /// The function of the library that tells whether something has a key.
    fn has_in(&self) -> &'static str {
        if self.has_proxies() {
            "__hasIn"
        } else if self.late() || self.decls.contains_key("__hasChains") {
            "__within"
        } else {
            "__hasKey"
        }
    }

    fn is_tuple_or_list(&self, ty: Ty) -> bool {
        matches!(ty, Ty::Arr(_)) || matches!(ty, Ty::Obj(c) if self.is_tuple(c)) || self.is_typed(ty)
    }

    /// Whether records can have a prototype (`set_protos.rs`).
    fn sets_prototypes(&self) -> bool {
        self.decls.contains_key("__underOf")
    }

    /// `x.hasOwnProperty(key)` and `Object.hasOwn(x, key)`, with `x` on the
    /// stack.
    pub(super) fn has_own(&mut self, func: &mut Func, span: Span, ty: Ty, key: &ast::Expr) -> R<Ty> {
        let key = arg(as_text(key.clone(), span));
        if self.record_value(ty).is_some() {
            return self.accessor(func, span, ty, "__has", vec![key]);
        }
        self.library_call(func, span, "__hasOwnKey", ty, vec![key], None)
    }

    /// Whether `prototypes.rs` marked the field as one that is not enumerable.
    pub(super) fn marked(&self, c: usize, name: &str) -> bool {
        let field = |m: &ast::ClassMember| matches!(m, ast::ClassMember::ClassProp(p) if super::prototypes::is_marked(p) && super::objects::prop_name(&p.key).as_deref() == Some(name));
        let mut at = Some(c);
        while let Some(c) = at {
            if self.classes[c].decl.body.iter().any(field) {
                return true;
            }
            at = self.classes[c].parent;
        }
        false
    }

    /// Whether field `name` of class `c` is how a class of the library works:
    /// in JavaScript, regular expressions, promises, iterators and the like
    /// have no properties of their own.
    pub(super) fn inner(&self, c: usize, name: &str) -> bool {
        if matches!(name, "__map" | "__set" | "__list" | "__url" | "__target_handlers" | "__signal_reason" | "__signal_onabort" | "__signal_after") || name.starts_with("__event_") {
            return true;
        }
        let mut of = c;
        while let Some(p) = self.classes[of].parent.filter(|&p| self.field(p, name).is_some()) {
            of = p;
        }
        // By a field that no class of a program with the name would have.
        let is = |class: &str, field: &str| self.classes[of].name.split("__c").next() == Some(class) && self.field(of, field).is_some();
        let iterator = std::iter::successors(Some(of), |&c| self.classes[c].parent).any(|c| self.classes[c].name.starts_with("__Iterator"));
        iterator || is("RegExp", "pattern") || is("__Awaited", "waits") || is("Promise", "waits")
    }

    /// Whether a class of the language that `c` is or extends has the field
    /// `name` for its own use: `Object.keys(new Date())` is empty.
    fn kept_inside(&self, c: usize, name: &str) -> bool {
        const CLASSES: [&str; 13] = ["AsyncGenerator", "Date", "ArrayBuffer", "SharedArrayBuffer", "DataView", "TextEncoder", "TextDecoder", "EventTarget", "AbortSignal", "AbortController", "AggregateError", "WeakRef", "__Symbol"];
        let mut at = Some(c);
        while let Some(c) = at {
            let k = &self.classes[c];
            let of = k.generic.as_ref().map_or(&*k.name, |g| &*g.0);
            if k.object.is_none() && (CLASSES.contains(&of) || of.starts_with("__Intl_")) && (self.at)(k.decl.span).starts_with("library.ts:") {
                return k.fields.iter().any(|f| f.0 == name);
            }
            at = k.parent;
        }
        false
    }

    /// Whether the field is `#x` of a class: an object can have a key `"#x"`.
    pub(super) fn private_field(&self, c: usize, name: &str) -> bool {
        name.starts_with('#') && self.classes[c].object.is_none() && !self.classes[c].name.starts_with(super::infer::SHAPE)
    }

    /// Whether field `name` of class `c` is one that an error has and does not
    /// list. A class that stores a `name` itself has it listed. So are the
    /// marked ones.
    pub(super) fn hidden(&self, c: usize, name: &str) -> bool {
        if name == "__table" || name == "__items" {
            // Of `Map` and `Set`.
            return self.classes[c].name != "__Record" && self.record_value(Ty::Obj(c)).is_none();
        }
        if name == "__stack" || name == super::grown::MORE || self.version(c, name).is_some_and(|(base, first)| base == super::objects::CALL || !first) || name == super::objects::CALL {
            return true;
        }
        if self.marked(c, name) || self.inner(c, name) || self.kept_inside(c, name) {
            return true;
        }
        if !matches!(name, "name" | "message" | "cause") {
            return super::symbols::is_key(name);
        }
        let (mut at, mut listed) = (Some(c), false);
        while let Some(c) = at {
            let k = &self.classes[c];
            if k.name == "Error" {
                return !listed;
            }
            let library = matches!(&*k.name, "TypeError" | "RangeError" | "SyntaxError" | "ReferenceError" | "URIError" | "AggregateError" | "DOMException");
            listed |= !library && name == "name" && super::untyped::stores(k.decl, name);
            at = k.parent;
        }
        false
    }

    /// Whether field `name` of class `c` is not there while it is `undefined`:
    /// `declare x: T`, which JavaScript's classes get for what is only stored
    /// after they are made (`untyped.rs`).
    pub(super) fn added(&self, c: usize, name: &str) -> bool {
        let mut at = Some(c);
        while let Some(c) = at {
            let is = |m: &ast::ClassMember| matches!(m, ast::ClassMember::ClassProp(p) if p.declare && matches!(&p.key, ast::PropName::Ident(k) if *k.sym == *name));
            if self.classes[c].decl.body.iter().any(is) {
                return self.field(c, name).is_some_and(|f| self.takes_undefined(f.1));
            }
            // One that only a store through an interface gives it.
            if self.classes[c].object.is_none() && self.spec.more_fields.get(&self.classes[c].name).is_some_and(|f| f.contains_key(name)) {
                return true;
            }
            at = self.classes[c].parent;
        }
        false
    }

    /// Whether every value of type `ty` has a property `name`, or none has;
    /// `None` if that is not known here.
    pub(super) fn always_has(&self, ty: Ty, name: &str) -> Option<bool> {
        let Ty::Obj(c) = ty else { return None };
        // The elements of a typed array have their indexes as names.
        if self.record_value(ty).is_some() || (self.has_elements(ty) && name.starts_with(|x: char| x.is_ascii_digit())) {
            return None;
        }
        if self.open(c) {
            // If all that can be here agree.
            let mut all = self.implementers(c).into_iter().filter(|&k| k != c).map(|k| if self.open(k) { None } else { self.always_has(Ty::Obj(k), name) });
            let own = self.has_of_its_own(c, name)?;
            return all.all(|has| has == Some(own)).then_some(own);
        }
        self.has_of_its_own(c, name)
    }

    /// The classes that an object of type `ty` can be of, which have a
    /// property `name`, and those which do not. Others are asked as it runs.
    fn told_by_class(&self, ty: Ty, name: &str) -> Option<(Vec<usize>, Vec<usize>)> {
        const MOST: usize = 24;
        let members = if let Ty::Union(u) = ty { self.members(u) } else { vec![ty] };
        let (mut has, mut lacks) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        for m in members {
            let Ty::Obj(c) = m else { continue };
            for k in self.implementers(c) {
                let class = &self.classes[k];
                let plain = !class.name.starts_with("__") && !(self.at)(class.decl.span).starts_with("library.ts") && self.record_value(Ty::Obj(k)).is_none() && !self.has_elements(Ty::Obj(k)) && !self.is_tuple(k);
                if !plain {
                    continue;
                }
                if self.field(k, name).is_some() || class.methods.contains_key(name) || self.has_accessor(k, &format!("get.{name}")) || self.has_accessor(k, &format!("set.{name}")) || class.generic_methods.contains_key(name) {
                    if self.has_of_its_own(k, name) == Some(true) {
                        has.insert(k);
                    }
                } else if class.object.is_some() {
                    lacks.insert(k);
                }
            }
        }
        (has.len() + lacks.len() > 0 && has.len() + lacks.len() <= MOST).then(|| (has.into_iter().collect(), lacks.into_iter().collect()))
    }

    fn has_of_its_own(&self, c: usize, name: &str) -> Option<bool> {
        if let Some((_, t)) = self.field(c, name) {
            // `value: unknown` can be `undefined` and is there all the same.
            let always = self.classes[c].object.is_none() && !self.added(c, name) || !self.in_javascript && self.always_there(c, name) && !self.begun(c, name);
            return (always || !self.takes_undefined(t) && !self.begun(c, name)).then_some(true);
        }
        let k = &self.classes[c];
        if k.methods.contains_key(name) || self.has_accessor(c, &format!("get.{name}")) || self.has_accessor(c, &format!("set.{name}")) {
            return Some(true);
        }
        (self.leaf(c)).then_some(false)
    }

    /// `delete r[key]`.
    pub(super) fn delete(&mut self, func: &mut Func, u: &ast::UnaryExpr) -> R<Ty> {
        if let ast::Expr::Member(m) = strip(&u.arg) {
            // `delete o[k]`, where none of the fields need be there.
            if let Some(c) = self.by_key(func, m)? {
                // Those that the key can name.
                let texts = if let ast::MemberProp::Computed(k) = &m.prop { self.key_texts(&k.expr) } else { Vec::new() };
                let named: Vec<&(String, Ty)> = self.named(c).filter(|f| texts.is_empty() || texts.iter().any(|t| t[1..] == f.0)).collect();
                if !named.is_empty() && named.iter().all(|f| self.takes_undefined(f.1)) {
                    named.iter().for_each(|f| self.may_be_left_out(c, &f.0));
                    let before = std::mem::replace(&mut self.moving, true);
                    let r = self.store_by_key(func, m, c, None, &ident("undefined", m.span), false);
                    self.moving = before;
                    r?;
                    func.emit("i32.const 1");
                    return Ok(Ty::Bool);
                }
            }
            let ty = self.expr(func, &m.obj)?;
            if let (Some(_), Some(key)) = (self.record_value(ty), key_of(&m.prop, m.span)) {
                return self.accessor(func, u.span, ty, "__remove", vec![arg(key)]);
            }
            // `delete o.x`, where `x` need not be there.
            if let (Ty::Obj(c), Some(name), false) = (ty, super::objects::field_name(&m.prop), self.in_javascript) {
                if self.field(c, &name).is_some_and(|f| self.takes_undefined(f.1)) {
                    func.emit("drop");
                    self.may_be_left_out(c, &name);
                    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m.clone()));
                    let right = Box::new(ident("undefined", m.span));
                    let before = std::mem::replace(&mut self.moving, true);
                    let r = self.assign(func, &ast::AssignExpr { span: u.span, op: ast::AssignOp::Assign, left, right }, false);
                    self.moving = before;
                    r?;
                    func.emit("i32.const 1");
                    return Ok(Ty::Bool);
                }
            }
            // `delete xs[i]`: nothing is there then.
            if let (Ty::Arr(k), false, ast::MemberProp::Computed(i)) = (ty, self.in_javascript, &m.prop) {
                if matches!(self.elem(k), Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) | Ty::Union(_)) {
                    self.spec.blanks = true;
                    return self.library_call(func, u.span, "__emptied", ty, vec![arg((*i.expr).clone())], None);
                }
            }
            if let (true, Some(key)) = (self.is_unknown(ty) || self.loose_arrays(func), key_of(&m.prop, m.span)) {
                let unknown = self.unknown();
                self.coerce(func, u.span, unknown, ty)?;
                self.any_method(func, u.span, "__remove", &[arg(key)])?;
                func.emit("drop\ni32.const 1");
                return Ok(Ty::Bool);
            }
        }
        self.err(u.span, "`delete` is only supported on records yet")
    }

    /// `Object.keys(x)` and the like; `None` for anything else.
    pub(super) fn object_static(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        if let Some(ty) = self.bare_instance(func, c)? {
            return Ok(Some(ty));
        }
        if let Some(ty) = self.reflect(func, c)? {
            return Ok(Some(ty));
        }
        if let ([x, k], true, None) = (c.args.as_slice(), super::is_member(&c.callee, "Object", "hasOwn"), func.binding("Object")) {
            let ty = self.expr(func, &x.expr)?;
            return self.has_own(func, c.span, ty, &k.expr).map(Some);
        }
        if let ([x, p], true, true, None) = (c.args.as_slice(), self.loose_arrays(func), super::is_member(&c.callee, "Object", "setPrototypeOf"), func.binding("Object")) {
            let args = vec![(*x.expr).clone(), (*p.expr).clone()];
            let ast::Expr::Call(c) = super::this::call("__setProto", args, c.span) else { unreachable!() };
            return self.call(func, &c).map(Some);
        }
        if super::is_member(&c.callee, "Object", "assign") && func.binding("Object").is_none() && (c.args.iter().all(|a| a.spread.is_none()) || self.loose_arrays(func) && c.args[0].spread.is_none() || self.takes_any_field(func, c)?) {
            if let Some(ty) = self.assign_fields(func, c)? {
                return Ok(Some(ty));
            }
        }
        if let ([x], true, true, None) = (c.args.as_slice(), self.loose_arrays(func), super::is_member(&c.callee, "Object", "fromEntries"), func.binding("Object")) {
            let ty = self.expr(func, &x.expr)?;
            return self.library_call(func, c.span, "__fromAny", ty, Vec::new(), None).map(Some);
        }
        // Of a `Map`, an array of its entries.
        if let ([x], true, None) = (c.args.as_slice(), super::is_member(&c.callee, "Object", "fromEntries"), func.binding("Object")) {
            let ty = self.aside(func, &x.expr)?.0;
            // `[[1, "a"]]`: numbers become the names that they are written as.
            let numbers = |k: usize| matches!(self.elem(k), Ty::Obj(c) if self.is_tuple(c) && matches!(self.field(c, "0"), Some((_, Ty::Num | Ty::Int))));
            if matches!(ty, Ty::Arr(k) if numbers(k)) {
                let ty = self.expr(func, &x.expr)?;
                return self.library_call(func, c.span, "__fromNumbered", ty, Vec::new(), None).map(Some);
            }
            // `[n, n * n] as const`: an array of two numbers.
            if matches!(ty, Ty::Arr(k) if !self.in_javascript && matches!(self.elem(k), Ty::Arr(e) if matches!(self.elem(e), Ty::Num | Ty::Str))) {
                let ty = self.expr(func, &x.expr)?;
                return self.library_call(func, c.span, "__fromRows", ty, Vec::new(), None).map(Some);
            }
            // `[string, number][]` where a `Record<string, number | string>` is
            // expected: a record of numbers first.
            let want = func.expected.filter(|(at, _)| *at == c.span && !self.in_javascript).and_then(|(_, h)| match h {
                // `string | Json[] | { [k: string]: Json }`
                Ty::Union(u) if !self.is_unknown(h) => {
                    let all: Vec<Ty> = self.members(u).into_iter().filter_map(|t| self.record_value(t)).collect();
                    if let [one] = all[..] { Some(one) } else { None }
                }
                h => self.record_value(h),
            });
            let value = match ty {
                Ty::Arr(k) => match self.elem(k) {
                    Ty::Obj(t) if self.is_tuple(t) && matches!(self.field(t, "0"), Some((_, Ty::Str))) => self.field(t, "1").map(|f| f.1),
                    _ => None,
                },
                _ => None,
            };
            if let (Some(to), Some(from)) = (want, value.map(|t| if t == Ty::Int { Ty::Num } else { t })) {
                if to != from && (!self.is_unknown(from) || self.is_unknown(to)) && !matches!(strip(&x.expr), ast::Expr::Array(_)) && self.assignable(to, from) {
                    let made = self.library_of(func, c.span, "__Object_fromEntries", vec![(*x.expr).clone()], &[from])?;
                    return self.with_value(func, c.span, made, |this, func, r| this.library_of(func, c.span, "__recordAs", vec![r], &[to, from])).map(Some);
                }
            }
            if !matches!(ty, Ty::Arr(_)) && self.iterated(ty).is_some() {
                let all = ast::ExprOrSpread { spread: Some(c.span), expr: x.expr.clone() };
                let all = ast::Expr::Array(ast::ArrayLit { span: c.span, elems: vec![Some(all)] });
                return self.call(func, &ast::CallExpr { args: vec![arg(all)], ..c.clone() }).map(Some);
            }
        }
        let of_object = |n: &&str| super::is_member(&c.callee, "Object", n);
        if let ([x], true) = (c.args.as_slice(), func.binding("Object").is_none()) {
            // How much of the object can still change.
            if let Some(i) = ["preventExtensions", "seal", "freeze"].iter().position(|n| of_object(&n)) {
                // The literal is made as what is expected of it.
                let hint = match &c.type_args {
                    Some(t) if t.params.len() == 1 => Some(self.ty(&t.params[0])?),
                    _ => func.expected.filter(|(at, _)| *at == c.span).map(|(_, h)| h),
                };
                let literal = match strip(&x.expr) {
                    ast::Expr::Object(o) => !self.in_javascript && (o.props.is_empty() || !hint.is_some_and(|h| self.is_unknown(h))),
                    ast::Expr::TsConstAssertion(a) => !self.in_javascript && strip(&a.expr).is_array(),
                    e => !self.in_javascript && e.is_array(),
                };
                let hint = hint.filter(|_| literal);
                let ty = self.expr_hint(func, &x.expr, hint)?;
                self.fixes(&x.expr, ty);
                let known = self.spec.library.iter().any(|n| n == "__changes" || n.starts_with("__may"));
                if !known || matches!(ty, Ty::Int | Ty::Num | Ty::Bool | Ty::Str | Ty::Undef | Ty::Null) {
                    return Ok(Some(ty));
                }
                return self.library_call(func, c.span, "__fixed", ty, vec![arg(super::library::number(i as f64 + 1.0, c.span))], None).map(Some);
            }
            if let Some(i) = ["isExtensible", "isSealed", "isFrozen"].iter().position(|n| of_object(&n)) {
                let ty = self.expr(func, &x.expr)?;
                let unknown = self.unknown();
                self.coerce(func, c.span, unknown, ty)?;
                self.library_call(func, c.span, "__changes", unknown, vec![arg(super::library::number(i as f64 + 1.0, c.span))], None)?;
                if i == 0 {
                    func.emit("i32.eqz");
                }
                return Ok(Some(Ty::Bool));
            }
        }
        let what = ["keys", "values", "entries"].into_iter().find(|n| super::is_member(&c.callee, "Object", n));
        let (Some(what), [x], true) = (what, c.args.as_slice(), func.binding("Object").is_none()) else { return Ok(None) };
        // Those of a tuple are its items.
        let mut items = None;
        if !self.in_javascript && matches!(self.type_aside(func, &x.expr), Ok(Ty::Obj(k)) if self.is_tuple(k)) {
            let of = ast::ExprOrSpread { spread: Some(c.span), expr: x.expr.clone() };
            items = Some(arg(super::library::array_lit(&[of], c.span)));
        }
        let x = items.as_ref().unwrap_or(x);
        let mut ty = self.expr(func, &x.expr)?;
        if self.record_value(ty).is_some() {
            return self.accessor(func, c.span, ty, &format!("__{what}"), Vec::new()).map(Some);
        }
        // Of one of several objects or arrays, they can have any type.
        let several = |u: usize| self.members(u).iter().all(|m| matches!(m, Ty::Obj(_) | Ty::Arr(_) | Ty::Any));
        if matches!(ty, Ty::Union(u) if !self.is_unknown(ty) && (self.loose_arrays(func) || !func.name.starts_with("__") && several(u))) {
            let unknown = self.unknown();
            self.coerce(func, c.span, unknown, ty)?;
            ty = unknown;
        }
        if ty == Ty::Str {
            return self.library_call(func, c.span, &format!("__{what}OfText"), ty, Vec::new(), None).map(Some);
        }
        if let (Ty::Arr(_), "values" | "entries", false) = (ty, what, self.in_javascript) {
            return self.library_call(func, c.span, &format!("__array_{what}List"), ty, Vec::new(), None).map(Some);
        }
        if matches!(ty, Ty::Arr(k) if k >= super::typed::STORES.len()) && what != "keys" && self.loose_arrays(func) {
            let unknown = self.unknown();
            self.coerce(func, c.span, unknown, ty)?;
            ty = unknown;
        }
        // The items of a typed array are not its fields.
        let typed = self.has_elements(ty);
        if what == "keys" && (typed || !self.plain_keys(ty)) {
            // `for (k in undefined)` does nothing. `desugar.rs` gives the name
            // the span of the whole.
            let loops = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if m.prop.span() == c.span));
            let names = if loops { "__namesIn" } else { "__namesOf" };
            return self.library_call(func, c.span, if self.is_unknown(ty) { names } else { "__keysOf" }, ty, Vec::new(), None).map(Some);
        }
        if typed || self.is_unknown(ty) || matches!(ty, Ty::Fn(_)) {
            return self.library_call(func, c.span, &format!("__{what}Of"), ty, Vec::new(), None).map(Some);
        }
        let Ty::Obj(id) = ty else { return self.err(x.span(), format!("`Object.{what}` of {} is not supported yet", self.tn(ty))) };
        // Without private fields; those of a getter or setter have its name.
        let shown = |f: &(String, Ty)| match (f.0.strip_prefix("get."), f.1) {
            (Some(name), Ty::Fn(g)) => Some((name.to_string(), self.sig_of(g).ret)),
            _ => (!self.private_field(id, &f.0) && !f.0.starts_with("set.") && !self.hidden(id, &f.0)).then(|| (self.version(id, &f.0).map_or(f.0.as_str(), |v| v.0).to_string(), f.1)),
        };
        let fields: Vec<(String, Ty)> = self.named(id).filter_map(shown).collect();
        let sets = self.classes[id].fields.iter().any(|f| self.only_sets(id, &f.0));
        if !self.plain_keys(ty) && self.loose_arrays(func) || self.list_of(ty).is_some() || sets {
            let unknown = self.unknown();
            self.coerce(func, x.span(), unknown, ty)?;
            return self.library_call(func, c.span, &format!("__{what}Of"), unknown, Vec::new(), None).map(Some);
        }
        if !self.plain_keys(ty) && !self.is_list(ty) && !func.name.starts_with("__") {
            // The fields that the object has when this runs, which can be of
            // a class or type that has more of them.
            let mut all = vec![id];
            let mut i = 0;
            while let Some(&c) = all.get(i) {
                let name = &self.classes[c].name;
                let into = |k: &usize| self.classes[*k].parent == Some(c) || self.classes[c].object.is_some() && self.spec.flows.contains(&(self.classes[*k].name.clone(), name.clone()));
                let more: Vec<usize> = (0..self.classes.len()).filter(into).filter(|k| !all.contains(k)).collect();
                all.extend(more);
                i += 1;
            }
            let mut types = Vec::new();
            for &c in &all {
                let shown = self.named(c).filter(|f| shown(f).is_some());
                types.extend(shown.map(|(name, t)| if self.always_there(c, name) { *t } else { self.non_nullish_undefined(if *t == Ty::Opt { Ty::Num } else { *t }) }));
            }
            let unknown = self.unknown();
            self.coerce(func, x.span(), unknown, ty)?;
            if types.is_empty() || types.iter().any(|t| self.is_unknown(*t)) {
                return self.library_call(func, c.span, &format!("__{what}Of"), unknown, Vec::new(), None).map(Some);
            }
            let elem = self.union_of(types);
            return self.library_call_as(func, c.span, &format!("__{what}As"), unknown, Vec::new(), elem).map(Some);
        }
        if !self.plain_keys(ty) {
            return self.err(x.span(), format!("`Object.{what}` needs an object whose fields are all known here yet"));
        }
        func.scopes.push(HashMap::new());
        let of = format!("%r{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &of, ty);
        let elem = self.union_of(fields.iter().map(|f| f.1).collect());
        let mut hint = if what == "keys" { Ty::Str } else { elem };
        if what == "entries" {
            let of = |i: usize, ty| Member { name: i.to_string(), ty, literals: Vec::new(), strings: Vec::new(), given: false };
            hint = self.tuple_shape(c.span, vec![of(0, Ty::Str), of(1, elem)])?;
        }
        let elems = fields.iter().map(|(name, _)| {
            let value = dot(ident(&of, c.span), name, c.span);
            Some(arg(match what {
                "values" => value,
                "keys" => text(name, c.span),
                _ => ast::Expr::Array(ast::ArrayLit { span: c.span, elems: vec![Some(arg(text(name, c.span))), Some(arg(value))] }),
            }))
        });
        let all = ast::Expr::Array(ast::ArrayLit { span: c.span, elems: elems.collect() });
        let hint = self.array(hint);
        let r = self.expr_hint(func, &all, Some(hint));
        func.scopes.pop();
        r.map(Some)
    }

    /// Whether `Object.assign(o, ...)` stores in an `any` or a record of them.
    fn takes_any_field(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<bool> {
        let Some(to) = c.args.first().filter(|a| a.spread.is_none() && !self.in_javascript && !matches!(strip(&a.expr), ast::Expr::Object(_))) else { return Ok(false) };
        let ty = self.type_aside(func, &to.expr)?;
        Ok(self.is_unknown(ty) || self.record_value(ty).is_some_and(|v| self.is_unknown(v)))
    }

    /// `Object.assign(to, ...)` where `to` is no record; `None` if it is one.
    fn assign_fields(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        let Some((to, from)) = c.args.split_first() else { return Ok(None) };
        let javascript = self.loose_arrays(func);
        if let (false, ast::Expr::Object(o)) = (javascript, strip(&to.expr)) {
            // A new object: `{ ...o, ...from }`.
            let mut types = Vec::new();
            for f in from {
                types.push(self.aside(func, &f.expr)?.0);
            }
            // One that is missing is passed over.
            let fits = |t: Ty| match t {
                Ty::Union(u) if !self.is_unknown(t) => self.members(u).into_iter().all(|t| matches!(t, Ty::Undef | Ty::Null) || matches!(t, Ty::Obj(_)) && self.record_value(t).is_none()),
                t => matches!(t, Ty::Obj(_)) && self.record_value(t).is_none(),
            };
            if types.is_empty() || !types.iter().all(|t| fits(*t)) {
                // Records of anything next to other objects: a record of all.
                let all = types.iter().copied().find(|t| self.record_value(*t).is_some_and(|v| self.is_unknown(v)));
                if let (Some(all), false) = (all.filter(|all| types.iter().any(|t| t != all && !self.is_unknown(*t))), func.name.starts_with("__")) {
                    let unknown = self.unknown();
                    let got = self.expr_hint(func, &to.expr, Some(all))?;
                    self.coerce(func, c.span, unknown, got)?;
                    let list = ast::Expr::Array(ast::ArrayLit { span: c.span, elems: from.iter().cloned().map(Some).collect() });
                    self.library_call(func, c.span, "__assignAny", unknown, vec![arg(list)], None)?;
                    self.take(func, all);
                    return Ok(Some(all));
                }
                return Ok(None);
            }
            let mut o = o.clone();
            o.props.extend(from.iter().map(|f| ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: c.span, expr: f.expr.clone() })));
            return self.expr(func, &ast::Expr::Object(o)).map(Some);
        }
        let ty = self.aside(func, &to.expr)?.0;
        if let (Ty::Fn(_), false) = (ty, javascript) {
            // A function with those fields.
            let own = ast::KeyValueProp { key: ast::PropName::Ident(ast::IdentName::new(super::objects::CALL.into(), c.span)), value: to.expr.clone() };
            let mut props = vec![ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(own)))];
            for f in from {
                match strip(&f.expr) {
                    // What a getter gives now is the value.
                    ast::Expr::Object(o) if !o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::Method(m) if super::objects::prop_name(&m.key).is_some_and(|n| n.starts_with("get.") || n.starts_with("set."))))) => {
                        props.extend(o.props.iter().cloned());
                    }
                    e => props.push(ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: c.span, expr: Box::new(e.clone()) })),
                }
            }
            return self.expr(func, &ast::Expr::Object(ast::ObjectLit { span: c.span, props })).map(Some);
        }
        if javascript {
            // `...xs` gives objects of any type.
            let mut known = matches!(ty, Ty::Obj(_)) && from.iter().all(|f| f.spread.is_none());
            let all = if known { from } else { &[] };
            for f in all {
                let f = self.aside(func, &f.expr)?.0;
                known &= matches!(f, Ty::Obj(_)) && self.record_value(f).is_some() == self.record_value(ty).is_some();
            }
            if !known {
                let got = self.expr(func, &to.expr)?;
                let unknown = self.unknown();
                self.coerce(func, c.span, unknown, got)?;
                let all = ast::Expr::Array(ast::ArrayLit { span: c.span, elems: from.iter().cloned().map(Some).collect() });
                return self.library_call(func, c.span, "__assignAny", unknown, vec![arg(all)], None).map(Some);
            }
        }
        // Anything can be copied to an `any`, and to a record of them.
        let any = self.is_unknown(ty) || self.record_value(ty).is_some_and(|v| self.is_unknown(v));
        if any && !javascript && !func.name.starts_with("__") {
            let mut given = self.is_unknown(ty);
            for f in from {
                given |= f.spread.is_some() || self.type_aside(func, &f.expr)? != ty;
            }
            if given {
                let got = self.expr(func, &to.expr)?;
                let unknown = self.unknown();
                self.coerce(func, c.span, unknown, got)?;
                let all = ast::Expr::Array(ast::ArrayLit { span: c.span, elems: from.iter().cloned().map(Some).collect() });
                self.library_call(func, c.span, "__assignAny", unknown, vec![arg(all)], None)?;
                self.take(func, ty);
                return Ok(Some(ty));
            }
        }
        let Ty::Obj(id) = ty else { return Ok(None) };
        if self.record_value(ty).is_some() {
            return Ok(None);
        }
        self.expr(func, &to.expr)?;
        func.scopes.push(HashMap::new());
        self.bind_local(func, "%to", ty);
        for f in from {
            // The fields it can have, one by one.
            let mut values = Vec::new();
            let mut open = false;
            match strip(&f.expr) {
                ast::Expr::Object(o) if o.props.iter().all(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(_) | ast::Prop::Shorthand(_)))) => {
                    for p in &o.props {
                        let ast::PropOrSpread::Prop(p) = p else { unreachable!() };
                        match &**p {
                            ast::Prop::KeyValue(kv) => {
                                let Some(name) = super::objects::prop_name(&kv.key) else { return self.err(f.span(), "a computed key is not supported here yet") };
                                values.push((name, (*kv.value).clone(), 0));
                            }
                            ast::Prop::Shorthand(i) => values.push((i.sym.to_string(), ast::Expr::Ident(i.clone()), 0)),
                            _ => unreachable!(),
                        }
                    }
                }
                e => {
                    let mut ty = self.expr(func, e)?;
                    if ty.nullish() {
                        func.emit("drop");
                        continue;
                    }
                    if (self.is_unknown(ty) || self.record_value(ty).is_some()) && !self.in_javascript {
                        let unknown = self.unknown();
                        self.coerce(func, f.span(), unknown, ty)?;
                        ty = unknown;
                        // `Object.assign(new Game(), JSON.parse(s))`: the
                        // fields that the object has, as their types.
                        self.bind_local(func, "%from", ty);
                        func.emit("block");
                        self.expr(func, &ident("%from", c.span))?;
                        self.test_any(func, &[Ty::Null, Ty::Undef]);
                        func.emit("br_if 0");
                        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
                        let mut own = Vec::new();
                        for (i, (name, t)) in self.classes[id].fields.clone().into_iter().enumerate() {
                            if self.private_field(id, &name) || (name == super::grown::MORE && !self.in_javascript) {
                                continue;
                            }
                            let of = format!("%field{i}");
                            env.insert(of.clone(), if t == Ty::Int { Ty::Num } else { t });
                            let read = dot(ident("%from", c.span), &name, c.span);
                            let value = ast::TsAsExpr { span: c.span, expr: Box::new(read.clone()), type_ann: Box::new(super::library::type_named(&of, c.span)) };
                            let left = ast::MemberProp::Ident(ast::IdentName::new(name.as_str().into(), c.span));
                            let left = ast::MemberExpr { span: c.span, obj: Box::new(ident("%to", c.span)), prop: left };
                            let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(left));
                            let set = ast::AssignExpr { span: c.span, op: ast::AssignOp::Assign, left, right: Box::new(ast::Expr::TsAs(value)) };
                            let there = ast::BinExpr { span: c.span, op: ast::BinaryOp::NotEqEq, left: Box::new(read), right: Box::new(ident("undefined", c.span)) };
                            own.push(ast::Expr::Bin(ast::BinExpr { span: c.span, op: ast::BinaryOp::LogicalAnd, left: Box::new(ast::Expr::Bin(there)), right: Box::new(ast::Expr::Assign(set)) }));
                        }
                        self.type_env.borrow_mut().push(env);
                        let r = own.iter().try_for_each(|e| self.effect(func, e));
                        self.type_env.borrow_mut().pop();
                        r?;
                        func.emit("end");
                        continue;
                    }
                    if let Ty::Union(u) = ty {
                        // One that may not be there: nothing is copied then.
                        let there: Vec<Ty> = self.members(u).into_iter().filter(|m| !m.nullish()).collect();
                        if let ([one @ Ty::Obj(_)], false) = (&there[..], self.is_unknown(ty)) {
                            self.bind_local(func, "%maybe", ty);
                            func.emit("block");
                            self.expr(func, &ident("%maybe", c.span))?;
                            self.test_any(func, &[*one]);
                            func.emit("i32.eqz\nbr_if 0");
                            self.expr(func, &ident("%maybe", c.span))?;
                            self.from_union(func, *one);
                            (ty, open) = (*one, true);
                        }
                    }
                    let Ty::Obj(s) = ty else { return self.err(f.span(), format!("`Object.assign` from {} is not supported yet", self.tn(ty))) };
                    self.bind_local(func, "%from", ty);
                    for (name, t) in self.named(s).cloned().collect::<Vec<_>>() {
                        let maybe = self.takes_undefined(t);
                        // An `undefined` that it was given is copied, where
                        // there can be one.
                        let given = maybe && !self.in_javascript && matches!(t, Ty::Union(_)) && self.field(id, &name).is_some_and(|(_, to)| self.takes_undefined(to) && self.assignable(to, t));
                        let how = if !given { maybe as u8 } else if self.can_lack(s, &name, t) { 2 } else { 0 };
                        values.push((name.clone(), dot(ident("%from", c.span), &name, c.span), how));
                    }
                }
            }
            for (name, value, maybe) in values {
                if self.field(id, &name).is_none() {
                    if let Ok(t) = self.type_aside(func, &value) {
                        self.add_assigned(func, id, &name, t);
                    }
                    return self.err(f.span(), format!("`{}` has no field `{name}`", self.classes[id].shown));
                }
                let left = ast::MemberProp::Ident(ast::IdentName::new(name.as_str().into(), c.span));
                let left = ast::MemberExpr { span: c.span, obj: Box::new(ident("%to", c.span)), prop: left };
                let set = ast::AssignExpr {
                    span: value.span(),
                    op: ast::AssignOp::Assign,
                    left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(left)),
                    right: Box::new(value.clone()),
                };
                let mut set = ast::Expr::Assign(set);
                if maybe == 2 {
                    self.expr(func, &value)?;
                    func.emit("global.get $undef\nref.eq\ni32.eqz\nif");
                    self.effect(func, &set)?;
                    func.emit("end");
                    continue;
                }
                if maybe == 1 {
                    // A field that is not there is not copied.
                    let there = ast::BinExpr { span: c.span, op: ast::BinaryOp::NotEqEq, left: Box::new(value), right: Box::new(ident("undefined", c.span)) };
                    set = ast::Expr::Bin(ast::BinExpr { span: c.span, op: ast::BinaryOp::LogicalAnd, left: Box::new(ast::Expr::Bin(there)), right: Box::new(set) });
                }
                self.effect(func, &set)?;
            }
            if open {
                func.emit("end");
            }
        }
        self.expr(func, &ident("%to", c.span))?;
        func.scopes.pop();
        Ok(Some(ty))
    }

    /// Whether every value of type `ty` has the same keys in the same order.
    fn plain_keys(&self, ty: Ty) -> bool {
        let Ty::Obj(c) = ty else { return false };
        let index = |n: &str| n.starts_with(|c: char| c.is_ascii_digit());
        !self.is_list(ty)
            && self.list_of(ty).is_none()
            && !self.open(c)
            && self.leaf(c)
            && (self.in_javascript || !self.may_have_extras(c))
            && !self.named(c).any(|f| self.takes_undefined(f.1) || index(&f.0) || self.begun(c, &f.0))
    }

    /// `__rest(o, "a", "b")`: `o` without those fields, for `...rest` in a
    /// pattern (`desugar.rs`).
    pub(super) fn object_rest(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let ty = self.expr(func, &c.args[0].expr)?;
        if self.record_value(ty).is_some() {
            let names = c.args[1..].iter().map(|a| arg(as_text((*a.expr).clone(), c.span)));
            return self.accessor(func, c.span, ty, "__without", names.collect());
        }
        if self.is_unknown(ty) || (self.loose_arrays(func) && matches!(ty, Ty::Union(_) | Ty::Fn(_))) {
            let names = c.args[1..].iter().map(|a| arg(as_text((*a.expr).clone(), c.span))).collect();
            return self.library_call(func, c.span, "__restOf", ty, names, None);
        }
        if let Ty::Union(u) = ty {
            // `const { id, ...rest } = shape`, a union of objects.
            let all = self.members(u);
            if all.iter().all(|t| matches!(t, Ty::Obj(_))) {
                return self.each_member(func, c.span, ty, all, |this, func, one, _| {
                    let mut c = c.clone();
                    c.args[0] = arg(one);
                    this.object_rest(func, &c)
                });
            }
        }
        let Ty::Obj(id) = ty else { return self.err(c.span, format!("the rest of {} is not supported yet", self.tn(ty))) };
        let taken: Vec<String> = c.args[1..]
            .iter()
            .filter_map(|a| if let ast::Expr::Lit(ast::Lit::Str(s)) = &*a.expr { Some(s.value.to_string_lossy().into_owned()) } else { None })
            .collect();
        if taken.len() + 1 != c.args.len() {
            // One rest for each field that the key can name.
            let fields: Vec<String> = self.named(id).map(|f| f.0.clone()).filter(|n| !self.private_field(id, n) && !taken.contains(n)).collect();
            let at = c.args.iter().skip(1).position(|a| !a.expr.is_lit()).map(|i| i + 1);
            if let (Some(at), true) = (at.filter(|at| c.args[*at].expr.is_ident()), !self.in_javascript && fields.len() <= 16) {
                return self.with_value(func, c.span, ty, |this, func, x| {
                    let call = |key: Option<&str>| {
                        let mut c = c.clone();
                        *c.args[0].expr = x.clone();
                        match key {
                            Some(k) => *c.args[at].expr = text(k, c.span),
                            None => drop(c.args.remove(at)),
                        }
                        ast::Expr::Call(c)
                    };
                    let e = fields.iter().rev().fold(call(None), |alt, name| {
                        let test = ast::Expr::Bin(ast::BinExpr { span: c.span, op: ast::BinaryOp::EqEqEq, left: c.args[at].expr.clone(), right: Box::new(text(name, c.span)) });
                        ast::Expr::Cond(ast::CondExpr { span: c.span, test: Box::new(test), cons: Box::new(call(Some(name))), alt: Box::new(alt) })
                    });
                    this.expr(func, &e)
                });
            }
            return self.err(c.span, "the rest of an object without a key that is computed is not supported yet");
        }
        func.scopes.push(HashMap::new());
        let of = format!("%r{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &of, ty);
        let rest = |me: &Self, id: usize, from: ast::Expr| {
            let there = |n: &str| !taken.iter().any(|t| t == n) && !(me.private_field(id, n) && !me.in_javascript);
            // What a getter gives is the value of a field of the rest.
            let names = me.named(id).filter_map(|(n, _)| match (n.strip_prefix("get."), n.strip_prefix("set."), me.in_javascript) {
                (Some(of), _, false) => Some(of),
                (_, Some(_), false) => None,
                _ => Some(n.as_str()),
            });
            let props = names.filter(|n| there(n)).map(|name| {
                let key = ast::PropName::Str(ast::Str { span: c.span, value: name.into(), raw: None });
                let value = Box::new(dot(from.clone(), name, c.span));
                ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value })))
            });
            ast::Expr::Object(ast::ObjectLit { span: c.span, props: props.collect() })
        };
        // `ok: true` of a member of a union stays one.
        let hint = if self.in_javascript || self.classes[id].object.is_none() || self.classes[id].literals.values().all(|l| l.is_empty()) {
            None
        } else {
            let mut members = self.members_of(id, c.span)?;
            members.retain(|m| !taken.contains(&m.name));
            if members.iter().all(|m| m.literals.is_empty()) { None } else { Some(self.shape(c.span, members)?) }
        };
        let before = std::mem::replace(&mut self.moving, true);
        let base = self.aside_hint(func, &rest(self, id, ident(&of, c.span)), hint);
        self.moving = before;
        // One of a type with more fields has them in the rest.
        let wider = if self.in_javascript || func.name.starts_with("__") { Vec::new() } else { self.wider(id) };
        let (to, mut code) = match base {
            Ok(b) => b,
            Err(e) => {
                func.scopes.pop();
                return Err(e);
            }
        };
        // What the object may not have, the rest may not have either.
        let missing = |me: &Self, from: usize, to: Ty| {
            let Ty::Obj(to) = to else { return };
            for (name, _) in me.named(from).filter(|(n, t)| me.takes_undefined(*t) && !me.always_there(from, n)) {
                if me.field(to, name).is_some() {
                    me.may_be_left_out(to, name);
                }
            }
        };
        missing(self, id, to);
        if let (Ty::Obj(new), false) = (to, self.in_javascript) {
            if let Some((idx, table)) = self.keep_extras(id, new)? {
                let before = std::mem::replace(&mut func.code, code);
                let made = func.temp(to);
                func.emit(&format!("local.set {made}\nlocal.get {made}"));
                if self.open(new) {
                    func.emit(&format!("ref.cast (ref ${})", self.cname(new)));
                }
                let from = func.binding(&of).expect("bound above").0;
                let own = self.spread_extras(func, new, (id, &from), None)?;
                func.emit(&format!("local.get {own}"));
                self.coerce(func, c.span, self.field(new, super::grown::MORE).expect("kept").1, table)?;
                func.emit(&format!("struct.set ${} {idx}\nlocal.get {made}", self.cname(new)));
                code = std::mem::replace(&mut func.code, before);
            }
        }
        let x = func.binding(&of).expect("bound above").0;
        for k in wider.into_iter().rev() {
            let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
            env.insert("%kind".into(), Ty::Obj(k));
            self.type_env.borrow_mut().push(env);
            let from = ast::Expr::TsAs(ast::TsAsExpr { span: c.span, expr: Box::new(ident(&of, c.span)), type_ann: Box::new(super::library::type_named("%kind", c.span)) });
            let from = ast::Expr::Paren(ast::ParenExpr { span: c.span, expr: Box::new(from) });
            let before = std::mem::replace(&mut self.moving, true);
            let r = self.aside_hint(func, &rest(self, k, from), None);
            self.moving = before;
            self.type_env.borrow_mut().pop();
            let (got, arm) = r?;
            missing(self, k, got);
            missing(self, k, to);
            let before = std::mem::replace(&mut func.code, arm);
            self.coerce(func, c.span, to, got)?;
            let arm = std::mem::replace(&mut func.code, before);
            code = format!("local.get {x}\nref.test (ref ${})\nif (result {})\n{arm}\nelse\n{code}\nend\n", self.cname(k), self.wt(to));
        }
        func.scopes.pop();
        func.code.push_str(&code);
        Ok(to)
    }

    /// `Record<K, V>`, `Partial<T>`, `Required<T>`, `Pick<T, K>`,
    /// `Omit<T, K>` and `NonNullable<T>` (`makes_type`).
    /// The fields of class `c`, also while the classes are being declared:
    /// `constructor(from: Partial<C>)`.
    fn class_fields(&self, c: usize) -> R<Vec<(String, Ty)>> {
        let class = &self.classes[c];
        if !class.fields.is_empty() {
            return Ok(class.fields.clone());
        }
        let mut all = class.parent.map_or(Ok(Vec::new()), |p| self.class_fields(p))?;
        self.type_env.borrow_mut().push(class.env.clone());
        let own = class.decl.body.iter().filter_map(|m| if let ast::ClassMember::ClassProp(p) = m { Some(p) } else { None });
        let own: R<Vec<(String, Ty)>> = own
            .filter_map(|p| if let ast::PropName::Ident(k) = &p.key { Some((p, k.sym.to_string())) } else { None })
            .map(|(p, name)| {
                let ty = match &p.type_ann {
                    Some(t) => self.ty(&t.type_ann)?,
                    None => match self.named_guess(&format!("{}.{name}", class.name)) {
                        Some(ty) => ty,
                        // Known in a later compile.
                        None => p.value.as_deref().and_then(super::desugar::shown_type).map_or(Ok(Ty::Undef), |t| self.ty(&t))?,
                    },
                };
                Ok((name, if p.is_optional { self.optional(ty) } else { ty }))
            })
            .collect();
        self.type_env.borrow_mut().pop();
        all.extend(own?);
        Ok(all)
    }

    /// The fields of `c`, a class or an object type.
    pub(super) fn members_of(&self, c: usize, span: Span) -> R<Vec<Member>> {
        if self.classes[c].object.is_some() {
            return self.object_members(c, span);
        }
        let field = |(name, ty): (String, Ty)| Member { name, ty: if ty == Ty::Int { Ty::Num } else { ty }, literals: Vec::new(), strings: Vec::new(), given: false };
        Ok(self.class_fields(c)?.into_iter().filter(|f| !self.private_field(c, &f.0)).map(field).collect())
    }

    /// The classes of union `u`, if it has only objects with fields, and maybe
    /// `null` and `undefined`.
    fn objects_in(&self, u: usize) -> Option<Vec<usize>> {
        let all = self.members(u).into_iter().filter(|m| !m.nullish());
        let all: Option<Vec<usize>> = all.map(|m| if let Ty::Obj(c) = m { Some(c).filter(|_| self.record_value(m).is_none()) } else { None }).collect();
        all.filter(|a| !a.is_empty())
    }

    /// The fields of the objects of a union in one type: those that not all of
    /// them have can be left out. In TypeScript, `Omit<A | B, K>` has only the
    /// fields that `A` and `B` share, but the object there keeps the others,
    /// and `Omit<Extract<E, { type: K }>, "type">` is one of them once `K` is
    /// known.
    fn members_of_all(&self, all: &[usize], span: Span) -> R<Vec<Member>> {
        let mut out: Vec<(Member, usize)> = Vec::new();
        for c in all {
            for m in self.members_of(*c, span)? {
                match out.iter_mut().find(|(o, _)| o.name == m.name) {
                    Some((o, n)) => {
                        if o.ty != m.ty {
                            o.ty = self.union_of(vec![o.ty, m.ty]);
                        }
                        let both = !o.literals.is_empty() && !m.literals.is_empty();
                        let more: Vec<_> = m.literals.into_iter().filter(|l| !o.literals.contains(l)).collect();
                        o.literals.extend(more);
                        if !both {
                            o.literals.clear();
                        }
                        o.strings.retain(|s| m.strings.contains(s));
                        o.given &= m.given;
                        *n += 1;
                    }
                    None => out.push((m, 1)),
                }
            }
        }
        let part = |(mut m, n): (Member, usize)| {
            if n < all.len() {
                (m.ty, m.literals, m.given) = (self.optional(m.ty), Vec::new(), false);
            }
            m
        };
        Ok(out.into_iter().map(part).collect())
    }

    pub(super) fn made_type(&self, span: Span, name: &str, args: &[Box<ast::TsType>]) -> R<Ty> {
        let fields = |t: &ast::TsType| match self.ty(t)? {
            Ty::Obj(c) if self.record_value(Ty::Obj(c)).is_none() => self.members_of(c, span),
            Ty::Union(u) if !self.in_javascript && self.objects_in(u).is_some() => self.members_of_all(&self.objects_in(u).unwrap_or_default(), span),
            t => self.err(span, format!("`{name}` of {} is not supported yet", self.tn(t))),
        };
        match (name, args) {
            // `Record<never, never>` is `{}`.
            ("Record", [k, _]) if super::type_maps::is_never(k) => self.shape(span, Vec::new()),
            // What a list goes into as well.
            ("Record", [k, v]) if self.spec.any_records && any_record(k, v) && !(self.at)(span).starts_with("library.ts") => Ok(self.unknown()),
            ("Record", [_, v]) => self.record(span, self.ty(v)?),
            ("NonNullable", [t]) => Ok(self.non_nullish(self.ty(t)?)),
            ("Partial" | "Required", [t]) => {
                // A read of a record gives `undefined` where there is nothing.
                let of = self.ty(t)?;
                if let Some(v) = self.record_value(of) {
                    self.partial[0].set(true);
                    let wide = name == "Partial" && self.spec.partial_records && !self.takes_undefined(v);
                    return if wide { self.record(span, self.optional(v)) } else { Ok(of) };
                }
                let mut all = fields(t)?;
                for m in &mut all {
                    if name == "Partial" {
                        (m.ty, m.literals, m.given) = (self.optional(m.ty), Vec::new(), false);
                    } else {
                        m.ty = self.non_nullish_undefined(m.ty);
                    }
                }
                if matches!(of, Ty::Obj(c) if self.is_tuple(c)) {
                    if name == "Partial" {
                        all.iter_mut().for_each(|m| m.literals = vec![super::objects::LEFT_OUT.into()]);
                    }
                    return self.tuple_shape(span, all);
                }
                self.shape(span, all)
            }
            ("Pick" | "Omit", [t, k]) => {
                let of = self.ty(t)?;
                if self.record_value(of).is_some() {
                    return Ok(of);
                }
                let names = self.literals(k, 0);
                let mut all = fields(t)?;
                // `K` is a type parameter, or it is `K[number]` for one that is
                // a list: which fields there are is only known when it runs.
                if names.is_empty() && !super::type_maps::is_never(k) && self.ty(k)? == Ty::Str {
                    for m in &mut all {
                        (m.ty, m.literals, m.given) = (self.optional(m.ty), Vec::new(), false);
                    }
                    return self.shape(span, all);
                }
                all.retain(|m| names.contains(&format!("s{}", m.name)) == (name == "Pick"));
                self.shape(span, all)
            }
            _ => unreachable!(),
        }
    }

    pub(super) fn makes_type(name: &str, args: usize) -> bool {
        matches!((name, args), ("Record" | "Pick" | "Omit", 2) | ("Partial" | "Required" | "NonNullable", 1))
    }

    /// `T["a"]`, `T[K]` and `T[number]`.
    pub(super) fn indexed_type(&self, t: &ast::TsIndexedAccessType) -> R<Ty> {
        let of = self.ty(&t.obj_type)?;
        // `T[typeof k]`, where `T` is `object`.
        if !self.in_javascript && (of == Ty::Any || self.is_unknown(of)) {
            return Ok(self.unknown());
        }
        // `Rest[0]`, where `Rest` is `never`
        if !self.in_javascript && of == Ty::Void {
            return Ok(Ty::Void);
        }
        if let Ty::Arr(k) = of {
            return Ok(self.elem(k));
        }
        if let Some(v) = self.record_value(of) {
            return Ok(v);
        }
        let names = self.literals(&t.index_type, 0);
        if let (Ty::Union(u), false) = (of, names.is_empty()) {
            // What any of them has there.
            let mut picked = Vec::new();
            for m in self.members(u) {
                let Ty::Obj(c) = m else { return self.err(t.span, "this type is not supported yet") };
                let fields = self.members_of(c, t.span)?;
                picked.extend(fields.iter().filter(|m| names.iter().any(|n| n[1..] == *m.name)).map(|m| m.ty));
            }
            if !picked.is_empty() {
                return Ok(self.union_of(picked));
            }
        }
        let Ty::Obj(c) = of else { return self.err(t.span, "this type is not supported yet") };
        let fields = self.members_of(c, t.span)?;
        let mut picked: Vec<Ty> = fields.iter().filter(|m| names.is_empty() || names.iter().any(|n| n[1..] == *m.name)).map(|m| m.ty).collect();
        // What a getter gives.
        let gives = |n: &String| match self.in_javascript {
            true => self.classes[c].methods.get(&format!("get.{}", &n[1..])).map(|m| m.0.ret),
            false => self.type_of_method(c, &format!("get.{}", &n[1..])),
        };
        picked.extend(names.iter().filter_map(gives));
        // A method of a class.
        picked.extend(names.iter().filter_map(|n| self.type_of_method(c, &n[1..])));
        if picked.is_empty() {
            return self.err(t.span, format!("`{}` has no such field", self.classes[c].shown));
        }
        // `never` adds nothing: `{ [K in keyof T]: T[K] extends V ? K : never }[keyof T]`.
        if picked.iter().any(|t| *t != Ty::Void) {
            picked.retain(|t| *t != Ty::Void);
        }
        Ok(self.union_of(picked))
    }

    /// Whether `m` reads a field by a name that is not known here.
    pub(super) fn dynamic_key(m: &ast::MemberExpr) -> bool {
        matches!(m.prop, ast::MemberProp::Computed(_)) && field_name(&m.prop).is_none()
    }
}

/// Whether `Record<k, v>` is a `Record<string, any>`.
fn any_record(k: &ast::TsType, v: &ast::TsType) -> bool {
    let is = |t: &ast::TsType, kind| matches!(super::strip_ts(t), ast::TsType::TsKeywordType(k) if k.kind == kind);
    is(k, ast::TsKeywordTypeKind::TsStringKeyword) && is(v, ast::TsKeywordTypeKind::TsAnyKeyword)
}
