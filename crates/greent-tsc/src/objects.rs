//! Object types: interfaces, `type P = { ... }`, `{ x: number }` and object
//! literals. Each is a class without methods of its own: a struct with a
//! class index and its fields, where a method is a field holding a closure.
//!
//! A literal becomes an instance of the type expected where it stands, so
//! most values of an interface type are that interface's own struct, and its
//! fields are read directly. When a value of another class goes where the
//! interface is expected (`Spec::flows`), the interface is open: its values
//! are of the root struct `$O`, and its fields and methods are reached
//! through functions that look at the class index. As in TypeScript, two
//! types match by their fields and methods, whatever their names.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};


use super::records::ident;
use super::{strip, unions, Class, Compiler, Func, Kind, Ty, TyKey, R};

/// Between the fields in a shape's name, and before each literal of a field.
const FIELD: char = '\u{1}';
const LITERAL: char = '\u{2}';
/// The type that a spread is taken as (`wide_spread`).
pub(super) const KIND: &str = "%kind";

/// Whether this is the name of one of the types of a union.
pub(super) fn is_kind_name(t: &ast::TsType) -> bool {
    matches!(t, ast::TsType::TsTypeRef(r) if matches!(&r.type_name, ast::TsEntityName::Ident(i) if i.sym.starts_with(KIND)))
}
/// Among the literals of a tuple's element: it can be left out. Those of
/// types start with `s`, `n` or `b`.
pub(super) const LEFT_OUT: &str = "?";

/// How the name of the shape of `{ 0: string; 1: string }` begins, which is no
/// tuple.
pub(super) const NUMBERED: &str = "{#";

/// What declares an object type.
#[derive(Clone)]
pub(super) enum Object<'a> {
    Decl(ObjectDecl<'a>),
    /// A type without a name, known by its fields.
    Shape(Vec<Member>),
}

#[derive(Clone, Copy)]
pub(super) struct ObjectDecl<'a> {
    pub(super) type_params: &'a Option<Box<ast::TsTypeParamDecl>>,
    pub(super) extends: &'a [ast::TsExprWithTypeArgs],
    pub(super) members: &'a [ast::TsTypeElement],
}

#[derive(Clone)]
pub(super) struct Member {
    pub(super) name: String,
    pub(super) ty: Ty,
    /// The only values it can have, if its type is made of literals.
    pub(super) literals: Vec<String>,
    /// The only strings it can have, if it can have other values too:
    /// `number | "auto"`.
    pub(super) strings: Vec<String>,
    /// Whether each object has it, though perhaps as `undefined`.
    pub(super) given: bool,
}

/// The field with the function itself in the type of a function that has fields.
pub(super) const CALL: &str = "%call";

/// A function that an open type needs: to read or write a field, to call a
/// method (fields by their position), or to tell its values from others.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Access {
    Get(usize, usize),
    Set(usize, usize),
    Call(usize, usize),
    Is(usize),
}

/// A literal, as `Member::literals` holds it.
pub(super) fn literal_text(e: &ast::Expr) -> Option<String> {
    match strip(e) {
        ast::Expr::Lit(ast::Lit::Str(s)) => Some(format!("s{}", s.value.to_string_lossy())),
        ast::Expr::Lit(ast::Lit::Num(n)) => Some(format!("n{}", n.value)),
        ast::Expr::Lit(ast::Lit::Bool(b)) => Some(format!("b{}", b.value)),
        _ => None,
    }
}

/// `[name: string, ...args: string[]]` as `[name: string, ...string[]]`: the
/// parser keeps the dots with the label. Also `[...any[], Callback]` as
/// `any[]`, and constructors without the signatures of their overloads.
///
/// The signatures of overloads keep `[...A, Callback]`, which then takes no
/// call: the next one is for calls without a `Callback`. So does a function
/// with an `A` of its own: the arguments tell it.
#[derive(Default)]
pub(super) struct LabeledRests {
    signature: bool,
    own: Vec<String>,
}

impl LabeledRests {
    /// Visits `n`, which has the type parameters `of`.
    fn within<N: swc_ecma_visit::VisitMutWith<Self>>(&mut self, of: &Option<Box<ast::TsTypeParamDecl>>, n: &mut N) {
        let before = self.own.len();
        self.own.extend(of.iter().flat_map(|d| &d.params).filter(|p| p.constraint.is_some()).map(|p| p.name.sym.to_string()));
        n.visit_mut_children_with(self);
        self.own.truncate(before);
    }
}

impl swc_ecma_visit::VisitMut for LabeledRests {
    fn visit_mut_function(&mut self, f: &mut ast::Function) {
        let before = std::mem::replace(&mut self.signature, f.body.is_none());
        self.within(&f.type_params.clone(), f);
        self.signature = before;
    }
    fn visit_mut_ts_call_signature_decl(&mut self, f: &mut ast::TsCallSignatureDecl) {
        self.within(&f.type_params.clone(), f);
    }
    fn visit_mut_ts_method_signature(&mut self, f: &mut ast::TsMethodSignature) {
        self.within(&f.type_params.clone(), f);
    }
    fn visit_mut_ts_fn_type(&mut self, f: &mut ast::TsFnType) {
        self.within(&f.type_params.clone(), f);
    }
    // `T extends [...any[], infer L]` looks at each element.
    fn visit_mut_ts_conditional_type(&mut self, t: &mut ast::TsConditionalType) {
        swc_ecma_visit::VisitMutWith::visit_mut_with(&mut t.check_type, self);
        let before = std::mem::replace(&mut self.signature, true);
        swc_ecma_visit::VisitMutWith::visit_mut_with(&mut t.extends_type, self);
        self.signature = before;
        swc_ecma_visit::VisitMutWith::visit_mut_with(&mut t.true_type, self);
        swc_ecma_visit::VisitMutWith::visit_mut_with(&mut t.false_type, self);
    }
    fn visit_mut_class(&mut self, c: &mut ast::Class) {
        swc_ecma_visit::VisitMutWith::visit_mut_children_with(c, self);
        let with_body = |m: &ast::ClassMember| matches!(m, ast::ClassMember::Constructor(k) if k.body.is_some());
        if c.body.iter().any(with_body) {
            c.body.retain(|m| !m.is_constructor() || with_body(m));
        }
    }
    fn visit_mut_ts_type(&mut self, t: &mut ast::TsType) {
        swc_ecma_visit::VisitMutWith::visit_mut_children_with(t, self);
        let ast::TsType::TsTupleType(all) = &*t else { return };
        let own = |t: &ast::TsType| matches!(t, ast::TsType::TsRestType(r) if matches!(super::strip_ts(&r.type_ann), ast::TsType::TsTypeRef(r) if r.type_params.is_none() && matches!(&r.type_name, ast::TsEntityName::Ident(i) if self.own.iter().any(|o| *o == *i.sym))));
        if !self.signature && all.elem_types.len() > 1 && all.elem_types[0].ty.is_ts_rest_type() && !own(&all.elem_types[0].ty) {
            let span = all.span;
            let any = ast::TsType::TsKeywordType(ast::TsKeywordType { span, kind: ast::TsKeywordTypeKind::TsAnyKeyword });
            *t = ast::TsType::TsArrayType(ast::TsArrayType { span, elem_type: Box::new(any) });
        }
    }
    fn visit_mut_ts_tuple_element(&mut self, e: &mut ast::TsTupleElement) {
        swc_ecma_visit::VisitMutWith::visit_mut_children_with(e, self);
        if matches!(e.label, Some(ast::Pat::Rest(_))) {
            e.label = None;
            let span = e.ty.span();
            if !matches!(&*e.ty, ast::TsType::TsRestType(_)) {
                let type_ann = std::mem::replace(&mut e.ty, Box::new(ast::TsType::TsThisType(ast::TsThisType { span })));
                e.ty = Box::new(ast::TsType::TsRestType(ast::TsRestType { span, type_ann }));
            }
        }
    }
}

/// Whether the fields are those of a tuple: 0, 1 and so on.
fn tuple_members(members: &[Member]) -> bool {
    !members.is_empty() && members.iter().enumerate().all(|(i, m)| m.name == i.to_string())
}

/// The name of a property that can be a field.
pub(super) fn prop_name(k: &ast::PropName) -> Option<String> {
    match k {
        ast::PropName::Ident(i) => Some(i.sym.to_string()),
        ast::PropName::Str(s) => {
            let s = s.value.to_string_lossy().into_owned();
            (!s.is_empty() && !s.contains(|c: char| c.is_control())).then_some(s)
        }
        ast::PropName::Num(n) if n.value >= 0.0 && n.value.fract() == 0.0 => Some(n.value.to_string()),
        _ => None,
    }
}

fn is_never(t: &ast::TsType) -> bool {
    matches!(super::strip_ts(t), ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsNeverKeyword)
}

/// The name of the field that `x.name`, `x["name"]` or `x[0]` reads.
pub(super) fn field_name(p: &ast::MemberProp) -> Option<String> {
    match p {
        ast::MemberProp::Ident(i) => Some(i.sym.to_string()),
        ast::MemberProp::Computed(c) => match strip(&c.expr) {
            ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
            ast::Expr::Lit(ast::Lit::Num(n)) if n.value >= 0.0 && n.value.fract() == 0.0 => Some(n.value.to_string()),
            _ => None,
        },
        _ => None,
    }
}

/// `x === "a" || x === "b"`, for the literals of a type.
fn is_one_of(x: &ast::Expr, literals: &[String], span: Span) -> ast::Expr {
    let bin = |op, l, r| ast::Expr::Bin(ast::BinExpr { span, op, left: Box::new(l), right: Box::new(r) });
    let is = |l: &String| {
        let lit = match (l.as_bytes()[0], &l[1..]) {
            (b's', t) => ast::Lit::Str(ast::Str { span, value: t.into(), raw: None }),
            (b'n', t) => ast::Lit::Num(ast::Number { span, value: t.parse().unwrap_or(f64::NAN), raw: None }),
            (_, t) => ast::Lit::Bool(ast::Bool { span, value: t == "true" }),
        };
        bin(ast::BinaryOp::EqEqEq, x.clone(), ast::Expr::Lit(lit))
    };
    literals.iter().map(is).reduce(|l, r| bin(ast::BinaryOp::LogicalOr, l, r)).expect("a literal type has a value")
}

/// Whether `get.x` or `set.x` is a getter, and `x`.
fn accessor_of(name: &str) -> Option<(bool, &str)> {
    name.strip_prefix("get.").map(|x| (true, x)).or_else(|| name.strip_prefix("set.").map(|x| (false, x)))
}

/// The name in `Spec::guesses` of what the literals of a type are.
fn null_guess(shape: &str) -> String {
    format!("%null {shape}")
}

/// In the key of an object type: the type itself.
pub(super) const SELF: &str = "%self";

/// The methods of a literal that do not say what they return, and only return
/// `this`.
fn chained(o: &ast::ObjectLit) -> HashSet<String> {
    /// How many `return`s there are, and how many of them give `this`.
    #[derive(Default)]
    struct Returns(usize, usize);
    impl Visit for Returns {
        fn visit_return_stmt(&mut self, r: &ast::ReturnStmt) {
            self.0 += 1;
            self.1 += matches!(r.arg.as_deref().map(strip), Some(ast::Expr::This(_))) as usize;
        }
        fn visit_function(&mut self, _: &ast::Function) {}
        fn visit_arrow_expr(&mut self, _: &ast::ArrowExpr) {}
        fn visit_class(&mut self, _: &ast::Class) {}
    }
    let of = |p: &ast::PropOrSpread| {
        let ast::PropOrSpread::Prop(p) = p else { return None };
        let ast::Prop::Method(m) = &**p else { return None };
        let body = m.function.body.as_ref().filter(|_| m.function.return_type.is_none())?;
        let mut all = Returns::default();
        body.visit_with(&mut all);
        (all.0 > 0 && all.0 == all.1 && super::returns::ends(&body.stmts)).then(|| prop_name(&m.key)).flatten()
    };
    let mut found: HashSet<String> = HashSet::new();
    for p in &o.props {
        match of(p) {
            Some(n) => _ = found.insert(n),
            None => {
                if let ast::PropOrSpread::Prop(p) = p {
                    let name = match &**p {
                        ast::Prop::KeyValue(kv) => prop_name(&kv.key),
                        ast::Prop::Method(m) => prop_name(&m.key),
                        ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                        _ => None,
                    };
                    name.map(|n| found.remove(&n));
                }
            }
        }
    }
    found
}

/// The fields with functions that come from a spread, with the type that they
/// come from, or those that it can be.
pub(super) type Copied = std::collections::BTreeMap<usize, Vec<(usize, Span)>>;

/// The name that stands for `unknown` in `Spec::flows`.
const ANY: &str = "%any";

/// Is in `Spec::flows` if `flow_unknown` added any.
pub(super) fn shared() -> (String, String) {
    ("%shared".into(), ANY.into())
}

impl<'a> Compiler<'a> {
    /// `[A, B]`: an object type with the fields `0` and `1`.
    pub(super) fn tuple(&self, t: &ast::TsTupleType) -> R<Ty> {
        if t.elem_types.is_empty() {
            return self.tuple_of(t.span, &[]);
        }
        // `[T, ...T[]]`, with one element or more, is a `T[]`.
        if let [first @ .., last] = &t.elem_types[..] {
            if let (ast::TsType::TsRestType(r), false) = (&*last.ty, first.is_empty()) {
                let plain = |e: &ast::TsTupleElement| !matches!(&*e.ty, ast::TsType::TsRestType(_) | ast::TsType::TsOptionalType(_));
                if let (all @ Ty::Arr(k), true) = (self.ty(&r.type_ann)?, first.iter().all(plain)) {
                    let elem = self.elem(k);
                    let mut same = !self.is_unknown(elem);
                    for e in first {
                        same &= self.ty(&e.ty)? == elem;
                    }
                    if same {
                        return Ok(all);
                    }
                }
            }
        }
        if t.elem_types.len() > 1 {
            if let Some(all) = self.tuple_with_array(t)? {
                return Ok(all);
            }
        }
        let mut members = Vec::new();
        for e in &t.elem_types {
            let (ty, optional) = match &*e.ty {
                ast::TsType::TsOptionalType(o) => (&*o.type_ann, true),
                // `[A, ...B]` of a tuple type `B`
                ast::TsType::TsRestType(r) => {
                    match self.ty(&r.type_ann)? {
                        Ty::Obj(c) if self.is_tuple(c) => {
                            for m in self.members_of(c, r.span)? {
                                members.push(Member { name: members.len().to_string(), ..m });
                            }
                        }
                        all if t.elem_types.len() == 1 => return Ok(all),
                        // `[...A, Last]`, where `A` is any list
                        t if self.erases() && (self.is_unknown(t) || matches!(t, Ty::Arr(_))) => return Ok(self.array(self.unknown())),
                        // `...[]`
                        Ty::Arr(k) if self.is_unknown(self.elem(k)) => {}
                        _ => return self.err(r.span, "`...` of an array in a tuple type is not supported yet"),
                    }
                    continue;
                }
                // `[name: string, arg?: number]`
                ty => (ty, matches!(&e.label, Some(ast::Pat::Ident(l)) if l.id.optional)),
            };
            let mut literals = self.literals(ty, 0);
            if optional {
                literals.push(LEFT_OUT.into());
            }
            let ty = self.ty(ty)?;
            members.push(Member { name: members.len().to_string(), ty: if optional { self.optional(ty) } else { ty }, literals, strings: Vec::new(), given: false });
        }
        if members.is_empty() {
            return self.tuple_of(t.span, &[]);
        }
        self.tuple_shape(t.span, members)
    }

    /// `[string, ...number[]]` and `[...string[], number]`: an array of what
    /// any of its elements can be.
    fn tuple_with_array(&self, t: &ast::TsTupleType) -> R<Option<Ty>> {
        let (mut all, mut found) = (Vec::new(), false);
        for e in &t.elem_types {
            match &*e.ty {
                ast::TsType::TsRestType(r) => match self.ty(&r.type_ann)? {
                    Ty::Arr(k) => {
                        found = true;
                        all.push(self.elem(k));
                    }
                    Ty::Obj(c) if self.is_tuple(c) => all.extend(self.members_of(c, r.span)?.into_iter().map(|m| m.ty)),
                    _ => return Ok(None),
                },
                ast::TsType::TsOptionalType(_) => return Ok(None),
                ty => all.push(self.ty(ty)?),
            }
        }
        if !found || all.iter().any(|t| self.is_unknown(*t)) {
            return Ok(None);
        }
        Ok(Some(self.array(self.union_of(all))))
    }

    /// The type of `[[1, "a"], [2, "b"]] as const`: an array of tuples, if
    /// all of them have as many elements. Functions of a column that take
    /// different numbers of arguments have a type for all of them.
    pub(super) fn fixed_rows(&mut self, func: &mut Func, e: &ast::Expr) -> R<Option<Ty>> {
        let ast::Expr::Array(a) = strip(e) else { return Ok(None) };
        let mut found: Option<Vec<Ty>> = None;
        for row in &a.elems {
            let Some(ast::ExprOrSpread { spread: None, expr }) = row else { return Ok(None) };
            let ast::Expr::Array(row) = strip(expr) else { return Ok(None) };
            let mut types = Vec::new();
            for e in &row.elems {
                let Some(ast::ExprOrSpread { spread: None, expr }) = e else { return Ok(None) };
                types.push(match self.type_aside(func, expr)? {
                    Ty::Int => Ty::Num,
                    t => t,
                });
            }
            let so_far = found.get_or_insert_with(|| types.clone());
            if types.is_empty() || so_far.len() != types.len() || types.contains(&Ty::Void) {
                return Ok(None);
            }
            for (old, new) in so_far.iter_mut().zip(types) {
                if *old != new {
                    *old = self.joined_fns(&[*old, new]).unwrap_or_else(|| self.joined(*old, new));
                }
            }
        }
        let Some(types) = found.filter(|_| !self.in_javascript) else { return Ok(None) };
        let row = self.tuple_of(a.span, &types)?;
        Ok(Some(self.array(row)))
    }

    /// The type of `["a", 1] as const`: a tuple, if its elements are not all
    /// of one type.
    pub(super) fn fixed_row(&mut self, func: &mut Func, e: &ast::Expr) -> R<Option<Ty>> {
        let ast::Expr::Array(a) = strip(e) else { return Ok(None) };
        if self.in_javascript || a.elems.len() < 2 || a.elems.iter().any(|e| e.as_ref().is_none_or(|e| e.spread.is_some())) {
            return Ok(None);
        }
        let mut types = Vec::new();
        for e in a.elems.iter().flatten() {
            types.push(match self.type_aside(func, &e.expr)? {
                Ty::Int => Ty::Num,
                Ty::Void => return Ok(None),
                t => t,
            });
        }
        if types.iter().all(|t| *t == types[0]) {
            return Ok(None);
        }
        self.tuple_of(a.span, &types).map(Some)
    }

    /// Whether `c` is a type such as `{ at: [number, number] }`, which a
    /// literal only has if it is expected.
    pub(super) fn has_tuple(&self, c: usize) -> bool {
        self.classes[c].object.is_some() && self.named(c).any(|f| matches!(f.1, Ty::Obj(t) if self.is_tuple(t)))
    }

    pub(super) fn is_tuple(&self, c: usize) -> bool {
        matches!(&self.classes[c].object, Some(Object::Shape(m)) if tuple_members(m)) && !self.classes[c].name.starts_with("numbered__c")
    }

    /// How many elements a tuple of type `c` has at least: those before the
    /// ones that can be left out.
    pub(super) fn tuple_least(&self, c: usize) -> usize {
        let Some(Object::Shape(m)) = &self.classes[c].object else { return self.classes[c].fields.len() };
        m.iter().rposition(|m| !m.literals.iter().any(|l| l == LEFT_OUT)).map_or(0, |i| i + 1)
    }

    /// `(tuple) => length`: the code for the tuple of type `c` that `get`
    /// reads, where `there(n)` is what a tuple with `n` elements does.
    pub(super) fn tuple_length(&self, c: usize, get: &str, there: &dyn Fn(usize) -> String) -> String {
        let (n, least) = (self.classes[c].fields.len(), self.tuple_least(c));
        let cn = self.cname(c);
        let mut out = String::new();
        for i in (least..n).rev() {
            let read = format!("{get}\nref.cast (ref ${cn})\nstruct.get ${cn} {}", i + 1);
            let boxed = if self.classes[c].fields[i].1 == Ty::Opt { "\ncall $opt_box" } else { "" };
            out.push_str(&format!("{read}{boxed}\nref.test (ref $Und)\ni32.eqz\nif\n{}\nend\n", there(i + 1)));
        }
        out.push_str(&there(least));
        out
    }

    /// The field with the function that an object of type `ty` is, if it is a
    /// function with fields of its own: its class, its place and the type.
    fn call_field(&self, ty: Ty) -> Option<(usize, usize, usize)> {
        let Ty::Obj(c) = ty else { return None };
        match self.field(c, CALL)? {
            (idx, Ty::Fn(f)) => Some((c, idx, f)),
            _ => None,
        }
    }

    pub(super) fn call_type(&self, ty: Ty) -> Option<Ty> {
        self.call_field(ty).map(|(_, _, f)| Ty::Fn(f))
    }

    /// Takes such an object on the stack as its function; leaves others.
    pub(super) fn as_function(&self, func: &mut Func, ty: Ty) -> Ty {
        let Some((c, idx, f)) = self.call_field(ty) else { return ty };
        func.emit(&self.get_field(c, idx));
        Ty::Fn(f)
    }

    /// Makes one of a function on the stack. The other fields are not there
    /// until the program stores in them.
    pub(super) fn with_fields(&mut self, func: &mut Func, to: Ty, got: Ty) -> R<bool> {
        let (Some((c, idx, f)), Ty::Fn(_)) = (self.call_field(to), got) else { return Ok(false) };
        if !self.assignable(Ty::Fn(f), got) {
            return Ok(false);
        }
        self.coerce(func, Span::default(), Ty::Fn(f), got)?;
        self.spec.made.insert(self.classes[c].name.clone());
        let own = func.temp(Ty::Fn(f));
        func.emit(&format!("local.set {own}\ni32.const {c}"));
        for (k, (_, ty)) in self.classes[c].fields.iter().enumerate() {
            func.emit(&if k + 1 == idx { format!("local.get {own}") } else { self.zero(*ty).to_string() });
        }
        func.emit(&format!("struct.new ${}", self.cname(c)));
        Ok(true)
    }

