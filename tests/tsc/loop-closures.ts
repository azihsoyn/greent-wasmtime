// Closures that capture `let` variables of a `for`: each pass has its own.
const fs: (() => number)[] = [];
for (let i = 0; i < 3; i++) fs.push(() => i);
console.log(fs[0](), fs[1](), fs[2]());

// A closure that writes to the variable changes the loop.
const steps: (() => number)[] = [];
for (let i = 0; i < 10; i++) {
  const skip = (): void => { i += 2; };
  steps.push(() => i);
  if (i < 6) skip();
}
let line = "";
for (let k = 0; k < steps.length; k++) line += `${steps[k]()} `;
console.log(line);

// A write after the pass stays in that pass's variable.
const incs: (() => number)[] = [];
for (let i = 0; i < 2; i++) incs.push(() => ++i);
console.log(incs[0](), incs[0](), incs[1](), incs[0]());

// `continue`, `break`, and several variables, one not captured.
const pairs: (() => string)[] = [];
for (let i = 0, s = "x", n = 0.5; i < 6; i++, s += "x", n *= 2) {
  if (i === 1) continue;
  if (i === 4) break;
  pairs.push(() => `${i}:${s}`);
  if (n > 100) console.log("never");
}
for (let k = 0; k < pairs.length; k++) console.log(pairs[k]());

// Closures in the initializer, the test and the update.
let first: () => number = () => -1;
let tests = 0;
const seen: (() => number)[] = [];
for (let i = 0, g = () => i; ((): boolean => { tests++; return i < 3; })(); (() => { i++; })()) {
  if (i === 0) first = g;
  seen.push(() => i);
}
console.log(first(), tests, seen[0](), seen[1](), seen[2]());

// Without an update, and with the update in the body.
const late: (() => number)[] = [];
for (let i = 0; i < 3; ) { late.push(() => i); i++; }
console.log(late[0](), late[1](), late[2]());

// Nested loops, in a function, with a captured parameter.
function grid(w: number, h: number): (() => string)[] {
  const out: (() => string)[] = [];
  for (let y = 0; y < h; y++) {
    for (let x = y; x < w; x++) out.push(() => `${x},${y}/${w}`);
  }
  return out;
}
const cells = grid(3, 2);
let all = "";
for (let i = 0; i < cells.length; i++) all += cells[i]() + " ";
console.log(all);

// Overflow past int32 and -0.
const big: (() => number)[] = [];
for (let i = 2147483646; i < 2147483650; i++) big.push(() => i);
console.log(big[0](), big[1](), big[2](), big[3]());
const zero: (() => number)[] = [];
for (let z = 1; zero.length < 2; z *= -0) zero.push(() => 1 / z);
console.log(zero[0](), zero[1]());

// `const` in the body and in the head.
const same: (() => number)[] = [];
for (const c = 4; same.length < 2; ) { const d = same.length; same.push(() => c + d); }
console.log(same[0](), same[1]());

// A `var` is one variable for all passes.
const shared: (() => number)[] = [];
for (var v = 0; v < 3; v++) shared.push(() => v);
console.log(shared[0](), shared[2]());
