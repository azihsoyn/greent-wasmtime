//! Files of JavaScript: writes the types that the source leaves out, before
//! anything else looks at it.
//!
//! What can hold anything is an `any`: parameters, results, variables and
//! fields, which a class gets for each `this.x = ...` in it. A variable is a
//! `number` if every value that is stored in it is one by its form. This
//! goes by names: two variables of a file with the same name are taken
//! together. The parameters of a function that is an argument are left to
//! the call, which may say what they are.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// Whether the file is JavaScript.
pub(super) fn is_javascript(name: &str) -> bool {
    [".js", ".mjs", ".cjs"].iter().any(|e| name.ends_with(e))
}

pub(super) fn add_types(module: &mut ast::Module) {
    let mut values = Values::default();
    module.visit_with(&mut values);
    let mut classes = Classes::default();
    module.visit_with(&mut classes);
    module.visit_mut_with(&mut Types { numbers: values.numbers(), classes: classes.0 });
}

fn keyword(kind: ast::TsKeywordTypeKind, span: Span) -> Box<ast::TsType> {
    Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind }))
}

fn ann(kind: ast::TsKeywordTypeKind, span: Span) -> Option<Box<ast::TsTypeAnn>> {
    Some(Box::new(ast::TsTypeAnn { span, type_ann: keyword(kind, span) }))
}

fn any(span: Span) -> Option<Box<ast::TsTypeAnn>> {
    ann(ast::TsKeywordTypeKind::TsAnyKeyword, span)
}

/// `any` for the type parameters that `name` needs.
fn anys(name: &str, span: Span) -> Box<ast::TsTypeParamInstantiation> {
    let n = if matches!(name, "Map" | "WeakMap") { 2 } else { 1 };
    let params = (0..n).map(|_| keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span)).collect();
    Box::new(ast::TsTypeParamInstantiation { span, params })
}

fn generic(name: &str, span: Span) -> Box<ast::TsType> {
    let type_name = ast::TsEntityName::Ident(ast::Ident::new_no_ctxt(name.into(), span));
    Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name, type_params: Some(anys(name, span)) }))
}

fn any_array(span: Span) -> Option<Box<ast::TsTypeAnn>> {
    let elem_type = keyword(ast::TsKeywordTypeKind::TsAnyKeyword, span);
    Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type })) }))
}

/// What is stored in the variables of each name: `None` if it is not known,
/// or the expressions that it is.
#[derive(Default)]
struct Values(HashMap<String, Option<Vec<ast::Expr>>>);

impl Values {
    fn store(&mut self, name: &str, value: Option<ast::Expr>) {
        let all = self.0.entry(name.to_string()).or_insert_with(|| Some(Vec::new()));
        match (all, value) {
            (Some(all), Some(v)) => all.push(v),
            (all, _) => *all = None,
        }
    }

    fn unknown(&mut self, pat: &ast::Pat) {
        struct Names<'a>(&'a mut Values);
        impl Visit for Names<'_> {
            fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
                self.0.store(&i.id.sym, None);
            }
            fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
                self.0.store(&p.key.id.sym, None);
            }
            fn visit_expr(&mut self, _: &ast::Expr) {}
        }
        pat.visit_with(&mut Names(self));
    }

    /// The names that only ever hold numbers.
    fn numbers(&self) -> HashSet<String> {
        let known = self.0.iter().filter(|(_, v)| v.as_ref().is_some_and(|v| !v.is_empty()));
        let mut numbers: HashSet<String> = known.map(|(n, _)| n.clone()).collect();
        loop {
            let is = |n: &String| self.0[n].iter().flatten().all(|e| is_number(e, &numbers));
            let left: HashSet<String> = numbers.iter().filter(|n| is(n)).cloned().collect();
            if left.len() == numbers.len() {
                return numbers;
            }
            numbers = left;
        }
    }
}

