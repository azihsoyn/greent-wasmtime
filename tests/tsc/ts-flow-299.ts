// `??=`, `||=` and `&&=` of a field that a variable names, and lengths of
// functions with defaults.
const groups: { [K in "ok" | "err"]?: string[] } = {};
for (const s of ["ok:1", "err:2", "ok:3"]) {
  const [k, v] = s.split(":") as ["ok" | "err", string];
  (groups[k] ??= []).push(v);
}
console.log(groups);

let calls = 0;
const make = () => {
  calls++;
  return 7;
};
const o: { a?: number; b?: number } = { a: 1 };
for (const k of ["a", "b", "a", "b"] as const) o[k] ??= make();
console.log(o, calls);

const p = { a: 0, b: 2 };
for (const k of ["a", "b"] as const) {
  p[k] ||= 5;
  const x = (p[k] &&= p[k] + 1);
  console.log(x);
}
console.log(p);

const f = (a: number, b = a * 2, ...c: number[]) => a + b + c.length;
const g: (a: number) => number = f;
const rest = (...c: number[]) => c.length;
function h(a: number, b?: number, c = 1) {
  return a + (b ?? 0) + c;
}
console.log(f.length, g.length, rest.length, h.length, g.name, f(1), rest(1, 2), h(1));
export {};
