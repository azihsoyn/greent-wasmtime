//! `tag\`...\`` in a JavaScript program that reads `strings.raw`: the strings
//! of each template are one array, which `__template` (`library.ts`) keeps
//! with the raw ones. Programs that do not read them get an array each time
//! (`desugar.rs`). In TypeScript, the strings of each template are always one
//! array, and `s.raw` is known by its type (`Compiler::member`).

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident, text};

fn is_raw(p: &ast::MemberProp) -> bool {
    matches!(p, ast::MemberProp::Ident(p) if &*p.sym == "raw")
}

/// `String.raw`
fn of_string(e: &ast::Expr) -> bool {
    matches!(e, ast::Expr::Member(m) if is_raw(&m.prop) && matches!(&*m.obj, ast::Expr::Ident(o) if &*o.sym == "String"))
}

#[derive(Default)]
struct Reads {
    raw: bool,
    tags: bool,
}

impl Visit for Reads {
    fn visit_tagged_tpl(&mut self, t: &ast::TaggedTpl) {
        self.tags |= !of_string(&t.tag);
        t.tpl.visit_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.raw |= is_raw(&m.prop);
        m.visit_children_with(self);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        // `hasOwnProperty.call(strings, "raw")`
        self.raw |= s.value.as_str() == Some("raw");
    }
    fn visit_object_pat_prop(&mut self, p: &ast::ObjectPatProp) {
        self.raw |= match p {
            ast::ObjectPatProp::KeyValue(p) => super::objects::prop_name(&p.key).as_deref() == Some("raw"),
            ast::ObjectPatProp::Assign(p) => &*p.key.sym == "raw",
            _ => false,
        };
        p.visit_children_with(self);
    }
}

struct Templates {
    made: Vec<ast::Stmt>,
    typed: bool,
}

fn call(callee: ast::Expr, args: Vec<ast::Expr>, span: swc_common::Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), args: args.into_iter().map(arg).collect(), ..Default::default() })
}

impl VisitMut for Templates {
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        // A method with the name `raw`.
        if let ast::Callee::Expr(f) = c {
            if let ast::Expr::Member(m) = &mut **f {
                return m.visit_mut_children_with(self);
            }
        }
        c.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let span = e.span();
        if of_string(e) {
            return;
        }
        match e {
            ast::Expr::Member(m) if is_raw(&m.prop) && !self.typed => {
                m.obj.visit_mut_with(self);
                *e = call(ident("__rawStrings", span), vec![(*m.obj).clone()], span);
            }
            ast::Expr::TaggedTpl(t) if !of_string(&t.tag) => {
                t.tag.visit_mut_with(self);
                t.tpl.visit_mut_with(self);
                let list = |f: &dyn Fn(&ast::TplElement) -> ast::Expr| {
                    ast::Expr::Array(ast::ArrayLit { span, elems: t.tpl.quasis.iter().map(|q| Some(arg(f(q)))).collect() })
                };
                let cooked = list(&|q| match &q.cooked {
                    Some(c) => ast::Expr::Lit(ast::Lit::Str(ast::Str { span: q.span, value: c.clone(), raw: None })),
                    None if self.typed => text(&q.raw, q.span),
                    None => ident("undefined", q.span),
                });
                let raw = list(&|q| text(&q.raw, q.span));
                let name = format!("%strings{}", t.tpl.span.lo.0);
                let init = Some(Box::new(call(ident(if self.typed { "__tagStrings" } else { "__template" }, span), vec![cooked, raw], span)));
                let id = ast::Ident::new_no_ctxt(name.as_str().into(), span);
                let d = ast::VarDeclarator { span, name: ast::Pat::Ident(id.into()), init, definite: false };
                self.made.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() }))));
                let mut args = vec![ident(&name, span)];
                args.extend(t.tpl.exprs.iter().map(|x| (**x).clone()));
                let types = t.type_params.take();
                *e = call((*t.tag).clone(), args, span);
                if let ast::Expr::Call(c) = e {
                    c.type_args = types;
                }
            }
            e => e.visit_mut_children_with(self),
        }
    }
}

/// `Object.defineProperties(strings, { raw: { value: raw } })`, which other
/// compilers write for a template, as `__template(strings, raw)`.
#[derive(Default)]
struct Compiled(bool);

impl VisitMut for Compiled {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = &*e else { return };
        let ([of, about], true) = (&c.args[..], super::is_member(&c.callee, "Object", "defineProperties")) else { return };
        let only = |e: &ast::Expr, name: &str| match super::strip(e) {
            ast::Expr::Object(o) => match &o.props[..] {
                [ast::PropOrSpread::Prop(p)] => match &**p {
                    ast::Prop::KeyValue(kv) if super::objects::prop_name(&kv.key).as_deref() == Some(name) => Some((*kv.value).clone()),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        };
        if let Some(raw) = only(&about.expr, "raw").and_then(|r| only(&r, "value")) {
            self.0 = true;
            *e = call(ident("__template", c.span), vec![(*of.expr).clone(), raw], c.span);
        }
    }
}

/// Keeps the raw strings of templates, if the program reads any.
pub(super) fn keep_raw(files: &mut [Vec<ast::Stmt>]) {
    let mut compiled = Compiled::default();
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut compiled));
    let mut reads = Reads { tags: compiled.0, ..Reads::default() };
    files.iter().for_each(|f| f.visit_with(&mut reads));
    if !reads.raw || !reads.tags {
        return;
    }
    let mut templates = Templates { made: Vec::new(), typed: false };
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut templates));
    if let Some(f) = files.first_mut() {
        f.splice(0..0, templates.made);
    }
}

/// Makes calls of the tagged templates of a file of TypeScript.
pub(super) fn calls(m: &mut ast::Module) {
    let mut templates = Templates { made: Vec::new(), typed: true };
    m.visit_mut_with(&mut templates);
    let at = m.body.iter().take_while(|i| matches!(i, ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(_)))).count();
    m.body.splice(at..at, templates.made.into_iter().map(ast::ModuleItem::Stmt));
}
