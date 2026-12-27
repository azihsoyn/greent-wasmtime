//! A generic function in another function, in TypeScript, that uses variables
//! of the function around it: `const wrap = <T>(x: T) => [x, n]` takes `n` as
//! a parameter, `<%0, T>(n: %0, x: T) => [x, n]`, and each `wrap(1)` becomes
//! `wrap(n, 1)`. Then nothing keeps it from the top level of its file. This is
//! done if the function is only called and the variables never change.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::nested::{Free, Rename};

/// Whether `name` is only called.
struct Called<'n> {
    name: &'n str,
    other: bool,
}

impl Visit for Called<'_> {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        match &c.callee {
            ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if *i.sym == *self.name) => {}
            f => f.visit_with(self),
        }
        c.args.visit_with(self);
        c.type_args.visit_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        // Its own name is no use.
        f.function.visit_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.other |= *i.sym == *self.name;
    }
}

struct Give<'n>(&'n str, &'n [String]);

impl VisitMut for Give<'_> {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if *i.sym == *self.0)) {
            let given = self.1.iter().map(|n| super::records::arg(super::records::ident(n, c.span)));
            c.args.splice(0..0, given);
            // `on<A>(x)` is `on<typeof hs, A>(hs, x)`.
            if let Some(t) = &mut c.type_args {
                let of = |n: &String| {
                    let expr_name = ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(n.as_str().into(), c.span)));
                    Box::new(ast::TsType::TsTypeQuery(ast::TsTypeQuery { span: c.span, expr_name, type_args: None }))
                };
                t.params.splice(0..0, self.1.iter().map(of));
            }
        }
    }
}

/// Gives the generic functions among `stmts` what they use of the names
/// `around` them. `changed` holds the names that are assigned to anywhere.
pub(super) fn close(stmts: &mut Vec<ast::Stmt>, around: &[HashSet<String>], changed: &HashSet<String>) {
    let functions: HashSet<String> = stmts.iter().filter_map(|s| if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s { Some(f) } else { None }).filter(|f| f.function.type_params.is_some()).map(|f| f.ident.sym.to_string()).collect();
    // The types and classes that are declared here move out too.
    let beside: HashSet<String> = stmts.iter().filter_map(|s| match s {
        ast::Stmt::Decl(ast::Decl::TsTypeAlias(t)) => Some(t.id.sym.to_string()),
        ast::Stmt::Decl(ast::Decl::TsInterface(t)) => Some(t.id.sym.to_string()),
        ast::Stmt::Decl(ast::Decl::Class(c)) => Some(c.ident.sym.to_string()),
        _ => None,
    }).collect();
    for at in 0..stmts.len() {
        let ast::Stmt::Decl(d @ ast::Decl::Fn(f)) = &stmts[at] else { continue };
        let Some(params) = &f.function.type_params else { continue };
        let (name, span) = (f.ident.sym.to_string(), f.function.span);
        let mut free = Free::default();
        d.visit_with(&mut free);
        let mut uses: Vec<String> = free.names.into_iter().filter(|n| *n != name && !beside.contains(n) && around.iter().any(|a| a.contains(n))).collect();
        uses.sort();
        let own: HashSet<&str> = params.params.iter().map(|p| &*p.name.sym).collect();
        let types = types_in(&f.function);
        // A type of the function around, a variable that changes, or another
        // of these functions, whose parameters are to change too.
        let not = |n: &String| changed.contains(n) || functions.contains(n) || types.contains(n) || own.contains(n.as_str());
        if uses.is_empty() || uses.iter().any(not) || f.function.is_generator {
            continue;
        }
        let new = format!("{name}%with");
        let mut trial = stmts.clone();
        trial.visit_mut_with(&mut Rename(&name, &new));
        let mut called = Called { name: &new, other: false };
        trial.visit_with(&mut called);
        if called.other {
            continue;
        }
        trial.visit_mut_with(&mut Give(&new, &uses));
        if let ast::Stmt::Decl(ast::Decl::Fn(f)) = &mut trial[at] {
            let ty = |i: usize| ast::Ident::new_no_ctxt(format!("%With{i}").into(), span);
            let param = |(i, n): (usize, &String)| {
                let of = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ty(i)), type_params: None });
                let type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(of) }));
                let id = ast::Ident::new_no_ctxt(n.as_str().into(), span);
                ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(ast::BindingIdent { id, type_ann }) }
            };
            f.function.params.splice(0..0, uses.iter().enumerate().map(param));
            let type_param = |i: usize| ast::TsTypeParam { span, name: ty(i), is_in: false, is_out: false, is_const: false, constraint: None, default: None };
            f.function.type_params.as_mut().expect("it is generic").params.splice(0..0, (0..uses.len()).map(type_param));
        }
        trial.visit_mut_with(&mut Rename(&new, &name));
        *stmts = trial;
    }
}

/// The names of the types that `f` names.
fn types_in(f: &ast::Function) -> HashSet<String> {
    #[derive(Default)]
    struct Types(HashSet<String>);
    impl Visit for Types {
        fn visit_ts_entity_name(&mut self, n: &ast::TsEntityName) {
            let mut n = n;
            while let ast::TsEntityName::TsQualifiedName(q) = n {
                n = &q.left;
            }
            if let ast::TsEntityName::Ident(i) = n {
                self.0.insert(i.sym.to_string());
            }
        }
    }
    let mut types = Types::default();
    f.visit_with(&mut types);
    types.0
}
