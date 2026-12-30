//! `new Map(xs.map((x) => [x.name, x]))` and `Object.fromEntries` of such a
//! list, in TypeScript: `[a, b]` is a pair there, which TypeScript sees from
//! what takes it. It becomes `__pair(a, b)` (`library.ts`).
//!
//! Other rewrites of TypeScript that need no types: `for (const x of a ?? [])`,
//! whose `[]` has no type of its own, and `Float64Array.from({ length: n }, f)`.

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith, VisitWith};

use super::records::ident;

/// `[a, b]`, also with `as const`, as a pair.
fn pair(e: &mut ast::Expr) {
    match e {
        ast::Expr::Paren(p) => return pair(&mut p.expr),
        ast::Expr::TsConstAssertion(a) => {
            pair(&mut a.expr);
            if a.expr.is_call() {
                *e = (*a.expr).clone();
            }
            return;
        }
        ast::Expr::Array(_) => {}
        _ => return,
    }
    let ast::Expr::Array(a) = e else { return };
    if a.elems.len() == 2 && a.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none())) {
        let args = a.elems.drain(..).flatten().collect();
        let callee = ast::Callee::Expr(Box::new(ident("__pair", a.span)));
        *e = ast::Expr::Call(ast::CallExpr { span: a.span, callee, args, ..Default::default() });
    }
}

/// `[a, b]` again, where its type is known.
pub(super) fn unpair(e: &mut ast::Expr) {
    match e {
        ast::Expr::Paren(p) => unpair(&mut p.expr),
        ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "__pair")) => {
            *e = ast::Expr::Array(ast::ArrayLit { span: c.span, elems: c.args.drain(..).map(Some).collect() });
        }
        _ => {}
    }
}

/// What a function itself returns.
struct Returns;

impl VisitMut for Returns {
    fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
        if let Some(e) = &mut r.arg {
            pair(e);
        }
    }
    fn visit_mut_expr(&mut self, _: &mut ast::Expr) {}
    fn visit_mut_function(&mut self, _: &mut ast::Function) {}
    fn visit_mut_class(&mut self, _: &mut ast::Class) {}
}

/// `f` of `xs.map(f)` and `Array.from(xs, f)`.
fn maker(c: &mut ast::CallExpr) -> Option<&mut ast::ExprOrSpread> {
    let map = matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "map")));
    let from = super::is_member(&c.callee, "Array", "from") && c.args.len() == 2 && c.args[0].spread.is_none();
    if map { c.args.first_mut() } else { c.args.get_mut(1).filter(|_| from) }
}

/// `xs.map((x) => [a, b])`
fn mapped(e: &mut ast::Expr) {
    match e {
        ast::Expr::Paren(p) => mapped(&mut p.expr),
        ast::Expr::Call(c) if c.type_args.is_none() => {
            let Some(ast::ExprOrSpread { spread: None, expr }) = maker(c) else { return };
            let ast::Expr::Arrow(f) = &mut **expr else { return };
            if f.return_type.is_some() {
                return;
            }
            match &mut *f.body {
                ast::ArrowFunctionBody::Expr(e) => pair(e),
                ast::ArrowFunctionBody::FunctionBody(b) => b.stmts.visit_mut_with(&mut Returns),
            }
        }
        _ => {}
    }
}

/// `xs.map((x) => [a, b] as const)` gives pairs, also if `a` and `b` have one
/// type.
fn fixed_pairs(c: &mut ast::CallExpr) {
    struct Fixed;
    impl VisitMut for Fixed {
        fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
            if let Some(e) = r.arg.as_mut().filter(|e| matches!(super::strip(e), ast::Expr::TsConstAssertion(_))) {
                pair(e);
            }
        }
        fn visit_mut_expr(&mut self, _: &mut ast::Expr) {}
        fn visit_mut_function(&mut self, _: &mut ast::Function) {}
        fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    }
    if c.type_args.is_some() {
        return;
    }
    let Some(ast::ExprOrSpread { spread: None, expr }) = maker(c) else { return };
    let ast::Expr::Arrow(f) = &mut **expr else { return };
    if f.return_type.is_some() {
        return;
    }
    match &mut *f.body {
        ast::ArrowFunctionBody::Expr(e) if matches!(super::strip(e), ast::Expr::TsConstAssertion(_)) => pair(e),
        ast::ArrowFunctionBody::Expr(_) => {}
        ast::ArrowFunctionBody::FunctionBody(b) => b.stmts.visit_mut_with(&mut Fixed),
    }
}

