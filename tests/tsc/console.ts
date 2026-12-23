// console.log computes every argument before it prints any of the line.
function f(x: number): number { console.log("inner", x); return x * 2; }
function name(x: string): string { console.log("name"); return x + "!"; }
function flag(): boolean { console.log("flag"); return true; }
function bad(x: number): number { if (x > 1) throw new Error("bad"); return x; }
console.log("a", 1, f(2));
console.log(f(1), "b", f(2), name("c"), flag());
console.log(f(f(3)));
// Values are those from when each argument was computed.
let n = 1;
let s = "s";
console.log(n, n++, n, (n = 10), n, s, (s += "t"), s);
let u: number | string = 1;
function change(): string { u = "text"; return "changed"; }
console.log(u, change(), u, null === null);
// Nothing of the line is printed when an argument throws.
try {
  console.log("lost", 1, bad(2));
} catch (e) {
  if (e instanceof Error) console.log("caught", e.message);
}
console.log("kept", bad(1), -0, 0.5, 2147483647 + bad(1));
class C {
  v: number = 5;
  show(): number { console.log("show", this.v); return this.v + 0.5; }
}
const c = new C();
console.log("c", c.show(), c.v++, c.v);
console.log();
