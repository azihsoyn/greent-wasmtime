//! What a call needs besides the declaration: return types that the source
//! does not give, rest parameters and spread arguments.
//!
//! A function without a return type is compiled once to see what it returns,
//! before the first call of it is.

use std::fmt::Write;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::{strip, Compiler, Func, Kind, R, Slot, Ty};

/// Whether control never reaches the end of `stmts`.
pub(super) fn ends(stmts: &[ast::Stmt]) -> bool {
    let Some(last) = stmts.last() else { return false };
    match last {
        ast::Stmt::Return(_) | ast::Stmt::Throw(_) => true,
        ast::Stmt::Block(b) => ends(&b.stmts),
        ast::Stmt::If(i) => i.alt.as_ref().is_some_and(|a| ends(std::slice::from_ref(&i.cons)) && ends(std::slice::from_ref(a))),
        ast::Stmt::While(w) => always(&w.test) && !breaks(&w.body),
        ast::Stmt::DoWhile(w) => always(&w.test) && !breaks(&w.body),
        ast::Stmt::For(f) => f.test.as_ref().is_none_or(|t| always(t)) && !breaks(&f.body),
        ast::Stmt::Switch(s) => {
            // Each case returns or goes on to the next one.
            s.cases.iter().any(|c| c.test.is_none())
                && s.cases.last().is_some_and(|c| ends(&c.cons))
                && !s.cases.iter().flat_map(|c| &c.cons).any(breaks)
        }
        ast::Stmt::Try(t) => match (&t.handler, &t.finalizer) {
            (_, Some(f)) if ends(&f.stmts) => true,
            (Some(h), _) => ends(&t.block.stmts) && ends(&h.body.stmts),
            (None, _) => ends(&t.block.stmts),
        },
        _ => false,
    }
}

fn always(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Lit(ast::Lit::Bool(b)) => b.value,
        ast::Expr::Lit(ast::Lit::Num(n)) => n.value != 0.0,
        _ => false,
    }
}

/// Whether a `break` in `s` may leave the statement around it. One with a
/// label counts, wherever it goes.
pub(super) fn breaks(s: &ast::Stmt) -> bool {
    let list = |l: &[ast::Stmt]| l.iter().any(breaks);
    match s {
        ast::Stmt::Break(_) => true,
        ast::Stmt::Block(b) => list(&b.stmts),
        ast::Stmt::If(i) => breaks(&i.cons) || i.alt.as_ref().is_some_and(|a| breaks(a)),
        ast::Stmt::Labeled(l) => breaks(&l.body),
        ast::Stmt::Try(t) => {
            list(&t.block.stmts)
                || t.handler.as_ref().is_some_and(|h| list(&h.body.stmts))
                || t.finalizer.as_ref().is_some_and(|f| list(&f.stmts))
        }
        ast::Stmt::While(ast::WhileStmt { body, .. })
        | ast::Stmt::DoWhile(ast::DoWhileStmt { body, .. })
        | ast::Stmt::For(ast::ForStmt { body, .. })
        | ast::Stmt::ForOf(ast::ForOfStmt { body, .. }) => labeled(body),
        ast::Stmt::Switch(s) => s.cases.iter().flat_map(|c| &c.cons).any(labeled),
        _ => false,
    }
}

/// Whether there is a `break` with a label in `s`.
fn labeled(s: &ast::Stmt) -> bool {
    #[derive(Default)]
    struct Labeled(bool);
    impl swc_ecma_visit::Visit for Labeled {
        fn visit_break_stmt(&mut self, b: &ast::BreakStmt) {
            self.0 |= b.label.is_some();
        }
    }
    let mut l = Labeled::default();
    swc_ecma_visit::VisitWith::visit_with(s, &mut l);
    l.0
}

fn arg(expr: ast::Expr) -> ast::ExprOrSpread {
    ast::ExprOrSpread { spread: None, expr: Box::new(expr) }
}

impl<'a> Compiler<'a> {
    /// What a body returns, by compiling it in `func`, which is thrown away.
    pub(super) fn body_type(&mut self, func: &mut Func, stmts: &[ast::Stmt]) -> R<Ty> {
        func.infer_ret = Some(None);
        let missed = self.missed;
        self.begin_body(func, stmts);
        func.scopes.push(Default::default());
        for s in stmts {
            self.stmt(func, s)?;
            if func.dead {
                break;
            }
        }
        // What was left out may give something else.
        if let (true, Some(e)) = (self.missed > missed, &self.postponed) {
            return Err(e.clone());
        }
        Ok(match func.infer_ret.flatten() {
            None => Ty::Void,
            Some(t) if t == Ty::Void || ends(stmts) => t,
            Some(t) => self.optional(t),
        })
    }

