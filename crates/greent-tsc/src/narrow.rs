//! Narrowing: what tests and assignments show of variables and fields whose
//! type is a union, as the program flows. A field is known by its path from a
//! variable or `this` (`p.next.name`); as in TypeScript, a call changes
//! nothing. A read converts the union to the narrower type, which traps if a
//! call did change it. Tests read what is there (`expr_raw`).

use std::collections::HashSet;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::nested::{direct, heads, Heads, Vars};
use super::{strip, unions::{literal_test, typeof_test}, Compiler, Func, Label, R, Ty};

pub(super) type State = Vec<(String, Ty)>;

/// The variables and the names of the fields that code assigns.
#[derive(Default)]
pub(super) struct Assigned {
    vars: HashSet<String>,
    fields: HashSet<String>,
    /// Whether elements can change: by a store, or by any call.
    elements: bool,
}

impl Assigned {
    fn target(&mut self, e: &ast::Expr) {
        match strip(e) {
            ast::Expr::Ident(i) => _ = self.vars.insert(i.sym.to_string()),
            ast::Expr::Member(m) => self.member(m),
            _ => {}
        }
    }

    fn member(&mut self, m: &ast::MemberExpr) {
        if let ast::MemberProp::Ident(p) = &m.prop {
            self.fields.insert(p.sym.to_string());
        }
        self.elements |= m.prop.is_computed();
    }
}

impl Visit for Assigned {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.elements |= !keeps_elements(c);
        c.visit_children_with(self);
    }

    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => _ = self.vars.insert(i.sym.to_string()),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.member(m),
            _ => {}
        }
        a.visit_children_with(self);
    }

    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.target(&u.arg);
        u.visit_children_with(self);
    }

    // A `var` that is there already.
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let ast::Pat::Ident(b) = &d.name {
            self.vars.insert(b.id.sym.to_string());
        }
        d.visit_children_with(self);
    }
}

/// The variables that functions in what it visits assign, without those that
/// the functions declare themselves.
#[derive(Default)]
pub(super) struct AssignedInside {
    pub(super) vars: HashSet<String>,
    /// What the functions, blocks and loops around declare; empty outside of
    /// functions.
    own: Vec<HashSet<String>>,
}

impl AssignedInside {
    fn within(&mut self, own: HashSet<String>, n: &impl VisitWith<Self>) {
        self.own.push(own);
        n.visit_children_with(self);
        self.own.pop();
    }

    /// The same for what only counts in a function.
    fn block(&mut self, own: HashSet<String>, n: &impl VisitWith<Self>) {
        if self.own.is_empty() { n.visit_children_with(self) } else { self.within(own, n) }
    }

    fn assigned(&mut self, name: &str) {
        if !self.own.is_empty() && !self.own.iter().any(|o| o.contains(name)) {
            self.vars.insert(name.into());
        }
    }

    fn target(&mut self, e: &ast::Expr) {
        if let ast::Expr::Ident(i) = strip(e) {
            self.assigned(&i.sym);
        }
    }
}

/// The parameters and the `var`s of a function.
fn own_names<P: VisitWith<Heads>, B: VisitWith<Vars>>(params: &P, body: &B) -> HashSet<String> {
    let mut vars = Vars::default();
    body.visit_with(&mut vars);
    let mut own = heads(params);
    own.extend(vars.0 .0);
    own
}

impl Visit for AssignedInside {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        // The library's functions assign nothing of the program's.
        if !f.ident.sym.starts_with("__") {
            f.visit_children_with(self);
        }
    }

    fn visit_function(&mut self, f: &ast::Function) {
        self.within(own_names(&f.params, &f.body), f);
    }

    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        self.within(own_names(&a.params, &a.body), a);
    }

    fn visit_constructor(&mut self, c: &ast::Constructor) {
        self.within(own_names(&c.params, &c.body), c);
    }

    // The statements of a function, or of a block.
    fn visit_stmts(&mut self, s: &[ast::Stmt]) {
        let own = direct(s);
        if self.own.is_empty() {
            s.iter().for_each(|s| s.visit_with(self));
        } else {
            self.own.push(own);
            s.iter().for_each(|s| s.visit_with(self));
            self.own.pop();
        }
    }

    fn visit_for_stmt(&mut self, f: &ast::ForStmt) {
        let own = match &f.init {
            Some(ast::VarDeclOrExpr::VarDecl(v)) => v.decls.iter().flat_map(|d| heads(&d.name)).collect(),
            _ => HashSet::new(),
        };
        self.block(own, f);
    }

    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        self.block(head_names(&f.left), f);
    }

    fn visit_for_in_stmt(&mut self, f: &ast::ForInStmt) {
        self.block(head_names(&f.left), f);
    }

    fn visit_catch_clause(&mut self, c: &ast::CatchClause) {
        self.block(heads(&c.param), c);
    }

    fn visit_for_head(&mut self, h: &ast::ForHead) {
        if let ast::ForHead::Pat(p) = h {
            heads(p).iter().for_each(|n| self.assigned(n));
        }
        h.visit_children_with(self);
    }

    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => self.assigned(&i.id.sym),
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Paren(p)) => self.target(&p.expr),
            ast::AssignTarget::Pat(p) => heads(p).iter().for_each(|n| self.assigned(n)),
            _ => {}
        }
        a.visit_children_with(self);
    }

    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.target(&u.arg);
        u.visit_children_with(self);
    }
}

/// What the head of a `for` declares.
fn head_names(h: &ast::ForHead) -> HashSet<String> {
    match h {
        ast::ForHead::VarDecl(v) => v.decls.iter().flat_map(|d| heads(&d.name)).collect(),
        _ => HashSet::new(),
    }
}

impl Func {
    pub(super) fn narrowed(&self, key: &str) -> Option<Ty> {
        self.narrow.iter().find(|(k, _)| k == key).map(|(_, t)| *t)
    }

    pub(super) fn narrow_to(&mut self, all: State) {
        for (key, ty) in all {
            self.narrow.retain(|(k, _)| *k != key);
            self.narrow.push((key, ty));
        }
    }
}

/// After a key in `Func::never_true`: all numbers that it can be are 0.
const ZERO: &str = " zero";

/// After the key of a value of which a boolean can only be this one.
const TRUE: &str = ".%true";
const FALSE: &str = ".%false";

/// Before a key in `Spec::widened`: only what is after the loop does not know it.
const AFTER: &str = "%after ";