pub(super) struct Pairs {
    /// The names that only `const` declares.
    consts: std::collections::HashSet<String>,
    /// The names of values that are used as a whole, not only as `x.a` or
    /// `x[k]`.
    whole: std::collections::HashSet<String>,
}

/// The names of the lists that begin empty without a type, of those that
/// something takes as pairs, and of those that get something else.
#[derive(Default)]
struct Lists {
    begun: std::collections::HashSet<String>,
    taken: std::collections::HashSet<String>,
    other: std::collections::HashSet<String>,
}

/// `x` in `x.push(...)` and `x.unshift(...)`.
fn pushed(c: &ast::CallExpr) -> Option<&str> {
    let ast::Callee::Expr(f) = &c.callee else { return None };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return None };
    match &**obj {
        ast::Expr::Ident(i) if matches!(&*p.sym, "push" | "unshift") => Some(&i.sym),
        _ => None,
    }
}

/// Whether `e` is `new Map(...)` or `Object.fromEntries(...)`.
fn takes_pairs(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::New(n) => n.type_args.is_none() && matches!(&*n.callee, ast::Expr::Ident(i) if matches!(&*i.sym, "Map" | "WeakMap")),
        ast::Expr::Call(c) => super::is_member(&c.callee, "Object", "fromEntries"),
        _ => false,
    }
}

impl swc_ecma_visit::Visit for Lists {
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        d.visit_children_with(self);
        if let ast::Pat::Ident(b) = &d.name {
            let empty = b.type_ann.is_none() && matches!(d.init.as_deref(), Some(ast::Expr::Array(a)) if a.elems.is_empty());
            let name = b.id.sym.to_string();
            if !empty || !self.begun.insert(name.clone()) {
                self.other.insert(name);
            }
        }
    }
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        c.visit_children_with(self);
        let two = |a: &ast::ExprOrSpread| a.spread.is_none() && matches!(super::strip(&a.expr), ast::Expr::Array(a) if a.elems.len() == 2 && a.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none())));
        if let Some(name) = pushed(c).filter(|_| !c.args.iter().all(two)) {
            self.other.insert(name.into());
        }
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        e.visit_children_with(self);
        let args = match e {
            ast::Expr::New(n) => n.args.as_deref().unwrap_or_default(),
            ast::Expr::Call(c) => &c.args[..],
            _ => return,
        };
        if let (Some(ast::ExprOrSpread { spread: None, expr }), true) = (args.first(), takes_pairs(e)) {
            if let ast::Expr::Ident(i) = &**expr {
                self.taken.insert(i.sym.to_string());
            }
        }
    }
}

#[derive(Default)]
struct Whole(std::collections::HashSet<String>);

impl swc_ecma_visit::Visit for Whole {
    fn visit_expr(&mut self, e: &ast::Expr) {
        if let ast::Expr::Ident(i) = e {
            self.0.insert(i.sym.to_string());
        }
        e.visit_children_with(self);
    }
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        if !matches!(super::strip(&m.obj), ast::Expr::Ident(_)) {
            m.obj.visit_with(self);
        }
        m.prop.visit_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        if let ast::Prop::Shorthand(i) = p {
            self.0.insert(i.sym.to_string());
        }
        p.visit_children_with(self);
    }
}

/// The names that `const` declares, and those that anything else does.
#[derive(Default)]
struct Declared(std::collections::HashSet<String>, std::collections::HashSet<String>, bool);

