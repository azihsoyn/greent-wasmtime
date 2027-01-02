//! The `name` and `length` of functions: a function without a name has that
//! of the variable or property it is first stored in.

use std::collections::HashMap;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

/// The name of each function that has one, and how many parameters come before
/// the first with a default value, by where the function starts; and the
/// latter by the names of declared functions. 65,536 times the kind is added
/// to the number: 1 for an async function, 2 for a generator, 3 for both.
///
/// And what each call calls, as errors say it, by where the call is.
#[derive(Default)]
pub(super) struct Functions(pub(super) HashMap<u32, (String, usize)>, pub(super) HashMap<String, usize>, pub(super) HashMap<(u32, u32), String>);

/// What is added to the number of a function that has a `prototype`.
const PROTOTYPE: usize = 1 << 19;

/// `f` in "f is not a function", as V8 writes it.
fn called(e: &ast::Expr) -> Option<String> {
    let inner = || "(intermediate value)".to_string();
    Some(match super::strip(e) {
        ast::Expr::Ident(i) => i.sym.to_string(),
        ast::Expr::This(_) => "this".into(),
        ast::Expr::Lit(ast::Lit::Num(n)) => n.value.to_string(),
        ast::Expr::Lit(ast::Lit::Str(s)) => format!("\"{}\"", s.value.to_string_lossy()),
        ast::Expr::Array(a) if a.elems.is_empty() => "[]".into(),
        ast::Expr::Member(m) => {
            let of = called(&m.obj)?;
            match &m.prop {
                ast::MemberProp::Ident(p) => format!("{of}.{}", p.sym),
                ast::MemberProp::PrivateName(p) => format!("{of}[#{}]", p.name),
                ast::MemberProp::Computed(k) => match super::strip(&k.expr) {
                    ast::Expr::Lit(ast::Lit::Str(s)) => format!("{of}.{}", s.value.to_string_lossy()),
                    k @ (ast::Expr::Lit(ast::Lit::Num(_)) | ast::Expr::Ident(_) | ast::Expr::Member(_) | ast::Expr::Unary(_) | ast::Expr::Bin(_)) => format!("{of}[{}]", called(k)?),
                    _ => return None,
                },
            }
        }
        ast::Expr::SuperProp(p) => match &p.prop {
            ast::SuperProp::Ident(p) => format!("(intermediate value).{}", p.sym),
            _ => return None,
        },
        ast::Expr::Call(c) => match &c.callee {
            ast::Callee::Expr(f) => format!("{}(...)", called(f)?),
            _ => return None,
        },
        ast::Expr::Lit(ast::Lit::Regex(r)) => format!("/{}/{}", r.exp, r.flags),
        ast::Expr::Object(o) if o.props.is_empty() => "{}".into(),
        ast::Expr::Unary(u) if u.op == ast::UnaryOp::Minus && matches!(&*u.arg, ast::Expr::Lit(ast::Lit::Num(_))) => format!("-{}", called(&u.arg)?),
        ast::Expr::Bin(b) => format!("({} {} {})", called(&b.left)?, b.op.as_str(), called(&b.right)?),
        ast::Expr::Seq(s) => format!("({})", s.exprs.iter().map(|e| called(e)).collect::<Option<Vec<_>>>()?.join(" , ")),
        ast::Expr::OptChain(o) => match &*o.base {
            ast::OptChainBase::Member(m) => {
                let text = called(&ast::Expr::Member(m.clone()))?;
                match &m.prop {
                    ast::MemberProp::Ident(p) if o.optional => format!("{}?.{}", text.strip_suffix(&format!(".{}", p.sym))?, p.sym),
                    _ if o.optional => return None,
                    _ => text,
                }
            }
            ast::OptChainBase::Call(_) => return None,
        },
        ast::Expr::New(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Class(_) => inner(),
        _ => return None,
    })
}

fn count<'p>(params: impl Iterator<Item = &'p ast::Pat>) -> usize {
    params.take_while(|p| !matches!(p, ast::Pat::Assign(_) | ast::Pat::Rest(_))).count()
}

/// Notes the functions of the library that take their `this`.
pub(super) struct OfLibrary<'f>(pub(super) &'f mut Functions);

impl Visit for OfLibrary<'_> {
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        if let ("__bindThis", Some([ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })])) = (&*f.ident.sym, f.function.body.as_ref().map(|b| &b.stmts[..])) {
            let asks = |a: &ast::ArrowExpr| matches!(&*a.body, ast::ArrowFunctionBody::FunctionBody(b) if b.stmts.first().is_some_and(|s| s.is_if_stmt()));
            if let Some(a) = e.as_arrow().filter(|a| asks(a)) {
                self.0.0.insert(a.span.lo.0, ("%bound".into(), 0));
            }
        }
        f.visit_children_with(self);
    }
    fn visit_arrow_expr(&mut self, a: &ast::ArrowExpr) {
        if takes_this(a) {
            self.0.0.insert(a.span.lo.0, (String::new(), count(a.params.iter()) | super::this::TAKES));
        }
        a.visit_children_with(self);
    }
}

