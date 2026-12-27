// Chosen types, mixins with members that may be missing, and lists of unions.
type Shape = { readonly kind: "c"; r: number } | { readonly kind: "r"; w: number; h: number };
type Kind = Shape["kind"];
type Of<K extends Kind> = Extract<Shape, { kind: K }>;
const area: { [K in Kind]: (s: Of<K>) => number } = { c: (s) => s.r * s.r * 3, r: ({ w, h }) => w * h };
const measure = <K extends Kind>(s: Of<K>) => (area[s.kind as K] as (s: Of<K>) => number)(s);
console.log(measure({ kind: "c", r: 2 }), measure({ kind: "r", w: 2, h: 5 }));

interface Animal {
  name: string;
  speak?(): string;
  tag?: { v: { n: number } };
}
const loud = <T extends new (...a: any[]) => Animal>(B: T) =>
  class extends B {
    loud() {
      return (this.speak?.() ?? this.name).toUpperCase();
    }
    number() {
      return this.tag?.v.n ?? -1;
    }
  };
class Dog implements Animal {
  name = "rex";
  tag = { v: { n: 3 } };
  speak() {
    return "woof";
  }
}
class Fish implements Animal {
  name = "nemo";
}
const [dog, fish] = [new (loud(Dog))(), new (loud(Fish))()];
console.log(dog.loud(), dog.number(), fish.loud(), fish.number());

const found = (xs: string[] | number[]) => xs.join("-") + xs.slice(1).length + xs.some((v) => v === "a" || v === 2);
console.log(found([1, 2]), found(["b"]), found(["b", "a"]));
type Rule<T> = { [K in keyof T]?: ((v: T[K]) => string | false)[] };
const validate = <T extends object>(o: T, rules: Rule<T>) => {
  const errors: Partial<Record<keyof T, string[]>> = {};
  for (const k of Object.keys(rules) as (keyof T)[]) {
    const found = rules[k]!.map((f) => f(o[k])).filter((e): e is string => e !== false);
    if (found.length) errors[k] = found;
  }
  return errors;
};
console.log(
  validate({ name: "", age: 5 }, { name: [(v) => v === "" && "required", (v) => v.length < 2 && "short"], age: [(v) => v < 18 && "young"] }),
);

const flat = (o: object, p = ""): Record<string, unknown> =>
  Object.entries(o).reduce((a, [k, v]) => (v && typeof v === "object" ? { ...a, ...flat(v, `${p}${k}.`) } : { ...a, [p + k]: v }), {});
console.log(flat({ a: { b: 1, c: { d: "x" } }, e: [1, 2] }));
const odd = (xs: number[]): number[][] => xs.reduce((a, x) => (x % 2 ? [...a, [x]] : a), []);
console.log(odd([1, 2, 3]));

console.log(Uint8Array.from("abc", (c) => c.charCodeAt(0)), Uint8Array.from("123", Number), Int16Array.from(new Set([1, 2]), (x, i) => x * i));
