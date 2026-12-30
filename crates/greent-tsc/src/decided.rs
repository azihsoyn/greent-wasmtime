//! Tests that a type decides: in `f<number>` of
//! `function f<T>(x: T) { return typeof x === "string" ? x.length : 0; }`,
//! `x` is never a string. What only runs otherwise is not compiled, as `x`
//! would not have the type there that it needs.

use swc_ecma_ast as ast;

use super::objects::Object;
use super::{strip, Compiler, Func, Ty};

/// Whether `e` only compares variables and literals.
pub(super) fn quiet(e: &ast::Expr) -> bool {
    match strip(e) {
        ast::Expr::Ident(_) | ast::Expr::Lit(_) => true,
        ast::Expr::Unary(u) => matches!(u.op, ast::UnaryOp::Bang | ast::UnaryOp::TypeOf) && quiet(&u.arg),
        ast::Expr::Bin(b) => {
            use ast::BinaryOp as B;
            matches!(b.op, B::EqEqEq | B::NotEqEq | B::EqEq | B::NotEq | B::LogicalAnd | B::LogicalOr | B::InstanceOf | B::Lt | B::LtEq | B::Gt | B::GtEq) && quiet(&b.left) && quiet(&b.right)
        }
        _ => false,
    }
}

impl Compiler<'_> {
    /// What `test` always gives, if the types of its variables say so.
    pub(super) fn decided(&mut self, func: &mut Func, test: &ast::Expr) -> Option<bool> {
        use ast::BinaryOp as B;
        if self.in_javascript || func.name.starts_with("__") {
            return None;
        }
        match strip(test) {
            ast::Expr::Unary(u) if u.op == ast::UnaryOp::Bang => self.decided(func, &u.arg).map(|b| !b),
            ast::Expr::Bin(b) if matches!(b.op, B::LogicalAnd | B::LogicalOr) => {
                // `true || y` and `false && y`; the right side of the others.
                let ends = b.op == B::LogicalOr;
                match self.decided(func, &b.left) {
                    Some(l) if l == ends => Some(ends),
                    Some(_) => self.decided(func, &b.right),
                    // `x !== null && typeof x === "object"`
                    None => self.decided(func, &b.right).filter(|r| *r == ends && quiet(&b.left)),
                }
            }
            // `o.short` where this `T extends { short?: string }` has none.
            ast::Expr::Member(m) => self.lacks(func, m).then_some(false),
            ast::Expr::Bin(b) if matches!(b.op, B::EqEqEq | B::NotEqEq) && matches!(strip(&b.right), ast::Expr::Ident(i) if i.sym == *"undefined") && matches!(strip(&b.left), ast::Expr::Member(_)) => {
                let ast::Expr::Member(m) = strip(&b.left) else { unreachable!("looked at above") };
                self.lacks(func, m).then_some(b.op == B::EqEqEq)
            }
            // `k === "a"` where `k` is known to be one string (`keyed_body`).
            ast::Expr::Bin(b) if matches!(b.op, B::EqEqEq | B::NotEqEq) && matches!((&*b.left, &*b.right), (ast::Expr::Lit(ast::Lit::Str(_)), ast::Expr::Lit(ast::Lit::Str(_)))) => {
                let (ast::Expr::Lit(ast::Lit::Str(l)), ast::Expr::Lit(ast::Lit::Str(r))) = (&*b.left, &*b.right) else { unreachable!("just checked") };
                Some((l.value == r.value) == (b.op == B::EqEqEq))
            }
            ast::Expr::Bin(b) if b.op == B::InstanceOf => {
                let ast::Expr::Ident(name) = &*b.right else { return None };
                let never = match self.type_of_path(func, &b.left)? {
                    Ty::Int | Ty::Num | Ty::Str | Ty::Bool => true,
                    Ty::Arr(_) => name.sym != *"Object" && !name.sym.ends_with("Array") && !name.sym.ends_with("Buffer"),
                    Ty::Fn(_) => name.sym != *"Object" && name.sym != *"Function",
                    // Two classes of which neither extends the other.
                    Ty::Obj(c) if self.classes[c].object.is_none() => {
                        let of = self.classes_named(&name.sym)?;
                        of.iter().all(|t| matches!(t, Ty::Obj(o) if self.classes[*o].object.is_none() && !self.subclass(*o, c) && !self.subclass(c, *o)))
                    }
                    // An object type that no such class has the members of.
                    Ty::Obj(c) => match &self.classes[c].object {
                        Some(Object::Shape(m)) => {
                            let of = self.classes_named(&name.sym)?;
                            of.iter().all(|t| matches!(t, Ty::Obj(o) if m.iter().any(|m| self.field(*o, &m.name).is_none() && !self.classes[*o].methods.contains_key(&m.name))))
                        }
                        _ => false,
                    },
                    _ => false,
                };
                never.then_some(false)
            }
            ast::Expr::Bin(b) => {
                let (x, name, negate) = super::unions::typeof_test(b)?;
                if !matches!(&*name, "string" | "number" | "boolean" | "object" | "function" | "bigint" | "symbol") {
                    return None;
                }
                let is = match self.type_of_path(func, x)? {
                    // A `bigint | null` has the same type here.
                    t if self.is_bigint(t) || self.is_symbol(t) || matches!(t, Ty::Fn(_)) => {
                        let is = name == self.type_name(t);
                        let sure = || matches!(strip(x), ast::Expr::Ident(i) if self.var_key(func, &i.sym).is_some_and(|(k, _)| func.never_null.contains(&k)));
                        if (is || name == "object") && !sure() {
                            return None;
                        }
                        is
                    }
                    // `number | null` is never a string.
                    Ty::Opt if !matches!(&*name, "number") => false,
                    Ty::Union(u) if name == "string" => {
                        let other = |t: &Ty| matches!(t, Ty::Int | Ty::Num | Ty::Opt | Ty::Bool | Ty::Null | Ty::Undef | Ty::Fn(_) | Ty::Arr(_));
                        if self.is_unknown(Ty::Union(u)) || !self.members(u).iter().all(other) {
                            return None;
                        }
                        false
                    }
                    Ty::Int | Ty::Num => name == "number",
                    Ty::Str => name == "string",
                    Ty::Bool => name == "boolean",
                    Ty::Arr(_) => name == "object",
                    // A symbol, a bigint or a function with properties is one too.
                    Ty::Obj(_) if matches!(&*name, "string" | "number" | "boolean") => false,
                    Ty::Obj(c) if name == "function" => match &self.classes[c].object {
                        None => false,
                        Some(Object::Shape(m)) if !m.iter().any(|m| m.name == super::objects::CALL) => false,
                        _ => return None,
                    },
                    _ => return None,
                };
                Some(is != negate)
            }
            ast::Expr::Call(c) if super::is_member(&c.callee, "Array", "isArray") => {
                let [ast::ExprOrSpread { spread: None, expr }] = &c.args[..] else { return None };
                match self.type_of_path(func, expr)? {
                    Ty::Int | Ty::Num | Ty::Str | Ty::Bool | Ty::Fn(_) => Some(false),
                    Ty::Arr(k) => Some(k >= super::typed::STORES.len()),
                    Ty::Obj(c) => match &self.classes[c].object {
                        Some(Object::Shape(_)) => Some(self.is_tuple(c)),
                        Some(_) => None,
                        None => {
                            let mut up = std::iter::successors(Some(c), |c| self.classes[*c].parent);
                            (!up.any(|c| self.classes[c].name.contains("Array"))).then_some(false)
                        }
                    },
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Whether the type of `x` in `x.a` has no `a`.
    fn lacks(&mut self, func: &mut Func, m: &ast::MemberExpr) -> bool {
        let Some(name) = super::objects::field_name(&m.prop) else { return false };
        let Some(Ty::Obj(c)) = self.type_of_path(func, &m.obj) else { return false };
        matches!(self.classes[c].object, Some(Object::Shape(_))) && !self.is_tuple(c) && self.field(c, &name).is_none() && matches!(self.type_aside(func, &ast::Expr::Member(m.clone())), Ok(Ty::Undef))
    }

    /// The type of `x` or `x.a`, which nothing happens in reading. `None` if
    /// it can be missing, though its type does not say so.
    /// Notes that variable `name` is a function and never `null`, if its type or
    /// first value shows that.
    pub(super) fn note_never_null(&self, func: &mut Func, name: &str, ann: Option<&ast::TsType>, init: Option<&ast::Expr>) {
        let function = match (ann.map(super::strip_ts), init.map(strip)) {
            (Some(ast::TsType::TsFnOrConstructorType(_)), _) | (None, Some(ast::Expr::Arrow(_) | ast::Expr::Fn(_))) => true,
            (Some(ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. })), _) => {
                self.aliases.get(&*i.sym).is_some_and(|a| matches!(super::strip_ts(&a.type_ann), ast::TsType::TsFnOrConstructorType(_)))
            }
            _ => false,
        };
        if let (true, Some((key, _))) = (function, self.var_key(func, name)) {
            func.never_null.insert(key);
        }
    }

    fn type_of_path(&mut self, func: &mut Func, x: &ast::Expr) -> Option<Ty> {
        match strip(x) {
            ast::Expr::Ident(i) if func.perhaps.contains(&*i.sym) => None,
            ast::Expr::Ident(i) => self.var_key(func, &i.sym).and_then(|_| self.type_aside(func, x).ok()),
            ast::Expr::Member(m) if self.member_path(func, m).is_some() => self.type_aside(func, x).ok(),
            _ => None,
        }
    }
}

/// Whether parameter `p` of `f` is a `T`, where `T extends number | bigint` or
/// the like: names of types that have no `null`.
pub(super) fn never_null(f: &ast::Function, p: &ast::Pat) -> bool {
    use ast::TsKeywordTypeKind as K;
    let ast::Pat::Ident(ast::BindingIdent { id, type_ann: Some(t) }) = p else { return false };
    let ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(name), type_params: None, .. }) = &*t.type_ann else { return false };
    let of = f.type_params.iter().flat_map(|t| &t.params).find(|t| t.name.sym == name.sym).and_then(|t| t.constraint.as_deref());
    let plain = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsKeywordType(k) if matches!(k.kind, K::TsNumberKeyword | K::TsStringKeyword | K::TsBooleanKeyword | K::TsBigIntKeyword | K::TsSymbolKeyword))
        // What `bigint` has become by now.
        || matches!(super::strip_ts(t), ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. }) if matches!(&*i.sym, "__BigInt" | "__Symbol"));
    !id.optional && match of.map(super::strip_ts) {
        Some(ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u))) => u.types.iter().all(|t| plain(t)),
        Some(t) => plain(t),
        None => false,
    }
}
