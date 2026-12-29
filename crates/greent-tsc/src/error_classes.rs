//! Classes of errors as rxjs makes them, so that they work when compiled to
//! ES5:
//!
//! ```ts
//! interface Late extends Error { info: Info | null }
//! interface LateCtor { new (info?: Info): Late }
//! const Late: LateCtor = createErrorClass((_super) =>
//!   function LateImpl(this: any, info: Info | null = null) { _super(this); this.info = info; });
//! ```
//!
//! `createErrorClass` is known by what it does. Each becomes
//! `class Late extends Error { info: Info | null; constructor(...) { super(); ... } }`.

use std::collections::{HashMap, HashSet};

use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::strip;

fn named<'e>(e: &'e ast::Expr, name: &str) -> Option<&'e ast::Expr> {
    match strip(e) {
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == name => Some(strip(obj)),
        _ => None,
    }
}

fn is(e: &ast::Expr, name: &str) -> bool {
    matches!(strip(e), ast::Expr::Ident(i) if *i.sym == *name)
}

/// What a function that makes such classes does.
#[derive(Default)]
struct Does {
    /// `Error.call(x)`
    calls: bool,
    /// `f.prototype = Object.create(Error.prototype)`
    extends: Option<String>,
    /// `return f`
    gives: Vec<String>,
}

impl Visit for Does {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        self.calls |= super::is_member(&c.callee, "Error", "call");
        c.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let (ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), ast::Expr::Call(c)) = (&a.left, strip(&a.right)) {
            let prototype = matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype");
            let of_error = super::is_member(&c.callee, "Object", "create") && matches!(&c.args[..], [p] if named(&p.expr, "prototype").is_some_and(|e| is(e, "Error")));
            if let (ast::Expr::Ident(f), true, true) = (strip(&m.obj), prototype, of_error) {
                self.extends = Some(f.sym.to_string());
            }
        }
        a.visit_children_with(self);
    }
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.gives.extend(r.arg.iter().filter_map(|e| strip(e).as_ident()).map(|i| i.sym.to_string()));
    }
}

fn makes(f: &ast::Function) -> bool {
    let mut does = Does::default();
    f.body.visit_with(&mut does);
    f.params.len() == 1 && does.calls && does.extends.is_some_and(|f| does.gives == [f])
}

fn decl(i: &ast::ModuleItem) -> Option<&ast::Decl> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => Some(d),
        _ => None,
    }
}

/// How often a name is used.
struct Count<'n>(&'n str, usize);

impl Visit for Count<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.1 += usize::from(*i.sym == *self.0);
    }
}

type Interfaces<'b> = HashMap<&'b str, &'b ast::TsInterfaceDecl>;

