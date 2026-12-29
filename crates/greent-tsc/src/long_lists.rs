//! A list of a thousand strings or more in an array literal, as tables of
//! words have: each element would be code of one function, which takes seconds
//! to compile. The elements become one text in JSON that is read when the
//! literal is evaluated, and what stays of the literal is an element of each
//! kind, which tell its type.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::records::{arg, ident, text};
use super::{strip, Compiler, Func, R, Ty};

/// So many elements, also those of the arrays in it.
const LONG: usize = 1000;

/// The text and all elements of literals, by where they start, and how many
/// elements are left there.
#[derive(Default)]
pub(super) struct Lists(HashMap<u32, (String, ast::ArrayLit, usize)>);

impl Lists {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn quote(s: &ast::Str, out: &mut String) {
    out.push('"');
    for c in char::decode_utf16(s.value.to_ill_formed_utf16()) {
        match c {
            Ok(c @ ('"' | '\\')) => out.extend(['\\', c]),
            Ok(c) if c >= ' ' => out.push(c),
            Ok(c) => out.push_str(&format!("\\u{:04x}", c as u32)),
            Err(e) => out.push_str(&format!("\\u{:04x}", e.unpaired_surrogate())),
        }
    }
    out.push('"');
}

/// Appends `e` to `out` and what kind of value it is to `kind`. `None` if it
/// is something that JSON has not.
fn write(e: &ast::Expr, out: &mut String, kind: &mut String, n: &mut usize) -> Option<()> {
    *n += 1;
    match strip(e) {
        ast::Expr::Lit(ast::Lit::Str(s)) => {
            kind.push('s');
            quote(s, out);
        }
        ast::Expr::Lit(ast::Lit::Num(x)) if x.value.is_finite() => {
            kind.push('n');
            out.push_str(&format!("{:?}", x.value));
        }
        ast::Expr::Unary(u) if u.op == ast::UnaryOp::Minus && matches!(strip(&u.arg), ast::Expr::Lit(ast::Lit::Num(_))) => {
            out.push('-');
            write(&u.arg, out, kind, n)?;
            *n -= 1;
        }
        ast::Expr::Lit(ast::Lit::Bool(b)) => {
            kind.push('b');
            out.push_str(if b.value { "true" } else { "false" });
        }
        ast::Expr::Lit(ast::Lit::Null(_)) => {
            kind.push('0');
            out.push_str("null");
        }
        // In JavaScript, by `untyped.rs`.
        ast::Expr::TsAs(a) if strip(&a.expr).is_array() && matches!(&*a.type_ann, ast::TsType::TsArrayType(t) if matches!(&*t.elem_type, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword)) => {
            kind.push('*');
            write(&a.expr, out, kind, n)?;
            *n -= 1;
        }
        ast::Expr::Array(a) => {
            let mut kinds = Vec::new();
            out.push('[');
            for (i, el) in a.elems.iter().enumerate() {
                let el = el.as_ref().filter(|el| el.spread.is_none())?;
                if i > 0 {
                    out.push(',');
                }
                let mut one = String::new();
                write(&el.expr, out, &mut one, n)?;
                if !kinds.contains(&one) {
                    kinds.push(one);
                }
            }
            out.push(']');
            kinds.sort();
            kind.push('[');
            kinds.iter().for_each(|k| kind.push_str(k));
            kind.push(']');
        }
        _ => return None,
    }
    Some(())
}

impl VisitMut for Lists {
    fn visit_mut_array_lit(&mut self, a: &mut ast::ArrayLit) {
        let (mut out, mut n, mut seen, mut few) = (String::from("["), 0, HashSet::new(), Vec::new());
        // Numbers alone are fast to compile, and a long list has many
        // elements of its own.
        for el in &a.elems {
            let mut kind = String::new();
            let written = match el {
                Some(el) if el.spread.is_none() => write(&el.expr, &mut out, &mut kind, &mut n),
                _ => None,
            };
            if written.is_none() {
                return a.visit_mut_children_with(self);
            }
            out.push(',');
            if seen.insert(kind) {
                few.push(el.clone());
            }
        }
        if n < LONG || seen.iter().all(|k| k == "n") || a.span.is_dummy() {
            return;
        }
        out.pop();
        out.push(']');
        let left = few.len();
        let all = std::mem::replace(&mut a.elems, few);
        self.0.insert(a.span.lo.0, (out, ast::ArrayLit { span: a.span, elems: all }, left));
    }
}

pub(super) fn rewrite(body: &mut Vec<ast::ModuleItem>) -> Lists {
    let mut lists = Lists::default();
    body.visit_mut_with(&mut lists);
    lists
}

impl<'a> Compiler<'a> {
    /// The elements of `a` if it is one of those lists, and whether they are
    /// on the stack as a `ty` now.
    pub(super) fn long_list(&mut self, func: &mut Func, a: &ast::ArrayLit, ty: Ty) -> R<Option<Option<&'a ast::ArrayLit>>> {
        if a.span.is_dummy() {
            return Ok(None);
        }
        let Some((json, all, left)) = self.long_lists.0.get(&a.span.lo.0) else { return Ok(None) };
        // Another that was made here can start at the same place.
        if a.span != all.span || a.elems.len() != *left || !a.elems.iter().all(|e| all.elems.contains(e)) {
            return Ok(None);
        }
        let member = ast::MemberExpr { span: a.span, obj: Box::new(ident("JSON", a.span)), prop: ast::MemberProp::Ident(ast::IdentName::new("parse".into(), a.span)) };
        let call = ast::Expr::Call(ast::CallExpr { span: a.span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(member))), args: vec![arg(text(json, a.span))], ..Default::default() });
        if self.reads(ty) {
            self.read_as(func, ty, text(json, a.span))?;
            return Ok(Some(None));
        }
        let Ty::Arr(k) = ty else { return Ok(Some(Some(all))) };
        if self.is_unknown(self.elem(k)) {
            self.expr(func, &call)?;
            self.take(func, ty);
            return Ok(Some(None));
        }
        Ok(Some(Some(all)))
    }
}