/// A loop whose body is being compiled: the place of its `Label::Break`, the
/// one that `Spec::widened` knows it by, and what is taken to hold at the
/// start of each pass.
pub(super) struct KeptLoop {
    at: usize,
    place: u32,
    kept: State,
}

impl<'a> Compiler<'a> {
    /// What holds after either of two ways of getting somewhere.
    pub(super) fn merged(&self, a: State, b: State) -> State {
        let find = |key: &str| b.iter().find(|(k, _)| k == key).map(|(_, t)| *t);
        a.into_iter().filter_map(|(k, t)| find(&k).map(|u| (k, self.union_of(vec![t, u])))).collect()
    }

    /// Forgets what `node` assigns, wherever in it.
    pub(super) fn forget_assigned<N: VisitWith<Assigned> + ?Sized>(&self, func: &mut Func, node: &N) {
        let mut all = std::mem::take(&mut func.narrow);
        self.forget_in(func, &mut all, node);
        func.narrow = all;
    }

    fn forget_in<N: VisitWith<Assigned> + ?Sized>(&self, func: &Func, all: &mut State, node: &N) {
        if all.is_empty() {
            return;
        }
        let mut a = Assigned::default();
        node.visit_with(&mut a);
        for v in &a.vars {
            if let Some((key, _)) = self.var_key(func, v) {
                forget(all, &key);
            }
        }
        for f in &a.fields {
            forget_field(all, f);
        }
        if a.elements {
            all.retain(|(k, _)| !k.contains(".["));
        }
    }

    /// After the right side of `a && b` or `a || b`: what it assigns has the
    /// types that it has now wherever it is known that the side did run.
    pub(super) fn note_right(&self, func: &mut Func, right: &ast::Expr) {
        let mut rest = func.narrow.clone();
        self.forget_in(func, &mut rest, right);
        let assigned: State = func.narrow.iter().filter(|(k, _)| !rest.iter().any(|(r, _)| r == k)).cloned().collect();
        let at = (right.span().lo.0, right.span().hi.0);
        if assigned.is_empty() {
            func.rights.remove(&at);
        } else {
            func.rights.insert(at, assigned);
        }
    }

    /// The key and declared type of a variable, `this`, or a field of one;
    /// of an assignment, those of what it assigns.
    pub(super) fn path(&self, func: &Func, e: &ast::Expr) -> Option<(String, Ty)> {
        self.path_after(func, &[], e)
    }

