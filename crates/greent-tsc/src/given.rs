//! `const { x, y } = p || {};` of a parameter `p: T`. If a `T` is never `null`
//! or `undefined`, the value is always `p`, and `x` has the type that it has
//! there. The compiler has one type for a `T` and a `T | null`, so the type
//! that the program wrote says it: `__given(p || {}, null as T)`.

use std::collections::{HashMap, HashSet};

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::nested::direct;
use super::{strip, strip_ts, Compiler, Func, Ty, R};

const GIVEN: &str = "__given";

/// The parameters of each function around, with the types they say, and the
/// other names that hide them.
#[derive(Default)]
struct Params(Vec<HashMap<String, Option<ast::TsType>>>);

impl Params {
    fn within<'p>(&mut self, pats: impl Iterator<Item = &'p ast::Pat>, n: &mut impl VisitMutWith<Self>) {
        let mut names = HashMap::new();
        for p in pats {
            match p {
                ast::Pat::Ident(i) if !i.id.optional => _ = names.insert(i.id.sym.to_string(), i.type_ann.as_ref().map(|t| (*t.type_ann).clone())),
                p => names.extend(super::nested::heads(p).into_iter().map(|n| (n, None))),
            }
        }
        self.0.push(names);
        n.visit_mut_children_with(self);
        self.0.pop();
    }
}

fn is_empty(e: &ast::Expr) -> bool {
    matches!(strip(e), ast::Expr::Object(o) if o.props.is_empty())
}

impl VisitMut for Params {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let params: Vec<ast::Pat> = f.params.iter().map(|p| p.pat.clone()).collect();
        self.within(params.iter(), f);
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        let params: Vec<ast::Pat> = c.params.iter().filter_map(|p| if let ast::ParamOrTsParamProp::Param(p) = p { Some(p.pat.clone()) } else { None }).collect();
        self.within(params.iter(), c);
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        let params = f.params.clone();
        self.within(params.iter(), f);
    }
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        self.0.push(direct(stmts.iter()).into_iter().map(|n| (n, None)).collect());
        stmts.visit_mut_children_with(self);
        self.0.pop();
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        d.visit_mut_children_with(self);
        let (ast::Pat::Object(_), Some(init)) = (&d.name, &mut d.init) else { return };
        let ast::Expr::Bin(b) = strip(init) else { return };
        let (true, ast::Expr::Ident(p)) = (matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) && is_empty(&b.right), strip(&b.left)) else { return };
        let Some(Some(t)) = self.0.iter().rev().find_map(|s| s.get(&*p.sym)) else { return };
        let span = b.span;
        let none = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span }))), type_ann: Box::new(t.clone()) });
        **init = super::this::call(GIVEN, vec![ast::Expr::Bin(b.clone()), none], span);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    m.visit_mut_with(&mut Params::default());
}

impl Compiler<'_> {
    /// Whether a value of the written type `t` is always an object.
    fn always_object(&self, t: &ast::TsType, seen: &mut HashSet<String>) -> bool {
        use ast::TsUnionOrIntersectionType as U;
        match strip_ts(t) {
            ast::TsType::TsTypeLit(_) => true,
            ast::TsType::TsUnionOrIntersectionType(U::TsUnionType(u)) => u.types.iter().all(|t| self.always_object(t, seen)),
            ast::TsType::TsUnionOrIntersectionType(U::TsIntersectionType(u)) => u.types.iter().any(|t| self.always_object(t, seen)),
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(n), type_params, .. }) => {
                if matches!(&*n.sym, "Readonly" | "Partial" | "Required") {
                    return matches!(type_params.as_ref().map(|p| &p.params[..]), Some([t]) if self.always_object(t, seen));
                }
                match self.aliases.get(&*n.sym) {
                    Some(a) => seen.insert(n.sym.to_string()) && self.always_object(&a.type_ann, seen),
                    None => self.class_ids.contains_key(&*n.sym) || self.generic_classes.contains_key(&*n.sym) || self.generic_objects.contains_key(&*n.sym),
                }
            }
            _ => false,
        }
    }

    /// `__given(p || {}, null as T)`
    pub(super) fn given_object(&mut self, func: &mut Func, c: &ast::CallExpr, hint: Option<Ty>) -> R<Ty> {
        let (ast::Expr::Bin(b), ast::Expr::TsAs(t)) = (&*c.args[0].expr, &*c.args[1].expr) else { unreachable!("made by `Params`") };
        if self.always_object(&t.type_ann, &mut HashSet::new()) {
            return self.expr_raw(func, &b.left).map(|t| t.0);
        }
        self.expr_hint(func, &c.args[0].expr, hint)
    }
}
