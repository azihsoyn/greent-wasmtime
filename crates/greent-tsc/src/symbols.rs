//! `Symbol()`. A symbol is a `__Symbol` (`library.ts`), and its `__key` is
//! the name of the properties it stands for. A `const` of a file that is a
//! symbol has its name here, so `x[k]` is as fast as `x.k`. The names start
//! with `@`, and `Object.keys` and the like leave them out.

use std::collections::{HashMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::{records::{arg, ident, text}, strip, Compiler, Ty};

/// What the keys of symbols start with.
pub(super) const KEY: &str = "@@:";

/// And those of `Symbol.for`.
const FOR: &str = "@@:for:";

/// The methods that `using` calls (`usings.rs`).
const DISPOSE: &str = "@@:Symbol.dispose";
const ASYNC_DISPOSE: &str = "@@:Symbol.asyncDispose";

/// Whether `name` is the key of a symbol.
pub(super) fn is_key(name: &str) -> bool {
    name.starts_with(KEY) || matches!(name, "@iterator" | "@asyncIterator")
}

/// The description of the symbol with this key; `__symbolText` in
/// `library.ts` does the same.
pub(super) fn description(key: &str) -> String {
    if let Some(name) = key.strip_prefix(FOR) {
        return name.into();
    }
    match key.strip_prefix(KEY) {
        Some(k) if k.starts_with("Symbol.") => k.into(),
        Some(k) => k.split_once(':').map_or("", |k| k.1).into(),
        None => format!("Symbol.{}", key.trim_start_matches('@')),
    }
}

fn call(f: &str, args: Vec<ast::ExprOrSpread>, span: Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(f, span))), args, ..Default::default() })
}

/// `b` of `(a, b)`, which bundlers write for `a` of another file and `b`.
fn last(e: &ast::Expr) -> &ast::Expr {
    match strip(e) {
        ast::Expr::Seq(s) => match s.exprs.split_last() {
            Some((e, before)) if before.iter().all(|e| matches!(strip(e), ast::Expr::Ident(_) | ast::Expr::Lit(_))) => last(e),
            _ => e,
        },
        _ => e,
    }
}

/// The key of `Symbol.iterator` and the others that the language has.
fn known(e: &ast::Expr) -> Option<(String, String)> {
    let e = last(e);
    if let ast::Expr::Call(c) = strip(e) {
        // `Symbol.for("name")`
        return match &c.args[..] {
            [a] if a.spread.is_none() && super::is_member(&c.callee, "Symbol", "for") => match &*a.expr {
                ast::Expr::Lit(ast::Lit::Str(s)) => s.value.as_str().map(|s| (format!("{FOR}{s}"), s.to_string())),
                _ => None,
            },
            _ => None,
        };
    }
    let ast::Expr::Member(m) = strip(e) else { return None };
    // `util.inspect.custom`
    let inspect = |e: &ast::Expr| match e {
        ast::Expr::Ident(i) => &*i.sym == "inspect",
        ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) => &*p.sym == "inspect",
        _ => false,
    };
    if inspect(&m.obj) && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "custom") {
        return Some((super::primitives::CUSTOM.into(), "nodejs.util.inspect.custom".into()));
    }
    let (ast::Expr::Ident(o), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) else { return None };
    if &*o.sym != "Symbol" {
        return None;
    }
    let key = match &*p.sym {
        x @ ("iterator" | "asyncIterator") => format!("@{x}"),
        x @ ("toStringTag" | "toPrimitive" | "hasInstance" | "species" | "dispose" | "asyncDispose" | "isConcatSpreadable" | "unscopables" | "match" | "matchAll" | "replace" | "search" | "split") => format!("{KEY}Symbol.{x}"),
        _ => return None,
    };
    Some((key, format!("Symbol.{}", p.sym)))
}

/// The key of such a symbol that is a value, also after `rewrite`.
pub(super) fn key_of(e: &ast::Expr) -> Option<String> {
    if let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = strip(e) {
        if let (true, Some(ast::Expr::Lit(ast::Lit::Str(k)))) = (f.is_ident_ref_to("__symbolAt"), args.first().map(|a| &*a.expr)) {
            return k.value.as_str().map(str::to_string);
        }
    }
    known(e).map(|k| k.0)
}

