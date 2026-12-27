//! `BigInt64Array` and `BigUint64Array`: classes made from `big_array.ts`,
//! which extend the `__BigTyped` of `big_typed.ts`. An element is read and
//! stored by a method.

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;

use super::records::{Missing, arg, ident};
use super::{Compiler, Func, R, Ty, strip};

pub(super) const NAMES: [&str; 2] = ["BigInt64Array", "BigUint64Array"];

/// The classes that a program with the names `wanted` uses.
pub(super) fn library(wanted: &std::collections::HashSet<String>) -> String {
    let used = NAMES.iter().filter(|n| wanted.contains(**n));
    let classes: String = used.map(|n| include_str!("big_array.ts").replace("$Name", n).replace("$High", if *n == NAMES[0] { "high" } else { "high >>> 0" })).collect();
    if classes.is_empty() { classes } else { format!("{}{classes}", include_str!("big_typed.ts")) }
}

fn method(name: &str, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    let prop = ast::MemberProp::Ident(ast::IdentName::new(name.into(), span));
    call(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident("%big", span)), prop }), args, span)
}

fn call(f: ast::Expr, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(f)), args: args.into_iter().map(arg).collect(), ..Default::default() })
}

impl Compiler<'_> {
    pub(super) fn is_big_typed(&self, ty: Ty) -> bool {
        let Ty::Obj(mut c) = ty else { return false };
        while let Some(p) = self.classes[c].parent {
            if self.classes[p].name == "__BigTyped" {
                return true;
            }
            c = p;
        }
        false
    }

    /// The element `key` of the array on the stack.
    pub(super) fn big_item(&mut self, func: &mut Func, span: Span, obj: Ty, key: &ast::Expr, missing: Missing) -> R<Ty> {
        if !self.type_aside(func, key)?.numeric() {
            return self.any_element(func, span, key, obj);
        }
        func.scopes.push(Default::default());
        self.bind_local(func, "%big", obj);
        let got = self.expr(func, &method("__item", vec![key.clone()], span));
        func.scopes.pop();
        let got = got?;
        if self.loose_arrays(func) || !matches!(missing, Missing::Trap | Missing::Key) {
            return Ok(got);
        }
        let Ty::Union(u) = got else { return Ok(got) };
        let there = self.members(u).into_iter().find(|t| self.is_bigint(*t)).expect("what the library says");
        self.take(func, there);
        Ok(there)
    }

    /// Binds `%big` and `%key`, if `m` is an element of such an array.
    fn big_target(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<bool> {
        let ast::MemberProp::Computed(k) = &m.prop else { return Ok(false) };
        if self.decls.contains_key("__bigOnly") {
            let (ty, code) = self.aside(func, &m.obj)?;
            if self.is_big_typed(ty) {
                func.code.push_str(&code);
                func.scopes.push(Default::default());
                self.bind_local(func, "%big", ty);
                let ty = self.type_aside(func, &k.expr)?;
                let ty = if ty.numeric() {
                    self.expr(func, &k.expr)?
                } else {
                    self.expr(func, &call(ident("__elementKey", k.span), vec![(*k.expr).clone()], k.span))?
                };
                self.coerce(func, k.span, Ty::Num, ty)?;
                self.bind_local(func, "%key", Ty::Num);
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn big_old(span: Span) -> ast::Expr {
        ast::Expr::TsNonNull(ast::TsNonNullExpr { span, expr: Box::new(method("__item", vec![ident("%key", span)], span)) })
    }

    fn big_put(&mut self, func: &mut Func, value: ast::Expr, keep: bool) -> R<Ty> {
        let span = value.span();
        let ty = self.type_aside(func, &value)?;
        let value = if self.is_bigint(ty) { value } else { call(ident("__bigOnly", span), vec![value], span) };
        let got = self.expr(func, &method("__put", vec![ident("%key", span), value], span))?;
        if !keep {
            func.emit("drop");
        }
        Ok(if keep { got } else { Ty::Void })
    }

    /// `a[i] = v` and `a[i] op= v`; `None` if `a` is no such array.
    pub(super) fn big_assign(&mut self, func: &mut Func, span: Span, m: &ast::MemberExpr, op: Option<ast::BinaryOp>, right: &ast::Expr, keep: bool) -> R<Option<Ty>> {
        if !self.big_target(func, m)? {
            return Ok(None);
        }
        let value = match op {
            None => right.clone(),
            Some(op) => ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(Self::big_old(span)), right: Box::new(strip(right).clone()) }),
        };
        let r = self.big_put(func, value, keep);
        func.scopes.pop();
        r.map(Some)
    }

    /// `a[i]++` and the like.
    pub(super) fn big_step(&mut self, func: &mut Func, u: &ast::UpdateExpr, m: &ast::MemberExpr, keep: bool) -> R<Option<Ty>> {
        if !self.big_target(func, m)? {
            return Ok(None);
        }
        let old = self.expr(func, &Self::big_old(u.span))?;
        self.bind_local(func, "%old", old);
        let one = ast::Expr::Lit(ast::Lit::Num(ast::Number { span: u.span, value: 1.0, raw: None }));
        let one = call(ident("__bigSmall", u.span), vec![one], u.span);
        let op = if u.op == ast::UpdateOp::PlusPlus { ast::BinaryOp::Add } else { ast::BinaryOp::Sub };
        let value = ast::Expr::Bin(ast::BinExpr { span: u.span, op, left: Box::new(ident("%old", u.span)), right: Box::new(one) });
        let mut ty = self.big_put(func, value, keep && u.prefix)?;
        if keep && !u.prefix {
            ty = self.expr(func, &ident("%old", u.span))?;
        }
        func.scopes.pop();
        Ok(Some(ty))
    }
}