    /// The fields of `c` that its type names: not the table of an object type
    /// for the properties that it does not name (`takes.rs`).
    pub(super) fn named(&self, c: usize) -> impl DoubleEndedIterator<Item = &(String, Ty)> + Clone + '_ {
        let all = self.classes[c].object.is_none();
        self.classes[c].fields.iter().filter(move |f| all || f.0 != super::grown::MORE)
    }

    /// Whether two object types have the same fields of the same types.
    pub(super) fn same_fields(&self, a: Ty, b: Ty) -> bool {
        let (Ty::Obj(a), Ty::Obj(b)) = (a, b) else { return false };
        let shape = |c: usize| matches!(self.classes[c].object, Some(Object::Shape(_)));
        let (x, y) = (self.named(a), self.named(b));
        shape(a) && shape(b) && x.clone().count() == y.clone().count() && x.clone().all(|x| y.clone().any(|y| x.0 == y.0 && (x.1 == y.1 || (x.1.numeric() && y.1.numeric()))))
    }

    /// `{ name, age } as User`, where `name` and `age` are each a `string |
    /// number`: the literal with a cast for each such field, and the types
    /// that these have.
    pub(super) fn fields_cast(&mut self, func: &mut Func, e: &ast::Expr, want: Ty) -> Option<(ast::Expr, HashMap<String, Ty>)> {
        let (ast::Expr::Object(o), Ty::Obj(c), false) = (super::strip(e), want, self.in_javascript) else { return None };
        if self.classes[c].object.is_none() || self.record_value(want).is_some() || self.is_tuple(c) {
            return None;
        }
        let (mut o, mut env, mut any) = (o.clone(), self.type_env.borrow().last().cloned().unwrap_or_default(), false);
        for (i, p) in o.props.iter_mut().enumerate() {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            let (key, value) = match &**p {
                ast::Prop::Shorthand(k) => (ast::PropName::Ident(k.clone().into()), ast::Expr::Ident(k.clone())),
                ast::Prop::KeyValue(kv) => (kv.key.clone(), (*kv.value).clone()),
                _ => continue,
            };
            let Some((_, field)) = prop_name(&key).and_then(|k| self.field(c, &k)) else { continue };
            if !matches!(super::strip(&value), ast::Expr::Ident(_) | ast::Expr::Member(_)) {
                continue;
            }
            let Ok(got @ Ty::Union(u)) = self.type_aside(func, &value) else { continue };
            let field = if field == Ty::Int { Ty::Num } else { field };
            if self.is_unknown(got) || self.assignable(field, got) || !self.members(u).iter().any(|m| self.assignable(field, *m)) {
                continue;
            }
            let (name, span) = (format!("%field{i}"), value.span());
            env.insert(name.clone(), field);
            let value = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(value), type_ann: Box::new(super::library::type_named(&name, span)) });
            **p = ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(value) });
            any = true;
        }
        any.then_some((ast::Expr::Object(o), env))
    }

    /// `[a, b]` as an instance of tuple type `c`.
    pub(super) fn tuple_lit(&mut self, func: &mut Func, a: &ast::ArrayLit, c: usize) -> R<Ty> {
        // `[...pair, c]`: the elements of the tuple `pair`.
        for (i, e) in a.elems.iter().enumerate() {
            let Some(ast::ExprOrSpread { spread: Some(span), expr }) = e else { continue };
            let Ok(Ty::Obj(t)) = self.type_aside(func, expr) else { continue };
            if self.in_javascript || !self.is_tuple(t) {
                continue;
            }
            let (n, a, span) = (self.classes[t].fields.len(), a.clone(), *span);
            let ty = self.expr(func, expr)?;
            return self.with_value(func, span, ty, |this, func, x| {
                let at = |k: usize| {
                    let expr = Box::new(ast::Expr::Lit(ast::Lit::Num(ast::Number { span, value: k as f64, raw: None })));
                    let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr });
                    Some(super::records::arg(ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(x.clone()), prop })))
                };
                let mut a = a;
                a.elems.splice(i..=i, (0..n).map(at));
                this.tuple_lit(func, &a, c)
            });
        }
        let mut props = Vec::new();
        for (i, e) in a.elems.iter().enumerate() {
            let Some(e) = e.as_ref().filter(|e| e.spread.is_none()) else {
                return self.err(a.span, "holes and spreads in tuples are not supported yet");
            };
            let key = ast::PropName::Num(ast::Number { span: e.expr.span(), value: i as f64, raw: None });
            let kv = ast::KeyValueProp { key, value: e.expr.clone() };
            props.push(ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(kv))));
        }
        self.object_lit(func, &ast::ObjectLit { span: a.span, props }, Some(Ty::Obj(c)))
    }

    /// Declares the interfaces and type aliases of the program.
    pub(super) fn declare_objects(&mut self, stmts: &[&'a ast::Stmt]) -> R<()> {
        for s in stmts {
            let (ident, decl) = match s {
                ast::Stmt::Decl(ast::Decl::TsInterface(i)) => {
                    (&i.id, ObjectDecl { type_params: &i.type_params, extends: &i.extends, members: &i.body.body })
                }
                ast::Stmt::Decl(ast::Decl::TsTypeAlias(t)) => match super::strip_ts(&t.type_ann) {
                    ast::TsType::TsTypeLit(l) if super::records::index_and_others(&l.members).is_none() => {
                        (&t.id, ObjectDecl { type_params: &t.type_params, extends: &[], members: &l.members })
                    }
                    _ => {
                        if self.aliases.insert(t.id.sym.to_string(), t).is_some() {
                            return self.err(t.id.span, format!("`{}` is declared twice", t.id.sym));
                        }
                        continue;
                    }
                },
                _ => continue,
            };
            let name = ident.sym.to_string();
            if self.class_ids.contains_key(&name) || self.generic_objects.contains_key(&name) || self.aliases.contains_key(&name) {
                return self.err(ident.span, format!("`{name}` is declared twice"));
            }
            if decl.type_params.is_some() {
                self.generic_objects.insert(name, decl);
            } else {
                self.add_object(name.clone(), name, Object::Decl(decl), None);
            }
        }
        Ok(())
    }

    pub(super) fn add_object(&mut self, name: String, shown: String, object: Object<'a>, generic: Option<(String, Vec<Ty>)>) {
        let env = match (&generic, &object) {
            (Some((_, args)), Object::Decl(d)) => Self::type_param_names(d.type_params).into_iter().zip(args.iter().copied()).collect(),
            _ => HashMap::new(),
        };
        self.add_class(name, shown, self.no_class, generic);
        let c = self.classes.last_mut().expect("added above");
        (c.object, c.env) = (Some(object), env);
    }

    /// Whether `t` is a `A extends B ? X : Y`, or the name of one.
    pub(super) fn is_condition(&self, t: &ast::TsType) -> bool {
        match super::strip_ts(t) {
            ast::TsType::TsConditionalType(_) => true,
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), .. }) => {
                self.aliases.get(&*i.sym).is_some_and(|a| matches!(super::strip_ts(&a.type_ann), ast::TsType::TsConditionalType(_)))
            }
            _ => false,
        }
    }

    /// Whether nothing can have type `t`: `{ ok: true; value: T }` with `never`
    /// for `T`.
    pub(super) fn has_never(&self, t: &ast::TsType) -> bool {
        let ast::TsType::TsTypeLit(l) = super::strip_ts(t) else { return false };
        l.members.iter().any(|m| {
            let ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature { type_ann: Some(t), optional: false, .. }) = m else { return false };
            match super::strip_ts(&t.type_ann) {
                ast::TsType::TsKeywordType(k) => k.kind == ast::TsKeywordTypeKind::TsNeverKeyword,
                ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: None, .. }) => {
                    self.type_env.borrow().last().is_some_and(|e| e.get(&*i.sym) == Some(&Ty::Void))
                }
                _ => false,
            }
        })
    }

    /// The type a type alias stands for, with the type arguments `ta`.
    pub(super) fn alias(&self, i: &ast::Ident, ta: Option<&ast::TsTypeParamInstantiation>) -> Option<R<Ty>> {
        let t = *self.aliases.get(&*i.sym)?;
        let names = Self::type_param_names(&t.type_params);
        let given = ta.map_or(&[][..], |ta| &ta.params[..]);
        let mut literals: HashMap<String, Vec<String>> = names.iter().cloned().zip(given.iter().map(|t| self.literals(t, 0))).filter(|l| !l.1.is_empty()).collect();
        let args = self.with_defaults(i, &t.type_params, given);
        let env: HashMap<String, Ty> = match args {
            Ok(args) => names.into_iter().zip(args).collect(),
            Err(e) => return Some(Err(e)),
        };
        if self.type_env.borrow().len() > 100 {
            return Some(self.err(i.span, format!("`{}` stands for itself", i.sym)));
        }
        // Those that are left out: `K extends keyof Events = keyof Events`.
        for p in t.type_params.iter().flat_map(|p| &p.params).skip(given.len()) {
            let Some(default) = &p.default else { continue };
            let all = self.with_types(env.clone(), literals.clone(), || self.literals(default, 0));
            if !all.is_empty() {
                literals.insert(p.name.sym.to_string(), all);
            }
        }
        // A `K` whose text the compiler does not keep is one of those that
        // `K extends keyof Events` allows.
        for p in t.type_params.iter().flat_map(|p| &p.params).take(given.len()) {
            let name = p.name.sym.to_string();
            let Some(of) = p.constraint.as_ref().filter(|_| !self.in_javascript && env.get(&name) == Some(&Ty::Str) && !literals.contains_key(&name)) else { continue };
            let all = self.with_types(env.clone(), literals.clone(), || self.literals(of, 0));
            if !all.is_empty() {
                literals.insert(name, all);
            }
        }
        let args: Vec<Ty> = Self::type_param_names(&t.type_params).iter().filter_map(|n| env.get(n).copied()).collect();
        // `R<Node | undefined>` of a `T extends ...` is `R<Node> | R<undefined>`.
        if let ([Ty::Union(u)], ast::TsType::TsConditionalType(c), true, false) = (&args[..], super::strip_ts(&t.type_ann), literals.is_empty(), self.in_javascript) {
            let param = &t.type_params.as_ref().expect("it has one").params[0].name.sym;
            let own = matches!(super::strip_ts(&c.check_type), ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(n), type_params: None, .. }) if n.sym == *param);
            let all = self.members(*u);
            if own && !self.is_unknown(args[0]) && all.iter().any(|m| matches!(m, Ty::Obj(_))) {
                let name = "%member";
                let of = ast::TsTypeParamInstantiation { span: i.span, params: vec![Box::new(super::library::type_named(name, i.span))] };
                let one = |m: Ty| {
                    let mut env = self.env();
                    env.insert(name.into(), m);
                    self.with_types(env, HashMap::new(), || self.alias(i, Some(&of))).expect("it is an alias")
                };
                let made: R<Vec<Ty>> = all.into_iter().map(one).collect();
                return Some(made.map(|all| {
                    let all: Vec<Ty> = all.into_iter().filter(|t| *t != Ty::Void).collect();
                    if all.is_empty() { Ty::Void } else { self.union_of(all) }
                }));
            }
        }
        // `R<Node>`, where a `Node` has a `Node[]`: `R<Node>` in itself.
        let begun = (i.sym.to_string(), args.clone(), literals.clone());
        // Text that a type takes apart (`Params<"/a/:id">`) has an end.
        let holds = |t: &Ty| match t {
            Ty::Obj(_) | Ty::Arr(_) => true,
            Ty::Union(u) => self.members(*u).iter().any(|m| matches!(m, Ty::Obj(_) | Ty::Arr(_))),
            _ => false,
        };
        let again = args.iter().any(holds) && !self.in_javascript;
        if let Some(at) = self.begun_aliases.borrow().iter().position(|b| again && *b == begun) {
            let mut itself = self.itself.borrow_mut();
            let tried = itself.iter_mut().find(|t| t.0 == at);
            return Some(Ok(match (tried, &args[..]) {
                (Some(t), [arg]) => {
                    t.1 = true;
                    *arg
                }
                _ => self.unknown(),
            }));
        }
        let at = self.begun_aliases.borrow().len();
        self.begun_aliases.borrow_mut().push(begun);
        let mut got = None;
        // A `Readonly` of all levels is the type itself: if `R<Node>` in
        // itself is taken for a `Node`, a `Node` comes out.
        if let (&[of @ Ty::Obj(c)], false) = (&args[..], self.in_javascript) {
            self.itself.borrow_mut().push((at, false));
            let ty = self.with_types(env.clone(), literals.clone(), || self.ty(&t.type_ann));
            let (_, asked) = self.itself.borrow_mut().pop().expect("pushed above");
            got = Some(match ty {
                Ok(ty) if asked => if self.same_members(ty, c, i.span) { Some(Ok(of)) } else { None },
                ty => Some(ty),
            }).flatten();
        }
        let got = got.unwrap_or_else(|| self.with_types(env, literals, || self.ty(&t.type_ann)));
        self.begun_aliases.borrow_mut().pop();
        if let (Ok(ty @ (Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_) | Ty::Union(_))), false, false) = (&got, args.is_empty(), self.in_javascript) {
            let mut all = self.alias_args.borrow_mut();
            let made = all.entry(i.sym.to_string()).or_default();
            match made.iter_mut().find(|m| m.0 == *ty) {
                Some(m) if m.1.as_ref().is_some_and(|a| *a != args) => m.1 = None,
                Some(_) => {}
                None => made.push((*ty, Some(args))),
            }
        }
        Some(got)
    }

    /// Whether `ty` is an object type with the members of `c`.
    fn same_members(&self, ty: Ty, c: usize, span: Span) -> bool {
        let Ty::Obj(t) = ty else { return false };
        let (Ok(a), Ok(b)) = (self.members_of(t, span), self.members_of(c, span)) else { return false };
        t == c || self.classes[c].object.is_some() && a.len() == b.len() && a.iter().all(|m| b.iter().any(|o| o.name == m.name && o.ty == m.ty && o.literals == m.literals))
    }

    /// `keyof T` of an object without properties, which is `never`.
    fn no_keys(&self, t: &ast::TsType) -> bool {
        let ast::TsType::TsTypeOperator(o) = super::strip_ts(t) else { return false };
        o.op == ast::TsTypeOperatorOp::KeyOf
            && matches!(self.ty(&o.type_ann), Ok(Ty::Obj(c)) if self.record_value(Ty::Obj(c)).is_none() && self.members_of(c, o.span).is_ok_and(|m| m.is_empty()))
    }

    /// The literals a type is made of; empty if it holds anything else.
    pub(super) fn literals(&self, t: &ast::TsType, depth: usize) -> Vec<String> {
        match super::strip_ts(t) {
            ast::TsType::TsLitType(l) => match &l.lit {
                ast::TsLit::Str(s) => vec![format!("s{}", s.value.to_string_lossy())],
                ast::TsLit::Number(n) => vec![format!("n{}", n.value)],
                ast::TsLit::Bool(b) => vec![format!("b{}", b.value)],
                ast::TsLit::Tpl(t) => self.template_literals(t, depth),
                _ => Vec::new(),
            },
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(u)) => {
                let all: Vec<Vec<String>> = u.types.iter().filter(|t| !self.no_keys(t)).map(|t| self.literals(t, depth)).collect();
                if all.iter().any(Vec::is_empty) { Vec::new() } else { all.concat() }
            }
            // `string & keyof T`
            ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(u)) => {
                let all: Vec<Vec<String>> = u.types.iter().map(|t| self.literals(t, depth)).filter(|l| !l.is_empty()).collect();
                let Some((first, rest)) = all.split_first() else { return Vec::new() };
                first.iter().filter(|l| rest.iter().all(|r| r.contains(l))).cloned().collect()
            }
            ast::TsType::TsTypeOperator(o) if o.op == ast::TsTypeOperatorOp::KeyOf => match self.ty(&o.type_ann) {
                Ok(Ty::Obj(c)) if self.record_value(Ty::Obj(c)).is_none() => {
                    let members = self.members_of(c, o.span).unwrap_or_default();
                    members.iter().filter(|m| m.name != CALL).map(|m| format!("s{}", m.name)).collect()
                }
                _ => Vec::new(),
            },
            ast::TsType::TsConditionalType(c) if depth < 100 => self.conditional_literals(c, depth + 1),
            // `Key<Row, number>`
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: Some(p), .. }) if depth < 100 && self.aliases.get(&*i.sym).is_some_and(|a| a.type_params.is_some()) => {
                let alias = self.aliases[&*i.sym];
                let names = Self::type_param_names(&alias.type_params);
                let (mut env, mut known) = (HashMap::new(), HashMap::new());
                for (name, t) in names.into_iter().zip(&p.params) {
                    let Ok(ty) = self.ty(t) else { return Vec::new() };
                    env.insert(name.clone(), ty);
                    known.insert(name, self.literals(t, depth + 1));
                }
                self.with_types(env, known, || self.literals(&alias.type_ann, depth + 1))
            }
            // `Event["type"]`
            ast::TsType::TsIndexedAccessType(a) if depth < 100 => {
                let names = self.literals(&a.index_type, depth + 1);
                let of = match self.ty(&a.obj_type) {
                    Ok(Ty::Union(u)) => self.members(u),
                    Ok(t) => vec![t],
                    Err(_) => return Vec::new(),
                };
                let mut all: Vec<String> = Vec::new();
                for t in of {
                    let Ty::Obj(c) = t else { return Vec::new() };
                    // Its fields come later, while types are declared.
                    if self.classes[c].object.is_some() && self.named(c).next().is_none() {
                        for m in self.members_of(c, a.span).unwrap_or_default() {
                            if !names.iter().any(|n| n[1..] == *m.name) || m.ty == Ty::Void {
                                continue;
                            }
                            if m.literals.is_empty() {
                                return Vec::new();
                            }
                            all.extend(m.literals);
                        }
                        continue;
                    }
                    for n in &names {
                        if matches!(self.field(c, &n[1..]), Some((_, Ty::Void))) {
                            continue;
                        }
                        let Some(l) = self.classes[c].literals.get(&n[1..]) else { return Vec::new() };
                        all.extend(l.iter().cloned());
                    }
                }
                let mut seen = std::collections::HashSet::new();
                all.retain(|l| seen.insert(l.clone()));
                all
            }
            ast::TsType::TsTypeRef(r) if r.type_params.is_none() && depth < 100 => match &r.type_name {
                ast::TsEntityName::Ident(i) => match self.param_literals(&i.sym) {
                    known if !known.is_empty() => known,
                    _ => self.aliases.get(&*i.sym).map_or(Vec::new(), |t| self.literals(&t.type_ann, depth + 1)),
                },
                _ => Vec::new(),
            },
            ast::TsType::TsTypeRef(ast::TsTypeRef { type_name: ast::TsEntityName::Ident(i), type_params: Some(p), .. }) if depth < 100 && !self.aliases.contains_key(&*i.sym) => {
                self.made_literals(&i.sym, &p.params, depth + 1)
            }
            _ => Vec::new(),
        }
    }

    /// `{ x: number; ... }` as a type.
    pub(super) fn type_lit(&self, l: &ast::TsTypeLit) -> R<Ty> {
        if let Some(v) = super::records::index_signature(&l.members) {
            return self.record(l.span, self.ty(v)?);
        }
        if let Some((v, others)) = super::records::index_and_others(&l.members) {
            let mut members = Vec::new();
            self.add_members(&others, &mut members)?;
            return self.named_record(l.span, vec![self.ty(v)?], members);
        }
        let mut members = Vec::new();
        self.add_members(&l.members, &mut members)?;
        self.shape(l.span, members)
    }

    /// `A & B`, for object types.
    pub(super) fn intersection(&self, t: &ast::TsIntersectionType) -> R<Ty> {
        for of in &t.types {
            // `string & { readonly __brand: "Id" }` is a string.
            match self.ty(of)? {
                ty @ (Ty::Str | Ty::Num | Ty::Bool) => return Ok(ty),
                ty if self.is_bigint(ty) || self.is_symbol(ty) => return Ok(ty),
                // `P & { children?: Child }` with `any` for `P` is `any`.
                ty if self.is_unknown(ty) => return Ok(ty),
                _ => {}
            }
        }
        let parts: Vec<Ty> = t.types.iter().map(|t| self.ty(t)).collect::<R<_>>()?;
        if parts.iter().all(|p| *p == parts[0]) {
            return Ok(parts[0]);
        }
        // `(boolean | "always" | undefined) & (boolean | undefined)`
        if parts.iter().any(|p| matches!(p, Ty::Union(u) if self.members(*u).iter().any(|m| !matches!(m, Ty::Obj(_)) && !m.nullish()))) {
            if let Some(ty) = parts[1..].iter().try_fold(parts[0], |a, b| self.common(a, *b)) {
                return Ok(ty);
            }
        }
        // `number[] & { length: N }`: the rest only says more of the array.
        let says = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsTypeLit(l) if l.members.iter().all(|m| super::array_likes::of_array(m) || matches!(m, ast::TsTypeElement::TsPropertySignature(p) if matches!(&*p.key, ast::Expr::Ident(i) if &*i.sym == "length" || i.sym.starts_with("__")))));
        if let Some(list) = parts.iter().find(|p| matches!(p, Ty::Arr(_))) {
            // `ArrayLike<T> & ArrayBufferView`: a typed array is given as it is.
            let view = |t: &ast::TsType| matches!(super::strip_ts(t), ast::TsType::TsTypeRef(r) if r.type_name.as_ident().is_some_and(|i| &*i.sym == "ArrayBufferView" || &*i.sym == "__Typed"));
            if t.types.iter().zip(&parts).all(|(t, p)| p == list || says(t) || view(t)) {
                return Ok(*list);
            }
        }
        // `Box<T> & { kind: "a" }` of a class: the class, which an object
        // literal is not. A field that it has not is an error where it is used.
        let class = |t: &Ty| matches!(t, Ty::Obj(c) if self.classes[*c].object.is_none() && self.record_value(*t).is_none());
        if let Some(Ty::Obj(first)) = parts.iter().find(|p| class(p)).filter(|_| !self.in_javascript) {
            let mut one = *first;
            let mut related = true;
            for p in parts.iter().filter(|p| class(p)) {
                let Ty::Obj(c) = *p else { unreachable!("as checked") };
                if self.subclass(c, one) {
                    one = c;
                } else {
                    related &= self.subclass(one, c);
                }
            }
            // `Note<T> & ({ kind: "n"; value: T } | { kind: "c" })`
            let known = |p: &Ty| match p {
                Ty::Obj(_) => true,
                Ty::Union(u) => self.members(*u).iter().all(|m| matches!(m, Ty::Obj(c) if self.classes[*c].object.is_some() && self.record_value(*m).is_none() && self.named(*c).all(|f| self.field(one, &f.0).is_some()))),
                _ => false,
            };
            if related && parts.iter().all(known) {
                return Ok(Ty::Obj(one));
            }
        }
        if parts.iter().any(|p| self.record_value(*p).is_some()) && parts.iter().all(|p| matches!(p, Ty::Obj(_))) {
            let mut members = Vec::new();
            for p in &parts {
                let Ty::Obj(c) = *p else { unreachable!("as checked") };
                let own = match (self.named_of(*p), self.record_value(*p)) {
                    (Some(s), _) => self.object_members(s, t.span)?,
                    (None, Some(_)) => continue,
                    _ => self.members_of(c, t.span)?,
                };
                members = self.with_members(t.span, members, &own, &mut Vec::new())?.or_else(|(name, _)| self.err(t.span, format!("`{name}` has two types")))?;
            }
            return self.named_record(t.span, parts.iter().filter_map(|p| self.record_value(*p)).collect(), members);
        }
        // `(A | B) & C` is `A & C | B & C`.
        let mut all: Vec<Vec<Member>> = vec![Vec::new()];
        let mut union = false;
        for t in &t.types {
            let of = match self.ty(t)? {
                Ty::Union(u) => self.members(u).into_iter().filter(|m| !m.nullish()).collect(),
                ty => vec![ty],
            };
            union |= of.len() > 1;
            if all.len() * of.len() > 64 {
                return self.err(t.span(), "this type has too many members");
            }
            let mut next = Vec::new();
            for ty in of {
                let own = match ty {
                    Ty::Obj(c) => self.object_members(c, t.span())?,
                    ty @ Ty::Fn(_) => vec![Member { name: CALL.into(), ty, literals: Vec::new(), strings: Vec::new(), given: false }],
                    // `{ a: number } & any`
                    ty if self.is_unknown(ty) => return Ok(ty),
                    _ => return self.err(t.span(), "only object types can be joined with `&` yet"),
                };
                for members in &all {
                    match self.with_members(t.span(), members.clone(), &own, &mut Vec::new())? {
                        Ok(m) => next.push(m),
                        // `{ kind: "a" } & { kind: "b" }` in a union is nothing.
                        Err((_, true)) if union => {}
                        Err((name, _)) => return self.err(t.span(), format!("`{name}` has two types")),
                    }
                }
            }
            all = next;
        }
        // The next compile has all that are missing.
        let made: Vec<R<Ty>> = all.into_iter().map(|m| match &m[..] {
            [f] if f.name == CALL => Ok(f.ty),
            _ => self.shape(t.span, m),
        }).collect();
        let mut made: Vec<Ty> = made.into_iter().collect::<R<_>>()?;
        Ok(if made.len() == 1 { made.remove(0) } else if made.is_empty() { Ty::Void } else { self.union_of(made) })
    }

    /// `a & b`, where one or both are unions with members of the other.
    fn common(&self, a: Ty, b: Ty) -> Option<Ty> {
        let all = |t: Ty| match t {
            Ty::Union(u) => self.members(u),
            Ty::Opt => vec![Ty::Num, Ty::Undef],
            t => vec![t],
        };
        let of = all(b);
        let both: Vec<Ty> = all(a).into_iter().filter(|t| of.contains(t)).collect();
        (!both.is_empty()).then(|| self.union_of(both))
    }

    /// `a & b`, where each has one object type: `{ opts: { a: number } } &
    /// { opts?: { b: string } }`. `within` has the types that are being joined.
    fn objects_joined(&self, span: Span, a: Ty, b: Ty, within: &mut Vec<(Ty, Ty)>) -> R<Option<Ty>> {
        let split = |t: Ty| {
            let all = if let Ty::Union(u) = t { self.members(u) } else { vec![t] };
            all.into_iter().partition::<Vec<Ty>, _>(|t| matches!(t, Ty::Obj(_)))
        };
        let ((x, more), (y, others)) = (split(a), split(b));
        let ([Ty::Obj(x)], [Ty::Obj(y)]) = (&x[..], &y[..]) else { return Ok(None) };
        let plain = |c: usize| self.classes[c].object.is_some() && !self.is_tuple(c) && self.record_value(Ty::Obj(c)).is_none();
        let pair = (Ty::Obj(*x), Ty::Obj(*y));
        if x == y || !plain(*x) || !plain(*y) || within.contains(&pair) {
            return Ok(None);
        }
        within.push(pair);
        let members = self.with_members(span, self.object_members(*x, span)?, &self.object_members(*y, span)?, within)?;
        within.pop();
        let Ok(members) = members else { return Ok(None) };
        let mut all = vec![self.shape(span, members)?];
        all.extend(more.into_iter().filter(|t| others.contains(t)));
        Ok(Some(self.union_of(all)))
    }

    /// The one of two functions that takes all that the other takes, and more
    /// that can be left out.
    fn longer(&self, a: Ty, b: Ty) -> Option<Ty> {
        let (Ty::Fn(f), Ty::Fn(g)) = (a, b) else { return None };
        let (f, g) = (self.sig_of(f), self.sig_of(g));
        let more = |f: &super::Sig, g: &super::Sig| f.ret == g.ret && !f.rest && !g.rest && f.this == g.this && f.params.len() > g.params.len() && f.params[..g.params.len()] == g.params[..] && f.params[g.params.len()..].iter().all(|t| self.takes_undefined(*t));
        if more(&f, &g) {
            Some(a)
        } else {
            more(&g, &f).then_some(b)
        }
    }

    /// `((to: Observer) => End) & ((next: Next, end?: Stop) => End)`: a
    /// function that takes what either of them takes.
    fn either(&self, a: Ty, b: Ty) -> Option<Ty> {
        let split = |t: Ty| {
            let all = if let Ty::Union(u) = t { self.members(u) } else { vec![t] };
            all.into_iter().partition::<Vec<Ty>, _>(|t| matches!(t, Ty::Fn(_)))
        };
        let ((x, more), (y, others)) = (split(a), split(b));
        let ([Ty::Fn(f)], [Ty::Fn(g)], false) = (&x[..], &y[..], self.in_javascript) else { return None };
        let (f, g) = (self.sig_of(*f), self.sig_of(*g));
        if f.this != g.this || f.rest || g.rest || f.infer || g.infer || f.tells != g.tells {
            return None;
        }
        let params = (0..f.params.len().max(g.params.len())).filter_map(|i| match (f.params.get(i), g.params.get(i)) {
            (Some(x), Some(y)) if x == y => Some(*x),
            (Some(x), Some(y)) => Some(self.union_of(vec![*x, *y])),
            (t, None) | (None, t) => t.map(|t| self.optional(*t)),
        });
        let params = params.collect();
        let ret = match (f.ret, g.ret) {
            (x, y) if x == y => x,
            (Ty::Void, _) | (_, Ty::Void) => return None,
            (x, y) => self.union_of(vec![x, y]),
        };
        let mut all = vec![self.fn_type(super::Sig { params, ret, ..f })];
        all.extend(more.into_iter().filter(|t| others.contains(t)));
        Some(self.union_of(all))
    }

    /// `members` and those of another type that is joined with `&`; if a name
    /// is in both with different types, that name and whether these are
    /// literals that have none in common.
    fn with_members(&self, span: Span, mut members: Vec<Member>, own: &[Member], within: &mut Vec<(Ty, Ty)>) -> R<Result<Vec<Member>, (String, bool)>> {
        for m in own {
            members.iter_mut().filter(|o| o.name == m.name).for_each(|o| o.given |= m.given);
            // `T & { [K in "a"]: {} }`: `a` is there.
            let nothing = |t: Ty| self.is_unknown(t) || matches!(t, Ty::Obj(c) if matches!(&self.classes[c].object, Some(Object::Shape(m)) if m.is_empty()));
            if let Some(o) = members.iter_mut().find(|o| o.name == m.name && o.ty != m.ty && nothing(m.ty)) {
                o.ty = self.non_nullish(o.ty);
                continue;
            }
            match members.iter_mut().find(|o| o.name == m.name) {
                Some(o) if o.ty == m.ty && (o.literals.is_empty() || m.literals.is_empty() || o.literals == m.literals) => {
                    if o.literals.is_empty() {
                        o.literals = m.literals.clone();
                    }
                }
                Some(o) if o.ty == m.ty => {
                    o.literals.retain(|l| m.literals.contains(l));
                    if o.literals.is_empty() {
                        return Ok(Err((m.name.clone(), true)));
                    }
                }
                // `{ note?: string } & { note: string }`: what both allow.
                Some(o) => match self.objects_joined(span, o.ty, m.ty, within)?.or_else(|| self.common(o.ty, m.ty)).or_else(|| self.longer(o.ty, m.ty)).or_else(|| self.either(o.ty, m.ty)) {
                    Some(ty) => {
                        o.ty = ty;
                        if o.literals.is_empty() {
                            o.literals = m.literals.clone();
                        }
                    }
                    None => return Ok(Err((m.name.clone(), false))),
                },
                // The function comes first (`Inspector.value`).
                None if m.name == CALL => members.insert(0, m.clone()),
                None => members.push(m.clone()),
            }
        }
        Ok(Ok(members))
    }

    /// The object type with these fields. If there is none, the next compile
    /// has it, and this one fails (as `class_instance`).
    pub(super) fn shape(&self, span: Span, members: Vec<Member>) -> R<Ty> {
        self.shape_with(span, members, &HashSet::new())
    }

    /// The type of a tuple, whose members have the names `0`, `1`, ...
    pub(super) fn tuple_shape(&self, span: Span, members: Vec<Member>) -> R<Ty> {
        self.shape_named("{", span, members, &HashSet::new())
    }

    /// The same, where the methods in `chained` return the object itself.
    fn shape_with(&self, span: Span, members: Vec<Member>, chained: &HashSet<String>) -> R<Ty> {
        let begins = if tuple_members(&members) { NUMBERED } else { "{" };
        self.shape_named(begins, span, members, chained)
    }

    fn shape_named(&self, begins: &str, span: Span, members: Vec<Member>, chained: &HashSet<String>) -> R<Ty> {
        let mut name = String::from(begins);
        let mut keys = Vec::new();
        for m in &members {
            name.push(FIELD);
            name.push_str(&m.name);
            for l in &m.literals {
                name.push(LITERAL);
                name.push_str(l);
            }
            keys.push(match self.ty_key(m.ty) {
                TyKey::Fn(params, rest, _) if chained.contains(&m.name) => TyKey::Fn(params, rest, Box::new(TyKey::Plain(SELF))),
                k => k,
            });
        }
        let id = self.instance_with(span, "an object type", (name, keys))?;
        self.note_strings(id, &members);
        for m in members.iter().filter(|m| !m.given && self.takes_undefined(m.ty)) {
            self.may_be_left_out(id, &m.name);
        }
        Ok(Ty::Obj(id))
    }

    /// The fields of the shape that `shape` named `name`.
    pub(super) fn shape_members(name: &str, types: &[Ty]) -> Vec<Member> {
        let fields = name.split(FIELD).skip(1).zip(types);
        fields
            .map(|(f, ty)| {
                let mut parts = f.split(LITERAL).map(String::from);
                Member { name: parts.next().unwrap_or_default(), ty: *ty, literals: parts.collect(), strings: Vec::new(), given: false }
            })
            .collect()
    }

    pub(super) fn shape_shown(&self, members: &[Member]) -> String {
        if tuple_members(members) {
            let types: Vec<String> = members.iter().map(|m| self.tn(m.ty)).collect();
            return format!("[{}]", types.join(", "));
        }
        let fields: Vec<String> = members.iter().map(|m| format!("{}: {}", m.name, self.tn(m.ty))).collect();
        format!("{{ {} }}", fields.join("; "))
    }

    /// The fields of object type `c`, inherited ones first.
    pub(super) fn object_members(&self, c: usize, span: Span) -> R<Vec<Member>> {
        match &self.classes[c].object {
            None => self.err(span, format!("`{}` is a class, not an object type", self.classes[c].shown)),
            Some(Object::Shape(m)) => Ok(m.clone()),
            Some(Object::Decl(d)) => {
                if self.type_env.borrow().len() > 100 {
                    return self.err(span, format!("`{}` extends itself", self.classes[c].shown));
                }
                self.type_env.borrow_mut().push(self.classes[c].env.clone());
                // `add(x: T): this`
                let this = self.heir.take().unwrap_or(Ty::Obj(c));
                if let (Some(env), false) = (self.type_env.borrow_mut().last_mut(), self.in_javascript) {
                    env.entry("this".into()).or_insert(this);
                }
                let members = self.decl_members(d);
                self.type_env.borrow_mut().pop();
                members
            }
        }
    }

    /// What an interface that extends class `c` has from it: the fields, the
    /// getters, and the methods whose types are known.
    pub(super) fn class_members(&self, c: usize, span: Span) -> R<Vec<Member>> {
        let mut out = self.members_of(c, span)?;
        out.iter_mut().for_each(|m| m.given = true);
        let mut at = Some(c);
        while let Some(k) = at {
            let class = &self.classes[k];
            self.type_env.borrow_mut().push(class.env.clone());
            let own: R<Vec<(String, Ty)>> = class
                .decl
                .body
                .iter()
                .filter_map(|m| match m {
                    ast::ClassMember::Method(m) if !m.is_static && m.accessibility != Some(ast::Accessibility::Private) && m.function.type_params.is_none() => Some(m),
                    _ => None,
                })
                .filter_map(|m| {
                    let ast::PropName::Ident(key) = &m.key else { return None };
                    let ret = m.function.return_type.as_ref().map(|t| &*t.type_ann);
                    let ty = match (m.kind, ret) {
                        (ast::MethodKind::Setter, _) | (ast::MethodKind::Getter, None) => return None,
                        (ast::MethodKind::Getter, Some(t)) => self.ty(t),
                        (_, Some(t)) => self.ty(&super::desugar::fn_type(m.function.params.iter().map(|p| &p.pat), t, m.span)?),
                        (_, None) => Ok(self.fn_type(class.methods.get(&*key.sym)?.0.clone())),
                    };
                    Some(ty.map(|ty| (key.sym.to_string(), ty)))
                })
                .collect();
            self.type_env.borrow_mut().pop();
            for (name, ty) in own? {
                if !out.iter().any(|o| o.name == name) {
                    out.push(Member { name, ty, literals: Vec::new(), strings: Vec::new(), given: true });
                }
            }
            at = class.parent;
        }
        Ok(out)
    }

    fn decl_members(&self, d: &ObjectDecl) -> R<Vec<Member>> {
        let mut out: Vec<Member> = Vec::new();
        for e in d.extends {
            let ast::Expr::Ident(i) = &*e.expr else {
                return self.err(e.span, "only a named type can be extended");
            };
            // `extends Omit<Impl<T>, "a" | "b">`: the members of `Impl<T>` but these.
            let made = e.type_args.as_deref().filter(|a| Self::makes_type(&i.sym, a.params.len()) && !self.decls.contains_key(&*i.sym));
            let made = made.map(|a| ast::TsType::TsTypeRef(ast::TsTypeRef { span: e.span, type_name: ast::TsEntityName::Ident(i.clone()), type_params: Some(Box::new(a.clone())) }));
            let c = match made.map(|t| self.ty(&t)).or_else(|| self.alias(i, e.type_args.as_deref())) {
                Some(t) => match t? {
                    Ty::Obj(c) => c,
                    _ => return self.err(e.span, format!("`{}` is not an object type", i.sym)),
                },
                None => self.class_named(i, e.type_args.as_deref())?,
            };
            self.heir.set(self.type_env.borrow().last().and_then(|env| env.get("this").copied()));
            let inherited = if self.classes[c].object.is_some() { self.object_members(c, e.span) } else { self.class_members(c, e.span) };
            self.heir.set(None);
            for m in inherited? {
                if !out.iter().any(|o| o.name == m.name) {
                    out.push(m);
                }
            }
        }
        self.add_members(d.members, &mut out)?;
        Ok(out)
    }

    /// Whether interface `c` itself declares field `name` without a `?`.
    pub(super) fn required(&self, c: usize, name: &str) -> bool {
        let Some(Object::Decl(d)) = &self.classes[c].object else { return false };
        d.members.iter().any(|m| matches!(m, ast::TsTypeElement::TsPropertySignature(p) if !p.optional && matches!(&*p.key, ast::Expr::Ident(i) if *i.sym == *name)))
    }

    /// Adds what `elements` declare, over what is inherited.
    fn add_members(&self, elements: &[ast::TsTypeElement], out: &mut Vec<Member>) -> R<()> {
        let mut inherited = out.len();
        for e in elements {
            if let ast::TsTypeElement::TsCallSignatureDecl(m) = e {
                // `{ (x: number): number; label: string }`, in place of one
                // that is inherited.
                let above = out.iter().position(|o| o.name == CALL);
                let once = elements.iter().filter(|e| matches!(e, ast::TsTypeElement::TsCallSignatureDecl(_))).count() == 1;
                let (None, Some(ret), true) = (&m.type_params, &m.type_ann, once) else {
                    return self.err(m.span, "this member of an object type is not supported yet");
                };
                let call = Member { name: CALL.into(), ty: self.ts_signature(&m.params, &ret.type_ann)?, literals: Vec::new(), strings: Vec::new(), given: false };
                match above {
                    Some(i) => out[i] = call,
                    None => {
                        out.insert(0, call);
                        inherited += 1;
                    }
                }
                continue;
            }
            let mut strings = Vec::new();
            let (key, optional, ty, literals) = match e {
                ast::TsTypeElement::TsPropertySignature(p) => {
                    let Some(t) = &p.type_ann else { return self.err(p.span, "a field needs a type") };
                    // First, as its error ends a type without end.
                    let ty = self.ty(&t.type_ann)?;
                    strings = self.only_strings(&t.type_ann);
                    (&p.key, p.optional, ty, self.literals(&t.type_ann, 0))
                }
                ast::TsTypeElement::TsMethodSignature(m) => {
                    if m.type_params.is_some() {
                        let ast::Expr::Ident(k) = &*m.key else { return self.err(e.span(), "a field needs a plain name") };
                        for (name, ty) in self.member_versions(m, &k.sym)? {
                            let ty = if m.optional { self.optional(ty) } else { ty };
                            out.retain(|o| o.name != name);
                            out.push(Member { name, ty, literals: Vec::new(), strings: Vec::new(), given: false });
                        }
                        continue;
                    }
                    let Some(ret) = &m.type_ann else { return self.err(m.span, "a method needs a return type") };
                    (&m.key, m.optional, self.ts_signature(&m.params, &ret.type_ann)?, Vec::new())
                }
                e => return self.err(e.span(), "this member of an object type is not supported yet"),
            };
            let name = match &**key {
                ast::Expr::Ident(i) => i.sym.to_string(),
                _ => return self.err(e.span(), "a field needs a plain name"),
            };
            // A field of type `void` holds `undefined`, and one of type `never`
            // is only there for what reads the type.
            let ty = match e {
                ast::TsTypeElement::TsPropertySignature(p) if ty == Ty::Void && !p.type_ann.as_ref().is_some_and(|t| is_never(&t.type_ann)) => Ty::Undef,
                _ => ty,
            };
            let ty = if optional { self.optional(ty) } else { ty };
            let m = Member { name, ty, literals: if optional { Vec::new() } else { literals }, strings, given: !optional };
            match out.iter().position(|o| o.name == m.name) {
                Some(i) if i < inherited => out[i] = m,
                Some(_) => return self.err(e.span(), format!("`{}` is declared twice", m.name)),
                None => out.push(m),
            }
        }
        Ok(())
    }

    /// Gives the object type `id` its fields.
    pub(super) fn declare_object_fields(&mut self, id: usize) -> R<()> {
        let mut fields = Vec::new();
        for m in self.object_members(id, Span::default())? {
            // An int32 until a store shows otherwise, as in a class.
            let key = (self.classes[id].name.clone(), m.name.clone());
            let ty = if m.ty == Ty::Num && !self.spec.num_fields.contains(&key) { Ty::Int } else { m.ty };
            // `next: Node | null`, which some object does not have yet.
            let ty = if matches!(ty, Ty::Obj(_) | Ty::Arr(_) | Ty::Fn(_)) && self.null_names.contains(&m.name) && self.begun(id, &m.name) {
                self.union_of(vec![ty, Ty::Null, Ty::Undef])
            } else {
                ty
            };
            if !m.strings.is_empty() {
                self.classes[id].strings.insert(m.name.clone(), m.strings);
            }
            let mut literals = m.literals;
            literals.retain(|l| l != LEFT_OUT);
            if !literals.is_empty() {
                self.classes[id].literals.insert(m.name.clone(), literals);
            }
            fields.push((m.name, ty));
        }
        // Those that only a store through another type gives it.
        for (name, key) in self.spec.more_fields.get(&self.classes[id].name).cloned().unwrap_or_default() {
            if !fields.iter().any(|f| f.0 == name) {
                fields.push((name, self.key_ty(&key)));
            }
        }
        if let Some(order) = self.spec.orders.get(&self.classes[id].name) {
            // Those that no literal has come last, as a later store adds them.
            fields.sort_by_key(|(name, _)| if self.method_base(name) == CALL { 0 } else { 1 + order.iter().position(|o| o == name).unwrap_or(order.len()) });
        }
        self.classes[id].fields = fields;
        Ok(())
    }

    /// Notes the order of the fields in a literal of object type `id`. The
    /// first literal says it, and later ones only add fields to it.
    fn written(&mut self, func: &Func, id: usize, names: Vec<String>) {
        // The library's own types are written in the order that is shown.
        if self.loose_arrays(func) || self.classes[id].object.is_none() || func.name.starts_with("__") {
            return;
        }
        // One that is written again stays where it was.
        let mut seen = HashSet::new();
        let mut names: Vec<String> = names.into_iter().filter(|n| seen.insert(n.clone())).collect();
        // Names that are numbers come first, in their order.
        names.sort_by_key(|n| n.parse::<u32>().ok().filter(|i| *i != u32::MAX && i.to_string() == *n).map_or((1, 0), |i| (0, i)));
        let class = &self.classes[id].name;
        let all = self.spec.literal_orders.entry(class.clone()).or_default();
        if all.contains(&names) {
            return;
        }
        all.push(names.clone());
        let order = self.spec.orders.entry(class.clone()).or_default();
        let mut at = 0;
        for name in names {
            match order.iter().position(|o| *o == name) {
                Some(i) => at = i + 1,
                None => {
                    order.insert(at, name);
                    at += 1;
                }
            }
        }
        if all.len() > 1 {
            *order = one_order(all, std::mem::take(order));
        }
    }

    /// Whether every value of class `got` is one of object type `want`.
    pub(super) fn conforms(&self, want: usize, got: usize) -> bool {
        if self.classes[want].object.is_none() {
            return false;
        }
        // The keys of a record are no fields: `{ a?: number }` would not find
        // the `a` in it.
        let written = !self.in_javascript || self.classes[want].object.is_some() && !self.classes[want].name.starts_with(super::infer::SHAPE);
        if written && self.named(want).next().is_some() && self.record_value(Ty::Obj(got)).is_some() && self.record_value(Ty::Obj(want)).is_none() {
            return false;
        }
        // Types that name themselves: what is being shown is taken as true.
        if self.conforming.borrow().contains(&(want, got)) {
            return true;
        }
        self.conforming.borrow_mut().push((want, got));
        let ok = self.named(want).all(|(name, ty)| self.has_member(want, got, name, *ty));
        self.conforming.borrow_mut().pop();
        ok
    }

    /// Whether an object literal of type `got` can be a `want`, as far as the
    /// types of its fields tell and not which strings they hold.
    pub(super) fn fits_literal(&self, want: usize, got: usize) -> bool {
        self.classes[want].object.is_some()
            && self.classes[got].object.is_some()
            && self.named(got).all(|(n, _)| self.field(want, n).is_some())
            && self.named(want).all(|(n, t)| match self.field(got, n) {
                Some((_, g)) => self.assignable(*t, g) || self.fits_within(*t, g),
                None => self.takes_undefined(*t),
            })
    }

    /// The same for a literal in a field of that literal, where a `want` is
    /// expected: also one for a record, and an empty array.
    pub(super) fn fits_within(&self, want: Ty, got: Ty) -> bool {
        let want = self.non_nullish(want);
        match (want, got) {
            (_, Ty::Obj(g)) if self.record_value(want).is_some() => {
                let value = self.record_value(want).expect("just seen");
                matches!(self.classes[g].object, Some(Object::Shape(_))) && self.named(g).all(|(_, t)| self.assignable(value, *t) || self.fits_within(value, *t))
            }
            (Ty::Obj(w), Ty::Obj(g)) => matches!(self.classes[g].object, Some(Object::Shape(_))) && self.fits_literal(w, g),
            (Ty::Arr(w), Ty::Arr(g)) => self.is_unknown(self.elem(g)) || self.fits_within(self.elem(w), self.elem(g)),
            _ => false,
        }
    }

    /// Whether a value of object type `got` is a `want` but for a field that
    /// can hold other strings than the literals of `want`, which a cast allows:
    /// `{ kind, value } as Done` with a `kind: string`.
    pub(super) fn all_but_literals(&self, want: usize, got: usize) -> bool {
        self.classes[want].object.is_some()
            && self.named(want).next().is_some()
            && self.record_value(Ty::Obj(got)).is_none()
            && self.named(want).all(|(name, ty)| {
                let other = match (self.classes[want].literals.get(name), self.classes[got].literals.get(name)) {
                    (Some(w), Some(g)) => !g.iter().any(|l| w.contains(l)),
                    _ => false,
                };
                // `value?: T` of a class, taken as an object with a `value: T`
                let class = self.classes[got].object.is_none();
                let plain = !other && self.field(got, name).is_some_and(|(_, t)| {
                    let same = |t: Ty| t == *ty || t.numeric() && ty.numeric();
                    same(t) || class && same(self.non_nullish_undefined(t))
                });
                // An `any` is seen as what it is when it is read.
                let plain = plain || self.field(got, name).is_some_and(|(_, t)| self.is_unknown(t));
                plain || self.has_member(want, got, name, *ty)
            })
    }

    /// The type, or that of a union, that an object of the literal type `got`
    /// is but for fields that hold an `any`. Those are looked at when they are
    /// read.
    pub(super) fn fits_with_any(&self, func: &Func, want: Ty, got: Ty) -> Option<Ty> {
        let Ty::Obj(g) = got else { return None };
        let own = matches!(self.classes[g].object, Some(Object::Shape(_))) && !self.is_tuple(g) && self.record_value(got).is_none();
        if self.in_javascript || func.name.starts_with("__") || !own || self.assignable(want, got) {
            return None;
        }
        let all = if let Ty::Union(u) = want { self.members(u) } else { vec![want] };
        all.into_iter().find(|t| {
            let Ty::Obj(w) = *t else { return false };
            let of = &self.classes[w];
            of.object.is_some()
                && self.named(w).next().is_some()
                && self.record_value(*t).is_none()
                && !self.is_tuple(w)
                && self.named(w).all(|(n, ty)| self.has_member(w, g, n, *ty) || self.field(g, n).is_some_and(|f| self.is_unknown(f.1) && !of.literals.contains_key(n)))
        })
    }

    /// Whether a value of type `got` is a `want` but for fields that it may
    /// lack: `{ name?: string }` as `{ name: string }`.
    pub(super) fn fits_but_missing(&self, want: usize, got: usize) -> bool {
        let plain = |c: usize| self.record_value(Ty::Obj(c)).is_none() && !self.is_tuple(c);
        let fits = |name: &str, ty: Ty| match self.field(got, name) {
            Some((_, t)) => {
                let other = matches!((self.classes[want].literals.get(name), self.classes[got].literals.get(name)), (Some(w), Some(g)) if !g.iter().any(|l| w.contains(l)));
                !other && (self.is_unknown(t) || self.assignable(ty, t) || self.assignable(ty, self.non_nullish_undefined(t)))
            }
            None => self.has_member(want, got, name, ty),
        };
        want != got
            && self.classes[want].object.is_some()
            && plain(want)
            && plain(got)
            && !self.subclass(got, want)
            && !self.conforms(want, got)
            && self.named(want).any(|(n, _)| self.field(got, n).is_some())
            && self.named(want).all(|(n, t)| fits(n, *t))
    }

    fn has_member(&self, want: usize, got: usize, name: &str, ty: Ty) -> bool {
        // What a type has no name for asks nothing of others.
        if name == super::grown::MORE && !self.in_javascript {
            return true;
        }
        if let Some((_, t)) = self.field(got, name) {
            let literals = match (self.classes[want].literals.get(name), self.classes[got].literals.get(name)) {
                (Some(w), Some(g)) => g.iter().all(|l| w.contains(l)),
                (Some(_), None) => false,
                (None, _) => true,
            };
            return literals && (self.assignable(ty, t) || self.other_arrays(want, ty, t));
        }
        // A getter is read as a field is.
        let getter = format!("get.{name}");
        if let Some((sig, _)) = self.classes[got].methods.get(&getter) {
            return sig.infer || self.assignable(ty, sig.ret);
        }
        if let Some((_, Ty::Fn(f))) = self.field(got, &getter) {
            return self.assignable(ty, self.sig_of(f).ret);
        }
        // And a field as a getter or setter is, as in a copy of the object.
        if let (Some((get, x)), Ty::Fn(f)) = (accessor_of(name), ty) {
            if let Some((_, t)) = self.field(got, x) {
                let sig = self.sig_of(f);
                return if get { self.assignable(sig.ret, t) } else { sig.params.first().is_some_and(|p| self.assignable(t, *p)) };
            }
        }
        match (self.classes[got].methods.get(name), self.fn_member(ty)) {
            (Some((sig, def)), Some(f)) => {
                let want_of = want;
                let want = self.sig_of(f);
                let params = sig.params.iter().enumerate().all(|(i, t)| match want.params.get(i) {
                    Some(w) => self.assignable(*t, *w) || self.assignable(*w, *t) || self.other_items(want_of, *w, *t),
                    None => self.takes_undefined(*t),
                });
                // What a method without a return type gives is found later.
                // `update(): this` of a parent gives a `got` here.
                let itself = || self.method_decl(*def, name).is_some_and(super::classes::gives_this) && self.assignable(want.ret, Ty::Obj(got));
                params && (sig.infer || want.ret == Ty::Void || self.assignable(want.ret, sig.ret) || self.other_items(want_of, want.ret, sig.ret) || itself())
            }
            // It is bound when it is read.
            (Some(_), None) => !self.in_javascript && self.is_unknown(ty),
            // `{ make }` is no `{ value: unknown }`.
            (None, _) => self.takes_undefined(ty) && (self.in_javascript || !self.always_there(want, name)),
        }
    }

    /// The `any[]` of a `Field<any>`, for which a class has a `bigint[]`. It
    /// is such a field, for all but this method (`access_arm`): one of these
    /// arrays is never the other, and a copy would not get what is stored.
    fn other_items(&self, of: usize, want: Ty, got: Ty) -> bool {
        let (Ty::Arr(w), Ty::Arr(g)) = (want, got) else { return false };
        let any = |c: usize| self.classes[c].generic.as_ref().is_some_and(|(_, args)| args.iter().any(|t| self.is_unknown(*t)));
        !self.in_javascript && self.classes[of].object.is_some() && any(of) && self.is_unknown(self.elem(w)) && g >= super::typed::STORES.len()
    }

    /// Whether function type `got` is a `want` of object type `of` but for
    /// such arrays.
    fn other_arrays(&self, of: usize, want: Ty, got: Ty) -> bool {
        let (Some(w), Ty::Fn(g)) = (self.fn_member(want), got) else { return false };
        let (want, got) = (self.sig_of(w), self.sig_of(g));
        let same = |w: Ty, g: Ty| w == g || self.assignable(w, g) || self.assignable(g, w) || self.other_items(of, w, g);
        let ret = want.ret == Ty::Void || self.assignable(want.ret, got.ret) || self.other_items(of, want.ret, got.ret);
        let other = want.params.iter().zip(&got.params).any(|(w, g)| self.other_items(of, *w, *g)) || self.other_items(of, want.ret, got.ret);
        other && ret && !want.rest && !got.rest && want.this == got.this && got.params.len() <= want.params.len() && got.params.iter().zip(&want.params).all(|(g, w)| same(*w, *g))
    }

    /// Whether method `name` of class `id` takes or gives such an array where
    /// function type `f` of object type `c` has an `any[]`, and a call of it
    /// cannot do with copies.
    fn needs_same_items(&self, c: usize, f: usize, id: usize, name: &str, call: bool) -> bool {
        let Some((sig, def)) = self.classes[id].methods.get(name) else { return false };
        let want = self.sig_of(f);
        let other = |w: &Ty, g: &Ty| self.other_items(c, *w, *g) && !self.assignable(*w, *g);
        let params: Vec<usize> = (0..want.params.len().min(sig.params.len())).filter(|&i| other(&want.params[i], &sig.params[i])).collect();
        let ret = !sig.infer && other(&want.ret, &sig.ret);
        (ret || !params.is_empty()) && !(call && self.method_decl(*def, name).is_some_and(|m| self.can_copy(m, &params, ret)))
    }

    /// The code that makes a new `to` of the array `from` on the stack.
    fn copied(&self, of: usize, from: Ty, to: Ty) -> Option<String> {
        let other = self.other_items(of, from, to) || self.other_items(of, to, from);
        let n = self.take_number(to).filter(|_| other && !self.assignable(to, from))?;
        Some(format!("call $take_{n}\n"))
    }

    /// The function type in `ty`, a function or a union with one.
    fn fn_member(&self, ty: Ty) -> Option<usize> {
        match ty {
            Ty::Fn(f) => Some(f),
            Ty::Union(u) => self.members(u).into_iter().find_map(|m| if let Ty::Fn(f) = m { Some(f) } else { None }),
            _ => None,
        }
    }

    /// Records that a value of type `got` goes where `want` is expected.
    pub(super) fn flow(&self, want: Ty, got: Ty) {
        match (want, got) {
            (Ty::Obj(w), Ty::Obj(g)) if !self.subclass(g, w) => {
                self.new_flows.borrow_mut().insert((self.classes[g].name.clone(), self.classes[w].name.clone()));
            }
            (Ty::Union(u), Ty::Obj(g)) => {
                let members = self.members(u);
                if !members.iter().any(|m| matches!(m, Ty::Obj(w) if self.subclass(g, *w))) {
                    if let Some(m) = members.iter().find(|m| **m != Ty::Null && self.assignable(**m, got)) {
                        self.flow(*m, got);
                    }
                }
            }
            (Ty::Any, Ty::Obj(g)) => {
                self.new_flows.borrow_mut().insert((self.classes[g].name.clone(), ANY.into()));
            }
            // The elements can be seen as an `any` through the array.
            (_, Ty::Arr(_)) if !self.in_javascript && (want == Ty::Any || self.is_unknown(want)) => {
                let (mut todo, mut seen) = (vec![got], BTreeSet::new());
                while let Some(t) = todo.pop() {
                    match t {
                        Ty::Arr(k) if seen.insert(k) => todo.push(self.elem(k)),
                        Ty::Union(u) if !self.is_unknown(t) => todo.extend(self.members(u)),
                        Ty::Obj(g) => _ = self.new_flows.borrow_mut().insert((self.classes[g].name.clone(), ANY.into())),
                        _ => {}
                    }
                }
            }
            (Ty::Union(_) | Ty::Obj(_), Ty::Union(v)) => self.members(v).into_iter().for_each(|g| self.flow(want, g)),
            _ => {}
        }
    }

    /// The members of the union `want` that an object of the literal type `got`
    /// can be, if the strings in it tell which: what `k === "b" ? { k, n: 1 }
    /// : { k }` gives has one type, `{ k: string, n?: number }`, and goes where
    /// a `{ k: "a" } | { k: "b", n: number }` is expected.
    fn told_by_strings(&self, want: Ty, got: Ty) -> Vec<Ty> {
        let (Ty::Union(u), Ty::Obj(g), false) = (want, got, self.in_javascript) else { return Vec::new() };
        if !matches!(self.classes[g].object, Some(Object::Shape(_))) || self.is_tuple(g) || self.record_value(got).is_some() {
            return Vec::new();
        }
        let fits = |m: &Ty| {
            let Ty::Obj(w) = *m else { return false };
            let of = &self.classes[w];
            let told = of.literals.keys().any(|n| self.field(g, n).is_some() && !self.classes[g].literals.contains_key(n));
            told && of.object.is_some() && self.named(w).all(|(n, t)| self.field(g, n).is_some_and(|(_, x)| self.assignable(*t, x) || self.assignable(x, *t)))
        };
        let fit: Vec<Ty> = self.members(u).into_iter().filter(fits).collect();
        // Each of its fields is one of them, or can be missing.
        let known = |n: &str| fit.iter().any(|m| matches!(m, Ty::Obj(w) if self.field(*w, n).is_some()));
        if self.named(g).all(|(n, _)| known(n)) { fit } else { Vec::new() }
    }

    /// Whether each type that a `got` can be of is one of the union `want`, or
    /// can be as far as the strings in it tell.
    pub(super) fn fits_by_strings(&self, want: Ty, got: Ty) -> bool {
        let fits = |g: Ty| self.assignable(want, g) || !self.told_by_strings(want, g).is_empty();
        match got {
            Ty::Union(v) => self.members(v).into_iter().all(fits),
            _ => fits(got),
        }
    }

    /// Takes a `got` as the union `want`, which it is only as far as the
    /// strings in it tell. `false` if it cannot be one.
    pub(super) fn flow_by_strings(&self, want: Ty, got: Ty) -> bool {
        if !self.fits_by_strings(want, got) {
            return false;
        }
        for g in if let Ty::Union(v) = got { self.members(v) } else { vec![got] } {
            if self.assignable(want, g) {
                self.flow(want, g);
            } else {
                self.told_by_strings(want, g).into_iter().for_each(|w| self.flow(w, g));
            }
        }
        true
    }

    /// Whether values of other classes go where object type `c` is expected.
    pub(super) fn open(&self, c: usize) -> bool {
        self.classes[c].object.is_some() && self.flow_sources().contains_key(&self.classes[c].name)
    }

    pub(super) fn any_open(&self) -> bool {
        self.spec.flows.iter().any(|(_, to)| to != ANY)
    }

    /// The classes whose objects a value of type `unknown` can be, as far as
    /// `flow` was told, and those of what such an object holds.
    fn in_unknown(&self) -> std::rc::Rc<BTreeSet<usize>> {
        // It is asked for by each type that is taken.
        let now = (self.classes.len(), self.arrays.borrow().len(), self.unions.borrow().len());
        if let Some((_, known)) = self.known_unknown.borrow().as_ref().filter(|(of, _)| *of == now) {
            return known.clone();
        }
        let mut out = BTreeSet::new();
        let mut todo: Vec<Ty> = self.spec.flows.iter().filter(|(_, to)| to == ANY).filter_map(|(from, _)| self.class_ids.get(from)).map(|c| Ty::Obj(*c)).collect();
        let mut arrays = BTreeSet::new();
        while let Some(t) = todo.pop() {
            match t {
                Ty::Obj(c) if out.insert(c) => {
                    todo.extend(self.named(c).map(|f| f.1));
                    todo.extend(self.implementers(c).into_iter().map(Ty::Obj));
                }
                Ty::Arr(k) if arrays.insert(k) => todo.push(self.elem(k)),
                Ty::Union(u) => todo.extend(self.members(u)),
                _ => {}
            }
        }
        let out = std::rc::Rc::new(out);
        *self.known_unknown.borrow_mut() = Some((now, out.clone()));
        out
    }

    /// Whether an object of type `c` can be an `unknown`.
    pub(super) fn is_in_unknown(&self, c: usize) -> bool {
        self.in_unknown().contains(&c)
    }

    /// `x as Point` of an `unknown`: the objects of other types that have what
    /// a `Point` has are taken as they are, not copied.
    pub(super) fn flow_unknown(&self, want: usize) {
        if self.spec.copies || self.in_javascript || self.classes[want].object.is_none() || self.is_tuple(want) || self.record_value(Ty::Obj(want)).is_some() || self.named(want).next().is_none() {
            return;
        }
        // `{ text?: string }` could be nearly any object, but a copy would lose
        // what a class has a getter or method for.
        let loose = self.named(want).all(|f| self.takes_undefined(f.1));
        for &c in self.in_unknown().iter() {
            let method = |n: &str| self.field(c, n).is_none() && self.classes[c].methods.contains_key(n);
            let hides = self.named(want).any(|(n, t)| method(n) && self.fn_member(*t).is_none());
            if loose && !self.named(want).any(|(n, _)| method(n) || self.has_accessor(c, &format!("get.{n}"))) {
                continue;
            }
            if c != want && !hides && !self.classes[c].name.starts_with("__") && !self.is_tuple(c) && self.record_value(Ty::Obj(c)).is_none() && self.conforms(want, c)
                // What it cannot hold is stored in a copy. Whether that is done
                // to a method shows later (`access_arm`), which then copies too.
                && self.named(want).all(|(n, _)| self.field(c, n).is_some() || method(n) || self.has_accessor(c, &format!("set.{n}")) || !self.stored_names.contains(n))
            {
                self.flow(Ty::Obj(want), Ty::Obj(c));
                self.new_flows.borrow_mut().insert(shared());
            }
        }
    }

    fn need(&self, a: Access) {
        self.accesses.borrow_mut().insert(a);
    }

    fn access_name(&self, a: Access) -> String {
        let name = |c: usize, f: usize| format!("{}_{}", self.classes[c].name, self.classes[c].fields[f - 1].0);
        match a {
            Access::Get(c, f) => format!("$get_{}", name(c, f)),
            Access::Set(c, f) => format!("$set_{}", name(c, f)),
            Access::Call(c, f) => format!("$call_{}", name(c, f)),
            Access::Is(c) => format!("$is_{}", self.classes[c].name),
        }
    }

    /// Calls the function for `a` of an open type.
    fn call_access(&self, a: Access) -> String {
        self.need(a);
        format!("call {}", self.access_name(a))
    }

    /// The code that reads, or stores in, field `idx` of the `c` on the stack.
    pub(super) fn get_field(&self, c: usize, idx: usize) -> String {
        // Who reads the table knows that the object is of this very type.
        if idx > 0 && self.open(c) && self.classes[c].fields.get(idx - 1).is_some_and(|f| f.0 == super::grown::MORE) {
            return format!("ref.cast (ref ${})\nstruct.get ${} {idx}", self.cname(c), self.cname(c));
        }
        if self.open(c) { self.call_access(Access::Get(c, idx)) } else { format!("struct.get ${} {idx}", self.cname(c)) }
    }

    pub(super) fn set_field(&self, c: usize, idx: usize) -> String {
        if self.open(c) { self.call_access(Access::Set(c, idx)) } else { format!("struct.set ${} {idx}", self.cname(c)) }
    }

    /// Whether nothing extends class `c`.
    pub(super) fn last(&self, c: usize) -> bool {
        self.leaf(c)
    }

    /// Whether the object in local `x`, one of `kinds`, is a `c`. One of
    /// another kind that a cast takes as a `c` is none.
    pub(super) fn is_kind(&self, x: &str, c: usize, kinds: &[usize]) -> String {
        let mut out = format!("local.get {x}\n{}", self.is_class(c));
        for &k in kinds.iter().filter(|&&k| k != c && self.classes[k].object.is_some()) {
            if self.spec.flows.contains(&(self.classes[k].name.clone(), self.classes[c].name.clone())) {
                let _ = write!(out, "\nlocal.get {x}\nref.test (ref ${})\ni32.eqz\ni32.and", self.cname(k));
            }
        }
        out
    }

    /// Whether the `eqref` on the stack is a value of class `c`.
    pub(super) fn is_class(&self, c: usize) -> String {
        let c = self.wasm_class(c);
        if self.open(c) || !self.last(c) { self.call_access(Access::Is(c)) } else { format!("ref.test (ref ${})", self.cname(c)) }
    }

    /// `obj.method(args)` on an open type whose field `idx`, of type `f`, is
    /// the method, with `obj` on the stack.
    pub(super) fn open_call(&mut self, func: &mut Func, c: &ast::CallExpr, cid: usize, idx: usize, f: usize) -> R<Ty> {
        let sig = self.sig_of(f);
        self.args(func, c.span, &c.args, &sig.params, sig.rest, String::new())?;
        func.emit(&self.call_access(Access::Call(cid, idx)));
        self.impure(func);
        Ok(sig.ret)
    }

    /// The classes of `Spec::flows` by where they go.
    fn flow_sources(&self) -> &std::collections::HashMap<String, Vec<String>> {
        self.flow_sources.get_or_init(|| {
            let mut all: std::collections::HashMap<String, Vec<String>> = Default::default();
            self.spec.flows.iter().for_each(|(from, to)| all.entry(to.clone()).or_default().push(from.clone()));
            all
        })
    }

    /// The classes whose instances can be where object type `c` is expected.
    pub(super) fn implementers(&self, c: usize) -> BTreeSet<usize> {
        let (mut seen, mut todo, mut out) = (BTreeSet::new(), vec![c], BTreeSet::new());
        while let Some(c) = todo.pop() {
            if !seen.insert(c) {
                continue;
            }
            if self.classes[c].object.is_none() {
                out.extend((0..self.classes.len()).filter(|&k| self.classes[k].object.is_none() && !self.classes[k].decl.is_abstract && self.subclass(k, c)));
                continue;
            }
            let name = &self.classes[c].name;
            if self.spec.made.contains(name) {
                out.insert(c);
            }
            todo.extend(self.flow_sources().get(name).into_iter().flatten().filter_map(|from| self.class_ids.get(from)));
        }
        out
    }

    /// The code that turns the `from` on the stack into a `to`. What only an
    /// unsound program can get wrong traps.
    pub(super) fn convert(&self, from: Ty, to: Ty) -> String {
        match (from, to) {
            _ if from == to => String::new(),
            (Ty::Int, Ty::Num) => "f64.convert_i32_s\n".into(),
            (Ty::Num, Ty::Int) => "i32.trunc_sat_f64_s\n".into(),
            (Ty::Num, Ty::Opt) => "call $opt_of\n".into(),
            (Ty::Int, Ty::Opt) => "f64.convert_i32_s\n".into(),
            (Ty::Undef, Ty::Opt) => format!("drop\n{}\n", super::opt::UNDEFINED),
            // `ok?: (e: A) => boolean` read as `ok?: (e: A | B) => boolean`.
            (Ty::Union(u), Ty::Union(w)) if !self.in_javascript => {
                let to = self.members(w);
                let Some(want) = to.iter().find_map(|t| if let Ty::Fn(f) = t { Some(*f) } else { None }) else { return String::new() };
                let mut out = String::new();
                for t in self.members(u) {
                    let Ty::Fn(got) = t else { continue };
                    if !to.contains(&t) {
                        self.adapt(want, got);
                        self.adapters_in.borrow_mut().insert((want, got));
                        let _ = writeln!(out, "call $adapt_in_{want}_{got}");
                    }
                }
                out
            }
            (Ty::Union(_), Ty::Union(_)) => String::new(),
            (Ty::Obj(_), _) if self.promise_goes(to, from).is_some() => self.promise_as(self.promise_goes(to, from).expect("just checked")),
            // `get(a: A)` read as `get?: (a: A, b: B) => R`.
            (Ty::Fn(_), Ty::Union(w)) if !self.in_javascript => {
                let to = self.members(w);
                let want = to.iter().copied().find(|t| matches!(t, Ty::Fn(_)) && self.assignable(*t, from));
                want.filter(|_| !to.contains(&from)).map_or(String::new(), |t| self.convert(from, t))
            }
            // A `Stack<T>`, which extends `Array<T>`, as a `string | T[]`.
            (Ty::Obj(c), Ty::Union(w))
                if self.list_of(from).is_some_and(|(_, items)| self.members(w).contains(&items)) && !self.is_unknown(to) && !self.members(w).iter().any(|t| matches!(t, Ty::Obj(_)) && self.assignable(*t, from)) =>
            {
                let (i, items) = self.list_of(from).expect("just checked");
                format!("{}\n{}", self.get_field(c, i), self.convert(items, to))
            }
            (from, Ty::Union(_)) => unions::to_union_code(from).into(),
            (Ty::Union(_), to) => {
                let mut f = Func::new("", Kind::Plain, Ty::Void);
                self.from_union(&mut f, to);
                f.code
            }
            (Ty::Fn(g), Ty::Fn(w)) => {
                self.adapt(w, g);
                format!("call $adapt_{w}_{g}\n")
            }
            (Ty::Obj(_), Ty::Fn(_)) if self.call_field(from).is_some() => {
                let (c, idx, f) = self.call_field(from).expect("just checked");
                format!("{}\n{}", self.get_field(c, idx), self.convert(Ty::Fn(f), to))
            }
            (Ty::Obj(c), Ty::Arr(_)) if self.list_of(from).is_some() => format!("{}\n", self.get_field(c, self.list_of(from).expect("just checked").0)),
            (Ty::Obj(a), Ty::Obj(b)) if !self.open(b) && !self.subclass(a, b) => format!("ref.cast {}\n", self.wt(to)),
            // A `(b: boolean) => void` that is taken for a `(n: number) =>
            // void`: calling it with a number is an error of the program.
            (Ty::Num | Ty::Int | Ty::Opt | Ty::Bool, _) | (_, Ty::Num | Ty::Int | Ty::Opt | Ty::Bool) if from != Ty::Void && to != Ty::Void && self.wt(from) != self.wt(to) => "unreachable\n".into(),
            // The same for a function that gives a string where one that gives
            // an array is wanted, in an adapter that nothing calls.
            (Ty::Arr(_), Ty::Arr(_)) if self.wt(from) != self.wt(to) => "unreachable\n".into(),
            (Ty::Obj(_) | Ty::Arr(_) | Ty::Str | Ty::Fn(_), Ty::Obj(_) | Ty::Arr(_) | Ty::Str | Ty::Fn(_)) if std::mem::discriminant(&from) != std::mem::discriminant(&to) => "unreachable\n".into(),
            _ => String::new(),
        }
    }

    /// The functions for the open types' fields and methods, which look at
    /// the class index of what they are given.
    pub(super) fn access_funcs(&mut self) -> R<String> {
        let mut out = String::new();
        let all = self.accesses.borrow().clone();
        for a in all {
            let name = self.access_name(a);
            let (c, params, result) = match a {
                Access::Get(c, f) => (c, Vec::new(), self.classes[c].fields[f - 1].1),
                Access::Set(c, f) => (c, vec![self.classes[c].fields[f - 1].1], Ty::Void),
                Access::Call(c, f) => {
                    let sig = self.sig_of(self.fn_member(self.classes[c].fields[f - 1].1).expect("a method"));
                    (c, sig.params, sig.ret)
                }
                Access::Is(c) => (c, Vec::new(), Ty::Bool),
            };
            let _ = write!(out, "(func {name} (param $o {})", if matches!(a, Access::Is(_)) { "eqref" } else { "(ref null $O)" });
            for (i, t) in params.iter().enumerate() {
                let _ = write!(out, " (param $a{i} {})", self.wt(*t));
            }
            if result != Ty::Void {
                let _ = write!(out, " (result {})", self.wt(result));
            }
            out.push_str("\n(local $id i32)\n");
            if let (Access::Is(_), false) = (a, self.open(c)) {
                // Whether a value is of a class that others extend can be a
                // call into the runtime. Of one that has none, it is a
                // comparison of two numbers, so these go first, and those that
                // are no objects.
                const MOST: usize = 8;
                let mut last: Vec<usize> = (0..self.classes.len()).filter(|&k| k != c && self.subclass(k, c) && self.last(k)).collect();
                self.likely_first(&mut last);
                let case = |out: &mut String, t: &str, is: u32| {
                    let _ = writeln!(out, "(if (ref.test (ref {t}) (local.get $o)) (then (return (i32.const {is}))))");
                };
                last.iter().take(MOST).for_each(|&k| case(&mut out, &format!("${}", self.cname(k)), 1));
                if !self.unions.borrow().is_empty() {
                    ["$Num", "$S", "$Und"].iter().for_each(|t| case(&mut out, t, 0));
                }
                if self.has_closures() {
                    case(&mut out, "$CL", 0);
                }
                let _ = writeln!(out, "(ref.test (ref ${}) (local.get $o)))", self.cname(c));
                continue;
            }
            let mut ids = self.implementers(c);
            if let Access::Is(_) = a {
                // One that takes a boolean goes where a `{ w(v: any): void }`
                // is, and this goes where one that takes a number is. The
                // first is still none that takes a number.
                if !self.in_javascript {
                    let name = &self.classes[c].name;
                    let direct = |id: usize| id == c || self.spec.flows.contains(&(self.classes[id].name.clone(), name.clone()));
                    ids.retain(|&id| self.classes[id].object.is_none() || direct(id) || self.conforms(c, id));
                }
                out.push_str("block $is (result (ref $O))\nlocal.get $o\nbr_on_cast $is eqref (ref $O)\ndrop\ni32.const 0\nreturn\nend\nstruct.get $O 0");
                let _ = writeln!(out, "{}\nlocal.set $id\ni32.const 0", self.class_number());
                for id in ids {
                    let _ = writeln!(out, "local.get $id\ni32.const {id}\ni32.eq\ni32.or");
                }
                out.push_str(")\n");
                continue;
            }
            let _ = writeln!(out, "local.get $o\nstruct.get $O 0{}\nlocal.set $id", self.class_number());
            // Classes that share the code go together.
            let mut arms: Vec<(String, Vec<usize>)> = Vec::new();
            let mut locals = String::new();
            for id in ids {
                let code = self.access_arm(a, id, &params, result, &mut locals)?;
                match arms.iter_mut().find(|(c, _)| *c == code) {
                    Some((_, ids)) => ids.push(id),
                    None => arms.push((code, vec![id])),
                }
            }
            // Locals come first.
            let at = out.rfind("(local $id i32)\n").expect("written above");
            out.insert_str(at, &locals);
            for (code, ids) in &arms {
                for (i, id) in ids.iter().enumerate() {
                    let _ = writeln!(out, "local.get $id\ni32.const {id}\ni32.eq");
                    if i > 0 {
                        out.push_str("i32.or\n");
                    }
                }
                let _ = write!(out, "if\n{code}return\nend\n");
            }
            out.push_str("unreachable)\n");
        }
        Ok(out)
    }

    /// The call of getter or setter `name` of class `id`, which takes a
    /// `given` and has to give a `want`.
    fn accessor_arm(&mut self, id: usize, name: &str, given: Option<Ty>, want: Ty, locals: &mut String) -> R<String> {
        self.infer_method(id, name)?;
        let (mut s, sig, call) = if let Some((sig, d)) = self.classes[id].methods.get(name).cloned() {
            (format!("local.get $o\nref.cast (ref ${})\n", self.cname(d)), sig, format!("call $m_{}_{}\n", self.classes[d].name, super::names::inside(&name)))
        } else {
            let Some((idx, Ty::Fn(f))) = self.field(id, name) else { unreachable!("there is one") };
            let t = format!("$fn{f}");
            if !locals.contains(&format!("(local {t} ")) {
                let _ = writeln!(locals, "(local {t} (ref null $CL))");
            }
            let mut call = format!("local.get {t}\nstruct.get $CL 0\ncall_indirect $fns (type $FT{f})\n");
            if self.takes_this() {
                self.wanted.borrow_mut().insert("__giveThis".into());
                call.insert_str(0, &format!("local.get {t}\nlocal.get $o\ncall $f___giveThis\n"));
            }
            let cn = self.cname(id);
            (format!("local.get $o\nref.cast (ref ${cn})\nstruct.get ${cn} {idx}\nlocal.tee {t}\n"), self.sig_of(f), call)
        };
        if let (Some(got), Some(&t)) = (given, sig.params.first()) {
            if super::leaves_int(t, got) {
                let key = format!("{}.{name}", self.classes[self.method_root(id, name)].name);
                self.spec.num_params.insert((key, 0));
            }
            if self.assignable(t, got) {
                self.flow(t, got);
            }
            let _ = write!(s, "local.get $a0\n{}", self.convert(got, t));
        }
        s.push_str(&call);
        if want != Ty::Void {
            self.flow(want, sig.ret);
            s.push_str(&self.convert(sig.ret, want));
        } else if sig.ret != Ty::Void {
            s.push_str("drop\n");
        }
        Ok(s)
    }

    /// `$bound_<C>_<m>`, which gives method `name` of an instance of class `c`
    /// as a function that calls it on this instance.
    fn bound_method(&mut self, c: usize, name: &str) -> R<Ty> {
        if let Some(&(ty, _)) = self.bound.get(&(c, name.to_string())) {
            return Ok(ty);
        }
        self.infer_method(c, name)?;
        let own = format!("$bound_{}_{name}", self.classes[c].name);
        let mut func = super::Func::new(&own, super::Kind::Plain, Ty::Void);
        func.scopes.push(HashMap::new());
        func.emit("local.get $o");
        let ty = self.method_value(&mut func, swc_common::DUMMY_SP, c, name)?;
        func.ret = ty;
        let code = self.render("", &own[1..], &[("$o".to_string(), Ty::Obj(c))], &func);
        self.lifted.push(code);
        self.bound.insert((c, name.to_string()), (ty, self.lifted.len()));
        let decl = self.classes[c].methods.get(name).and_then(|(_, d)| self.method_decl(*d, name));
        if let (Ty::Fn(f), Some(d)) = (ty, decl) {
            self.note_value(d, f);
        }
        Ok(ty)
    }

    /// The code for a function of type `f` that throws. It stands for `name` of
    /// an object that is seen as an `open`, for which there is none: a copy of
    /// all of its fields reads it too, though nothing calls it.
    fn refused(&mut self, f: usize, name: &str, open: &str) -> R<String> {
        let own = format!("$refused_{f}_{}", self.lit_index(name.encode_utf16().collect()));
        if self.refusals.insert(own.clone()) {
            let mut func = super::Func::new(&own, super::Kind::Plain, Ty::Fn(f));
            func.scopes.push(HashMap::new());
            let span = swc_common::DUMMY_SP;
            let text = super::records::text(&format!("`{name}` has arrays of other elements than that of `{open}`, and cannot be called as that yet"), span);
            let args = vec![super::records::arg(text)];
            self.wanted.borrow_mut().insert("__refused".into());
            self.library.insert("__refused".into());
            self.spec.impure.insert("__refused".into());
            let call = ast::Expr::Call(ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(super::records::ident("__refused", span))), args, ..Default::default() });
            let body = ast::FunctionBody { span, stmts: vec![ast::Stmt::Expr(ast::ExprStmt { span, expr: Box::new(call) }), ast::Stmt::Throw(ast::ThrowStmt { span, arg: Box::new(ast::Expr::Lit(ast::Lit::Null(ast::Null { span }))) })], ..Default::default() };
            let arrow = ast::ArrowExpr { body: Box::new(ast::ArrowFunctionBody::FunctionBody(body)), ..Default::default() };
            let got = self.expr_hint(&mut func, &ast::Expr::Arrow(arrow), Some(Ty::Fn(f)))?;
            func.emit(&self.convert(got, Ty::Fn(f)));
            let code = self.render("", &own[1..], &[], &func);
            self.lifted.push(code);
        }
        Ok(format!("call {own}\n"))
    }

    /// What `a` does with a value of class `id`.
    fn access_arm(&mut self, a: Access, id: usize, params: &[Ty], result: Ty, locals: &mut String) -> R<String> {
        let (Access::Get(c, f) | Access::Set(c, f) | Access::Call(c, f)) = a else { unreachable!() };
        let (name, want) = self.classes[c].fields[f - 1].clone();
        let own = self.field(id, &name);
        // The class that first has the field, so its subclasses share the code.
        let cast = |this: &Self, idx: usize| {
            let mut k = id;
            while let Some(p) = this.classes[k].parent.filter(|&p| this.classes[p].fields.len() >= idx) {
                k = p;
            }
            (format!("local.get $o\nref.cast (ref ${})\n", this.cname(k)), this.cname(k))
        };
        let shown = self.classes[id].shown.clone();
        let open = self.classes[c].shown.clone();
        if let (Access::Get(..) | Access::Call(..), None, Some(m)) = (a, own, self.fn_member(want)) {
            if self.needs_same_items(c, m, id, &name, true) {
                if let Access::Get(..) = a {
                    return Ok(format!("{}{}", self.refused(m, &name, &open)?, self.convert(Ty::Fn(m), want)));
                }
                return Err(format!("`{name}` of `{shown}` has arrays of other elements than that of `{open}`, and cannot be used as that yet"));
            }
        }
        match a {
            Access::Get(..) | Access::Call(..) if own.is_some_and(|(_, ty)| !self.assignable(want, ty) && self.other_arrays(c, want, ty)) => {
                let Some((idx, ty)) = own else { unreachable!("just looked at") };
                let f = self.fn_member(want).expect("just looked at");
                if matches!(ty, Ty::Fn(g) if !self.plain_function(g)) {
                    if let Access::Get(..) = a {
                        return Ok(format!("{}{}", self.refused(f, &name, &open)?, self.convert(Ty::Fn(f), want)));
                    }
                    return Err(format!("`{name}` of `{shown}` has arrays of other elements than that of `{open}`, and cannot be used as that yet"));
                }
                let n = self.take_number(Ty::Fn(f)).expect("a function needs one");
                let (obj, cn) = cast(self, idx);
                let mut s = format!("{obj}struct.get ${cn} {idx}\ncall $take_{n}\n");
                if let Access::Get(..) = a {
                    s.push_str(&self.convert(Ty::Fn(f), want));
                    return Ok(s);
                }
                let t = format!("$fn{f}");
                if !locals.contains(&format!("(local {t} ")) {
                    let _ = writeln!(locals, "(local {t} (ref null $CL))");
                }
                let _ = writeln!(s, "local.tee {t}");
                for i in 0..params.len() {
                    let _ = writeln!(s, "local.get $a{i}");
                }
                if self.takes_this() {
                    self.wanted.borrow_mut().insert("__giveThis".into());
                    let _ = writeln!(s, "local.get {t}\nlocal.get $o\ncall $f___giveThis");
                }
                let _ = writeln!(s, "local.get {t}\nstruct.get $CL 0\ncall_indirect $fns (type $FT{f})");
                Ok(s)
            }
            Access::Get(..) => match own {
                Some((idx, ty)) => {
                    if super::leaves_int(want, ty) {
                        self.demote_field(c, f);
                    }
                    self.flow(want, ty);
                    let (obj, cn) = cast(self, idx);
                    // One that is not there yet, read as an optional one.
                    let to = match want {
                        Ty::Opt if ty == Ty::Num && self.begun(id, &name) => String::new(),
                        Ty::Union(_) if !matches!(ty, Ty::Union(_)) && self.begun(id, &name) => Self::begun_code(ty).into(),
                        _ => self.convert(ty, want),
                    };
                    Ok(format!("{obj}struct.get ${cn} {idx}\n{to}"))
                }
                None if self.classes[id].methods.contains_key(&name) && self.is_unknown(want) => {
                    let ty = self.bound_method(id, &name)?;
                    let (cn, own) = (self.cname(id), self.classes[id].name.clone());
                    Ok(format!("local.get $o\nref.cast (ref ${cn})\ncall $bound_{own}_{name}\n{}", self.convert(ty, want)))
                }
                None if self.classes[id].methods.contains_key(&name) => {
                    // `s.transform?.(m)` with `transform?(m: M): S`.
                    let Some(f) = self.fn_member(want) else {
                        return Err(format!("`{name}` is a method of `{shown}`, and cannot be read as a value of `{open}` yet"));
                    };
                    let ty = self.bound_method(id, &name)?;
                    let (cn, own) = (self.cname(id), self.classes[id].name.clone());
                    // One that copies the arrays, as an `unknown` that is
                    // taken as such a function does.
                    let copies = self.needs_same_items(c, f, id, &name, false);
                    if let Some(n) = self.take_number(Ty::Fn(f)).filter(|_| copies) {
                        return Ok(format!("local.get $o\nref.cast (ref ${cn})\ncall $bound_{own}_{name}\ncall $take_{n}\n{}", self.convert(Ty::Fn(f), want)));
                    }
                    self.flow(Ty::Fn(f), ty);
                    Ok(format!("local.get $o\nref.cast (ref ${cn})\ncall $bound_{own}_{name}\n{}{}", self.convert(ty, Ty::Fn(f)), self.convert(Ty::Fn(f), want)))
                }
                None if self.has_accessor(id, &format!("get.{name}")) => self.accessor_arm(id, &format!("get.{name}"), None, want, locals),
                // A cast said that it is there.
                None if matches!(want, Ty::Arr(_) | Ty::Obj(_) | Ty::Fn(_)) => Ok("unreachable\n".into()),
                None => Ok(format!("global.get $undef\n{}", self.convert(Ty::Undef, want))),
            },
            Access::Set(..) => match own {
                Some((idx, ty)) => {
                    if super::leaves_int(ty, want) {
                        self.demote_field(id, idx);
                    }
                    if self.assignable(ty, want) {
                        self.flow(ty, want);
                    }
                    let (obj, cn) = cast(self, idx);
                    Ok(format!("{obj}local.get $a0\n{}struct.set ${cn} {idx}\n", self.convert(want, ty)))
                }
                None if self.has_accessor(id, &format!("set.{name}")) => self.accessor_arm(id, &format!("set.{name}"), Some(want), Ty::Void, locals),
                // JavaScript throws there.
                None if self.has_accessor(id, &format!("get.{name}")) => Ok("unreachable\n".into()),
                // The next compile has it.
                None if (self.classes[id].object.is_some() || !self.classes[id].name.starts_with("__") && self.takes_undefined(want))
                    && !self.classes[id].methods.contains_key(&name)
                    && !self.in_javascript
                    && !self.is_tuple(id)
                    && self.record_value(Ty::Obj(id)).is_none() =>
                {
                    let class = self.classes[id].name.clone();
                    let key = self.ty_key(self.optional(want));
                    self.spec.left_out.insert((class.clone(), name.clone()));
                    self.spec.more_fields.entry(class).or_default().insert(name, key);
                    Ok("unreachable\n".into())
                }
                None => Err(format!("`{open}.{name}` is assigned, but `{shown}` has no such field")),
            },
            Access::Call(..) => {
                if let Some((idx, ty)) = own {
                    let Some(g) = self.fn_member(ty) else {
                        return Err(format!("`{name}` of `{shown}` is not a function"));
                    };
                    let (obj, cn) = cast(self, idx);
                    let f = self.fn_member(want).expect("a method");
                    let callee = format!("{}{}", self.convert(ty, Ty::Fn(g)), self.convert(Ty::Fn(g), Ty::Fn(f)));
                    let t = format!("$fn{f}");
                    if !locals.contains(&format!("(local {t} ")) {
                        let _ = writeln!(locals, "(local {t} (ref null $CL))");
                    }
                    let mut s = format!("{obj}struct.get ${cn} {idx}\n{callee}local.tee {t}\n");
                    for i in 0..params.len() {
                        let _ = writeln!(s, "local.get $a{i}");
                    }
                    if self.takes_this() {
                        self.wanted.borrow_mut().insert("__giveThis".into());
                        let _ = writeln!(s, "local.get {t}\nlocal.get $o\ncall $f___giveThis");
                    }
                    let _ = writeln!(s, "local.get {t}\nstruct.get $CL 0\ncall_indirect $fns (type $FT{f})");
                    return Ok(s);
                }
                if let Some((get, idx, ty)) = accessor_of(&name).and_then(|(get, x)| self.field(id, x).map(|f| (get, f.0, f.1))) {
                    let (obj, cn) = cast(self, idx);
                    return Ok(match params.first() {
                        None if get => {
                            self.flow(result, ty);
                            format!("{obj}struct.get ${cn} {idx}\n{}", self.convert(ty, result))
                        }
                        Some(&given) if !get => {
                            if super::leaves_int(ty, given) {
                                self.demote_field(id, idx);
                            }
                            self.flow(ty, given);
                            format!("{obj}local.get $a0\n{}struct.set ${cn} {idx}\n", self.convert(given, ty))
                        }
                        _ => "unreachable\n".into(),
                    });
                }
                if let (false, Some(f)) = (self.classes[id].methods.contains_key(&name), self.fn_member(want).filter(|_| self.has_accessor(id, &format!("get.{name}")))) {
                    // The function that a getter gives.
                    let get = self.accessor_arm(id, &format!("get.{name}"), None, Ty::Fn(f), locals)?;
                    let t = format!("$got{f}");
                    if !locals.contains(&format!("(local {t} ")) {
                        let _ = writeln!(locals, "(local {t} (ref null $CL))");
                    }
                    let mut s = format!("{get}\nlocal.tee {t}\n");
                    for i in 0..params.len() {
                        let _ = writeln!(s, "local.get $a{i}");
                    }
                    if self.takes_this() {
                        self.wanted.borrow_mut().insert("__giveThis".into());
                        let _ = writeln!(s, "local.get {t}\nlocal.get $o\ncall $f___giveThis");
                    }
                    let _ = writeln!(s, "local.get {t}\nstruct.get $CL 0\ncall_indirect $fns (type $FT{f})");
                    return Ok(s);
                }
                let Some((sig, d)) = self.classes[id].methods.get(&name).cloned() else {
                    // An optional method that is not there; the call was guarded.
                    return Ok("unreachable\n".into());
                };
                let key = format!("{}.{name}", self.classes[self.method_root(id, &name)].name);
                let mut s = format!("local.get $o\nref.cast (ref ${})\n", self.cname(d));
                for (i, t) in sig.params.iter().enumerate() {
                    let Some(got) = params.get(i) else {
                        if !self.takes_undefined(*t) && self.wt(*t) != "eqref" {
                            // A class that only looks like the interface.
                            return Ok("unreachable\n".into());
                        }
                        s.push_str(self.undefined_of(*t));
                        s.push('\n');
                        continue;
                    };
                    if super::leaves_int(*t, *got) {
                        self.spec.num_params.insert((key.clone(), i));
                    }
                    if self.assignable(*t, *got) {
                        self.flow(*t, *got);
                    }
                    let copy = self.copied(c, *got, *t);
                    let _ = write!(s, "local.get $a{i}\n{}", copy.unwrap_or_else(|| self.convert(*got, *t)));
                }
                let _ = writeln!(s, "call $m_{}_{}", self.classes[d].name, super::names::inside(&name));
                match (result, sig.ret) {
                    (Ty::Void, Ty::Void) => {}
                    (Ty::Void, _) => s.push_str("drop\n"),
                    (_, Ty::Void) => s.push_str("global.get $undef\n"),
                    (r, t) => {
                        self.flow(r, t);
                        s.push_str(&self.copied(c, t, r).unwrap_or_else(|| self.convert(t, r)));
                    }
                }
                Ok(s)
            }
            Access::Is(_) => unreachable!(),
        }
    }

    /// Whether object literal `o` can be a value of object type `c`.
    pub(super) fn literal_fits(&self, o: &ast::ObjectLit, c: usize) -> bool {
        let class = &self.classes[c];
        if class.object.is_none() {
            return false;
        }
        let (mut names, mut spread) = (Vec::new(), false);
        for p in &o.props {
            let p = match p {
                ast::PropOrSpread::Spread(_) => {
                    spread = true;
                    continue;
                }
                ast::PropOrSpread::Prop(p) => p,
            };
            let (name, value) = match &**p {
                ast::Prop::Shorthand(i) => (Some(i.sym.to_string()), None),
                ast::Prop::KeyValue(kv) => (prop_name(&kv.key), literal_text(&kv.value)),
                ast::Prop::Method(m) => (prop_name(&m.key), None),
                _ => (None, None),
            };
            let Some(name) = name else { return false };
            let ok = |ls: &Vec<String>| value.as_ref().is_none_or(|v| ls.contains(v));
            if self.field(c, &name).is_none() || !class.literals.get(&name).is_none_or(ok) {
                return false;
            }
            names.push(name);
        }
        spread || class.fields.iter().all(|(f, t)| names.contains(f) || self.takes_undefined(*t))
    }

    /// `{ ...x, a: 1 }` as a member of union `u`: the one that `x` is.
    pub(super) fn spread_member(&mut self, func: &mut Func, o: &ast::ObjectLit, u: usize) -> R<Option<Ty>> {
        let Some(ast::PropOrSpread::Spread(s)) = o.props.first() else { return Ok(None) };
        let all = self.members(u);
        let (from, code) = self.aside(func, &s.expr)?;
        let of = match from {
            Ty::Obj(c) if all.contains(&from) && self.literal_fits(o, c) => return self.object_lit(func, o, Some(from)).map(Some),
            Ty::Union(f) => self.members(f),
            _ => return Ok(None),
        };
        let classes: Vec<usize> = of.iter().filter_map(|m| if let Ty::Obj(c) = m { Some(*c) } else { None }).filter(|c| all.contains(&Ty::Obj(*c)) && self.literal_fits(o, *c)).collect();
        if classes.len() != of.len() || classes.len() < 2 {
            return Ok(None);
        }
        // The field that tells them apart, if the literal does not set it.
        let given = |name: &str| {
            o.props.iter().any(|p| match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::Shorthand(i) => &*i.sym == name,
                    ast::Prop::KeyValue(kv) => prop_name(&kv.key).as_deref() == Some(name),
                    _ => true,
                },
                ast::PropOrSpread::Spread(_) => false,
            })
        };
        let of = |c: usize, name: &str| self.classes[c].literals.get(name);
        let apart = |name: &&String| {
            !given(name) && classes.iter().enumerate().all(|(i, a)| of(*a, name).is_some_and(|l| classes[..i].iter().all(|b| of(*b, name).is_some_and(|m| m.iter().all(|x| !l.contains(x))))))
        };
        let mut names: Vec<&String> = self.classes[classes[0]].literals.keys().collect();
        names.sort();
        let Some(name) = names.into_iter().find(apart).cloned() else { return Ok(None) };
        let span = s.expr.span();
        let x = || Box::new(ast::Expr::Ident(ast::Ident::new_no_ctxt("%from".into(), span)));
        let mut o = o.clone();
        o.props[0] = ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr: x() });
        let made = |o: &ast::ObjectLit| ast::Expr::Object(o.clone());
        let mut e = made(&o);
        for c in &classes[1..] {
            let field = ast::MemberProp::Ident(ast::IdentName::new(name.as_str().into(), span));
            let field = ast::Expr::Member(ast::MemberExpr { span, obj: x(), prop: field });
            let test = is_one_of(&field, &self.classes[*c].literals[&name], span);
            e = ast::Expr::Cond(ast::CondExpr { span, test: Box::new(test), cons: Box::new(made(&o)), alt: Box::new(e) });
        }
        func.code.push_str(&code);
        func.scopes.push(HashMap::new());
        self.bind_local(func, "%from", from);
        let ty = self.expr_hint(func, &e, Some(Ty::Union(u)));
        func.scopes.pop();
        ty.map(Some)
    }

    /// Those of `fits` that the types of the values in `o` allow, as far as
    /// these are variables, fields or what a call gives.
    fn fitting_types(&mut self, func: &mut Func, o: &ast::ObjectLit, fits: &[usize]) -> Vec<usize> {
        let mut left = fits.to_vec();
        for p in &o.props {
            let ast::PropOrSpread::Prop(p) = p else { return left };
            let (name, value) = match &**p {
                ast::Prop::Shorthand(i) => (Some(i.sym.to_string()), ast::Expr::Ident(i.clone())),
                ast::Prop::KeyValue(kv) if matches!(super::strip(&kv.value), ast::Expr::Ident(_) | ast::Expr::Member(_) | ast::Expr::Call(_) | ast::Expr::Lit(_) | ast::Expr::Tpl(_) | ast::Expr::Array(_) | ast::Expr::Object(_)) => (prop_name(&kv.key), (*kv.value).clone()),
                _ => continue,
            };
            let Some(name) = name else { continue };
            let types: Vec<Option<Ty>> = left.iter().map(|c| self.field(*c, &name).map(|f| f.1)).collect();
            if left.len() < 2 || types.iter().all(|t| *t == types[0]) {
                continue;
            }
            if matches!(super::strip(&value), ast::Expr::Array(_) | ast::Expr::Object(_)) {
                // What these are depends on what is expected.
                let s = self.snapshot();
                let mut can = |t: &Option<Ty>| t.is_some_and(|t| self.aside_hint(func, &value, Some(t)).is_ok_and(|(got, _)| self.assignable(t, got)));
                let can: Vec<bool> = types.iter().map(&mut can).collect();
                self.restore(s);
                if can.contains(&true) {
                    let mut can = can.into_iter();
                    left.retain(|_| can.next() == Some(true));
                }
                continue;
            }
            let Ok(got) = self.type_aside(func, &value) else { continue };
            if !self.is_unknown(got) && got != Ty::Void {
                let mut types = types.iter();
                left.retain(|_| types.next().copied().flatten().is_some_and(|t| self.assignable(t, got)));
            }
        }
        left
    }

    /// `{ kind: x, ... }` as a member of union `u`, where only the value of
    /// `x` says which one; `None` if that is known already.
    pub(super) fn chosen_literal(&mut self, func: &mut Func, o: &ast::ObjectLit, u: usize) -> R<Option<Ty>> {
        let fits: Vec<usize> = self.members(u).into_iter().filter_map(|m| if let Ty::Obj(c) = m { Some(c) } else { None }).filter(|c| self.literal_fits(o, *c)).collect();
        let all = fits.len();
        let fits = match self.fitting_types(func, o, &fits) {
            left if left.is_empty() => fits,
            left => match (left[..].first(), left.len() < fits.len()) {
                (Some(one), true) if left.len() == 1 => return self.object_lit(func, o, Some(Ty::Obj(*one))).map(Some),
                _ => left,
            },
        };
        let [first, .., last] = fits[..] else { return Ok(None) };
        let made = self.by_value(func, o, &fits, (first, last))?;
        if made.is_none() && fits.len() < all {
            // Any of those that are left.
            return self.object_lit(func, o, Some(Ty::Obj(first))).map(Some);
        }
        Ok(made)
    }

    /// The same for the members `fits`, by the value of a field with literals.
    fn by_value(&mut self, func: &mut Func, o: &ast::ObjectLit, fits: &[usize], (first, last): (usize, usize)) -> R<Option<Ty>> {
        let mut props = Vec::new();
        for p in &o.props {
            let ast::PropOrSpread::Prop(p) = p else { return Ok(None) };
            let (key, value) = match &**p {
                ast::Prop::Shorthand(i) => (ast::PropName::Ident(ast::IdentName::new(i.sym.clone(), i.span)), ast::Expr::Ident(i.clone())),
                ast::Prop::KeyValue(kv) => (kv.key.clone(), (*kv.value).clone()),
                _ => return Ok(None),
            };
            let Some(name) = prop_name(&key) else { return Ok(None) };
            props.push((key, name, value));
        }
        let differ = |(_, name, value): &(ast::PropName, String, ast::Expr)| {
            let of = |c: usize| self.classes[c].literals.get(name);
            literal_text(value).is_none() && fits.iter().all(|c| of(*c).is_some()) && of(first) != of(last)
        };
        let Some(at) = props.iter().position(differ) else { return Ok(None) };
        // The values in their order, and then the object with them.
        func.scopes.push(HashMap::new());
        let mut names = Vec::new();
        for (i, (_, name, value)) in props.iter().enumerate() {
            let want = self.field(first, name).map(|(_, t)| t);
            let ty = self.expr_hint(func, value, want)?;
            let local = format!("%o{i}");
            self.bind_local(func, &local, ty);
            names.push(local);
        }
        let ident = |n: &str, span| ast::Expr::Ident(ast::Ident::new_no_ctxt(n.into(), span));
        let parts = props.iter().zip(&names).map(|((key, _, v), n)| {
            let value = Box::new(ident(n, v.span()));
            ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key: key.clone(), value })))
        });
        let made = ast::ObjectLit { span: o.span, props: parts.collect() };
        for c in &fits[..fits.len() - 1] {
            let span = props[at].2.span();
            let test = is_one_of(&ident(&names[at], span), &self.classes[*c].literals[&props[at].1], span);
            self.cond(func, &test)?;
            func.emit("if (result eqref)");
            self.object_lit(func, &made, Some(Ty::Obj(*c)))?;
            func.emit("else");
        }
        self.object_lit(func, &made, Some(Ty::Obj(last)))?;
        fits[1..].iter().for_each(|_| func.emit("end"));
        func.scopes.pop();
        Ok(Some(self.union_of(fits.iter().map(|c| Ty::Obj(*c)).collect())))
    }

    /// `const n = { v, next: null }; last.next = n;`: `null` alone does not
    /// say what `next` can hold, so this goes by where `n` goes.
    pub(super) fn null_fits(&self, want: Ty, got: Ty) {
        let Ty::Obj(g) = got else { return };
        if !self.with_null.contains(&g) {
            return;
        }
        let all = match want {
            Ty::Union(u) => self.members(u),
            t => vec![t],
        };
        let fits = |t: &Ty| {
            let Ty::Obj(w) = *t else { return false };
            let all = |(name, ty): &(String, Ty)| match self.field(g, name) {
                Some((_, t)) => self.assignable(*ty, t) || self.is_unknown(t) && self.assignable(*ty, Ty::Null),
                None => self.takes_undefined(*ty),
            };
            self.classes[w].object.is_some() && self.named(w).all(all) && self.named(g).all(|f| self.field(w, &f.0).is_some())
        };
        if let Some(to) = all.iter().find(|t| fits(t)) {
            self.null_goes.borrow_mut().push((null_guess(&self.classes[g].name), self.ty_key(*to)));
        }
    }

    fn own_accessors(&self, o: &ast::ObjectLit, c: usize) -> bool {
        o.props.iter().any(|p| {
            let ast::PropOrSpread::Prop(p) = p else { return false };
            let ast::Prop::Method(m) = &**p else { return false };
            prop_name(&m.key).is_some_and(|n| (n.starts_with("get.") || n.starts_with("set.")) && self.field(c, &n).is_none())
        })
    }

    /// `{ set x(v) { ... } }` where a type with the field `x` is expected: `v`
    /// has the type of the field. Also what the type names stand for.
    fn typed_setters(&self, o: &ast::ObjectLit, hint: Option<Ty>) -> Option<(ast::ObjectLit, HashMap<String, Ty>)> {
        let Some(Ty::Obj(c)) = hint else { return None };
        let mut env = HashMap::new();
        let mut new = o.clone();
        // One with getters has a type of its own, which does not tell what its
        // functions take: `{ get x() { ... }, set: (v) => { ... } }`.
        let own = self.own_accessors(o, c);
        for (i, p) in new.props.iter_mut().enumerate() {
            let ast::PropOrSpread::Prop(p) = p else { continue };
            if own {
                let (name, mut params): (_, Vec<&mut ast::Pat>) = match &mut **p {
                    ast::Prop::Method(m) => (prop_name(&m.key), m.function.params.iter_mut().map(|p| &mut p.pat).collect()),
                    ast::Prop::KeyValue(kv) => match &mut *kv.value {
                        ast::Expr::Arrow(a) => (prop_name(&kv.key), a.params.iter_mut().collect()),
                        ast::Expr::Fn(f) => (prop_name(&kv.key), f.function.params.iter_mut().map(|p| &mut p.pat).collect()),
                        _ => continue,
                    },
                    _ => continue,
                };
                let takes = name.and_then(|n| self.field(c, &n)).and_then(|f| self.fn_member(f.1)).map(|f| self.sig_of(f));
                if let Some(sig) = takes.filter(|s| !s.this) {
                    let plain = sig.params.len() - sig.rest as usize;
                    for (j, (p, ty)) in params.iter_mut().zip(&sig.params[..plain]).enumerate() {
                        let ast::Pat::Ident(b) = &mut **p else { continue };
                        if b.type_ann.is_none() {
                            let (of, span) = (format!("%takes{i}_{j}"), b.id.span);
                            b.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(super::library::type_named(&of, span)) }));
                            env.insert(of, if *ty == Ty::Int { Ty::Num } else { *ty });
                        }
                    }
                }
            }
            let ast::Prop::Method(m) = &mut **p else { continue };
            let (Some(name), [param]) = (prop_name(&m.key), &mut m.function.params[..]) else { continue };
            let (Some(x), ast::Pat::Ident(b)) = (name.strip_prefix("set."), &mut param.pat) else { continue };
            if let (None, Some((_, ty))) = (&b.type_ann, self.field(c, x)) {
                let of = format!("%set{i}");
                let span = b.id.span;
                b.type_ann = Some(Box::new(ast::TsTypeAnn { span, type_ann: Box::new(super::library::type_named(&of, span)) }));
                env.insert(of, if ty == Ty::Int { Ty::Num } else { ty });
            }
        }
        (!env.is_empty()).then_some((new, env))
    }

    /// An object literal: an instance of the object type `hint`, or of a type
    /// made from its values.
    pub(super) fn object_lit(&mut self, func: &mut Func, o: &ast::ObjectLit, hint: Option<Ty>) -> R<Ty> {
        if let Some(ty) = hint.and_then(|h| self.made_for(func, h)) {
            let before = std::mem::replace(&mut self.beginning, true);
            let made = self.object_lit(func, o, Some(ty));
            self.beginning = before;
            return made;
        }
        let without = self.cast_without_over(func, o);
        let o = without.as_ref().unwrap_or(o);
        let named = self.known_names(o);
        let o = named.as_ref().unwrap_or(o);
        if let Some((o, types)) = self.typed_setters(o, hint).filter(|_| !self.in_javascript) {
            let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
            env.extend(types);
            self.type_env.borrow_mut().push(env);
            let r = self.object_lit(func, &o, hint);
            self.type_env.borrow_mut().pop();
            return r;
        }
        if let Some(ty) = self.keyed_literal(func, o, hint)? {
            return Ok(ty);
        }
        if let Some(ty) = self.wide_spread(func, o, hint)? {
            return Ok(ty);
        }
        let own = own_iterator(o);
        let o = own.as_ref().unwrap_or(o);
        let spreads = self.spreads(func, o)?;
        let o = spreads.as_ref().unwrap_or(o);
        let id = match hint {
            // One with getters that the type does not write as such has a type
            // of its own, which can be taken as the other.
            Some(Ty::Obj(c)) if self.classes[c].object.is_some() && !self.own_accessors(o, c) => c,
            Some(t) if self.record_value(t).is_some() => return self.record_lit(func, o, t),
            // With methods that use `this`, it has only the properties that
            // are written here.
            // Nor is anything known of what `{}` gets as an `any`.
            Some(t) if (self.loose || o.props.is_empty() && !self.in_javascript && !func.name.starts_with("__")) && self.is_unknown(t) && !super::closures::own_this(o) => {
                let t = if self.in_javascript { t } else { self.unknown() };
                let t = self.record(o.span, t)?;
                return self.record_lit(func, o, t);
            }
            _ => {
                if let Some(t) = self.record_literal_type(func, o)? {
                    return self.record_lit(func, o, t);
                }
                let members = self.literal_members(func, o)?;
                let Ty::Obj(c) = self.shape_with(o.span, members, &chained(o))? else { unreachable!() };
                let null = |p: &ast::PropOrSpread| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if matches!(strip(&kv.value), ast::Expr::Lit(ast::Lit::Null(_)))));
                if self.in_javascript || !o.props.iter().any(null) {
                    c
                } else {
                    self.with_null.insert(c);
                    match self.spec.guesses.get(&null_guess(&self.classes[c].name)).map(|k| self.key_ty(k)) {
                        Some(Ty::Obj(to)) => to,
                        _ => c,
                    }
                }
            }
        };
        let versions = self.with_versions(func, o, id)?;
        let o = versions.as_ref().unwrap_or(o);
        self.impure(func);
        self.spec.made.insert(self.classes[id].name.clone());
        let cn = self.cname(id);
        let n = self.classes[id].fields.len();
        let order: Option<Vec<usize>> = o
            .props
            .iter()
            .map(|p| match p {
                ast::PropOrSpread::Prop(p) => match &**p {
                    ast::Prop::Shorthand(i) => self.field(id, &i.sym).map(|f| f.0),
                    ast::Prop::KeyValue(kv) => prop_name(&kv.key).and_then(|k| self.field(id, &k)).map(|f| f.0),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        if let Some(order) = order.filter(|o| o.windows(2).all(|w| w[0] < w[1])) {
            self.written(func, id, order.iter().map(|i| self.classes[id].fields[i - 1].0.clone()).collect());
            // The values are computed in the order of the fields.
            func.emit(&format!("i32.const {id}"));
            let mut props = o.props.iter().zip(order).peekable();
            for idx in 1..=n {
                match props.next_if(|(_, i)| *i == idx) {
                    Some((p, _)) => {
                        let ast::PropOrSpread::Prop(p) = p else { unreachable!() };
                        match &**p {
                            ast::Prop::Shorthand(i) => self.field_value(func, id, idx, &ast::Expr::Ident(i.clone()))?,
                            ast::Prop::KeyValue(kv) => self.field_value(func, id, idx, &kv.value)?,
                            _ => unreachable!(),
                        }
                    }
                    None => self.missing_field(func, o.span, id, idx)?,
                }
            }
            func.emit(&format!("struct.new ${cn}"));
            return Ok(Ty::Obj(id));
        }
        // Otherwise into locals first. Methods capture the object, so they
        // are stored once it is there.
        let mut values: Vec<Option<String>> = vec![None; n + 1];
        let mut methods = Vec::new();
        let mut from = Copied::new();
        // What a later property or spread stores over does not have the type
        // of the field in JavaScript.
        let mut over: Vec<HashSet<String>> = vec![HashSet::new()];
        for p in o.props.iter().skip(1).rev() {
            let mut names = over.last().expect("it starts with one").clone();
            match p {
                ast::PropOrSpread::Prop(p) => names.extend(match &**p {
                    ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                    ast::Prop::KeyValue(kv) => prop_name(&kv.key),
                    _ => None,
                }),
                // `{ ...defaults, ...all }`: what `all` always has.
                ast::PropOrSpread::Spread(s) if !self.loose_arrays(func) => {
                    if let (Ty::Obj(c), false) = (self.type_aside(func, &s.expr)?, func.name.starts_with("__")) {
                        if self.record_value(Ty::Obj(c)).is_none() {
                            let there = |(n, t): &&(String, Ty)| accessor_of(n).is_none() && !self.hidden(c, n) && !self.takes_undefined(*t) && !self.begun(c, n);
                            names.extend(self.named(c).filter(there).map(|f| f.0.clone()));
                        }
                    }
                }
                ast::PropOrSpread::Spread(s) => {
                    if let Ty::Obj(c) = self.type_aside(func, &s.expr)? {
                        if self.classes[c].name.starts_with(super::infer::SHAPE) {
                            names.extend(self.named(c).map(|f| f.0.clone()));
                        }
                    }
                }
            }
            over.push(names);
        }
        let mut names = Vec::new();
        for p in &o.props {
            let over = over.pop().expect("one for each");
            let p = match p {
                ast::PropOrSpread::Prop(p) => p,
                ast::PropOrSpread::Spread(s) => {
                    self.spread_fields(func, id, &s.expr, &mut values, &over, &mut names, &mut from, &mut methods)?;
                    continue;
                }
            };
            let (name, value) = match &**p {
                ast::Prop::Shorthand(i) => (Some(i.sym.to_string()), ast::Expr::Ident(i.clone())),
                ast::Prop::KeyValue(kv) => (prop_name(&kv.key), (*kv.value).clone()),
                ast::Prop::Method(m) => {
                    (prop_name(&m.key), ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() }))
                }
                p => return self.err(p.span(), "getters and setters in object literals are not supported yet"),
            };
            let Some(name) = name else { return self.err(p.span(), "a field needs a plain name") };
            let Some((idx, ty)) = self.field(id, &name) else {
                return self.err(p.span(), format!("`{}` has no field `{name}`", self.classes[id].shown));
            };
            names.push(name.clone());
            from.remove(&idx);
            if over.contains(&name) {
                if self.expr(func, &value)? != Ty::Void {
                    func.emit("drop");
                }
                continue;
            }
            if matches!(&**p, ast::Prop::Method(_)) {
                values[idx] = None;
                methods.push((idx, value));
                continue;
            }
            self.field_value(func, id, idx, &value)?;
            let t = func.temp(ty);
            func.emit(&format!("local.set {t}"));
            methods.retain(|(i, _)| *i != idx);
            values[idx] = Some(t);
        }
        self.written(func, id, names);
        func.emit(&format!("i32.const {id}"));
        for (idx, v) in values.iter().enumerate().skip(1) {
            match v {
                Some(t) => func.emit(&format!("local.get {t}")),
                None if methods.iter().any(|(i, _)| *i == idx) => {
                    let ty = self.classes[id].fields[idx - 1].1;
                    func.emit(self.zero(ty));
                }
                None => self.missing_field(func, o.span, id, idx)?,
            }
        }
        func.emit(&format!("struct.new ${cn}"));
        self.spread_this(func, id, from);
        if !methods.is_empty() {
            let this = func.temp(Ty::Obj(id));
            func.emit(&format!("local.set {this}"));
            for (idx, value) in methods {
                let (Ty::Obj(_), cast) = (Ty::Obj(id), self.own_struct(id)) else { unreachable!() };
                if values[idx].is_some() {
                    // Unless a spread after it has one.
                    func.emit(&format!("local.get {this}{cast}\nstruct.get ${cn} {idx}\nref.is_null\nif"));
                }
                func.emit(&format!("local.get {this}{cast}"));
                func.literal_this = Some((id, this.clone()));
                let closures = self.closure_types.len();
                let r = self.field_value(func, id, idx, &value);
                func.literal_this = None;
                r?;
                self.name_methods(closures, id, idx);
                func.emit(&format!("struct.set ${cn} {idx}"));
                if values[idx].is_some() {
                    func.emit("end");
                }
            }
            func.emit(&format!("local.get {this}"));
        }
        Ok(Ty::Obj(id))
    }

    /// The cast from a value of open type `id` to its own struct.
    pub(super) fn own_struct(&self, id: usize) -> String {
        if self.open(id) { format!("\nref.cast (ref ${})", self.cname(id)) } else { String::new() }
    }

    fn missing_field(&mut self, func: &mut Func, span: Span, id: usize, idx: usize) -> R<()> {
        let (name, ty) = &self.classes[id].fields[idx - 1].clone();
        if !self.takes_undefined(*ty) {
            // One that only `added_through` gave the type comes later.
            let added = self.begun(id, name) && self.spec.more_fields.get(&self.classes[id].name).is_some_and(|f| f.contains_key(name));
            if (self.beginning || added) && self.begin_field(func, id, idx) {
                return Ok(());
            }
            return self.err(span, format!("`{name}` of `{}` is missing", self.classes[id].shown));
        }
        self.may_be_left_out(id, name);
        func.emit(self.undefined_of(*ty));
        Ok(())
    }

    /// Notes that some object of type `id` does not have field `name`.
    pub(super) fn may_be_left_out(&self, id: usize, name: &str) {
        if matches!(self.classes[id].object, Some(Object::Shape(_))) {
            self.left_out.borrow_mut().insert((self.classes[id].name.clone(), name.to_string()));
        }
    }

    /// Whether every object of type `c` has field `name`, though perhaps as
    /// `undefined`: `{ x: undefined }`.
    pub(super) fn always_there(&self, c: usize, name: &str) -> bool {
        let key = (self.classes[c].name.clone(), name.to_string());
        let left_out = self.spec.left_out.contains(&key) || self.left_out.borrow().contains(&key);
        match &self.classes[c].object {
            Some(Object::Shape(_)) => !self.in_javascript && !left_out,
            Some(Object::Decl(_)) => self.required(c, name) && !left_out,
            None => !self.in_javascript && !self.added(c, name),
        }
    }

    /// A value for field `idx` of `id`, converted to the field's type.
    fn field_value(&mut self, func: &mut Func, id: usize, idx: usize, e: &ast::Expr) -> R<()> {
        let (name, ty) = self.classes[id].fields[idx - 1].clone();
        if let (Some(ls), Some(l)) = (self.classes[id].literals.get(&name), literal_text(e)) {
            if !ls.contains(&l) {
                return self.err(e.span(), format!("this is not a value of `{name}` of `{}`", self.classes[id].shown));
            }
        }
        let got = if ty == Ty::Int && self.is_int32(func, e) {
            self.operand32(func, e)?;
            Ty::Int
        } else {
            self.expr_hint(func, e, Some(ty))?
        };
        if super::leaves_int(ty, got) {
            self.demote_field(id, idx);
        }
        self.coerce(func, e.span(), ty, got)?;
        self.give_field(func, id, idx);
        Ok(())
    }

    /// `Object.fromEntries(e) as { a: A; b?: B }`: the record, which nothing
    /// else has, is kept in a variable, and what is given is the object
    /// literal of its fields. The caller ends the scope and the types.
    pub(super) fn entries_as(&mut self, func: &mut Func, e: &ast::Expr, want: Ty) -> R<Option<ast::Expr>> {
        let Ty::Obj(id) = want else { return Ok(None) };
        let record = match strip(e) {
            ast::Expr::Call(c) => super::is_member(&c.callee, "Object", "fromEntries"),
            // `return out as T` for a record made here (`applied.rs`).
            ast::Expr::Seq(s) if super::applied::is_last_use(s) => matches!(self.type_aside(func, e), Ok(t) if self.record_value(t).is_some()),
            _ => false,
        };
        if self.in_javascript || !record || func.binding("Object").is_some() {
            return Ok(None);
        }
        let fields = self.classes[id].fields.clone();
        if self.classes[id].object.is_none() || self.record_value(want).is_some() || self.is_tuple(id) || fields.iter().any(|(n, _)| accessor_of(n).is_some() || n.starts_with("__") || n == CALL) {
            return Ok(None);
        }
        let got = self.expr(func, e)?;
        let span = e.span();
        let from = format!("%from{}", func.label_ids);
        func.label_ids += 1;
        func.scopes.push(HashMap::new());
        self.bind_local(func, &from, got);
        Ok(Some(self.read_fields(fields, &from, span)))
    }

    /// `{ a: from["a"] as A, b: "b" in from ? from["b"] as B : undefined }`.
    /// The caller ends the types.
    fn read_fields(&mut self, fields: Vec<(String, Ty)>, from: &str, span: Span) -> ast::Expr {
        let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
        let mut props = Vec::new();
        for (i, (name, ty)) in fields.into_iter().enumerate() {
            let as_name = format!("%field{i}");
            let ty = if ty == Ty::Int { Ty::Num } else { ty };
            env.insert(as_name.clone(), ty);
            let prop = ast::MemberProp::Computed(ast::ComputedPropName { span, expr: Box::new(super::records::text(&name, span)) });
            let read = ast::Expr::Member(ast::MemberExpr { span, obj: Box::new(ident(from, span)), prop });
            let mut value = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(read), type_ann: Box::new(super::library::type_named(&as_name, span)) });
            if self.takes_undefined(ty) {
                let test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::In, left: Box::new(super::records::text(&name, span)), right: Box::new(ident(from, span)) });
                value = ast::Expr::Cond(ast::CondExpr { span, test: Box::new(test), cons: Box::new(value), alt: Box::new(ident("undefined", span)) });
            }
            let key = ast::PropName::Str(ast::Str { span, value: name.as_str().into(), raw: None });
            props.push(ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp { key, value: Box::new(value) }))));
        }
        self.type_env.borrow_mut().push(env);
        ast::Expr::Object(ast::ObjectLit { span, props })
    }

    /// `...e` in a literal of type `id`: the fields that both have.
    fn spread_fields(&mut self, func: &mut Func, id: usize, e: &ast::Expr, values: &mut [Option<String>], over: &HashSet<String>, names: &mut Vec<String>, from: &mut Copied, methods: &mut Vec<(usize, ast::Expr)>) -> R<()> {
        let mut got = self.expr(func, e)?;
        let fits = matches!(got, Ty::Obj(_)) && self.record_value(got).is_none();
        if self.in_javascript && !fits && self.classes[id].object.is_some() && methods.is_empty() {
            // Any value: what it has is found out as the program runs.
            let unknown = self.unknown();
            self.coerce(func, e.span(), unknown, got)?;
            let span = e.span();
            self.library_call(func, span, "__spreadable", unknown, Vec::new(), None)?;
            let from = format!("%from{}", func.label_ids);
            func.label_ids += 1;
            func.scopes.push(HashMap::new());
            self.bind_local(func, &from, unknown);
            let fields = self.classes[id].fields.iter().filter(|(n, _)| accessor_of(n).is_none() && !n.starts_with("__") && n != CALL && !over.contains(n)).cloned().collect();
            let literal = self.read_fields(fields, &from, span);
            let r = self.expr_hint(func, &literal, Some(Ty::Obj(id)));
            self.type_env.borrow_mut().pop();
            func.scopes.pop();
            got = r?;
        }
        let Ty::Obj(c) = got else {
            return self.err(e.span(), format!("{} cannot be spread into an object yet", self.tn(got)));
        };
        if self.record_value(got).is_some() {
            if self.in_javascript || !methods.is_empty() {
                return self.err(e.span(), "a record cannot be spread into an object with known fields yet");
            }
            return self.spread_record(func, id, (e.span(), got), values, over, names, from);
        }
        let obj = func.temp(got);
        func.emit(&format!("local.set {obj}"));
        for (k, (own, t)) in self.classes[c].fields.clone().into_iter().enumerate() {
            if own == super::grown::MORE && !self.in_javascript {
                continue;
            }
            // What a getter gives becomes a field.
            let accessor = accessor_of(&own).map(|(get, x)| (get, x.to_string()));
            let name = accessor.as_ref().map_or_else(|| own.clone(), |a| a.1.clone());
            let getter = accessor.map(|a| a.0);
            if getter == Some(false) && self.field(c, &format!("get.{name}")).is_some() {
                continue;
            }
            if self.field(id, &name).is_some() {
                names.push(name.clone());
            }
            let Some((idx, want)) = self.field(id, &name).filter(|_| !over.contains(&name)) else { continue };
            func.emit(&format!("local.get {obj}"));
            let t = match getter {
                Some(true) => self.accessor(func, e.span(), got, &own, Vec::new())?,
                Some(false) => {
                    func.emit("drop");
                    func.emit(self.undefined_of(Ty::Undef));
                    Ty::Undef
                }
                None => {
                    func.emit(&self.get_field(c, k + 1));
                    t
                }
            };
            if getter.is_none() && !self.in_javascript && self.has_function(want) {
                from.insert(idx, vec![(c, e.span())]);
            } else {
                from.remove(&idx);
            }
            let x = func.temp(want);
            let t = if t == Ty::Opt {
                self.boxed(func, t);
                self.union_of(vec![Ty::Num, Ty::Undef])
            } else {
                t
            };
            // An object literal of JavaScript has all of its fields.
            let begun = getter.is_none() && self.begun(c, &name);
            let t = if begun {
                func.code.push_str(Self::begun_code(t));
                self.union_of(vec![if t == Ty::Int { Ty::Num } else { t }, Ty::Undef])
            } else {
                t
            };
            let there = !begun && (self.classes[c].name.starts_with(super::infer::SHAPE) || self.always_there(c, &name));
            if self.takes_undefined(t) && !there {
                // A field that is not there leaves what was.
                let v = func.temp(t);
                // An `undefined` that it was given is a value, where there can
                // be one: TypeScript leaves it out of the type of the result.
                let given = !self.in_javascript && self.takes_undefined(want) && self.assignable(want, t);
                let test = if given { "global.get $undef\nref.eq" } else { "ref.test (ref $Und)" };
                func.emit(&format!("local.tee {v}\n{test}\nif (result {})", self.wt(want)));
                match &values[idx] {
                    Some(old) => func.emit(&format!("local.get {old}")),
                    // It is stored later, if there is nothing then.
                    None if methods.iter().any(|m| m.0 == idx) => func.emit("ref.null none"),
                    None => {
                        let before = self.beginning;
                        self.beginning |= begun;
                        let r = self.missing_field(func, e.span(), id, idx);
                        self.beginning = before;
                        r?
                    }
                }
                func.emit(&format!("else\nlocal.get {v}"));
                let present = if given { t } else { self.non_nullish_undefined(t) };
                if !given {
                    self.from_union(func, present);
                }
                self.check(e.span(), want, present)?;
                self.flow(want, present);
                if super::leaves_int(want, present) {
                    self.demote_field(id, idx);
                }
                func.code.push_str(&self.convert(present, want));
                func.emit("end");
            } else {
                methods.retain(|m| m.0 != idx);
                if super::leaves_int(want, t) {
                    self.demote_field(id, idx);
                }
                self.coerce(func, e.span(), want, t)?;
                self.give_field(func, id, idx);
            }
            func.emit(&format!("local.set {x}"));
            values[idx] = Some(x);
        }
        if !self.in_javascript && !func.name.starts_with("__") {
            self.spread_more(func, id, (c, &obj), e.span(), values, over, from, methods);
            if let Some((idx, _)) = self.keep_extras(c, id)? {
                values[idx] = Some(self.spread_extras(func, id, (c, &obj), values[idx].take())?);
                self.spread_hidden(func, id, (c, &obj), values, over, methods)?;
            }
        }
        Ok(())
    }

    /// `...r` of a record in a literal of type `id`, with `r` on the stack:
    /// each field is what `r` has by its name, if it has that, or what it was.
    /// Other names in `r` are none of the type, and are left out.
    fn spread_record(&mut self, func: &mut Func, id: usize, (span, got): (Span, Ty), values: &mut [Option<String>], over: &HashSet<String>, names: &mut Vec<String>, from: &mut Copied) -> R<()> {
        let (record, field) = (format!("%from{}", func.label_ids), format!("%field{}", func.label_ids));
        func.label_ids += 1;
        func.scopes.push(HashMap::new());
        self.bind_local(func, &record, got);
        let env = self.type_env.borrow().last().cloned().unwrap_or_default();
        for (i, (name, ty)) in self.classes[id].fields.clone().into_iter().enumerate() {
            if over.contains(&name) || accessor_of(&name).is_some() || name.starts_with("__") || name == CALL {
                continue;
            }
            let idx = i + 1;
            let ty = if ty == Ty::Int { Ty::Num } else { ty };
            let key = || Box::new(super::records::text(&name, span));
            let read = ast::MemberExpr { span, obj: Box::new(ident(&record, span)), prop: ast::MemberProp::Computed(ast::ComputedPropName { span, expr: key() }) };
            let value = ast::Expr::TsAs(ast::TsAsExpr { span, expr: Box::new(ast::Expr::Member(read)), type_ann: Box::new(super::library::type_named(&field, span)) });
            // What the type says is there, and nothing before it had, is in the
            // record.
            let there = values[idx].is_none() && !self.takes_undefined(ty);
            let wt = self.wt(self.classes[id].fields[i].1);
            if !there {
                let test = ast::Expr::Bin(ast::BinExpr { span, op: ast::BinaryOp::In, left: key(), right: Box::new(ident(&record, span)) });
                self.expr(func, &test)?;
                func.emit(&format!("if (result {wt})"));
            }
            self.type_env.borrow_mut().push(env.iter().map(|(n, t)| (n.clone(), *t)).chain([(field.clone(), ty)]).collect());
            let done = self.field_value(func, id, idx, &value);
            self.type_env.borrow_mut().pop();
            done?;
            if !there {
                func.emit("else");
                match &values[idx] {
                    Some(t) => func.emit(&format!("local.get {t}")),
                    None => self.missing_field(func, span, id, idx)?,
                }
                func.emit("end");
            }
            let x = func.temp(self.classes[id].fields[i].1);
            func.emit(&format!("local.set {x}"));
            values[idx] = Some(x);
            from.remove(&idx);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        func.scopes.pop();
        Ok(())
    }

    /// The types with more visible fields than `c` that a value of `c` can be
    /// of, those that extend others first.
    pub(super) fn wider(&self, c: usize) -> Vec<usize> {
        let more = |k: &usize| *k != c && self.record_value(Ty::Obj(*k)).is_none() && !self.extra_fields(c, *k).is_empty();
        let mut all: Vec<usize> = self.implementers(c).into_iter().filter(more).collect();
        let depth = |mut k: usize| {
            let mut n = 0;
            while let Some(p) = self.classes[k].parent {
                (k, n) = (p, n + 1);
            }
            n
        };
        all.sort_by_key(|k| std::cmp::Reverse(depth(*k)));
        all
    }

    /// The fields that a copy of a `k` has and that `c` does not name.
    fn extra_fields(&self, c: usize, k: usize) -> Vec<Member> {
        let visible = |n: &str| !(self.private_field(k, n) || n.starts_with("__") || n == CALL || accessor_of(n).is_some() || self.hidden(k, n));
        let fields = self.named(k).filter(|(n, _)| visible(n) && self.field(c, n).is_none() && self.field(c, &format!("get.{n}")).is_none());
        fields.map(|(n, t)| Member { name: n.clone(), ty: if *t == Ty::Int { Ty::Num } else { *t }, literals: Vec::new(), strings: Vec::new(), given: false }).collect()
    }

    /// `{ ...(raw as User), born: new Date(raw.born) }` with an `unknown` in
    /// `raw`: `born` is stored over, and need not be what `User` says. The
    /// cast is to `Omit<User, "born">` then.
    fn cast_without_over(&mut self, func: &mut Func, o: &ast::ObjectLit) -> Option<ast::ObjectLit> {
        if self.in_javascript || func.name.starts_with("__") {
            return None;
        }
        let mut new = None;
        for (i, p) in o.props.iter().enumerate() {
            let ast::PropOrSpread::Spread(s) = p else { continue };
            let ast::Expr::TsAs(a) = strip(&s.expr) else { continue };
            if !matches!(&*a.type_ann, ast::TsType::TsTypeRef(r) if matches!(&r.type_name, ast::TsEntityName::Ident(i) if &*i.sym != "Omit" && !i.sym.starts_with('%'))) {
                continue;
            }
            let Ok(Ty::Obj(c)) = self.ty(&a.type_ann) else { continue };
            let over: Vec<String> = o.props[i + 1..]
                .iter()
                .filter_map(|p| match p {
                    ast::PropOrSpread::Prop(p) => match &**p {
                        ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                        ast::Prop::KeyValue(kv) => prop_name(&kv.key),
                        _ => None,
                    },
                    _ => None,
                })
                .filter(|n| self.field(c, n).is_some())
                .collect();
            let plain = self.classes[c].object.is_some() && !self.is_tuple(c) && self.record_value(Ty::Obj(c)).is_none();
            if over.is_empty() || !plain || !matches!(self.type_aside(func, super::desugar::uncast(&a.expr)), Ok(t) if self.is_unknown(t)) {
                continue;
            }
            let span = a.span;
            let names = over.into_iter().map(|n| {
                let lit = ast::TsLit::Str(ast::Str { span, value: n.into(), raw: None });
                Box::new(ast::TsType::TsLitType(ast::TsLitType { span, lit }))
            });
            let names = ast::TsUnionType { span, types: names.collect() };
            let names = ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(names));
            let mut type_ann = Box::new(super::library::type_named("Omit", span));
            if let ast::TsType::TsTypeRef(r) = &mut *type_ann {
                r.type_params = Some(Box::new(ast::TsTypeParamInstantiation { span, params: vec![a.type_ann.clone(), Box::new(names)] }));
            }
            let expr = Box::new(ast::Expr::TsAs(ast::TsAsExpr { span, expr: a.expr.clone(), type_ann }));
            new.get_or_insert_with(|| o.clone()).props[i] = ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: s.dot3_token, expr });
        }
        new
    }

    /// `{ ...o, x: 1 }` where the value of `o` can be of a type with more
    /// fields than the type of `o` says: a literal for each of these types,
    /// so that the copy has all fields. `None` if there is no such type.
    pub(super) fn wide_spread(&mut self, func: &mut Func, o: &ast::ObjectLit, hint: Option<Ty>) -> R<Option<Ty>> {
        // An `unknown` takes the object as it is.
        let hint = hint.filter(|h| self.loose || !self.is_unknown(*h));
        if self.in_javascript || func.name.starts_with("__") || hint.is_some_and(|h| self.is_unknown(h)) || hint.is_some_and(|h| self.record_value(h).is_some()) {
            return Ok(None);
        }
        let chosen = |e: &ast::Expr| matches!(strip(e), ast::Expr::TsAs(a) if matches!(&*a.type_ann, ast::TsType::TsTypeRef(r) if matches!(&r.type_name, ast::TsEntityName::Ident(i) if i.sym.starts_with(KIND))));
        // What comes before it is computed first, unless nothing shows that.
        let simple = |p: &ast::PropOrSpread| match p {
            ast::PropOrSpread::Prop(p) => match &**p {
                ast::Prop::Shorthand(_) | ast::Prop::Method(_) => true,
                ast::Prop::KeyValue(kv) => matches!(strip(&kv.value), ast::Expr::Ident(_) | ast::Expr::Lit(_) | ast::Expr::Arrow(_) | ast::Expr::Fn(_)),
                _ => false,
            },
            ast::PropOrSpread::Spread(s) => chosen(&s.expr) || matches!(strip(&s.expr), ast::Expr::Ident(_)),
        };
        // `{ ...this.defaults, ...x }`, where `x` is one of several: what comes
        // before it is computed first, into variables.
        let made = |p: &ast::PropOrSpread| match p {
            ast::PropOrSpread::Spread(s) if matches!(strip(&s.expr), ast::Expr::Member(_) | ast::Expr::Call(_)) => Some((*s.expr).clone()),
            _ => None,
        };
        let several = |this: &mut Self, func: &mut Func, p: &ast::PropOrSpread| match p {
            ast::PropOrSpread::Spread(s) if !chosen(&s.expr) => matches!(this.type_aside(func, &s.expr), Ok(Ty::Union(u)) if {
                let all = this.members(u);
                all.len() > 1 && all.iter().all(|m| matches!(m, Ty::Obj(c) if !this.is_tuple(*c)) && this.record_value(*m).is_none())
            }),
            _ => false,
        };
        if let Some(first) = o.props.iter().position(|p| !simple(p)) {
            if o.props[..].iter().all(|p| simple(p) || made(p).is_some()) {
                let at = (first + 1..o.props.len()).find(|&i| several(self, func, &o.props[i]));
                if let Some(at) = at {
                    let before = func.code.clone();
                    func.scopes.push(HashMap::new());
                    let mut o = o.clone();
                    for p in &mut o.props[..at] {
                        if simple(p) {
                            continue;
                        }
                        let e = made(p).expect("asked above");
                        let name = format!("%first{}", func.label_ids);
                        func.label_ids += 1;
                        let ty = self.expr(func, &e)?;
                        self.bind_local(func, &name, ty);
                        let span = e.span();
                        *p = ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr: Box::new(ident(&name, span)) });
                    }
                    let got = self.wide_spread(func, &o, hint);
                    func.scopes.pop();
                    if !matches!(got, Ok(Some(_))) {
                        func.code = before;
                    }
                    return got;
                }
            }
        }
        for (i, p) in o.props.iter().enumerate() {
            let ast::PropOrSpread::Spread(s) = p else { continue };
            if chosen(&s.expr) || !o.props[..i].iter().all(simple) {
                continue;
            }
            let c = match self.type_aside(func, &s.expr) {
                Ok(Ty::Obj(c)) => c,
                Ok(Ty::Union(u)) => {
                    let kinds: Vec<usize> = self.members(u).into_iter().filter_map(|m| if let Ty::Obj(c) = m { Some(c) } else { None }).collect();
                    let plain = kinds.iter().all(|c| self.record_value(Ty::Obj(*c)).is_none() && !self.is_tuple(*c));
                    if kinds.len() < 2 || kinds.len() != self.members(u).len() || !plain {
                        continue;
                    }
                    if kinds.len() >= func.copies {
                        return self.err(s.expr.span(), "the values of these spreads can be of too many types");
                    }
                    let copies = func.copies;
                    func.copies = copies / kinds.len();
                    let r = self.union_copy(func, o, i, (Ty::Union(u), &kinds), hint);
                    func.copies = copies;
                    return r.map(Some);
                }
                _ => continue,
            };
            if self.record_value(Ty::Obj(c)).is_some() || self.is_tuple(c) {
                continue;
            }
            let wider = self.wider(c);
            if wider.is_empty() {
                continue;
            }
            if wider.len() >= func.copies {
                return self.err(s.expr.span(), "the values of these spreads can be of too many types");
            }
            let copies = func.copies;
            func.copies = copies / (wider.len() + 1);
            let r = self.wide_copy(func, o, i, (c, &wider), hint);
            func.copies = copies;
            if let Some(ty) = r? {
                return Ok(Some(ty));
            }
        }
        Ok(None)
    }

    /// Whether `o` has a spread of a value that can be of several types.
    pub(super) fn spreads_union(&mut self, func: &mut Func, o: &ast::ObjectLit) -> bool {
        !self.in_javascript
            && o.props.iter().any(|p| match p {
                ast::PropOrSpread::Spread(s) => match self.type_aside(func, &s.expr) {
                    Ok(Ty::Union(u)) => self.members(u).iter().all(|m| matches!(m, Ty::Obj(_))),
                    _ => false,
                },
                _ => false,
            })
    }

    /// `wide_spread` for property `i`, a spread of a value of type `all`, one
    /// of `kinds`: a literal for each.
    fn union_copy(&mut self, func: &mut Func, o: &ast::ObjectLit, i: usize, (all, kinds): (Ty, &[usize]), hint: Option<Ty>) -> R<Ty> {
        let ast::PropOrSpread::Spread(s) = &o.props[i] else { unreachable!("found by `wide_spread`") };
        let span = s.expr.span();
        let n = func.label_ids;
        func.label_ids += 1;
        let from = format!("%spread{n}");
        let name = format!("{KIND}{n}");
        self.expr(func, &s.expr)?;
        func.scopes.push(HashMap::new());
        self.bind_local(func, &from, all);
        let mut arms = Vec::new();
        for k in kinds {
            let mut env = self.type_env.borrow().last().cloned().unwrap_or_default();
            env.insert(name.clone(), Ty::Obj(*k));
            self.type_env.borrow_mut().push(env);
            let as_kind = ast::TsAsExpr { span, expr: Box::new(ident(&from, span)), type_ann: Box::new(super::library::type_named(&name, span)) };
            let mut o = o.clone();
            o.props[i] = ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr: Box::new(ast::Expr::TsAs(as_kind)) });
            let o = ast::Expr::Object(o);
            // Where one of several types is expected, the copy shows which.
            let r = match hint {
                Some(to @ Ty::Union(_)) => match self.aside_hint(func, &o, None) {
                    Ok((got, code)) if self.assignable(to, got) => Ok((got, code)),
                    _ => self.aside_hint(func, &o, hint),
                },
                hint => self.aside_hint(func, &o, hint),
            };
            self.type_env.borrow_mut().pop();
            arms.push(r?);
        }
        let to = hint.unwrap_or_else(|| self.union_of(arms.iter().map(|a| a.0).collect()));
        let (_, x, _) = func.binding(&from).map(|(w, t, m)| (t, w, m)).expect("bound above");
        let mut code = String::new();
        for (k, (got, arm)) in kinds.iter().zip(arms).rev() {
            let before = std::mem::replace(&mut func.code, arm);
            self.coerce(func, span, to, got)?;
            let arm = std::mem::replace(&mut func.code, before);
            code = if code.is_empty() {
                arm
            } else {
                format!("{}\nif (result {})\n{arm}\nelse\n{code}\nend\n", self.is_kind(&x, *k, kinds), self.wt(to))
            };
        }
        func.scopes.pop();
        func.code.push_str(&code);
        Ok(to)
    }

    /// `wide_spread` for property `i`, a spread of a `c` that can also be one
    /// of `wider`.
    fn wide_copy(&mut self, func: &mut Func, o: &ast::ObjectLit, i: usize, (c, wider): (usize, &[usize]), hint: Option<Ty>) -> R<Option<Ty>> {
        let ast::PropOrSpread::Spread(s) = &o.props[i] else { unreachable!("found by `wide_spread`") };
        let span = s.expr.span();
        let n = func.label_ids;
        func.label_ids += 1;
        let from = format!("%spread{n}");
        func.scopes.push(HashMap::new());
        let before = func.code.clone();
        self.expr(func, &s.expr)?;
        self.bind_local(func, &from, Ty::Obj(c));
        // The literal for a value of class `k`.
        let of = |me: &mut Self, func: &mut Func, k: usize, hint: Option<Ty>| {
            let name = format!("{KIND}{n}");
            let mut env = me.type_env.borrow().last().cloned().unwrap_or_default();
            env.insert(name.clone(), Ty::Obj(k));
            me.type_env.borrow_mut().push(env);
            let as_kind = ast::TsAsExpr { span, expr: Box::new(ident(&from, span)), type_ann: Box::new(super::library::type_named(&name, span)) };
            let mut o = o.clone();
            o.props[i] = ast::PropOrSpread::Spread(ast::SpreadElement { dot3_token: span, expr: Box::new(ast::Expr::TsAs(as_kind)) });
            let r = me.aside_hint(func, &ast::Expr::Object(o), hint);
            me.type_env.borrow_mut().pop();
            r
        };
        let base = of(self, func, c, hint);
        let (to, mut code) = match base {
            Ok((Ty::Obj(to), code)) => (to, code),
            Ok(_) => {
                func.scopes.pop();
                func.code = before;
                return Ok(None);
            }
            Err(e) => {
                func.scopes.pop();
                return Err(e);
            }
        };
        let (_, x, _) = func.binding(&from).map(|(w, t, m)| (t, w, m)).expect("bound above");
        for &k in wider.iter().rev() {
            let mut members = self.object_members(to, span)?;
            members.retain(|m| m.name != CALL);
            for m in self.extra_fields(c, k) {
                if self.field(to, &m.name).is_none() {
                    members.push(m);
                }
            }
            let wide = if self.is_tuple(to) { self.tuple_shape(span, members)? } else { self.shape(span, members)? };
            let (got, arm) = of(self, func, k, Some(wide))?;
            let before = std::mem::replace(&mut func.code, arm);
            self.coerce(func, span, Ty::Obj(to), got)?;
            let arm = std::mem::replace(&mut func.code, before);
            code = format!("local.get {x}\nref.test (ref ${})\nif (result {})\n{arm}\nelse\n{code}\nend\n", self.cname(k), self.wt(Ty::Obj(to)));
        }
        func.scopes.pop();
        func.code.push_str(&code);
        Ok(Some(Ty::Obj(to)))
    }

    /// The fields that `obj`, a `c` by its type, only has if it is of a type
    /// with more fields: `...(ok ? { a: 1 } : o)`, whose type is `{ a }`.
    #[allow(clippy::too_many_arguments)]
    fn spread_more(&mut self, func: &mut Func, id: usize, (c, obj): (usize, &str), span: Span, values: &mut [Option<String>], over: &HashSet<String>, from: &mut Copied, methods: &[(usize, ast::Expr)]) {
        let mut below: BTreeSet<usize> = (0..self.classes.len()).filter(|k| self.subclass(*k, c)).collect();
        if self.open(c) {
            below.extend(self.implementers(c));
        }
        below.remove(&c);
        for (name, _) in self.classes[id].fields.clone() {
            if self.field(c, &name).is_some() || over.contains(&name) || accessor_of(&name).is_some() || name.starts_with("__") {
                continue;
            }
            let Some((idx, want)) = self.field(id, &name) else { continue };
            for &k in &below {
                // The first class that has it stands for those below it.
                let inherited = self.classes[k].parent.is_some_and(|p| below.contains(&p) && self.field(p, &name).is_some());
                let Some((at, ty)) = self.field(k, &name).filter(|_| !inherited) else { continue };
                let present = self.non_nullish_undefined(ty);
                let old = match &values[idx] {
                    Some(old) => format!("local.get {old}"),
                    None if self.takes_undefined(want) && !methods.iter().any(|m| m.0 == idx) => self.undefined_of(want).to_string(),
                    None => continue,
                };
                if ty == Ty::Opt || super::leaves_int(want, present) || !self.assignable(want, present) {
                    continue;
                }
                self.flow(want, present);
                let x = func.temp(want);
                let class = format!("(ref ${})", self.cname(k));
                func.emit(&format!("{old}\nlocal.set {x}\nlocal.get {obj}\nref.test {class}\nif\nlocal.get {obj}\nref.cast {class}\nstruct.get ${} {at}", self.cname(k)));
                let v = func.temp(ty);
                func.emit(&format!("local.set {v}"));
                let maybe = self.takes_undefined(ty);
                if maybe {
                    func.emit(&format!("local.get {v}\nref.test (ref $Und)\ni32.eqz\nif"));
                }
                func.emit(&format!("local.get {v}"));
                if maybe {
                    self.from_union(func, present);
                }
                func.code.push_str(&self.convert(present, want));
                func.emit(&format!("local.set {x}\nend{}", if maybe { "\nend" } else { "" }));
                values[idx] = Some(x);
                if self.has_function(want) {
                    from.entry(idx).or_default().push((k, span));
                }
            }
        }
    }

    /// `ty` without `undefined`.
    pub(super) fn non_nullish_undefined(&self, ty: Ty) -> Ty {
        match ty {
            Ty::Union(u) => self.union_of(self.members(u).into_iter().filter(|m| *m != Ty::Undef).collect()),
            _ => ty,
        }
    }

    /// The type of `c ? { a: 1 } : {}`: as in TypeScript, an `a` that need not
    /// be there. `None` unless one of the literals has all fields of the other.
    pub(super) fn both_literals(&mut self, func: &mut Func, (a, yes): (&ast::Expr, &super::narrow::State), (b, no): (&ast::Expr, &super::narrow::State)) -> R<Option<Ty>> {
        // `on ? () => ({ id }) : () => 1`: a function that gives either.
        let function = |e: &ast::Expr| matches!(strip(e), ast::Expr::Arrow(_) | ast::Expr::Fn(_) | ast::Expr::Ident(_));
        if function(a) && function(b) && !self.in_javascript {
            let before = func.narrow.clone();
            func.narrow_to(yes.clone());
            let one = self.type_aside(func, a);
            func.narrow = before.clone();
            func.narrow_to(no.clone());
            let other = self.type_aside(func, b);
            func.narrow = before;
            let (Ok(one), Ok(other)) = (one, other) else { return Ok(None) };
            return Ok(if one == other { None } else { self.joined_fns(&[one, other]) });
        }
        // `[]` where the other one is an array.
        let none = |e: &ast::Expr| matches!(strip(e), ast::Expr::Array(a) if a.elems.is_empty());
        if none(a) != none(b) && !self.in_javascript {
            let (other, when) = if none(a) { (b, no) } else { (a, yes) };
            let before = func.narrow.clone();
            func.narrow_to(when.clone());
            let ty = self.type_aside(func, other);
            func.narrow = before;
            return Ok(ty.ok().filter(|t| matches!(t, Ty::Arr(_)) && !self.has_elements(*t)));
        }
        // `[k, "asc"] as const` where the other one is a pair: also one.
        let items = |e: &ast::Expr| match strip(e) {
            ast::Expr::Array(a) => a.elems.len(),
            ast::Expr::TsConstAssertion(c) => c.expr.as_array().map_or(0, |a| a.elems.len()),
            _ => 0,
        };
        if (items(a) > 0) != (items(b) > 0) && !self.in_javascript {
            let (other, when, n) = if items(a) > 0 { (b, no, items(a)) } else { (a, yes, items(b)) };
            let before = func.narrow.clone();
            func.narrow_to(when.clone());
            let ty = self.type_aside(func, other);
            func.narrow = before;
            return Ok(ty.ok().filter(|t| matches!(t, Ty::Obj(c) if self.is_tuple(*c) && self.classes[*c].fields.len() == n)));
        }
        // `{ next: f }` where the other one is an `Observer`: also one.
        if let (false, (ast::Expr::Object(o), other, when) | (other, ast::Expr::Object(o), when)) = (self.in_javascript, match (strip(a), strip(b)) {
            (a @ ast::Expr::Object(_), b) => (a, b, no),
            (a, b) => (a, b, yes),
        }) {
            if !matches!(other, ast::Expr::Object(_)) {
                let before = func.narrow.clone();
                func.narrow_to(when.clone());
                let ty = self.type_aside(func, other);
                func.narrow = before;
                let Ok(Ty::Obj(c)) = ty else { return Ok(None) };
                let name = |p: &ast::PropOrSpread| match p {
                    ast::PropOrSpread::Prop(p) => match &**p {
                        ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                        ast::Prop::KeyValue(kv) => prop_name(&kv.key),
                        ast::Prop::Method(m) => prop_name(&m.key),
                        _ => None,
                    },
                    ast::PropOrSpread::Spread(_) => None,
                };
                let Some(names) = o.props.iter().map(name).collect::<Option<Vec<String>>>() else { return Ok(None) };
                let fits = self.classes[c].object.is_some()
                    && self.record_value(Ty::Obj(c)).is_none()
                    && names.iter().all(|n| self.field(c, n).is_some())
                    && self.named(c).all(|(n, t)| names.contains(n) || self.takes_undefined(*t));
                return Ok(fits.then_some(Ty::Obj(c)));
            }
        }
        if self.in_javascript || !matches!((strip(a), strip(b)), (ast::Expr::Object(_), ast::Expr::Object(_))) {
            return Ok(None);
        }
        let before = func.narrow.clone();
        func.narrow_to(yes.clone());
        let x = self.type_aside(func, a);
        func.narrow = before.clone();
        func.narrow_to(no.clone());
        let y = self.type_aside(func, b);
        func.narrow = before;
        let (Ty::Obj(x), Ty::Obj(y)) = (x?, y?) else { return Ok(None) };
        self.with_optional(a.span(), x, y, false)
    }

    /// The type of `{ a: 1 }` and `{ a: 2, b: 3 }`, which are literals:
    /// `{ a: number; b?: number }`. `None` if neither has all the fields of the
    /// other or both have the same ones, unless `same`: then a literal before
    /// these had other fields.
    pub(super) fn with_optional(&self, span: Span, x: usize, y: usize, same: bool) -> R<Option<Ty>> {
        let (many, few) = if self.named(x).count() > self.named(y).count() { (x, y) } else { (y, x) };
        let plain = |c: usize| matches!(self.classes[c].object, Some(Object::Shape(_)));
        let own = |f: &(String, Ty)| f.0.starts_with("get.") || f.0.starts_with("set.");
        if !plain(x) || !plain(y) || self.named(many).chain(self.named(few)).any(own) {
            return Ok(None);
        }
        let more: Vec<&(String, Ty)> = self.named(few).filter(|f| self.field(many, &f.0).is_none()).collect();
        if !more.is_empty() && !same {
            return Ok(None);
        }
        // `{ t: "a" as const }` and `{ t: "b" as const, v: 1 }`: `t` tells them apart.
        if let (Some(Object::Shape(a)), Some(Object::Shape(b))) = (&self.classes[x].object, &self.classes[y].object) {
            let apart = |m: &Member| !m.literals.is_empty() && b.iter().any(|o| o.name == m.name && !o.literals.is_empty() && !o.literals.iter().any(|l| m.literals.contains(l)));
            if a.iter().any(apart) {
                return Ok(None);
            }
        }
        let wide = |t: Ty| if t == Ty::Int { Ty::Num } else { t };
        let mut members = Vec::new();
        // Whether an object in them has more fields in one than in the other.
        let mut within = false;
        for (name, ty) in self.named(many).chain(more.iter().copied()) {
            let (a, b) = (self.field(many, name).map(|f| wide(f.1)), self.field(few, name).map(|f| wide(f.1)));
            let ty = match (a, b) {
                (Some(a), Some(b)) => match self.values_joined(span, a, b)? {
                    Some(t) => {
                        within = true;
                        t
                    }
                    None => self.union_of(vec![a, b]),
                },
                _ => self.union_of(vec![wide(*ty), Ty::Undef]),
            };
            members.push(Member { name: name.clone(), ty, literals: Vec::new(), strings: Vec::new(), given: false });
        }
        if !same && !within && self.named(many).count() == self.named(few).count() {
            return Ok(None);
        }
        self.shape(span, members).map(Some)
    }

    /// The type of a field that is an `a` in one literal and a `b` in another,
    /// if each has one object type and one of these has more fields:
    /// `{ at: { c: 1 } }` and `{ at: { c: 2, d: 3 } }`.
    fn values_joined(&self, span: Span, a: Ty, b: Ty) -> R<Option<Ty>> {
        let split = |t: Ty| {
            let all = if let Ty::Union(u) = t { self.members(u) } else { vec![t] };
            all.into_iter().partition::<Vec<Ty>, _>(|t| matches!(t, Ty::Obj(_)))
        };
        let ((x, mut others), (y, more)) = (split(a), split(b));
        let ([Ty::Obj(x)], [Ty::Obj(y)]) = (&x[..], &y[..]) else { return Ok(None) };
        if x == y {
            return Ok(None);
        }
        let Some(one) = self.with_optional(span, *x, *y, false)? else { return Ok(None) };
        others.extend(more);
        others.push(one);
        Ok(Some(self.union_of(others)))
    }

    /// The type of the literals so far, `all`, and of one more, `ty`. In
    /// `[{ a: 1 }, { b: 2 }, { a: 3, b: 4 }]` the last one would lose its `b`
    /// as an `{ a: number }`: all three are `{ a?: number; b?: number }`.
    pub(super) fn with_literal(&self, span: Span, all: Ty, ty: Ty, same: bool) -> R<Option<Ty>> {
        let Ty::Obj(mut one) = ty else { return Ok(None) };
        let members = match all {
            Ty::Obj(c) => return self.with_optional(span, c, one, same),
            Ty::Union(u) => self.members(u),
            _ => return Ok(None),
        };
        if members.contains(&ty) {
            return Ok(None);
        }
        let mut others = Vec::new();
        for m in members {
            let joined = if let Ty::Obj(c) = m { self.with_optional(span, c, one, Ty::Obj(one) != ty)? } else { None };
            match joined {
                Some(Ty::Obj(c)) => one = c,
                _ => others.push(m),
            }
        }
        if Ty::Obj(one) == ty {
            return Ok(None);
        }
        others.push(Ty::Obj(one));
        Ok(Some(self.union_of(others)))
    }

    /// `{ ...o }` for an `o` that can be `undefined`, as `{ ...(o ? { ...o } : {}) }`.
    fn spreads(&mut self, func: &mut Func, o: &ast::ObjectLit) -> R<Option<ast::ObjectLit>> {
        let mut new = None;
        for (i, p) in o.props.iter().enumerate() {
            let ast::PropOrSpread::Spread(s) = p else { continue };
            let there = all_there(&s.expr);
            if self.in_javascript || there.is_none() && !matches!(strip(&s.expr), ast::Expr::Ident(_) | ast::Expr::Member(_) | ast::Expr::Call(_) | ast::Expr::OptChain(_)) {
                continue;
            }
            let ty = self.type_aside(func, &s.expr)?;
            let one = matches!((ty, self.non_nullish(ty)), (Ty::Union(_), t @ Ty::Obj(_)) if self.record_value(t).is_none());
            if one && has_call(&s.expr) {
                // `...f()?.x` as `...((of = f()?.x) ? { ...of } : {})`
                let (span, name) = (s.expr.span(), format!("%of{}", func.label_ids));
                func.label_ids += 1;
                func.declare(&name, ty);
                let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ast::Ident::new_no_ctxt(name.as_str().into(), span).into()));
                let test = ast::Expr::Assign(ast::AssignExpr { span, op: ast::AssignOp::Assign, left, right: s.expr.clone() });
                let to: &mut ast::ObjectLit = new.get_or_insert_with(|| o.clone());
                to.props[i] = super::pairs::if_so(s, &test, &ident(&name, span));
            } else if one {
                let to: &mut ast::ObjectLit = new.get_or_insert_with(|| o.clone());
                to.props[i] = super::pairs::if_so(s, &s.expr, there.as_ref().unwrap_or(&s.expr));
            }
        }
        Ok(new)
    }

    /// The fields that an object literal without an expected type has.
    fn literal_members(&mut self, func: &mut Func, o: &ast::ObjectLit) -> R<Vec<Member>> {
        let mut out: Vec<Member> = Vec::new();
        let mut add = |m: Member, optional: bool, this: &Self| match out.iter_mut().find(|x| x.name == m.name) {
            Some(x) if optional => x.ty = this.union_of(vec![x.ty, this.non_nullish_undefined(m.ty)]),
            Some(x) => (x.ty, x.literals, x.given) = (m.ty, m.literals, m.given),
            None => out.push(m),
        };
        // `{ filter: undefined, ...query }`, where `query` may have a `filter`.
        let mut bare: HashMap<String, Ty> = HashMap::new();
        // Methods without a return type come last: they may use the others.
        let untyped = |p: &&ast::PropOrSpread| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::Method(m) if m.function.return_type.is_none()));
        let (last, first): (Vec<_>, Vec<_>) = o.props.iter().partition(untyped);
        for p in first {
            match p {
                ast::PropOrSpread::Spread(s) => {
                    let got = self.aside(func, &s.expr)?.0;
                    let Ty::Obj(c) = got else {
                        return self.err(s.expr.span(), format!("{} cannot be spread into an object yet", self.tn(got)));
                    };
                    for (name, ty) in self.named(c).cloned().collect::<Vec<_>>() {
                        let given = self.always_there(c, &name);
                        // What a getter gives becomes a field. One with only a
                        // setter has `undefined`.
                        let (name, ty) = match (accessor_of(&name), ty) {
                            (Some((true, x)), Ty::Fn(f)) => (x.to_string(), self.sig_of(f).ret),
                            (Some((false, x)), _) if self.field(c, &format!("get.{x}")).is_some() => continue,
                            (Some((false, x)), Ty::Fn(f)) => {
                                let sig = self.sig_of(f);
                                let mut all: Vec<Ty> = sig.params.first().map(|t| if *t == Ty::Int { Ty::Num } else { *t }).into_iter().collect();
                                all.push(Ty::Undef);
                                (x.to_string(), self.union_of(all))
                            }
                            _ => (name, ty),
                        };
                        if (name.starts_with("__") || name == CALL || self.marked(c, &name) || self.inner(c, &name)) && self.hidden(c, &name) {
                            continue;
                        }
                        let ty = if ty == Ty::Int { Ty::Num } else { ty };
                        let literals = self.classes[c].literals.get(&name).cloned().unwrap_or_default();
                        let optional = self.takes_undefined(ty) && !given;
                        match bare.remove(&name).filter(|_| optional) {
                            Some(t) => add(Member { name, ty: self.union_of(vec![t, ty]), literals, strings: Vec::new(), given }, false, self),
                            None => add(Member { name, ty, literals, strings: Vec::new(), given }, optional, self),
                        }
                    }
                }
                ast::PropOrSpread::Prop(p) => {
                    let (name, ty) = match &**p {
                        ast::Prop::Shorthand(i) => (Some(i.sym.to_string()), self.aside(func, &ast::Expr::Ident(i.clone()))?.0),
                        ast::Prop::KeyValue(kv) => (prop_name(&kv.key), self.aside(func, &kv.value)?.0),
                        ast::Prop::Method(m) => (prop_name(&m.key), self.method_type(&m.function)?),
                        p => return self.err(p.span(), "getters and setters in object literals are not supported yet"),
                    };
                    let Some(name) = name else { return self.err(p.span(), "a field needs a plain name") };
                    let ty = if ty == Ty::Int { Ty::Num } else { ty };
                    if ty == Ty::Void {
                        return self.err(p.span(), format!("`{name}` needs a type: give the object one"));
                    }
                    bare.remove(&name);
                    if ty.nullish() && !self.in_javascript {
                        bare.insert(name.clone(), ty);
                    }
                    // `null` alone does not say what else the field can hold.
                    let ty = if ty.nullish() { self.unknown() } else { ty };
                    let literals = match &**p {
                        ast::Prop::KeyValue(kv) if !self.in_javascript => const_literal(&kv.value),
                        _ => None,
                    };
                    add(Member { name, ty, literals: literals.into_iter().collect(), strings: Vec::new(), given: true }, false, self);
                }
            }
        }
        for p in last {
            let ast::PropOrSpread::Prop(p) = p else { unreachable!() };
            let ast::Prop::Method(m) = &**p else { unreachable!() };
            let Some(name) = prop_name(&m.key) else { return self.err(p.span(), "a field needs a plain name") };
            let f = ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() });
            let mut this = ThisUsed::default();
            m.function.body.visit_with(&mut this);
            let outer = func.literal_this.take();
            if this.0 {
                // `this` has what is known so far.
                let Ty::Obj(c) = self.shape_with(o.span, out.clone(), &chained(o))? else { unreachable!() };
                func.literal_this = Some((c, "$this".into()));
            }
            let ty = self.aside(func, &f);
            func.literal_this = outer;
            let ty = ty?.0;
            out.retain(|x| x.name != name);
            out.push(Member { name, ty, literals: Vec::new(), strings: Vec::new(), given: false });
        }
        // In the order of the literal.
        let place = |m: &Member| {
            o.props.iter().position(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::Method(f) if prop_name(&f.key).as_deref() == Some(&m.name))))
        };
        let methods: Vec<Member> = out.iter().filter(|m| place(m).is_some()).cloned().collect();
        if !methods.is_empty() {
            let mut sorted: Vec<Member> = Vec::new();
            for p in &o.props {
                let name = match p {
                    ast::PropOrSpread::Prop(p) => match &**p {
                        ast::Prop::Shorthand(i) => Some(i.sym.to_string()),
                        ast::Prop::KeyValue(kv) => prop_name(&kv.key),
                        ast::Prop::Method(m) => prop_name(&m.key),
                        _ => None,
                    },
                    // What was spread is before everything else.
                    _ => None,
                };
                if let Some(i) = name.and_then(|n| out.iter().position(|m| m.name == n)) {
                    sorted.push(out.remove(i));
                }
            }
            out.append(&mut sorted);
        }
        Ok(out)
    }

    /// The type of a method in a literal, from its annotations: its body may
    /// use the object, whose type is not known yet.
    fn method_type(&self, f: &ast::Function) -> R<Ty> {
        let sig = self.signature(f)?;
        Ok(self.fn_type(sig))
    }

    /// `x.name` for a union `x` of objects that all have the field, with `x`
    /// on the stack; `None` if not all do.
    pub(super) fn union_field(&mut self, func: &mut Func, u: usize, name: &str) -> Option<Ty> {
        let members = self.members(u);
        let mut fields = Vec::new();
        for m in &members {
            let Ty::Obj(c) = m else { return None };
            match self.field(*c, name) {
                Some((idx, ty)) => fields.push((*c, Some(idx), ty)),
                // Of literals, TypeScript lets one be read that only some have.
                None if !self.in_javascript && self.classes[*c].object.is_some() && !self.classes[*c].methods.contains_key(name) && self.record_value(*m).is_none() => fields.push((*c, None, Ty::Undef)),
                None => return None,
            }
        }
        if fields.iter().all(|f| f.1.is_none()) {
            // `c.nullable` where `c` is a `T[K]`: the type that `T` extends
            // has it, but none of those that it stands for here.
            if fields.is_empty() || self.env().is_empty() {
                return None;
            }
            func.emit("drop\nglobal.get $undef");
            return Some(Ty::Undef);
        }
        // An `{ a: number; b: string }` can also pass the test for `{ a: number }`,
        // which has no `b` to read.
        fields.sort_by_key(|f| f.1.is_none());
        let all: Vec<Ty> = fields.iter().map(|f| f.2).collect();
        let ty = if all.iter().all(|t| *t == Ty::Int) { Ty::Int } else { self.union_of(all) };
        let x = func.temp(Ty::Union(u));
        func.emit(&format!("local.set {x}"));
        for (i, (c, idx, t)) in fields.iter().enumerate() {
            if i + 1 < fields.len() {
                func.emit(&format!("local.get {x}\n{}\nif (result {})", self.is_class(*c), self.wt(ty)));
            }
            if let Some(idx) = idx {
                func.emit(&format!("local.get {x}"));
                self.from_union(func, Ty::Obj(*c));
                func.emit(&self.get_field(*c, *idx));
                func.code.push_str(&self.convert(*t, ty));
                self.flow(ty, *t);
            } else {
                func.emit(self.undefined_of(ty));
            }
            if i + 1 < fields.len() {
                func.emit("else");
            }
        }
        for _ in 1..fields.len() {
            func.emit("end");
        }
        Some(ty)
    }

    /// The classes of a union of objects `m.obj`, which all have the property
    /// `m` names.
    pub(super) fn union_target(&mut self, func: &mut Func, m: &ast::MemberExpr) -> R<Option<Vec<usize>>> {
        let ast::MemberProp::Ident(p) = &m.prop else { return Ok(None) };
        if self.in_javascript || func.name.starts_with("__") || matches!(strip(&m.obj), ast::Expr::This(_)) {
            return Ok(None);
        }
        let of = self.type_aside(func, &m.obj)?;
        let Ty::Union(u) = self.non_nullish(of) else { return Ok(None) };
        let all: Option<Vec<usize>> = self.members(u).into_iter().map(|t| match t {
            Ty::Obj(c) if self.record_value(t).is_none() && (self.field(c, &p.sym).is_some() || self.has_accessor(c, &format!("set.{}", p.sym))) => Some(c),
            _ => None,
        }).collect();
        Ok(all.filter(|a| a.len() > 1))
    }

    /// `job.tries = v` for a `job` of one of the `classes`: a store in the
    /// field of the one that it is.
    pub(super) fn union_store(&mut self, func: &mut Func, a: &ast::AssignExpr, m: &ast::MemberExpr, classes: &[usize], keep: bool) -> R<Ty> {
        let ast::MemberProp::Ident(p) = &m.prop else { unreachable!("as `union_target` says") };
        let wide = |t: Ty| if t == Ty::Int { Ty::Num } else { t };
        let types: Vec<Ty> = classes.iter().filter_map(|c| self.field(*c, &p.sym).map(|f| wide(f.1))).collect();
        let hint = (!types.is_empty()).then(|| self.union_of(types));
        let of = self.expr(func, &m.obj)?;
        let got = self.with_value(func, m.span, of, |this, func, x| {
            let got = wide(this.init(func, &a.right, hint, super::records::Missing::Trap).map(|t| {
                if t == Ty::Int {
                    func.emit("f64.convert_i32_s");
                }
                t
            })?);
            this.with_value(func, m.span, got, |this, func, v| {
                for (i, c) in classes.iter().enumerate() {
                    let last = i + 1 == classes.len();
                    this.expr(func, &x)?;
                    if !last {
                        func.emit(&format!("{}\nif", this.is_class(*c)));
                        this.expr(func, &x)?;
                    }
                    this.from_union(func, Ty::Obj(*c));
                    this.with_value(func, m.span, Ty::Obj(*c), |this, func, one| {
                        let left = ast::MemberExpr { span: m.span, obj: Box::new(one), prop: m.prop.clone() };
                        let left = ast::AssignTarget::Simple(ast::SimpleAssignTarget::Member(left));
                        this.assign(func, &ast::AssignExpr { span: a.span, op: ast::AssignOp::Assign, left, right: Box::new(v.clone()) }, false)
                    })?;
                    if !last {
                        func.emit("else");
                    }
                }
                classes[1..].iter().for_each(|_| func.emit("end"));
                if keep { this.expr(func, &v) } else { Ok(got) }
            })
        })?;
        self.narrow_assigned(func, &ast::Expr::Member(m.clone()), got);
        Ok(if keep { got } else { Ty::Void })
    }

    /// `x.f === literal` and `x.f` as a condition: `x`, the field and the
    /// literal, and whether the test holds when they are equal.
    pub(super) fn field_test(test: &ast::Expr) -> Option<(&ast::Expr, String, String, bool)> {
        use ast::BinaryOp as B;
        fn field(e: &ast::Expr) -> Option<(&ast::Expr, String)> {
            match strip(e) {
                // Also `x[0]` of a tuple.
                ast::Expr::Member(m) => field_name(&m.prop).map(|p| (&*m.obj, p)),
                _ => None,
            }
        }
        match strip(test) {
            ast::Expr::Bin(b) => {
                let equal = match b.op {
                    B::EqEqEq | B::EqEq => true,
                    B::NotEqEq | B::NotEq => false,
                    _ => return None,
                };
                let (f, l) = match (field(&b.left), literal_text(&b.right)) {
                    (Some(f), Some(l)) => (f, l),
                    _ => (field(&b.right)?, literal_text(&b.left)?),
                };
                Some((f.0, f.1, l, equal))
            }
            e => field(e).map(|(x, f)| (x, f, "btrue".to_string(), true)),
        }
    }

    /// Whether object `m` can have the literal in its field (or, without
    /// `equal`, another value).
    pub(super) fn may_hold(&self, m: Ty, field: &str, literal: &str, equal: bool) -> bool {
        let Ty::Obj(c) = m else { return true };
        match self.classes[c].literals.get(field) {
            // A `number` is not "say". Other types may be compared with `==`.
            None if equal && !self.in_javascript => match self.field(c, field) {
                Some((_, t @ (Ty::Str | Ty::Num | Ty::Int | Ty::Bool))) => match literal.as_bytes()[0] {
                    b's' => t == Ty::Str,
                    b'n' => t.numeric(),
                    _ => t == Ty::Bool,
                },
                _ => true,
            },
            None => true,
            Some(all) if equal => all.iter().any(|l| l == literal),
            Some(all) => all.iter().any(|l| l != literal),
        }
    }

    /// Checks that class `c` has what the interfaces it implements ask for.
    pub(super) fn check_implements(&self, id: usize) -> R<()> {
        let Class { decl, env, shown, .. } = &self.classes[id];
        for e in &decl.implements {
            let ast::Expr::Ident(i) = &*e.expr else {
                return self.err(e.span, "only a named type can be implemented");
            };
            if let "Iterable" | "Iterator" | "IterableIterator" = &*i.sym {
                let has = |m| self.classes[id].methods.contains_key(m);
                if (&*i.sym == "Iterable" || has("next")) && (&*i.sym == "Iterator" || has("@iterator")) {
                    continue;
                }
                return self.err(e.span, format!("`{shown}` does not implement `{}`", i.sym));
            }
            // `await` only asks for its `then`.
            if matches!(&*i.sym, "PromiseLike" | "Promise") && decl.body.iter().any(|m| matches!(m, ast::ClassMember::Method(m) if m.key.as_ident().is_some_and(|k| &*k.sym == "then"))) {
                continue;
            }
            if let "AsyncIterable" | "AsyncIterator" | "AsyncIterableIterator" = &*i.sym {
                let has = |m| self.classes[id].methods.contains_key(m);
                if (&*i.sym == "AsyncIterable" || has("next")) && (&*i.sym == "AsyncIterator" || has("@asyncIterator")) {
                    continue;
                }
                return self.err(e.span, format!("`{shown}` does not implement `{}`", i.sym));
            }
            self.type_env.borrow_mut().push(env.clone());
            let args = e.type_args.as_deref().map_or(&[][..], |t| &t.params);
            // `implements Pick<Logger, "log">`
            let c = if Self::makes_type(&i.sym, args.len()) && !self.class_ids.contains_key(&*i.sym) {
                self.made_type(e.span, &i.sym, args).and_then(|t| match t {
                    Ty::Obj(c) => Ok(c),
                    t => self.err(e.span, format!("a class cannot implement {}", self.tn(t))),
                })
            } else {
                match self.alias(i, e.type_args.as_deref()) {
                    Some(t) => t.and_then(|t| match t {
                        Ty::Obj(c) => Ok(c),
                        t => self.err(e.span, format!("a class cannot implement {}", self.tn(t))),
                    }),
                    None => self.class_named(i, e.type_args.as_deref()),
                }
            };
            self.type_env.borrow_mut().pop();
            let c = c?;
            for (name, ty) in &self.classes[c].fields {
                if !self.has_member(c, id, name, *ty) {
                    return self.err(e.span, format!("`{shown}` does not implement `{name}` of `{}`", self.classes[c].shown));
                }
            }
        }
        Ok(())
    }
}

