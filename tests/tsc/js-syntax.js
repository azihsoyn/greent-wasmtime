var fib = function (n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); };
console.log(fib(20));
function* gen(n) { for (let i = 0; i < n; i++) yield i; }
console.log([...gen(4)]);
let x; console.log(x); x = 5; x = "five"; console.log(typeof x, x);
const o = { a: 1, get b() { return this.a + 1; }, c() { return this.b * 2; } }; console.log(o.c());
switch (x) { case "five": console.log("yes"); break; default: console.log("no"); }
const nums = Array.from({ length: 5 }, (_, i) => i * i); console.log(nums, Math.max(...nums));
const inv = Object.fromEntries(Object.entries({ p: 1, q: 2 }).map(([k, v]) => [v, k])); console.log(inv);
try { null.x; } catch (e) { console.log(e instanceof TypeError); }
label: for (var i = 0; i < 3; i++) for (var j = 0; j < 3; j++) if (i * j === 2) break label; console.log(i, j);
