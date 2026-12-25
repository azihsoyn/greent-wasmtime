function sieve(n) { const p = new Array(n + 1).fill(true); p[0] = p[1] = false; for (let i = 2; i * i <= n; i++) if (p[i]) for (let j = i * i; j <= n; j += i) p[j] = false; return p.reduce((c, x) => c + (x ? 1 : 0), 0); }
console.log(sieve(100));
const matrix = (n) => { const m = []; for (let i = 0; i < n; i++) { m[i] = []; for (let j = 0; j < n; j++) m[i][j] = i * j; } return m; };
console.log(matrix(3));
function memo(fn) { const cache = {}; return (k) => k in cache ? cache[k] : (cache[k] = fn(k)); }
const sq = memo((x) => { console.log("calc"); return x * x; }); console.log(sq(4), sq(4));
const text = "the cat the dog"; const count = {}; text.split(" ").forEach((w) => { count[w] = (count[w] || 0) + 1; }); console.log(count);
console.log(JSON.stringify({ a: [1, { b: null }], c: undefined }, null, 2));
console.log([3, 1, 2].sort(), [1, 10, 2].sort(), typeof null, typeof undefined, 1 / 3, "5" * "2", [] + {}, 1 + "2");