    /// `path` where `so_far` holds on top of what `func` knows.
    pub(super) fn path_after(&self, func: &Func, so_far: &[(String, Ty)], e: &ast::Expr) -> Option<(String, Ty)> {
        match strip(e) {
            ast::Expr::Ident(i) => self.var_key(func, &i.sym),
            ast::Expr::This(_) => Some(("$this".into(), Ty::Obj(func.this?))),
            ast::Expr::Member(m) => self.member_after(func, so_far, m),
            ast::Expr::TsNonNull(n) => self.path_after(func, so_far, &n.expr),
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => match &a.left {
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => self.var_key(func, &i.sym),
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => self.member_after(func, so_far, m),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn member_path(&self, func: &Func, m: &ast::MemberExpr) -> Option<(String, Ty)> {
        self.member_after(func, &[], m)
    }

    fn member_after(&self, func: &Func, so_far: &[(String, Ty)], m: &ast::MemberExpr) -> Option<(String, Ty)> {
        if let Some(by) = self.key_variable(func, &m.prop) {
            let (key, ty) = self.path_after(func, so_far, &m.obj)?;
            return Some((format!("{key}.[{by}]"), self.any_of(known(func, so_far, &key).unwrap_or(ty))?));
        }
        let name = super::objects::field_name(&m.prop)?;
        let (key, ty) = self.path_after(func, so_far, &m.obj)?;
        let c = match known(func, so_far, &key).unwrap_or(ty) {
            Ty::Obj(c) => c,
            // `xs[0].kind === "text"`, where the elements are objects of
            // several types.
            Ty::Arr(k) if !self.in_javascript && !func.name.starts_with("__") && k >= super::typed::STORES.len() && matches!(m.prop, ast::MemberProp::Computed(_)) && name.bytes().all(|b| b.is_ascii_digit()) => {
                let e = self.elem(k);
                let objects = matches!(e, Ty::Union(u) if self.members(u).iter().all(|m| matches!(m, Ty::Obj(_))));
                return objects.then(|| (format!("{key}.[{name}]"), e));
            }
            _ => return None,
        };
        match self.record_value(Ty::Obj(c)) {
            // `r.a` of a `Record<string, string | undefined>`.
            Some(v) if self.field(c, &name).is_none() && !self.in_javascript && !func.name.starts_with("__") => (matches!(v, Ty::Union(_)) && !self.is_unknown(v)).then(|| (format!("{key}.@{}", part(&name)), v)),
            _ => Some((format!("{key}.{}", part(&name)), self.field(c, &name)?.1)),
        }
    }

    /// The key of variable `k` in `o[k]`, if no other function assigns it.
    fn key_variable(&self, func: &Func, p: &ast::MemberProp) -> Option<String> {
        let ast::MemberProp::Computed(c) = p else { return None };
        let ast::Expr::Ident(k) = strip(&c.expr) else { return None };
        if self.in_javascript || func.name.starts_with("__") {
            return None;
        }
        let shared = if func.binding(&k.sym).is_none() { &self.assigned_inside } else { &func.assigned_inside };
        if shared.contains(&*k.sym) {
            return None;
        }
        self.var_key(func, &k.sym).filter(|(_, t)| matches!(t, Ty::Str | Ty::Num | Ty::Int)).map(|k| k.0)
    }

    /// The type of `o[k]` for an `o` of type `of`, if it is a union.
    fn any_of(&self, of: Ty) -> Option<Ty> {
        let ty = match of {
            Ty::Arr(k) => self.elem(k),
            Ty::Obj(c) => match self.record_value(of) {
                Some(v) => v,
                None if self.is_tuple(c) || self.classes[c].object.is_none() || self.named(c).next().is_none() => return None,
                None => self.union_of(self.named(c).map(|f| if f.1 == Ty::Int { Ty::Num } else { f.1 }).collect()),
            },
            _ => return None,
        };
        matches!(ty, Ty::Union(_)).then_some(ty)
    }

    /// `e` as the union it was declared with, whatever narrowed it, and the
    /// type it is narrowed to.
    pub(super) fn expr_raw(&mut self, func: &mut Func, e: &ast::Expr) -> R<(Ty, Ty)> {
        let raw = matches!(strip(e), ast::Expr::Ident(_) | ast::Expr::Member(_));
        let now = if raw { self.path(func, e).and_then(|(k, _)| func.narrowed(&k)) } else { None };
        func.raw = now.is_some();
        let ty = self.expr(func, strip(e))?;
        Ok((ty, now.unwrap_or(ty)))
    }

    /// Whether variable `name` holds an element that can be missing, and no
    /// test has told more of it since.
    pub(super) fn is_perhaps(&self, func: &Func, name: &str) -> bool {
        let Some((key, ty)) = self.var_key(func, name).filter(|_| func.perhaps.contains(name)) else { return false };
        func.narrowed(&key).is_none_or(|t| t == ty || t == self.non_nullish_undefined(ty) || t == self.non_nullish(ty))
    }

    /// The type a read of the variable or field `key` (declared `ty`) gives
    /// here, converting the value on the stack if it is narrowed.
    pub(super) fn narrowed_read(&mut self, func: &mut Func, raw: bool, key: Option<&str>, ty: Ty) -> Ty {
        let (false, Ty::Union(_) | Ty::Obj(_), Some(key)) = (raw, ty, key) else { return ty };
        match func.narrowed(key) {
            // A group that took no part, or the like.
            Some(Ty::Str) if func.perhaps.iter().any(|n| self.var_key(func, n).is_some_and(|k| k.0 == key)) && self.lose_strings(func) => {
                let t = func.temp(ty);
                func.emit(&format!("local.tee {t}\nref.test (ref $S)\nif (result (ref null $S))\nlocal.get {t}\nref.cast (ref $S)\nelse\nref.null none\nend"));
                Ty::Str
            }
            Some(t) => {
                // An `unknown` can be a record where `t` is an object type, and
                // an array where it is an `Iterable<any>`.
                if self.is_unknown(ty) && (!matches!(t, Ty::Obj(c) if self.classes[c].object.is_none()) || !self.in_javascript && self.iteration(t).is_some_and(|i| !i.0)) {
                    self.take(func, t);
                } else {
                    self.from_union(func, t);
                }
                t
            }
            None => ty,
        }
    }

    /// What a variable holds after `a`, which stores a `got`: a `T` after
    /// `x = x as T`, though `got` is still what it was before.
    pub(super) fn cast_in_place(&self, func: &Func, a: &ast::AssignExpr, got: Ty) -> Ty {
        let (ast::Expr::TsAs(cast), false) = (strip(&a.right), self.in_javascript) else { return got };
        let (ast::Expr::Ident(to), ast::Expr::Ident(from)) = (&super::assign_target(a), strip(&cast.expr)) else { return got };
        if a.op != ast::AssignOp::Assign || to.sym != from.sym || self.var_key(func, &to.sym).is_none() {
            return got;
        }
        self.ty(&cast.type_ann).ok().filter(|t| matches!(t, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_)) && *t == self.non_nullish(got)).unwrap_or(got)
    }

    /// After a store of a `got`: a variable or field declared as a union is
    /// narrowed to it.
    pub(super) fn narrow_assigned(&self, func: &mut Func, target: &ast::Expr, got: Ty) {
        match strip(target) {
            ast::Expr::Ident(i) => {
                let Some((key, ty)) = self.var_key(func, &i.sym) else { return };
                forget(&mut func.narrow, &key);
                // A function that assigns it can run at any time.
                let global = func.binding(&i.sym).is_none();
                let shared = if global { &self.assigned_inside } else { &func.assigned_inside };
                if !shared.contains(&*i.sym) {
                    self.narrow_stored(func, key, ty, got);
                }
            }
            ast::Expr::Member(m) => {
                if let ast::MemberProp::Computed(_) = &m.prop {
                    forget_elements(func);
                    if let Some((key, ty)) = self.member_path(func, m).filter(|(k, _)| k.ends_with(']')) {
                        self.narrow_stored(func, key, ty, got);
                    }
                }
                if let ast::MemberProp::Ident(p) = &m.prop {
                    forget_field(&mut func.narrow, &p.sym);
                    if let Some((key, ty)) = self.member_path(func, m) {
                        self.narrow_stored(func, key, ty, got);
                    }
                }
            }
            _ => {}
        }
    }

    /// Before a loop of TypeScript with its body at `place`: of `entry`, what
    /// held before it, what the body assigns is taken to hold at the start of
    /// each pass, unless an earlier compile found otherwise.
    pub(super) fn keep_narrow(&self, func: &mut Func, place: u32, entry: State) -> State {
        if self.in_javascript {
            return Vec::new();
        }
        let wide = |k: &String| self.spec.widened.contains(&(func.name.clone(), place, k.clone()));
        let kept: State = entry.into_iter().filter(|(k, _)| !k.contains(['[', '%', WAS]) && func.narrowed(k).is_none() && !wide(k)).collect();
        func.narrow_to(kept.clone());
        kept
    }

    /// The body of such a loop.
    pub(super) fn kept_body(&mut self, func: &mut Func, place: u32, kept: &State, body: &ast::Stmt) -> R<()> {
        let at = func.labels.iter().rposition(|l| *l == Label::Break).expect("in a loop");
        // One that did not compile may have left its own.
        func.kept_loops.retain(|l| l.at < at);
        func.kept_loops.push(KeptLoop { at, place, kept: kept.clone() });
        let r = self.stmt(func, body);
        func.kept_loops.pop();
        if r.is_err() {
            // The types that were taken for granted may be why.
            self.spec.widened.extend(kept.iter().map(|(k, _)| (func.name.clone(), place, k.clone())));
        }
        r
    }

    /// Whether variable `key`, taken to be a `t`, is one now.
    fn still(&self, func: &Func, key: &str, t: Ty) -> bool {
        // A pass can end with less: `f = { kind: "call", f, x }`, where `f`
        // was any kind of node.
        let less = |now: Ty| match (t, now) {
            (Ty::Union(all), Ty::Union(now)) => self.members(now).iter().all(|m| self.members(all).contains(m)),
            (Ty::Union(all), now) => self.members(all).contains(&now),
            _ => false,
        };
        func.narrowed(key).is_some_and(|now| now == t || less(now))
    }

    /// After a pass: what does not hold any more is not kept by the next
    /// compile.
    pub(super) fn check_kept(&mut self, func: &Func, place: u32, kept: &State) {
        for (k, t) in kept {
            if !self.still(func, k, *t) {
                self.spec.widened.insert((func.name.clone(), place, k.clone()));
            }
        }
    }

    /// The same where the next pass, or what is after the loop, begins at a
    /// `break` or `continue`.
    pub(super) fn check_jump(&mut self, func: &Func, to: &Label) {
        let Some(last) = func.kept_loops.last() else { return };
        match to {
            Label::Continue => self.check_kept(func, last.place, &last.kept),
            // Not the one of a `switch` in the loop: that does not leave it.
            Label::Break if func.labels.iter().rposition(|l| *l == Label::Break) == Some(last.at) => {
                let after: State = last.kept.iter().filter(|(k, t)| !self.still(func, k, *t)).cloned().collect();
                self.spec.widened.extend(after.into_iter().map(|(k, _)| (func.name.clone(), last.place, format!("{AFTER}{k}"))));
            }
            Label::ContinueTo(_) => {
                for l in &func.kept_loops {
                    self.check_kept(func, l.place, &l.kept);
                }
            }
            // Nothing that is assigned in a statement with a label is known
            // after it.
            _ => {}
        }
    }

    /// Of `state`, what still holds after the loop at `place`, however it ended.
    pub(super) fn after_breaks(&self, func: &Func, place: u32, state: &mut State) {
        state.retain(|(k, _)| !self.spec.widened.contains(&(func.name.clone(), place, format!("{AFTER}{k}"))));
    }

    pub(super) fn narrow_stored(&self, func: &mut Func, key: String, ty: Ty, got: Ty) {
        // `result = run()` of a `run` that gives nothing.
        let got = if got == Ty::Void && ty != Ty::Void { Ty::Undef } else { got };
        let got = if got == Ty::Int { Ty::Num } else { got };
        // What an `any` is, only the declared type says. In the last way, many
        // things are `unknown` that TypeScript knows more of.
        if !self.in_javascript && !self.erases() && self.is_unknown(got) && !self.is_unknown(ty) {
            return;
        }
        // An `any` stays one where its members could not be used otherwise,
        // e.g. those that the object's type does not have.
        let kept = self.is_unknown(ty)
            && match got {
                Ty::Num | Ty::Str | Ty::Bool => false,
                Ty::Arr(k) => !self.is_unknown(self.elem(k)),
                t => !self.record_value(t).is_some_and(|v| self.is_unknown(v)),
            };
        if matches!(ty, Ty::Union(_)) && ty != got && !got.nullish() && !kept {
            func.narrow_to(vec![(key, got)]);
        }
    }

    /// The key a variable's narrowing is kept under, and its declared type.
    pub(super) fn var_key(&self, func: &Func, name: &str) -> Option<(String, Ty)> {
        if let Some((wasm, ty, _)) = func.binding(name) {
            return Some((wasm, ty));
        }
        self.globals.get(name).map(|&ty| (format!("$g_{name}"), ty))
    }

    /// Forgets what is known of `o[k]` for a variable `k` that changes.
    pub(super) fn forget_by(&self, func: &mut Func, k: &str) {
        if func.narrow.is_empty() {
            return;
        }
        if let Some((key, _)) = self.var_key(func, k) {
            let by = format!(".[{key}]");
            func.narrow.retain(|(k, _)| !k.contains(&by));
        }
    }

    /// What of `func`'s narrowing holds in a closure made here that captures
    /// `cell`, the variable `name`, as `inner`: that of a variable that is
    /// not assigned later, nor in another function.
    pub(super) fn captured_narrowing(&self, func: &Func, name: &str, cell: &str, inner: &str) -> Option<(String, Ty)> {
        let key = (func.name.clone(), cell.to_string());
        let assigned = self.spec.assigned.contains(&key) && (self.spec.assigned_later.contains(&key) || func.assigned_inside.contains(name));
        func.narrowed(cell).filter(|_| !assigned).map(|t| (inner.to_string(), t))
    }

    /// The narrowings `test` proves when it is true (or, with `negate`,
    /// false): each variable's or field's key and narrower type.
    pub(super) fn narrowings(&self, func: &Func, test: &ast::Expr, negate: bool) -> Vec<(String, Ty)> {
        let mut all = Vec::new();
        for (key, ty) in self.narrow_more(func, test, negate, &[]) {
            all.retain(|(k, _)| *k != key);
            all.push((key, ty));
        }
        if !func.links.is_empty() {
            self.linked_narrowings(func, test, negate, &mut all);
        }
        all
    }

    /// `narrowings` where `so_far` holds on top of what `func` knows.
    pub(super) fn narrow_more(&self, func: &Func, test: &ast::Expr, negate: bool, so_far: &[(String, Ty)]) -> Vec<(String, Ty)> {
        use ast::BinaryOp as B;
        let both = |l: &ast::Expr, r: &ast::Expr| {
            let mut all = so_far.to_vec();
            all.extend(self.narrow_more(func, l, negate, &all));
            self.forget_in(func, &mut all, r);
            all.extend(func.rights.get(&(r.span().lo.0, r.span().hi.0)).into_iter().flatten().cloned());
            all.extend(self.narrow_more(func, r, negate, &all));
            all
        };
        match super::strip(test) {
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => self.narrow_more(func, &u.arg, !negate, so_far),
            ast::Expr::Bin(b) if b.op == B::LogicalAnd && !negate => both(&b.left, &b.right),
            ast::Expr::Bin(b) if b.op == B::LogicalOr && negate => both(&b.left, &b.right),
            // The left side decided, or the right one after it: what both say.
            ast::Expr::Bin(b) if matches!(b.op, B::LogicalAnd | B::LogicalOr) => {
                let left = self.narrow_more(func, &b.left, negate, so_far);
                let mut right = so_far.to_vec();
                right.extend(self.narrow_more(func, &b.left, !negate, so_far));
                self.forget_in(func, &mut right, &b.right);
                right.extend(self.narrow_more(func, &b.right, negate, &right));
                let last = |all: &[(String, Ty)], key: &str| all.iter().rev().find(|(k, _)| k == key).map(|(_, t)| *t);
                let mut out: Vec<(String, Ty)> = Vec::new();
                for (key, _) in &left {
                    if let (Some(l), Some(r), None) = (last(&left, key), last(&right, key), last(&out, key)) {
                        out.push((key.clone(), self.union_of(vec![l, r])));
                    }
                }
                out
            }
            t if unchained(t, negate, self.equals_there(func, t, negate, so_far)).is_some() => {
                // What holds of `x?.a` where it is not undefined holds of
                // `x.a`, and `x` is there.
                let (objects, plain) = unchained(t, negate, true).expect("just checked");
                let mut all = so_far.to_vec();
                for o in objects {
                    let there = not_null(o);
                    all.extend(self.narrow_more(func, &there, false, &all));
                }
                all.extend(self.narrow_more(func, &plain, negate, &all));
                all
            }
            t if self.with_field(func, t, negate, so_far).is_some() => {
                let mut all = so_far.to_vec();
                all.extend(self.with_field(func, t, negate, so_far));
                let more = self.narrow_more(func, t, negate, &all);
                all.extend(more);
                all
            }
            t if self.discriminated(func, t, negate, so_far).is_some() => {
                self.discriminated(func, t, negate, so_far).into_iter().collect()
            }
            // `x !== false`
            ast::Expr::Bin(b) if self.not_false(func, b, negate, so_far).is_some() => self.not_false(func, b, negate, so_far).into_iter().collect(),
            ast::Expr::Bin(b) if self.other_boolean(func, b, negate, so_far).is_some() => self.other_boolean(func, b, negate, so_far).into_iter().collect(),
            ast::Expr::Bin(b) => {
                // `typeof x === "name"`, `x === null` and `x instanceof C`.
                let (x, keep): (&ast::Expr, Box<dyn Fn(Ty) -> bool>) = if let Some((arg, name, neg)) = typeof_test(b) {
                    let want = neg == negate;
                    let me = self;
                    // An `any` that is no object can still be a function.
                    let functions = name == "object" && !want && self.loose_arrays(func);
                    (arg, Box::new(move |m: Ty| (me.type_name(m) == name) == want || (functions && m == Ty::Any)))
                } else if let Some((arg, neg, null, undef)) = super::values::nullish_test(b) {
                    let want = neg == negate;
                    (arg, Box::new(move |m: Ty| ((m == Ty::Null && null) || (m == Ty::Undef && undef)) == want))
                } else if let Some((arg, name)) = literal_test(b, negate) {
                    let me = self;
                    (arg, Box::new(move |m: Ty| me.type_name(m) == name))
                } else if let (B::In, ast::Expr::Lit(ast::Lit::Str(s))) = (b.op, strip(&b.left)) {
                    let (me, name) = (self, s.value.to_string_lossy().into_owned());
                    (&*b.right, Box::new(move |m: Ty| me.always_has(m, &name).is_none_or(|has| has != negate)))
                } else if let (B::InstanceOf, Some((class, _))) = (b.op, super::captures::asked(&b.right)) {
                    let named = ast::Expr::Bin(ast::BinExpr { right: Box::new(ast::Expr::Ident(class.clone())), ..b.clone() });
                    return self.narrow_more(func, &named, negate, so_far);
                } else if b.op == B::InstanceOf {
                    // `e instanceof types.Err`: a value that makes instances of
                    // one class.
                    if let (Some((_, Ty::Fn(f))), false) = (self.known_path(func, so_far, &b.right), self.in_javascript) {
                        let class = match self.sig_of(f).ret {
                            Ty::Obj(c) if self.classes[c].object.is_none() && self.class_ids.get(&self.classes[c].name) == Some(&c) => &self.classes[c].name,
                            _ => return Vec::new(),
                        };
                        let named = ast::BinExpr { right: Box::new(super::records::ident(class, b.span)), ..b.clone() };
                        return if negate { Vec::new() } else { self.instance_narrowing(func, &named, so_far).into_iter().collect() };
                    }
                    let ast::Expr::Ident(c) = &*b.right else { return Vec::new() };
                    let Some(classes) = self.classes_named(&c.sym) else { return Vec::new() };
                    let me = self;
                    let sub = move |m: Ty| {
                        matches!(m, Ty::Obj(k) if classes.iter().any(|c| matches!(c, Ty::Obj(c) if me.subclass(k, *c))))
                    };
                    if !negate {
                        return self.instance_narrowing(func, b, so_far).into_iter().collect();
                    }
                    (&*b.left, Box::new(move |m: Ty| !sub(m)))
                } else {
                    return self.one_string_less(func, b, negate, so_far).into_iter().collect();
                };
                let mut all: Vec<(String, Ty)> = self.kept(func, x, so_far, &*keep).map(|(key, kept)| (key, self.union_of(kept))).into_iter().collect();
                // `e instanceof Error && "status" in e`: `e.status` is an `unknown`.
                if let (B::In, false, false, ast::Expr::Lit(ast::Lit::Str(s))) = (b.op, negate, self.in_javascript, strip(&b.left)) {
                    let name = s.value.to_string_lossy();
                    let class = |t: Ty| matches!(self.non_nullish(t), Ty::Obj(c) if self.classes[c].object.is_none() && self.record_value(Ty::Obj(c)).is_none() && self.field(c, &name).is_none());
                    if let Some((key, _)) = self.known_path(func, so_far, x).filter(|(_, t)| class(*t)) {
                        all.push((format!("{key}.{}", part(&name)), self.unknown()));
                    }
                }
                all
            }
            ast::Expr::Call(c) if super::is_member(&c.callee, "Array", "isArray") && c.args.len() == 1 && func.binding("Array").is_none() => {
                let keep = |m: Ty| self.like_array(m) != negate;
                if let Some((key, now)) = self.known_path(func, so_far, &c.args[0].expr).filter(|(_, t)| self.is_unknown(*t)) {
                    return if negate { Vec::new() } else { vec![(key, if now == Ty::Any { now } else { self.array(self.unknown()) })] };
                }
                let found = self.kept(func, &c.args[0].expr, so_far, &keep);
                found.map(|(key, kept)| (key, self.union_of(kept))).into_iter().collect()
            }
            ast::Expr::Call(c) if self.guard_narrowing(func, c, negate, |x| self.known_path(func, so_far, x)).is_some() => {
                self.guard_narrowing(func, c, negate, |x| self.known_path(func, so_far, x)).into_iter().collect()
            }
            // A value as a condition: `null` and `undefined` are false, objects true.
            x => {
                let never_true = !negate && self.path_after(func, so_far, x).is_some_and(|(key, _)| func.never_true.contains(&key));
                let zero = !negate && self.path_after(func, so_far, x).is_some_and(|(key, _)| func.never_true.contains(&format!("{key}{ZERO}")));
                let only_false = !negate && self.known_path(func, so_far, x).is_some_and(|(_, t)| self.only_false(t));
                let only = if negate { TRUE } else { FALSE };
                let none = self.path_after(func, so_far, x).is_some_and(|(key, _)| known(func, so_far, &format!("{key}{only}")).is_some());
                let keep = move |m: Ty| match m {
                    Ty::Null | Ty::Undef => negate,
                    Ty::Bool if never_true || only_false || none => false,
                    Ty::Num if zero => false,
                    Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) | Ty::Any => !negate,
                    _ => true,
                };
                let mut all: Vec<(String, Ty)> = self.kept(func, x, so_far, &keep).map(|(key, kept)| (key, self.union_of(kept))).into_iter().collect();
                // Of a `number | boolean`, only `true` or only `false` is left.
                if let Some((key, _)) = all.first().filter(|(_, t)| self.has_boolean(*t)) {
                    all.push((format!("{key}{}", if negate { FALSE } else { TRUE }), Ty::Bool));
                }
                if !func.held.is_empty() {
                    all.extend(self.held_narrowings(func, x, negate, so_far));
                }
                all
            }
        }
    }

    fn has_boolean(&self, ty: Ty) -> bool {
        !self.in_javascript && !self.is_unknown(ty) && matches!(ty, Ty::Union(u) if self.members(u).contains(&Ty::Bool))
    }

    /// After `x === true` is false: a boolean is `false`, and there is none if
    /// it could only be `true`. The same for `x === false`.
    fn other_boolean(&self, func: &Func, b: &ast::BinExpr, negate: bool, so_far: &[(String, Ty)]) -> Option<(String, Ty)> {
        use ast::BinaryOp as B;
        let differs = if negate { b.op == B::EqEqEq } else { b.op == B::NotEqEq };
        let ast::Expr::Lit(ast::Lit::Bool(l)) = strip(&b.right) else { return None };
        let (key, now) = self.known_path(func, so_far, &b.left).filter(|(_, t)| differs && self.has_boolean(*t))?;
        let (this, other) = if l.value { (TRUE, FALSE) } else { (FALSE, TRUE) };
        if known(func, so_far, &format!("{key}{this}")).is_none() {
            return Some((format!("{key}{other}"), Ty::Bool));
        }
        let Ty::Union(u) = now else { return None };
        Some((key, self.union_of(self.members(u).into_iter().filter(|m| *m != Ty::Bool).collect())))
    }

    /// `x` without its `false`, for a test that says that it is not.
    fn not_false(&self, func: &Func, b: &ast::BinExpr, negate: bool, so_far: &[(String, Ty)]) -> Option<(String, Ty)> {
        use ast::BinaryOp as B;
        let differs = if negate { b.op == B::EqEqEq } else { b.op == B::NotEqEq };
        if !differs || !matches!(strip(&b.right), ast::Expr::Lit(ast::Lit::Bool(l)) if !l.value) {
            return None;
        }
        let (key, now) = self.known_path(func, so_far, &b.left)?;
        self.only_false(now).then(|| (key, self.without_false(now)))
    }

    /// Whether a boolean in union `ty` can only be `false`: the program has
    /// written the type, or one with more members, with `false`, and none of
    /// these with another boolean.
    pub(super) fn only_false(&self, ty: Ty) -> bool {
        let Ty::Union(u) = ty else { return false };
        if self.in_javascript || self.spec.booleans.is_empty() || self.is_unknown(ty) {
            return false;
        }
        let own = self.members(u);
        if !own.contains(&Ty::Bool) {
            return false;
        }
        // A value can come from a union with more members, or go into one.
        let of = |can: bool| {
            self.spec.booleans.iter().filter(|b| b.1 == can).any(|(k, _)| matches!(self.key_ty(k), Ty::Union(w) if {
                let all = self.members(w);
                own.iter().all(|m| all.contains(m)) || can && all.iter().all(|m| own.contains(m))
            }))
        };
        of(false) && !of(true)
    }

    pub(super) fn without_false(&self, ty: Ty) -> Ty {
        match ty {
            Ty::Union(u) if self.only_false(ty) => self.union_of(self.members(u).into_iter().filter(|m| *m != Ty::Bool).collect()),
            _ => ty,
        }
    }

    /// Notes that `ty` was made of these, of which a boolean may be `true`.
    pub(super) fn note_boolean(&self, ty: Ty, of: &[(Ty, &ast::Expr)]) {
        let can = |t: Ty, e: &ast::Expr| match t {
            Ty::Bool => !matches!(strip(e), ast::Expr::Lit(ast::Lit::Bool(l)) if !l.value),
            _ => false,
        };
        if matches!(ty, Ty::Union(_)) && !self.in_javascript && of.iter().any(|(t, e)| can(*t, e)) {
            self.note_booleans(ty, true);
        }
    }

    pub(super) fn note_booleans(&self, ty: Ty, can: bool) {
        let mut all = self.booleans.borrow_mut();
        if !all.contains(&(ty, can)) {
            all.push((ty, can));
        }
    }

    /// Notes the constant `key` as one that is never `true` (or, with `ZERO`,
    /// no number but 0), if `init` is an
    /// `a && b` where `b` is no boolean: a boolean is then a false `a`.
    pub(super) fn note_never_true(&mut self, func: &mut Func, key: String, ty: Ty, init: &ast::Expr) {
        func.never_true.remove(&key);
        func.never_true.remove(&format!("{key}{ZERO}"));
        if let (ast::Expr::Cond(_), Ty::Union(u), false) = (super::strip(init), ty, self.in_javascript || self.is_unknown(ty)) {
            // `const b = o.at === true ? "auto" : o.at || null;`
            if let (ast::Expr::Cond(c), true) = (super::strip(init), self.members(u).contains(&Ty::Bool)) {
                let is_true = |e: &ast::Expr| matches!(super::strip(e), ast::Expr::Lit(ast::Lit::Bool(b)) if b.value);
                let x = match super::strip(&c.test) {
                    ast::Expr::Bin(b) if b.op == ast::BinaryOp::EqEqEq && is_true(&b.right) => Some(super::strip(&b.left)),
                    _ => None,
                };
                let same = |e: &ast::Expr| x.is_some_and(|x| self.path_after(func, &[], x).is_some() && swc_common::EqIgnoreSpan::eq_ignore_span(x, super::strip(e)));
                let other = match super::strip(&c.alt) {
                    ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) && same(&b.left) => Some(Some(&*b.right)),
                    e if same(e) => Some(None),
                    _ => None,
                };
                if let Some(other) = other {
                    let types: Vec<R<Ty>> = [Some(&*c.cons), other].into_iter().flatten().map(|e| self.type_aside(func, e)).collect();
                    let boolean = |t: Ty| t == Ty::Bool || self.is_unknown(t) || matches!(t, Ty::Union(u) if self.members(u).contains(&Ty::Bool));
                    if types.into_iter().all(|t| t.is_ok_and(|t| !boolean(t))) {
                        func.never_true.insert(key.clone());
                    }
                }
            }
            // `const r = ok ? make() : 0;`: a number is that 0.
            fn arms<'e>(e: &'e ast::Expr, out: &mut Vec<&'e ast::Expr>) {
                match super::strip(e) {
                    ast::Expr::Cond(c) => [&c.cons, &c.alt].into_iter().for_each(|e| arms(e, out)),
                    e => out.push(e),
                }
            }
            let mut all = Vec::new();
            arms(init, &mut all);
            let (zero, others): (Vec<&ast::Expr>, Vec<&ast::Expr>) = all.into_iter().partition(|e| matches!(e, ast::Expr::Lit(ast::Lit::Num(n)) if n.value == 0.0));
            if !zero.is_empty() && self.members(u).contains(&Ty::Num) {
                // What an arm without a type of its own is does not matter here.
                let types: Vec<R<Ty>> = others.iter().map(|e| self.type_aside(func, e)).collect();
                let number = |t: Ty| t.numeric() || self.is_unknown(t) || matches!(t, Ty::Union(u) if self.members(u).iter().any(|m| m.numeric()));
                if types.into_iter().all(|t| t.is_ok_and(|t| !number(t))) {
                    func.never_true.insert(format!("{key}{ZERO}"));
                }
            }
            return;
        }
        let ast::Expr::Bin(b) = super::strip(init) else { return };
        let boolean = |me: &Self, t: Ty| t == Ty::Bool || matches!(t, Ty::Union(u) if me.members(u).contains(&Ty::Bool));
        if b.op != ast::BinaryOp::LogicalAnd || !matches!(ty, Ty::Union(_)) || self.is_unknown(ty) || !boolean(self, ty) {
            return;
        }
        let before = func.narrow.clone();
        let known = self.narrowings(func, &b.left, false);
        func.narrow_to(known);
        let right = self.type_aside(func, &b.right);
        func.narrow = before;
        if right.is_ok_and(|t| !self.is_unknown(t) && !boolean(self, t)) {
            func.never_true.insert(key);
        }
    }

    /// The key of `x`, and its type here.
    fn known_path(&self, func: &Func, so_far: &[(String, Ty)], x: &ast::Expr) -> Option<(String, Ty)> {
        let (key, declared) = self.path_after(func, so_far, x)?;
        let now = known(func, so_far, &key).unwrap_or(declared);
        Some((key, now))
    }

    /// `x instanceof C`: each type that `x` can have, if it is a `C`, or else
    /// `C`, where that can be one of them.
    fn instance_narrowing(&self, func: &Func, b: &ast::BinExpr, so_far: &[(String, Ty)]) -> Option<(String, Ty)> {
        let ast::Expr::Ident(name) = &*b.right else { return None };
        let classes = self.classes_named(&name.sym)?;
        let (key, declared) = self.path_after(func, so_far, &b.left)?;
        let now = known(func, so_far, &key).unwrap_or(declared);
        let members = if let Ty::Union(u) = now { self.members(u) } else { vec![now] };
        let mut found = Vec::new();
        for c in &classes {
            let Ty::Obj(c) = *c else { continue };
            for m in &members {
                match *m {
                    Ty::Obj(k) if self.subclass(k, c) => found.push(k),
                    Ty::Obj(k) if self.subclass(c, k) || self.conforms(k, c) => found.push(c),
                    Ty::Any => found.push(c),
                    _ => {}
                }
            }
        }
        if found.is_empty() {
            // `const v: unknown = 1`: nothing runs where `v` is a `C`.
            let never = self.is_unknown(declared) && matches!(now, Ty::Int | Ty::Num | Ty::Str | Ty::Bool);
            return classes.first().filter(|_| never && !self.in_javascript).map(|c| (key, *c));
        }
        // A class stands for its subclasses.
        let all = found.clone();
        found.retain(|&c| !all.iter().any(|&k| k != c && self.subclass(c, k)));
        let ty = self.union_of(found.into_iter().map(Ty::Obj).collect());
        (ty != now).then_some((key, ty))
    }

    /// Whether `test` says that `x?.a` is the same as a variable or field that
    /// cannot be undefined.
    fn equals_there(&self, func: &Func, test: &ast::Expr, negate: bool, so_far: &[(String, Ty)]) -> bool {
        use ast::BinaryOp as B;
        let ast::Expr::Bin(b) = strip(test) else { return false };
        let same = if negate { matches!(b.op, B::NotEq | B::NotEqEq) } else { matches!(b.op, B::EqEq | B::EqEqEq) };
        let chain = |e: &ast::Expr| matches!(strip(e), ast::Expr::OptChain(_));
        let there = |e: &ast::Expr| self.known_path(func, so_far, e).is_some_and(|(_, t)| !self.is_unknown(t) && !t.nullish() && self.non_nullish(t) == t && t != Ty::Any);
        same && (chain(&b.left) && there(&b.right) || chain(&b.right) && there(&b.left))
    }

    /// `x.a` as a condition, or `x.a !== undefined`: `x` is one of the members
    /// of its union that have an `a`.
    fn with_field(&self, func: &Func, test: &ast::Expr, negate: bool, so_far: &[(String, Ty)]) -> Option<(String, Ty)> {
        if self.in_javascript || func.name.starts_with("__") {
            return None;
        }
        let e = match strip(test) {
            ast::Expr::Bin(b) => {
                let (e, neg, _, undef) = super::values::nullish_test(b)?;
                (undef && neg != negate).then(|| strip(e))?
            }
            e if !negate => e,
            _ => return None,
        };
        let ast::Expr::Member(m) = e else { return None };
        let name = super::objects::field_name(&m.prop)?;
        let has = |t: Ty| match t {
            Ty::Obj(c) if matches!(self.classes[c].object, Some(super::objects::Object::Shape(_))) => self.field(c, &name).is_some_and(|(_, t)| t != Ty::Undef),
            _ => true,
        };
        let (key, declared) = self.path_after(func, so_far, &m.obj)?;
        let Ty::Union(u) = known(func, so_far, &key).unwrap_or(declared) else { return None };
        let all = self.members(u);
        let kept: Vec<Ty> = all.iter().copied().filter(|t| has(*t)).collect();
        (!kept.is_empty() && kept.len() < all.len()).then(|| (key, self.union_of(kept)))
    }

    /// `x.kind === "a"`, where only some members of the union `x` have that
    /// literal in the field.
    fn discriminated(&self, func: &Func, test: &ast::Expr, negate: bool, so_far: &[(String, Ty)]) -> Option<(String, Ty)> {
        let (x, field, literal, equal) = Self::field_test(test)?;
        let (key, kept) = self.kept(func, x, so_far, &|m| self.may_hold(m, &field, &literal, equal != negate))?;
        Some((key, self.union_of(kept)))
    }

    /// The key of `x` and the members of its union that `keep` keeps; `None`
    /// if `x` is not a union that can be narrowed, or nothing is left of it.
    fn kept(&self, func: &Func, x: &ast::Expr, so_far: &[(String, Ty)], keep: &dyn Fn(Ty) -> bool) -> Option<(String, Vec<Ty>)> {
        let (key, declared) = self.path_after(func, so_far, x)?;
        let Ty::Union(u) = known(func, so_far, &key).unwrap_or(declared) else { return None };
        let kept: Vec<Ty> = self.members(u).into_iter().filter(|m| keep(*m)).collect();
        (!kept.is_empty()).then_some((key, kept))
    }
}

