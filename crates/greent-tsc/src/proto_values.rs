//! `P.prototype.x = null;` where instances store an `x` of their own later.
//! The value of the prototype gets the name `%x`, which no program can write,
//! and `o.x` reads that one where `o` has no `x`:
//! `"x" in o ? o.x : o.%x`.
use super::{objects::prop_name, prototypes::{prototype, values}, strip};
use std::collections::HashSet;
use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

/// Names that values that are no instances have, too.
const COMMON: [&str; 7] = ["constructor", "length", "message", "name", "prototype", "size", "stack"];

/// The constants that hold no function.
pub(super) fn constants<'s>(stmts: impl Iterator<Item = &'s ast::Stmt>) -> HashSet<String> {
    fn is_value(e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Lit(_) | ast::Expr::Array(_) | ast::Expr::Object(_) | ast::Expr::New(_) | ast::Expr::Unary(_) | ast::Expr::Tpl(_) | ast::Expr::Bin(_) => true,
            ast::Expr::Call(c) => matches!(&c.callee, ast::Callee::Expr(f) if matches!(&**f, ast::Expr::Ident(i) if matches!(&*i.sym, "BigInt" | "__bigFrom" | "Number" | "String" | "Symbol"))),
            _ => false,
        }
    }
    let mut out = HashSet::new();
    for s in stmts {
        let ast::Stmt::Decl(ast::Decl::Var(v)) = s else { continue };
        for d in v.decls.iter().filter(|_| v.kind == ast::VarDeclKind::Const) {
            let (Some(name), Some(init)) = (d.name.as_ident(), d.init.as_deref()) else { continue };
            // One can also hold another.
            // Those that `protos.rs` makes hold what is given to several.
            if is_value(init) || name.id.sym.starts_with("%proto") || matches!(strip(init), ast::Expr::Ident(i) if out.contains(&*i.sym)) {
                out.insert(name.id.sym.to_string());
            }
        }
    }
    out
}

pub(super) fn rewrite(files: &mut [Vec<ast::Stmt>]) {
    let constants = constants(files.iter().flatten());
    // `P.prototype.x = C;` with such a constant.
    let of_constant = |s: &ast::Stmt| -> Option<(String, ast::MemberExpr, ast::Expr)> {
        let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), right, .. }) = &*s.as_expr()?.expr else { return None };
        prototype(&m.obj)?;
        let x = m.prop.as_ident()?;
        right.as_ident().filter(|i| constants.contains(&*i.sym) || i.sym.starts_with(super::bigint::LITERAL))?;
        Some((x.sym.to_string(), m.clone(), (**right).clone()))
    };
    let named = |s: &ast::Stmt| values(s).map(|(_, x)| x.to_string()).or_else(|| of_constant(s).map(|c| c.0));
    let mut names: HashSet<String> = files.iter().flatten().filter_map(named).filter(|x| !COMMON.contains(&&**x)).collect();
    let mut methods = HashSet::new();
    if !names.is_empty() {
        files.iter_mut().for_each(|f| f.visit_mut_with(&mut Dotted(&names)));
        let mut stores = Stores::default();
        files.iter().flatten().filter(|s| named(s).is_none()).for_each(|s| s.visit_with(&mut stores));
        names.retain(|x| stores.stored.contains(x) && !stores.others.contains(x));
        methods = stores.methods;
        if !names.is_empty() {
            files.iter_mut().for_each(|f| f.visit_mut_with(&mut Open(&names)));
        }
    }
    for s in files.iter_mut().flatten() {
        let hidden = named(s).filter(|x| names.contains(x)).map(|x| hidden(&x));
        if let Some((_, mut m, value)) = of_constant(s) {
            if let Some(x) = hidden {
                m.prop = ast::MemberProp::Ident(ast::IdentName::new(x.into(), m.span));
            }
            *s = super::protos::getter(&ast::Expr::Member(m), value, s.span());
        } else if let Some(x) = hidden {
            let ast::Stmt::Expr(e) = s else { continue };
            let ast::Expr::Assign(a) = &mut *e.expr else { continue };
            let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &mut a.left else { continue };
            m.prop = ast::MemberProp::Ident(ast::IdentName::new(x.into(), m.span));
        } else if !names.is_empty() {
            s.visit_mut_with(&mut Reads { names: &names, methods: &methods });
        }
    }
}

/// Makes `o["x"]` an `o.x`.
struct Dotted<'n>(&'n HashSet<String>);

