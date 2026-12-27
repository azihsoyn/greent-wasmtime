function first<T>(xs: T[]): T | undefined;
function first<T, D>(xs: T[], or: D): T | D;
function first(xs: any, or?: any): any { return xs.length ? xs[0] : or; }
console.log(first([1, 2]), first(["a"], 0), first([] as string[], 5));
function on(name: "n", f: (x: number) => void): void;
function on<T extends { id: number }>(name: T, f: (x: T) => void): void;
function on(name: any, f: (x: any) => void): void { f(name === "n" ? 1 : name); }
on("n", (x) => console.log(x + 1)); on({ id: 3, k: "v" }, (o) => console.log(o.id, o.k));
class Q { get<T>(f: () => T): T; get<T>(f: () => T, n: number): T[]; get(f: () => any, n?: number): any { return n === undefined ? f() : Array.from({ length: n }, () => f()); } }
const q = new Q(); console.log(q.get(() => "a").toUpperCase(), q.get(() => 1.5, 2).length, q.get<number>(() => 2) + 1);