impl swc_ecma_visit::Visit for Declared {
    fn visit_var_decl(&mut self, v: &ast::VarDecl) {
        for d in &v.decls {
            let before = std::mem::replace(&mut self.2, v.kind == ast::VarDeclKind::Const);
            d.name.visit_with(self);
            self.2 = before;
            d.init.visit_with(self);
        }
    }
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        if self.2 { &mut self.0 } else { &mut self.1 }.insert(i.id.sym.to_string());
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        self.visit_binding_ident(&p.key);
        p.value.visit_with(self);
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        let before = std::mem::replace(&mut self.2, false);
        e.visit_children_with(self);
        self.2 = before;
    }
}

impl Pairs {
    pub(super) fn new(m: &ast::Module) -> Pairs {
        let mut all = Declared::default();
        m.visit_with(&mut all);
        let Declared(mut consts, others, _) = all;
        consts.retain(|n| !others.contains(n));
        let mut whole = Whole::default();
        m.visit_with(&mut whole);
        Pairs { consts, whole: whole.0 }
    }

    /// `const spec = { ... } as const satisfies Record<string, Opt>`, where a
    /// call gets `spec`: it has the type of the literal, and no other. One
    /// that is only used as `spec[k]` can be the record.
    fn own_type(&self, d: &mut ast::VarDeclarator) {
        let (ast::Pat::Ident(name), Some(init)) = (&d.name, &mut d.init) else { return };
        if let ast::Expr::TsSatisfies(s) = &**init {
            if self.whole.contains(&*name.id.sym) && matches!(super::strip(&s.expr), ast::Expr::TsConstAssertion(a) if super::strip(&a.expr).is_object()) {
                *init = s.expr.clone();
            }
        }
    }

    /// Whether `e` gives the same each time, whatever happens in between.
    fn fixed(&self, e: &ast::Expr) -> bool {
        match super::strip(e) {
            ast::Expr::Ident(i) => &*i.sym == "undefined" || self.consts.contains(&*i.sym),
            ast::Expr::Lit(_) => true,
            ast::Expr::Unary(u) => self.fixed(&u.arg),
            ast::Expr::Bin(b) => self.fixed(&b.left) && self.fixed(&b.right),
            _ => false,
        }
    }
}

/// `for (const x of a ?? []) ...` as `const t = a; if (t != null) for (const x of t) ...`.
fn if_there(s: &mut ast::Stmt) {
    let ast::Stmt::ForOf(f) = s else { return };
    let ast::Expr::Bin(b) = super::strip(&f.right) else { return };
    if b.op != ast::BinaryOp::NullishCoalescing || !matches!(super::strip(&b.right), ast::Expr::Array(a) if a.elems.is_empty()) {
        return;
    }
    let (span, list) = (f.span, b.left.clone());
    let t = format!("%list{}", span.lo.0);
    f.right = Box::new(ident(&t, span));
    let name = ast::Pat::Ident(ast::Ident::new_no_ctxt(t.as_str().into(), span).into());
    let d = ast::VarDeclarator { span, name, init: Some(list), definite: false };
    let list = ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() })));
    let null = Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span })));
    let test = Box::new(ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::NotEq, left: Box::new(ident(&t, span)), right: null }));
    let each = Box::new(std::mem::replace(s, ast::Stmt::Empty(ast::EmptyStmt { span })));
    let when = ast::Stmt::If(ast::IfStmt { span, test, cons: each, alt: None });
    *s = ast::Stmt::Block(ast::BlockStmt { span, stmts: vec![list, when], ..Default::default() });
}

/// `...(test ? { ...of } : {})`
pub(super) fn if_so(s: &ast::SpreadElement, test: &ast::Expr, of: &ast::Expr) -> ast::PropOrSpread {
    let span = s.dot3_token;
    let object = |props| Box::new(ast::Expr::Object(ast::ObjectLit { span, props }));
    let cons = match super::strip(of) {
        of @ ast::Expr::Object(_) => Box::new(of.clone()),
        of => object(vec![ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr: Box::new(of.clone()) })]),
    };
    let expr = Box::new(ast::Expr::Cond(ast::CondExpr { span, test: Box::new(test.clone()), cons, alt: object(Vec::new()) }));
    ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr })
}

/// `typed_from` alone, for JavaScript.
pub(super) struct TypedFrom;

