//! Functions that only browsers have, in TypeScript: `requestAnimationFrame`.
//! Libraries for both name them in functions that Node never calls. A read
//! throws the `ReferenceError` that it does in Node.

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{records::ident, strip};

/// Each, the function of the library that throws, and the type of the library.
const KNOWN: [(&str, &str, &str); 2] = [
    ("requestAnimationFrame", "__requestFrame", "__RequestFrame"),
    ("cancelAnimationFrame", "__cancelFrame", "__CancelFrame"),
];

/// Objects of a page, which are not there.
const ABSENT: [&str; 7] = ["CSS", "document", "localStorage", "navigator", "screen", "sessionStorage", "window"];

/// Functions of timers as values, which are functions of the library.
const TIMERS: [(&str, &str); 7] = [
    ("setTimeout", "__setTimeoutOf"),
    ("setInterval", "__setIntervalOf"),
    ("setImmediate", "__setImmediateOf"),
    ("clearTimeout", "__clearTimeout"),
    ("clearInterval", "__clearInterval"),
    ("clearImmediate", "__clearImmediate"),
    ("queueMicrotask", "__queueMicrotask"),
];

const CLOCKS: [&str; 2] = ["Date", "performance"];

struct Uses(bool, Vec<String>);

impl Visit for Uses {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.0 |= ABSENT.contains(&&*i.sym) || KNOWN.iter().any(|k| k.0 == &*i.sym) || TIMERS.iter().any(|t| t.0 == &*i.sym) || CLOCKS.contains(&&*i.sym);
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.1.push(i.id.sym.to_string());
        i.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.1.push(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_import_decl(&mut self, i: &ast::ImportDecl) {
        self.1.extend(i.specifiers.iter().map(|s| s.local().sym.to_string()));
    }
}

struct Reads(Vec<String>);

impl Reads {
    fn known(&self, i: &ast::Ident) -> Option<&'static (&'static str, &'static str, &'static str)> {
        KNOWN.iter().find(|k| k.0 == &*i.sym && !self.0.iter().any(|n| n == k.0))
    }
}

impl Reads {
    /// `(own || Date).now()`: an object with that function.
    fn clock(&self, m: &mut ast::MemberExpr) {
        let now = |m: &ast::MemberExpr| matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "now");
        let ast::Expr::Paren(p) = &mut *m.obj else { return };
        let ast::Expr::Bin(b) = &mut *p.expr else { return };
        if !matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::NullishCoalescing) {
            return;
        }
        let ast::Expr::Ident(i) = &*b.right else { return };
        if !CLOCKS.contains(&&*i.sym) || self.0.iter().any(|n| **n == *i.sym) {
            return;
        }
        let read = ast::MemberExpr { span: i.span, obj: b.right.clone(), prop: m.prop.clone() };
        if !now(&read) {
            return;
        }
        let call = ast::Expr::Call(ast::CallExpr { span: i.span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(read))), ..Default::default() });
        let f = ast::ArrowExpr { span: i.span, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(call))), ..Default::default() };
        let key = ast::PropName::Ident(ast::IdentName::new("now".into(), i.span));
        let prop = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(ast::Expr::Arrow(f)) });
        *b.right = ast::Expr::Object(ast::ObjectLit { span: i.span, props: vec![ast::PropOrSpread::Prop(Box::new(prop))] });
    }

    fn timer(&self, e: &mut ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            if let Some(t) = TIMERS.iter().find(|t| t.0 == &*i.sym && !self.0.iter().any(|n| n == t.0)) {
                i.sym = t.1.into();
            }
        }
    }
}

