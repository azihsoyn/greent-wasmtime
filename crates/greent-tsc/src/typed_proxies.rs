//! `new Proxy(target, handler)` in TypeScript. What is read of the type of the
//! target is known, so the proxy is an object with a getter and a setter for
//! each member, which call the handler's `get` and `set`. That of a function
//! is a function that calls its `apply`.

use swc_common::{BytePos, Span};
use swc_ecma_ast as ast;
use swc_ecma_parser::{Parser, StringInput, Syntax, TsSyntax};
use swc_ecma_visit::{VisitMut, VisitMutWith};

use super::records::{arg, ident};
use super::{Compiler, Func, R, Ty};

/// Puts all of it at one place of the source.
struct At(Span);

impl VisitMut for At {
    fn visit_mut_span(&mut self, s: &mut Span) {
        *s = self.0;
    }
}

fn parsed(text: &str, span: Span) -> ast::Expr {
    let input = StringInput::new(text, BytePos(1), BytePos(1 + text.len() as u32));
    let mut e = Parser::new(Syntax::Typescript(TsSyntax::default()), input, None).parse_expr().expect("it is written here");
    e.visit_mut_with(&mut At(span));
    *e
}

fn call(f: &str, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(ident(f, span))), args: args.into_iter().map(arg).collect(), ..Default::default() })
}

/// The functions of `Reflect` that handlers use, and whether there is a proxy.
#[derive(Default)]
pub(super) struct Typed {
    pub(super) any: bool,
}

impl VisitMut for Typed {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::New(n) = e {
            self.any |= matches!(&*n.callee, ast::Expr::Ident(i) if &*i.sym == "Proxy");
        }
        let ast::Expr::Call(c) = e else { return };
        let ast::Callee::Expr(f) = &c.callee else { return };
        let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = &**f else { return };
        // `Object.create(x)` of an object, which only throws yet: packages have
        // it where they seldom come. The one of `null` or a prototype works.
        if let (ast::Expr::Ident(o), "create", [ast::ExprOrSpread { spread: None, expr }]) = (&**obj, &*p.sym, &c.args[..]) {
            let known = match super::strip(expr) {
                ast::Expr::Lit(_) | ast::Expr::Call(_) => true,
                ast::Expr::Member(m) => matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == "prototype"),
                _ => false,
            };
            if &*o.sym == "Object" && !known {
                *e = call("__createOf", vec![(**expr).clone()], c.span);
                return;
            }
        }
        if !matches!(&**obj, ast::Expr::Ident(o) if &*o.sym == "Reflect") || c.args.iter().any(|a| a.spread.is_some()) {
            return;
        }
        let (name, n) = match (&*p.sym, c.args.len()) {
            // Without the object that a getter or a setter has as `this`.
            ("get", 2 | 3) => {
                let (span, obj, key) = (c.span, c.args[0].expr.clone(), c.args[1].expr.clone());
                let read = ast::MemberExpr { span, obj, prop: ast::MemberProp::Computed(ast::ComputedPropName { span, expr: key }) };
                let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
                let read = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(ast::Expr::Member(read)), type_ann: Box::new(any) });
                *e = ast::Expr::Paren(ast::ParenExpr { span, expr: Box::new(read) });
                return;
            }
            ("set", 3 | 4) => ("__reflectSet", 3),
            ("deleteProperty", 2) => ("__reflectDelete", 2),
            _ => return,
        };
        *e = call(name, c.args.iter().take(n).map(|a| (*a.expr).clone()).collect(), c.span);
    }
}