/// Whether a body uses `this`.
#[derive(Default)]
pub(super) struct ThisUsed(pub(super) bool);

impl Visit for ThisUsed {
    fn visit_function(&mut self, _: &ast::Function) {}
    fn visit_class(&mut self, _: &ast::Class) {}
    fn visit_this_expr(&mut self, _: &ast::ThisExpr) {
        self.0 = true;
    }
}

/// An iterator's literal without `[Symbol.iterator]() { return this; }`:
/// its type would be in itself. `Compiler::iterated` knows what is meant.
fn own_iterator(o: &ast::ObjectLit) -> Option<ast::ObjectLit> {
    let method = |p: &ast::PropOrSpread, name: &str| match p {
        ast::PropOrSpread::Prop(p) => match &**p {
            ast::Prop::Method(m) if prop_name(&m.key).as_deref() == Some(name) => Some((*m.function).clone()),
            _ => None,
        },
        _ => None,
    };
    let gives_this = |p: &ast::PropOrSpread| {
        method(p, "@iterator").and_then(|f| f.body).is_some_and(|b| {
            matches!(&b.stmts[..], [ast::Stmt::Return(ast::ReturnStmt { arg: Some(e), .. })] if matches!(strip(e), ast::Expr::This(_)))
        })
    };
    if !o.props.iter().any(gives_this) {
        return None;
    }
    let mut o = o.clone();
    o.props.retain(|p| !gives_this(p));
    Some(o)
}

