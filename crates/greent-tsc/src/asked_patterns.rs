//! `s.split(x)`, `s.replace(x, y)` and the like on the common base, where the
//! program has an object with a method `[Symbol.split]` or `[Symbol.replace]`:
//! the library asks `x` for it as the program runs. The same for what
//! `xs.concat(x)` does with `[Symbol.isConcatSpreadable]`.

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::{primitives::has_key, strip};

const KEYS: [(&str, &[&str]); 6] = [
    ("@@:Symbol.match", &["match"]),
    ("@@:Symbol.matchAll", &["matchAll"]),
    ("@@:Symbol.search", &["search"]),
    ("@@:Symbol.replace", &["replace", "replaceAll"]),
    ("@@:Symbol.split", &["split"]),
    ("@@:Symbol.isConcatSpreadable", &["concat"]),
];

struct Asks(Vec<&'static str>);

impl VisitMut for Asks {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(f) else { return };
        let Some(method) = self.0.iter().find(|m| ***m == *p.sym) else { return };
        let span = c.span;
        if *method == "concat" {
            // Those of strings are not asked, but this gives them back.
            for a in c.args.iter_mut().filter(|a| a.spread.is_none()) {
                a.expr = Box::new(super::this::call("__concatenated", vec![(*a.expr).clone()], span));
            }
            return;
        }
        let known = |e: &ast::Expr| matches!(strip(e), ast::Expr::Lit(_) | ast::Expr::Tpl(_));
        let args = match &c.args[..] {
            [x] if x.spread.is_none() && !known(&x.expr) => vec![(*x.expr).clone()],
            [x, y] if x.spread.is_none() && y.spread.is_none() && !known(&x.expr) => vec![(*x.expr).clone(), (*y.expr).clone()],
            _ => return,
        };
        let first = vec![(**obj).clone(), super::records::text(method, span)];
        let ast::Expr::Call(asked) = super::this::call("__patterned", first.into_iter().chain(args).collect(), span) else { return };
        *c = asked;
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    if !super::base::on() {
        return;
    }
    let found: Vec<&str> = KEYS.iter().filter(|(k, _)| has_key(files, k)).flat_map(|(_, m)| m.iter().copied()).collect();
    if !found.is_empty() {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Asks(found.clone())));
    }
}