    /// Finds the return type of what `key` names: what an earlier compile
    /// found, or what `func` returns when it is compiled.
    fn found(&mut self, key: String, span: Span, func: &mut Func, stmts: &[ast::Stmt]) -> R<Ty> {
        if let Some(t) = self.spec.returns.get(&key) {
            return Ok(self.key_ty(&t.clone()));
        }
        if self.inferring.contains(&key) {
            if !self.in_javascript && !key.starts_with("__") {
                // `n * fact(n - 1)` is a number, whatever `fact` gives.
                self.circular.insert(key);
                return Ok(self.unknown());
            }
            return self.err(span, "a function that calls itself needs a return type");
        }
        self.inferring.push(key.clone());
        let before = self.snapshot();
        let (skipped, stops) = (self.skipped, self.stops.len());
        let ty = self.body_type(func, stmts);
        self.restore(before);
        self.inferring.pop();
        let mut ty = ty?;
        if ty == Ty::Void && self.stops.len() > stops {
            ty = self.unknown();
        }
        // The statement that returns something may be one of them.
        if ty == Ty::Void && self.skipped > skipped {
            return self.err(span, "the function needs a return type");
        }
        if self.circular.remove(&key) && !matches!(ty, Ty::Num | Ty::Int | Ty::Str | Ty::Bool | Ty::Void) {
            ty = self.unknown();
        }
        // One that only gives `null`.
        if ty == Ty::Null {
            ty = self.unknown();
        }
        self.spec.returns.insert(key, self.ty_key(ty));
        Ok(ty)
    }

    /// Finds the return type of function `name`, if it is not known.
    pub(super) fn infer_fn(&mut self, name: &str, f: &ast::Function) -> R<()> {
        if !self.fns.get(name).is_some_and(|s| s.infer) {
            return Ok(());
        }
        let Some(body) = &f.body else { return self.err(f.span, "a function needs a body") };
        let mut func = Func::new(name, Kind::Plain, Ty::Void);
        for (i, p) in f.params.iter().enumerate() {
            let (pname, _) = self.binding(&p.pat)?;
            let ty = self.fns[name].params[i];
            func.scopes[0].insert(pname.clone(), (format!("$p_{pname}"), ty, Slot::Param(i)));
            self.note_param(&mut func, &p.pat);
        }
        let ret = self.found(name.to_string(), f.span, &mut func, &self.keyed_body(f, body))?;
        let sig = self.fns.get_mut(name).expect("checked above");
        (sig.ret, sig.infer) = (ret, false);
        Ok(())
    }

    /// Finds the return type of the method that class `id` has as `name`,
    /// for it and the classes under it that do not give one either.
    pub(super) fn infer_method(&mut self, id: usize, name: &str) -> R<()> {
        let Some((sig, def)) = self.classes[id].methods.get(name).filter(|(s, _)| s.infer).cloned() else {
            return Ok(());
        };
        let Some(f) = self.method_decl(def, name) else { return Ok(()) };
        let Some(body) = &f.body else { return self.err(f.span, "an abstract method needs a return type") };
        let base = self.method_base(name).to_string();
        let versions = self.method_versions(def, &base);
        let env = versions.into_iter().find(|(n, _)| n == name).map(|(_, e)| e).unwrap_or_default();
        self.type_env.borrow_mut().push(env);
        let mut func = Func::new(&format!("{}.{name}", self.classes[def].name), Kind::Plain, Ty::Void);
        func.this = Some(def);
        func.params_key = Some(format!("{}.{name}", self.classes[self.method_root(def, name)].name));
        let mut bound = Ok(());
        for (i, p) in f.params.iter().enumerate() {
            match self.binding(&p.pat) {
                Ok((pname, _)) => _ = func.scopes[0].insert(pname.clone(), (format!("$p_{pname}"), sig.params[i], Slot::Param(i))),
                Err(e) => bound = Err(e),
            }
            self.note_param(&mut func, &p.pat);
        }
        let key = format!("{}.{name}", self.classes[def].name);
        let now = self.class_is_deepest(def);
        let deepest = std::mem::replace(&mut self.deepest, now);
        let ret = bound.and_then(|()| {
            let stmts = self.keyed_body(f, body);
            self.found(key, f.span, &mut func, &stmts)
        });
        self.deepest = deepest;
        self.type_env.borrow_mut().pop();
        let ret = ret?;
        for k in 0..self.classes.len() {
            if self.subclass(k, def) {
                if let Some((sig, _)) = self.classes[k].methods.get_mut(name).filter(|(s, _)| s.infer) {
                    (sig.ret, sig.infer) = (ret, false);
                }
            }
        }
        Ok(())
    }