/// `"a" as const` as `Compiler::literals` writes the type `"a"`.
fn const_literal(e: &ast::Expr) -> Option<String> {
    let ast::Expr::TsConstAssertion(a) = strip(e) else { return None };
    match strip(&a.expr) {
        ast::Expr::Lit(ast::Lit::Str(s)) => Some(format!("s{}", s.value.to_string_lossy())),
        ast::Expr::Lit(ast::Lit::Num(n)) => Some(format!("n{}", n.value)),
        ast::Expr::Lit(ast::Lit::Bool(b)) => Some(format!("b{}", b.value)),
        _ => None,
    }
}

/// The object literal of `{ a: 1, b: ["x"] } as const`, with or without
/// `satisfies T`, if it holds nothing but literals.
pub(super) fn const_table(e: &ast::Expr) -> Option<&ast::ObjectLit> {
    fn plain(e: &ast::Expr) -> bool {
        match strip(e) {
            ast::Expr::Lit(l) => !matches!(l, ast::Lit::Regex(_)),
            ast::Expr::Unary(u) => u.op == ast::UnaryOp::Minus && matches!(strip(&u.arg), ast::Expr::Lit(ast::Lit::Num(_))),
            ast::Expr::Array(a) => a.elems.iter().all(|e| matches!(e, Some(e) if e.spread.is_none() && plain(&e.expr))),
            ast::Expr::Object(o) => o.props.iter().all(|p| matches!(p, ast::PropOrSpread::Prop(p) if matches!(&**p, ast::Prop::KeyValue(kv) if prop_name(&kv.key).is_some() && plain(&kv.value)))),
            _ => false,
        }
    }
    match strip(e) {
        ast::Expr::TsSatisfies(s) => const_table(&s.expr),
        ast::Expr::TsConstAssertion(a) => strip(&a.expr).as_object().filter(|_| plain(&a.expr)),
        _ => None,
    }
}