/// Whether this is a call of `Symbol` itself.
fn makes(e: &ast::Expr) -> bool {
    matches!(strip(e), ast::Expr::Call(c) if matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == "Symbol")))
}

#[derive(Default)]
struct Symbols {
    /// The keys of the constants, by the names they have for now.
    keys: HashMap<String, String>,
    /// The key of the symbol that is made next, if it is one of those.
    next: Option<String>,
    error: Option<(Span, String)>,
    /// Whether the methods with which `s.match(x)` and the like ask `x` can be
    /// declared.
    asks: bool,
}

/// The symbols of what the methods of strings ask of a pattern.
const ASKS: [&str; 5] = ["match", "matchAll", "search", "replace", "split"];

/// The name of the method that `s.method(x)` calls on `x`.
pub(super) fn asked(method: &str) -> Option<String> {
    ASKS.contains(&method).then(|| format!("{KEY}Symbol.{method}"))
}

/// Whether `keys` has one of these.
pub(super) fn asks(keys: &std::collections::HashSet<String>) -> bool {
    ASKS.iter().any(|m| keys.contains(&format!("{KEY}Symbol.{m}")))
}

/// Takes `static get [Symbol.species]()` out of the classes that extend
/// `RegExp`: what makes others of them here makes a `RegExp`. Also out of any
/// class that has no others in the file which extend it, if it gives the class
/// itself, as without it.
#[derive(Default)]
struct Species {
    javascript: bool,
    /// The names of the class that is next.
    names: Vec<String>,
    extended: HashSet<String>,
}

impl Visit for Species {
    fn visit_class(&mut self, c: &ast::Class) {
        if let Some(ast::Expr::Ident(i)) = c.super_class.as_deref() {
            self.extended.insert(i.sym.to_string());
        }
        c.visit_children_with(self);
    }
}

impl Species {
    /// Whether the getter `m` gives the class with one of `names`.
    fn itself(&self, m: &ast::ClassMethod, names: &[String]) -> bool {
        let Some([ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })]) = m.function.body.as_ref().map(|b| &b.stmts[..]) else { return false };
        match strip(e) {
            ast::Expr::This(_) => true,
            ast::Expr::Ident(i) => names.iter().any(|n| *n == *i.sym) && !names.iter().any(|n| self.extended.contains(n)),
            _ => false,
        }
    }
}

impl VisitMut for Species {
    fn visit_mut_class_decl(&mut self, c: &mut ast::ClassDecl) {
        self.names = vec![c.ident.sym.to_string()];
        c.visit_mut_children_with(self);
    }
    fn visit_mut_class_expr(&mut self, c: &mut ast::ClassExpr) {
        self.names.extend(c.ident.iter().map(|i| i.sym.to_string()));
        c.visit_mut_children_with(self);
    }
    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(ast::Expr::Class(_))) = (&d.name, d.init.as_deref()) {
            self.names = vec![i.id.sym.to_string()];
        }
        d.visit_mut_children_with(self);
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        let names = std::mem::take(&mut self.names);
        c.visit_mut_children_with(self);
        c.body.retain(|m| !matches!(m, ast::ClassMember::Method(m) if m.is_static && m.kind == ast::MethodKind::Getter && matches!(&m.key, ast::PropName::Computed(k) if known(&k.expr).is_some_and(|k| k.1 == "Symbol.species")) && self.itself(m, &names)));
        if self.javascript || !matches!(c.super_class.as_deref(), Some(ast::Expr::Ident(i)) if &*i.sym == "RegExp") {
            return;
        }
        let species = |k: &ast::PropName| matches!(k, ast::PropName::Computed(c) if known(&c.expr).is_some_and(|k| k.1 == "Symbol.species"));
        c.body.retain(|m| !matches!(m, ast::ClassMember::Method(m) if m.is_static && m.kind == ast::MethodKind::Getter && species(&m.key)));
    }
}

impl Symbols {
    fn key(&self, e: &ast::Expr) -> Option<String> {
        if let ast::Expr::Ident(i) = strip(last(e)) {
            return self.keys.get(&*i.sym).cloned();
        }
        known(e).map(|k| k.0)
    }
}

