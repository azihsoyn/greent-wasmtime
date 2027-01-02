//! `return` outside all functions of a CommonJS file, which Node runs as a
//! function: the statements from the first one that has such a `return` on are
//! put in a block, and the `return` leaves that block.
//!
//! This changes the text, as `base.rs` goes on from that. What the block
//! declares stays visible to the whole file: functions go to its end, and
//! `let`, `const` and `class` become `var`.

use swc_common::{BytePos, Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{noop_visit_type, Visit, VisitWith};

const LABEL: &str = "file$end";

/// The places of the `return`s, and of what they give.
#[derive(Default)]
struct Returns(Vec<(Span, Option<Span>)>);

impl Visit for Returns {
    noop_visit_type!();
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_expr(&mut self, _: &ast::Expr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.0.push((r.span, r.arg.as_ref().map(|a| a.span())));
    }
}

/// The text of a file with `var exports = module.exports = f`, which declares
/// the parameter of that function again, as `exports = module.exports = f`.
pub(super) fn exports_again(m: &ast::Module, text: &str, start: BytePos) -> Option<String> {
    fn of_module(e: &ast::Expr) -> bool {
        let is = |m: &ast::MemberExpr| m.obj.is_ident_ref_to("module") && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "exports");
        match e {
            ast::Expr::Member(m) => is(m),
            ast::Expr::Assign(a) => a.op == ast::AssignOp::Assign && matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if is(m)),
            _ => false,
        }
    }
    let at = m.body.iter().find_map(|i| match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.kind == ast::VarDeclKind::Var => match &v.decls[..] {
            [ast::VarDeclarator { name: ast::Pat::Ident(n), init: Some(e), .. }] if &*n.id.sym == "exports" && of_module(e) => Some((v.span.lo.0 - start.0) as usize),
            _ => None,
        },
        _ => None,
    })?;
    Some(format!("{}   {}", &text[..at], text[at..].strip_prefix("var")?))
}

/// The new text of a file, or nothing if it has no such `return`.
pub(super) fn rewrite(m: &ast::Module, text: &str, start: BytePos) -> Option<String> {
    if m.body.iter().any(|i| matches!(i, ast::ModuleItem::ModuleDecl(_))) {
        return None;
    }
    let statements = || m.body.iter().filter_map(|i| i.as_stmt());
    let mut all = Returns::default();
    m.visit_with(&mut all);
    let first = all.0.first()?.0;
    let from = statements().find(|s| s.span().hi >= first.hi)?.span().lo;
    let at = |p: BytePos| (p.0 - start.0) as usize;
    let of = |s: Span| &text[at(s.lo)..at(s.hi)];
    // What is put in place of what, in order.
    let mut edits: Vec<(usize, usize, String)> = vec![(at(from), at(from), format!("{LABEL}: {{ "))];
    let mut moved = String::new();
    for s in statements().filter(|s| s.span().lo >= from) {
        let (lo, hi) = (at(s.span().lo), at(s.span().hi));
        match s {
            ast::Stmt::Decl(ast::Decl::Fn(_)) => {
                moved.push('\n');
                moved.push_str(of(s.span()));
                // Later statements stay on their lines.
                edits.push((lo, hi, "\n".repeat(of(s.span()).matches('\n').count())));
            }
            ast::Stmt::Decl(ast::Decl::Var(v)) if v.kind != ast::VarDeclKind::Var => {
                let word = if v.kind == ast::VarDeclKind::Let { "let" } else { "const" };
                edits.push((lo, lo + word.len(), "var".into()));
            }
            ast::Stmt::Decl(ast::Decl::Class(c)) => {
                edits.push((lo, lo, format!("var {} = ", c.ident.sym)));
                edits.push((hi, hi, ";".into()));
            }
            _ => {}
        }
    }
    for (span, value) in all.0 {
        let value = value.map_or(String::new(), |v| format!("({}); ", of(v)));
        edits.push((at(span.lo), at(span.hi), format!("{{ {value}break {LABEL}; }}")));
    }
    edits.sort_by_key(|e| (e.0, e.1));
    let (mut out, mut done) = (String::with_capacity(text.len() + 64), 0);
    for (lo, hi, new) in edits {
        out.push_str(&text[done..lo]);
        out.push_str(&new);
        done = hi;
    }
    out.push_str(&text[done..]);
    out.push_str("\n}");
    out.push_str(&moved);
    out.push('\n');
    Some(out)
}
