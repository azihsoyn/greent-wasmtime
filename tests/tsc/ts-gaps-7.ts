// Rest parameters that are kept, generic functions in functions, and `this` of static methods.
function timed<A extends unknown[], R>(f: (...a: A) => R, log: string[]): (...a: A) => R {
  return (...a) => { log.push(`${a.length}:${JSON.stringify(a)}`); const r = f(...a); log.push(String(r)); return r; };
}
const log: string[] = [];
console.log(timed((a: number, b: string) => b.repeat(a), log)(2, "x"), timed(() => 1, log)(), timed((x: boolean) => !x, log)(true), log);
const memo = <A extends (string | number)[], R>(f: (...a: A) => R) => { const m = new Map<string, R>(); return (...a: A): R => { const k = a.join(","); if (!m.has(k)) m.set(k, f(...a)); return m.get(k)!; }; };
let calls = 0; const add = memo((a: number, b: number) => { calls++; return a + b; }); console.log(add(1, 2), add(1, 2), add(2, 2 ** 31), calls);
const cb: (a: number, b: string) => string = (...all) => all.map((x) => typeof x).join() + all[1].length + all[0]; console.log(cb(-0, "abc"));
abstract class Model {
  id = 0;
  static create<T extends Model>(this: new () => T, id: number): T { const m = new this(); m.id = id; return m; }
  static many<T extends Model>(this: new () => T, n: number): T[] { return Array.from({ length: n }, (_, i) => { const m = new this(); m.id = i; return m; }); }
  static count = 7;
  abstract label(): string;
}
class User extends Model { role = "u"; label() { return `user ${this.id}`; } }
class Admin extends User { level = 9; label() { return "admin of " + super.label(); } }
class Post extends Model { title = "t"; label() { return this.title + this.id; } }
console.log(User.create(3).label(), Admin.create(4).level, Admin.create(5), Post.many(2).map((p) => p.label()), Model.count);
function outer(n: number, tag: string) {
  const wrap = <T>(x: T): [T, number] => [x, n];
  function twice<T>(x: T, times = 2): T[] { return times === 0 ? [] : [x, ...twice(x, times - 1)]; }
  const both = <A, B>(a: A, b: B) => ({ a, b, tag });
  return { one: wrap("a"), two: wrap(true), all: twice(n), pair: both(1, "x"), three: twice(tag, 3) };
}
console.log(outer(2 ** 31, "t"));