    /// `results.sort(byScore)` with `({ score: a }: Scored, ...) => ...`, where
    /// the results are records: the function only reads fields, so it can have
    /// objects with copies of these.
    pub(super) fn reads_fields(&mut self, func: &mut Func, e: &ast::Expr, hint: Option<Ty>) -> R<Option<Ty>> {
        let (Some(Ty::Fn(w)), ast::Expr::Ident(i), false) = (hint.map(|t| self.non_nullish(t)), super::strip(e), self.in_javascript) else { return Ok(None) };
        let want = self.sig_of(w);
        if want.rest || want.this || !want.params.iter().any(|t| self.record_value(*t).is_some()) || func.local(&i.sym).is_some() {
            return Ok(None);
        }
        let pats: Vec<&ast::Pat> = match (self.decls.get(&*i.sym), self.top_vars.get(&*i.sym).and_then(|d| d.init.as_deref())) {
            (Some(f), _) => f.params.iter().map(|p| &p.pat).collect(),
            (None, Some(ast::Expr::Arrow(a))) if a.type_params.is_none() => a.params.iter().collect(),
            _ => return Ok(None),
        };
        if pats.len() > want.params.len() {
            return Ok(None);
        }
        let (mut env, mut casts, mut any) = (self.env(), Vec::new(), false);
        for (k, (p, w)) in pats.iter().zip(&want.params).enumerate() {
            // Only text, numbers and booleans: an object in a field would
            // be a copy too.
            // A pattern is a parameter with such a name now (`desugar.rs`).
            let made = match p {
                ast::Pat::Object(o) => o.type_ann.as_ref(),
                ast::Pat::Ident(b) if b.id.sym.starts_with('%') => b.type_ann.as_ref(),
                _ => None,
            };
            let Some(t) = made else {
                casts.push(false);
                continue;
            };
            let ty = self.ty(&t.type_ann)?;
            let plain = matches!(ty, Ty::Obj(c) if self.classes[c].object.is_some() && self.record_value(ty).is_none() && self.named(c).all(|f| matches!(f.1, Ty::Num | Ty::Int | Ty::Opt | Ty::Str | Ty::Bool)));
            let cast = plain && self.record_value(*w).is_some();
            any |= cast;
            env.insert(format!("%read{k}"), ty);
            casts.push(cast);
        }
        if !any {
            return Ok(None);
        }
        let span = i.span;
        let names: Vec<ast::Ident> = (0..pats.len()).map(|k| ast::Ident::new_no_ctxt(format!("%r{k}").into(), span)).collect();
        let args = names.iter().zip(&casts).enumerate().map(|(k, (n, cast))| {
            let x = ast::Expr::Ident(n.clone());
            let type_ann = Box::new(super::library::type_named(&format!("%read{k}"), span));
            super::records::arg(if *cast { ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(x), type_ann }) } else { x })
        });
        let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Ident(i.clone()))), args: args.collect(), ..Default::default() });
        let params = names.iter().map(|n| ast::Pat::Ident(n.clone().into())).collect();
        let arrow = ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(call))), ..Default::default() };
        self.type_env.borrow_mut().push(env);
        let ty = self.expr_hint(func, &ast::Expr::Arrow(arrow), hint);
        self.type_env.borrow_mut().pop();
        ty.map(Some)
    }

    /// Whether a declaration lacked a type that the next compile can have.
    pub(super) fn asks_early(&self) -> bool {
        !self.used_early.borrow().is_empty() || !self.asked_methods.borrow().is_empty()
    }

    /// The type of what class `c` has as `name` in its methods. `None` if it
    /// is not known yet: the next compile has it.
    pub(super) fn type_of_method(&self, c: usize, name: &str) -> Option<Ty> {
        if self.in_javascript {
            return None;
        }
        if self.classes[c].methods.get(name).is_some_and(|(sig, _)| !sig.infer) {
            return Some(self.shown_method(c, name));
        }
        // Its class may come later.
        let declared = |m: &ast::ClassMember| matches!(m, ast::ClassMember::Method(m) if !m.is_static && matches!(&m.key, ast::PropName::Ident(k) if *k.sym == *name));
        if self.classes[c].object.is_some() || !self.classes[c].methods.contains_key(name) && !self.classes[c].decl.body.iter().any(declared) {
            return None;
        }
        let known = self.spec.guesses.get(&format!("%method {}.{name}", self.classes[c].name)).cloned();
        if known.is_none() {
            self.asked_methods.borrow_mut().insert((c, name.to_string()));
        }
        known.map(|key| self.key_ty(&key))
    }

    /// What `C["name"]` is, where the methods of `C` have types.
    fn shown_method(&self, c: usize, name: &str) -> Ty {
        // Whether a number is an int32 is not for others to know.
        let shown = |t: Ty| if t == Ty::Int { Ty::Num } else { t };
        let mut sig = self.classes[c].methods[name].0.clone();
        sig.ret = shown(sig.ret);
        if name.starts_with("get.") {
            return sig.ret;
        }
        sig.params.iter_mut().for_each(|t| *t = shown(*t));
        self.fn_type(sig)
    }

    /// Notes the types that `type_of_method` lacked.
    pub(super) fn answer_methods(&mut self) {
        for (c, name) in self.asked_methods.borrow().iter() {
            if self.classes[*c].methods.get(name).is_some_and(|(s, _)| !s.infer) {
                let key = self.ty_key(self.shown_method(*c, name));
                self.spec.guesses.insert(format!("%method {}.{name}", self.classes[*c].name), key);
            }
        }
    }

    /// Finds what return types can be found before the variables of the
    /// program have types; the others are when they are called.
    pub(super) fn infer_early(&mut self) {
        let mut names: Vec<String> = self.fns.iter().filter(|(_, s)| s.infer).map(|(n, _)| n.clone()).collect();
        names.sort();
        for name in names {
            if let Some(&f) = self.decls.get(&name) {
                let _ = self.infer_fn(&name, f);
            }
        }
        for id in 0..self.classes.len() {
            let mut names: Vec<String> = self.classes[id].methods.iter().filter(|(_, m)| m.0.infer).map(|(n, _)| n.clone()).collect();
            names.sort();
            for name in names {
                let _ = self.infer_method(id, &name);
            }
        }
    }

    /// The arguments of a call of something with `params`, one for each:
    /// array literals and tuples that are spread are taken apart, and a rest
    /// parameter gets an array.
    pub(super) fn arguments(&mut self, func: &mut Func, args: &[ast::ExprOrSpread], params: &[Ty], rest: bool) -> R<Vec<ast::ExprOrSpread>> {
        let plain = params.len() - rest as usize;
        let tuple = rest && matches!(params.last(), Some(Ty::Obj(c)) if self.is_tuple(*c));
        let mut out: Vec<ast::ExprOrSpread> = Vec::new();
        for a in args {
            if a.spread.is_none() || (rest && !tuple && out.len() >= plain) {
                out.push(a.clone());
                continue;
            }
            match strip(&a.expr) {
                ast::Expr::Array(l) if l.elems.iter().all(|e| e.is_some()) => out.extend(l.elems.iter().flatten().cloned()),
                e => match self.aside(func, e)?.0 {
                    // What comes before must not change when `e` runs first.
                    Ty::Obj(c) if self.is_tuple(c) && (matches!(e, ast::Expr::Ident(_)) || out.iter().all(|a| matches!(strip(&a.expr), ast::Expr::Lit(_)))) => {
                        let span = a.span();
                        let e = &match e {
                            ast::Expr::Ident(_) => e.clone(),
                            _ => {
                                let of = format!("%spread{}", func.label_ids);
                                func.label_ids += 1;
                                let got = self.expr(func, e)?;
                                self.bind_local(func, &of, got);
                                super::records::ident(&of, span)
                            }
                        };
                        for i in 0..self.classes[c].fields.len() {
                            let index = ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: i as f64, raw: None }));
                            let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(index) });
                            out.push(arg(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(e.clone()), prop })));
                        }
                    }
                    _ => out.push(a.clone()),
                },
            }
        }
        if !rest {
            return Ok(out);
        }
        let span = args.first().map_or(swc_common::DUMMY_SP, |a| a.span());
        while out.len() < plain {
            out.push(arg(ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), span))));
        }
        let elems = out.split_off(plain).into_iter().map(Some).collect();
        out.push(arg(ast::Expr::Array(ast::ArrayLit { span, elems })));
        Ok(out)
    }

    /// Turns arguments of any type into numbers: `Number(x)` for each `x`.
    pub(super) fn to_numbers(&mut self, func: &mut Func, args: &mut [ast::ExprOrSpread]) -> R<()> {
        use ast::BinaryOp::{Add, LogicalAnd, LogicalOr, NullishCoalescing};
        let simple = |e: &ast::Expr| match strip(e) {
            // These give what they are given, or text.
            ast::Expr::Bin(b) => !matches!(b.op, Add | LogicalAnd | LogicalOr | NullishCoalescing),
            ast::Expr::Unary(u) => matches!(u.op, ast::UnaryOp::Minus | ast::UnaryOp::Plus | ast::UnaryOp::Tilde),
            ast::Expr::Update(_) | ast::Expr::Lit(ast::Lit::Num(_)) => true,
            _ => false,
        };
        for a in args.iter_mut().filter(|a| !simple(&a.expr)) {
            let span = a.span();
            let to = match a.spread {
                None => "Number",
                Some(_) => match self.type_aside(func, &a.expr)? {
                    Ty::Arr(k) if self.elem(k).numeric() => continue,
                    _ => "__numbers",
                },
            };
            let number = ast::Callee::Expr(Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(to.into(), span))));
            let given = vec![ast::ExprOrSpread { spread: None, expr: a.expr.clone() }];
            a.expr = Box::new(ast::Expr::Call(ast::CallExpr { span, callee: number, args: given, ..Default::default() }));
        }
        Ok(())
    }

    /// `Math.f(...)`, `Number.f(...)` and so on, `f(...)`, `Number(x)`: the
    /// library's `__Math_f`, `__Number_f` and `__f`.
    pub(super) fn static_call(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        let ast::Callee::Expr(callee) = &c.callee else { return Ok(None) };
        let free = |this: &Self, func: &Func, n: &str| {
            func.binding(n).is_none() && !this.globals.contains_key(n) && !this.fns.contains_key(n) && !this.generics.contains_key(n)
        };
        let name = match &**callee {
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) => match &**obj {
                ast::Expr::Ident(o) if o.sym.starts_with(|c: char| c.is_ascii_uppercase()) && free(self, func, &o.sym) => {
                    format!("__{}_{}", o.sym, p.sym)
                }
                _ => return Ok(None),
            },
            ast::Expr::Ident(i) if free(self, func, &i.sym) => {
                match (&*i.sym, c.args.as_slice()) {
                    ("Number", [a]) if a.spread.is_none() => {
                        let ty = self.expr(func, &a.expr)?;
                        if self.has_bigints(func) && self.may_be_bigint(ty) {
                            return self.library_call(func, c.span, "__bigToNumber", ty, Vec::new(), None).map(Some);
                        }
                        return self.to_number(func, a.span(), ty).map(Some);
                    }
                    ("String", [a]) if a.spread.is_none() => {
                        let ty = self.expr(func, &a.expr)?;
                        if self.has_symbols() && (self.is_symbol(ty) || self.is_unknown(ty)) {
                            let unknown = self.unknown();
                            self.coerce(func, a.span(), unknown, ty)?;
                            return self.library_call(func, c.span, "__textOfAny", unknown, Vec::new(), None).map(Some);
                        }
                        self.to_string(func, a.span(), ty)?;
                        return Ok(Some(Ty::Str));
                    }
                    ("Boolean", [a]) if a.spread.is_none() => {
                        self.cond(func, &a.expr)?;
                        return Ok(Some(Ty::Bool));
                    }
                    (n, _) if n == "Array" || self.class_ids.contains_key(n) => {
                        // `Array(n)` and `Error(m)` are as with `new`.
                        if n != "Array" && n != "RegExp" && !n.ends_with("Error") {
                            return Ok(None);
                        }
                        let new = ast::NewExpr {
                            span: c.span,
                            callee: callee.clone(),
                            args: Some(c.args.clone()),
                            type_args: c.type_args.clone(),
                            ..Default::default()
                        };
                        return self.new_expr(func, &new, None).map(Some);
                    }
                    (n, _) => format!("__{n}"),
                }
            }
            _ => return Ok(None),
        };
        // The number in a part of a string (`numstr.rs`).
        if let ("____readNumber", [s, from, to]) = (&*name, &c.args[..]) {
            self.impure(func);
            let ty = self.expr(func, &s.expr)?;
            self.coerce(func, c.span, Ty::Str, ty)?;
            self.operand32(func, &from.expr)?;
            self.operand32(func, &to.expr)?;
            self.use_str_fn("$num_read");
            func.emit("call $num_read");
            return Ok(Some(Ty::Num));
        }
        if let ("____jsonInt", [s, from]) = (&*name, &c.args[..]) {
            self.impure(func);
            let ty = self.expr(func, &s.expr)?;
            self.coerce(func, c.span, Ty::Str, ty)?;
            self.operand32(func, &from.expr)?;
            self.use_str_fn("$j_scan");
            func.emit("call $j_int");
            return Ok(Some(Ty::Num));
        }
        if let ("____jsonEnd", []) = (&*name, &c.args[..]) {
            self.use_str_fn("$j_scan");
            func.emit("global.get $j_end\nf64.convert_i32_s");
            return Ok(Some(Ty::Num));
        }
        if let ("____jsonScan", [s, from]) = (&*name, &c.args[..]) {
            self.impure(func);
            let ty = self.expr(func, &s.expr)?;
            self.coerce(func, c.span, Ty::Str, ty)?;
            self.operand32(func, &from.expr)?;
            self.use_str_fn("$j_scan");
            func.emit("call $j_scan\nf64.convert_i32_s");
            return Ok(Some(Ty::Num));
        }
        if let ("____jsonKey", [s, at, key]) = (&*name, &c.args[..]) {
            self.impure(func);
            let ty = self.expr(func, &s.expr)?;
            self.coerce(func, c.span, Ty::Str, ty)?;
            self.operand32(func, &at.expr)?;
            let ty = self.expr(func, &key.expr)?;
            self.coerce(func, c.span, Ty::Str, ty)?;
            self.use_str_fn("$j_scan");
            func.emit("call $j_key\nf64.convert_i32_s");
            return Ok(Some(Ty::Num));
        }
        if let ("____jsonSame", [s, at, key]) = (&*name, &c.args[..]) {
            self.impure(func);
            let ty = self.expr(func, &s.expr)?;
            self.coerce(func, c.span, Ty::Str, ty)?;
            self.operand32(func, &at.expr)?;
            let ty = self.expr(func, &key.expr)?;
            self.coerce(func, c.span, Ty::Str, ty)?;
            self.use_str_fn("$j_scan");
            func.emit("call $j_same");
            return Ok(Some(Ty::Bool));
        }
        // The text that `JSON.stringify` writes (`json.rs`).
        if let Some((f, from, to)) = super::json::PRIMITIVES.iter().find(|p| name.strip_prefix("__") == Some(p.0)).map(|p| (p.1, p.2, p.3)) {
            self.impure(func);
            for a in &c.args {
                if from == Ty::Int {
                    self.operand32(func, &a.expr)?;
                } else {
                    let ty = self.expr(func, &a.expr)?;
                    self.coerce(func, c.span, from, ty)?;
                }
            }
            self.use_str_fn("$out_take");
            func.emit(&format!("call {f}"));
            if to == Ty::Int {
                func.emit("f64.convert_i32_s");
                return Ok(Some(Ty::Num));
            }
            return Ok(Some(to));
        }
        // What takes one instruction or a function of the runtime.
        let (from, code, to) = match &*name {
            "__Math_imul" => (Ty::Int, "i32.mul", Ty::Int),
            "__Math_clz32" => (Ty::Int, "i32.clz", Ty::Int),
            "__Math_fround" => (Ty::Num, "f32.demote_f64\nf64.promote_f32", Ty::Num),
            "__Math_random" => (Ty::Num, "call $rt_random", Ty::Num),
            "__Date_now" => (Ty::Num, "call $rt_date", Ty::Num),
            "____hi" => (Ty::Num, "i64.reinterpret_f64\ni64.const 32\ni64.shr_u\nf64.convert_i64_s", Ty::Num),
            "____lo" => (Ty::Num, "i64.reinterpret_f64\ni64.const 0xFFFFFFFF\ni64.and\nf64.convert_i64_s", Ty::Num),
            "____f32" => (Ty::Int, "f32.reinterpret_i32\nf64.promote_f32", Ty::Num),
            "____f32bits" => (Ty::Num, "f32.demote_f64\ni32.reinterpret_f32", Ty::Int),
            "____fromBits" => (Ty::Int, "call $rt_from_bits", Ty::Num),
            _ => (Ty::Void, "", Ty::Void),
        };
        if to != Ty::Void {
            self.impure(func);
            for a in &c.args {
                if from == Ty::Int {
                    self.operand32(func, &a.expr)?;
                } else {
                    let ty = self.expr_opt(func, &a.expr)?;
                    let ty = if self.is_unknown(ty) || self.loose_arrays(func) { self.to_number(func, a.span(), ty)? } else { ty };
                    self.coerce(func, a.span(), Ty::Num, ty)?;
                }
            }
            func.emit(code);
            if to == Ty::Int {
                func.emit("f64.convert_i32_s");
            }
            return Ok(Some(Ty::Num));
        }
        self.signed(c.span, &name)?;
        if !self.fns.contains_key(&name) && !self.generics.contains_key(&name) {
            return Ok(None);
        }
        // They go through any iterable.
        let mut listed = None;
        if let ("__Map_groupBy" | "__Object_groupBy", false, [xs, _]) = (&*name, self.in_javascript, &c.args[..]) {
            let ty = self.type_aside(func, &xs.expr)?;
            if xs.spread.is_none() && !matches!(ty, Ty::Arr(_)) && !self.is_unknown(ty) {
                let mut c = c.clone();
                let of = ast::ExprOrSpread { spread: Some(c.span), expr: xs.expr.clone() };
                c.args[0].expr = Box::new(super::library::array_lit(&[of], c.span));
                listed = Some(c);
            }
        }
        let c = listed.as_ref().unwrap_or(c);
        let mut args = c.args.clone();
        // JavaScript gives these any value.
        if self.loose_arrays(func) && (name.starts_with("__Math_") || matches!(&*name, "__isNaN" | "__isFinite")) {
            self.to_numbers(func, &mut args)?;
        } else if self.loose_arrays(func) && (name.contains("codeURI") || name.ends_with("_parseInt") || name.ends_with("_parseFloat")) {
            for (i, a) in args.iter_mut().enumerate().filter(|(_, a)| a.spread.is_none()) {
                // A radix that is not there is 0.
                let (span, to) = (a.span(), if i == 0 { "String" } else { "__radix" });
                let string = ast::Callee::Expr(Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(to.into(), span))));
                let given = vec![ast::ExprOrSpread { spread: None, expr: a.expr.clone() }];
                a.expr = Box::new(ast::Expr::Call(ast::CallExpr { span, callee: string, args: given, ..Default::default() }));
            }
        } else if !func.name.starts_with("__") && name.starts_with("__Number_is") && matches!(&args[..], [a] if a.spread.is_none()) {
            // Only numbers are what these ask for.
            let ty = self.type_aside(func, &args[0].expr)?;
            if !matches!(ty, Ty::Num | Ty::Int) {
                let unknown = self.unknown();
                let got = self.expr(func, &args[0].expr)?;
                self.coerce(func, c.span, unknown, got)?;
                return self.library_call(func, c.span, "__numberIs", unknown, vec![arg(super::records::text(&name["__Number_is".len()..], c.span))], None).map(Some);
            }
        }
        let callee = ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), callee.span()));
        self.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(callee)), args, ..c.clone() }).map(Some)
    }

    /// Turns the value of type `ty` on the stack into a number, as `Number(v)`.
    pub(super) fn to_number(&mut self, func: &mut Func, span: Span, ty: Ty) -> R<Ty> {
        let mut time = String::new();
        let ty = self.date_time(ty, &mut time);
        func.code.push_str(&time);
        match ty {
            Ty::Num | Ty::Int => return Ok(ty),
            Ty::Opt => return Ok(Ty::Num),
            Ty::Bool => func.emit("f64.convert_i32_s"),
            Ty::Null => func.emit("drop\nf64.const 0"),
            Ty::Undef => func.emit("drop\nf64.const nan"),
            Ty::Str => {
                self.library.insert("__toNumber".into());
                self.impure(func);
                let wrap = func.kind == Kind::Plain && self.int_version("__toNumber");
                func.emit(&format!("call ${}___toNumber", if wrap { "w" } else { "f" }));
            }
            Ty::Union(u) if self.members(u).iter().all(|m| matches!(m, Ty::Num | Ty::Bool | Ty::Null | Ty::Undef | Ty::Str)) => {
                let any = self.union_of(vec![Ty::Num, Ty::Bool, Ty::Null, Ty::Undef, Ty::Str]);
                func.scopes.push(Default::default());
                self.bind_local(func, "%n", any);
                let x = ast::Expr::Ident(ast::Ident::new_no_ctxt("%n".into(), span));
                let callee = ast::Expr::Ident(ast::Ident::new_no_ctxt("__anyToNumber".into(), span));
                let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args: vec![arg(x)], ..Default::default() };
                let r = self.call(func, &call);
                func.scopes.pop();
                r?;
            }
            t if self.is_unknown(t) => {
                func.scopes.push(Default::default());
                self.bind_local(func, "%n", t);
                // Most are numbers.
                let quick = !func.name.starts_with("__");
                if quick {
                    let x = func.local("%n").expect("just bound").0;
                    func.emit(&format!("local.get {x}\nref.test (ref $Num)\nif (result f64)\nlocal.get {x}\nref.cast (ref $Num)\nstruct.get $Num 0\nelse"));
                }
                let x = ast::Expr::Ident(ast::Ident::new_no_ctxt("%n".into(), span));
                let callee = ast::Expr::Ident(ast::Ident::new_no_ctxt("__valueToNumber".into(), span));
                let call = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args: vec![arg(x)], ..Default::default() };
                let r = self.call(func, &call);
                func.scopes.pop();
                if quick {
                    if r? == Ty::Int {
                        func.emit("f64.convert_i32_s");
                    }
                    func.emit("end");
                } else {
                    r?;
                }
            }
            // `Number(q.n)` of a `string | string[] | undefined`
            Ty::Union(_) if !func.name.starts_with("__") => {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, ty)?;
                return self.to_number(func, span, unknown);
            }
            t if self.is_bigint(t) || self.is_symbol(t) => {
                self.library_call(func, span, "__valueToNumber", t, Vec::new(), None)?;
            }
            t if self.loose_arrays(func) && t != Ty::Void => {
                let unknown = self.unknown();
                self.coerce(func, span, unknown, t)?;
                return self.to_number(func, span, unknown);
            }
            Ty::Obj(_) => {
                return match self.primitive(func, span, ty, "number")? {
                    Some(got) => self.to_number(func, span, got),
                    None => self.err(span, format!("{} cannot be turned into a number yet", self.tn(ty))),
                };
            }
            t => return self.err(span, format!("{} cannot be turned into a number yet", self.tn(t))),
        }
        Ok(Ty::Num)
    }

    /// Adds to `code`, which gives a value of type `ty`, the time of that
    /// value if it is a `Date`; returns the type of what it gives now.
    pub(super) fn date_time(&self, ty: Ty, code: &mut String) -> Ty {
        let Some(c) = self.library_class(ty, "Date").or_else(|| self.extends_date(ty)) else { return ty };
        let (at, ty) = self.field(c, "__time").expect("checked");
        let _ = writeln!(code, "struct.get ${} {at}", self.cname(c));
        ty
    }

    /// A class of the program that extends `Date` and has no other value for
    /// operators.
    fn extends_date(&self, ty: Ty) -> Option<usize> {
        let Ty::Obj(c) = ty else { return None };
        let mut at = c;
        for _ in 0..self.classes.len() {
            if ["valueOf", super::primitives::TO_PRIMITIVE].iter().any(|m| self.classes[at].methods.get(*m).is_some_and(|m| m.1 == at)) {
                return None;
            }
            at = self.classes[at].parent?;
            if self.library_class(Ty::Obj(at), "Date").is_some() {
                return self.field(c, "__time").is_some().then_some(c);
            }
        }
        None
    }

    /// `Math.PI` and the like.
    pub(super) fn static_value(&self, func: &Func, m: &ast::MemberExpr) -> Option<f64> {
        let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) else { return None };
        if func.binding(&o.sym).is_some() || self.globals.contains_key(&*o.sym) {
            return None;
        }
        use std::f64::consts as k;
        Some(match (&*o.sym, &*p.sym) {
            (name, "BYTES_PER_ELEMENT") => super::typed::element_size(name)?,
            ("Math", "PI") => k::PI,
            ("Math", "E") => k::E,
            ("Math", "LN2") => k::LN_2,
            ("Math", "LN10") => k::LN_10,
            ("Math", "LOG2E") => k::LOG2_E,
            ("Math", "LOG10E") => k::LOG10_E,
            ("Math", "SQRT2") => k::SQRT_2,
            ("Math", "SQRT1_2") => k::FRAC_1_SQRT_2,
            ("Number", "MAX_SAFE_INTEGER") => 9007199254740991.0,
            ("Number", "MIN_SAFE_INTEGER") => -9007199254740991.0,
            ("Number", "MAX_VALUE") => f64::MAX,
            ("Number", "MIN_VALUE") => 5e-324,
            ("Number", "EPSILON") => f64::EPSILON,
            ("Number", "POSITIVE_INFINITY") => f64::INFINITY,
            ("Number", "NEGATIVE_INFINITY") => f64::NEG_INFINITY,
            ("Number", "NaN") => f64::NAN,
            _ => return None,
        })
    }
}
