//! Methods of JavaScript that override others with other parameters:
//! `class A { m() {} go(x) { this.m(x); } }` with an `m(x)` in a class that
//! extends `A`. A call by way of `A` passes only what the `m` of `A` takes, so
//! all that override each other get as many parameters as the one with the
//! most. If one takes a rest, all of them do. If one gives a value, those that
//! give none give `undefined`.
use super::objects::prop_name;
use std::collections::HashMap;
use swc_common::DUMMY_SP;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

const PAD: &str = "%pad";

#[derive(Clone, Copy, Default)]
struct Shape {
    most: usize,
    least: usize,
    rest: bool,
    /// Whether one takes something besides a rest, or no rest.
    other: bool,
    /// Whether one gives a value, and one none.
    gives: bool,
    silent: bool,
}

/// What the body of a function does, without those in it.
#[derive(Default)]
struct Body {
    gives: bool,
    arguments: bool,
}

impl Visit for Body {
    fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
        self.gives |= r.arg.is_some();
        r.visit_children_with(self);
    }
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.arguments |= &*i.sym == "arguments";
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        let gives = self.gives;
        a.visit_children_with(self);
        self.gives = gives;
    }
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
}

fn body(f: &ast::Function) -> Body {
    let mut found = Body::default();
    f.body.visit_with(&mut found);
    found
}

/// `return;` as `return undefined;`.
struct Returns;

impl VisitMut for Returns {
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        r.arg.get_or_insert_with(|| Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("undefined".into(), r.span))));
    }
    fn visit_mut_arrow_expr(&mut self, _: &mut ast::ArrowExpr) {}
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// A method: whether it is static, and its name.
type Method = (bool, String);

#[derive(Default)]
struct Classes {
    parents: HashMap<String, Option<String>>,
    methods: HashMap<String, HashMap<Method, Shape>>,
    /// The shapes of those that override each other, by the class that has
    /// the first.
    families: HashMap<(String, Method), Shape>,
}

fn takes(f: &ast::Function) -> Shape {
    let (does, own) = (body(f), matches!(f.params.last(), Some(p) if p.pat.is_rest()));
    let rest = own || does.arguments;
    let n = f.params.len();
    // Promises and iterators are values.
    let gives = does.gives || f.is_async || f.is_generator;
    Shape { most: n, least: n, rest, other: !(rest && n == 1 && own), gives, silent: !gives }
}

fn both(a: Shape, b: Shape) -> Shape {
    Shape { most: a.most.max(b.most), least: a.least.min(b.least), rest: a.rest || b.rest, other: a.other || b.other, gives: a.gives || b.gives, silent: a.silent || b.silent }
}

fn methods(c: &ast::Class) -> impl Iterator<Item = (Method, &ast::Function)> {
    c.body.iter().filter_map(|m| match m {
        ast::ClassMember::Method(m) if m.kind == ast::MethodKind::Method => Some(((m.is_static, prop_name(&m.key)?), &*m.function)),
        _ => None,
    })
}

fn parent(c: &ast::Class) -> Option<String> {
    c.super_class.as_deref().and_then(|p| super::strip(p).as_ident()).map(|i| i.sym.to_string())
}

impl Visit for Classes {
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        let own = self.methods.entry(c.ident.sym.to_string()).or_default();
        for (m, f) in methods(&c.class) {
            let shape = takes(f);
            own.entry(m).and_modify(|s| *s = both(*s, shape)).or_insert(shape);
        }
        self.parents.insert(c.ident.sym.to_string(), parent(&c.class));
        c.class.visit_children_with(self);
    }
}

impl Classes {
    /// The class furthest above `c`, or `c` itself, that has the method.
    fn first(&self, c: &str, m: &Method) -> Option<String> {
        let (mut at, mut found) = (c, None);
        for _ in 0..=self.parents.len() {
            if self.methods.get(at).is_some_and(|own| own.contains_key(m)) {
                found = Some(at.to_string());
            }
            match self.parents.get(at) {
                Some(Some(p)) => at = p,
                _ => break,
            }
        }
        found
    }
}

struct Pad<'a>(&'a Classes);

