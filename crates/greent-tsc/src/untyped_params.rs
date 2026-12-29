//! `function sum(a, b)` without types in TypeScript: the parameters are `any`,
//! as without `noImplicitAny`. Those of a function that is given to another
//! one get their types there.
use swc_common::Span;
use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

/// How many functions and blocks are around the code.
#[derive(Default)]
pub(super) struct Untyped(usize);

/// Whether the function `e` calls itself by `name` and says nothing of what
/// it gives.
fn circular(e: &ast::Expr, name: &str) -> bool {
    let (none, gives) = match e {
        ast::Expr::Arrow(a) => (a.return_type.is_none(), match &*a.body {
            ast::ArrowFunctionBody::Expr(_) => true,
            ast::ArrowFunctionBody::FunctionBody(b) => super::desugar::returns_value(&b.stmts),
        }),
        ast::Expr::Fn(f) => (f.function.return_type.is_none(), f.function.body.as_ref().is_some_and(|b| super::desugar::returns_value(&b.stmts))),
        _ => return false,
    };
    none && gives && uses_outer(e, name)
}

/// Whether `n` uses `name`, and declares no variable of its own with it.
fn uses_outer<N>(n: &N, name: &str) -> bool
where
    N: swc_ecma_visit::VisitWith<Declares> + swc_ecma_visit::VisitWith<super::desugar::Uses>,
{
    let mut d = Declares(name.to_string(), false);
    n.visit_with(&mut d);
    !d.1 && super::desugar::uses(n, name)
}

struct Declares(String, bool);

impl swc_ecma_visit::Visit for Declares {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.1 |= *i.id.sym == *self.0;
    }
}

fn any(span: Span, list: bool) -> Option<Box<ast::TsTypeAnn>> {
    let any = Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword }));
    let type_ann = if list { Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: any })) } else { any };
    Some(Box::new(ast::TsTypeAnn { span, type_ann }))
}

fn typed(p: &mut ast::Pat) {
    match p {
        ast::Pat::Ident(b) if b.type_ann.is_none() && &*b.id.sym != "this" => b.type_ann = any(b.id.span, false),
        ast::Pat::Object(o) if o.type_ann.is_none() => o.type_ann = any(o.span, false),
        // `b = a + 1`, whose type is not that of a literal
        ast::Pat::Assign(a) if super::desugar::shown_type(&a.right).is_none() => typed(&mut a.left),
        ast::Pat::Rest(r) if r.type_ann.is_none() && matches!(&*r.arg, ast::Pat::Ident(_)) => r.type_ann = any(r.span, true),
        _ => {}
    }
}

fn function(f: &mut ast::Function) {
    f.params.iter_mut().for_each(|p| typed(&mut p.pat));
    if let (None, Some(body)) = (&f.return_type, &mut f.body) {
        returned(&mut body.stmts);
    }
}

fn arrow(a: &mut ast::ArrowExpr) {
    a.params.iter_mut().for_each(typed);
    if a.return_type.is_some() {
        return;
    }
    match &mut *a.body {
        ast::ArrowFunctionBody::Expr(e) => value(e),
        ast::ArrowFunctionBody::FunctionBody(b) => returned(&mut b.stmts),
    }
}

/// A function whose type nothing else says.
fn value(e: &mut ast::Expr) {
    match e {
        ast::Expr::Paren(p) => value(&mut p.expr),
        ast::Expr::Arrow(a) => arrow(a),
        ast::Expr::Fn(f) => function(&mut f.function),
        _ => {}
    }
}

/// `return (b) => a + b;`
fn returned(stmts: &mut [ast::Stmt]) {
    if let Some(ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })) = stmts.last_mut() {
        value(e);
    }
}