impl VisitMut for TypedFrom {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        // `Uint8Array.from("12")`: the elements are texts, which become numbers.
        if let [ast::ExprOrSpread { spread: None, expr }] = &c.args[..] {
            if matches!(super::strip(expr), ast::Expr::Lit(ast::Lit::Str(_)) | ast::Expr::Tpl(_)) && matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(i) if !i.sym.starts_with("Big")))) {
                let span = c.span;
                let callee = ast::Callee::Expr(Box::new(ident("Number", span)));
                let x = ast::Ident::new_no_ctxt("$$c".into(), span);
                let number = ast::Expr::Call(ast::CallExpr { span, callee, args: vec![super::records::arg(ast::Expr::Ident(x.clone()))], ..Default::default() });
                let f = ast::ArrowExpr { span, params: vec![ast::Pat::Ident(x.into())], body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(number))), ..Default::default() };
                c.args.push(super::records::arg(ast::Expr::Arrow(f)));
                typed_from(c);
                // It was no typed array.
                if c.args.len() == 2 {
                    c.args.pop();
                }
                return;
            }
        }
        typed_from(c);
    }
}

/// `Float64Array.from({ length: n }, f)` as one of an array. What `f` takes
/// need not be a number, as in `Uint8Array.from(text, (c) => c.charCodeAt(0))`.
fn typed_from(c: &mut ast::CallExpr) {
    let ast::Callee::Expr(callee) = &c.callee else { return };
    let ast::Expr::Member(m) = &**callee else { return };
    let (ast::Expr::Ident(class), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) else { return };
    let typed = class.sym.ends_with("Array") && &*class.sym != "Array" && super::known::kind(&class.sym).is_some();
    if !typed || &*p.sym != "from" || c.args.len() != 2 || c.args.iter().any(|a| a.spread.is_some()) {
        return;
    }
    let from = ast::MemberExpr { span: m.span, obj: Box::new(ident("Array", class.span)), prop: m.prop.clone() };
    let args = std::mem::take(&mut c.args);
    let list = ast::CallExpr { span: c.span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(from))), args, ..Default::default() };
    c.args = vec![super::records::arg(ast::Expr::Call(list))];
}

/// Whether nothing happens when `e` is computed.
fn plain(e: &ast::Expr) -> bool {
    match super::strip(e) {
        ast::Expr::Arrow(_) | ast::Expr::Fn(_) => true,
        ast::Expr::Unary(u) => !matches!(u.op, ast::UnaryOp::Delete) && plain(&u.arg),
        ast::Expr::Member(m) => plain(&m.obj) && matches!(&m.prop, ast::MemberProp::Ident(_)),
        e => super::decided::quiet(e),
    }
}

impl Pairs {
    /// `c ? [a, b] : [x, y]` as `[c ? a : x, c ? b : y]`.
    fn chosen(&self, e: &ast::Expr) -> Option<ast::ArrayLit> {
        let ast::Expr::Cond(c) = e else { return None };
        let (ast::Expr::Array(yes), ast::Expr::Array(no)) = (super::strip(&c.cons), super::strip(&c.alt)) else { return None };
        if yes.elems.len() != no.elems.len() || !super::decided::quiet(&c.test) {
            return None;
        }
        let fixed = self.fixed(&c.test);
        let one = |(a, b): (&Option<ast::ExprOrSpread>, &Option<ast::ExprOrSpread>)| {
            let (Some(ast::ExprOrSpread { spread: None, expr: a }), Some(ast::ExprOrSpread { spread: None, expr: b })) = (a, b) else { return None };
            let cond = ast::CondExpr { span: c.span, test: c.test.clone(), cons: a.clone(), alt: b.clone() };
            // What the elements do cannot change the test.
            (fixed || plain(a) && plain(b)).then(|| Some(super::records::arg(ast::Expr::Cond(cond))))
        };
        let elems: Option<Vec<_>> = yes.elems.iter().zip(&no.elems).map(one).collect();
        Some(ast::ArrayLit { span: c.span, elems: elems? })
    }