/// Whether `a` is a function of the library that starts with
/// `const t: any = __takeThis();`.
fn takes_this(a: &ast::ArrowExpr) -> bool {
    let ast::ArrowFunctionBody::FunctionBody(b) = &*a.body else { return false };
    let Some(ast::Stmt::Decl(ast::Decl::Var(d))) = b.stmts.first() else { return false };
    matches!(d.decls[0].init.as_deref(), Some(ast::Expr::Call(c)) if matches!(&c.callee, ast::Callee::Expr(f) if f.is_ident_ref_to("__takeThis")))
}

impl Functions {
    fn add(&mut self, at: u32, name: &str, params: usize) {
        let new = self.0.entry(at).or_insert_with(|| (String::new(), params));
        if new.0.is_empty() {
            new.0 = name.to_string();
        }
    }

    fn function(&mut self, f: &ast::Function, name: &str) {
        let this = |p: &&ast::Pat| !matches!(p, ast::Pat::Ident(i) if &*i.id.sym == "this");
        let kind = f.is_async as usize + 2 * f.is_generator as usize;
        self.add(f.span.lo.0, name, count(f.params.iter().map(|p| &p.pat).filter(this)) + (kind << 16));
    }

    /// `f` is no method.
    fn with_prototype(&mut self, f: &ast::Function) {
        if let Some(about) = self.0.get_mut(&f.span.lo.0).filter(|_| !f.is_async || f.is_generator) {
            about.1 |= PROTOTYPE;
        }
    }

    /// `name = value`
    fn stored(&mut self, name: &str, value: &ast::Expr) {
        match value {
            ast::Expr::Paren(p) => self.stored(name, &p.expr),
            ast::Expr::TsAs(a) => self.stored(name, &a.expr),
            ast::Expr::TsSatisfies(a) => self.stored(name, &a.expr),
            ast::Expr::TsNonNull(a) => self.stored(name, &a.expr),
            ast::Expr::Arrow(a) => {
                let bound = super::applied::of_bound(a, name).then(|| format!("bound {name}"));
                self.add(a.span.lo.0, bound.as_deref().unwrap_or(name), count(a.params.iter()) + ((a.is_async as usize) << 16));
            }
            ast::Expr::Fn(f) => {
                self.function(&f.function, f.ident.as_ref().map_or(name, |i| &i.sym));
                self.with_prototype(&f.function);
            }
            _ => {}
        }
    }
}

impl Functions {
    /// Notes that the call at `span` calls `f`.
    fn calls(&mut self, f: &ast::Expr, span: swc_common::Span) {
        // The compiler makes other names than those of the program.
        if let Some(text) = called(f).filter(|t| !t.contains(['%', '@']) && !t.contains("__") && !t.contains("$$")) {
            self.2.insert((span.lo.0, span.hi.0), text);
        }
    }
}

/// The value in `__callThis(function () { return value; }, C, [])`, which is
/// that of a static field.
fn of_field(e: &ast::Expr) -> &ast::Expr {
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = e else { return e };
    let inner = args.first().filter(|_| f.is_ident_ref_to("__callThis")).and_then(|a| a.expr.as_fn_expr()).and_then(|f| f.function.body.as_ref());
    match inner.map(|b| &b.stmts[..]) {
        Some([ast::Stmt::Return(ast::ReturnStmt { arg: Some(value), .. })]) => value,
        _ => e,
    }
}

