//! `String.alphabet = "abc"`: what a JavaScript program adds to a class of the
//! language is kept as `globalThis.__String_alphabet`. A name that nobody adds
//! is `undefined`, as in Node.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// Everything that Node has there, also what is not supported.
const HAS: [(&str, &str); 14] = [
    ("String", "fromCharCode fromCodePoint raw"),
    ("Number", "isFinite isInteger isNaN isSafeInteger parseFloat parseInt MAX_VALUE MIN_VALUE NaN NEGATIVE_INFINITY POSITIVE_INFINITY MAX_SAFE_INTEGER MIN_SAFE_INTEGER EPSILON"),
    ("Boolean", ""),
    ("Array", "isArray from fromAsync of"),
    ("Object", "assign getOwnPropertyDescriptor getOwnPropertyDescriptors getOwnPropertyNames getOwnPropertySymbols hasOwn is preventExtensions seal create defineProperties defineProperty freeze getPrototypeOf setPrototypeOf \
        isExtensible isFrozen isSealed keys entries fromEntries values groupBy"),
    ("Date", "now parse UTC"),
    ("Promise", "all allSettled any race resolve reject withResolvers try"),
    ("RegExp", "input lastMatch lastParen leftContext rightContext escape"),
    ("Function", ""),
    ("Map", "groupBy"),
    ("Set", ""),
    ("Math", "abs acos acosh asin asinh atan atanh atan2 ceil cbrt expm1 clz32 cos cosh exp floor fround hypot imul log log1p log2 log10 max min pow random round sign sin sinh sqrt tan tanh trunc E LN10 LN2 LOG10E \
        LOG2E PI SQRT1_2 SQRT2 f16round sumPrecise"),
    ("JSON", "parse stringify rawJSON isRawJSON"),
    ("Reflect", "defineProperty deleteProperty apply construct get getOwnPropertyDescriptor getPrototypeOf has isExtensible ownKeys preventExtensions set setPrototypeOf"),
];
/// What every function and object has.
const OF_ALL: &str = "length name prototype apply bind call toString constructor hasOwnProperty isPrototypeOf propertyIsEnumerable valueOf toLocaleString arguments caller __proto__ \
    __defineGetter__ __defineSetter__ __lookupGetter__ __lookupSetter__";

#[derive(Default)]
struct Names(HashSet<String>);

impl Visit for Names {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.insert(i.id.sym.to_string());
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
    fn visit_import_decl(&mut self, i: &ast::ImportDecl) {
        self.0.extend(i.specifiers.iter().map(|s| s.local().sym.to_string()));
    }
}

struct Statics(HashSet<String>);

impl Statics {
    /// Whether Node has `name` in the object or class `of`, if that is one of
    /// the language.
    fn has(&self, of: &str, name: &str) -> Option<bool> {
        let (_, has) = HAS.iter().find(|(c, _)| *c == of && !self.0.contains(of))?;
        let among = |l: &str| l.split_whitespace().any(|n| n == name);
        Some(among(has) || among(OF_ALL) || name.starts_with(['_', '%', '@']))
    }

    /// `const { a, b: c } = Math` in parts, if this is one.
    fn parts(&self, d: &ast::VarDeclarator) -> Option<Vec<ast::VarDeclarator>> {
        let (ast::Pat::Object(o), Some(init)) = (&d.name, &d.init) else { return None };
        let ast::Expr::Ident(of) = strip(init) else { return None };
        self.has(&of.sym, "")?;
        let one = |p: &ast::ObjectPatProp| {
            let (key, name) = match p {
                ast::ObjectPatProp::Assign(p) if p.value.is_none() => (p.key.sym.to_string(), p.key.clone()),
                ast::ObjectPatProp::KeyValue(p) => (super::objects::prop_name(&p.key)?, p.value.as_ident()?.clone()),
                _ => return None,
            };
            let prop = ast::MemberProp::Ident(ast::IdentName::new(key.into(), name.span));
            let init = ast::Expr::Member(ast::MemberExpr { span: name.span, obj: init.clone(), prop });
            Some(ast::VarDeclarator { span: name.span, name: ast::Pat::Ident(name), init: Some(Box::new(init)), definite: false })
        };
        o.props.iter().map(one).collect()
    }
}

