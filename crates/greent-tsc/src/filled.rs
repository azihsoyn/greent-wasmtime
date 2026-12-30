//! `const out = []; for (const x of xs) out.push(x.name);`: the elements of an
//! array that begins empty, without a type, are what the program puts into it.
//! Each compile notes what the one before did not know (`Spec::guesses`).
//! `const counts = {}; counts[k] = 1;` makes a record in the same way.
//! `const all = new Map(); return all;` has the type of the first place that
//! it goes to.
use swc_ecma_ast as ast;

use super::{strip, Compiler, Func, Ty};

/// The arrays by the function and the key of their variable, with their guess.
#[derive(Default)]
pub(super) struct Filled {
    all: Vec<(String, String, String, String, swc_common::Span, Kind)>,
    /// The variables that begin as `new Map()`: the function, the key and the
    /// guess.
    bare: Vec<(String, String, String)>,
    /// Those that begin as `new Array(n)`.
    sized: std::collections::HashSet<String>,
    changed: bool,
    /// Whether a type of one was not there yet: the next compile has it.
    missing: bool,
    /// Those of whose elements nothing is known.
    open: Vec<String>,
    /// Whether no element of one of them, or of a `{}`, is known for sure.
    unsure: bool,
}

impl Filled {
    /// Whether this compile found a type that it did not know. What it found
    /// out about async functions may be wrong then.
    pub(super) fn changed(&self) -> bool {
        self.changed
    }

    pub(super) fn missing(&self) -> bool {
        self.missing
    }

    /// Whether the elements of some list are only guessed so far.
    pub(super) fn unsure(&self) -> bool {
        self.unsure
    }

    /// Those that nothing was put into: numbers, as nothing else is known.
    pub(super) fn never_filled(&mut self) -> Vec<String> {
        std::mem::take(&mut self.open).into_iter().map(|g| g + "?").collect()
    }
}

/// An array or a record.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    List,
    Record,
}

/// A variable that begins empty: its guess, and where in it something goes,
/// from the outside: `[List]` for `rows[i]` that is a list.
#[derive(Clone)]
struct At {
    guess: String,
    path: Vec<Kind>,
    /// Whether the variable is a record.
    table: bool,
}

fn is_empty(e: &ast::Expr) -> Option<Kind> {
    match strip(e) {
        ast::Expr::Array(a) if a.elems.is_empty() => Some(Kind::List),
        ast::Expr::Object(o) if o.props.is_empty() => Some(Kind::Record),
        _ => None,
    }
}

/// The name of the guess that says what is expected of the elements.
fn fixed(guess: &str) -> String {
    format!("{guess}!")
}

/// Whether `d` is `x = []` or `x = {}`.
fn begins_empty(d: &ast::VarDeclarator) -> Option<Kind> {
    let bare = matches!(&d.name, ast::Pat::Ident(b) if b.type_ann.is_none());
    d.init.as_deref().filter(|_| bare).and_then(is_empty)
}

/// Whether `d` is `x = new Array(n)`. Its elements are any values unless it
/// goes where a list of some type is expected.
fn begins_sized(d: &ast::VarDeclarator) -> bool {
    let bare = matches!(&d.name, ast::Pat::Ident(b) if b.type_ann.is_none());
    let Some(ast::Expr::New(n)) = d.init.as_deref().filter(|_| bare).map(strip) else { return false };
    n.type_args.is_none() && matches!(n.args.as_deref(), Some([a]) if a.spread.is_none()) && matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Array")
}

/// Whether `d` is `let x = null`, whose type is what `x` is given later.
pub(super) fn begins_null(d: &ast::VarDeclarator, kind: ast::VarDeclKind) -> bool {
    let bare = matches!(&d.name, ast::Pat::Ident(b) if b.type_ann.is_none());
    bare && kind != ast::VarDeclKind::Const && matches!(d.init.as_deref().map(strip), Some(ast::Expr::Lit(ast::Lit::Null(_))))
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
        ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::NullishCoalescing | ast::BinaryOp::LogicalOr) && is_empty(&b.right).is_some() => strip(&b.right),
        e => e,
    }
}

