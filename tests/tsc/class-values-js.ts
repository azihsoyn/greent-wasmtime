// Classes of TypeScript and of JavaScript as values in one program.
import { pick, is, make, Box, put, randomBytes } from "./js/class-values.js";
class A { static id = "a"; static of(n: number) { return new A(n); } n: number; constructor(n: number) { this.n = n; } }
class B extends A { static id = "b"; }
class E extends Error {}
type T = { Err: typeof E };
const t: T = { Err: E };
const f = (c: typeof A) => [c.id, c.of(2).n, new c(3) instanceof B, new c(4).n];
console.log(f(A), f(B), B.of(3).n, B.id);
try { throw new t.Err("x"); } catch (e) { console.log(e instanceof t.Err, e instanceof E, (e as Error).message); }
const C = pick(true), D = pick(false);
console.log(new C(1).x, new D(2).x, is(new D(1), C), is(new C(1), D), D.k);
console.log(is(new A(1), A), is(new B(1), A), is(new A(1), B), make(A, 5).n, make(B, 6) instanceof B);
console.log(put(new Box(3), "twice", 20).v, new Box(1).twice, randomBytes(4).length);
