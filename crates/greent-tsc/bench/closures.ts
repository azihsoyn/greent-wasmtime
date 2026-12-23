// Calls through two closures, one with a captured variable that it writes.

function make(k: number): (x: number) => number { let n = 0; return (x: number): number => { n = n + x * k; return n; }; }
function other(k: number): (x: number) => number { return (x: number): number => x - k; }
function run(f: (x: number) => number, g: (x: number) => number, rounds: number): number {
  let s = 0;
  for (let i = 0; i < rounds; i++) { s = s + f(1) + g(2); }
  return s;
}
let best = 1e9;
let r = 0;
for (let w = 0; w < 5; w++) {
  const t = performance.now();
  r = run(make(3), other(1), 20000000);
  best = Math.min(best, performance.now() - t);
}
console.log(r, Math.round(best / 40000000 * 1e8) / 100, "ns per call");