impl VisitMut for Dotted<'_> {
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        let ast::MemberProp::Computed(c) = &m.prop else { return };
        let ast::Expr::Lit(ast::Lit::Str(x)) = strip(&c.expr) else { return };
        if let Some(x) = x.value.as_str().filter(|x| self.0.contains(*x)) {
            m.prop = ast::MemberProp::Ident(ast::IdentName::new(x.into(), c.span));
        }
    }
}

fn hidden(x: &str) -> String {
    format!("%{x}")
}

/// The names that instances store, and those that are used in ways that are
/// left alone.
#[derive(Default)]
struct Stores {
    stored: HashSet<String>,
    others: HashSet<String>,
    /// Names of methods and getters, too.
    methods: HashSet<String>,
}

/// Whether reading `e` twice does nothing else.
fn plain(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::This(_) | ast::Expr::Ident(_) => true,
        ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(_), .. }) => plain(obj),
        _ => false,
    }
}

/// Whether `o.x *= v` can be `o.x = o.x * v`.
fn opens(a: &ast::AssignExpr) -> bool {
    use ast::AssignOp::{AndAssign, Assign, NullishAssign, OrAssign};
    !matches!(a.op, Assign | AndAssign | OrAssign | NullishAssign) && matches!(&a.left, ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) if plain(&m.obj))
}

/// Writes such assignments to these names so.
struct Open<'n>(&'n HashSet<String>);

impl VisitMut for Open<'_> {
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        a.visit_mut_children_with(self);
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return };
        if !opens(a) || !matches!(&m.prop, ast::MemberProp::Ident(p) if self.0.contains(&*p.sym)) {
            return;
        }
        let left = Box::new(ast::Expr::Member(m.clone()));
        let op = a.op.to_update().expect("it has one");
        *a.right = ast::Expr::Bin(ast::BinExpr { span: a.span, op, left, right: a.right.clone() });
        a.op = ast::AssignOp::Assign;
    }
}

impl Visit for Stores {
    fn visit_assign_expr(&mut self, a: &ast::AssignExpr) {
        if let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. })) = &a.left {
            let of = if a.op == ast::AssignOp::Assign || opens(a) { &mut self.stored } else { &mut self.others };
            of.insert(p.sym.to_string());
            // A prototype that gets it elsewhere.
            if matches!(strip(obj), ast::Expr::Member(m) if matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype")) {
                self.others.insert(p.sym.to_string());
            }
        }
        a.visit_children_with(self);
    }
    fn visit_update_expr(&mut self, u: &ast::UpdateExpr) {
        if let ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) = strip(&u.arg) {
            self.others.insert(p.sym.to_string());
        }
        u.visit_children_with(self);
    }
    fn visit_pat(&mut self, p: &ast::Pat) {
        if let ast::Pat::Expr(e) = p {
            if let ast::Expr::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) = strip(e) {
                self.stored.insert(p.sym.to_string());
            }
        }
        p.visit_children_with(self);
    }
    fn visit_opt_chain_expr(&mut self, o: &ast::OptChainExpr) {
        if let ast::OptChainBase::Member(ast::MemberExpr { prop: ast::MemberProp::Ident(p), .. }) = &*o.base {
            self.others.insert(p.sym.to_string());
        }
        o.visit_children_with(self);
    }
    fn visit_object_pat(&mut self, o: &ast::ObjectPat) {
        for p in &o.props {
            let x = match p {
                ast::ObjectPatProp::KeyValue(kv) => prop_name(&kv.key),
                ast::ObjectPatProp::Assign(a) => Some(a.key.id.sym.to_string()),
                ast::ObjectPatProp::Rest(_) => None,
            };
            self.others.extend(x);
        }
        o.visit_children_with(self);
    }
    // `in` does not find these in any value.
    fn visit_method_prop(&mut self, m: &ast::MethodProp) {
        self.methods.extend(prop_name(&m.key));
        m.visit_children_with(self);
    }
    fn visit_getter_prop(&mut self, g: &ast::GetterProp) {
        self.methods.extend(prop_name(&g.key));
        g.visit_children_with(self);
    }
    fn visit_class_method(&mut self, m: &ast::ClassMethod) {
        self.methods.extend(prop_name(&m.key));
        m.visit_children_with(self);
    }
}

struct Reads<'n> {
    names: &'n HashSet<String>,
    methods: &'n HashSet<String>,
}

fn has(x: &str, of: &ast::Expr, span: Span) -> ast::Expr {
    let left = Box::new(super::records::text(x, span));
    ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::In, left, right: Box::new(of.clone()) })
}