impl VisitMut for Symbols {
    fn visit_mut_prop_name(&mut self, p: &mut ast::PropName) {
        if let ast::PropName::Computed(c) = p {
            // What the language does with the others is missing.
            if let Some((_, name)) = known(&c.expr).filter(|k| !(self.asks && ASKS.iter().any(|m| k.0 == format!("{KEY}Symbol.{m}")))).filter(|k| k.0.starts_with(KEY) && !k.0.starts_with(FOR) && ![super::primitives::TO_PRIMITIVE, super::primitives::TAG, DISPOSE, ASYNC_DISPOSE].contains(&&*k.0)) {
                self.error.get_or_insert((c.span, format!("`{name}` is not supported yet")));
            }
            if let Some(k) = self.key(&c.expr) {
                *p = ast::PropName::Ident(ast::IdentName::new(k.into(), c.span));
                return;
            }
        }
        p.visit_mut_children_with(self);
    }

    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        if let ast::MemberProp::Computed(c) = p {
            if let Some(k) = self.key(&c.expr) {
                *p = ast::MemberProp::Ident(ast::IdentName::new(k.into(), c.span));
                return;
            }
        }
        p.visit_mut_children_with(self);
    }

    /// `super[Symbol.iterator]()`
    fn visit_mut_super_prop(&mut self, p: &mut ast::SuperProp) {
        if let ast::SuperProp::Computed(c) = p {
            if let Some(k) = self.key(&c.expr) {
                *p = ast::SuperProp::Ident(ast::IdentName::new(k.into(), c.span));
                return;
            }
        }
        p.visit_mut_children_with(self);
    }

    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        if let Some(k) = self.key(&p.key).filter(|_| p.computed) {
            (*p.key, p.computed) = (ident(&k, p.span), false);
        }
        p.visit_mut_children_with(self);
    }

    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        if let Some(k) = self.key(&m.key).filter(|_| m.computed) {
            (*m.key, m.computed) = (ident(&k, m.span), false);
        }
        m.visit_mut_children_with(self);
    }

    fn visit_mut_var_declarator(&mut self, d: &mut ast::VarDeclarator) {
        if let ast::Pat::Ident(i) = &d.name {
            self.next = self.keys.get(&*i.id.sym).cloned();
        }
        d.visit_mut_children_with(self);
        self.next = None;
    }

    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        let symbol = |t: &ast::TsType| matches!(t, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsSymbolKeyword);
        let own = symbol(t) || matches!(t, ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::Unique && symbol(&o.type_ann));
        if !own {
            return t.visit_mut_children_with(self);
        }
        let span = t.span();
        *t = ast::TsType::TsTypeRef(ast::TsTypeRef { span, type_name: ast::TsEntityName::Ident(ast::Ident::new_no_ctxt("__Symbol".into(), span)), type_params: None });
    }

    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        let next = self.next.take().filter(|_| makes(e));
        if let Some((key, name)) = known(e) {
            let span = e.span();
            *e = call("__symbolAt", vec![arg(text(&key, span)), arg(text(&name, span))], span);
            return;
        }
        if let ast::Expr::Bin(b) = &mut *e {
            if let Some(k) = self.key(&b.left).filter(|_| b.op == ast::BinaryOp::In) {
                *b.left = text(&k, b.left.span());
            }
        }
        e.visit_mut_children_with(self);
        let ast::Expr::Call(c) = &mut *e else { return };
        let ast::Callee::Expr(f) = &mut c.callee else { return };
        match &mut **f {
            ast::Expr::Ident(i) if &*i.sym == "Symbol" => {
                i.sym = "__symbol".into();
                if c.args.is_empty() {
                    c.args.push(arg(ident("undefined", c.span)));
                }
                c.args.extend(next.map(|k| arg(text(&k, c.span))));
            }
            ast::Expr::Member(m) if matches!(&*m.obj, ast::Expr::Ident(o) if &*o.sym == "Symbol") => {
                let ast::MemberProp::Ident(p) = &m.prop else { return };
                match &*p.sym {
                    "for" => **f = ident("__symbolFor", m.span),
                    "keyFor" => **f = ident("__symbolKeyFor", m.span),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

impl Compiler<'_> {
    /// Whether the program makes symbols.
    pub(super) fn has_symbols(&self) -> bool {
        ["__symbol", "__symbolAt", "__symbolFor"].iter().any(|f| self.spec.library.contains(*f))
    }

    /// The number of the class of symbols, if `ty` is one.
    pub(super) fn is_symbol(&self, ty: Ty) -> bool {
        matches!(ty, Ty::Obj(c) if self.classes[c].name == "__Symbol")
    }
}

/// Whether the file has a `Symbol` of its own.
fn declares(m: &ast::Module) -> bool {
    let mut names = std::collections::HashSet::new();
    for i in &m.body {
        match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => super::modules::declared(d, &mut names),
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => super::modules::declared(&e.decl, &mut names),
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(i)) => names.extend(i.specifiers.iter().map(|s| s.local().sym.to_string())),
            _ => {}
        }
    }
    names.contains("Symbol")
}

