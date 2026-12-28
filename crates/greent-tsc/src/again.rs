//! `new (this.constructor as any)(a)` in a method: another instance of the
//! class that `this` is of. Each class that can be there gets a method that
//! makes one.

use std::collections::{BTreeSet, HashMap, HashSet};

use swc_common::{Span, DUMMY_SP};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::records::{arg, ident};

/// The method for `n` arguments.
fn method(n: usize) -> String {
    format!("__again{n}")
}

/// `this.constructor`, also in parentheses or with a cast.
fn is_own(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::Paren(p) => is_own(&p.expr),
        ast::Expr::TsAs(a) => is_own(&a.expr),
        ast::Expr::TsNonNull(a) => is_own(&a.expr),
        ast::Expr::Member(m) => m.obj.is_this() && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "constructor"),
        _ => false,
    }
}

/// How many arguments such a `new` has, if it is one.
fn made(e: &ast::Expr) -> Option<usize> {
    let ast::Expr::New(n) = e else { return None };
    let args = n.args.as_deref().unwrap_or(&[]);
    (is_own(&n.callee) && args.iter().all(|a| a.spread.is_none())).then_some(args.len())
}

/// The numbers of arguments in a class.
#[derive(Default)]
struct Found(BTreeSet<usize>);

impl Visit for Found {
    fn visit_expr(&mut self, e: &ast::Expr) {
        self.0.extend(made(e));
        e.visit_children_with(self);
    }
    // `this` is another one there.
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

struct Calls;

impl VisitMut for Calls {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let (Some(n), ast::Expr::New(new)) = (made(e), &mut *e) {
            let this = Box::new(ast::Expr::This(ast::ThisExpr { span: new.span }));
            let prop = ast::MemberProp::Ident(ast::IdentName::new(method(n).into(), new.span));
            let callee = ast::Expr::Member(ast::MemberExpr { span: new.span, obj: this, prop });
            *e = ast::Expr::Call(ast::CallExpr { span: new.span, callee: ast::Callee::Expr(Box::new(callee)), args: new.args.take().unwrap_or_default(), ..Default::default() });
        }
        e.visit_mut_children_with(self);
    }
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

fn any(span: Span) -> Box<ast::TsTypeAnn> {
    let kind = ast::TsKeywordTypeKind::TsUnknownKeyword;
    Box::new(ast::TsTypeAnn { span, type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind })) })
}

fn constructor(c: &ast::Class) -> Option<&ast::Constructor> {
    c.body.iter().find_map(|m| if let ast::ClassMember::Constructor(c) = m { c.body.is_some().then_some(c) } else { None })
}

/// The types of the parameters of a constructor, and whether each can be left
/// out. `None` for one with others than plain names.
fn params(c: &ast::Constructor) -> Option<Vec<(Option<Box<ast::TsType>>, bool)>> {
    let type_of = |t: &Option<Box<ast::TsTypeAnn>>| t.as_ref().map(|t| t.type_ann.clone());
    c.params
        .iter()
        .map(|p| {
            let pat = match p {
                ast::ParamOrTsParamProp::Param(p) => &p.pat,
                ast::ParamOrTsParamProp::TsParamProp(p) => {
                    return Some(match &p.param {
                        ast::TsParamPropParam::Ident(b) => (type_of(&b.type_ann), b.id.optional),
                        ast::TsParamPropParam::Assign(a) => (a.left.as_ident().and_then(|b| type_of(&b.type_ann)), true),
                    })
                }
            };
            match pat {
                ast::Pat::Ident(b) => Some((type_of(&b.type_ann), b.id.optional)),
                ast::Pat::Assign(a) => match &*a.left {
                    ast::Pat::Ident(b) => Some((type_of(&b.type_ann), true)),
                    ast::Pat::Object(o) => Some((type_of(&o.type_ann), true)),
                    _ => None,
                },
                ast::Pat::Object(o) => Some((type_of(&o.type_ann), false)),
                _ => None,
            }
        })
        .collect()
}

