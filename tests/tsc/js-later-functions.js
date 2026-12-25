function f(n) { const even = x => x === 0 ? true : odd(x - 1); const odd = x => x === 0 ? false : even(x - 1); return even(n); } console.log(f(10), f(7));
function g() { const go = () => done("x", 2); const done = (...a) => a.length; return go(); } console.log(g());
function h() { const show = () => total + list.length; let total = 5; const list = [1, 2]; total++; return show(); } console.log(h());
const a = () => b(); const b = () => c * 2; const c = 21; console.log(a());
function k() { const run = () => o.v; const o = { v: 3, w: "s" }; o.v = 4; return run(); } console.log(k());