/// Replaces the symbols in the interfaces of the library, `Disposable` and
/// `AsyncDisposable`, and in the two stacks for `using`.
pub(super) fn interfaces(m: &mut ast::Module) {
    for i in &mut m.body {
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsInterface(t))) = i {
            t.visit_mut_with(&mut Symbols::default());
        }
        if let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Class(c))) = i {
            if c.ident.sym.ends_with("DisposableStack") || matches!(&*c.ident.sym, "RegExp" | "__Timer") {
                c.visit_mut_with(&mut Symbols::default());
            }
        }
    }
}

/// What the names of the constants end with meanwhile.
const OWN: &str = "%symbol";

/// Gives them their names again.
struct Again;

impl VisitMut for Again {
    fn visit_mut_ident(&mut self, i: &mut ast::Ident) {
        if let Some(name) = i.sym.strip_suffix(OWN) {
            i.sym = name.into();
        }
    }
}

/// `var K = Symbol("k")`, as bundlers write it, as a constant if nothing else
/// is stored in `K`.
fn constants(m: &mut ast::Module) {
    let one = |d: &ast::VarDeclarator| d.name.is_ident() && d.init.as_deref().is_some_and(|e| makes(e) || known(e).is_some_and(|k| k.0.starts_with(FOR)));
    let any = m.body.iter().any(|i| matches!(i, ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.kind != ast::VarDeclKind::Const && v.decls.iter().any(one)));
    if !any {
        return;
    }
    let mut stored = Stored::default();
    m.visit_with(&mut stored);
    let mut out = Vec::new();
    for i in std::mem::take(&mut m.body) {
        match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) if v.kind != ast::VarDeclKind::Const && v.decls.iter().any(one) => {
                for d in v.decls {
                    let fixed = one(&d) && d.name.as_ident().is_some_and(|i| stored.names.get(&*i.id.sym) == Some(&1));
                    let kind = if fixed { ast::VarDeclKind::Const } else { v.kind };
                    out.push(ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: v.span, kind, decls: vec![d], ..Default::default() })))));
                }
            }
            i => out.push(i),
        }
    }
    m.body = out;
}

/// How often each name gets a value. One that a function inside declares is
/// another.
#[derive(Default)]
pub(super) struct Stored {
    names: HashMap<String, usize>,
    inside: bool,
}

impl Stored {
    pub(super) fn once(&self, name: &str) -> bool {
        self.names.get(name) == Some(&1)
    }
}

impl Visit for Stored {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        *self.names.entry(i.id.sym.to_string()).or_default() += !self.inside as usize;
    }
    fn visit_assign_pat_prop(&mut self, p: &ast::AssignPatProp) {
        *self.names.entry(p.key.id.sym.to_string()).or_default() += if self.inside { 0 } else { 2 };
    }
    fn visit_function(&mut self, f: &ast::Function) {
        let old = std::mem::replace(&mut self.inside, true);
        f.visit_children_with(self);
        self.inside = old;
    }
    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        let old = std::mem::replace(&mut self.inside, true);
        f.visit_children_with(self);
        self.inside = old;
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        let mut left = super::infer::Names::default();
        match &a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) => left.0.push(i.id.clone()),
            ast::AssignTarget::Pat(p) => p.visit_with(&mut left),
            // `this[K] = value`
            _ => {}
        }
        left.0.iter().for_each(|i| *self.names.entry(i.sym.to_string()).or_default() += 2);
        a.visit_children_with(self);
    }
}

