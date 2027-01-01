//! `class Up extends Command { exec(a: string) {} }`, where `Command` has
//! `exec(...a: string[])`: the method takes the list too, and its parameters
//! are variables that begin with the elements.

use std::collections::HashMap;

use swc_common::Spanned;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::prop_name;

/// The type of the list, by the method's name, and what the class extends.
type Lists = (HashMap<String, ast::RestPat>, Option<String>);

fn lists(c: &ast::Class) -> Lists {
    let mut found = HashMap::new();
    for m in &c.body {
        let ast::ClassMember::Method(m) = m else { continue };
        if let ([ast::Param { pat: ast::Pat::Rest(r), .. }], Some(name), false) = (&m.function.params[..], prop_name(&m.key), m.is_static) {
            if r.type_ann.is_some() {
                found.insert(name, r.clone());
            }
        }
    }
    (found, c.super_class.as_deref().and_then(|e| e.as_ident()).map(|i| i.sym.to_string()))
}

struct Overrides(HashMap<String, Lists>);

impl VisitMut for Overrides {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        let own = classes(all.iter().filter_map(|s| s.as_decl()));
        if own.is_empty() {
            return all.visit_mut_children_with(self);
        }
        let mut inner = self.0.clone();
        inner.extend(own);
        all.visit_mut_children_with(&mut Overrides(inner));
    }

    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        c.visit_mut_children_with(self);
        let Some(parent) = c.super_class.as_deref().and_then(|e| e.as_ident()) else { return };
        for m in &mut c.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let Some(name) = prop_name(&m.key).filter(|_| !m.is_static && m.kind == ast::MethodKind::Method && m.function.type_params.is_none()) else { continue };
            let (mut at, mut list) = (Some(parent.sym.to_string()), None);
            // A class cannot be above itself, but a wrong program can say so.
            for _ in 0..64 {
                let Some((own, next)) = at.as_ref().and_then(|n| self.0.get(n)) else { break };
                list = own.get(&name);
                if list.is_some() {
                    break;
                }
                at = next.clone();
            }
            let f = &mut *m.function;
            let plain = |p: &ast::Param| matches!(&p.pat, ast::Pat::Ident(i) if i.type_ann.is_some());
            let (Some(list), Some(body), true) = (list, &mut f.body, f.params.iter().all(plain)) else { continue };
            let span = m.span;
            let given = ast::Ident::new_no_ctxt("%given".into(), span);
            let mut first = Vec::new();
            for (i, p) in f.params.iter().enumerate() {
                let ast::Pat::Ident(name) = &p.pat else { unreachable!("just checked") };
                let index = Box::new(ast::Expr::Lit(ast::Lit::Num((i as f64).into())));
                let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: index });
                let value = Box::new(ast::Expr::Member(ast::MemberExpr { span: p.span(), obj: Box::new(ast::Expr::Ident(given.clone())), prop }));
                let mut ty = name.type_ann.clone().expect("just checked").type_ann;
                if name.optional {
                    let none = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsUndefinedKeyword }));
                    ty = Box::new(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(ast::TsUnionType { span, types: vec![ty, none] })));
                }
                let init = Some(Box::new(ast::Expr::TsAs(ast::TsAsExpr { span, expr: value, type_ann: ty })));
                let d = ast::VarDeclarator { span, name: ast::Pat::Ident(name.id.clone().into()), init, definite: false };
                first.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() }))));
            }
            body.stmts.splice(0..0, first);
            let pat = ast::Pat::Rest(ast::RestPat { arg: Box::new(ast::Pat::Ident(given.into())), ..list.clone() });
            f.params = vec![ast::Param { span, decorators: Vec::new(), pat }];
        }
    }
}

/// The classes among these declarations.
fn classes<'a>(all: impl Iterator<Item = &'a ast::Decl>) -> HashMap<String, Lists> {
    all.filter_map(|d| d.as_class()).map(|c| (c.ident.sym.to_string(), lists(&c.class))).collect()
}

/// For a file of TypeScript.
pub(super) fn rewrite(m: &mut ast::Module) {
    let all = classes(m.body.iter().filter_map(|i| match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => Some(d),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => Some(&e.decl),
        _ => None,
    }));
    m.visit_mut_with(&mut Overrides(all));
}

/// The types of the parameters that each method of a class has before a rest,
/// and whether it has one; and what the class extends.
pub(super) type Shapes = HashMap<String, (HashMap<String, Shape>, Option<String>)>;
/// The types of the parameters, whether there is a rest, and whether the method
/// gives a value of any type.
type Shape = (Vec<Option<Box<ast::TsTypeAnn>>>, bool, bool);