fn not_null(e: ast::Expr) -> ast::Expr {
    let null = Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span: e.span() })));
    ast::Expr::Bin(ast::BinExpr { span: e.span(), op: ast::BinaryOp::NotEq, left: Box::new(e), right: null })
}

/// For a test that `a?.b.c` can only pass (or, with `negate`, fail) if it is
/// not undefined: the objects before `?.`, and the test with `a.b.c`.
/// With `equal`, it is known that it passes only so.
fn unchained(test: &ast::Expr, negate: bool, equal: bool) -> Option<(Vec<ast::Expr>, ast::Expr)> {
    fn plain(e: &ast::Expr, objects: &mut Vec<ast::Expr>) -> Option<ast::Expr> {
        Some(match strip(e) {
            ast::Expr::OptChain(o) => {
                let m = match &*o.base {
                    ast::OptChainBase::Member(m) => m,
                    // `a?.b.test(s)`
                    ast::OptChainBase::Call(c) => {
                        let f = plain(&c.callee, objects)?;
                        if o.optional {
                            objects.push(f.clone());
                        }
                        return Some(ast::Expr::Call(ast::CallExpr { span: c.span, ctxt: c.ctxt, callee: ast::Callee::Expr(Box::new(f)), args: c.args.clone(), type_args: c.type_args.clone() }));
                    }
                };
                let obj = plain(&m.obj, objects)?;
                if o.optional {
                    objects.push(obj.clone());
                }
                ast::Expr::Member(ast::MemberExpr { obj: Box::new(obj), ..m.clone() })
            }
            ast::Expr::Member(m) => ast::Expr::Member(ast::MemberExpr { obj: Box::new(plain(&m.obj, objects)?), ..m.clone() }),
            e => e.clone(),
        })
    }
    let mut objects = Vec::new();
    let ast::Expr::Bin(b) = strip(test) else {
        if negate || !matches!(strip(test), ast::Expr::OptChain(_)) {
            return None;
        }
        let e = plain(test, &mut objects)?;
        return Some((objects, e));
    };
    let there = if let Some((_, name, neg)) = typeof_test(b) {
        (name != "undefined") == (neg == negate)
    } else if let Some((_, neg, _, undefined)) = super::values::nullish_test(b) {
        undefined && neg != negate
    } else {
        equal || b.op == ast::BinaryOp::InstanceOf && !negate || literal_test(b, negate).is_some()
    };
    if !there {
        return None;
    }
    let mut out = b.clone();
    for side in [&mut out.left, &mut out.right] {
        match strip(side) {
            ast::Expr::OptChain(_) => **side = plain(side, &mut objects)?,
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && matches!(strip(&u.arg), ast::Expr::OptChain(_)) => {
                let arg = Box::new(plain(&u.arg, &mut objects)?);
                **side = ast::Expr::Unary(ast::UnaryExpr { arg, ..u.clone() });
            }
            _ => {}
        }
    }
    (!objects.is_empty()).then_some((objects, ast::Expr::Bin(out)))
}