/// `var K = Symbol("k")` in a function with a class that has a `[K]`, as a
/// constant of the file: bundlers put each module in such a function, which
/// runs once.
#[derive(Default)]
struct InFunctions(Vec<ast::Stmt>);

impl InFunctions {
    fn body(&mut self, params: HashSet<String>, body: &mut ast::FunctionBody) {
        let one = |d: &ast::VarDeclarator| match (d.name.as_ident(), d.init.as_deref().map(strip)) {
            (Some(_), Some(e @ ast::Expr::Call(c))) if makes(e) && c.args.iter().all(|a| a.spread.is_none() && a.expr.is_lit()) => true,
            // `Symbol.for("k")` and `Symbol.iterator`
            (Some(_), Some(e)) => known(e).is_some(),
            _ => false,
        };
        if !body.stmts.iter().any(|s| matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.iter().any(one))) {
            return;
        }
        #[derive(Default)]
        struct Keys(HashSet<String>);
        impl Visit for Keys {
            fn visit_class_member(&mut self, m: &ast::ClassMember) {
                let key = match m {
                    ast::ClassMember::Method(m) => Some(&m.key),
                    ast::ClassMember::ClassProp(p) => Some(&p.key),
                    _ => None,
                };
                if let Some(ast::PropName::Computed(c)) = key {
                    self.0.extend(strip(&c.expr).as_ident().map(|i| i.sym.to_string()));
                }
                m.visit_children_with(self);
            }
        }
        let (mut keys, mut stored) = (Keys::default(), Stored::default());
        body.stmts.visit_with(&mut keys);
        body.stmts.visit_with(&mut stored);
        let mut names = Vec::new();
        for s in &mut body.stmts {
            let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
            for d in std::mem::take(&mut v.decls) {
                let name = d.name.as_ident().map(|i| i.id.sym.to_string()).unwrap_or_default();
                if !one(&d) || !keys.0.contains(&name) || params.contains(&name) || stored.names.get(&name) != Some(&1) {
                    v.decls.push(d);
                    continue;
                }
                let new = format!("{name}%of{}", d.span.lo.0);
                let mut d = d;
                if let ast::Pat::Ident(i) = &mut d.name {
                    i.id.sym = new.as_str().into();
                }
                self.0.push(ast::Stmt::Decl(ast::Decl::Var(Box::new(ast::VarDecl { span: v.span, kind: ast::VarDeclKind::Const, decls: vec![d], ..Default::default() }))));
                names.push((name, new));
            }
        }
        if names.is_empty() {
            return;
        }
        body.stmts.retain(|s| !matches!(s, ast::Stmt::Decl(ast::Decl::Var(v)) if v.decls.is_empty()));
        let mut rename = super::nested::Global::all(names.iter().map(|(a, b)| (&**a, &**b)));
        body.stmts.iter_mut().for_each(|s| s.visit_mut_with(&mut rename));
    }
}

impl VisitMut for InFunctions {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        f.visit_mut_children_with(self);
        let params = super::nested::heads(&f.params);
        if let Some(b) = &mut f.body {
            self.body(params, b);
        }
    }
    fn visit_mut_arrow_expr(&mut self, f: &mut ast::ArrowExpr) {
        f.visit_mut_children_with(self);
        let params = super::nested::heads(&f.params);
        if let ast::ArrowFunctionBody::FunctionBody(b) = &mut *f.body {
            self.body(params, b);
        }
    }
}

/// Takes such symbols out of the functions of a file.
pub(super) fn of_functions(m: &mut ast::Module) {
    if declares(m) {
        return;
    }
    let mut inside = InFunctions::default();
    m.visit_mut_with(&mut inside);
    // After the imports.
    let at = m.body.iter().position(|i| !i.is_module_decl()).unwrap_or(m.body.len());
    m.body.splice(at..at, inside.0.into_iter().map(ast::ModuleItem::Stmt));
}

