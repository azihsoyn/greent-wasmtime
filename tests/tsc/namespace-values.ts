// Namespaces as values, their types, and types of files that are imported in
// place.
import * as lists from "./namespace-values/lists.ts";
import * as mixed from "./namespace-values/mixed.ts";
import { type Name, map } from "./namespace-values/names.ts";
type T = import("./namespace-values/mixed.ts").T;
type K = keyof typeof lists;
type J = keyof typeof import("./namespace-values/lists.ts");
const t: T = { n: 1 };
console.log(t);
const names = ["two", "one"] as const satisfies K[];
for (const n of names) console.log(n, lists[n]);
const j: J = "one";
console.log(Object.keys(lists), Object.entries(lists).flatMap(([k, v]) => v.map((x) => [x, k])), j, "two" in lists);
const by = Object.fromEntries(Object.entries(lists).flatMap(([k, v]) => v.map((x) => [x, k]))) as Record<string, K>;
console.log(by);
const pick = (o: typeof mixed) => o.f(o.one.length) + new o.C().k;
console.log(pick(mixed), Object.keys(mixed));
interface O { n?: Name }
const o: O = { n: "one" };
const f = (n: Name | undefined) => n ?? "none";
console.log(o, f(undefined), f("two"), map);
