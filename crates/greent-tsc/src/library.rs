//! Calls of the library written in TypeScript (`library.ts`), and what of
//! arrays needs the compiler: `new Array(n)`, spreads, `push` and `pop`.

use std::collections::HashMap;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::{strip, Compiler, Func, Kind, R, Ty};

/// Variables of the compiler's own, which no program can name.
const SELF: &str = "%self";
const ITEMS: &str = "%items";
const ITEM: &str = "%item";
/// The element type of the array a method is called on.
const ELEMENT: &str = "%T";

fn ident(name: &str, span: Span) -> ast::Expr {
    ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span))
}

fn arg(e: ast::Expr) -> ast::ExprOrSpread {
    ast::ExprOrSpread { spread: None, expr: Box::new(e) }
}

fn number(value: f64, span: Span) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value, raw: None }))
}

fn array_lit(items: &[ast::ExprOrSpread], span: Span) -> ast::Expr {
    ast::Expr::Array(ast::ArrayLit { span, elems: items.iter().cloned().map(Some).collect() })
}

impl<'a> Compiler<'a> {
    /// Calls library function `name` with the value on the stack, of type
    /// `ty`, and `args`.
    fn library_call(&mut self, func: &mut Func, span: Span, name: &str, ty: Ty, args: Vec<ast::ExprOrSpread>, given: Option<&ast::TsTypeParamInstantiation>) -> R<Ty> {
        func.scopes.push(HashMap::new());
        let this = format!("{SELF}{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &this, ty);
        let mut all = vec![arg(ident(&this, span))];
        all.extend(args);
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        let type_args = given.map(|g| {
            if let Ty::Arr(k) = ty {
                env.insert(ELEMENT.into(), self.elem(k));
            }
            let name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(ELEMENT.into(), span));
            let elem = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: name, type_params: None });
            let mut params = vec![Box::new(elem)];
            params.extend(g.params.iter().cloned());
            Box::new(ast::TsTypeParamInstantiation { span, params })
        });
        let call = ast::CallExpr {
            span,
            callee: ast::Callee::Expr(Box::new(ident(name, span))),
            args: all,
            type_args,
            ..Default::default()
        };
        self.type_env.borrow_mut().push(env);
        let r = self.call(func, &call);
        self.type_env.borrow_mut().pop();
        func.scopes.pop();
        r
    }

    /// `a.method(args)` with array `a`, of type `Ty::Arr(k)`, on the stack.
    pub(super) fn array_method(&mut self, func: &mut Func, c: &ast::CallExpr, k: usize, name: &ast::IdentName) -> R<Ty> {
        let non_null = std::mem::take(&mut func.non_null);
        let (ty, elem) = (Ty::Arr(k), self.elem(k));
        let args = &c.args;
        let spread = args.iter().any(|a| a.spread.is_some());
        let method = &*name.sym;
        match (method, args.len()) {
            ("push", 1) if !spread => return self.push(func, k, &args[0].expr),
            ("push", _) => {
                // One at a time, after computing them all.
                func.scopes.push(HashMap::new());
                self.bind_local(func, SELF, ty);
                let got = self.expr_hint(func, &array_lit(args, c.span), Some(ty))?;
                self.bind_local(func, ITEMS, got);
                self.push_all(func, c.span, SELF, &ident(ITEMS, c.span))?;
                let len = ast::MemberProp::Ident(ast::IdentName::new("length".into(), c.span));
                let len = ast::MemberExpr { span: c.span, obj: Box::new(ident(SELF, c.span)), prop: len };
                let r = self.expr(func, &ast::Expr::Member(len));
                func.scopes.pop();
                return r;
            }
            ("pop", 0) => {
                self.impure(func);
                let ret = if non_null { elem } else { self.optional(elem) };
                if !self.grow(func, k) {
                    return Ok(ret);
                }
                if non_null {
                    func.emit(&format!("call $pop_A{k}"));
                    return Ok(ret);
                }
                let v = func.temp(ty);
                func.emit(&format!(
                    "local.tee {v}\nstruct.get $V{k} 1\ni32.eqz\nif (result {})\nglobal.get $undef\nelse\nlocal.get {v}\ncall $pop_A{k}",
                    self.wt(ret)
                ));
                if elem != ret {
                    self.to_union(func, elem);
                }
                func.emit("end");
                return Ok(ret);
            }
            ("concat", 0) => return self.library_call(func, c.span, "__array_slice", ty, Vec::new(), None),
            ("concat", _) if !spread => {
                for a in args {
                    let got = self.aside_hint(func, &a.expr, Some(ty))?.0;
                    // An argument that is not an array is one element.
                    let b = if matches!(got, Ty::Arr(_)) { a.clone() } else { arg(array_lit(std::slice::from_ref(a), a.span())) };
                    self.library_call(func, c.span, "__array_concat", ty, vec![b], None)?;
                }
                return Ok(ty);
            }
            ("splice", 1..) if !spread => {
                let count = args.get(1).cloned().unwrap_or_else(|| arg(number(f64::INFINITY, c.span)));
                let items = arg(array_lit(args.get(2..).unwrap_or(&[]), c.span));
                return self.library_call(func, c.span, "__array_splice", ty, vec![args[0].clone(), count, items], None);
            }
            ("unshift", _) => {
                return self.library_call(func, c.span, "__array_unshift", ty, vec![arg(array_lit(args, c.span))], None);
            }
            _ => {}
        }
        let name = match (method, args.len()) {
            ("reduce", 1) => "__array_reduce1".to_string(),
            ("sort", 0) => "__array_sort0".to_string(),
            _ => format!("__array_{method}"),
        };
        if !self.generics.contains_key(&name) || matches!(method, "make" | "setLength" | "reduce1" | "sort0") {
            return self.err(c.span, format!("{} has no method `{method}` yet", self.tn(ty)));
        }
        let ret = self.library_call(func, c.span, &name, ty, args.clone(), c.type_args.as_deref())?;
        if non_null {
            return Ok(self.non_null(func, ret));
        }
        Ok(ret)
    }

    /// Whether `Ty::Arr(k)` can grow; if not, the next compile makes it so,
    /// and this one's output is thrown away.
    fn grow(&mut self, func: &mut Func, k: usize) -> bool {
        if self.grows(k) {
            return true;
        }
        self.spec.grow.insert(self.tn(Ty::Arr(k)));
        func.emit("unreachable");
        false
    }

    /// `a.push(e)` with `a` on the stack.
    fn push(&mut self, func: &mut Func, k: usize, e: &ast::Expr) -> R<Ty> {
        self.impure(func);
        let elem = self.elem(k);
        if self.grow(func, k) {
            let got = self.expr_hint(func, e, Some(elem))?;
            self.coerce(func, e.span(), elem, got)?;
            func.emit(&format!("call $push_A{k}"));
        }
        if func.kind == Kind::Int {
            return Ok(Ty::Int);
        }
        func.emit("f64.convert_i32_s");
        Ok(Ty::Num)
    }

    /// `for (const x of from) to.push(x)`.
    fn push_all(&mut self, func: &mut Func, span: Span, to: &str, from: &ast::Expr) -> R<()> {
        let push = ast::MemberExpr {
            span,
            obj: Box::new(ident(to, span)),
            prop: ast::MemberProp::Ident(ast::IdentName::new("push".into(), span)),
        };
        let call = ast::CallExpr {
            span,
            callee: ast::Callee::Expr(Box::new(ast::Expr::Member(push))),
            args: vec![arg(ident(ITEM, span))],
            ..Default::default()
        };
        let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(ITEM.into(), span).into());
        let var = ast::VarDeclarator { span, name, init: None, definite: false };
        let left = ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![var], ..Default::default() };
        let f = ast::ForOfStmt {
            span,
            is_await: false,
            left: ast::ForHead::VarDecl(Box::new(left)),
            right: Box::new(from.clone()),
            body: Box::new(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Call(call)) })),
        };
        let label = func.loop_label.take();
        let r = self.for_of(func, &f);
        func.loop_label = label;
        r
    }

    /// `[a, ...b]` of type `Ty::Arr(k)`.
    pub(super) fn spread_lit(&mut self, func: &mut Func, a: &ast::ArrayLit, k: usize) -> R<()> {
        self.impure(func);
        if !self.grow(func, k) {
            return Ok(());
        }
        func.scopes.push(HashMap::new());
        func.emit(&format!("array.new_fixed $A{k} 0\ni32.const 0\nstruct.new $V{k}"));
        let to = format!("{ITEMS}{}", func.label_ids);
        func.label_ids += 1;
        self.bind_local(func, &to, Ty::Arr(k));
        for el in &a.elems {
            let Some(el) = el else { return self.err(a.span, "holes in array literals are not supported yet") };
            if el.spread.is_some() {
                self.push_all(func, el.span(), &to, &el.expr)?;
            } else {
                self.expr(func, &ident(&to, el.span()))?;
                self.push(func, k, &el.expr)?;
                func.emit("drop");
            }
        }
        self.expr(func, &ident(&to, a.span))?;
        func.scopes.pop();
        Ok(())
    }

    /// `new Array<T>(n)`: `n` elements that are 0, false, null or undefined
    /// until they are stored, whichever `T` has.
    pub(super) fn new_array(&mut self, func: &mut Func, n: &ast::NewExpr, hint: Option<Ty>) -> R<Ty> {
        let args = n.args.as_deref().unwrap_or(&[]);
        let ty = match (&n.type_args, hint) {
            (Some(t), _) if t.params.len() == 1 => self.array(self.ty(&t.params[0])?),
            (_, Some(t @ Ty::Arr(_))) => t,
            _ => return self.err(n.span, "give the type of the elements: `new Array<...>(...)`"),
        };
        let Ty::Arr(k) = ty else { unreachable!() };
        if args.len() != 1 || args[0].spread.is_some() {
            return self.expr_hint(func, &array_lit(args, n.span), Some(ty));
        }
        self.impure(func);
        self.index(func, &args[0].expr)?;
        let len = func.temp(Ty::Int);
        // Strings are never null.
        let zero = if self.elem(k) == Ty::Str {
            self.string_units(func, Vec::new());
            func.code.pop();
            let at = func.code.rfind('\n').map_or(0, |i| i + 1);
            func.code.split_off(at)
        } else {
            self.zero(self.elem(k)).to_string()
        };
        func.emit(&format!("local.set {len}\n{zero}\nlocal.get {len}\narray.new $A{k}"));
        if self.grows(k) {
            func.emit(&format!("local.get {len}\nstruct.new $V{k}"));
        }
        Ok(ty)
    }

    /// `Array.from(...)` and `Array.isArray(x)`; `None` for anything else.
    pub(super) fn array_static(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        let is = |name: &str| super::is_member(&c.callee, "Array", name) && func.binding("Array").is_none();
        if is("isArray") && c.args.len() == 1 {
            let ty = self.expr(func, &c.args[0].expr)?;
            match ty {
                Ty::Union(u) => {
                    let arrays: Vec<Ty> = self.members(u).into_iter().filter(|m| matches!(m, Ty::Arr(_))).collect();
                    self.test_any(func, &arrays);
                }
                t => func.emit(&format!("drop\ni32.const {}", matches!(t, Ty::Arr(_)) as u8)),
            }
            return Ok(Some(Ty::Bool));
        }
        if !is("from") || c.args.iter().any(|a| a.spread.is_some()) {
            return Ok(None);
        }
        let (from, f) = match c.args.as_slice() {
            [from] => (&*from.expr, None),
            [from, f] => (&*from.expr, Some(f)),
            _ => return self.err(c.span, "`Array.from` takes 1 or 2 arguments"),
        };
        // `Array.from({ length: n }, f)`.
        if let (ast::Expr::Object(o), Some(f)) = (strip(from), f) {
            let [ast::PropOrSpread::Prop(p)] = o.props.as_slice() else {
                return self.err(o.span, "only `{ length: n }` is supported here yet");
            };
            let n = match &**p {
                ast::Prop::KeyValue(kv) if matches!(&kv.key, ast::PropName::Ident(i) if &*i.sym == "length") => (*kv.value).clone(),
                ast::Prop::Shorthand(i) if &*i.sym == "length" => ast::Expr::Ident(i.clone()),
                _ => return self.err(o.span, "only `{ length: n }` is supported here yet"),
            };
            let call = ast::CallExpr {
                span: c.span,
                callee: ast::Callee::Expr(Box::new(ident("__array_make", c.span))),
                args: vec![arg(n), f.clone()],
                ..Default::default()
            };
            return self.call(func, &call).map(Some);
        }
        let all = ast::ExprOrSpread { spread: Some(c.span), expr: Box::new(from.clone()) };
        let ty = self.expr(func, &array_lit(&[all], c.span))?;
        match f {
            None => Ok(Some(ty)),
            Some(f) => self.library_call(func, c.span, "__array_map", ty, vec![f.clone()], None).map(Some),
        }
    }

    /// The value of type `ty` on the stack as one that is neither `null` nor
    /// `undefined`; traps if it is.
    pub(super) fn non_null(&self, func: &mut Func, ty: Ty) -> Ty {
        let rest = self.non_nullish(ty);
        if rest != ty {
            self.from_union(func, rest);
        }
        rest
    }

    /// `a.length = n`.
    pub(super) fn set_length(&mut self, func: &mut Func, m: &ast::MemberExpr, n: &ast::Expr) -> R<()> {
        let ty = self.expr(func, &m.obj)?;
        self.library_call(func, m.span, "__array_setLength", ty, vec![arg(n.clone())], None).map(drop)
    }
}