fn class(d: &ast::VarDeclarator, makers: &HashSet<String>, interfaces: &Interfaces) -> Option<ast::ClassDecl> {
    let name = d.name.as_ident()?;
    let ast::Expr::Call(c) = strip(d.init.as_deref()?) else { return None };
    let ast::Callee::Expr(f) = &c.callee else { return None };
    if !strip(f).as_ident().is_some_and(|f| makers.contains(&*f.sym)) {
        return None;
    }
    let ([arg], own) = (&c.args[..], interfaces.get(&*name.id.sym)?) else { return None };
    let ast::Expr::Arrow(outer) = strip(&arg.expr) else { return None };
    let ([ast::Pat::Ident(sup)], ast::ArrowFunctionBody::Expr(made)) = (&outer.params[..], &*outer.body) else { return None };
    let ast::Expr::Fn(made) = strip(made) else { return None };
    let mut stmts = made.function.body.as_ref()?.stmts.clone();
    let mut params: Vec<ast::Param> = made.function.params.clone();
    if matches!(params.first(), Some(ast::Param { pat: ast::Pat::Ident(i), .. }) if &*i.id.sym == "this") {
        params.remove(0);
    }
    // `_super(this)`, the only use of it.
    let mut uses = Count(&sup.id.sym, 0);
    stmts.visit_with(&mut uses);
    // Defaults of parameters can be before it.
    let at = stmts.iter().position(|s| matches!(s, ast::Stmt::Expr(e) if matches!(&*e.expr, ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if is(f, &sup.id.sym)))))?;
    let first = stmts.remove(at);
    stmts.insert(0, first);
    let ast::Stmt::Expr(first) = &mut stmts[0] else { return None };
    let ast::Expr::Call(call) = &mut *first.expr else { return None };
    let calls = matches!(&call.callee, ast::Callee::Expr(f) if is(f, &sup.id.sym)) && matches!(&call.args[..], [a] if a.expr.is_this());
    if !calls || uses.1 != 1 {
        return None;
    }
    let span: Span = c.span;
    call.callee = ast::Callee::Super(ast::Super { span: call.span });
    call.args = Vec::new();
    // The types that the constructor's interface gives the parameters.
    let ctor = match name.type_ann.as_ref().map(|t| super::strip_ts(&t.type_ann)) {
        Some(ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. })) => interfaces.get(&*i.sym)?,
        _ => return None,
    };
    let [ast::TsTypeElement::TsConstructSignatureDecl(new)] = &ctor.body.body[..] else { return None };
    let null = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNullKeyword);
    for (p, q) in params.iter_mut().zip(&new.params) {
        let ast::TsFnParam::Ident(q) = q else { return None };
        let i = match &mut p.pat {
            ast::Pat::Ident(i) => i,
            ast::Pat::Assign(a) => a.left.as_mut_ident()?,
            _ => return None,
        };
        let own = match i.type_ann.as_ref().map(|t| super::strip_ts(&t.type_ann)) {
            Some(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u))) => u.types.iter().find(|t| null(t)).cloned(),
            _ => None,
        };
        let mut ann = q.type_ann.clone()?;
        if let Some(none) = own {
            let both = ast::TsUnionType { span, types: vec![ann.type_ann.clone(), none] };
            ann.type_ann = Box::new(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(both)));
        }
        i.type_ann = Some(ann);
    }
    let mut body = Vec::new();
    for m in &own.body.body {
        let ast::TsTypeElement::TsPropertySignature(p) = m else { return None };
        let ast::Expr::Ident(k) = &*p.key else { return None };
        if matches!(&*k.sym, "name" | "message" | "stack" | "cause") {
            continue;
        }
        let key = ast::PropName::Ident(ast::IdentName::new(k.sym.clone(), k.span));
        body.push(ast::ClassMember::ClassProp(ast::ClassProp { span: p.span, key, type_ann: p.type_ann.clone(), is_optional: p.optional, definite: !p.optional, ..Default::default() }));
    }
    let key = ast::PropName::Ident(ast::IdentName::new("constructor".into(), span));
    let block = ast::FunctionBody { span, stmts, ..Default::default() };
    let params = params.into_iter().map(ast::ParamOrTsParamProp::Param).collect();
    body.push(ast::ClassMember::Constructor(ast::Constructor { span, key, params, body: Some(block), ..Default::default() }));
    let super_class = Some(Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("Error".into(), span))));
    let class = Box::new(ast::Class { span, body, super_class, type_params: own.type_params.clone(), ..Default::default() });
    Some(ast::ClassDecl { ident: name.id.clone(), declare: false, class })
}

pub(super) fn rewrite(body: &mut Vec<ast::ModuleItem>) {
    let makers: HashSet<String> = body.iter().filter_map(decl).filter_map(|d| d.as_fn_decl()).filter(|f| makes(&f.function)).map(|f| f.ident.sym.to_string()).collect();
    if makers.is_empty() {
        return;
    }
    let interfaces: Interfaces = body.iter().filter_map(decl).filter_map(|d| d.as_ts_interface()).map(|i| (&*i.id.sym, &**i)).collect();
    let mut found = Vec::new();
    for (at, i) in body.iter().enumerate() {
        if let Some(ast::Decl::Var(v)) = decl(i) {
            if let [d] = &v.decls[..] {
                found.extend(class(d, &makers, &interfaces).map(|c| (at, c)));
            }
        }
    }
    let names: HashSet<String> = found.iter().map(|(_, c)| c.ident.sym.to_string()).collect();
    for (at, c) in found {
        body[at] = ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c)));
    }
    // The class is the type too, and nothing else calls what made it, as far
    // as every one of them was understood.
    body.retain(|i| !matches!(decl(i), Some(ast::Decl::TsInterface(i)) if names.contains(&*i.id.sym)));
    for name in makers {
        let mut uses = Count(&name, 0);
        body.iter().for_each(|i| i.visit_with(&mut uses));
        if uses.1 == 1 {
            body.retain(|i| !matches!(decl(i), Some(ast::Decl::Fn(f)) if *f.ident.sym == *name));
        }
    }
}
