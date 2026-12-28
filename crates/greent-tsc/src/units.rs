//! `const c = s[i]`, where `c` is only compared with texts of one character:
//! `c` is the code unit, and no string is made. So is what `switch (s[i])`
//! compares. -1 stands for the `undefined` past the ends of the string.

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

use super::{opt::sure, Compiler, Func, Slot, Ty, R};

/// The code unit of `"a"`.
pub(super) fn unit(e: &ast::Expr) -> Option<u32> {
    let ast::Expr::Lit(ast::Lit::Str(t)) = super::strip(e) else { return None };
    let text = t.value.as_str()?;
    let mut units = text.encode_utf16();
    match (units.next(), units.next()) {
        (Some(u), None) => Some(u as u32),
        _ => None,
    }
}

/// `s` and `i` of `s.charAt(i)`.
fn char_at(e: &ast::Expr) -> Option<(&ast::Expr, &ast::Expr)> {
    let ast::Expr::Call(ast::CallExpr { callee: ast::Callee::Expr(f), args, .. }) = sure(e) else { return None };
    let ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Ident(p), .. }) = super::strip(f) else { return None };
    match &args[..] {
        [i] if i.spread.is_none() && &*p.sym == "charAt" => Some((obj, &i.expr)),
        _ => None,
    }
}

fn equality(op: ast::BinaryOp) -> bool {
    use ast::BinaryOp as B;
    matches!(op, B::EqEqEq | B::EqEq | B::NotEqEq | B::NotEq)
}

fn compares(op: ast::BinaryOp) -> bool {
    use ast::BinaryOp as B;
    equality(op) || matches!(op, B::Lt | B::LtEq | B::Gt | B::GtEq)
}

/// Whether every case is a text of one character.
pub(super) fn all_units(s: &ast::SwitchStmt) -> bool {
    s.cases.iter().any(|c| c.test.is_some()) && s.cases.iter().filter_map(|c| c.test.as_deref()).all(|t| unit(t).is_some())
}

/// How often a name is there, and how often as what is compared.
struct Uses<'n> {
    name: &'n str,
    all: usize,
    compared: usize,
    /// Whether one of these asks which is first.
    ordered: bool,
    /// How many functions around this place are inside the statements, and
    /// whether one of them uses it: closures take variables as they are.
    inside: usize,
    captured: bool,
}

impl Uses<'_> {
    fn is(&self, e: &ast::Expr) -> bool {
        matches!(sure(e), ast::Expr::Ident(i) if &*i.sym == self.name)
    }
}

impl Visit for Uses<'_> {
    fn visit_ident(&mut self, i: &ast::Ident) {
        self.all += (&*i.sym == self.name) as usize;
        self.captured |= &*i.sym == self.name && self.inside > 0;
    }

    fn visit_function(&mut self, f: &ast::Function) {
        self.inside += 1;
        f.visit_children_with(self);
        self.inside -= 1;
    }

    fn visit_arrow_expr(&mut self, f: &ast::ArrowExpr) {
        self.inside += 1;
        f.visit_children_with(self);
        self.inside -= 1;
    }

    fn visit_class(&mut self, c: &ast::Class) {
        self.inside += 1;
        c.visit_children_with(self);
        self.inside -= 1;
    }

    fn visit_object_lit(&mut self, o: &ast::ObjectLit) {
        // It can have methods.
        self.inside += 1;
        o.visit_children_with(self);
        self.inside -= 1;
    }

    fn visit_bin_expr(&mut self, b: &ast::BinExpr) {
        if compares(b.op) && (self.is(&b.left) && unit(&b.right).is_some() || self.is(&b.right) && unit(&b.left).is_some()) {
            self.compared += 1;
            self.ordered |= !equality(b.op);
        }
        b.visit_children_with(self);
    }

    fn visit_switch_stmt(&mut self, s: &ast::SwitchStmt) {
        self.compared += (self.is(&s.discriminant) && all_units(s)) as usize;
        s.visit_children_with(self);
    }
}