impl Pad<'_> {
    fn pad(&self, f: &mut ast::Function, want: Shape) {
        let ident = |name: String| ast::Pat::Ident(ast::Ident::new_no_ctxt(name.into(), DUMMY_SP).into());
        let param = |pat: ast::Pat| ast::Param { span: DUMMY_SP, decorators: Vec::new(), pat };
        let rest = |pat: ast::Pat| ast::Pat::Rest(ast::RestPat { span: DUMMY_SP, dot3_token: DUMMY_SP, arg: Box::new(pat), type_ann: None });
        let shape = takes(f);
        if want.gives && shape.silent {
            f.return_type = Some(Box::new(ast::TsTypeAnn { span: DUMMY_SP, type_ann: Box::new(ast::TsType::TsKeywordType(ast::TsKeywordType { span: DUMMY_SP, kind: ast::TsKeywordTypeKind::TsAnyKeyword })) }));
            if let Some(body) = &mut f.body {
                body.stmts.push(ast::Stmt::Return(ast::ReturnStmt { span: DUMMY_SP, arg: None }));
                body.stmts.visit_mut_with(&mut Returns);
            }
        }
        if !want.rest {
            for n in f.params.len()..want.most {
                f.params.push(param(ident(format!("{PAD}{n}"))));
            }
            return;
        }
        if want.most == want.least && !want.other || !shape.other {
            return;
        }
        if body(f).arguments {
            // Its parameters become variables that `arguments` fills.
            let params = std::mem::take(&mut f.params).into_iter().map(|p| p.pat).collect();
            f.params = match super::untyped::with_arguments(params, &mut f.body, f.span) {
                Ok(p) => vec![param(p)],
                Err(all) => all.into_iter().map(param).collect(),
            };
            return;
        }
        let own = std::mem::replace(&mut f.params, vec![param(rest(ident(PAD.into())))]);
        let (false, Some(body)) = (own.is_empty(), &mut f.body) else { return };
        let elems = own.into_iter().map(|p| Some(p.pat)).collect();
        let name = ast::Pat::Array(ast::ArrayPat { span: DUMMY_SP, elems, optional: false, type_ann: None });
        let init = Some(Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt(PAD.into(), DUMMY_SP))));
        let decls = vec![ast::VarDeclarator { span: DUMMY_SP, name, init, definite: false }];
        let var = ast::VarDecl { span: DUMMY_SP, kind: ast::VarDeclKind::Var, decls, ..Default::default() };
        body.stmts.insert(0, ast::Stmt::Decl(ast::Decl::Var(Box::new(var))));
    }

    fn class(&self, c: &mut ast::Class, name: &str) {
        for m in &mut c.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let (ast::MethodKind::Method, Some(key)) = (m.kind, prop_name(&m.key)) else { continue };
            let key = (m.is_static, key);
            if let Some(first) = self.0.first(name, &key) {
                if let Some(want) = self.0.families.get(&(first, key)).copied() {
                    self.pad(&mut m.function, want);
                }
            }
        }
    }
}

impl VisitMut for Pad<'_> {
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        c.class.visit_mut_children_with(self);
        self.class(&mut c.class, &c.ident.sym);
    }
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let mut all = Classes::default();
    files.iter().for_each(|f| f.visit_with(&mut all));
    let mut families: HashMap<(String, Method), Shape> = HashMap::new();
    for (c, own) in &all.methods {
        for (m, shape) in own {
            let first = all.first(c, m).expect("the class has it");
            families.entry((first, m.clone())).and_modify(|s| *s = both(*s, *shape)).or_insert(*shape);
        }
    }
    // One method alone has nothing to agree with.
    let mut members: HashMap<(String, Method), usize> = HashMap::new();
    for (c, own) in &all.methods {
        for m in own.keys() {
            *members.entry((all.first(c, m).expect("the class has it"), m.clone())).or_default() += 1;
        }
    }
    families.retain(|k, s| members[k] > 1 && (if s.rest { s.other } else { s.most != s.least } || s.gives && s.silent));
    if families.is_empty() {
        return;
    }
    all.families = families;
    files.iter_mut().for_each(|f| f.visit_mut_with(&mut Pad(&all)));
}