    /// The variables of `[a, b] = [x, y]`, each with its own value.
    fn one_by_one(&self, d: &ast::VarDeclarator) -> Option<Vec<ast::VarDeclarator>> {
        let ast::Pat::Array(names) = &d.name else { return None };
        let init = super::strip(d.init.as_deref()?);
        let of_two = self.chosen(init);
        let values = match (init, &of_two) {
            (ast::Expr::Array(a), _) => a,
            (_, Some(a)) => a,
            _ => return None,
        };
        if names.type_ann.is_some() || names.elems.is_empty() || names.elems.len() != values.elems.len() {
            return None;
        }
        let one = |(p, x): (&Option<ast::Pat>, &Option<ast::ExprOrSpread>)| {
            let (Some(ast::Pat::Ident(p)), Some(ast::ExprOrSpread { spread: None, expr })) = (p, x) else { return None };
            // These have no type without the others.
            let bare = matches!(super::strip(expr), ast::Expr::Lit(ast::Lit::Null(_)) | ast::Expr::Array(_) | ast::Expr::Object(_)) || matches!(super::strip(expr), ast::Expr::Ident(i) if &*i.sym == "undefined");
            (!bare).then(|| ast::VarDeclarator { span: p.id.span, name: ast::Pat::Ident(p.clone()), init: Some(expr.clone()), definite: false })
        };
        names.elems.iter().zip(&values.elems).map(one).collect()
    }
}

/// `Array.from({ length: n })` as `new Array(n).fill(undefined)`.
fn counted(e: &mut ast::Expr) {
    let ast::Expr::Call(c) = &*e else { return };
    if c.type_args.is_some() || !super::is_member(&c.callee, "Array", "from") {
        return;
    }
    let [ast::ExprOrSpread { spread: None, expr }] = &c.args[..] else { return };
    let ast::Expr::Object(o) = super::strip(expr) else { return };
    let [ast::PropOrSpread::Prop(p)] = &o.props[..] else { return };
    let value = match &**p {
        ast::Prop::KeyValue(ast::KeyValueProp { key: ast::PropName::Ident(k), value }) if &*k.sym == "length" => value.clone(),
        ast::Prop::Shorthand(i) if &*i.sym == "length" => Box::new(ast::Expr::Ident(i.clone())),
        _ => return,
    };
    let span = c.span;
    let new = ast::Expr::New(ast::NewExpr { span, callee: Box::new(ident("Array", span)), args: Some(vec![super::records::arg(*value)]), ..Default::default() });
    let fill = ast::MemberExpr { span, obj: Box::new(new), prop: ast::MemberProp::Ident(ast::IdentName::new("fill".into(), span)) };
    let args = vec![super::records::arg(ident("undefined", span))];
    *e = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ast::Expr::Member(fill))), args, ..Default::default() });
}

/// `Array.from({ length: n }).fill(0)`, which is `new Array(n)
/// .fill(undefined).fill(0)` by now: the first says nothing.
fn filled_again(e: &mut ast::Expr) {
    let fills = |e: &ast::Expr| matches!(e, ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "fill"))) && c.args.len() == 1 && c.args[0].spread.is_none());
    if !fills(e) {
        return;
    }
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), .. }) = e else { return };
    let ast::Expr::Member(outer) = &mut **f else { return };
    if !fills(&outer.obj) {
        return;
    }
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = &*outer.obj else { return };
    let ast::Expr::Member(inner) = &**f else { return };
    if inner.obj.is_new() && matches!(&*args[0].expr, ast::Expr::Ident(i) if &*i.sym == "undefined") {
        let new = inner.obj.clone();
        outer.obj = new;
    }
}

/// `xs.push([a, b])` for these lists.
struct Pushes(std::collections::HashSet<String>);

impl VisitMut for Pushes {
    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        if pushed(c).is_some_and(|n| self.0.contains(n)) {
            c.args.iter_mut().for_each(|a| pair(&mut a.expr));
        }
    }
}

