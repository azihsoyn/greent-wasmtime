function fib(k: number): number {
  return k < 2 ? k : fib(k - 1) + fib(k - 2);
}

let best = 1e9;
let r = 0;
for (let i = 0; i < 5; i++) {
  const t = performance.now();
  r = 0;
  for (let j = 0; j < 4; j++) r += fib(30);
  const d = performance.now() - t;
  if (d < best) best = d;
}
console.log("fib", best, r);
