//! `const ps = [{ x: 1, y: 2 }]; draw(ps)` for a `draw(ps: Point[])`. The type
//! of the literal and `Point` are two types here, and an array of one is no
//! array of the other. Where that is an error, the next compile takes the one
//! as the other everywhere (`Spec::merged`).

use super::{objects::Object, Compiler, Ty};

/// The types found so far, as (this one, is that one), and those that are
/// being compared, as types can name themselves.
#[derive(Clone, Default)]
struct Pairs {
    found: Vec<(usize, usize)>,
    seen: Vec<(usize, usize)>,
}

impl Compiler<'_> {
    /// The class that stands for class `c`.
    pub(super) fn taken_as(&self, c: usize) -> usize {
        let mut c = c;
        // One is never merged into itself, so this ends.
        while let Some(to) = self.spec.merged.get(&self.classes[c].name).and_then(|to| self.class_ids.get(to)) {
            c = *to;
        }
        c
    }

    /// Notes which object types have to be one for `got` to be a `want`.
    pub(super) fn merge(&self, want: Ty, got: Ty) {
        let mut pairs = Pairs::default();
        if !self.merges(want, got, false, &mut pairs) {
            return;
        }
        let mut new = self.new_merged.borrow_mut();
        for (from, to) in pairs.found {
            let (from, to) = (self.taken_as(from), self.taken_as(to));
            if from != to {
                new.push((self.classes[from].name.clone(), self.classes[to].name.clone()));
            }
        }
    }

    /// Whether `got` is a `want` once some object types are one. Inside of
    /// arrays and the like (`exact`), both have to be the same type.
    fn merges(&self, want: Ty, got: Ty, exact: bool, pairs: &mut Pairs) -> bool {
        if want == got || (want.numeric() && got.numeric()) || (!exact && self.assignable(want, got)) {
            return true;
        }
        match (want, got) {
            (Ty::Arr(w), Ty::Arr(g)) => {
                let own = super::typed::STORES.len();
                w >= own && g >= own && self.merges(self.elem(w), self.elem(g), true, pairs)
            }
            (Ty::Obj(w), Ty::Obj(g)) => self.merges_objects(w, g, pairs),
            (Ty::Union(w), g) => {
                let (all, given) = (self.members(w), if let Ty::Union(g) = g { self.members(g) } else { vec![g] });
                if exact && all.len() != given.len() {
                    return false;
                }
                given.into_iter().all(|g| {
                    all.contains(&g)
                        || all.iter().any(|w| {
                            let mut tried = pairs.clone();
                            let ok = self.merges(*w, g, exact, &mut tried);
                            if ok {
                                *pairs = tried;
                            }
                            ok
                        })
                })
            }
            (Ty::Fn(w), Ty::Fn(g)) => {
                let (w, g) = (self.sig_of(w), self.sig_of(g));
                w.rest == g.rest
                    && g.params.len() <= w.params.len()
                    && w.params.iter().zip(&g.params).all(|(w, g)| self.merges(*w, *g, exact, pairs))
                    && (w.ret == Ty::Void || self.merges(w.ret, g.ret, exact, pairs))
            }
            _ => false,
        }
    }

    fn merges_objects(&self, w: usize, g: usize, pairs: &mut Pairs) -> bool {
        if pairs.seen.contains(&(w, g)) {
            return true;
        }
        pairs.seen.push((w, g));
        // `Promise<A[]>` and `Map<string, B>`.
        if let (Some((a, x)), Some((b, y))) = (&self.classes[w].generic, &self.classes[g].generic) {
            if a == b && x.len() == y.len() && (self.classes[w].object.is_none() || self.record_value(Ty::Obj(w)).is_some() || a.starts_with('{')) {
                return x.iter().zip(y).all(|(x, y)| self.merges(*x, *y, true, pairs));
            }
        }
        let shape = |c: usize| matches!(self.classes[c].object, Some(Object::Shape(_)));
        let plain = |c: usize| {
            let odd = |n: &str| n.starts_with(['#', '%', '@']) || n.starts_with("get.") || n.starts_with("set.") || n.starts_with("__");
            self.classes[c].object.is_some() && self.record_value(Ty::Obj(c)).is_none() && !self.is_tuple(c) && !self.classes[c].fields.is_empty() && !self.classes[c].fields.iter().any(|f| odd(&f.0))
        };
        if !plain(w) || !plain(g) {
            return false;
        }
        // A literal has no more fields than the type says; those that the type
        // does not need can be missing.
        let (all, given) = (&self.classes[w].fields, &self.classes[g].fields);
        let known = given.iter().all(|f| all.iter().any(|a| a.0 == f.0));
        let fits = known
            && all.iter().all(|(name, want)| match self.field(g, name) {
                Some((_, got)) => {
                    let literals = match (self.classes[w].literals.get(name), self.classes[g].literals.get(name)) {
                        (Some(w), Some(g)) => g.iter().all(|l| w.contains(l)),
                        (Some(w), None) => w.is_empty(),
                        (None, _) => true,
                    };
                    // `null` in a literal does not say what else there can be.
                    let null = self.with_null.contains(&g) && self.is_unknown(got) && self.assignable(*want, Ty::Null);
                    literals && (null || self.merges(*want, got, !shape(g), pairs))
                }
                None => shape(g) && self.takes_undefined(*want) && !self.required(w, name),
            });
        if !fits {
            return false;
        }
        // That of a literal becomes the one with a name.
        pairs.found.push(if shape(w) && !shape(g) { (w, g) } else { (g, w) });
        true
    }
}