/// `{ kind: "a", at: { x: 1 } } as const`, with `as const` at the values.
pub(super) fn const_values(o: &ast::ObjectLit) -> ast::Expr {
    let mut o = o.clone();
    for p in &mut o.props {
        let ast::PropOrSpread::Prop(p) = p else { continue };
        let ast::Prop::KeyValue(kv) = &mut **p else { continue };
        if literal_text(&kv.value).is_some() || matches!(strip(&kv.value), ast::Expr::Object(_)) {
            let expr = kv.value.clone();
            *kv.value = ast::Expr::TsConstAssertion(ast::TsConstAssertion { span: expr.span(), expr });
        }
    }
    ast::Expr::Object(o)
}

/// `names` in an order that all of `literals` have, if there is one: `a`, `b`,
/// `c` for `{ a, c }`, `{ b }` and `{ a, b, c }`. Where two of them do not
/// agree, the first one counts.
fn one_order(literals: &[Vec<String>], mut names: Vec<String>) -> Vec<String> {
    let mut before: HashSet<(&str, &str)> = HashSet::new();
    for l in literals {
        for (i, a) in l.iter().enumerate() {
            for b in &l[i + 1..] {
                if !before.contains(&(b, a)) {
                    before.insert((a, b));
                }
            }
        }
    }
    let mut out = Vec::new();
    while !names.is_empty() {
        let next = names.iter().position(|n| !names.iter().any(|m| before.contains(&(&**m, &**n)))).unwrap_or(0);
        out.push(names.remove(next));
    }
    out
}