impl VisitMut for Reads<'_> {
    fn visit_mut_pat(&mut self, p: &mut ast::Pat) {
        // `[this.x] = ...` stores.
        if let ast::Pat::Expr(e) = p {
            if let ast::Expr::Member(m) = &mut **e {
                m.visit_mut_children_with(self);
                return;
            }
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        match &mut a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => m.visit_mut_children_with(self),
            to => to.visit_mut_with(self),
        }
        a.right.visit_mut_with(self);
    }
    // What is called is no literal of a prototype.
    fn visit_mut_callee(&mut self, c: &mut ast::Callee) {
        match c {
            ast::Callee::Expr(e) => match &mut **e {
                ast::Expr::Member(m) => m.visit_mut_children_with(self),
                e => e.visit_mut_with(self),
            },
            c => c.visit_mut_children_with(self),
        }
    }
    fn visit_mut_unary_expr(&mut self, u: &mut ast::UnaryExpr) {
        match &mut *u.arg {
            ast::Expr::Member(m) if u.op == ast::UnaryOp::Delete => m.visit_mut_children_with(self),
            e => e.visit_mut_with(self),
        }
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let span = e.span();
        let member = |obj: &ast::Expr, x: &str| ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(obj.clone()), prop: ast::MemberProp::Ident(ast::IdentName::new(x.into(), span)) });
        let bin = |op, left, right| ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(left), right: Box::new(right) });
        match e {
            ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) if self.names.contains(&*p.sym) => {
                // `f().x` as `((%o) => ...)(f())`
                let once = (!plain(obj)).then(|| std::mem::replace(obj, Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("%o".into(), span)))));
                let (mut own, all) = (has(&p.sym, obj, span), member(obj, &hidden(&p.sym)));
                // What has a method of that name has no value on a prototype.
                if self.methods.contains(&*p.sym) {
                    let arg = Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(has(&hidden(&p.sym), obj, span)) }));
                    own = bin(ast::BinaryOp::LogicalOr, own, ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::Bang, arg }));
                }
                // What is no object reads as before.
                let own = if matches!(&**obj, ast::Expr::This(_)) {
                    own
                } else {
                    let kind = ast::Expr::Unary(ast::UnaryExpr { span, op: ast::UnaryOp::TypeOf, arg: obj.clone() });
                    let other = bin(ast::BinaryOp::NotEqEq, kind, super::records::text("object", span));
                    let null = bin(ast::BinaryOp::EqEqEq, (**obj).clone(), ast::Expr::Lit(ast::Lit::Null(ast::Null { span })));
                    bin(ast::BinaryOp::LogicalOr, bin(ast::BinaryOp::LogicalOr, other, null), own)
                };
                let read = ast::Expr::Cond(ast::CondExpr { span, test: Box::new(own), cons: Box::new(e.clone()), alt: Box::new(all) });
                *e = match once {
                    None => ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(read) }),
                    Some(of) => {
                        let params = vec![ast::Pat::Ident(ast::Ident::new_no_ctxt("%o".into(), span).into())];
                        let f = ast::Expr::Arrow(ast::ArrowExpr { span, params, body: Box::new(ast::ArrowFunctionBody::Expr(Box::new(read))), ..Default::default() });
                        let callee = ast::Callee::Expr(Box::new(ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(f) })));
                        ast::Expr::Call(ast::CallExpr { span, callee, args: vec![ast::ExprOrSpread { spread: None, expr: of }], ..Default::default() })
                    }
                };
            }
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::In && plain(&b.right) => {
                let ast::Expr::Lit(ast::Lit::Str(x)) = &*b.left else { return };
                let Some(x) = x.value.as_str().filter(|x| self.names.contains(*x)) else { return };
                let all = has(&hidden(x), &b.right, span);
                let either = bin(ast::BinaryOp::LogicalOr, e.clone(), all);
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(either) });
            }
            _ => {}
        }
    }
}

/// `P` and `Q` in `P.prototype.constructor = Q;` where they differ.
fn other(s: &ast::Stmt) -> Option<(String, String)> {
    let ast::Stmt::Expr(e) = s else { return None };
    let ast::Expr::Assign(ast::AssignExpr { op: ast::AssignOp::Assign, left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)), right, .. }) = &*e.expr else { return None };
    if !matches!(&m.prop, ast::MemberProp::Ident(x) if &*x.sym == "constructor") {
        return None;
    }
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = strip(&m.obj) else { return None };
    match (strip(obj), strip(right)) {
        (ast::Expr::Ident(p1), ast::Expr::Ident(q)) if &*p.sym == "prototype" && p1.sym != q.sym => Some((p1.sym.to_string(), q.sym.to_string())),
        _ => None,
    }
}

