//! `const out = []; for (const x of xs) out.push(x.name);`: the elements of an
//! array that begins empty, without a type, are what the program puts into it.
//! Each compile notes what the one before did not know (`Spec::guesses`).
use swc_ecma_ast as ast;

use super::{strip, Compiler, Func, Ty};

/// The arrays by the function and the key of their variable, with their guess.
#[derive(Default)]
pub(super) struct Filled {
    all: Vec<(String, String, String, String, swc_common::Span)>,
    changed: bool,
    /// Those of whose elements nothing is known.
    open: Vec<String>,
}

impl Filled {
    /// Whether this compile found a type that it did not know. What it found
    /// out about async functions may be wrong then.
    pub(super) fn changed(&self) -> bool {
        self.changed
    }

    /// Those that nothing was put into: numbers, as nothing else is known.
    pub(super) fn never_filled(&mut self) -> Vec<String> {
        std::mem::take(&mut self.open).into_iter().map(|g| g + "?").collect()
    }
}

/// Whether `d` is `x = []`.
fn begins_empty(d: &ast::VarDeclarator) -> bool {
    let bare = matches!(&d.name, ast::Pat::Ident(b) if b.type_ann.is_none());
    bare && matches!(d.init.as_deref().map(strip), Some(ast::Expr::Array(a)) if a.elems.is_empty())
}

/// Whether `e` is a literal with a `[]` in it.
pub(super) fn has_empty(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Array(a) => a.elems.is_empty() || a.elems.iter().flatten().any(|e| has_empty(&e.expr)),
        ast::Expr::Object(o) => o.props.iter().any(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if has_empty(&kv.value)))),
        _ => false,
    }
}

/// `x ?? []`, of which only the `[]` is new.
fn or_empty(e: &ast::Expr) -> &ast::Expr {
    match strip(e) {
        ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::NullishCoalescing | ast::BinaryOp::LogicalOr) && matches!(strip(&b.right), ast::Expr::Array(a) if a.elems.is_empty()) => strip(&b.right),
        e => e,
    }
}