/// Whether `e` is a number whatever the variables but `numbers` hold.
fn is_number(e: &ast::Expr, numbers: &HashSet<String>) -> bool {
    use ast::BinaryOp as B;
    match e {
        ast::Expr::Lit(ast::Lit::Num(_)) | ast::Expr::Update(_) => true,
        ast::Expr::Paren(p) => is_number(&p.expr, numbers),
        ast::Expr::Ident(i) => numbers.contains(&*i.sym),
        ast::Expr::Unary(u) => matches!(u.op, ast::UnaryOp::Minus | ast::UnaryOp::Plus | ast::UnaryOp::Tilde),
        ast::Expr::Bin(b) => match b.op {
            B::Add | B::LogicalAnd | B::LogicalOr => is_number(&b.left, numbers) && is_number(&b.right, numbers),
            B::Sub | B::Mul | B::Div | B::Mod | B::Exp | B::BitAnd | B::BitOr | B::BitXor | B::LShift | B::RShift | B::ZeroFillRShift => true,
            _ => false,
        },
        ast::Expr::Cond(c) => is_number(&c.cons, numbers) && is_number(&c.alt, numbers),
        ast::Expr::Assign(a) => a.op == ast::AssignOp::Assign && is_number(&a.right, numbers),
        ast::Expr::Call(c) => {
            let ast::Callee::Expr(f) = &c.callee else { return false };
            matches!(&**f, ast::Expr::Member(m) if matches!((&*m.obj, &m.prop), (ast::Expr::Ident(o), ast::MemberProp::Ident(p))
                if &*o.sym == "Math" || (&*o.sym == "Date" && &*p.sym == "now") || (&*o.sym == "performance" && &*p.sym == "now")))
        }
        _ => false,
    }
}

impl Visit for Values {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            match (&d.name, &d.init) {
                (ast::Pat::Ident(i), Some(e)) => self.store(&i.id.sym, Some((**e).clone())),
                (p, _) => self.unknown(p),
            }
        }
        v.visit_children_with(self);
    }

    fn visit_for_head(&mut self, h: &ast::ForHead) {
        match h {
            ast::ForHead::VarDecl(v) => v.decls.iter().for_each(|d| self.unknown(&d.name)),
            ast::ForHead::Pat(p) => self.unknown(p),
            ast::ForHead::UsingDecl(u) => u.decls.iter().for_each(|d| self.unknown(&d.name)),
        }
        h.visit_children_with(self);
    }

    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        use ast::AssignOp as A;
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => match a.op {
                A::Assign | A::AddAssign | A::AndAssign | A::OrAssign | A::NullishAssign => self.store(&i.id.sym, Some((*a.right).clone())),
                // The others give a number.
                _ => {}
            },
            ast::AssignTarget::Pat(p) => self.unknown(&p.clone().into()),
            _ => {}
        }
        a.visit_children_with(self);
    }

    fn visit_function(&mut self, f: &ast::Function) {
        f.params.iter().for_each(|p| self.unknown(&p.pat));
        f.visit_children_with(self);
    }

    fn visit_constructor(&mut self, f: &ast::Constructor) {
        for p in &f.params {
            if let ast::ParamOrTsParamProp::Param(p) = p {
                self.unknown(&p.pat);
            }
        }
        f.visit_children_with(self);
    }

    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        f.params.iter().for_each(|p| self.unknown(p));
        f.visit_children_with(self);
    }

    fn visit_catch_clause(&mut self, c: &ast::CatchClause) {
        c.param.iter().for_each(|p| self.unknown(p));
        c.visit_children_with(self);
    }

    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.store(&f.ident.sym, None);
        f.visit_children_with(self);
    }

    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.store(&c.ident.sym, None);
        c.visit_children_with(self);
    }
}

/// What each class has and stores: its parent, the names of its members, and
/// the names in `this.x = ...`, in order.
#[derive(Default)]
struct Classes(HashMap<String, (Option<String>, HashSet<String>, Vec<String>)>);

impl Classes {
    /// Whether a class that `name` extends has member `x`.
    fn inherits(&self, name: Option<&String>, x: &str) -> bool {
        let (mut at, mut seen) = (name.and_then(|n| self.0.get(n)).and_then(|c| c.0.clone()), 0);
        while let Some((parent, has, stored)) = at.as_ref().and_then(|n| self.0.get(n)) {
            if has.contains(x) || stored.iter().any(|s| s == x) {
                return true;
            }
            seen += 1;
            if seen > self.0.len() {
                return false;
            }
            at = parent.clone();
        }
        false
    }
}