impl<'a> Compiler<'a> {
    /// Notes the variables of the declaration at the start of `stmts` that
    /// can be code units.
    pub(super) fn note_units(&mut self, func: &mut Func, stmts: &[ast::Stmt]) {
        let Some(ast::Stmt::Decl(ast::Decl::Var(v))) = stmts.first() else { return };
        if v.kind == ast::VarDeclKind::Var {
            return;
        }
        for d in &v.decls {
            let (ast::Pat::Ident(name), Some(init)) = (&d.name, d.init.as_deref()) else { continue };
            // Past the ends it is "", which is before every other text.
            let at = char_at(init).is_some();
            if !at && !matches!(sure(init), ast::Expr::Member(m) if m.prop.is_computed()) {
                continue;
            }
            let text = |t: &ast::TsTypeAnn| matches!(&*t.type_ann, ast::TsType::TsKeywordType(k) if k.kind == ast::TsKeywordTypeKind::TsStringKeyword);
            if name.type_ann.as_deref().is_some_and(|t| !text(t)) {
                continue;
            }
            let mut uses = Uses { name: &name.id.sym, all: 0, compared: 0, ordered: false, inside: 0, captured: false };
            stmts.visit_with(&mut uses);
            // The other one is its declaration.
            if uses.compared > 0 && uses.all == uses.compared + 1 && !uses.captured && !(at && uses.ordered) {
                func.unit_decls.insert(d.span.lo);
            }
        }
    }

    /// `const c = s[i]` of a `c` that `note_units` found; `false`, with no
    /// code, if `s` is not a string.
    pub(super) fn unit_decl(&mut self, func: &mut Func, d: &ast::VarDeclarator, name: &str) -> R<bool> {
        let Some(init) = d.init.as_deref().filter(|_| func.unit_decls.contains(&d.span.lo)) else { return Ok(false) };
        self.bind_unit(func, name, init)
    }

    /// Binds `name` to the code unit that `e` is, if it is one.
    pub(super) fn bind_unit(&mut self, func: &mut Func, name: &str, e: &ast::Expr) -> R<bool> {
        if !self.unit_value(func, e, true)? {
            return Ok(false);
        }
        let wasm = func.declare(name, Ty::Int);
        func.emit(&format!("local.set {wasm}"));
        func.units.insert(wasm);
        Ok(true)
    }

    /// The local of a variable that is a code unit.
    pub(super) fn unit_var(&self, func: &Func, e: &ast::Expr) -> Option<String> {
        let ast::Expr::Ident(i) = sure(e) else { return None };
        match func.local(&i.sym) {
            Some((local, Ty::Int, slot)) if !matches!(slot, Slot::Boxed(_)) && func.units.contains(&local) => Some(local),
            _ => None,
        }
    }

    /// The code unit that `e` is, `s[i]` or a variable for one, or -1 past the
    /// ends; `false`, with no code, if it is something else. Where it is only
    /// asked whether it is a text (`equal`), also `s.charAt(i)`.
    fn unit_value(&mut self, func: &mut Func, e: &ast::Expr, equal: bool) -> R<bool> {
        if let Some(local) = self.unit_var(func, e) {
            func.emit(&format!("local.get {local}"));
            return Ok(true);
        }
        let at = char_at(e);
        let (obj, index) = match (sure(e), at) {
            (_, Some(at)) if equal => at,
            (ast::Expr::Member(ast::MemberExpr { obj, prop: ast::MemberProp::Computed(c), .. }), _) => (&**obj, &*c.expr),
            _ => return Ok(false),
        };
        if self.aside(func, obj)?.0 != Ty::Str || !self.element_is_number(func, index)? {
            return Ok(false);
        }
        self.expr(func, obj)?;
        let s = func.temp(Ty::Str);
        func.emit(&format!("local.set {s}"));
        let i = match at {
            Some(_) => self.whole_index(func, index)?,
            None => self.element_index(func, index)?.expect("it is a number").0,
        };
        func.emit(&format!(
            "local.get {i}\nlocal.get {s}\nstruct.get $S 0\ni32.lt_u\nif (result i32)\nlocal.get {s}\ncall $str_flat\nlocal.get {i}\narray.get_u $U\nelse\ni32.const -1\nend"
        ));
        Ok(true)
    }

