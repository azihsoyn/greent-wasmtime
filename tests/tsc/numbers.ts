function collatz(n: number): number { let c = 0; while (n !== 1) { n = n % 2 === 0 ? n / 2 : 3 * n + 1; c++; } return c; }
let s = 0;
for (let i = 0; i < 20; i++) { if (i === 3) continue; if (i > 15) break; s += collatz(i + 1); }
let k = 5; let post = k++; let pre = ++k;
console.log("sum", s, post, pre, -7 % 3, 7.5 % 2, s > 10 && !(s < 0), 1 / 4, Math.sqrt(2) > 1.41);
let d = 3; do { d -= 1; } while (d > 0);
console.log(d, NaN === NaN, 0.1 + 0.2 > 0.3);
