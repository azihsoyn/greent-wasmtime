// Types that are computed from types.
interface User {
  id: number;
  name: string;
  email?: string;
}

type Texts<T> = { [K in keyof T]: string };
type Flags<T> = { [K in keyof T]?: boolean };
type All<T> = { [K in keyof T]-?: T[K] };
type Getters<T> = { [K in keyof T as `get${Capitalize<string & K>}`]: () => T[K] };
type Boxed<T> = { [K in keyof T]: { value: T[K] } };

function texts(u: User): Texts<User> {
  return { id: String(u.id), name: u.name, email: u.email ?? "-" };
}
const t = texts({ id: 1, name: "ann" });
console.log(t.id + t.name + t.email, t);
const part: Texts<User> = { id: "7", name: "cy" };
console.log(part.email === undefined, part.email ?? "none");
const f: Flags<User> = { name: true };
console.log(f.name, f.id, f);
const every: All<User> = { id: 2, name: "bo", email: "b@x" };
console.log(every.email.length, every);
const boxed: Boxed<{ a: number; b: string }> = { a: { value: 1.5 }, b: { value: "x" } };
console.log(boxed.a.value + 1, boxed.b.value + "y");

type Name = "red" | "green" | "blue";
const counts: { [K in Name]: number } = { red: 1, green: 2, blue: 3 };
for (const k of ["red", "blue"] as Name[]) console.log(k, counts[k]);
type Handlers = { [K in Name as `on${Capitalize<K>}`]: (n: number) => string };
const h: Handlers = { onRed: (n) => "r" + n, onGreen: (n) => "g" + n, onBlue: (n) => "b" + n };
console.log(h.onRed(1), h.onBlue(2));

// Conditional types.
type Elem<T> = T extends (infer U)[] ? U : T;
type Unwrap<T> = T extends Promise<infer U> ? U : T;
type Ret<F> = F extends (...args: any[]) => infer R ? R : never;
type First<F> = F extends (a: infer A, ...rest: any[]) => any ? A : never;
type Kind<T> = T extends string ? "text" : T extends number ? "number" : "other";
const e: Elem<number[]> = 3;
const s: Elem<string> = "s";
console.log(e + 0.5, s + "!");
const u: Unwrap<Promise<string>> = "done";
console.log(u.toUpperCase());
function area(w: number, h: number): { size: number } {
  return { size: w * h };
}
const r: Ret<typeof area> = area(2, 3);
const w: First<typeof area> = 4;
console.log(r.size + w);
const kind: Kind<string> = "text";
console.log(kind);
type Fields<T> = T extends { items: (infer I)[] } ? I : never;
const item: Fields<{ items: { id: number }[] }> = { id: 9 };
console.log(item.id + 1);

// Those of the library.
type Shape = "circle" | "square" | "line";
const closed: Exclude<Shape, "line">[] = ["circle", "square"];
console.log(closed.join());
type Value = string | number | null | undefined;
const v: Exclude<Value, null | undefined> = 5;
console.log(v);
const x: Extract<Value, string> = "only";
console.log(x.length);
const args: Parameters<typeof area> = [5, 6];
console.log(area(...args).size, args[0] + args[1]);
class Point {
  x: number;
  y: number;
  constructor(x: number, y: number) {
    this.x = x;
    this.y = y;
  }
  sum(): number {
    return this.x + this.y;
  }
}
const p: InstanceType<typeof Point> = new Point(1, 2);
console.log(p.sum());
const up: Uppercase<"get"> = "GET";
console.log(up);

// In a function and a class with type parameters.
function mapValues<T extends object, R>(keys: (keyof T)[], of: (k: keyof T) => R): R[] {
  return keys.map(of);
}
console.log(mapValues<User, string>(["id", "name"], (k) => "<" + String(k) + ">"));
class Store<T> {
  listeners: { [K in keyof T]?: (v: T[K]) => void } = {};
  value: T;
  constructor(value: T) {
    this.value = value;
  }
}
const store = new Store<{ n: number; s: string }>({ n: 1, s: "a" });
store.listeners.n = (v) => console.log("n is", v + 1);
store.listeners.n(store.value.n);
console.log(store.listeners.s === undefined);
type ReadonlyDeep<T> = T extends object ? { readonly [K in keyof T]: ReadonlyDeep<T[K]> } : T;
const deep: ReadonlyDeep<{ a: { b: number }; c: string }> = { a: { b: 1 }, c: "c" };
console.log(deep.a.b + 1, deep.c);
type Json<T> = T extends Date ? string : T extends (infer E)[] ? Json<E>[] : T extends object ? { [K in keyof T]: Json<T[K]> } : T;
const j: Json<{ at: Date; tags: string[]; in: { at: Date }[] }> = { at: "now", tags: ["a"], in: [{ at: "then" }] };
console.log(j.at.length, j.tags[0], j.in[0].at);
type Tree<T> = { [K in keyof T]: T[K] } & { children?: string[] };
const tree: Tree<{ name: string }> = { name: "root", children: ["a"] };
console.log(tree.name, tree.children?.length);
type Event = { type: "add"; n: number } | { type: "clear" };
type Of<T extends string> = Extract<Event, { type: T }>;
const add: Of<"add"> = { type: "add", n: 4 };
console.log(add.n + 1);