/// `P.prototype.constructor = Q;` of a `P` that nothing extends: `x.constructor`
/// is `x instanceof P ? Q : x.constructor` then.
pub(super) fn constructors(files: &mut [Vec<ast::Stmt>], extended: &HashSet<String>) {
    let functions: HashSet<String> = files.iter().flatten().filter_map(|s| match s {
        ast::Stmt::Decl(ast::Decl::Fn(f)) => Some(f.ident.sym.to_string()),
        _ => None,
    }).collect();
    let mut all: Vec<(String, String)> = files.iter().flatten().filter_map(other).collect();
    all.retain(|(p, q)| !extended.contains(p) && functions.contains(p) && functions.contains(q));
    if all.is_empty() {
        return;
    }
    let mut unclear = Unclear(false);
    files.iter().for_each(|f| f.visit_with(&mut unclear));
    if unclear.0 {
        return;
    }
    for f in files.iter_mut() {
        f.retain(|s| other(s).is_none_or(|o| !all.contains(&o)));
        f.visit_mut_with(&mut Constructors(&all));
    }
}

fn is_constructor(m: &ast::MemberExpr) -> bool {
    matches!(&m.prop, ast::MemberProp::Ident(x) if &*x.sym == "constructor")
}

/// Whether a `constructor` is read in a way that `Constructors` leaves alone.
struct Unclear(bool);

impl Visit for Unclear {
    fn visit_member_expr(&mut self, m: &ast::MemberExpr) {
        self.0 |= is_constructor(m) && !plain(&m.obj);
        m.visit_children_with(self);
    }
    fn visit_object_pat(&mut self, o: &ast::ObjectPat) {
        self.0 |= o.props.iter().any(|p| match p {
            ast::ObjectPatProp::KeyValue(kv) => prop_name(&kv.key).as_deref() == Some("constructor"),
            ast::ObjectPatProp::Assign(a) => &*a.key.id.sym == "constructor",
            ast::ObjectPatProp::Rest(_) => false,
        });
        o.visit_children_with(self);
    }
}

struct Constructors<'n>(&'n [(String, String)]);

impl Constructors<'_> {
    /// `e`, which uses `x.constructor`, or for an instance of a `P` what
    /// `other` makes of its `Q`.
    fn pick(&self, x: &ast::Expr, e: ast::Expr, other: impl Fn(ast::Expr) -> ast::Expr) -> ast::Expr {
        let span = e.span();
        let ident = |n: &str| ast::Expr::Ident(ast::Ident::new_no_ctxt(n.into(), span));
        let picked = self.0.iter().fold(e, |e, (p, q)| {
            let test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::InstanceOf, left: Box::new(x.clone()), right: Box::new(ident(p)) });
            ast::Expr::Cond(ast::CondExpr { span, test: Box::new(test), cons: Box::new(other(ident(q))), alt: Box::new(e) })
        });
        ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(picked) })
    }
}

impl VisitMut for Constructors<'_> {
    fn visit_mut_pat(&mut self, p: &mut ast::Pat) {
        // `[this.x] = ...` stores.
        if let ast::Pat::Expr(e) = p {
            if let ast::Expr::Member(m) = &mut **e {
                m.visit_mut_children_with(self);
                return;
            }
        }
        p.visit_mut_children_with(self);
    }
    fn visit_mut_assign_expr(&mut self, a: &mut ast::AssignExpr) {
        match &mut a.left {
            ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) => m.visit_mut_children_with(self),
            to => to.visit_mut_with(self),
        }
        a.right.visit_mut_with(self);
    }
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        if let ast::Expr::New(n) = e {
            if let ast::Expr::Member(m) = strip(&n.callee).clone() {
                if is_constructor(&m) {
                    n.args.visit_mut_with(self);
                    let of = n.clone();
                    *e = self.pick(&m.obj, e.clone(), |q| ast::Expr::New(ast::NewExpr { callee: Box::new(q), ..of.clone() }));
                    return;
                }
            }
        }
        e.visit_mut_children_with(self);
        if let ast::Expr::Member(m) = e {
            // That of a prototype is `P` itself.
            let of_class = matches!(strip(&m.obj), ast::Expr::Member(p) if matches!(&p.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype"));
            if is_constructor(m) && !of_class {
                let x = (*m.obj).clone();
                *e = self.pick(&x, e.clone(), |q| q);
            }
        }
    }
}