impl Compiler<'_> {
    /// The same in each compile, and one for each instance of a generic
    /// function.
    fn filled_name(&self, d: &ast::VarDeclarator) -> String {
        self.guess_key(&format!("[] {}", d.span.lo.0))
    }

    /// The type of the array that `d` declares, if an earlier compile saw
    /// something put into it.
    pub(super) fn filled_type(&mut self, func: &Func, d: &ast::VarDeclarator) -> Option<Ty> {
        if self.in_javascript || func.name.starts_with("__") || !begins_empty(d) {
            return None;
        }
        let guess = self.filled_name(d);
        let Some(elem) = self.known_as(&guess).or_else(|| self.known_as(&format!("{guess}?"))) else {
            self.filled.open.push(guess);
            return None;
        };
        Some(self.array(elem))
    }

    /// Notes variable `name`, which `d` has just declared.
    pub(super) fn note_filled(&mut self, func: &Func, name: &str, d: &ast::VarDeclarator, top: bool) {
        if self.in_javascript || func.name.starts_with("__") || !begins_empty(d) {
            return;
        }
        let Some((key, _)) = self.var_key(func, name) else { return };
        let of = if top { String::new() } else { func.name.clone() };
        self.filled.all.push((of, key, name.into(), self.filled_name(d), d.span));
    }

    /// The guesses of the arrays that `target` can be, and how deep it is in
    /// them: 1 for `rows[i]`.
    fn filled_at(&self, func: &Func, target: &ast::Expr, depth: usize, out: &mut Vec<(String, usize)>) {
        if self.filled.all.is_empty() || self.in_javascript || func.name.starts_with("__") {
            return;
        }
        let i = match strip(target) {
            ast::Expr::Ident(i) => i,
            ast::Expr::Cond(c) => {
                self.filled_at(func, &c.cons, depth, out);
                return self.filled_at(func, &c.alt, depth, out);
            }
            // `(rows[i] ??= [])`
            ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::NullishAssign | ast::AssignOp::OrAssign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. })), .. })
            | ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. }) => return self.filled_at(func, obj, depth + 1, out),
            _ => return,
        };
        let Some((key, _)) = self.var_key(func, &i.sym) else { return };
        let of = if func.binding(&i.sym).is_some() { &*func.name } else { "" };
        if let Some(f) = self.filled.all.iter().rev().find(|f| f.0 == of && f.1 == key) {
            return out.push((f.3.clone(), depth));
        }
        // From a function in the one that declares it: the last one of this
        // name before that, in the same file.
        let file = |s: swc_common::Span| (self.at)(s).split(".ts:").next().map(String::from);
        let named = self.filled.all.iter().enumerate().filter(|(_, f)| f.2 == *i.sym && f.4.lo < i.span.lo);
        if let Some((_, f)) = named.max_by_key(|(n, f)| (f.4.lo, *n)).filter(|(_, f)| file(f.4) == file(i.span)) {
            out.push((f.3.clone(), depth));
        }
    }

    fn known_as(&self, guess: &str) -> Option<Ty> {
        let key = self.spec.guesses.get(guess)?.clone();
        Some(self.key_ty(&key))
    }

    /// `ty`, whose arrays `depth` deep can also have a `got` in them.
    fn widened(&self, ty: Option<Ty>, depth: usize, got: Ty) -> Ty {
        if depth == 0 {
            return ty.map_or(got, |t| self.union_of(vec![t, got]));
        }
        let all = match ty {
            Some(Ty::Union(u)) => self.members(u),
            Some(t) => vec![t],
            None => Vec::new(),
        };
        let inner = all.iter().find_map(|t| if let Ty::Arr(k) = t { Some(self.elem(*k)) } else { None });
        let list = self.array(self.widened(inner, depth - 1, got));
        let others = all.into_iter().filter(|t| !matches!(t, Ty::Arr(_)));
        self.union_of(others.chain([list]).collect())
    }

    /// Notes that the array with this guess, or one in it, gets a `got`.
    fn fill(&mut self, (guess, depth): (String, usize), got: Ty) {
        let got = match got {
            Ty::Int => Ty::Num,
            Ty::Void => Ty::Undef,
            t => t,
        };
        // It may be unknown only because something else is.
        if self.is_unknown(got) && !self.unsure.is_empty() {
            return;
        }
        let known = self.known_as(&guess);
        let to = self.widened(known, depth, got);
        let now = known.or_else(|| self.known_as(&format!("{guess}?")));
        if now.is_some_and(|now| self.assignable(now, to)) {
            return;
        }
        self.learn_fill(guess, to);
    }

    /// Notes that it gets a `[]`, which says little of what will be in that.
    fn fill_empty(&mut self, (guess, depth): (String, usize)) {
        let list = self.array(Ty::Num);
        let to = self.widened(None, depth, list);
        match self.known_as(&guess) {
            Some(Ty::Arr(_)) => {}
            Some(Ty::Union(u)) if self.members(u).iter().any(|m| matches!(m, Ty::Arr(_))) => {}
            Some(_) => self.fill((guess, depth), list),
            None => {
                let weak = format!("{guess}?");
                if !matches!(self.known_as(&weak), Some(Ty::Arr(_))) {
                    self.learn_fill(weak, to);
                }
            }
        }
    }

    fn learn_fill(&mut self, guess: String, to: Ty) {
        let key = self.ty_key(to);
        self.filled.changed = true;
        self.unsure.push(guess.clone());
        self.spec.guesses.insert(guess, key);
    }

    /// `undefined` and a promise of it.
    fn is_vague(&self, ty: Ty) -> bool {
        match ty {
            Ty::Void | Ty::Undef => true,
            Ty::Obj(c) => matches!(&self.classes[c].generic, Some((g, args)) if g == "Promise" && args.iter().all(|t| self.is_vague(*t))),
            _ => false,
        }
    }

    fn fill_with(&mut self, func: &mut Func, at: &[(String, usize)], e: &ast::Expr) {
        let e = or_empty(e);
        if matches!(strip(e), ast::Expr::Array(a) if a.elems.is_empty()) {
            at.iter().for_each(|g| self.fill_empty(g.clone()));
        } else if let Ok(got) = self.type_aside(func, e) {
            if self.is_vague(got) && matches!(strip(e), ast::Expr::Call(_) | ast::Expr::Await(_) | ast::Expr::Ident(_)) && !matches!(strip(e), ast::Expr::Ident(i) if &*i.sym == "undefined") {
                // What an async function gives is known one compile later.
                for (guess, _) in at.iter().filter(|g| g.1 == 0) {
                    let weak = format!("{guess}?");
                    if self.known_as(guess).is_none() && self.known_as(&weak).is_none() {
                        self.learn_fill(weak, if got == Ty::Void { Ty::Undef } else { got });
                    }
                }
                return;
            }
            at.iter().for_each(|g| self.fill(g.clone(), got));
        }
    }

    /// `out.push(x)`, `out.unshift(...xs)` and `out.splice(i, n, x)`; what
    /// `includes` looks for is an element as well.
    pub(super) fn fill_by_call(&mut self, func: &mut Func, c: &ast::CallExpr) {
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(f) else { return };
        let (first, count) = match &*p.sym {
            "push" | "unshift" => (0, usize::MAX),
            "fill" | "includes" | "indexOf" | "lastIndexOf" => (0, 1),
            "splice" => (2, usize::MAX),
            _ => return,
        };
        let mut at = Vec::new();
        self.filled_at(func, obj, 0, &mut at);
        if at.is_empty() {
            return;
        }
        for a in c.args.iter().skip(first).take(count) {
            if a.spread.is_none() {
                self.fill_with(func, &at, &a.expr);
                continue;
            }
            let got = match self.type_aside(func, &a.expr) {
                Ok(Ty::Arr(k)) => Some(self.elem(k)),
                Ok(Ty::Str) => Some(Ty::Str),
                Ok(t) => self.iterated(t),
                Err(_) => None,
            };
            if let Some(got) = got {
                at.iter().for_each(|g| self.fill(g.clone(), got));
            }
        }
    }

    /// `out[i] = x` and `out = out.concat(xs)`
    pub(super) fn fill_by_store(&mut self, func: &mut Func, a: &ast::AssignExpr) {
        if !matches!(a.op, ast::AssignOp::Assign | ast::AssignOp::NullishAssign | ast::AssignOp::OrAssign) {
            return;
        }
        let mut at = Vec::new();
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(_), .. })) => {
                self.filled_at(func, obj, 0, &mut at);
                if !at.is_empty() {
                    self.fill_with(func, &at, &a.right);
                }
            }
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => {
                self.filled_at(func, &ast::Expr::Ident(i.id.clone()), 0, &mut at);
                if at.is_empty() || matches!(strip(&a.right), ast::Expr::Array(a) if a.elems.is_empty()) {
                    return;
                }
                if let Ok(Ty::Arr(k)) = self.type_aside(func, &a.right) {
                    at.into_iter().for_each(|g| self.fill(g, self.elem(k)));
                }
            }
            _ => {}
        }
    }

    /// Whether an error may come from an array whose elements are not known.
    pub(super) fn may_be_filled(&self) -> bool {
        !self.filled.open.is_empty()
    }

    /// The statements in `s`, which has an error of its own: they may say what
    /// an array has in it.
    pub(super) fn fill_inside(&mut self, func: &mut Func, s: &ast::Stmt) {
        let inner: Vec<&ast::Stmt> = match s {
            ast::Stmt::If(i) => [Some(&*i.cons), i.alt.as_deref()].into_iter().flatten().collect(),
            ast::Stmt::While(w) => vec![&w.body],
            ast::Stmt::DoWhile(w) => vec![&w.body],
            _ => return,
        };
        for s in inner {
            // Its error is one that is known.
            let _ = self.stmt(func, s);
        }
    }
}