/// Replaces the symbols of a file.
pub(super) fn rewrite(m: &mut ast::Module, javascript: bool) -> Result<(), (Span, String)> {
    if declares(m) {
        return Ok(());
    }
    let mut species = Species { javascript, ..Species::default() };
    m.visit_with(&mut species);
    m.visit_mut_with(&mut species);
    if javascript {
        constants(m);
    }
    let mut symbols = Symbols { asks: !javascript, ..Symbols::default() };
    let mut consts = Vec::new();
    for i in &m.body {
        let d = match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &e.decl,
            _ => continue,
        };
        let ast::Decl::Var(v) = d else { continue };
        for d in v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const) {
            let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) else { continue };
            let shared = known(init).map(|k| k.0).filter(|k| k.starts_with(FOR));
            if i.id.sym.is_ascii() && (makes(init) || shared.is_some()) {
                // Its description is in the key, for `console.log`.
                let description = match strip(init) {
                    ast::Expr::Call(c) => match c.args.first().map(|a| &*a.expr) {
                        Some(ast::Expr::Lit(ast::Lit::Str(s))) => s.value.as_str().unwrap_or_default().to_string(),
                        _ => String::new(),
                    },
                    _ => String::new(),
                };
                consts.push((i.id.sym.to_string(), shared.unwrap_or_else(|| format!("{KEY}{}.{}:{description}", i.id.sym, i.id.span.lo.0))));
            }
        }
    }
    // Locals can hide them, so they have names of their own meanwhile.
    let own: Vec<(String, String)> = consts.iter().map(|(name, _)| (name.clone(), format!("{name}{OWN}"))).collect();
    if !own.is_empty() {
        m.visit_mut_with(&mut super::nested::Global::all(own.iter().map(|(a, b)| (&**a, &**b))));
    }
    symbols.keys.extend(consts.into_iter().map(|(name, key)| (format!("{name}{OWN}"), key)));
    m.visit_mut_with(&mut symbols);
    if !symbols.keys.is_empty() {
        m.visit_mut_with(&mut Again);
    }
    symbols.error.map_or(Ok(()), Err)
}

/// Replaces the constants that are keys in the types and classes of the whole
/// program, where `rewrite` has seen only those of the file itself: symbols,
/// and names as in `{ [KING]: boolean }`.
pub(super) fn joined(body: &mut Vec<ast::ModuleItem>) {
    #[derive(Default)]
    struct Keys(HashSet<String>);
    impl Keys {
        fn add(&mut self, e: &ast::Expr) {
            self.0.extend(strip(e).as_ident().map(|i| i.sym.to_string()));
        }
    }
    impl Visit for Keys {
        fn visit_computed_prop_name(&mut self, c: &ast::ComputedPropName) {
            self.add(&c.expr);
            c.visit_children_with(self);
        }
        fn visit_ts_property_signature(&mut self, p: &ast::TsPropertySignature) {
            if p.computed {
                self.add(&p.key);
            }
            p.visit_children_with(self);
        }
        fn visit_ts_method_signature(&mut self, m: &ast::TsMethodSignature) {
            if m.computed {
                self.add(&m.key);
            }
            m.visit_children_with(self);
        }
    }
    let mut keys = Keys::default();
    body.iter().for_each(|i| i.visit_with(&mut keys));
    if keys.0.is_empty() {
        return;
    }
    let mut symbols = Symbols::default();
    let mut names = Names::default();
    let mut hidden = Vec::new();
    for i in body.iter() {
        let ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::Var(v))) = i else { continue };
        for d in v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const) {
            let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) else { continue };
            if !keys.0.contains(&*i.id.sym) {
                continue;
            }
            let own = format!("{}%key", i.id.sym);
            let text = |a: Option<&ast::ExprOrSpread>| match a.map(|a| &*a.expr) {
                Some(ast::Expr::Lit(ast::Lit::Str(s))) => s.value.as_str().map(String::from),
                _ => None,
            };
            let init = match strip(init) {
                ast::Expr::TsConstAssertion(a) => strip(&a.expr),
                e => e,
            };
            match init {
                ast::Expr::Lit(ast::Lit::Str(s)) => {
                    let Some(s) = s.value.as_str() else { continue };
                    names.0.insert(own.clone(), s.into());
                }
                ast::Expr::Call(c) => {
                    let of = |n: &str| matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if &*i.sym == n));
                    let key = if of("__symbolAt") { text(c.args.first()) } else if of("__symbol") { text(c.args.get(1)) } else { None };
                    let Some(key) = key else { continue };
                    symbols.keys.insert(own.clone(), key);
                }
                _ => continue,
            }
            hidden.push((i.id.sym.to_string(), own));
        }
    }
    if hidden.is_empty() {
        return;
    }
    let mut m = ast::Module { span: swc_common::DUMMY_SP, body: std::mem::take(body), shebang: None };
    for (name, own) in &hidden {
        m.visit_mut_with(&mut super::nested::Global::one(name, own));
    }
    m.visit_mut_with(&mut Keyed(&symbols));
    m.visit_mut_with(&mut names);
    for (name, own) in &hidden {
        m.visit_mut_with(&mut super::nested::Rename(own, name));
    }
    *body = m.body;
}

