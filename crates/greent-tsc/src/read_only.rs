//! `function show(xs: unknown[])` called with a `number[]`. The arrays differ
//! in how they hold their elements, so the function gets a copy. That is only
//! right if nothing can tell the two apart: the function reads the array, and
//! neither changes it nor keeps it.

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{Compiler, Func, Ty, R};

/// The methods that give nothing of the array itself.
const READS: [&str; 26] = [
    "at", "concat", "every", "filter", "find", "findIndex", "findLast", "findLastIndex", "flat", "flatMap", "forEach", "includes", "indexOf", "join",
    "lastIndexOf", "map", "reduce", "reduceRight", "slice", "some", "toReversed", "toSorted", "toSpliced", "toString", "with", "toLocaleString",
];

/// Whether the variable `name` is used in another way.
struct Uses<'n> {
    name: &'n str,
    /// The parameters that are arrays.
    arrays: Vec<String>,
    others: bool,
}

impl Uses<'_> {
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(super::strip(e), ast::Expr::Ident(i) if i.sym == *self.name)
    }
}

impl Visit for Uses<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.others |= i.sym == *self.name;
    }

    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            if let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f {
                // A callback with three parameters gets the array.
                let gets = |a: &ast::ExprOrSpread| match super::strip(&a.expr) {
                    ast::Expr::Arrow(f) => f.params.len() > 2 || f.params.iter().any(|p| matches!(p, ast::Pat::Rest(_))),
                    ast::Expr::Fn(_) => true,
                    _ => false,
                };
                let array = matches!(super::strip(obj), ast::Expr::Ident(i) if self.arrays.iter().any(|a| *a == *i.sym));
                if array && READS.contains(&&*p.sym) && !(self.is(obj) && c.args.iter().any(gets)) {
                    // These call it before they return.
                    if !self.is(obj) {
                        obj.visit_with(self);
                    }
                    for a in &c.args {
                        match super::strip(&a.expr) {
                            ast::Expr::Arrow(f) if !f.is_async => f.visit_children_with(self),
                            _ => a.visit_with(self),
                        }
                    }
                    return;
                }
                if self.is(obj) && READS.contains(&&*p.sym) && !c.args.iter().any(gets) {
                    c.args.visit_with(self);
                    return;
                }
            }
        }
        c.visit_children_with(self);
    }

    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        match &m.prop {
            ast::MemberProp::Ident(p) if self.is(&m.obj) && &*p.sym == "length" => {}
            ast::MemberProp::Computed(k) if self.is(&m.obj) => k.visit_with(self),
            _ => m.visit_children_with(self),
        }
    }

    // `xs[0] = 1`, `xs.length--` and `delete xs[0]` change it.
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            self.others |= self.is(&m.obj);
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        self.others |= matches!(super::strip(&u.arg), ast::Expr::Member(m) if self.is(&m.obj));
        u.visit_children_with(self);
    }
    fn visit_unary_expr(&mut self, u: &ast::UnaryExpr) {
        self.others |= u.op == ast::UnaryOp::Delete && matches!(super::strip(&u.arg), ast::Expr::Member(m) if self.is(&m.obj));
        u.visit_children_with(self);
    }

    fn visit_expr_or_spread(&mut self, a: &ast::ExprOrSpread) {
        if a.spread.is_none() || !self.is(&a.expr) {
            a.visit_children_with(self);
        }
    }

    fn visit_for_of_stmt(&mut self, f: &ast::ForOfStmt) {
        f.left.visit_with(self);
        if !self.is(&f.right) {
            f.right.visit_with(self);
        }
        f.body.visit_with(self);
    }

    // One that is kept could see a later change of the array.
    fn visit_function(&mut self, f: &ast::Function) {
        self.others |= mentions(f, self.name);
    }
    fn visit_class(&mut self, c: &ast::Class) {
        self.others |= mentions(c, self.name);
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.others |= mentions(f, self.name);
    }
}

fn mentions<'n, T: VisitWith<Named<'n>>>(what: &T, name: &'n str) -> bool {
    let mut named = Named { name, found: false };
    what.visit_children_with(&mut named);
    named.found
}

struct Named<'n> {
    name: &'n str,
    found: bool,
}

impl Visit for Named<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.found |= i.sym == *self.name;
    }
}

impl Compiler<'_> {
    /// Copies the array on the stack, a `got`, for parameter `i` of function
    /// `name` if that is an array of a wider type that is only read.
    pub(super) fn wide_copy_of(&mut self, func: &mut Func, span: Span, (name, i): (&str, usize), types: (Ty, Ty)) -> R<bool> {
        if !self.copies_items(types) {
            return Ok(false);
        }
        let all: Vec<&ast::Function> = self.decls.get(name).copied().into_iter().collect();
        self.copy_items(func, span, &all, i, types)
    }

    /// The same for the method that `key` names, `A.m`: also those of the
    /// classes that extend `A` only read it.
    pub(super) fn wide_copy_for(&mut self, func: &mut Func, span: Span, (key, i): (&str, usize), types: (Ty, Ty)) -> R<bool> {
        if !self.copies_items(types) {
            return Ok(false);
        }
        let Some((class, name)) = key.rsplit_once('.') else { return Ok(false) };
        let Some(&root) = self.class_ids.get(class) else { return Ok(false) };
        let all: Vec<&ast::Function> = (0..self.classes.len()).filter(|k| self.subclass(*k, root)).filter_map(|k| self.method_decl(k, name)).filter(|f| f.body.is_some()).collect();
        self.copy_items(func, span, &all, i, types)
    }

    /// Whether these are arrays of which one can hold the items of the other.
    fn copies_items(&self, (want, got): (Ty, Ty)) -> bool {
        let (Ty::Arr(to), Ty::Arr(from)) = (want, got) else { return false };
        if to == from || self.in_javascript {
            return false;
        }
        let (to, from) = (self.elem(to), self.elem(from));
        self.is_unknown(to) || self.is_unknown(from) || matches!(to, Ty::Union(u) if match from {
            Ty::Union(f) => self.members(f).iter().all(|m| self.members(u).contains(m)),
            _ => self.members(u).contains(&from),
        })
    }

    fn copy_items(&mut self, func: &mut Func, span: Span, all: &[&ast::Function], i: usize, (want, got): (Ty, Ty)) -> R<bool> {
        let reads = |f: &&ast::Function| {
            let (Some(ast::Pat::Ident(p)), Some(body), false, false) = (f.params.get(i).map(|p| &p.pat), &f.body, f.is_async, f.is_generator) else { return false };
            let array = |p: &ast::Param| match &p.pat {
                ast::Pat::Ident(p) if matches!(super::strip_ts(&p.type_ann.as_ref()?.type_ann), ast::TsType::TsArrayType(_) | ast::TsType::TsTypeOperator(_)) => Some(p.id.sym.to_string()),
                _ => None,
            };
            let mut uses = Uses { name: &p.id.sym, arrays: f.params.iter().filter_map(array).collect(), others: false };
            body.visit_with(&mut uses);
            f.params.iter().enumerate().filter(|(k, _)| *k != i).for_each(|(_, p)| p.visit_with(&mut uses));
            !uses.others
        };
        let Ty::Arr(to) = want else { return Ok(false) };
        if all.is_empty() || !all.iter().all(reads) {
            return Ok(false);
        }
        self.library_call_as(func, span, "__array_filterAs", got, Vec::new(), self.elem(to))?;
        Ok(true)
    }
}