/// Makes pairs of what is put into the lists that begin as `[]` in this block,
/// get only `[a, b]` and go to `new Map` or `Object.fromEntries`.
fn lists<T>(block: &mut T, decls: impl Fn(&T) -> Vec<&ast::VarDecl>)
where
    T: VisitWith<Lists> + VisitWith<Declared> + VisitMutWith<Pushes>,
{
    let own: std::collections::HashSet<String> = decls(block)
        .into_iter()
        .filter(|v| v.kind == ast::VarDeclKind::Const)
        .flat_map(|v| &v.decls)
        .filter(|d| matches!(d.init.as_deref(), Some(ast::Expr::Array(a)) if a.elems.is_empty()))
        .filter_map(|d| d.name.as_ident().map(|b| b.id.sym.to_string()))
        .collect();
    if own.is_empty() {
        return;
    }
    let (mut lists, mut declared) = (Lists::default(), Declared::default());
    block.visit_with(&mut lists);
    block.visit_with(&mut declared);
    let Lists { begun, mut taken, other } = lists;
    taken.retain(|n| own.contains(n) && begun.contains(n) && !other.contains(n) && !declared.1.contains(n));
    if !taken.is_empty() {
        block.visit_mut_with(&mut Pushes(taken));
    }
}

/// `(o.n as number) += 2` as `o.n = (o.n as number) + 2`, and the same for
/// `++` and `--`, if reading `o.n` twice makes no difference.
fn cast_target(e: &ast::Expr) -> Option<ast::Expr> {
    fn plain(e: &ast::Expr) -> bool {
        match super::strip(e) {
            ast::Expr::Ident(_) | ast::Expr::This(_) | ast::Expr::Lit(_) => true,
            ast::Expr::Member(m) => plain(&m.obj) && if let ast::MemberProp::Computed(k) = &m.prop { plain(&k.expr) } else { true },
            ast::Expr::TsAs(a) => plain(&a.expr),
            ast::Expr::TsNonNull(n) => plain(&n.expr),
            _ => false,
        }
    }
    let place = |e: &ast::Expr| -> Option<ast::AssignTarget> {
        match super::desugar::uncast(e) {
            ast::Expr::Member(m) if plain(e) => Some(m.clone().into()),
            ast::Expr::Ident(i) => Some(ast::BindingIdent::from(i.clone()).into()),
            _ => None,
        }
    };
    let bin = |span, op, left: &ast::Expr, right| Box::new(ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(left.clone()), right }));
    match e {
        ast::Expr::Update(u) => {
            let of = super::strip(&u.arg);
            if !of.is_ts_as() {
                return None;
            }
            let one = || Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span: u.span, value: 1.0, raw: None })));
            let (to, back) = if u.op == ast::UpdateOp::PlusPlus { (ast::BinaryOp::Add, ast::BinaryOp::Sub) } else { (ast::BinaryOp::Sub, ast::BinaryOp::Add) };
            let set = ast::Expr::Assign(ast::AssignExpr { span: u.span, op: ast::AssignOp::Assign, left: place(of)?, right: bin(u.span, to, of, one()) });
            Some(if u.prefix { set } else { *bin(u.span, back, &set, one()) })
        }
        ast::Expr::Assign(a) => {
            let of = match &a.left {
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::Paren(p)) => super::strip(&p.expr).clone(),
                ast::AssignTarget::Simple(ast::SimpleAssignTarget::TsAs(t)) => ast::Expr::TsAs(t.clone()),
                _ => return None,
            };
            if !of.is_ts_as() {
                return None;
            }
            let right = match a.op {
                ast::AssignOp::Assign => a.right.clone(),
                op => bin(a.span, op.to_update()?, &of, a.right.clone()),
            };
            Some(ast::Expr::Assign(ast::AssignExpr { span: a.span, op: ast::AssignOp::Assign, left: place(&of)?, right }))
        }
        _ => None,
    }
}

impl VisitMut for Pairs {
    fn visit_mut_stmts(&mut self, all: &mut Vec<ast::Stmt>) {
        all.visit_mut_children_with(self);
        lists(all, |all| all.iter().filter_map(|s| s.as_decl()?.as_var().map(|v| &**v)).collect());
    }

    fn visit_mut_module_items(&mut self, all: &mut Vec<ast::ModuleItem>) {
        all.visit_mut_children_with(self);
        lists(all, |all| all.iter().filter_map(|i| i.as_stmt()?.as_decl()?.as_var().map(|v| &**v)).collect());
    }