impl VisitMut for Reads {
    fn visit_mut_key_value_prop(&mut self, p: &mut ast::KeyValueProp) {
        p.visit_mut_children_with(self);
        self.timer(&mut p.value);
    }
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        r.visit_mut_children_with(self);
        r.arg.iter_mut().for_each(|e| self.timer(e));
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        match e {
            // `typeof requestAnimationFrame === "undefined"`
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && super::strip(&u.arg).is_ident() => return,
            _ => e.visit_mut_children_with(self),
        }
        // `(own?.clearTimeout || clearTimeout)(t)`
        match e {
            ast::Expr::Bin(b) if matches!(b.op, ast::BinaryOp::LogicalOr | ast::BinaryOp::LogicalAnd | ast::BinaryOp::NullishCoalescing) => self.timer(&mut b.right),
            ast::Expr::Member(m) => self.clock(m),
            ast::Expr::Cond(c) => [&mut c.cons, &mut c.alt].into_iter().for_each(|e| self.timer(e)),
            ast::Expr::Assign(a) if a.op == ast::AssignOp::Assign => self.timer(&mut a.right),
            _ => {}
        }
        if let ast::Expr::Ident(i) = e {
            if ABSENT.contains(&&*i.sym) && !self.0.iter().any(|n| **n == *i.sym) {
                let name = ast::Expr::Lit(ast::Lit::Str(ast::Str { span: i.span, value: (&*i.sym).into(), raw: None }));
                let f = ast::Callee::Expr(Box::new(ident("__absent", i.span)));
                *e = ast::Expr::Call(ast::CallExpr { span: i.span, callee: f, args: vec![super::records::arg(name)], ..Default::default() });
                return;
            }
            if let Some(k) = self.known(i) {
                let f = ast::Callee::Expr(Box::new(ident(k.1, i.span)));
                *e = ast::Expr::Call(ast::CallExpr { span: i.span, callee: f, ..Default::default() });
            }
        }
    }
    // The name of a member is an expression too.
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        p.type_ann.visit_mut_with(self);
    }
    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        m.params.visit_mut_with(self);
        m.type_ann.visit_mut_with(self);
    }
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        if let ast::TsType::TsTypeQuery(ast::TsTypeQuery { expr_name: ast::TsTypeQueryExpr::TsEntityName(ast::TsEntityName::Ident(i)), .. }) = t {
            if let Some(k) = self.known(i) {
                *t = super::library::type_named(k.2, i.span);
            }
        }
    }
}

/// What `e` is known to give: `(() => (typeof Symbol === "function" &&
/// Symbol.observable) || "@@observable")()`, which Node has not.
fn known(e: &ast::Expr) -> Option<ast::Lit> {
    let is = |e: &ast::Expr, name: &str| matches!(strip(e), ast::Expr::Ident(i) if &*i.sym == name);
    let truth = |l: &ast::Lit| match l {
        ast::Lit::Bool(b) => Some(b.value),
        ast::Lit::Str(s) => Some(!s.value.is_empty()),
        ast::Lit::Null(_) => Some(false),
        _ => None,
    };
    match strip(e) {
        ast::Expr::Lit(l @ ast::Lit::Str(_)) => Some(l.clone()),
        ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) if args.is_empty() => match strip(f) {
            ast::Expr::Arrow(a) if a.params.is_empty() && !a.is_async => match &*a.body {
                ast::ArrowFunctionBody::Expr(e) => known(e),
                _ => None,
            },
            _ => None,
        },
        ast::Expr::Member(ast::MemberExpr { span, obj, prop: ast::MemberProp::Ident(p) }) if &*p.sym == "observable" => {
            let of = match strip(obj) {
                ast::Expr::TsAs(a) => strip(&a.expr),
                e => e,
            };
            // `null` stands for `undefined`.
            is(of, "Symbol").then(|| ast::Lit::Null(ast::Null { span: *span }))
        }
        ast::Expr::Bin(b) => match b.op {
            ast::BinaryOp::EqEqEq | ast::BinaryOp::EqEq => {
                let symbol = matches!(strip(&b.left), ast::Expr::Unary(u) if u.op == ast::UnaryOp::TypeOf && is(&u.arg, "Symbol"));
                let function = matches!(strip(&b.right), ast::Expr::Lit(ast::Lit::Str(s)) if s.value.as_str() == Some("function"));
                (symbol && function).then(|| ast::Lit::Bool(ast::Bool { span: b.span, value: true }))
            }
            ast::BinaryOp::LogicalAnd | ast::BinaryOp::LogicalOr => {
                let l = known(&b.left)?;
                if truth(&l)? == (b.op == ast::BinaryOp::LogicalOr) { Some(l) } else { known(&b.right) }
            }
            _ => None,
        },
        _ => None,
    }
}

