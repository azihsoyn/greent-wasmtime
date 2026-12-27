//! Methods that give their own class around what it holds:
//! `class Schema<T> { array(): Schema<T[]> { .. } }`.
//!
//! The methods of a generic class are compiled with each instance of it, so
//! `Schema<number>` would need `Schema<number[]>`, `Schema<number[][]>` and so
//! on. Such a method gets a type parameter that nothing uses, which makes it a
//! generic one: these are only compiled for the calls of the program.

use std::collections::{HashMap, HashSet};

use swc_common::DUMMY_SP;
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

/// The type arguments that a class gives to those that it names.
struct Given<'p> {
    params: &'p HashSet<String>,
    /// The name, and whether an argument has a type parameter inside.
    found: Vec<(String, bool)>,
    /// Whether `new C(x)` can be around something larger, as no type says
    /// otherwise.
    unsaid: bool,
}

/// Whether a type names one of `.0` in something larger.
struct Inside<'p>(&'p HashSet<String>, bool);

impl Visit for Inside<'_> {
    fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
        self.1 |= matches!(&r.type_name, ast::TsEntityName::Ident(i) if self.0.contains(&*i.sym));
        r.visit_children_with(self);
    }
}

impl Given<'_> {
    fn add(&mut self, name: &str, args: Option<&ast::TsTypeParamInstantiation>) {
        let grows = args.is_some_and(|a| {
            a.params.iter().any(|t| {
                let bare = matches!(super::strip_ts(t), ast::TsType::TsTypeRef(r) if r.type_params.is_none());
                let mut inside = Inside(self.params, false);
                t.visit_with(&mut inside);
                inside.1 && !bare
            })
        });
        self.found.push((name.into(), grows));
    }
}

impl Visit for Given<'_> {
    fn visit_ts_type_ref(&mut self, r: &ast::TsTypeRef) {
        if let ast::TsEntityName::Ident(i) = &r.type_name {
            self.add(&i.sym, r.type_params.as_deref());
        }
        r.visit_children_with(self);
    }

    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        if let ast::Expr::Ident(i) = &*n.callee {
            self.add(&i.sym, n.type_args.as_deref());
            if self.unsaid && n.type_args.is_none() && n.args.as_ref().is_some_and(|a| !a.is_empty()) {
                self.found.push((i.sym.to_string(), true));
            }
        }
        n.visit_children_with(self);
    }

    fn visit_class(&mut self, c: &ast::Class) {
        if let Some(ast::Expr::Ident(i)) = c.super_class.as_deref() {
            self.add(&i.sym, c.super_type_params.as_deref());
        }
        c.visit_children_with(self);
    }
}

fn class_of(item: &mut ast::ModuleItem) -> Option<&mut ast::ClassDecl> {
    match item {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) => Some(c),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::Class(c), .. })) => Some(c),
        _ => None,
    }
}

fn given<N: for<'p> VisitWith<Given<'p>>>(n: &N, params: &HashSet<String>, unsaid: bool) -> Vec<(String, bool)> {
    let mut g = Given { params, found: Vec::new(), unsaid };
    n.visit_with(&mut g);
    g.found
}

pub(super) fn on_call(m: &mut ast::Module) {
    // What each generic class names, and whether its parent is one around
    // more than it holds.
    let mut names: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    let mut wider = HashSet::new();
    for c in m.body.iter_mut().filter_map(class_of) {
        let params: HashSet<String> = super::Compiler::type_param_names(&c.class.type_params).into_iter().collect();
        if params.is_empty() {
            continue;
        }
        let mut parent = Given { params: &params, found: Vec::new(), unsaid: false };
        if let Some(ast::Expr::Ident(i)) = c.class.super_class.as_deref() {
            parent.add(&i.sym, c.class.super_type_params.as_deref());
        }
        if parent.found.iter().any(|f| f.1) {
            wider.insert(c.ident.sym.to_string());
        }
        names.insert(c.ident.sym.to_string(), given(&*c.class, &params, false));
    }
    let leads = |from: &str, to: &str| {
        let (mut seen, mut todo) = (HashSet::new(), vec![from]);
        while let Some(n) = todo.pop() {
            if n == to {
                return true;
            }
            if seen.insert(n) {
                todo.extend(names.get(n).into_iter().flatten().map(|(n, _)| n.as_str()));
            }
        }
        false
    };
    let mut lazy: Vec<(String, String)> = Vec::new();
    for c in m.body.iter_mut().filter_map(class_of) {
        let params: HashSet<String> = super::Compiler::type_param_names(&c.class.type_params).into_iter().collect();
        if params.is_empty() {
            continue;
        }
        for m in &c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            let Some(name) = super::objects::prop_name(&m.key) else { continue };
            if m.is_static || m.kind != ast::MethodKind::Method || m.function.type_params.is_some() {
                continue;
            }
            let grows = |(n, grows): &(String, bool)| names.contains_key(n) && (*grows || wider.contains(n)) && leads(n, &c.ident.sym);
            if given(&*m.function, &params, m.function.return_type.is_none()).iter().any(grows) {
                lazy.push((c.ident.sym.to_string(), name));
            }
        }
    }
    if lazy.is_empty() {
        return;
    }
    let parents: HashMap<String, String> = m
        .body
        .iter_mut()
        .filter_map(class_of)
        .filter_map(|c| if let Some(ast::Expr::Ident(p)) = c.class.super_class.as_deref() { Some((c.ident.sym.to_string(), p.sym.to_string())) } else { None })
        .collect();
    let under = |c: &str, of: &str| std::iter::successors(Some(c), |c| parents.get(*c).map(String::as_str)).take(parents.len() + 1).any(|c| c == of);
    for c in m.body.iter_mut().filter_map(class_of) {
        let own = &*c.ident.sym;
        // Those that it overrides, or that override it, change with it.
        let lazy: HashSet<&str> = lazy.iter().filter(|(of, _)| under(own, of) || under(of, own)).map(|(_, n)| n.as_str()).collect();
        for m in &mut c.class.body {
            let ast::ClassMember::Method(m) = m else { continue };
            if m.is_static || m.kind != ast::MethodKind::Method || m.function.type_params.is_some() || !super::objects::prop_name(&m.key).is_some_and(|n| lazy.contains(&*n)) {
                continue;
            }
            let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span: DUMMY_SP, kind: ast::TsKeywordTypeKind::TsUnknownKeyword });
            let param = ast::TsTypeParam {
                span: DUMMY_SP,
                name: ast::Ident::new_no_ctxt("%Call".into(), DUMMY_SP),
                is_in: false,
                is_out: false,
                is_const: false,
                constraint: None,
                default: Some(Box::new(any)),
            };
            m.function.type_params = Some(Box::new(ast::TsTypeParamDecl { span: DUMMY_SP, params: vec![param] }));
        }
    }
}
