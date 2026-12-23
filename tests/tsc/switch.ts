// `switch`: fall through, `default` anywhere, and what each case compares.
function table(x: number): string {
  switch (x) {
    case 0: return "zero";
    case 1:
    case 2: return "one or two";
    case 5: { const s = "five"; return s; }
    case -1: return "minus one";
    case 1: return "never";
    default: return "other";
  }
}
let line = "";
for (const x of [0, -0, 1, 2, 3, 4, 5, 6, -1, -2, 1.5, NaN, Infinity, 4294967296, -4294967295]) line += table(x) + ", ";
console.log(line);
function through(x: number): string {
  let s = "";
  switch (x) {
    case 1: s += "1";
    default: s += "d";
    case 2: s += "2"; break;
    case 3: s += "3";
  }
  return s;
}
console.log(through(1), through(2), through(3), through(9));
function word(s: string): number {
  switch (s) { case "a": return 1; case "b" + "c": return 2; case "": return 3; }
  return 0;
}
console.log(word("a"), word("bc"), word(""), word("d"));
// The subject is computed once, and tests only until one matches.
let n = 0;
function next(): number { n++; console.log("next", n); return n; }
switch (next()) { case next(): console.log("no"); break; case 1: console.log("yes"); break; case next(): console.log("no"); }
switch (true) { case n > 5: console.log("big"); break; case n > 1: console.log("medium"); break; default: console.log("small"); }
switch (n) {}
switch (n) { default: }
// Narrowing.
class A { a: number = 1; }
function show(x: number | string | boolean | A | null): string {
  switch (typeof x) {
    case "number": return `number ${x + 1}`;
    case "string":
    case "boolean": return typeof x === "string" ? x + "!" : x ? "yes" : "no";
    default: return x === null ? "null" : `A ${x.a}`;
  }
}
console.log(show(1), show("s"), show(true), show(null), show(new A()));
// `let` in a case, seen by a later one, and closures over it.
function shared(x: number): number {
  const fs: (() => number)[] = [];
  switch (x) { case 1: let v = 10; fs.push(() => v); case 2: v = x * 5; fs.push(() => v + 1); }
  let sum = 0;
  for (const f of fs) sum += f();
  return sum;
}
console.log(shared(1));
// Inside loops: `break` leaves the switch, `continue` the loop's pass.
function loop(): string {
  let s = "";
  for (let i = 0; i < 8; i++) {
    switch (i & 3) { case 0: continue; case 1: s += "a"; break; case 2: if (i > 4) break; s += "b"; break; case 3: s += "c"; }
    s += `${i}`;
  }
  return s;
}
console.log(loop());
// In a pure function with an integer version, past int32.
function pure(x: number, k: number): number {
  switch (k) { case 0: return x + 1; case 1: return x * 2; case 2: return -x; case 3: return x - 1; default: return pure(x, k - 4); }
}
console.log(pure(2147483647, 0), pure(2147483647, 5), 1 / pure(0, 2), pure(-2147483648, 11));
function out(x: number): number { switch (x) { case 1: try { return 1; } finally { console.log("finally"); } case 2: throw new Error("two"); } return 0; }
console.log(out(1), out(3));