/// The names stored in `this.x = ...`, but not in functions with their own
/// `this`.
#[derive(Default)]
struct Stored(Vec<String>);

impl Visit for Stored {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        m.visit_children_with(self);
    }

    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left {
            if let (ast::Expr::This(_), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) {
                if !self.0.iter().any(|n| *n == *p.sym) {
                    self.0.push(p.sym.to_string());
                }
            }
        }
        a.visit_children_with(self);
    }

    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

fn member_name(k: &ast::PropName) -> Option<String> {
    match k {
        ast::PropName::Ident(i) => Some(i.sym.to_string()),
        ast::PropName::Str(s) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// The names of the members that are declared, and those that are stored.
fn members(c: &ast::Class) -> (HashSet<String>, Vec<String>) {
    let (mut has, mut stored) = (HashSet::new(), Stored::default());
    for m in &c.body {
        match m {
            ast::ClassMember::Constructor(k) => k.body.iter().for_each(|b| b.visit_with(&mut stored)),
            ast::ClassMember::Method(m) if !m.is_static => {
                has.extend(member_name(&m.key));
                m.function.body.iter().for_each(|b| b.visit_with(&mut stored));
            }
            ast::ClassMember::ClassProp(p) if !p.is_static => {
                has.extend(member_name(&p.key));
                p.value.iter().for_each(|b| b.visit_with(&mut stored));
            }
            _ => {}
        }
    }
    (has, stored.0)
}

impl Visit for Classes {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let parent = match c.class.super_class.as_deref() {
            Some(ast::Expr::Ident(i)) => Some(i.sym.to_string()),
            _ => None,
        };
        let (has, stored) = members(&c.class);
        self.0.insert(c.ident.sym.to_string(), (parent, has, stored));
        c.visit_children_with(self);
    }
}

/// Whether a name is used.
struct Uses<'a> {
    name: &'a str,
    found: bool,
}

impl Visit for Uses<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.found |= *i.sym == *self.name;
    }
}

/// Whether a function returns a value.
#[derive(Default)]
struct Returns(bool);

impl Visit for Returns {
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.0 |= r.arg.is_some();
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

struct Types {
    numbers: HashSet<String>,
    classes: HashMap<String, (Option<String>, HashSet<String>, Vec<String>)>,
}

impl Types {
    fn param(&self, p: &mut ast::Pat) {
        let span = p.span();
        match p {
            ast::Pat::Ident(i) if i.type_ann.is_none() => i.type_ann = any(span),
            ast::Pat::Object(o) if o.type_ann.is_none() => o.type_ann = any(span),
            ast::Pat::Array(a) if a.type_ann.is_none() => a.type_ann = any(span),
            ast::Pat::Rest(r) if r.type_ann.is_none() => r.type_ann = any_array(span),
            ast::Pat::Assign(a) => self.param(&mut a.left),
            _ => {}
        }
    }

    /// The parameters and the result of a function that is no argument.
    fn function(&self, f: &mut ast::Function) {
        f.params.iter_mut().for_each(|p| self.param(&mut p.pat));
        let mut returns = Returns::default();
        f.body.iter().for_each(|b| b.visit_children_with(&mut returns));
        if f.return_type.is_some() {
            return;
        }
        let of = match (f.is_async, f.is_generator) {
            (true, true) => "AsyncGenerator",
            (false, true) => "Generator",
            (true, false) => "Promise",
            _ => {
                if returns.0 {
                    f.return_type = any(f.span);
                }
                return;
            }
        };
        let type_ann = generic(of, f.span);
        f.return_type = Some(Box::new(ast::TsTypeAnn { span: f.span, type_ann }));
    }

    fn class(&self, name: Option<&String>, c: &mut ast::Class) {
        let (has, stored) = members(c);
        let classes = Classes(self.classes.clone());
        let mut fields = Vec::new();
        for x in stored {
            if has.contains(&x) || classes.inherits(name, &x) {
                continue;
            }
            fields.push(ast::ClassMember::ClassProp(ast::ClassProp {
                span: c.span,
                key: ast::PropName::Ident(ast::IdentName::new(x.into(), c.span)),
                type_ann: any(c.span),
                ..Default::default()
            }));
        }
        c.body.splice(0..0, fields);
        for m in &mut c.body {
            match m {
                ast::ClassMember::ClassProp(p) if p.type_ann.is_none() => p.type_ann = any(p.span),
                ast::ClassMember::PrivateProp(p) if p.type_ann.is_none() => p.type_ann = any(p.span),
                ast::ClassMember::Constructor(k) => {
                    for p in &mut k.params {
                        if let ast::ParamOrTsParamProp::Param(p) = p {
                            self.param(&mut p.pat);
                        }
                    }
                }
                ast::ClassMember::Method(m) => self.function(&mut m.function),
                ast::ClassMember::PrivateMethod(m) => self.function(&mut m.function),
                _ => {}
            }
        }
    }

