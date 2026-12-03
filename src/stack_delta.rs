//! Saved fiber stacks as differences from a template.
//!
//! Green threads parked at the same place have nearly the same stack: the same
//! return addresses and frame layout, and pointers into their own stack at the
//! same offsets from its top. Only values such as the thread's store, task or
//! guest stack pointer differ (about 50 of 278 words for a thread blocked on a
//! condition variable). A stack is kept as a template shared by all of them and,
//! per stack, the words that differ from the template's prediction.
//!
//! Prediction for word `i`: the template's word, moved by the distance between
//! the two stacks' tops if it points into the template's stack. Each differing
//! word is encoded as LEB128 numbers: the count of words skipped since the
//! previous one, then the difference from the prediction. The same few
//! differences repeat (a thread's store is 0x500 bytes from the template's, at
//! every word that points into it), so a difference among the last
//! [`RECENT`] is written as its index; a new one as [`LITERAL`] and its zigzag
//! value. Decoding gives back the exact words whatever the prediction was; a
//! poor prediction only costs space.

use std::sync::Arc;

/// A saved stack other saved stacks of the same length are encoded against.
pub struct Template {
    /// The usable range of the stack it was taken from: `[start, top)`.
    start: usize,
    top: usize,
    words: Box<[u64]>,
}

impl Template {
    pub fn new(start: usize, top: usize, words: &[u64]) -> Self {
        Self { start, top, words: words.into() }
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    fn predict(&self, i: usize, top: usize) -> u64 {
        let w = self.words[i];
        if (self.start as u64..=self.top as u64).contains(&w) {
            w.wrapping_add(top.wrapping_sub(self.top) as u64)
        } else {
            w
        }
    }
}

/// How many recent differences can be referred to by index.
const RECENT: usize = 16;
/// The code for a difference not among the recent ones; its value follows.
const LITERAL: u64 = RECENT as u64;

/// The last [`RECENT`] distinct differences, in a ring.
struct Recent {
    diffs: [u64; RECENT],
    next: usize,
}

impl Recent {
    fn new() -> Self {
        Self { diffs: [0; RECENT], next: 0 }
    }

    fn push(&mut self, diff: u64) {
        self.diffs[self.next % RECENT] = diff;
        self.next += 1;
    }
}

/// `words` (the stack whose top is `top`) relative to `t`, which has the same
/// number of words, into `out` (cleared first).
pub fn encode(t: &Template, top: usize, words: &[u64], out: &mut Vec<u8>) {
    assert_eq!(t.len(), words.len());
    out.clear();
    let mut recent = Recent::new();
    let mut next = 0;
    for (i, &w) in words.iter().enumerate() {
        let diff = w.wrapping_sub(t.predict(i, top));
        if diff == 0 {
            continue;
        }
        put(out, (i - next) as u64);
        // Slots not yet written hold 0, which no difference equals.
        match recent.diffs.iter().position(|&d| d == diff) {
            Some(k) => put(out, k as u64),
            None => {
                put(out, LITERAL);
                let d = diff as i64;
                put(out, ((d << 1) ^ (d >> 63)) as u64);
                recent.push(diff);
            }
        }
        next = i + 1;
    }
}

/// Gives every word of the stack whose top is `top` to `write`, in order.
/// `data` must come from [`encode`] with the same template and top.
pub fn decode(t: &Template, top: usize, data: &[u8], mut write: impl FnMut(usize, u64)) {
    let mut recent = Recent::new();
    let mut at = 0;
    let mut i = 0;
    while at < data.len() {
        let skip = take(data, &mut at) as usize;
        let code = take(data, &mut at);
        let diff = if code == LITERAL {
            let z = take(data, &mut at);
            let diff = (((z >> 1) as i64) ^ -((z & 1) as i64)) as u64;
            recent.push(diff);
            diff
        } else {
            recent.diffs[code as usize]
        };
        for k in i..i + skip {
            write(k, t.predict(k, top));
        }
        i += skip;
        write(i, t.predict(i, top).wrapping_add(diff));
        i += 1;
    }
    for k in i..t.len() {
        write(k, t.predict(k, top));
    }
}

fn put(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn take(data: &[u8], at: &mut usize) -> u64 {
    let mut v = 0u64;
    let mut shift = 0;
    loop {
        let b = data[*at];
        *at += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return v;
        }
        shift += 7;
    }
}

/// The templates compaction encodes against, held weakly: a template lives as
/// long as a saved stack uses it.
pub struct Templates {
    templates: Vec<std::sync::Weak<Template>>,
    /// Encoding buffers, reused so that compaction allocates only the result.
    scratch: Vec<u8>,
    best: Vec<u8>,
}

/// More templates than this means stacks parked at many different places;
/// the rest are kept whole.
const MAX_TEMPLATES: usize = 32;

impl Templates {
    pub const fn new() -> Self {
        Self { templates: Vec::new(), scratch: Vec::new(), best: Vec::new() }
    }