/// What `key` is narrowed to where `so_far` holds on top of what `func` knows.
pub(super) fn known(func: &Func, so_far: &[(String, Ty)], key: &str) -> Option<Ty> {
    so_far.iter().rev().find(|(k, _)| k == key).map(|(_, t)| *t).or_else(|| func.narrowed(key))
}

/// Forgets the variable or field `key` and the fields under it.
fn forget(all: &mut State, key: &str) {
    // `o[k]` is another one once `k` is.
    let by = format!(".[{key}]");
    all.retain(|(k, _)| !k.contains(&by) && !k.strip_prefix(WAS).unwrap_or(k).strip_prefix(key).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')));
}

/// Forgets what is known of elements of arrays, which a call may change.
pub(super) fn forget_elements(func: &mut Func) {
    for (k, _) in &mut func.narrow {
        if k.contains(".[") && !k.starts_with(WAS) {
            k.insert(0, WAS);
        }
    }
}

/// Before the path of an element that was of a type until a call: TypeScript
/// says that it still is.
pub(super) const WAS: char = '~';

/// Whether call `c` leaves the elements of all arrays as they are.
pub(super) fn keeps_elements(c: &ast::CallExpr) -> bool {
    const KEEP: &[&str] = &[
        "join", "slice", "map", "filter", "includes", "indexOf", "some", "every", "find", "concat", "trim", "toUpperCase", "toLowerCase", "toFixed", "toString", "startsWith", "endsWith", "repeat",
        "padStart", "padEnd", "split", "get", "has", "log", "at",
    ];
    matches!(&c.callee, ast::Callee::Expr(e) if matches!(strip(e), ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) if KEEP.contains(&&*p.sym)))
}

/// Whether `body` assigns one of these variables.
pub(super) fn assigns(body: &ast::Stmt, names: &[String]) -> bool {
    let mut a = Assigned::default();
    body.visit_with(&mut a);
    names.iter().any(|n| a.vars.contains(n))
}

/// The name of a member in a path, which has a `.` between its parts.
pub(super) fn part(name: &str) -> std::borrow::Cow<'_, str> {
    if name.contains('.') { name.replace('.', "\u{1}").into() } else { name.into() }
}

fn forget_field(all: &mut State, name: &str) {
    let name = part(name);
    all.retain(|(k, _)| !k.split('.').skip(1).any(|f| f.strip_prefix('@').unwrap_or(f) == name));
}
