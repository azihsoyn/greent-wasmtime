// Parameters whose type only their default value tells.
const one = () => 1;
function made() { return { a: "a" }; }
const plus = (v = one()) => v + 1;
const name = (v: ReturnType<typeof made> = made()) => v.a + 1;
const both = (v = settings.b.c, w = settings.a) => v + w;
const settings = { a: 1, b: { c: "x" } };
const LIST = ["a"];
const joined = (xs = LIST, s = new Set<string>(["k"])) => xs.join() + s.size;
const several = (v = Math.max(1, 2), t = Date.now(), u = [3, 1].map(String)) => [v, t > 0, u];
class A { static make() { return new A(); } x = 1; }
const added = (a = A.make(), b = new A()) => a.x + b.x;
const base = 10;
class C { at: number; constructor(at = base * 2) { this.at = at; } add(by = base) { return this.at + by; } #own(n = base) { return n; } own() { return this.#own(); } }
const later = async (v = one()) => v + 1;
function* each(v = one()) { yield v; }
console.log(plus(), plus(3), name(), name({ a: "b" }), both(), both("q", 3), joined(), joined(["q", "r"]));
console.log(several(), added(), new C().add(), new C(1).add(2), new C().own(), await later(), [...each()], ((v = one()) => v)());
