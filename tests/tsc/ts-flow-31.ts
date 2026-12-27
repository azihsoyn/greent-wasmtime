const longest = (xs: string[]) => { let best; for (const x of xs) { if (best === undefined || x.length > best.length) best = x; } return best; };
const runs = (xs: number[]) => { let prev; let n = 0; for (const x of xs) { if (prev !== undefined && x < prev) n++; prev = x; } return n; };
const kind = (n: number) => { let r; if (n > 1) r = "many"; else if (n === 1) r = 1; else r = null; return r; };
function count(xs: number[]) { let i, total = 0; for (i = 0; i < xs.length; i++) total += xs[i]; return total + i; }
const never = () => { let x; return x; }; const obj = () => { let o; try { o = JSON.parse("{\"a\":1}") as { a: number }; } catch { o = null; } return o?.a; };
let last; for (const w of ["p", "q"]) last = w + "!"; console.log(last);
const pick = <T,>(xs: T[], f: (x: T) => boolean) => { let hit; for (const x of xs) if (f(x)) { hit = x; break; } return hit; };
const gen = () => { let done; const set = () => { done = true; }; set(); return done; };
console.log(longest(["a", "ccc", "bb"]), longest([]), runs([1, 3, 2, 5, 4]), kind(2), kind(1), kind(0), count([1, 2, 3]), never(), obj(), pick([1, 2, 3], (x) => x > 1), pick(["a"], (x) => x === "b"), gen());