/// `const observable: string | symbol = ...` that is a string.
struct Folds;

impl VisitMut for Folds {
    // `interface I { [Symbol.observable]: () => T }`
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        p.visit_mut_children_with(self);
        if let (true, Some(ast::Lit::Null(n))) = (p.computed, known(&p.key)) {
            *p.key = ident("@@observable", n.span);
            p.computed = false;
        }
    }
    // `[Symbol.observable](): T`
    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        m.visit_mut_children_with(self);
        if let (true, Some(ast::Lit::Null(n))) = (m.computed, known(&m.key)) {
            *m.key = ident("@@observable", n.span);
            m.computed = false;
        }
    }
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        v.visit_mut_children_with(self);
        for d in v.decls.iter_mut().filter(|_| v.kind == ast::VarDeclKind::Const) {
            let (Some(name), Some(e)) = (d.name.as_mut_ident(), d.init.as_deref_mut()) else { continue };
            if let (false, Some(l @ ast::Lit::Str(_))) = (matches!(strip(e), ast::Expr::Lit(_)), known(e)) {
                *e = ast::Expr::Lit(l);
                name.type_ann = None;
            }
        }
    }
}

/// Types that only browsers have, of which nothing is known here.
const PAGES: [&str; 16] = [
    "BeforeUnloadEvent", "CSSStyleDeclaration", "Document", "Element", "HTMLElement", "HTMLInputElement", "KeyboardEvent", "MouseEvent", "Navigator", "Node", "PopStateEvent", "ResizeObserver", "ResizeObserverEntry", "Storage", "TouchEvent",
    "Window",
];

/// The types that a file declares or imports.
#[derive(Default)]
struct Declared(Vec<String>);

impl Visit for Declared {
    fn visit_decl(&mut self, d: &ast::Decl) {
        match d {
            ast::Decl::Class(c) => self.0.push(c.ident.sym.to_string()),
            ast::Decl::TsInterface(i) => self.0.push(i.id.sym.to_string()),
            ast::Decl::TsTypeAlias(a) => self.0.push(a.id.sym.to_string()),
            _ => {}
        }
        d.visit_children_with(self);
    }
    fn visit_ts_type_param(&mut self, p: &ast::TsTypeParam) {
        self.0.push(p.name.sym.to_string());
        p.visit_children_with(self);
    }
    fn visit_import_decl(&mut self, i: &ast::ImportDecl) {
        self.0.extend(i.specifiers.iter().map(|s| s.local().sym.to_string()));
    }
}

/// Makes `any` of `Window`, and of a `Pick<Window, "setTimeout">`.
struct Pages(Vec<String>);

impl VisitMut for Pages {
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        t.visit_mut_children_with(self);
        let is_any = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword);
        // `Element & Pick<Window, "scrollX">`
        if let ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(i)) = &*t {
            if let Some(any) = i.types.iter().find(|t| is_any(t)) {
                *t = (**any).clone();
            }
            return;
        }
        let ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(i), type_params }) = &*t else { return };
        let of_page = PAGES.contains(&&*i.sym) && type_params.is_none();
        let part = matches!(&*i.sym, "Pick" | "Omit" | "Partial") && type_params.as_ref().and_then(|p| p.params.first()).is_some_and(|t| is_any(t));
        if (of_page || part) && !self.0.iter().any(|n| **n == *i.sym) {
            *t = ast::TsType::TsKeywordType(ast::TsKeywordType { span: *span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
        }
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut declared = Declared::default();
    m.visit_with(&mut declared);
    m.visit_mut_with(&mut Pages(declared.0));
    m.visit_mut_with(&mut Folds);
    let mut uses = Uses(false, Vec::new());
    m.visit_with(&mut uses);
    if uses.0 {
        m.visit_mut_with(&mut Reads(uses.1));
    }
}
