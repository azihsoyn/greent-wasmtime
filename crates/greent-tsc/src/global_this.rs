//! `(globalThis as { cache?: Map<string, number> }).cache`: the object has no
//! type here, so what the program keeps in it is in a record of the library.
//! `const g = globalThis as unknown as { db?: Db }` is followed to each `g.db`.

use std::collections::HashMap;

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::ident;

const KEPT: &str = "__globals";

fn is_global(e: &ast::Expr) -> bool {
    matches!(super::strip(e), ast::Expr::Ident(i) if matches!(&*i.sym, "globalThis" | "global"))
}

/// The type in `globalThis as T` and `globalThis as unknown as T`.
fn cast(e: &ast::Expr) -> Option<&ast::TsType> {
    let ast::Expr::TsAs(a) = super::strip(e) else { return None };
    (is_global(&a.expr) || cast(&a.expr).is_some()).then_some(&*a.type_ann)
}

/// The names that are used in another way than as `g.name`, or declared as
/// something else than such a cast.
#[derive(Default)]
struct Others(Vec<String>);

impl Visit for Others {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            let of = d.init.as_deref().filter(|_| v.kind == ast::VarDeclKind::Const).and_then(cast);
            if !matches!((&d.name, of), (ast::Pat::Ident(i), Some(_)) if i.type_ann.is_none()) {
                d.visit_with(self);
            }
        }
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if !(m.obj.is_ident() && m.prop.is_ident()) {
            m.visit_children_with(self);
        }
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0.push(i.sym.to_string());
    }
}

/// The types of the constants, by name and block.
struct Members(Vec<HashMap<String, Box<ast::TsType>>>);

/// The name and the type of `const g = globalThis as T`.
fn constant(s: &ast::Stmt) -> Option<(String, Box<ast::TsType>)> {
    let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { return None };
    let [d] = &v.decls[..] else { return None };
    let ast::Pat::Ident(i) = &d.name else { return None };
    let of = d.init.as_deref().filter(|_| v.kind == ast::VarDeclKind::Const && i.type_ann.is_none()).and_then(cast)?;
    Some((i.id.sym.to_string(), Box::new(of.clone())))
}

impl Members {
    /// Takes such constants out of a list of statements.
    fn enter<S: VisitWith<Others>>(&mut self, all: &mut Vec<S>, stmt: impl Fn(&S) -> Option<&ast::Stmt>) {
        let mut found: HashMap<String, Box<ast::TsType>> = all.iter().filter_map(|s| constant(stmt(s)?)).collect();
        if !found.is_empty() {
            let mut others = Others::default();
            all.iter().for_each(|s| s.visit_with(&mut others));
            found.retain(|n, _| !others.0.contains(n));
            all.retain(|s| !stmt(s).and_then(constant).is_some_and(|(n, _)| found.contains_key(&n)));
        }
        self.0.push(found);
    }

    /// The place in the record for `g.name`, and the type of what is there.
    fn place(&self, m: &ast::MemberExpr) -> Option<(ast::MemberExpr, Box<ast::TsType>)> {
        let ast::MemberProp::Ident(p) = &m.prop else { return None };
        let of = match super::strip(&m.obj) {
            // Node has none, but the program may store one.
            e if is_global(e) && matches!(&*p.sym, "document" | "window") => {
                Some(Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span: m.span, kind: ast::TsKeywordTypeKind::TsAnyKeyword })))
            }
            ast::Expr::Ident(i) => self.0.iter().rev().find_map(|b| b.get(&*i.sym)).cloned(),
            e => cast(e).map(|t| Box::new(t.clone())),
        }?;
        let span = m.span;
        let text = ast::Str { span: p.span, value: p.sym.as_str().into(), raw: None };
        let ty = if matches!(super::strip_ts(&of), ast::TsType::TsKeywordType(_)) {
            of
        } else {
            let index_type = Box::new(ast::TsType::TsLitType(ast::TsLitType { span, lit: ast::TsLit::Str(text.clone()) }));
            Box::new(ast::TsType::TsIndexedAccessType(ast::TsIndexedAccessType { span, readonly: false, obj_type: of, index_type }))
        };
        let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(ast::Expr::Lit(ast::Lit::Str(text))) });
        Some((ast::MemberExpr { span, obj: Box::new(ident(KEPT, span)), prop }, ty))
    }
}

/// `NonNullable<T>`.
fn there(ty: Box<ast::TsType>, span: Span) -> Box<ast::TsType> {
    if matches!(&*ty, ast::TsType::TsKeywordType(_)) {
        return ty;
    }
    Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef {
        span,
        type_name: ast::TsEntityName::Ident(ast::Ident::new_no_ctxt("NonNullable".into(), span)),
        type_params: Some(Box::new(ast::TsTypeParamInstantiation { span, params: vec![ty] })),
    }))
}