/// `__again1(a0: unknown): unknown { return new C(a0 as A); }`
fn again(name: &str, class: &ast::Class, n: usize, takes: &Option<Vec<(Option<Box<ast::TsType>>, bool)>>) -> ast::ClassMember {
    let span = DUMMY_SP;
    let args = |takes: &Vec<(Option<Box<ast::TsType>>, bool)>| {
        (0..n)
            .map(|i| {
                let given = ident(&format!("a{i}"), span);
                arg(match &takes[i].0 {
                    Some(t) => ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(given), type_ann: t.clone() }),
                    None => given,
                })
            })
            .collect()
    };
    let fits = takes.as_ref().filter(|t| !class.is_abstract && t.len() >= n && t[n..].iter().all(|p| p.1));
    let stmt = match fits {
        Some(takes) => {
            let own = class.type_params.as_ref().map(|p| {
                let params = p.params.iter().map(|p| Box::new(ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(p.name.clone()), type_params: None }))).collect();
                Box::new(ast::TsTypeParamInstantiation { span, params })
            });
            let new = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ident(name, span)), args: Some(args(takes)), type_args: own, ..Default::default() });
            ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(new)) })
        }
        None => {
            let text = ast::Expr::Lit(ast::Lit::Str(ast::Str { span, value: "this class cannot be made again with these arguments".into(), raw: None }));
            let new = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ident("TypeError", span)), args: Some(vec![arg(text)]), ..Default::default() });
            ast::Stmt::Throw(ast::ThrowStmt { span, arg: Box::new(new) })
        }
    };
    let param = |i: usize| {
        let id = ast::Ident::new_no_ctxt(format!("a{i}").into(), span);
        ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(ast::BindingIdent { id, type_ann: Some(any(span)) }) }
    };
    let function = Box::new(ast::Function {
        span,
        params: (0..n).map(param).collect(),
        body: Some(ast::FunctionBody { span, stmts: vec![stmt], ..Default::default() }),
        return_type: Some(any(span)),
        ..Default::default()
    });
    let key = ast::PropName::Ident(ast::IdentName::new(method(n).into(), span));
    ast::ClassMember::Method(ast::ClassMethod { span, key, function, kind: ast::MethodKind::Method, ..Default::default() })
}

fn class_mut(i: &mut ast::ModuleItem) -> Option<&mut ast::ClassDecl> {
    match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) => Some(c),
        _ => None,
    }
}

/// Rewrites them in the whole program. Whether that uses a `TypeError`.
pub(super) fn rewrite(body: &mut [ast::ModuleItem]) -> bool {
    // What each class makes, and what it extends.
    let mut makes: HashMap<String, BTreeSet<usize>> = HashMap::new();
    let mut parents: HashMap<String, String> = HashMap::new();
    let mut takes: HashMap<String, Option<Vec<(Option<Box<ast::TsType>>, bool)>>> = HashMap::new();
    for i in body.iter_mut() {
        let Some(c) = class_mut(i) else { continue };
        let name = c.ident.sym.to_string();
        if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() {
            parents.insert(name.clone(), p.sym.to_string());
        }
        if let Some(own) = constructor(&c.class) {
            takes.insert(name.clone(), params(own));
        }
        let mut found = Found::default();
        for m in c.class.body.iter().filter_map(|m| if let ast::ClassMember::Method(m) = m { Some(m) } else { None }).filter(|m| !m.is_static) {
            m.function.body.visit_with(&mut found);
        }
        if !found.0.is_empty() {
            makes.insert(name, found.0);
        }
    }
    if makes.is_empty() {
        return false;
    }
    let above = |name: &str| {
        let mut all = vec![name.to_string()];
        let mut seen: HashSet<String> = HashSet::new();
        while let Some(p) = parents.get(all.last().expect("has the class")) {
            if !seen.insert(p.clone()) {
                break;
            }
            all.push(p.clone());
        }
        all
    };
    for i in body.iter_mut() {
        let Some(c) = class_mut(i) else { continue };
        let line = above(&c.ident.sym);
        let wanted: BTreeSet<usize> = line.iter().filter_map(|n| makes.get(n)).flatten().copied().collect();
        // One without a constructor has that of its parent, whose types may
        // name the parent's type parameters.
        let from = line.iter().position(|n| takes.contains_key(n));
        let mut of = from.map_or(Some(Vec::new()), |i| takes[&line[i]].clone());
        if from != Some(0) {
            of.iter_mut().flatten().for_each(|p| p.0 = None);
        }
        for n in wanted {
            let m = again(&c.ident.sym, &c.class, n, &of);
            c.class.body.push(m);
        }
        for m in &mut c.class.body {
            if let ast::ClassMember::Method(m) = m {
                if !m.is_static {
                    m.function.body.visit_mut_with(&mut Calls);
                }
            }
        }
    }
    true
}