/// `pipe<T extends Writable>(to: T): T` of a class of Node's without its type
/// parameters, where a class in JavaScript has a method of this name, or JavaScript reads
/// it from a prototype.
pub(super) fn plain(body: &mut [ast::ModuleItem], scripts: &[Vec<ast::Stmt>]) {
    struct Any(Vec<String>);
    impl VisitMut for Any {
        fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
            match t {
                ast::TsType::TsTypeRef(r) if matches!(&r.type_name, ast::TsEntityName::Ident(i) if self.0.iter().any(|n| *n == *i.sym)) => {
                    *t = ast::TsType::TsKeywordType(ast::TsKeywordType { span: r.span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
                }
                t => t.visit_mut_children_with(self),
            }
        }
    }
    /// `m` in `Readable.prototype.m`.
    #[derive(Default)]
    struct Read(std::collections::HashSet<String>);
    impl Visit for Read {
        fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
            if let (ast::Expr::Member(of), ast::MemberProp::Ident(p)) = (super::strip(&m.obj), &m.prop) {
                if matches!(&of.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype") {
                    self.0.insert(p.sym.to_string());
                }
            }
            m.visit_children_with(self);
        }
    }
    let mut read = Read::default();
    scripts.iter().for_each(|s| s.visit_with(&mut read));
    let mut names = read.0;
    for s in scripts.iter().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        if c.class.super_class.is_some() {
            names.extend(c.class.body.iter().filter_map(|m| if let ast::ClassMember::Method(m) = m { prop_name(&m.key) } else { None }));
        }
    }
    for i in body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        for m in &mut c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            if m.function.type_params.is_some() && prop_name(&m.key).is_some_and(|n| names.contains(&n)) {
                let params = m.function.type_params.take().expect("just seen");
                m.function.visit_mut_with(&mut Any(params.params.iter().map(|p| p.name.sym.to_string()).collect()));
            }
        }
    }
}

/// `super.emit(...args)` as `super.emit(args[0], ...args.slice(1))`.
struct Supers<'s>(&'s dyn Fn(&str) -> Option<Shape>);

impl VisitMut for Supers<'_> {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::SuperProp(ast::SuperPropExpr { prop: ast::SuperProp::Ident(p), .. }) = &**f else { return };
        let [ast::ExprOrSpread { spread: Some(span), expr }] = &c.args[..] else { return };
        let (span, true) = (*span, expr.is_ident() && !expr.is_ident_ref_to("arguments")) else { return };
        let Some((types, true, _)) = (self.0)(&p.sym) else { return };
        let fixed = types.len();
        let number = |n: usize| Box::new(ast::Expr::Lit(ast::Lit::Num((n as f64).into())));
        let of = |prop| Box::new(ast::Expr::Member(ast::MemberExpr { span, obj: expr.clone(), prop }));
        let mut args: Vec<ast::ExprOrSpread> = (0..fixed).map(|n| super::records::arg(*of(ast::MemberProp::Computed(ast::ComputedPropName { span, expr: number(n) })))).collect();
        let slice = of(ast::MemberProp::Ident(ast::IdentName::new("slice".into(), span)));
        let rest = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(slice), args: vec![super::records::arg(*number(fixed))], ..Default::default() });
        args.push(ast::ExprOrSpread { spread: Some(span), expr: Box::new(rest) });
        c.args = args;
    }
}

/// `emit` gives a boolean, and one in JavaScript that gives nothing stands for
/// `false`.
struct Told;

impl VisitMut for Told {
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        r.arg = Some(match r.arg.take() {
            None => Box::new(ast::Expr::Lit(ast::Lit::Bool(false.into()))),
            Some(e) if e.is_call() || e.is_lit() => e,
            Some(e) => {
                let not = |arg| Box::new(ast::Expr::Unary(ast::UnaryExpr { span: r.span, op: ast::UnaryOp::Bang, arg }));
                not(not(e))
            }
        });
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// Those of the classes in Node's modules.
pub(super) fn shapes(body: &[ast::ModuleItem]) -> Shapes {
    let mut all = Shapes::new();
    for i in body {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i else { continue };
        let mut methods = HashMap::new();
        for m in &c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let Some(name) = prop_name(&m.key).filter(|_| !m.is_static && m.kind == ast::MethodKind::Method) else { continue };
            let rest = matches!(m.function.params.last(), Some(ast::Param { pat: ast::Pat::Rest(_), .. }));
            let types = m.function.params.iter().filter(|p| !p.pat.is_rest()).map(|p| match &p.pat {
                ast::Pat::Ident(i) => i.type_ann.clone().filter(|_| !i.id.optional),
                _ => None,
            });
            let of_any = |t: &ast::TsType| match t {
                ast::TsType::TsKeywordType(k) => matches!(k.kind, ast::TsKeywordTypeKind::TsAnyKeyword | ast::TsKeywordTypeKind::TsUnknownKeyword),
                ast::TsType::TsTypeRef(r) => matches!(&r.type_name, ast::TsEntityName::Ident(i) if m.function.type_params.as_ref().is_some_and(|p| p.params.iter().any(|p| p.name.sym == i.sym))),
                _ => false,
            };
            let gives = m.function.return_type.as_ref().is_some_and(|t| of_any(&t.type_ann));
            methods.insert(name, (types.collect(), rest, gives));
        }
        all.insert(c.ident.sym.to_string(), (methods, c.class.super_class.as_deref().and_then(|e| e.as_ident()).map(|i| i.sym.to_string())));
    }
    all
}

