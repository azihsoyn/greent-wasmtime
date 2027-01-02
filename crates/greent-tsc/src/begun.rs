//! `const u = {} as User; u.id = 1;`: an object whose fields come after it. A
//! field that is not there yet keeps its type. A number is the NaN that stands
//! for `undefined` (`opt.rs`), a boolean is 2, one of several types is `undefined`, and anything else is
//! `null`. Only
//! the types that a program begins like that pay for the tests
//! (`Spec::begun`).
use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::objects::{prop_name, Object};
use super::{desugar::uncast, Compiler, Func, Ty, R};

/// The `undefined` that a field was given.
pub(super) const GIVEN: &str = "(global $given (ref $Und) (struct.new $Und))\n";
pub(super) const GIVEN_FUNC: &str = "(func $given (param $v eqref) (result eqref) (if (result eqref) (ref.test (ref $Und) (local.get $v)) (then (global.get $given)) (else (local.get $v))))\n";

/// Whether `code` ends with a value that is not `undefined`.
fn surely_there(code: &str) -> bool {
    let last = code.trim_end().rsplit('\n').next().unwrap_or("").trim();
    matches!(last, "struct.new $Num" | "ref.i31" | "ref.null none") || last.starts_with("call $lit") || last.starts_with("struct.new $C_")
}

const BOOL: &str = "(func $begun_bool (param $v i32) (result eqref) (if (result eqref) (i32.eq (local.get $v) (i32.const 2)) (then (global.get $undef)) (else (ref.i31 (local.get $v)))))\n";
const REF: &str = "(func $begun_ref (param $v eqref) (result eqref) (if (result eqref) (ref.is_null (local.get $v)) (then (global.get $undef)) (else (local.get $v))))\n";

pub(super) fn add(out: &mut String) {
    for (name, code) in [("call $begun_bool", BOOL), ("call $begun_ref", REF)] {
        if out.contains(name) {
            out.push_str(code);
        }
    }
}

/// `<User>{}` as `{} as User`.
pub(super) struct Casts;

impl VisitMut for Casts {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        if let ast::Expr::TsTypeAssertion(a) = e {
            *e = ast::Expr::TsAs(ast::TsAsExpr { span: a.span, expr: a.expr.clone(), type_ann: a.type_ann.clone() });
        }
    }
}

/// The names of the properties that can be `null` by their types: there, `null`
/// says nothing of whether the property is there.
#[derive(Default)]
struct Nulls {
    names: HashSet<String>,
    /// The aliases of such types.
    aliases: HashSet<String>,
}

impl Nulls {
    fn can_be(&self, t: &ast::TsType) -> bool {
        match t {
            ast::TsType::TsKeywordType(k) => k.kind == ast::TsKeywordTypeKind::TsNullKeyword,
            ast::TsType::TsParenthesizedType(p) => self.can_be(&p.type_ann),
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => u.types.iter().any(|t| self.can_be(t)),
            ast::TsType::TsTypeRef(r) => matches!(&r.type_name, ast::TsEntityName::Ident(i) if self.aliases.contains(&*i.sym)),
            _ => false,
        }
    }
}

impl Visit for Nulls {
    fn visit_ts_type_alias_decl(&mut self, a: &ast::TsTypeAliasDecl) {
        if self.can_be(&a.type_ann) {
            self.aliases.insert(a.id.sym.to_string());
        }
        a.visit_children_with(self);
    }

    fn visit_ts_property_signature(&mut self, p: &ast::TsPropertySignature) {
        if p.type_ann.as_ref().is_some_and(|t| self.can_be(&t.type_ann)) {
            let name = match &*p.key {
                ast::Expr::Ident(i) => Some(i.sym.to_string()),
                ast::Expr::Lit(ast::Lit::Str(s)) => prop_name(&ast::PropName::Str(s.clone())),
                _ => None,
            };
            self.names.extend(name);
        }
        p.visit_children_with(self);
    }
}

pub(super) fn nulls(module: &ast::Module) -> HashSet<String> {
    let mut found = Nulls::default();
    // The second time all of the aliases are known.
    module.visit_with(&mut found);
    module.visit_with(&mut found);
    found.names
}