impl Visit for Functions {
    fn visit_call_expr(&mut self, c: &ast::CallExpr) {
        if let ast::Callee::Expr(f) = &c.callee {
            self.calls(f, c.span);
            // What a field of a class on the base begins with.
            if let (true, [_, key, _, value]) = (f.is_ident_ref_to("__member"), &c.args[..]) {
                if let ast::Expr::Lit(ast::Lit::Str(key)) = &*key.expr {
                    self.stored(&key.value.to_string_lossy(), of_field(&value.expr));
                }
            }
        }
        c.visit_children_with(self);
    }
    fn visit_opt_call(&mut self, c: &ast::OptCall) {
        self.calls(&c.callee, c.span);
        c.visit_children_with(self);
    }
    fn visit_new_expr(&mut self, n: &ast::NewExpr) {
        self.calls(&n.callee, n.span);
        n.visit_children_with(self);
    }
    fn visit_expr(&mut self, e: &ast::Expr) {
        // Those that are stored nowhere come here first.
        e.visit_children_with(self);
        self.stored("", e);
        // `Math.max` as a value.
        if let ast::Expr::Member(ast::MemberExpr { span, obj, prop: ast::MemberProp::Ident(p) }) = e {
            if matches!(&**obj, ast::Expr::Ident(o) if matches!(&*o.sym, "Math" | "Object" | "JSON" | "Number" | "String" | "Array")) {
                let two = matches!(&*p.sym, "max" | "min" | "hypot" | "atan2" | "pow" | "imul" | "is" | "parse" | "parseInt");
                self.add(span.lo.0, &p.sym, 1 + two as usize);
            }
        }
    }
    fn visit_var_declarator(&mut self, d: &ast::VarDeclarator) {
        if let (ast::Pat::Ident(i), Some(init)) = (&d.name, &d.init) {
            self.stored(&i.id.sym, init);
            // TypeScript makes some of these declarations.
            let known = match &**init {
                ast::Expr::Arrow(a) => self.0.get(&a.span.lo.0),
                ast::Expr::Fn(f) => self.0.get(&f.function.span.lo.0),
                _ => None,
            };
            if let Some(length) = known.map(|k| k.1) {
                self.1.entry(i.id.sym.to_string()).or_insert(length);
            }
        }
        d.visit_children_with(self);
    }
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(i)) = &a.left {
            self.stored(&i.id.sym, &a.right);
        }
        a.visit_children_with(self);
    }
    fn visit_assign_pat(&mut self, a: &ast::AssignPat) {
        if let ast::Pat::Ident(i) = &*a.left {
            self.stored(&i.id.sym, &a.right);
        }
        a.visit_children_with(self);
    }
    fn visit_assign_pat_prop(&mut self, a: &ast::AssignPatProp) {
        if let Some(value) = &a.value {
            self.stored(&a.key.id.sym, value);
        }
        a.visit_children_with(self);
    }
    fn visit_prop(&mut self, p: &ast::Prop) {
        match p {
            ast::Prop::KeyValue(kv) => {
                if let Some(name) = super::objects::prop_name(&kv.key) {
                    self.stored(&name, &kv.value);
                }
            }
            ast::Prop::Method(m) => self.function(&m.function, &super::objects::prop_name(&m.key).unwrap_or_default()),
            _ => {}
        }
        p.visit_children_with(self);
    }
    fn visit_class_prop(&mut self, p: &ast::ClassProp) {
        if let (Some(name), Some(value)) = (super::objects::prop_name(&p.key), &p.value) {
            self.stored(&name, value);
        }
        p.visit_children_with(self);
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        self.function(&m.function, &super::objects::prop_name(&m.key).unwrap_or_default());
        m.visit_children_with(self);
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.function(&f.function, &f.ident.sym);
        self.with_prototype(&f.function);
        self.1.insert(f.ident.sym.to_string(), self.0[&f.function.span.lo.0].1);
        f.visit_children_with(self);
    }
}

/// Names the functions that are stored under symbols, once the keys of those
/// are known (`symbols.rs`).
pub(super) struct UnderSymbols<'a>(pub(super) &'a mut Functions);

/// `[iterator]`, for the key of a symbol.
fn of_symbol(key: &ast::PropName) -> Option<String> {
    let ast::PropName::Ident(i) = key else { return None };
    let name = Some(super::symbols::description(&i.sym)).filter(|_| super::symbols::is_key(&i.sym))?;
    Some(if name.is_empty() { name } else { format!("[{name}]") })
}

impl Visit for UnderSymbols<'_> {
    fn visit_prop(&mut self, p: &ast::Prop) {
        match p {
            ast::Prop::KeyValue(kv) => of_symbol(&kv.key).iter().for_each(|n| self.0.stored(n, &kv.value)),
            ast::Prop::Method(m) => of_symbol(&m.key).iter().for_each(|n| self.0.function(&m.function, n)),
            _ => {}
        }
        p.visit_children_with(self);
    }
    fn visit_class_prop(&mut self, p: &ast::ClassProp) {
        if let (Some(name), Some(value)) = (of_symbol(&p.key), &p.value) {
            self.0.stored(&name, value);
        }
        p.visit_children_with(self);
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        of_symbol(&m.key).iter().for_each(|n| self.0.function(&m.function, n));
        m.visit_children_with(self);
    }
}

/// The name that `inside` gave this for.
pub(super) fn outside(name: &str) -> String {
    let mut parts = name.split('^');
    let mut out = parts.next().unwrap_or_default().to_string();
    let rest: Vec<&str> = parts.collect();
    let mut i = 0;
    while i < rest.len() {
        // A character and what follows it.
        match u32::from_str_radix(rest[i], 16).ok().and_then(char::from_u32).filter(|_| i + 1 < rest.len()) {
            Some(c) => {
                out.push(c);
                out.push_str(rest[i + 1]);
                i += 2;
            }
            None => {
                out.push('^');
                out.push_str(rest[i]);
                i += 1;
            }
        }
    }
    out
}

/// The name of a method as a part of a name in the module, where `x y` has a
/// character that cannot be there.
pub(super) fn inside(name: &str) -> std::borrow::Cow<'_, str> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-./:<=>?@\\^_`|~".contains(c);
    if name.chars().all(plain) {
        return name.into();
    }
    name.chars().map(|c| if plain(c) && c != '^' { c.to_string() } else { format!("^{:x}^", c as u32) }).collect::<String>().into()
}
