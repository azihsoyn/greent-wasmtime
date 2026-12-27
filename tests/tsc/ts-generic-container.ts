interface Key<T> { name: string; make(): T }
interface Container { get<T>(key: Key<T>): T; has<T>(key: Key<T>): boolean; size: number }
class Simple implements Container { private made = new Map<string, unknown>(); get size() { return this.made.size; }
  get<T>(key: Key<T>): T { if (!this.made.has(key.name)) this.made.set(key.name, key.make()); return this.made.get(key.name) as T; }
  has<T>(key: Key<T>): boolean { return this.made.has(key.name); } }
const Num: Key<number> = { name: "n", make: () => 42 }, Lst: Key<string[]> = { name: "l", make: () => ["a"] };
function use(c: Container) { c.get(Lst).push("b"); return c.get(Num) + c.get(Lst).length; }
const c: Container = new Simple(); console.log(use(c), c.has(Num), c.size, c.get(Lst));
class Logged implements Container { private inner: Container; log: string[]; constructor(inner: Container, log: string[]) { this.inner = inner; this.log = log; } get size() { return this.inner.size; } get<T>(k: Key<T>): T { this.log.push(k.name); return this.inner.get(k); } has<T>(k: Key<T>): boolean { return this.inner.has(k); } }
const l = new Logged(c, []); console.log(use(l), l.log);
