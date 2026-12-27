class Q {} const f = (v) => v instanceof Q;
console.log(f(1), f("a"), f(new Q()));
const g = (v) => v instanceof Q;
console.log(g("x"));