impl Statics {
    /// `x.__defineGetter__(k, f)` as
    /// `Object.defineProperty(x, k, { get: f, enumerable: true, configurable: true })`.
    fn defines(&self, e: &mut ast::Expr) {
        let ast::Expr::Call(c) = e else { return };
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::Member(m) = strip(f) else { return };
        // `channel.traceSync(f, { id: 1 })` adds properties to the object.
        let context = match &m.prop {
            ast::MemberProp::Ident(p) if matches!(&*p.sym, "traceSync" | "tracePromise") => Some(1),
            ast::MemberProp::Ident(p) if &*p.sym == "traceCallback" => Some(2),
            _ => None,
        };
        if let Some(a) = context.and_then(|n| c.args.get_mut(n)).filter(|a| a.expr.is_object() && !self.0.contains("Object")) {
            let span = c.span;
            let callee = ast::MemberExpr { span, obj: Box::new(super::records::ident("Object", span)), prop: ast::MemberProp::Ident(ast::IdentName::new("assign".into(), span)) };
            let args = vec![super::records::arg(ast::Expr::Object(ast::ObjectLit { span, props: Vec::new() })), a.clone()];
            a.expr = Box::new(ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(callee))), args, ..Default::default() }));
            return;
        }
        let kind = match &m.prop {
            ast::MemberProp::Ident(p) if &*p.sym == "__defineGetter__" => "get",
            ast::MemberProp::Ident(p) if &*p.sym == "__defineSetter__" => "set",
            _ => return,
        };
        let ([key, f], false) = (&c.args[..], c.args.iter().any(|a| a.spread.is_some()) || self.0.contains("Object")) else { return };
        let span = c.span;
        let yes = || Box::new(ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: true })));
        let prop = |k: &str, value: Box<ast::Expr>| ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(ast::IdentName::new(k.into(), span)), value })));
        let about = ast::Expr::Object(ast::ObjectLit { span, props: vec![prop(kind, f.expr.clone()), prop("enumerable", yes()), prop("configurable", yes())] });
        let args = vec![super::records::arg(*m.obj.clone()), key.clone(), super::records::arg(about)];
        let callee = ast::MemberExpr { span: m.span, obj: Box::new(super::records::ident("Object", span)), prop: ast::MemberProp::Ident(ast::IdentName::new("defineProperty".into(), span)) };
        *c = ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(callee))), args, ..Default::default() };
    }
}

impl VisitMut for Statics {
    fn visit_mut_var_declarators(&mut self, all: &mut Vec<ast::VarDeclarator>) {
        for d in std::mem::take(all) {
            match self.parts(&d) {
                Some(parts) => all.extend(parts),
                None => all.push(d),
            }
        }
        all.visit_mut_children_with(self);
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        self.defines(e);
        // `C.prototype.isPrototypeOf(x)` is `x instanceof C`.
        if let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, span, .. }) = e {
            let named = |e: &ast::Expr, name: &str| match strip(e) {
                ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if &*p.sym == name => Some(obj.clone()),
                _ => None,
            };
            let of = named(f, "isPrototypeOf").and_then(|p| named(&p, "prototype")).filter(|c| c.is_ident() && !c.is_ident_ref_to("Object"));
            if let (Some(right), [x], span) = (of, &args[..], *span) {
                if x.spread.is_none() {
                    let test = ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: x.expr.clone(), right };
                    *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(ast::Expr::Bin(test)) });
                }
            }
        }
        let ast::Expr::Member(m) = e else { return };
        // `JSON.rawJSON` is an error, so nothing is one of what it makes.
        if !self.0.contains("JSON") && m.obj.is_ident_ref_to("JSON") && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "isRawJSON") {
            let span = m.span;
            let value = ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span, value: false }));
            let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Return(ast::ReturnStmt { span, arg: Some(Box::new(value)) })], ..Default::default() };
            let param = ast::Param { span, decorators: Vec::new(), pat: ast::Pat::Ident(ast::Ident::new_no_ctxt("O".into(), span).into()) };
            let function = Box::new(ast::Function { span, params: vec![param], body: Some(body), ..Default::default() });
            *e = ast::Expr::Fn(ast::FnExpr { ident: Some(ast::Ident::new_no_ctxt("isRawJSON".into(), span)), function });
        }
    }

    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        let (ast::Expr::Ident(of), ast::MemberProp::Ident(p)) = (strip(&m.obj), &mut m.prop) else { return };
        if self.has(&of.sym, &p.sym) != Some(false) {
            return;
        }
        p.sym = format!("__{}_{}", of.sym, p.sym).into();
        *m.obj = super::records::ident("globalThis", m.span);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut names = Names::default();
    m.visit_with(&mut names);
    if !names.0.contains("globalThis") {
        m.visit_mut_with(&mut Statics(names.0));
    }
}