fn taken(e: ast::Expr, ty: Box<ast::TsType>, span: Span) -> ast::Expr {
    let e = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(e), type_ann: ty });
    ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(e) })
}

impl VisitMut for Members {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        self.enter(all, |s| Some(s));
        all.visit_mut_children_with(self);
        self.0.pop();
    }

    fn visit_mut_module_items(&mut self, all: &mut Vec<ast::ModuleItem>) {
        self.enter(all, |i| i.as_stmt());
        all.visit_mut_children_with(self);
        self.0.pop();
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Member(m) => {
                if let Some((place, ty)) = self.place(m) {
                    *e = taken(ast::Expr::Member(place), ty, m.span);
                    return;
                }
                // `g.db = new Db(); g.db.open()`: only a value that is there
                // has members.
                if let ast::Expr::Member(of) = super::strip(&m.obj) {
                    if let Some((place, ty)) = self.place(of) {
                        m.obj = Box::new(taken(ast::Expr::Member(place), there(ty, m.span), m.span));
                    }
                }
            }
            ast::Expr::Assign(a) if matches!(a.op, ast::AssignOp::Assign | ast::AssignOp::NullishAssign) => {
                let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return e.visit_mut_children_with(self) };
                if let Some((place, ty)) = self.place(m) {
                    let span = a.span;
                    a.right.visit_mut_with(self);
                    let value = taken((*a.right).clone(), ty.clone(), span);
                    let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(place));
                    let store = ast::Expr::Assign(ast::AssignExpr { span, op: a.op, left, right: Box::new(value) });
                    let ty = if a.op == ast::AssignOp::Assign { ty } else { there(ty, span) };
                    *e = taken(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(store) }), ty, span);
                    return;
                }
            }
            _ => {}
        }
        e.visit_mut_children_with(self);
    }

    fn visit_mut_expr_stmt(&mut self, s: &mut ast::ExprStmt) {
        s.visit_mut_children_with(self);
        // `g.x = 1;` gives nothing.
        if let ast::Expr::Paren(p) = &*s.expr {
            if let ast::Expr::TsAs(a) = &*p.expr {
                if let ast::Expr::Assign(store) = super::strip(&a.expr) {
                    if matches!(&store.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if matches!(&*m.obj, ast::Expr::Ident(i) if &*i.sym == KEPT)) {
                        s.expr = Box::new(ast::Expr::Assign(store.clone()));
                    }
                }
            }
        }
    }
}

/// `performance.mark("a")` as a call of the library's object; `now` is
/// compiled in place.
struct Clock;

/// Whether something is declared with that name here, besides in functions
/// and blocks.
fn declares_clock(n: &impl VisitWith<Declared>) -> bool {
    let mut found = Declared(false);
    n.visit_with(&mut found);
    found.0
}

struct Declared(bool);

impl Visit for Declared {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0 |= &*i.id.sym == "performance";
    }
    fn visit_import_decl(&mut self, i: &ast::ImportDecl) {
        self.0 |= i.specifiers.iter().any(|s| s.local().sym == "performance");
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_block_stmt(&mut self, _: &ast::BlockStmt) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

impl VisitMut for Clock {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        if !declares_clock(all) {
            all.visit_mut_children_with(self);
        }
    }
    fn visit_mut_module_items(&mut self, all: &mut Vec<ast::ModuleItem>) {
        if !declares_clock(all) {
            all.visit_mut_children_with(self);
        }
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        if !declares_clock(&f.params) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        if !declares_clock(&f.params) {
            f.visit_mut_children_with(self);
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            ast::Expr::Member(m) if is_now(m) => {}
            ast::Expr::Ident(i) if &*i.sym == "performance" => i.sym = "__performance".into(),
            _ => e.visit_mut_children_with(self),
        }
    }
}

fn is_now(m: &ast::MemberExpr) -> bool {
    matches!((&*m.obj, &m.prop), (ast::Expr::Ident(i), ast::MemberProp::Ident(p)) if &*i.sym == "performance" && &*p.sym == "now")
}

/// For a file of TypeScript.
pub(super) fn rewrite(m: &mut ast::Module) {
    #[derive(Default)]
    struct Named {
        global: bool,
        clock: bool,
    }
    impl Visit for Named {
        fn visit_ident(&mut self, i: &ast::Ident) {
            self.global |= matches!(&*i.sym, "globalThis" | "global");
            self.clock |= &*i.sym == "performance";
        }
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            if !is_now(m) {
                m.visit_children_with(self);
            }
        }
    }
    let mut named = Named::default();
    m.visit_with(&mut named);
    if named.clock {
        m.visit_mut_with(&mut Clock);
    }
    if named.global {
        m.visit_mut_with(&mut Members(Vec::new()));
    }
}
