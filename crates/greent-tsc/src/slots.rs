//! Locals that are not in use at the same time share one, in functions that
//! have very many: wasm allows 50,000 in a function, and the statements of all
//! files are in one.
//!
//! A local shares only if it is set before every read, whatever way the
//! function took: its first use is a `local.set` or `local.tee`, and all its
//! uses are in the block of that first one. It is in use up to its last use, or
//! up to the end of a loop that starts after the first use and holds the last.

use std::collections::HashMap;

/// A function with fewer locals keeps them.
const MANY: usize = 5_000;

struct Use {
    first: usize,
    last: usize,
    /// The block of the first use, by its number.
    block: usize,
    shares: bool,
}

/// `locals` with their types, and `code` that uses them.
pub(super) fn share(locals: Vec<(String, String)>, code: String) -> (Vec<(String, String)>, String) {
    let many = std::env::var("GREENT_TSC_SHARE_LOCALS").ok().and_then(|v| v.parse().ok()).unwrap_or(MANY);
    // Nested expressions are not in the order of the text.
    if locals.len() < many || ["(then", "(block", "(loop", "(if", "(local."].iter().any(|t| code.contains(t)) {
        return (locals, code);
    }
    let number: HashMap<&str, usize> = locals.iter().enumerate().map(|(i, (l, _))| (&**l, i)).collect();
    let mut uses: Vec<Option<Use>> = locals.iter().map(|_| None).collect();
    // The blocks that are open: number, where it starts, whether it is a loop.
    let mut open = vec![(0, 0, false)];
    let mut blocks = 0;
    // The locals last used in each open loop, which are in use up to its end.
    let mut held: Vec<Vec<usize>> = vec![Vec::new()];
    for (at, line) in code.lines().enumerate() {
        let mut words = line.split_ascii_whitespace();
        while let Some(w) = words.next() {
            match w {
                "block" | "loop" | "if" | "try_table" => {
                    blocks += 1;
                    open.push((blocks, at, w == "loop"));
                    held.push(Vec::new());
                }
                "else" => {
                    blocks += 1;
                    open.last_mut().expect("in an `if`").0 = blocks;
                }
                "end" => {
                    let (_, start, is_loop) = open.pop().expect("a block");
                    let inner = held.pop().expect("a block");
                    if is_loop {
                        for &l in &inner {
                            let u = uses[l].as_mut().expect("used");
                            if u.first <= start {
                                u.last = at;
                            }
                        }
                    }
                    if let Some(outer) = held.last_mut() {
                        outer.extend(inner);
                    }
                }
                "local.get" | "local.set" | "local.tee" => {
                    let Some(&l) = words.next().and_then(|l| number.get(l)) else { continue };
                    let here = open.last().expect("the function").0;
                    match &mut uses[l] {
                        Some(u) => {
                            u.last = at;
                            u.shares &= open.iter().any(|b| b.0 == u.block);
                        }
                        u => *u = Some(Use { first: at, last: at, block: here, shares: w != "local.get" }),
                    }
                    if open.iter().any(|b| b.2) {
                        held.last_mut().expect("the function").push(l);
                    }
                }
                _ => {}
            }
        }
    }
    let mut order: Vec<usize> = (0..locals.len()).filter(|&l| uses[l].as_ref().is_some_and(|u| u.shares)).collect();
    order.sort_by_key(|&l| uses[l].as_ref().map(|u| u.first));
    // The locals that are free, by type, and those in use, by their last use.
    let mut free: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut busy: std::collections::BinaryHeap<(std::cmp::Reverse<usize>, usize)> = Default::default();
    let mut slot: Vec<usize> = (0..locals.len()).collect();
    for l in order {
        let u = uses[l].as_ref().expect("used");
        while let Some(&(std::cmp::Reverse(last), s)) = busy.peek() {
            if last >= u.first {
                break;
            }
            busy.pop();
            free.entry(&locals[s].1).or_default().push(s);
        }
        slot[l] = free.get_mut(&*locals[l].1).and_then(Vec::pop).unwrap_or(l);
        busy.push((std::cmp::Reverse(u.last), slot[l]));
    }
    let mut out = String::with_capacity(code.len());
    for line in code.lines() {
        let mut named = false;
        for (i, w) in line.split_ascii_whitespace().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(if named { number.get(w).map_or(w, |&l| &locals[slot[l]].0) } else { w });
            named = matches!(w, "local.get" | "local.set" | "local.tee");
        }
        out.push('\n');
    }
    let left = locals.iter().enumerate().filter(|(l, _)| slot[*l] == *l && uses[*l].is_some()).map(|(_, l)| l.clone()).collect();
    (left, out)
}