impl Compiler<'_> {
    pub(super) fn typed_proxy(&mut self, func: &mut Func, n: &ast::NewExpr, hint: Option<Ty>) -> R<Ty> {
        let Some([target, handler]) = n.args.as_deref() else { return self.err(n.span, "`new Proxy` takes a target and a handler") };
        let empty = matches!(super::strip(&target.expr), ast::Expr::Object(o) if o.props.is_empty());
        let ty = match (n.type_args.as_ref().and_then(|t| t.params.first()), hint) {
            (Some(t), _) => self.ty(t)?,
            (None, Some(h)) if empty && matches!(&*target.expr, ast::Expr::Object(_)) && !self.is_unknown(h) => h,
            _ => self.type_aside(func, &target.expr)?,
        };
        let body = match ty {
            Ty::Fn(f) => {
                let sig = self.sig_of(f);
                let names: Vec<String> = (0..sig.params.len()).map(|i| format!("__px_{i}")).collect();
                let rest = |i: usize| if sig.rest && i + 1 == names.len() { "..." } else { "" };
                let all = names.iter().enumerate().map(|(i, x)| format!("{}{x}", rest(i))).collect::<Vec<_>>().join(", ");
                let (run, own) = (format!("__px_h.apply!(__px_t, undefined, [{all}])"), format!("__px_t({all})"));
                if sig.ret == Ty::Void {
                    format!("({all}) => {{ if (__px_h.apply) {run}; else {own}; }}")
                } else {
                    format!("({all}) => __px_h.apply ? {run} as ReturnType<__PxT> : {own}")
                }
            }
            Ty::Obj(c) if self.classes[c].object.is_some() && !self.is_tuple(c) && self.record_value(ty).is_none() => {
                let mut names: Vec<String> = Vec::new();
                for m in self.members_of(c, n.span)? {
                    let name = m.name.strip_prefix("get.").or_else(|| m.name.strip_prefix("set.")).unwrap_or(&m.name).to_string();
                    if name.starts_with(['%', '#', '@']) || names.contains(&name) {
                        continue;
                    }
                    names.push(name);
                }
                if names.is_empty() {
                    return self.err(n.span, "a Proxy whose type has no members is not supported yet");
                }
                let one = |x: &String| {
                    let k = format!("{x:?}");
                    // As `desugar.rs` writes getters and setters.
                    let (get, set) = (format!("{:?}", format!("get.{x}")), format!("{:?}", format!("set.{x}")));
                    format!(
                        "{get}(): __PxT[{k}] {{ return __px_h.get ? __px_h.get!(__px_t, {k}, __px_own[0]) as __PxT[{k}] : __px_t[{k}]; }}, \
                         {set}(v: __PxT[{k}]): void {{ if (!__px_h.set) __px_t[{k}] = v; else if (!__px_h.set!(__px_t, {k}, v, __px_own[0])) __proxyRefused({k}); }}"
                    )
                };
                format!("{{ {} }}", names.iter().map(one).collect::<Vec<_>>().join(", "))
            }
            Ty::Obj(c) if self.classes[c].generic.as_ref().is_some_and(|g| g.0 == "__Record") => "new __ProxiedRecord<__PxT[string]>(__px_t, __px_h)".into(),
            _ => return self.err(n.span, format!("a Proxy of {} is not supported yet", self.tn(ty))),
        };
        let record = self.record_value(ty).is_some();
        let other = match ty {
            _ if record => "__px_h.apply",
            Ty::Fn(_) => "__px_h.get || __px_h.set || __px_h.has || __px_h.deleteProperty || __px_h.ownKeys",
            _ => "__px_h.apply || __px_h.has || __px_h.deleteProperty || __px_h.ownKeys",
        };
        let text = format!(
            "(__px_t: __PxT, __px_h: ProxyHandler<__PxT>): __PxT => {{ \
             if ({other} || __px_h.construct || __px_h.defineProperty || __px_h.getOwnPropertyDescriptor || __px_h.getPrototypeOf) __proxyTraps(); \
             const __px_own: __PxT[] = [__px_t]; const __px_p: __PxT = {body}; __px_own[0] = __px_p; __proxied(__px_p, __px_t); return __px_p; }}"
        );
        let make = Box::new(ast::Expr::Paren(ast::ParenExpr { span: n.span, expr: Box::new(parsed(&text, n.span)) }));
        let made = ast::CallExpr { span: n.span, callee: ast::Callee::Expr(make), args: vec![target.clone(), handler.clone()], ..Default::default() };
        let mut env = self.env();
        env.insert("__PxT".into(), ty);
        self.type_env.borrow_mut().push(env);
        let made = self.expr_hint(func, &ast::Expr::Call(made), Some(ty));
        self.type_env.borrow_mut().pop();
        made
    }
}