/// `class E extends EventEmitter { emit(...args) {} }` in JavaScript, where
/// Node's method takes more than a list: the method takes the same, and `args`
/// is a variable with all of it.
pub(super) fn of_node(files: &mut [Vec<ast::Stmt>], shapes: &Shapes) {
    let parents: HashMap<String, String> = files.iter().flatten().filter_map(|s| match s {
        ast::Stmt::Decl(ast::Decl::Class(c)) => Some((c.ident.sym.to_string(), c.class.super_class.as_deref()?.as_ident()?.sym.to_string())),
        _ => None,
    }).collect();
    let shape = |class: &str, name: &str| {
        let mut at = Some(class.to_string());
        for _ in 0..64 {
            let c = at?;
            match shapes.get(&c) {
                Some((methods, next)) => match methods.get(name) {
                    Some(s) => return Some(s.clone()),
                    None => at = next.clone(),
                },
                None => at = parents.get(&c).cloned(),
            }
        }
        None
    };
    let mut next = 0;
    for s in files.iter_mut().flatten() {
        let ast::Stmt::Decl(ast::Decl::Class(c)) = s else { continue };
        let class = c.ident.sym.to_string();
        if let Some(parent) = parents.get(&class) {
            c.class.visit_mut_with(&mut Supers(&|name| shape(parent, name)));
        }
        for m in &mut c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let Some(name) = prop_name(&m.key).filter(|_| !m.is_static && m.kind == ast::MethodKind::Method) else { continue };
            let f = &mut *m.function;
            let Some(body) = &mut f.body else { continue };
            // `pipe() { throw ...; }`
            if shape(&class, &name).is_some_and(|s| s.2) {
                let nothing = Box::new(super::records::ident("undefined", m.span));
                body.stmts.push(ast::Stmt::Return(ast::ReturnStmt { span: m.span, arg: Some(nothing) }));
            }
            let Some((types, rest, _)) = shape(&class, &name).filter(|s| !s.0.is_empty() || s.1 && !matches!(&f.params[..], [ast::Param { pat: ast::Pat::Rest(_), .. }])) else { continue };
            let fixed = types.len();
            let span = m.span;
            if name == "emit" {
                body.visit_mut_children_with(&mut Told);
                let no = Box::new(ast::Expr::Lit(ast::Lit::Bool(false.into())));
                body.stmts.push(ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(no) }));
            }
            let all = match &f.params[..] {
                [ast::Param { pat: ast::Pat::Rest(all), .. }] => all.arg.clone(),
                own => {
                    // `emit(name, data)` where Node has `emit(name, ...args)`.
                    let takes = own.len() - own.last().is_some_and(|p| p.pat.is_rest()) as usize;
                    let fits = takes == fixed && own.last().is_some_and(|p| p.pat.is_rest()) && own[..takes].iter().all(|p| p.pat.is_ident());
                    if !rest || fits {
                        continue;
                    }
                    let elems = own.iter().map(|p| Some(p.pat.clone())).collect();
                    Box::new(ast::Pat::Array(ast::ArrayPat { span, elems, optional: false, type_ann: None }))
                }
            };
            // The inference knows parameters by where they are.
            let mut id = |n: usize| {
                next += 1;
                let at = swc_common::BytePos(u32::MAX - 40_000_000 + next);
                ast::Ident::new_no_ctxt(format!("%r{n}").into(), swc_common::Span::new(at, at))
            };
            let ids: Vec<ast::Ident> = (0..fixed + rest as usize).map(&mut id).collect();
            let param = |pat: ast::Pat| ast::Param { span, decorators: Vec::new(), pat };
            f.params = ids[..fixed].iter().zip(types).map(|(i, type_ann)| param(ast::Pat::Ident(ast::BindingIdent { id: i.clone(), type_ann }))).collect();
            let value = |i: &ast::Ident| Some(super::records::arg(ast::Expr::Ident(i.clone())));
            let first = ast::Expr::Array(ast::ArrayLit { span, elems: ids[..fixed].iter().map(value).collect() });
            let more = match ids.get(fixed) {
                Some(i) => {
                    f.params.push(param(ast::Pat::Rest(ast::RestPat { span, dot3_token: span, arg: Box::new(ast::Pat::Ident(i.clone().into())), type_ann: None })));
                    ast::Expr::Ident(i.clone())
                }
                None => ast::Expr::Array(ast::ArrayLit { span, elems: Vec::new() }),
            };
            let init = Some(Box::new(super::this::call("__argumentsOf", vec![first, more], span)));
            let d = ast::VarDeclarator { span, name: *all, init, definite: false };
            body.stmts.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Let, decls: vec![d], ..Default::default() }))));
        }
    }
}
