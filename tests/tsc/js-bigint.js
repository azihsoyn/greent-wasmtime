{ const a = 5n; let b = a; b++; b += 2n; console.log(a, b, b--, b, -b, ~b, b ** 3n, typeof b, b > 3, b == 7n, b === 7n, b === 7, 1n + 2n); }
{ const f = (n) => n <= 1n ? 1n : n * f(n - 1n); console.log(f(25n), String(f(20n)), f(5n) / 7n, f(5n) % 7n); }
{ try { console.log(1n + 1); } catch (e) { console.log(e.name, e.message); } try { console.log(+1n); } catch (e) { console.log(e.name, e.message); } try { 1n / 0n; console.log(1n / 0n); } catch (e) { console.log(e.name, e.message); } }
{ try { BigInt(1.5); } catch (e) { console.log(e.name, e.message); } try { BigInt("a1"); } catch (e) { console.log(e.name, e.message); } try { JSON.stringify({ a: 1n }); } catch (e) { console.log(e.name, e.message); } }
{ const m = new Map(); m.set(1n, "x"); m.set("1", "y"); m.set(1, "z"); console.log(m.get(1n), m.size, m, [1n, 2n].indexOf(2n), new Set([1n, 1n, 1]).size, [10n, 9n, 1n].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))); }
{ const x = (1n << 64n) | 1n; console.log(x & 1n, (x >> 64n) ^ 3n, "v" + x, `${x}`, x.toString(2).length, [1n, 2n].reduce((a, b) => a + b), [1, 2].map((v) => BigInt(v)), { a: 1n }); }
{ let i = 0; for (; i < 3; i++) ; const n = 7; console.log(i | 1, n & 3, ~n, n ** 2, i++ + ++i, n > 2n, 2n > n, "2" == 2n, 1n == true, 0n ? 1 : 2, !0n, 1n && 2n); }
{ const g = (a, b) => { while (b) [a, b] = [b, a % b]; return a; }; console.log(g(2n ** 80n, 6n ** 20n), g(12, 18)); const o = { c: 1n }; o.c++; o.c *= 5n; console.log(o, o.c--, o.c); }
