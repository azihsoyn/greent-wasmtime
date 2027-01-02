//! Quick ways to read, store in and call the properties of JavaScript's
//! objects. What the library finds for an object of a shape (`__Shape`) and a
//! name is kept in a cell (`__Cell` of `library.ts`), which these look up
//! before they ask the library.
//!
//! A cell of a property that the object has itself says where it is. One of a
//! property of a prototype has its value: it holds as long as the object is
//! below the same prototype, and no object that such a value came from, or
//! that was passed on the way, was changed (`__epoch`).
//!
//! Threads could see cells that are not written yet, so programs with threads
//! do without.

use swc_ecma_ast as ast;

use super::{Compiler, Func, Sig, Ty, R};

/// How many cells there are, in `library.ts` too.
const CELLS: usize = 4096;

/// The parts of records and cells.
struct Parts {
    record: String,
    get: [String; 5],
    shape: String,
    shape_id: String,
    cell: String,
    cell_get: [String; 6],
    epoch: String,
    cells: usize,
    items: usize,
    set_shape: String,
}

/// What a quick way found: `$v` has it.
const FOUND: &str = "$qv";

impl Compiler<'_> {
    fn quick_parts(&mut self, func: &mut Func) -> R<Option<Parts>> {
        if !self.decls.contains_key("__overHere") || !self.top_vars.contains_key("__cells") || self.starts_threads() {
            return Ok(None);
        }
        let Some(c) = (0..self.classes.len()).find(|&c| self.record_value(Ty::Obj(c)).is_some_and(|v| self.is_unknown(v))) else { return Ok(None) };
        let Ty::Arr(cells) = self.expr(func, &super::records::ident("__cells", swc_common::DUMMY_SP))? else { return Ok(None) };
        let epoch = self.expr(func, &super::records::ident("__epoch", swc_common::DUMMY_SP))?;
        func.emit("drop\ndrop");
        let Ty::Obj(cell) = self.non_nullish(self.elem(cells)) else { return Ok(None) };
        let field = |c: usize, name: &str| self.field(c, name).map(|(i, ty)| (self.get_field(c, i), ty));
        let all = |c: usize, names: &[&str]| names.iter().map(|n| field(c, n).map(|f| f.0)).collect::<Option<Vec<_>>>();
        let (Some((_, shape)), Some((_, Ty::Arr(items)))) = (field(c, "__shape"), field(c, "__items")) else { return Ok(None) };
        let Ty::Obj(s) = self.non_nullish(shape) else { return Ok(None) };
        let Some((id, id_ty)) = field(s, "__id") else { return Ok(None) };
        let (Some(get), Some(cell_get)) = (all(c, &["__shape", "__items", "__under", "__special", "__isUnder"]), all(cell, &["__c_shape", "__c_name", "__c_at", "__c_under", "__c_epoch", "__c_value"])) else { return Ok(None) };
        // Numbers of the library are often kept as an f64.
        let whole = |c: usize, n: &str| matches!(self.field(c, n), Some((_, Ty::Int)));
        let mut cell_get: [String; 6] = cell_get.try_into().expect("six");
        for (i, n) in [(1, "__c_name"), (2, "__c_at"), (4, "__c_epoch")] {
            if !whole(cell, n) {
                cell_get[i] += "\ni32.trunc_sat_f64_s";
            }
        }
        let epoch = format!("global.get $g___epoch{}", if epoch == Ty::Int { "" } else { "\ni32.trunc_sat_f64_s" });
        Ok(Some(Parts {
            record: self.cname(c),
            get: get.try_into().expect("five"),
            shape: self.cname(s),
            shape_id: if id_ty == Ty::Int { id } else { format!("{id}\ni32.trunc_sat_f64_s") },
            cell: self.cname(cell),
            cell_get,
            epoch,
            cells,
            items,
            set_shape: self.set_field(c, self.field(c, "__shape").expect("it has one").0),
        }))
    }

    /// Begins a block `$quick`, which ends where no cell is for `name` of the
    /// object `$p_x`, and leaves the cell in `$qc` and the record in `$qr`.
    fn quick_cell(&mut self, func: &mut Func, p: &Parts, name: usize) {
        for (n, t) in [("$qr", format!("(ref null ${})", p.record)), ("$qs", format!("(ref null ${})", p.shape)), ("$qc", format!("(ref null ${})", p.cell)), (FOUND, "eqref".into())] {
            func.raw_locals.push((n.into(), t));
        }
        let record = &p.record;
        func.emit("block $quick");
        func.emit(&format!("local.get $p_x\nref.test (ref ${record})\nif\nlocal.get $p_x\nref.cast (ref ${record})\nlocal.set $qr\nelse"));
        if self.own_properties() {
            // The table of a function.
            func.emit(&format!("local.get $p_x\nref.test (ref $CL)\ni32.eqz\nbr_if $quick\nlocal.get $p_x\nref.cast (ref $CL)\nstruct.get $CL 3\nlocal.tee {FOUND}\nref.test (ref ${record})\ni32.eqz\nbr_if $quick\nlocal.get {FOUND}\nref.cast (ref ${record})\nlocal.set $qr"));
        } else {
            func.emit("br $quick");
        }
        func.emit("end");
        self.quick_find(func, p, name);
    }

    /// Puts the cell for the shape of the record in `$qr` and `name` in `$qc`,
    /// or leaves `$quick`.
    fn quick_find(&self, func: &mut Func, p: &Parts, name: usize) {
        let Parts { get, shape_id, cell_get, cells, .. } = p;
        func.emit(&format!("global.get $g___cells\nstruct.get $V{cells} 0\nlocal.get $qr\n{}\nlocal.tee $qs\n{shape_id}\ni32.const 37\ni32.mul\ni32.const {name}\ni32.add\ni32.const {}\ni32.and\narray.get $A{cells}\nlocal.tee $qc", get[0], CELLS - 1));
        func.emit(&format!("{}\nlocal.get $qs\nref.eq\ni32.eqz\nbr_if $quick\nlocal.get $qc\n{}\ni32.const {name}\ni32.ne\nbr_if $quick", cell_get[0], cell_get[1]));
    }

    /// Leaves `$quick` unless the cell, which has a value of a prototype,
    /// still holds.
    fn quick_holds(&self, func: &mut Func, p: &Parts) {
        func.emit(&format!("local.get $qc\n{}\n{}\ni32.ne\nbr_if $quick\nlocal.get $qc\n{}", p.cell_get[4], p.epoch, p.cell_get[3]));
        func.emit(&format!("local.get $qc\n{}\ni32.const -3\ni32.eq\nif (result eqref)\nlocal.get $qr\nelse\nlocal.get $qr\n{}\nend\nref.eq\ni32.eqz\nbr_if $quick", p.cell_get[2], p.get[2]));
    }

    /// Puts what the cell finds in `$qv`.
    fn quick_value(&mut self, func: &mut Func, p: &Parts) {
        func.emit(&format!("local.get $qc\n{}\ni32.const 0\ni32.ge_s\nif", p.cell_get[2]));
        func.emit(&format!("local.get $qr\n{}\nstruct.get $V{i} 0\nlocal.get $qc\n{}\narray.get $A{i}\nlocal.set {FOUND}", p.get[1], p.cell_get[2], i = p.items));
        if let Some(d) = self.class_ids.get("__Defined").map(|&d| self.cname(d)) {
            func.emit(&format!("local.get $qr\n{}\nif\nlocal.get {FOUND}\nref.test (ref ${d})\nbr_if $quick\nend", p.get[3]));
        }
        func.emit("else");
        self.quick_holds(func, p);
        func.emit(&format!("local.get $qc\n{}\nlocal.set {FOUND}", p.cell_get[5]));
        if self.own_properties() {
            // A function has more than what is in its table, such as `name`
            // and a `prototype` that is made when it is asked for.
            func.emit(&format!("local.get {FOUND}\nref.test (ref $Und)\nif\nlocal.get $p_x\nref.test (ref $CL)\nbr_if $quick\nend"));
        }
        func.emit("end");
    }

    /// `x.name` in `$dm_get.<name>_0`.
    pub(super) fn quick_get(&mut self, func: &mut Func, name: usize) -> R<bool> {
        let Some(p) = self.quick_parts(func)? else { return Ok(false) };
        self.quick_cell(func, &p, name);
        // The function of a getter.
        func.emit(&format!("local.get $qc\n{}\ni32.const -2\ni32.eq\nif", p.cell_get[2]));
        self.quick_holds(func, &p);
        func.emit(&format!("local.get $qc\n{}\nlocal.set {FOUND}", p.cell_get[5]));
        self.quick_call(func, 0)?;
        func.emit("br $quick\nend");
        self.quick_value(func, &p);
        func.emit(&format!("local.get {FOUND}\nreturn\nend"));
        Ok(true)
    }

    /// Before the slow way of reading `name` of a function: the next time there
    /// is a cell.
    pub(super) fn quick_own(&mut self, func: &mut Func, name: &str, number: usize) -> R<()> {
        let span = swc_common::DUMMY_SP;
        func.emit("local.get $p_x\nref.test (ref $CL)\nif\nlocal.get $p_x");
        let args = vec![super::records::arg(super::records::text(name, span)), super::records::arg(super::library::number(number as f64, span))];
        let unknown = self.unknown();
        self.library_call(func, span, "__ownSeen", unknown, args, None)?;
        func.emit("end");
        Ok(())
    }

    /// `{ a: x, b: y }` as a record of any values: its shape is made once.
    /// `None` if it has anything but names that are known, each once.
    pub(super) fn quick_literal(&mut self, func: &mut Func, o: &ast::ObjectLit, ty: Ty) -> R<Option<Ty>> {
        let any = self.record_value(ty).is_some_and(|v| self.is_unknown(v));
        if !any || func.name.starts_with("__") || !self.decls.contains_key("__recordOf") || !(1..=64).contains(&o.props.len()) {
            return Ok(None);
        }
        let (mut names, mut values): (Vec<String>, Vec<ast::ExprOrSpread>) = (Vec::new(), Vec::new());
        for p in &o.props {
            let ast::PropOrSpread::Prop(p) = p else { return Ok(None) };
            let (key, value) = match &**p {
                ast::Prop::KeyValue(kv) => (&kv.key, (*kv.value).clone()),
                ast::Prop::Method(m) => (&m.key, ast::Expr::Fn(ast::FnExpr { ident: None, function: m.function.clone() })),
                ast::Prop::Shorthand(i) => {
                    names.push(i.sym.to_string());
                    values.push(super::records::arg(ast::Expr::Ident(i.clone())));
                    continue;
                }
                _ => return Ok(None),
            };
            let (ast::PropName::Ident(ast::IdentName { sym, .. }), false) = (key, value.is_invalid()) else { return Ok(None) };
            names.push(sym.to_string());
            values.push(super::records::arg(value));
        }
        let plain = |n: &String| n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') && !n.starts_with("__") && n.starts_with(|c: char| !c.is_ascii_digit());
        let once: std::collections::HashSet<&String> = names.iter().collect();
        if !names.iter().all(plain) || once.len() < names.len() {
            return Ok(None);
        }
        let names = names.join("\n");
        let next = self.kinds.borrow().len();
        let kind = *self.kinds.borrow_mut().entry(names.clone()).or_insert(next);
        self.any_array(func, o.span, &values)?;
        func.scopes.push(Default::default());
        let unknown = self.unknown();
        let list = self.array(unknown);
        self.bind_local(func, "%i", list);
        let args = vec![super::records::arg(super::library::number(kind as f64, o.span)), super::records::arg(super::records::text(&names, o.span)), super::records::arg(super::records::ident("%i", o.span))];
        let call = super::this::call("__recordOf", args.into_iter().map(|a| *a.expr).collect(), o.span);
        let got = self.expr(func, &call)?;
        func.scopes.pop();
        Ok(Some(got))
    }

    /// `__new1(f, a)` for `__construct(f, [a])`, and so on.
    pub(super) fn quick_new(&self, func: &Func, c: &ast::CallExpr) -> Option<ast::CallExpr> {
        let ast::Callee::Expr(f) = &c.callee else { return None };
        if !f.is_ident_ref_to("__construct") || func.name.starts_with("__") || !self.decls.contains_key("__new0") {
            return None;
        }
        let [of, list] = &c.args[..] else { return None };
        let ast::Expr::Array(list) = super::desugar::uncast(&list.expr) else { return None };
        if list.elems.len() > 4 || list.elems.iter().any(|a| a.as_ref().is_none_or(|a| a.spread.is_some())) {
            return None;
        }
        let args = std::iter::once(of.clone()).chain(list.elems.iter().flatten().cloned()).collect();
        let callee = super::records::ident(&format!("__new{}", list.elems.len()), c.span);
        Some(ast::CallExpr { callee: ast::Callee::Expr(Box::new(callee)), args, ..c.clone() })
    }

    /// `x.name = v` in `$dm_set.<name>_1`.
    pub(super) fn quick_set(&mut self, func: &mut Func, name: usize) -> R<bool> {
        let Some(p) = self.quick_parts(func)? else { return Ok(false) };
        self.quick_cell(func, &p, name);
        func.emit(&format!("local.get $qc\n{}\ni32.const 0\ni32.lt_s\nlocal.get $qr\n{}\ni32.or\nlocal.get $qr\n{}\ni32.or\nbr_if $quick", p.cell_get[2], p.get[3], p.get[4]));
        func.emit(&format!("local.get $qr\n{}\nstruct.get $V{i} 0\nlocal.get $qc\n{}\nlocal.get $p_a0\narray.set $A{i}\nglobal.get $undef\nreturn\nend", p.get[1], p.cell_get[2], i = p.items));
        // A new one: the object gets the shape that the cell of the name and
        // 4096 has.
        func.raw_locals.push(("$qi".into(), format!("(ref null $V{})", p.items)));
        func.raw_locals.push(("$qn".into(), "i32".into()));
        func.emit("block $quick");
        func.emit("local.get $qr\nref.is_null\nbr_if $quick");
        if self.own_properties() {
            func.emit("local.get $p_x\nref.test (ref $CL)\nbr_if $quick");
        }
        self.quick_find(func, &p, name + CELLS);
        func.emit(&format!("local.get $qr\n{}\nlocal.get $qr\n{}\ni32.or\nbr_if $quick", p.get[3], p.get[4]));
        self.quick_holds(func, &p);
        func.emit(&format!("local.get $qr\n{}\nlocal.tee $qi\nstruct.get $V{i} 1\nlocal.tee $qn\nlocal.get $qi\nstruct.get $V{i} 0\narray.len\ni32.ge_u", p.get[1], i = p.items));
        func.raw_locals.push(("$qa".into(), format!("(ref null $A{})", p.items)));
        func.emit(&format!("if\nglobal.get $undef\nlocal.get $qn\ni32.const 1\ni32.shl\ni32.const 4\ni32.add\narray.new $A{i}\nlocal.set $qa\nlocal.get $qa\ni32.const 0\nlocal.get $qi\nstruct.get $V{i} 0\ni32.const 0\nlocal.get $qn\narray.copy $A{i} $A{i}\nlocal.get $qi\nlocal.get $qa\nref.as_non_null\nstruct.set $V{i} 0\nend", i = p.items));
        func.emit(&format!("local.get $qi\nstruct.get $V{i} 0\nlocal.get $qn\nlocal.get $p_a0\narray.set $A{i}\nlocal.get $qi\nlocal.get $qn\ni32.const 1\ni32.add\nstruct.set $V{i} 1", i = p.items));
        func.emit(&format!("local.get $qr\nlocal.get $qc\n{}\nref.cast (ref ${})\n{}\nglobal.get $undef\nreturn\nend", p.cell_get[5], p.shape, p.set_shape));
        Ok(true)
    }

    /// `x.name(...)` in `$dm_<name>_<n>`.
    pub(super) fn quick_method(&mut self, func: &mut Func, name: usize, n: usize) -> R<bool> {
        let Some(p) = self.quick_parts(func)? else { return Ok(false) };
        self.quick_cell(func, &p, name);
        func.emit(&format!("local.get $qc\n{}\ni32.const -2\ni32.eq\nbr_if $quick", p.cell_get[2]));
        self.quick_value(func, &p);
        self.quick_call(func, n)?;
        func.emit("end");
        Ok(true)
    }

    /// Calls the function in `$qv` with `$p_x` as `this`, if it takes `n`
    /// values of any type, and returns what it gives.
    fn quick_call(&mut self, func: &mut Func, n: usize) -> R<()> {
        let unknown = self.unknown();
        let Ty::Fn(f) = self.fn_type(Sig { params: vec![unknown; n], ret: unknown, rest: false, infer: false, this: false, tells: None }) else { unreachable!() };
        self.views = true;
        func.raw_locals.push(("$qf".into(), "(ref null $CL)".into()));
        func.emit(&format!("local.get {FOUND}\nref.test (ref $CL)\nif\nlocal.get {FOUND}\nref.cast (ref $CL)\nlocal.tee $qf\nstruct.get $CL 1\ni32.const {f}\ni32.eq\nif"));
        if self.takes_this() {
            let asks = self.asks_this(FOUND);
            func.emit(&format!("{asks}if\nlocal.get {FOUND}"));
            let this = super::records::arg(super::records::ident("%x", swc_common::DUMMY_SP));
            self.library_call(func, swc_common::DUMMY_SP, "__giveThis", unknown, vec![this], None)?;
            func.emit("end");
        }
        func.emit("local.get $qf");
        for i in 0..n {
            func.emit(&format!("local.get $p_a{i}"));
        }
        func.emit(&format!("local.get $qf\nstruct.get $CL 0\ncall_indirect $fns (type $FT{f})\nreturn\nend"));
        // One of another type.
        func.emit(&format!("local.get {FOUND}"));
        func.this_given = self.takes_this().then(|| ("$p_x".into(), unknown));
        let args: Vec<_> = (0..n).map(|i| super::records::arg(super::records::ident(&format!("%g{i}"), swc_common::DUMMY_SP))).collect();
        let ty = self.any_call(func, swc_common::DUMMY_SP, &args)?;
        self.piece_return(func, ty)?;
        func.emit("end");
        Ok(())
    }
}