    /// `xs[i]!++`
    fn visit_mut_update_expr(&mut self, u: &mut ast::UpdateExpr) {
        u.visit_mut_children_with(self);
        if let ast::Expr::TsNonNull(n) = super::strip(&u.arg) {
            u.arg = Box::new(super::desugar::uncast(&n.expr).clone());
        }
    }

    /// `[a, b] = c ? [x, y] : [z, w]`
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        a.visit_mut_children_with(self);
        // `xs[i]! += 1`
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::TsNonNull(n)) = &a.left {
            match super::desugar::uncast(&n.expr) {
                ast::Expr::Member(m) => a.left = m.clone().into(),
                ast::Expr::Ident(i) => a.left = ast::BindingIdent::from(i.clone()).into(),
                _ => {}
            }
        }
        if let (ast::AssignOp::Assign, ast::AssignTarget::Pat(ast::AssignTargetPat::Array(names))) = (a.op, &a.left) {
            if let Some(of) = self.chosen(super::strip(&a.right)).filter(|of| of.elems.len() == names.elems.len()) {
                *a.right = ast::Expr::Array(of);
            }
        }
    }

    /// `{ ...(a && { b }) }`: what is false has no fields.
    fn visit_mut_object_lit(&mut self, o: &mut ast::ObjectLit) {
        o.visit_mut_children_with(self);
        for p in &mut o.props {
            let ast::PropOrSpread::Spread(s) = p else { continue };
            let ast::Expr::Bin(b) = super::strip(&s.expr) else { continue };
            if b.op == ast::BinaryOp::LogicalAnd {
                *p = if_so(s, &b.left, &b.right);
            }
        }
    }

    fn visit_mut_stmt(&mut self, s: &mut ast::Stmt) {
        s.visit_mut_children_with(self);
        if_there(s);
    }

    // A label belongs to the loop itself.
    fn visit_mut_labeled_stmt(&mut self, l: &mut ast::LabeledStmt) {
        l.body.visit_mut_children_with(self);
    }

    fn visit_mut_call_expr(&mut self, c: &mut ast::CallExpr) {
        c.visit_mut_children_with(self);
        typed_from(c);
        fixed_pairs(c);
    }

    // `const [a, b] = [x, y]` as `const a = x, b = y`.
    fn visit_mut_var_decl(&mut self, v: &mut ast::VarDecl) {
        v.visit_mut_children_with(self);
        v.decls.iter_mut().for_each(|d| self.own_type(d));
        if v.kind == ast::VarDeclKind::Var {
            return;
        }
        for d in std::mem::take(&mut v.decls) {
            match self.one_by_one(&d) {
                Some(all) => v.decls.extend(all),
                None => v.decls.push(d),
            }
        }
    }

    // `(...args: any) => any` takes a list of anything.
    fn visit_mut_rest_pat(&mut self, r: &mut ast::RestPat) {
        r.visit_mut_children_with(self);
        if let Some(t) = &mut r.type_ann {
            if matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsAnyKeyword) {
                let elem_type = t.type_ann.clone();
                t.type_ann = Box::new(ast::TsType::TsArrayType(ast::TsArrayType { span: t.span, elem_type }));
            }
        }
    }

    // `(this: void, x: number) => number`: such a function is not given a `this`.
    fn visit_mut_ts_fn_type(&mut self, f: &mut ast::TsFnType) {
        f.visit_mut_children_with(self);
        f.params.retain(|p| !matches!(p, ast::TsFnParam::Ident(b) if &*b.id.sym == "this" && !super::applied::typed_this(b.type_ann.as_deref())));
    }

    fn visit_mut_ts_call_signature_decl(&mut self, m: &mut ast::TsCallSignatureDecl) {
        m.visit_mut_children_with(self);
        m.params.retain(|p| !matches!(p, ast::TsFnParam::Ident(b) if &*b.id.sym == "this" && !super::applied::typed_this(b.type_ann.as_deref())));
    }

    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        m.visit_mut_children_with(self);
        m.params.retain(|p| !matches!(p, ast::TsFnParam::Ident(b) if &*b.id.sym == "this" && !super::applied::typed_this(b.type_ann.as_deref())));
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let Some(new) = cast_target(e) {
            *e = new;
        }
        e.visit_mut_children_with(self);
        // `Array(n)` is `new Array(n)`.
        if let ast::Expr::Call(c) = e {
            if let ast::Callee::Expr(f) = &c.callee {
                if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "Array") {
                    *e = ast::Expr::New(ast::NewExpr { span: c.span, ctxt: c.ctxt, callee: f.clone(), args: Some(std::mem::take(&mut c.args)), type_args: c.type_args.take() });
                }
            }
        }
        counted(e);
        filled_again(e);
        if takes_pairs(e) {
            let args = match e {
                ast::Expr::New(n) => n.args.as_mut(),
                ast::Expr::Call(c) => Some(&mut c.args),
                _ => None,
            };
            if let Some(ast::ExprOrSpread { spread: None, expr }) = args.and_then(|a| a.first_mut()) {
                mapped(expr);
            }
        }
    }
}