/// `x;`, `items = [];` and `table = {};` in a class, which are `any`, `any[]`
/// and a record of `any`.
fn field(p: &mut ast::ClassProp) {
    if p.type_ann.is_some() || p.is_static || p.declare || p.definite || p.is_abstract || !matches!(p.key, ast::PropName::Ident(_)) {
        return;
    }
    let list = match p.value.as_deref() {
        None => false,
        Some(ast::Expr::Lit(ast::Lit::Null(_))) => false,
        Some(ast::Expr::Array(a)) if a.elems.is_empty() => true,
        Some(ast::Expr::Object(o)) if o.props.is_empty() => {
            let member = ast::TsTypeElement::TsIndexSignature(ast::TsIndexSignature {
                span: p.span,
                readonly: false,
                is_static: false,
                params: vec![ast::TsFnParam::Ident(ast::BindingIdent {
                    id: ast::Ident::new_no_ctxt("key".into(), p.span),
                    type_ann: Some(Box::new(ast::TsTypeAnn {
                        span: p.span,
                        type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span: p.span, kind: ast::TsKeywordTypeKind::TsStringKeyword })),
                    })),
                })],
                type_ann: any(p.span, false),
            });
            let type_ann = Box::new(ast::TsType::TsTypeLit(ast::TsTypeLit { span: p.span, members: vec![member] }));
            p.type_ann = Some(Box::new(ast::TsTypeAnn { span: p.span, type_ann }));
            return;
        }
        _ => return,
    };
    p.type_ann = any(p.span, list);
}

/// What a constructor stores in the fields of `this`.
#[derive(Default)]
struct Stores(Vec<(String, ast::Expr)>);

impl swc_ecma_visit::Visit for Stores {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        use swc_ecma_visit::VisitWith;
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            let name = match &m.prop {
                ast::MemberProp::Ident(p) => p.sym.to_string(),
                ast::MemberProp::PrivateName(p) => format!("#{}", p.name),
                ast::MemberProp::Computed(_) => String::new(),
            };
            if m.obj.is_this() {
                self.0.push((name, (*a.right).clone()));
            }
        }
        a.right.visit_with(self);
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

/// `readonly #store;` with `this.#store = store` in the constructor: the field
/// has the type of the parameter.
fn stored(c: &mut ast::Class) {
    use swc_ecma_visit::VisitWith;
    let mut stores = Stores::default();
    let mut params: Vec<(String, Box<ast::TsType>)> = Vec::new();
    for m in &c.body {
        let ast::ClassMember::Constructor(k) = m else { continue };
        k.body.visit_with(&mut stores);
        for p in &k.params {
            let ast::ParamOrTsParamProp::Param(p) = p else { continue };
            let ast::Pat::Ident(b) = &p.pat else { continue };
            if let (Some(t), false) = (&b.type_ann, b.id.optional) {
                params.push((b.id.sym.to_string(), t.type_ann.clone()));
            }
        }
    }
    let of = |name: &str| {
        let mut found: Option<Box<ast::TsType>> = None;
        for (_, e) in stores.0.iter().filter(|s| s.0 == name) {
            let t = match super::strip(e) {
                ast::Expr::Ident(i) => params.iter().find(|p| p.0 == *i.sym).map(|p| p.1.clone())?,
                _ => return None,
            };
            if found.as_ref().is_some_and(|f| !swc_common::EqIgnoreSpan::eq_ignore_span(f, &t)) {
                return None;
            }
            found = Some(t);
        }
        found
    };
    for m in &mut c.body {
        let (name, span, none, ann) = match m {
            ast::ClassMember::ClassProp(p) if !p.is_static && !p.declare && !p.definite && !p.is_abstract && p.value.is_none() => match &p.key {
                ast::PropName::Ident(k) => (k.sym.to_string(), p.span, false, &mut p.type_ann),
                _ => continue,
            },
            ast::ClassMember::PrivateProp(p) if !p.is_static && !p.definite && p.value.is_none() => (format!("#{}", p.key.name), p.span, true, &mut p.type_ann),
            _ => continue,
        };
        if ann.is_none() {
            *ann = match of(&name) {
                Some(type_ann) => Some(Box::new(ast::TsTypeAnn { span, type_ann })),
                None if none => any(span, false),
                None => None,
            };
        }
    }
}