/// Only the keys, as the rest is done.
struct Keyed<'s>(&'s Symbols);

impl VisitMut for Keyed<'_> {
    fn visit_mut_prop_name(&mut self, p: &mut ast::PropName) {
        p.visit_mut_children_with(self);
        if let ast::PropName::Computed(c) = p {
            if let Some(k) = self.0.key(&c.expr) {
                *p = ast::PropName::Ident(ast::IdentName::new(k.into(), c.span));
            }
        }
    }
    fn visit_mut_member_prop(&mut self, p: &mut ast::MemberProp) {
        p.visit_mut_children_with(self);
        if let ast::MemberProp::Computed(c) = p {
            if let Some(k) = self.0.key(&c.expr) {
                *p = ast::MemberProp::Ident(ast::IdentName::new(k.into(), c.span));
            }
        }
    }
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        if let Some(k) = self.0.key(&p.key).filter(|_| p.computed) {
            (*p.key, p.computed) = (ident(&k, p.span), false);
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        if let Some(k) = self.0.key(&m.key).filter(|_| m.computed) {
            (*m.key, m.computed) = (ident(&k, m.span), false);
        }
        m.visit_mut_children_with(self);
    }
    fn visit_mut_bin_expr(&mut self, b: &mut ast::BinExpr) {
        if let Some(k) = self.0.key(&b.left).filter(|_| b.op == ast::BinaryOp::In) {
            *b.left = text(&k, b.left.span());
        }
        b.visit_mut_children_with(self);
    }
}

/// Constants that are strings, as names in types and classes. Elsewhere
/// `o[K]` is `o.k` without this.
#[derive(Default)]
struct Names(HashMap<String, String>);

impl Names {
    fn of(&self, e: &ast::Expr) -> Option<&String> {
        strip(e).as_ident().and_then(|i| self.0.get(&*i.sym))
    }
    fn member(&self, p: &mut ast::PropName) {
        if let ast::PropName::Computed(c) = p {
            if let Some(k) = self.of(&c.expr) {
                *p = ast::PropName::Ident(ast::IdentName::new(k.as_str().into(), c.span));
            }
        }
    }
}

impl VisitMut for Names {
    fn visit_mut_ts_property_signature(&mut self, p: &mut ast::TsPropertySignature) {
        if let Some(k) = self.of(&p.key).filter(|_| p.computed) {
            (*p.key, p.computed) = (ident(k, p.span), false);
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_ts_method_signature(&mut self, m: &mut ast::TsMethodSignature) {
        if let Some(k) = self.of(&m.key).filter(|_| m.computed) {
            (*m.key, m.computed) = (ident(k, m.span), false);
        }
        m.visit_mut_children_with(self);
    }
    fn visit_mut_class_prop(&mut self, p: &mut ast::ClassProp) {
        self.member(&mut p.key);
        p.visit_mut_children_with(self);
    }
    fn visit_mut_class_method(&mut self, m: &mut ast::ClassMethod) {
        self.member(&mut m.key);
        m.visit_mut_children_with(self);
    }
}