impl Compiler<'_> {
    /// The same in each compile, and one for each instance of a generic
    /// function.
    fn filled_name(&self, d: &ast::VarDeclarator) -> String {
        self.guess_key(&format!("[] {}", d.span.lo.0))
    }

    /// Whether `d` is `x = new Map()`, of a generic class.
    fn begins_bare(&self, d: &ast::VarDeclarator) -> bool {
        let Some(ast::Expr::New(n)) = d.init.as_deref().map(strip) else { return false };
        let empty = n.type_args.is_none() && n.args.as_ref().is_none_or(|a| a.is_empty());
        let bare = matches!(&d.name, ast::Pat::Ident(b) if b.type_ann.is_none());
        empty && bare && !self.in_javascript && n.callee.as_ident().is_some_and(|c| self.generic_classes.contains_key(&*c.sym))
    }

    /// Notes that `x`, which began as `new Map()`, goes where a `want` is
    /// expected, such as a `Map<string, number>`.
    fn wants_bare(&mut self, func: &Func, e: &ast::Expr, want: Ty) {
        let (ast::Expr::Ident(i), Ty::Obj(to)) = (strip(e), self.non_nullish(want)) else { return };
        let Some((key, Ty::Obj(now))) = self.var_key(func, &i.sym) else { return };
        let of = if func.binding(&i.sym).is_some() { &*func.name } else { "" };
        let Some(guess) = self.filled.bare.iter().rev().find(|b| b.0 == of && b.1 == key).map(|b| b.2.clone()) else { return };
        let (Some((a, from)), Some((b, args))) = (&self.classes[now].generic, &self.classes[to].generic) else { return };
        let open = from.iter().all(|t| self.is_unknown(*t)) && !args.iter().all(|t| self.is_unknown(*t));
        if a == b && open && !self.spec.guesses.contains_key(&guess) {
            self.learn_fill(guess, Ty::Obj(to));
        }
    }

    /// The type of the array that `d` declares, if an earlier compile saw
    /// something put into it.
    pub(super) fn filled_type(&mut self, func: &Func, d: &ast::VarDeclarator) -> Option<Ty> {
        if self.begins_bare(d) {
            return self.known_as(&self.filled_name(d));
        }
        if !self.in_javascript && !func.name.starts_with("__") && begins_sized(d) {
            let elem = self.known_as(&fixed(&self.filled_name(d)))?;
            return self.container(Kind::List, elem);
        }
        let kind = begins_empty(d).filter(|_| !self.in_javascript && !func.name.starts_with("__"))?;
        let guess = self.filled_name(d);
        // Errors before what is put into it may come from that.
        self.filled.unsure |= self.known_as(&guess).is_none();
        if let Some(elem) = self.known_as(&fixed(&guess)) {
            return self.container(kind, elem);
        }
        let Some(elem) = self.known_as(&guess).or_else(|| self.known_as(&format!("{guess}?"))) else {
            if kind == Kind::List {
                self.filled.open.push(guess);
            }
            return None;
        };
        let ty = self.container(kind, elem);
        self.filled.missing |= ty.is_none();
        ty
    }

    /// Notes that a `{}` goes where a value of any type does: there it can get
    /// any field.
    pub(super) fn fill_unknown(&mut self, func: &mut Func, e: &ast::Expr) {
        if self.filled.all.is_empty() || !matches!(strip(e), ast::Expr::Ident(_)) {
            return;
        }
        let mut at = Vec::new();
        self.filled_at(func, e, Kind::Record, Vec::new(), &mut at);
        for at in at {
            if at.table && self.known_as(&at.guess).is_none() {
                self.fill(at, self.unknown());
            }
        }
    }

    /// `None` if the next compile has it.
    fn container(&self, kind: Kind, of: Ty) -> Option<Ty> {
        match kind {
            Kind::List => Some(self.array(of)),
            Kind::Record => self.record(Default::default(), of).ok(),
        }
    }

    /// The kind of thing that a key like `e` is for.
    fn kind_of_key(&mut self, func: &mut Func, e: &ast::Expr) -> Kind {
        if matches!(self.type_aside(func, e), Ok(Ty::Num | Ty::Int | Ty::Opt)) { Kind::List } else { Kind::Record }
    }

    /// Notes variable `name`, which `d` has just declared.
    pub(super) fn note_filled(&mut self, func: &Func, name: &str, d: &ast::VarDeclarator, top: bool) {
        let of = if top { String::new() } else { func.name.clone() };
        if self.begins_bare(d) {
            let guess = self.filled_name(d);
            return self.filled.bare.extend(self.var_key(func, name).map(|(key, _)| (of, key, guess)));
        }
        let sized = begins_sized(d).then_some(Kind::List);
        let Some(kind) = begins_empty(d).or(sized).filter(|_| !self.in_javascript && !func.name.starts_with("__")) else { return };
        let Some((key, _)) = self.var_key(func, name) else { return };
        if sized.is_some() {
            let guess = self.filled_name(d);
            self.filled.sized.insert(guess);
        }
        self.filled.all.push((of, key, name.into(), self.filled_name(d), d.span, kind));
    }

    /// Where in which variables `target`, a list or a record, can be; `path`
    /// is the way from there, from the inside.
    fn filled_at(&mut self, func: &mut Func, target: &ast::Expr, kind: Kind, mut path: Vec<Kind>, out: &mut Vec<At>) {
        if self.filled.all.is_empty() || self.in_javascript || func.name.starts_with("__") {
            return;
        }
        let i = match strip(target) {
            ast::Expr::Ident(i) => i,
            ast::Expr::Cond(c) => {
                self.filled_at(func, &c.cons, kind, path.clone(), out);
                return self.filled_at(func, &c.alt, kind, path, out);
            }
            // `(rows[i] ??= [])`
            ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::NullishAssign | ast::AssignOp::OrAssign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(key), .. })), .. })
            | ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(key), .. }) => {
                path.push(kind);
                let of = self.kind_of_key(func, &key.expr);
                return self.filled_at(func, obj, of, path, out);
            }
            _ => return,
        };
        path.reverse();
        let Some((key, _)) = self.var_key(func, &i.sym) else { return };
        let of = if func.binding(&i.sym).is_some() { &*func.name } else { "" };
        if let Some(f) = self.filled.all.iter().rev().find(|f| f.0 == of && f.1 == key) {
            return out.push(At { guess: f.3.clone(), path, table: f.5 == Kind::Record });
        }
        // From a function in the one that declares it: the last one of this
        // name before that, in the same file. Those that a function uses from
        // around it are in locals `$x1_name` (`closures.rs`).
        if of != "" && !key.starts_with("$x") {
            return;
        }
        let file = |s: swc_common::Span| (self.at)(s).split(".ts:").next().map(String::from);
        let named = self.filled.all.iter().enumerate().filter(|(_, f)| f.0 != of && f.2 == *i.sym && f.4.lo < i.span.lo);
        if let Some((_, f)) = named.max_by_key(|(n, f)| (f.4.lo, *n)).filter(|(_, f)| file(f.4) == file(i.span)) {
            out.push(At { guess: f.3.clone(), path, table: f.5 == Kind::Record });
        }
    }

    /// The variable that `e` is, if it begins as `[]` or `{}`.
    fn filled_one(&mut self, func: &mut Func, e: &ast::Expr) -> Option<At> {
        let mut at = Vec::new();
        if matches!(strip(e), ast::Expr::Ident(_)) {
            self.filled_at(func, e, Kind::List, Vec::new(), &mut at);
        }
        at.pop()
    }

    /// Notes that `e` goes where a `want` is expected. A list that begins
    /// empty has the elements that this says, if only parts of them that
    /// their own types do not tell are different: `{ kind: "a" | "b" }` for a
    /// `{ kind: string }`.
    pub(super) fn wants_filled(&mut self, func: &mut Func, e: &ast::Expr, want: Ty) {
        if !self.filled.bare.is_empty() {
            self.wants_bare(func, e, want);
        }
        if self.filled.all.is_empty() || !matches!(strip(e), ast::Expr::Ident(_)) {
            return;
        }
        let to = self.non_nullish(want);
        // `defaults%list` (`published.rs`), which only this names, has the type
        // of the place it goes to. Others can still get their elements.
        let taken = matches!(strip(e), ast::Expr::Ident(i) if i.sym.contains('%'));
        if let Some(at) = self.filled_one(func, e).filter(|_| taken).filter(|a| self.known_as(&a.guess).is_none() && self.known_as(&fixed(&a.guess)).is_none()) {
            let elem = self.inside(to, if at.table { Kind::Record } else { Kind::List }).filter(|t| !self.is_unknown(*t));
            // `const y = { list: xs }` only has what is taken for `xs` until then.
            let open = at.table || self.known_as(&format!("{}?", at.guess)).is_some_and(|now| !self.assignable(want, self.array(now)));
            if let (Some(elem), true, true) = (elem, open, at.path.is_empty()) {
                return self.learn_fill(fixed(&at.guess), elem);
            }
        }
        let Ty::Arr(to) = to else { return };
        let Some(at) = self.filled_one(func, e).filter(|a| !a.table && self.known_as(&fixed(&a.guess)).is_none()) else { return };
        let sized = self.filled.sized.contains(&at.guess);
        let Some(now) = self.known_as(&at.guess).filter(|_| !sized).or_else(|| sized.then(|| self.unknown())) else { return };
        let to = self.elem(to);
        let list = self.array(now);
        // Of `any`s, which can be anything.
        let anys = self.is_unknown(now) && !self.is_unknown(to);
        if (anys || self.fits_filled(to, now)) && !self.assignable(want, list) {
            self.learn_fill(fixed(&at.guess), to);
        }
    }

    fn fits_filled(&self, to: Ty, now: Ty) -> bool {
        let object = |t: Ty| matches!(t, Ty::Obj(c) if self.classes[c].object.is_some() && !self.is_tuple(c)) && self.record_value(t).is_none();
        let parts = |t: Ty| -> Vec<Ty> {
            match t {
                Ty::Union(u) if !self.is_unknown(t) => self.members(u),
                t => vec![t],
            }
        };
        let nullish = |t: &Ty| matches!(t, Ty::Undef | Ty::Null);
        match (to, now) {
            (Ty::Arr(a), Ty::Arr(b)) => self.fits_filled(self.elem(a), self.elem(b)),
            (a, b) => {
                let (a, b) = (parts(a), parts(b));
                b.iter().all(|t| if nullish(t) { a.contains(t) } else { object(*t) }) && a.iter().any(|t| object(*t))
            }
        }
    }

    fn known_as(&self, guess: &str) -> Option<Ty> {
        let key = self.spec.guesses.get(guess)?.clone();
        Some(self.key_ty(&key))
    }

    /// What is in `ty`, if that is a container of this kind.
    fn inside(&self, ty: Ty, kind: Kind) -> Option<Ty> {
        match (kind, ty) {
            (Kind::List, Ty::Arr(k)) => Some(self.elem(k)),
            (Kind::Record, t) => self.record_value(t),
            _ => None,
        }
    }

    /// `ty`, whose lists and records at `path` can also have a `got` in them.
    /// `None` if the next compile has the type.
    fn widened(&self, ty: Option<Ty>, path: &[Kind], got: Ty) -> Option<Ty> {
        let Some((&kind, path)) = path.split_first() else {
            return Some(ty.map_or(got, |t| self.union_of(vec![t, got])));
        };
        let all = match ty {
            Some(Ty::Union(u)) => self.members(u),
            Some(t) => vec![t],
            None => Vec::new(),
        };
        let inner = all.iter().find_map(|t| self.inside(*t, kind));
        let one = self.container(kind, self.widened(inner, path, got)?)?;
        let others = all.into_iter().filter(|t| self.inside(*t, kind).is_none());
        Some(self.union_of(others.chain([one]).collect()))
    }

    /// Notes that the array with this guess, or one in it, gets a `got`.
    fn fill(&mut self, at: At, got: Ty) {
        let got = match got {
            Ty::Int => Ty::Num,
            Ty::Void => Ty::Undef,
            t => t,
        };
        // It may be unknown only because something else is.
        if self.is_unknown(got) && !self.unsure.is_empty() {
            return;
        }
        if self.known_as(&fixed(&at.guess)).is_some() || self.filled.sized.contains(&at.guess) {
            return;
        }
        let known = self.known_as(&at.guess);
        let Some(to) = self.widened(known, &at.path, got) else {
            self.filled.missing = true;
            return;
        };
        // A `?` that is unknown takes everything, and says nothing.
        let weak = self.known_as(&format!("{}?", at.guess)).filter(|t| !self.is_unknown(*t));
        if known.or(weak).is_some_and(|now| self.assignable(now, to)) {
            return;
        }
        self.learn_fill(at.guess, to);
    }

    /// `out.push({ x })`, where an earlier compile did not know the type of
    /// `x`, and this one does: `out` has what the same place gives now.
    fn refine(&mut self, guess: &str, e: &ast::Expr, got: Ty) {
        if !strip(e).is_object() {
            return;
        }
        let place = (guess.to_string(), swc_common::Spanned::span(e).lo.0);
        let known = self.known_as(guess);
        if let (Some(before), Some(now)) = (self.spec.pushed.get(&place).cloned(), known) {
            if self.key_ty(&before) == now && self.says_more(got, now) {
                self.learn_fill(guess.to_string(), got);
            }
        }
        if known.is_none_or(|t| t == got || self.says_more(got, t)) {
            let key = self.ty_key(got);
            self.spec.pushed.insert(place, key);
        }
    }

    /// Whether `got` is `now` but for fields that are unknown there.
    fn says_more(&self, got: Ty, now: Ty) -> bool {
        let (Ty::Obj(g), Ty::Obj(n)) = (got, now) else { return false };
        let of = |c: usize| self.named(c).collect::<Vec<_>>();
        let (new, old) = (of(g), of(n));
        g != n
            && new.len() == old.len()
            && old.iter().all(|(name, t)| new.iter().any(|f| f.0 == *name && (f.1 == *t || self.is_unknown(*t))))
            && old.iter().any(|(name, t)| self.is_unknown(*t) && new.iter().any(|f| f.0 == *name && !self.is_unknown(f.1)))
    }

    /// Notes that it gets a `[]` or `{}`, which says little of what will be in
    /// that.
    fn fill_empty(&mut self, at: At, kind: Kind) {
        if self.filled.sized.contains(&at.guess) {
            return;
        }
        let Some(one) = self.container(kind, Ty::Num) else {
            self.filled.missing = true;
            return;
        };
        let has = |me: &Self, t: Ty| {
            let mut t = Some(t);
            for k in at.path.iter().chain([&kind]) {
                let all = match t {
                    Some(Ty::Union(u)) => me.members(u),
                    t => t.into_iter().collect(),
                };
                t = all.into_iter().find_map(|t| me.inside(t, *k));
            }
            t.is_some()
        };
        match self.known_as(&at.guess) {
            Some(t) if has(self, t) => {}
            Some(_) => self.fill(at, one),
            None => {
                let weak = format!("{}?", at.guess);
                if !self.known_as(&weak).is_some_and(|t| has(self, t)) {
                    if let Some(to) = self.widened(None, &at.path, one) {
                        self.learn_fill(weak, to);
                    }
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

    fn fill_with(&mut self, func: &mut Func, at: &[At], e: &ast::Expr) {
        let e = or_empty(e);
        if let Some(kind) = is_empty(e) {
            at.iter().for_each(|g| self.fill_empty(g.clone(), kind));
        } else if let Some(from) = self.filled_one(func, e) {
            // `rows.push(row)`: what `row` has in it so far, not a list of
            // that next to a list of what comes later.
            let known = self.known_as(&from.guess);
            for g in at {
                match known {
                    Some(inner) => {
                        let mut path = g.path.clone();
                        path.push(if from.table { Kind::Record } else { Kind::List });
                        self.fill(At { path, ..g.clone() }, inner);
                    }
                    None => self.fill_empty(g.clone(), if from.table { Kind::Record } else { Kind::List }),
                }
            }
        } else if let Ok(got) = self.type_aside(func, e) {
            at.iter().filter(|g| g.path.is_empty()).for_each(|g| self.refine(&g.guess, e, got));
            if self.is_vague(got) && matches!(strip(e), ast::Expr::Call(_) | ast::Expr::Await(_) | ast::Expr::Ident(_)) && !matches!(strip(e), ast::Expr::Ident(i) if &*i.sym == "undefined") {
                // What an async function gives is known one compile later.
                for At { guess, .. } in at.iter().filter(|g| g.path.is_empty()) {
                    let weak = format!("{guess}?");
                    // A number is only what stands for something not known yet.
                    if self.known_as(guess).is_none() && self.known_as(&weak).is_none_or(|t| t == Ty::Num && matches!(got, Ty::Obj(_))) {
                        // As a `Promise<undefined>` it would say what the
                        // function has to give.
                        self.learn_fill(weak, if got == Ty::Void { Ty::Undef } else { self.unknown() });
                    }
                }
                return;
            }
            at.iter().for_each(|g| self.fill(g.clone(), got));
        } else {
            // `counts[k] = (counts[k] || 0) + 1`
            for At { guess, path, .. } in at {
                let weak = format!("{guess}?");
                if self.known_as(guess).is_none() && self.known_as(&weak).is_none() {
                    if let Some(to) = self.widened(None, path, Ty::Num) {
                        self.learn_fill(weak, to);
                    }
                }
            }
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
        self.filled_at(func, obj, Kind::List, Vec::new(), &mut at);
        if matches!(&*p.sym, "includes" | "indexOf" | "lastIndexOf") {
            // `lines[i].includes("{")`: the line is a string, not a list.
            at.retain(|a| a.path.is_empty());
        }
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

    /// `out[i] = x`, `counts[k] = n` and `out = out.concat(xs)`
    pub(super) fn fill_by_store(&mut self, func: &mut Func, a: &ast::AssignExpr) {
        if self.filled.all.is_empty() {
            return;
        }
        let mut at = Vec::new();
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(key), .. })) => {
                let kind = self.kind_of_key(func, &key.expr);
                self.filled_at(func, obj, kind, Vec::new(), &mut at);
                if !at.is_empty() {
                    self.fill_with(func, &at, &a.right);
                }
            }
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) if a.op == ast::AssignOp::Assign => {
                self.filled_at(func, &ast::Expr::Ident(i.id.clone()), Kind::List, Vec::new(), &mut at);
                if at.is_empty() || is_empty(&a.right).is_some() {
                    return;
                }
                match self.type_aside(func, &a.right) {
                    Ok(Ty::Arr(k)) => at.into_iter().for_each(|g| self.fill(g, self.elem(k))),
                    Ok(t) => {
                        if let Some(v) = self.record_value(t) {
                            at.into_iter().for_each(|g| self.fill(g, v));
                        }
                    }
                    Err(_) => {}
                }
            }
            _ => {}
        }
    }

    /// Whether an error may come from an array whose elements are not known.
    pub(super) fn may_be_filled(&self) -> bool {
        self.filled.unsure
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