/// Whether computing `e` calls something.
fn has_call(e: &ast::Expr) -> bool {
    struct Calls(bool);
    impl Visit for Calls {
        fn visit_call_expr(&mut self, _: &ast::CallExpr) {
            self.0 = true;
        }
        fn visit_opt_call(&mut self, _: &ast::OptCall) {
            self.0 = true;
        }
    }
    let mut calls = Calls(false);
    e.visit_with(&mut calls);
    calls.0
}

/// `a.b?.c` as `a.b.c`, for where it is known to be there.
fn all_there(e: &ast::Expr) -> Option<ast::Expr> {
    fn plain(e: &ast::Expr) -> Option<ast::Expr> {
        let of = |m: &ast::MemberExpr| match &m.prop {
            ast::MemberProp::Computed(_) => None,
            _ => Some(ast::Expr::Member(ast::MemberExpr { obj: Box::new(plain(&m.obj)?), ..m.clone() })),
        };
        match strip(e) {
            ast::Expr::Ident(_) | ast::Expr::This(_) => Some(strip(e).clone()),
            ast::Expr::Member(m) => of(m),
            ast::Expr::OptChain(c) => match &*c.base {
                ast::OptChainBase::Member(m) => of(m),
                _ => None,
            },
            _ => None,
        }
    }
    matches!(strip(e), ast::Expr::OptChain(_)).then(|| plain(e)).flatten()
}