/// The closure `f` with `as const` at the array literals that it returns for
/// the tuples in `ret`, `[K, V]` or a list of those, if there are any.
pub(super) fn fixed(f: &ast::Expr, ret: &ast::TsType) -> Option<ast::Expr> {
    fn tuple(t: &ast::TsType) -> bool {
        match super::strip_ts(t) {
            ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::ReadOnly => tuple(&o.type_ann),
            // `[...D]` too, of which `D` is all.
            ast::TsType::TsTupleType(t) => t.elem_types.len() > 1 || matches!(&t.elem_types[..], [one] if one.ty.is_ts_rest_type()),
            _ => false,
        }
    }
    fn list(t: &ast::TsType) -> bool {
        match super::strip_ts(t) {
            ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::ReadOnly => list(&o.type_ann),
            ast::TsType::TsArrayType(a) => tuple(&a.elem_type),
            ast::TsType::TsTypeRef(r) => {
                let known = matches!(&r.type_name, ast::TsEntityName::Ident(i) if matches!(&*i.sym, "Array" | "ReadonlyArray" | "Iterable"));
                known && matches!(r.type_params.as_deref(), Some(p) if matches!(&p.params[..], [t] if tuple(t)))
            }
            _ => false,
        }
    }
    struct Fixed {
        list: bool,
        found: bool,
    }
    impl Fixed {
        fn literal(&mut self, e: &mut ast::Expr) {
            match e {
                ast::Expr::Paren(p) => self.literal(&mut p.expr),
                ast::Expr::Array(a) if self.list => {
                    self.list = false;
                    a.elems.iter_mut().flatten().filter(|e| e.spread.is_none()).for_each(|e| self.literal(&mut e.expr));
                    self.list = true;
                }
                ast::Expr::Array(a) => {
                    let span = a.span;
                    *e = ast::Expr::TsConstAssertion(ast::TsConstAssertion { span, expr: Box::new(e.clone()) });
                    self.found = true;
                }
                _ => {}
            }
        }
    }
    impl VisitMut for Fixed {
        fn visit_mut_return_stmt(&mut self, r: &mut ast::ReturnStmt) {
            if let Some(e) = &mut r.arg {
                self.literal(e);
            }
        }
        fn visit_mut_expr(&mut self, _: &mut ast::Expr) {}
        fn visit_mut_function(&mut self, _: &mut ast::Function) {}
        fn visit_mut_class(&mut self, _: &mut ast::Class) {}
    }
    let mut to = Fixed { list: list(ret), found: false };
    if !to.list && !tuple(ret) {
        return None;
    }
    let mut f = super::strip(f).clone();
    let ast::Expr::Arrow(a) = &mut f else { return None };
    match &mut *a.body {
        ast::ArrowFunctionBody::Expr(e) => to.literal(e),
        ast::ArrowFunctionBody::FunctionBody(b) => b.stmts.visit_mut_with(&mut to),
    }
    to.found.then_some(f)
}