impl Compiler<'_> {
    /// Whether `got` is what a field of type `want`, which can be `null`, has
    /// when some object began without it (`declare_object_fields`). TypeScript
    /// has seen that the program does not take an `undefined` of its own here.
    pub(super) fn is_begun_null(&self, want: Ty, got: Ty) -> bool {
        let (Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_), Ty::Union(u), false) = (want, got, self.in_javascript) else { return false };
        let all = self.members(u);
        !self.spec.begun.is_empty() && all.len() == 3 && all.contains(&want) && all.contains(&Ty::Null) && all.contains(&Ty::Undef)
    }

    /// Whether field `name` of some object of type `c` may not be there yet.
    pub(super) fn begun(&self, c: usize, name: &str) -> bool {
        if self.spec.begun.is_empty() && self.begun.borrow().is_empty() {
            return false;
        }
        let key = (self.classes[c].name.clone(), name.to_string());
        self.spec.begun.contains(&key) || self.begun.borrow().contains(&key)
    }

    /// Whether some object of type `c` lacks field `name`, of type `ty`.
    pub(super) fn can_lack(&self, c: usize, name: &str, ty: Ty) -> bool {
        // `delete` works on the optional fields of a class of `node/` that says so.
        if self.classes[c].methods.contains_key("__lacks") && self.takes_undefined(ty) {
            return true;
        }
        self.classes[c].object.is_some() && (self.takes_undefined(ty) && !self.always_there(c, name) || self.begun(c, name))
    }

    /// Whether `e as T` begins an object.
    pub(super) fn begins(&self, func: &Func, e: &ast::Expr, want: Ty) -> bool {
        !self.in_javascript && !func.name.starts_with("__") && matches!(uncast(e), ast::Expr::Object(_)) && matches!(want, Ty::Obj(c) if self.classes[c].object.is_some())
    }

    /// `(atom as unknown as Atom).set = f`, where the type of `atom` has no
    /// `set`: that type gets the field, as one that comes later, and the store
    /// is `atom.set = f`.
    pub(super) fn added_through(&mut self, func: &mut Func, a: &ast::AssignExpr) -> R<Option<ast::AssignExpr>> {
        if self.in_javascript || func.name.starts_with("__") || a.op != ast::AssignOp::Assign {
            return Ok(None);
        }
        let ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(m)) = &a.left else { return Ok(None) };
        let (ast::Expr::TsAs(cast), ast::MemberProp::Ident(p)) = (super::strip(&m.obj), &m.prop) else { return Ok(None) };
        let inner = uncast(&cast.expr);
        let own = |this: &Self, t: Ty| match t {
            Ty::Obj(c) if this.classes[c].object.is_some() && !this.is_tuple(c) && this.record_value(t).is_none() => Some(c),
            _ => None,
        };
        let (Ok(from), Ok(to)) = (self.type_aside(func, inner), self.ty(&cast.type_ann)) else { return Ok(None) };
        let (Some(c), Some(w)) = (own(self, from), own(self, to)) else { return Ok(None) };
        let Some((_, ty)) = self.field(w, &p.sym).filter(|_| c != w) else { return Ok(None) };
        let direct = |a: &ast::AssignExpr| {
            let left = ast::MemberExpr { obj: Box::new(inner.clone()), ..m.clone() };
            ast::AssignExpr { left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(left)), ..a.clone() }
        };
        if self.field(c, &p.sym).is_some() {
            return Ok(self.begun(c, &p.sym).then(|| direct(a)));
        }
        self.add_field(c, &p.sym, ty);
        self.err(m.span, format!("`{}` has no field `{}`", self.classes[c].shown, p.sym))
    }

    /// Gives object type `c` a field that comes later, in the next compile.
    fn add_field(&mut self, c: usize, name: &str, ty: Ty) {
        let class = self.classes[c].name.clone();
        let key = self.ty_key(if ty == Ty::Int { Ty::Num } else { ty });
        self.spec.more_fields.entry(class.clone()).or_default().insert(name.to_string(), key);
        self.spec.begun.insert((class, name.to_string()));
    }

    /// `Object.assign(o, x)` where `x` has a field `name` that the type `c` of
    /// `o` does not have: `o` has it from then on.
    pub(super) fn add_assigned(&mut self, func: &Func, c: usize, name: &str, ty: Ty) {
        let own = self.classes[c].object.is_some() && !self.is_tuple(c);
        if own && !self.in_javascript && !func.name.starts_with("__") && !name.contains(['#', '%', '.', '@']) && !ty.nullish() {
            self.add_field(c, name, ty);
        }
    }

    /// Whether `a` and `b` are object types with fields of the same names.
    pub(super) fn twins(&self, a: usize, b: usize) -> bool {
        let (x, y) = (self.named(a), self.named(b));
        self.classes[a].object.is_some() && self.classes[b].object.is_some() && x.clone().count() == y.clone().count() && x.clone().all(|f| y.clone().any(|g| g.0 == f.0))
    }

    /// The type that a literal for a `t` is made as (`Spec::made_as`).
    pub(super) fn made_for(&self, func: &Func, t: Ty) -> Option<Ty> {
        let Ty::Obj(c) = t else { return None };
        if self.in_javascript || self.spec.made_as.is_empty() || func.name.starts_with("__") {
            return None;
        }
        self.spec.made_as.get(&self.classes[c].name)?.as_ref().map(|k| self.key_ty(k))
    }

    /// The code for a field that is not there yet; false if there is none.
    pub(super) fn begin_field(&mut self, func: &mut Func, id: usize, idx: usize) -> bool {
        let (name, ty) = self.classes[id].fields[idx - 1].clone();
        if self.classes[id].object.is_none() || self.is_tuple(id) || name.starts_with(['%', '#']) || name.starts_with("get.") || name.starts_with("set.") {
            return false;
        }
        match ty {
            Ty::Int => {
                self.demote_field(id, idx);
                func.emit("i32.const 0");
            }
            Ty::Num => func.emit(super::opt::UNDEFINED),
            Ty::Bool => func.emit("i32.const 2"),
            Ty::Str => {
                self.lose_strings(func);
                func.emit("ref.null none");
            }
            // One that can be `null` gets a type that has both
            // (`declare_object_fields`).
            Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) => func.emit("ref.null none"),
            Ty::Union(_) => func.emit("global.get $undef"),
            _ => return false,
        }
        self.begun.borrow_mut().insert((self.classes[id].name.clone(), name));
        debug_assert!(matches!(self.classes[id].object, Some(Object::Shape(_) | Object::Decl(_))));
        true
    }

    /// Notes that `u.name = v` can add the field to an object of type `c`: it is
    /// shown after those that were stored before.
    pub(super) fn stored_later(&mut self, func: &Func, c: usize, name: &str) {
        if self.in_javascript || func.name.starts_with("__") || !self.begun(c, name) {
            return;
        }
        let order = self.spec.orders.entry(self.classes[c].name.clone()).or_default();
        if !order.iter().any(|o| o == name) {
            order.push(name.to_string());
        }
    }

    /// Marks the value on the stack, for field `idx` of a `c`: an `undefined`
    /// that the program gives to a field that need not be there is `$given`.
    /// `$undef` means there that the object has no such field. Everything
    /// else takes both as `undefined`, as they are of one type.
    pub(super) fn give_field(&self, func: &mut Func, c: usize, idx: usize) {
        if self.marks(func, c, idx) && !surely_there(&func.code) {
            func.emit("call $given");
        }
    }

    /// Whether `undefined` in field `idx` of a `c` needs the mark.
    fn marks(&self, func: &Func, c: usize, idx: usize) -> bool {
        let (name, ty) = &self.classes[c].fields[idx - 1];
        !self.in_javascript && !self.moving && !func.name.starts_with("__") && matches!(ty, Ty::Union(_)) && self.can_lack(c, name, *ty)
    }

    /// Turns such a field into any value: `undefined` if it is not there.
    pub(super) fn begun_code(ty: Ty) -> &'static str {
        match ty {
            Ty::Num | Ty::Opt => "call $opt_box\n",
            Ty::Bool => "call $begun_bool\n",
            Ty::Str | Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) => "call $begun_ref\n",
            t => super::unions::to_union_code(t),
        }
    }

    /// The same for field `name` of `c`, if it is one of these.
    pub(super) fn field_as_any(&self, c: usize, name: &str, ty: Ty) -> &'static str {
        if self.begun(c, name) { Self::begun_code(ty) } else { super::unions::to_union_code(ty) }
    }
}