    /// `c === "a"` and `"a" <= c`, where `c` is a code unit; `false`, with no
    /// code, if it is not that.
    pub(super) fn unit_test(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<bool> {
        use ast::BinaryOp as B;
        if !compares(b.op) {
            return Ok(false);
        }
        let (e, u, op) = match (unit(&b.left), unit(&b.right)) {
            (None, Some(u)) => (&b.left, u, b.op),
            (Some(u), None) => {
                let op = match b.op {
                    B::Lt => B::Gt,
                    B::LtEq => B::GtEq,
                    B::Gt => B::Lt,
                    B::GtEq => B::LtEq,
                    op => op,
                };
                (&b.right, u, op)
            }
            _ => return Ok(false),
        };
        if !self.unit_value(func, e, equality(op))? {
            return Ok(false);
        }
        // Without a sign, -1 is after every unit: `undefined` is neither
        // before nor after a text.
        let code = match op {
            B::EqEqEq | B::EqEq => format!("i32.const {u}\ni32.eq"),
            B::NotEqEq | B::NotEq => format!("i32.const {u}\ni32.ne"),
            B::Lt => format!("i32.const {u}\ni32.lt_u"),
            B::LtEq => format!("i32.const {u}\ni32.le_u"),
            B::Gt => format!("i32.const {}\ni32.sub\ni32.const {}\ni32.lt_u", u + 1, 0xFFFF - u),
            B::GtEq => format!("i32.const {u}\ni32.sub\ni32.const {}\ni32.lt_u", 0x10000 - u),
            _ => unreachable!("as `compares` says"),
        };
        func.emit(&code);
        Ok(true)
    }

    /// The index `i` of `s.charAt(i)` in a local: 0 for 0.5 and NaN.
    fn whole_index(&mut self, func: &mut Func, i: &ast::Expr) -> R<String> {
        let ty = self.expr_opt(func, i)?;
        let local = func.temp(Ty::Int);
        // Far from 0 it is past the ends as it was.
        func.emit(&format!("{}local.set {local}", if ty == Ty::Int { "" } else { "i32.trunc_sat_f64_s\n" }));
        Ok(local)
    }

    /// `s.codePointAt(i)` with the string on the stack: what is no half of a
    /// pair is read here. `None`, with the string still there, if `i` cannot
    /// be read twice.
    pub(super) fn code_point_at(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Option<Ty>> {
        let [arg] = &c.args[..] else { return Ok(None) };
        if arg.spread.is_some() || !matches!(super::strip(&arg.expr), ast::Expr::Ident(_) | ast::Expr::Lit(ast::Lit::Num(_))) {
            return Ok(None);
        }
        if !matches!(self.aside_opt(func, &arg.expr)?.0, Ty::Int | Ty::Num) {
            return Ok(None);
        }
        let (s, u) = (func.temp(Ty::Str), func.temp(Ty::Int));
        func.emit(&format!("local.set {s}"));
        let i = self.whole_index(func, &arg.expr)?;
        func.emit(&format!(
            "local.get {i}\nlocal.get {s}\nstruct.get $S 0\ni32.lt_u\nif (result f64)\nlocal.get {s}\ncall $str_flat\nlocal.get {i}\narray.get_u $U\nlocal.tee {u}\ni32.const 0xfc00\ni32.and\ni32.const 0xd800\ni32.ne\nif (result f64)\nlocal.get {u}\nf64.convert_i32_u\nelse\nlocal.get {s}"
        ));
        let got = self.library_call(func, c.span, "__str_codePointAt", Ty::Str, c.args.clone(), None)?;
        self.coerce(func, c.span, Ty::Opt, got)?;
        func.emit(&format!("end\nelse\n{}\nend", self.undefined_of(Ty::Opt)));
        Ok(Some(Ty::Opt))
    }
}