    /// The smallest encoding of `words` against a live template of the same
    /// length. When none is small (a quarter of the stack or less) and there
    /// is room, the stack becomes a new template, encoded as nothing. `None`
    /// keeps the stack whole.
    pub fn encode(&mut self, start: usize, top: usize, words: &[u64]) -> Option<(Arc<Template>, Box<[u8]>)> {
        self.templates.retain(|t| t.strong_count() > 0);
        let mut best: Option<Arc<Template>> = None;
        for t in self.templates.iter().filter_map(|t| t.upgrade()) {
            if t.len() != words.len() {
                continue;
            }
            encode(&t, top, words, &mut self.scratch);
            if best.is_none() || self.scratch.len() < self.best.len() {
                std::mem::swap(&mut self.scratch, &mut self.best);
                best = Some(t);
            }
        }
        let whole = words.len() * 8;
        match best {
            Some(t) if self.best.len() * 4 <= whole => Some((t, self.best[..].into())),
            _ if self.templates.len() < MAX_TEMPLATES => {
                let t = Arc::new(Template::new(start, top, words));
                self.templates.push(Arc::downgrade(&t));
                Some((t, Box::default()))
            }
            Some(t) if self.best.len() < whole => Some((t, self.best[..].into())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(t: &Template, top: usize, words: &[u64]) -> usize {
        let mut data = Vec::new();
        encode(t, top, words, &mut data);
        let mut back = vec![0xdead_beef_u64; words.len()];
        let mut seen = 0;
        decode(t, top, &data, |i, w| {
            assert_eq!(i, seen, "words come in order");
            seen += 1;
            back[i] = w;
        });
        assert_eq!(seen, words.len());
        assert_eq!(back, words);
        data.len()
    }

    /// A stack at `top` like a parked one: return addresses, pointers into
    /// itself, per-thread values.
    fn stack(top: usize, thread: u64, n: usize) -> Vec<u64> {
        (0..n)
            .map(|i| match i % 5 {
                0 => 0x1_0000_4000 + i as u64,
                1 => (top - 8 * (n - i)) as u64,
                2 => 0xa_0000_0000 + thread * 0x500,
                3 => 0,
                _ => thread,
            })
            .collect()
    }

    #[test]
    fn same_place_encodes_small() {
        let n = 278;
        let (top_a, top_b) = (0x7000_0020_0000, 0x7000_0060_0000);
        let a = stack(top_a, 1, n);
        let b = stack(top_b, 2, n);
        let t = Template::new(top_a - 0x20_0000, top_a, &a);
        assert_eq!(roundtrip(&t, top_a, &a), 0);
        let len = roundtrip(&t, top_b, &b);
        // Only the per-thread words differ: 2 in 5, about 3 bytes each.
        assert!(len < n * 8 / 4, "{len}");
    }

    #[test]
    fn anything_round_trips() {
        let n = 64;
        let mut x = 0x9e37_79b9_7f4a_7c15_u64;
        let mut rnd = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let top = 0x7000_0020_0000;
        let base: Vec<u64> = (0..n).map(|_| rnd()).collect();
        let t = Template::new(top - 0x1000, top, &base);
        for _ in 0..200 {
            let words: Vec<u64> = (0..n)
                .map(|i| match rnd() % 4 {
                    0 => base[i],
                    1 => rnd(),
                    2 => [0, u64::MAX, i64::MIN as u64, i64::MAX as u64][(rnd() % 4) as usize],
                    _ => (top - 0x800) as u64 + rnd() % 0x800,
                })
                .collect();
            roundtrip(&t, top + 0x40_0000 * (rnd() % 3) as usize, &words);
        }
    }

    #[test]
    fn templates_are_shared_and_dropped() {
        let n = 100;
        let mut ts = Templates::new();
        let (t1, d1) = ts.encode(0x10_0000, 0x20_0000, &stack(0x20_0000, 1, n)).unwrap();
        assert!(d1.is_empty());
        let (t2, d2) = ts.encode(0x30_0000, 0x40_0000, &stack(0x40_0000, 2, n)).unwrap();
        assert!(Arc::ptr_eq(&t1, &t2) && !d2.is_empty());
        // A different length gets its own template.
        let (t3, _) = ts.encode(0x50_0000, 0x60_0000, &stack(0x60_0000, 3, n + 2)).unwrap();
        assert!(!Arc::ptr_eq(&t1, &t3));
        drop((t1, t2, t3));
        ts.encode(0x10_0000, 0x20_0000, &stack(0x20_0000, 1, 8)).unwrap();
        assert_eq!(ts.templates.len(), 1, "dead templates are forgotten");
    }
}
