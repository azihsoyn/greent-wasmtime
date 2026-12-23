// `return`, `break` and `continue` out of `try` and `catch` with `finally`.
function log(s: string): void { console.log(s); }
function value(x: number): number { log("value"); return x; }
function ret(x: number): number {
  try { return value(x); } finally { log("finally"); }
}
console.log(ret(1.5));
// The value is computed before `finally` runs.
function before(): number {
  let x = 1;
  try { return x; } finally { x = 2; log(`x ${x}`); }
}
console.log(before());
// A jump in `finally` wins.
function override(): string {
  try { return "try"; } finally { return "finally"; }
}
function swallow(): string {
  try { throw new Error("lost"); } finally { return "swallowed"; }
}
console.log(override(), swallow());
function fromCatch(n: number): string {
  try {
    if (n === 0) throw new Error("zero");
    if (n === 1) return "one";
    log("no jump");
  } catch (e) {
    if (e instanceof Error) return "caught " + e.message;
  } finally {
    log("done " + `${n}`);
  }
  return "end";
}
console.log(fromCatch(0));
console.log(fromCatch(1));
console.log(fromCatch(2));
// Loops: the jump leaves the `finally`, or stays inside it.
function loops(): string {
  let s = "";
  for (let i = 0; i < 6; i++) {
    try {
      if (i === 1) continue;
      if (i === 4) break;
      for (let k = 0; k < 5; k++) { if (k === 1) continue; if (k === 3) break; s += `${k}`; }
      s += "|";
    } finally {
      s += `f${i} `;
    }
  }
  let w = 0;
  while (true) { try { w++; if (w < 3) continue; break; } finally { s += "w"; } }
  do { try { w--; continue; } finally { s += "d"; } } while (w > 0);
  return s;
}
console.log(loops());
// Nested `finally`s run from the inside out, each once.
function nested(how: number): number {
  for (let i = 0; i < 2; i++) {
    try {
      try {
        try {
          if (how === 0) return 10 + i;
          if (how === 1) break;
          if (how === 2) continue;
          if (how === 3) throw new Error("deep");
        } finally { log("a"); }
      } finally { log("b"); }
    } catch (e) { log("caught"); return 20; } finally { log(`c${i}`); }
  }
  return 30;
}
console.log(nested(0));
console.log(nested(1));
console.log(nested(2));
console.log(nested(3));
console.log(nested(4));
// A `break` in `finally` drops the inner `return`, not the outer one.
function dropped(): number {
  try { return 1; } finally {
    while (true) { try { return 2; } finally { break; } }
    log("still");
  }
}
console.log(dropped());
// A throw in `finally` replaces the `return`; one from the returned call runs `finally`.
function replaced(): number { try { return 1; } finally { throw new Error("from finally"); } }
function boom(): number { throw new Error("boom"); }
function thrown(): number { try { return boom(); } finally { log("after boom"); } }
try { replaced(); } catch (e) { if (e instanceof Error) console.log(e.message); }
try { thrown(); } catch (e) { if (e instanceof Error) console.log(e.message); }
// The same `try` again after it was left by a jump and by a throw.
function again(): string {
  let s = "";
  for (let i = 0; i < 4; i++) {
    try {
      try { if (i === 0) continue; if (i === 1) throw new Error("x"); s += "n"; } finally { s += "f"; }
      s += "e";
    } catch (e) { s += "c"; }
  }
  return s;
}
console.log(again());
// Other types, `void`, methods, constructors and closures.
class P { x: number = 0; constructor(stop: boolean) { try { if (stop) return; this.x = 1; } finally { log("ctor"); } }
  get(): P | null { try { if (this.x === 0) return null; return this; } finally { this.x++; } } }
const p0 = new P(true).get();
const p1 = new P(false).get();
console.log(p0 === null, p1 !== null ? p1.x : -1);
function early(b: boolean): void { try { if (b) return; log("late"); } finally { log("void"); } log("after"); }
early(true);
early(false);
const pick = (n: number): number | string => { try { if (n > 0) return n; return "none"; } finally { log("pick"); } };
const picked = pick(3);
if (typeof picked === "number") console.log(picked + 0.5);
const other = pick(0);
if (typeof other === "string") console.log(other);
// Closures made in `finally` and in the `try`.
function make(): (() => number)[] {
  const fs: (() => number)[] = [];
  for (let i = 0; i < 3; i++) { try { fs.push(() => i); if (i === 1) return fs; } finally { fs.push(() => i * 10); } }
  return fs;
}
const made = make();
console.log(made.length, made[0](), made[1](), made[2](), made[3]());
