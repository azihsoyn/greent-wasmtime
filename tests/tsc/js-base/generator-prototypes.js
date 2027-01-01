const A = Object.getPrototypeOf(Object.getPrototypeOf(async function* () {}).prototype);
function next() { return this.i; } Object.defineProperty(next, "name", { value: "next" });
const u = Object.create(A, { next: { enumerable: true, configurable: true, writable: true, value: next } });
class I { constructor(i) { this.i = i; } }
function make(i) { const o = Object.create(u); o.i = i; return o; }
console.log(make(3).next(), next.name, Object.getPrototypeOf(u) === A);
