//! `{ ...base }` with methods of `base` that use `this`: a method of an object
//! literal captures the object, so the copy gets a method that captures the
//! new object.

use std::fmt::Write as _;

use super::objects::Copied;
use super::{Compiler, Func, R, Ty};

/// A method of an object literal that uses `this`.
pub(super) struct Method {
    /// Of `$C{closure}`, the struct with what it captures.
    pub(super) closure: usize,
    /// Its place in the table of functions.
    pub(super) number: usize,
    /// The type of `this`.
    pub(super) class: usize,
    /// How many variables it captures; `this` comes after them.
    pub(super) captured: usize,
    pub(super) name: String,
}

impl Compiler<'_> {
    pub(super) fn has_function(&self, ty: Ty) -> bool {
        match ty {
            Ty::Fn(_) => true,
            Ty::Union(u) => self.members(u).iter().any(|m| matches!(m, Ty::Fn(_))),
            _ => false,
        }
    }

    /// Names the methods whose closures were made since there were `closures`:
    /// they are for field `idx` of `id`.
    pub(super) fn name_methods(&mut self, closures: usize, id: usize, idx: usize) {
        let name = &self.classes[id].fields[idx - 1].0;
        for m in self.own_this.iter_mut().filter(|m| m.closure >= closures) {
            m.name = name.clone();
        }
    }

    /// Makes the object of type `id` on the stack the `this` of the methods
    /// that it has from others.
    pub(super) fn spread_this(&mut self, func: &mut Func, id: usize, from: Copied) {
        if from.is_empty() {
            return;
        }
        let (cn, cast) = (self.cname(id), self.own_struct(id));
        let new = func.temp(Ty::Obj(id));
        func.emit(&format!("local.set {new}"));
        // Where the function may come from one of several, each is asked.
        for (idx, (c, span)) in from.into_iter().flat_map(|(idx, all)| all.into_iter().map(move |one| (idx, one))) {
            let (name, ty) = self.classes[id].fields[idx - 1].clone();
            self.respread.entry((c, id)).or_insert_with(|| (span, Default::default())).1.insert(name);
            let back = if matches!(ty, Ty::Fn(_)) { "\nref.cast (ref null $CL)" } else { "" };
            func.emit(&format!("local.get {new}{cast}\nlocal.get {new}{cast}\nstruct.get ${cn} {idx}\nlocal.get {new}\ncall $this_{c}_{id}{back}\nstruct.set ${cn} {idx}"));
        }
        func.emit(&format!("local.get {new}"));
    }

    /// `$this_<from>_<to>`: a function that comes from a `from`, for a `to`.
    pub(super) fn spread_this_funcs(&mut self) -> R<String> {
        let mut out = String::new();
        let table = if self.own_properties() { "ref.null none\n" } else { "" };
        for ((c, id), (span, names)) in &self.respread {
            let (from, to) = (Ty::Obj(*c), Ty::Obj(*id));
            let mut arms = String::new();
            for m in &self.own_this {
                let this = Ty::Obj(m.class);
                if m.class != *c && !self.assignable(from, this) {
                    continue;
                }
                if !self.assignable(this, to) {
                    if m.class == *c && names.contains(&m.name) {
                        return self.err(*span, format!("`{}` uses `this`, which the new object does not fit", m.name));
                    }
                    continue;
                }
                self.flow(this, to);
                let n = m.closure;
                let _ = write!(arms, "local.get $n\ni32.const {}\ni32.eq\nif\nlocal.get $n\nlocal.get $c\nstruct.get $CL 1\n", m.number);
                for k in 0..m.captured {
                    let _ = write!(arms, "local.get $c\nstruct.get $CL 2\nref.cast (ref $C{n})\nstruct.get $C{n} {k}\n");
                }
                let cast = match self.wt(this) {
                    t if t == "eqref" => String::new(),
                    t => format!("ref.cast {t}\n"),
                };
                let _ = write!(arms, "local.get $this\n{cast}struct.new $C{n}\n{table}struct.new $CL\nreturn\nend\n");
            }
            let _ = write!(out, "(func $this_{c}_{id} (param $f eqref) (param $this eqref) (result eqref) (local $c (ref null $CL)) (local $n i32)\n");
            if !arms.is_empty() {
                out.push_str("local.get $f\nref.test (ref $CL)\ni32.eqz\nif\nlocal.get $f\nreturn\nend\nlocal.get $f\nref.cast (ref $CL)\nlocal.tee $c\nstruct.get $CL 0\nlocal.set $n\n");
                if let Some(first) = self.first_adapter() {
                    // One that calls a function of another type.
                    let _ = write!(out, "local.get $n\ni32.const {first}\ni32.ge_u\nif\nlocal.get $n\nlocal.get $c\nstruct.get $CL 1\nlocal.get $c\nstruct.get $CL 2\nlocal.get $this\ncall $this_{c}_{id}\n{table}struct.new $CL\nreturn\nend\n");
                }
                out.push_str(&arms);
            }
            out.push_str("local.get $f)\n");
        }
        Ok(out)
    }
}
