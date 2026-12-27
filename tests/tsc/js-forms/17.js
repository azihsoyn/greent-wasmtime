const c = 31; let d; d = c === 39 ? "a" : c; console.log(d);
function f(o) { return o.m?.(3) ?? "none"; } console.log(f({ m(x) { return this.y + x; }, y: 2 }), f({}), f(new (class { m(z) { return z; } })()));
