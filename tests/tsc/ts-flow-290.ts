// The rest of an object without a key that is computed.
const o = { a: 1, b: 2, c: 3 };
const drop = <T extends object, K extends keyof T>(x: T, k: K): Omit<T, K> => {
  const { [k]: _, ...rest } = x;
  return rest;
};
const r = drop(o, "b");
console.log(r, r.a, drop(o, "a").c, drop({ q: "x", z: [1] }, "q").z, o);

function split<T extends object, K extends keyof T>(x: T, k: K) {
  const { [k]: gone, ...rest } = x;
  return [gone, rest] as const;
}
const [id, others] = split({ id: 1, name: "n" }, "id");
console.log(id, others);

const key = "b";
const { [key]: value, ...left } = { a: 1, b: 2 };
console.log(value, left);

type P = { a: number; b: string; c?: boolean };
const without = (p: P, k: keyof P): Partial<P> => {
  const { [k]: _, ...rest } = p;
  return rest;
};
const p: P = { a: 1, b: "x" };
const keys: (keyof P)[] = ["a", "b", "c"];
for (const k of keys) console.log(k, without(p, k), without({ ...p, c: true }, k));
const { a: first, [keys[1]!]: second, ...third } = { ...p, c: false };
console.log(first, second, third, p);

class State<T extends object> {
  readonly value: T;
  constructor(value: T) { this.value = value; }
  without<K extends keyof T>(k: K): Omit<T, K> {
    const { [k]: _, ...rest } = this.value;
    return rest;
  }
}
console.log(new State({ x: 1, y: 2 }).without("x"));