/// `const off = on(() => off());`: the type of `off` is known one compile
/// later, as that of a variable that gets its value after a function that uses
/// it (`Compiler::evolving_type`).
fn split(v: &mut ast::VarDecl) -> Option<ast::Stmt> {
    let [d] = v.decls.as_mut_slice() else { return None };
    let ast::Pat::Ident(b) = &d.name else { return None };
    let init = d.init.as_deref()?;
    let called = matches!(super::strip(init), ast::Expr::Call(_) | ast::Expr::New(_));
    if b.type_ann.is_some() || !called || super::desugar::shown_type(init).is_some() || !super::calls_later(init, &b.id.sym) {
        return None;
    }
    let (span, left) = (d.span, b.id.clone());
    let right = d.init.take()?;
    d.definite = true;
    v.kind = ast::VarDeclKind::Let;
    let set = ast::AssignExpr { span, op: ast::AssignOp::Assign, left: ast::BindingIdent::from(left).into(), right };
    Some(ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(ast::Expr::Assign(set)) }))
}

impl VisitMut for Untyped {
    fn visit_mut_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        stmts.visit_mut_children_with(self);
        for mut s in std::mem::take(stmts) {
            let set = if let ast::Stmt::Decl(ast::Decl::Var(v)) = &mut s { split(v) } else { None };
            stmts.push(s);
            stmts.extend(set);
        }
    }
    fn visit_mut_module_items(&mut self, items: &mut Vec<ast::ModuleItem>) {
        items.visit_mut_children_with(self);
        for mut i in std::mem::take(items) {
            let set = if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = &mut i { split(v) } else { None };
            items.push(i);
            items.extend(set.map(ast::ModuleItem::Stmt));
        }
    }
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        self.0 += 1;
        f.visit_mut_children_with(self);
        self.0 -= 1;
    }
    fn visit_mut_block_stmt(&mut self, b: &mut ast::BlockStmt) {
        self.0 += 1;
        b.visit_mut_children_with(self);
        self.0 -= 1;
    }
    fn visit_mut_arrow_expr(&mut self, a: &mut ast::ArrowExpr) {
        self.0 += 1;
        a.visit_mut_children_with(self);
        self.0 -= 1;
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        stored(c);
        c.visit_mut_children_with(self);
    }
    fn visit_mut_class_prop(&mut self, p: &mut ast::ClassProp) {
        field(p);
        p.visit_mut_children_with(self);
    }
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        function(&mut f.function);
        let body = f.function.body.as_ref().filter(|_| self.0 > 0 && f.function.return_type.is_none());
        if body.is_some_and(|b| super::desugar::returns_value(&b.stmts) && uses_outer(b, &f.ident.sym)) {
            f.function.return_type = any(f.function.span, false);
        }
        f.visit_mut_children_with(self);
    }
    fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
        if m.kind == ast::MethodKind::Method {
            function(&mut m.function);
        }
        m.visit_mut_children_with(self);
    }
    fn visit_mut_private_method(&mut self, m: &mut ast::PrivateMethod) {
        if m.kind == ast::MethodKind::Method {
            function(&mut m.function);
        }
        m.visit_mut_children_with(self);
    }
    fn visit_mut_constructor(&mut self, c: &mut ast::Constructor) {
        for p in &mut c.params {
            match p {
                ast::ParamOrTsParamProp::Param(p) => typed(&mut p.pat),
                // `constructor(public strict?) {}`
                ast::ParamOrTsParamProp::TsParamProp(ast::TsParamProp { param: ast::TsParamPropParam::Ident(b), .. }) if b.type_ann.is_none() => b.type_ann = any(b.id.span, false),
                _ => {}
            }
        }
        c.visit_mut_children_with(self);
    }
    // `const add = (a, b) => a + b`
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if matches!(&d.name, ast::Pat::Ident(b) if b.type_ann.is_none()) {
            d.init.as_deref_mut().into_iter().for_each(value);
            // In a function; at the top, `found` infers more.
            if let (true, ast::Pat::Ident(b), Some(init)) = (self.0 > 0, &d.name, d.init.as_deref_mut()) {
                if circular(init, &b.id.sym) {
                    match init {
                        ast::Expr::Arrow(a) => a.return_type = any(a.span, false),
                        ast::Expr::Fn(f) => f.function.return_type = any(f.function.span, false),
                        _ => {}
                    }
                }
            }
        }
        d.visit_mut_children_with(self);
    }
}