    /// An argument of a call: what it is called with may be known there.
    fn argument(&mut self, a: &mut ast::ExprOrSpread) {
        match &mut *a.expr {
            ast::Expr::Arrow(f) => f.visit_mut_children_with(self),
            ast::Expr::Fn(f) => f.function.visit_mut_children_with(self),
            e => e.visit_mut_with(self),
        }
    }
}

impl VisitMut for Types {
    fn visit_mut_fn_decl(&mut self, f: &mut ast::FnDecl) {
        self.function(&mut f.function);
        f.visit_mut_children_with(self);
    }

    fn visit_mut_fn_expr(&mut self, f: &mut ast::FnExpr) {
        self.function(&mut f.function);
        f.visit_mut_children_with(self);
    }

    fn visit_mut_method_prop(&mut self, m: &mut ast::MethodProp) {
        self.function(&mut m.function);
        m.visit_mut_children_with(self);
    }

    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        f.params.iter_mut().for_each(|p| self.param(p));
        f.visit_mut_children_with(self);
    }

    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.callee.visit_mut_with(self);
        c.args.iter_mut().for_each(|a| self.argument(a));
    }

    fn visit_mut_catch_clause(&mut self, c: &mut ast::CatchClause) {
        c.param.iter_mut().for_each(|p| self.param(p));
        c.visit_mut_children_with(self);
    }

    fn visit_mut_new_expr(&mut self, n: &mut ast::NewExpr) {
        if let (ast::Expr::Ident(i), None) = (&*n.callee, &n.type_args) {
            if matches!(&*i.sym, "Map" | "Set" | "WeakMap" | "WeakSet" | "Array" | "Promise") {
                n.type_args = Some(anys(&i.sym, n.span));
            }
        }
        n.callee.visit_mut_with(self);
        n.args.iter_mut().flatten().for_each(|a| self.argument(a));
    }

    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        let name = c.ident.sym.to_string();
        self.class(Some(&name), &mut c.class);
        c.visit_mut_children_with(self);
    }

    fn visit_mut_class_expr(&mut self, c: &mut ast::ClassExpr) {
        self.class(None, &mut c.class);
        c.visit_mut_children_with(self);
    }

    fn visit_mut_for_in_stmt(&mut self, f: &mut ast::ForInStmt) {
        f.right.visit_mut_with(self);
        f.body.visit_mut_with(self);
    }

    fn visit_mut_for_of_stmt(&mut self, f: &mut ast::ForOfStmt) {
        f.right.visit_mut_with(self);
        f.body.visit_mut_with(self);
    }

    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        for d in &mut v.decls {
            let span = d.span;
            let ast::Pat::Ident(i) = &mut d.name else { continue };
            if i.type_ann.is_some() {
                continue;
            }
            if self.numbers.contains(&*i.id.sym) {
                i.type_ann = ann(ast::TsKeywordTypeKind::TsNumberKeyword, span);
                continue;
            }
            // A constant is what its value is, but an object or array can
            // get more, and other, members.
            // A function that calls itself by the name needs its type first.
            let grows = match d.init.as_deref() {
                None | Some(ast::Expr::Object(_) | ast::Expr::Array(_)) => true,
                Some(f @ (ast::Expr::Arrow(_) | ast::Expr::Fn(_))) => {
                    let mut uses = Uses { name: &i.id.sym, found: false };
                    f.visit_with(&mut uses);
                    uses.found
                }
                _ => false,
            };
            if v.kind != ast::VarDeclKind::Const || grows {
                i.type_ann = any(span);
            }
        }
        v.visit_mut_children_with(self);
    }
}
