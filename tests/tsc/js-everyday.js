"use strict";
// An event emitter, a queue, a small state machine and text output.
const { log } = console;
function Emitter() { const handlers = Object.create(null); return { on(name, f) { (handlers[name] || (handlers[name] = [])).push(f); return this; }, emit(name, ...args) { const hs = handlers[name] || []; hs.forEach(h => h(...args)); return hs.length; } }; }
const em = Emitter(); em.on("a", (x, y) => log("a", x, y)).on("a", x => log("again", x)); log(em.emit("a", 1, 2), em.emit("none"));
const memo = fn => { const seen = new Map(); return n => { if (seen.has(n)) return seen.get(n); const v = fn(n); seen.set(n, v); return v; }; }; const sq = memo(n => { log("compute", n); return n * n; }); log(sq(4), sq(4));
const compose = (...fs) => x => fs.reduceRight((v, f) => f(v), x); log(compose(x => x + 1, x => x * 2)(5)); const curry = f => a => b => f(a, b); log(curry((a, b) => a - b)(5)(3));
const pad = (s, n) => String(s).padStart(n, "0"); const fmt = s => `${pad(Math.floor(s / 60), 2)}:${pad(s % 60, 2)}`; log(fmt(75), fmt(3599));
const text = "the cat sat on the mat the end"; const freq = text.split(" ").reduce((m, w) => { m[w] = (m[w] || 0) + 1; return m; }, {}); log(Object.entries(freq).sort(([a, x], [b, y]) => y - x || a.localeCompare(b)).slice(0, 3));
const uniq = [...new Set([3, 1, 3, 2])].sort((a, b) => a - b); log(uniq, Math.max(...uniq), uniq.indexOf(2)); const chunk = (xs, n) => { const out = []; for (let i = 0; i < xs.length; i += n) out.push(xs.slice(i, i + n)); return out; }; log(chunk([1, 2, 3, 4, 5], 2));
const groupBy = (xs, f) => xs.reduce((acc, x) => { const k = f(x); (acc[k] ||= []).push(x); return acc; }, {}); log(groupBy([1, 2, 3, 4], x => x % 2 ? "odd" : "even"));
function* range(a, b) { for (let i = a; i < b; i++) yield i; } log([...range(0, 4)], Array.from(range(2, 5), x => x * x)); let total = 0; for (const x of range(1, 5)) total += x; log(total);
const zip = (a, b) => a.map((x, i) => [x, b[i]]); log(zip([1, 2], ["a", "b"]), Object.fromEntries(zip(["x", "y"], [1, 2]))); const flat = [[1, [2]], [3]].flat(Infinity); log(flat, [1, 2].flatMap(x => [x, x * 10]));
const wait = ms => new Promise(r => setTimeout(r, ms)); async function main() { const rs = await Promise.all([1, 2, 3].map(async n => { await wait(4 - n); return n * 2; })); log(rs); try { await Promise.reject(new Error("bad")); } catch ({ message }) { log(message); } finally { log("done"); } } main().then(() => log("end"));
