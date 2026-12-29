import { go, Mutex } from "greent:threads";
import * as path from "node:path";

type C<T = {}> = new (...a: any[]) => T;
class Base { id: number; constructor(id = 0) { this.id = id; } }
function Tagged<B extends C<Base>>(Parent: B, tag: string, times = 2) {
  return class extends Parent { tag() { return tag.repeat(times) + this.id; } };
}
const A = Tagged(Base, "a"), B = Tagged(Tagged(Base, "x"), "b", 3);
const Scaled = (k: number) => class extends Base { get v() { return this.id * k; } };
class Three extends Scaled(3) { next() { return new Three(this.v + 1); } }

// Each call has static fields of its own.
function table(name: string) {
  return class Row {
    static made = 0;
    static last = "";
    key: string;
    constructor(key: string) { this.key = `${name}/${key}`; Row.made++; Row.last = this.key; }
  };
}

const flow: { <A, B>(f: (a: A) => B): (a: A) => B; <A, B, C>(f: (a: A) => B, g: (b: B) => C): (a: A) => C } =
  (...fs: Function[]) => (x: any) => fs.reduce((v, f) => f(v), x);

const tools = { path };
const lock = new Mutex();
const Shared = table("shared");
const lines: string[] = new Array(8).fill("");

function work(id: number): void {
  const Own = table("t" + id);
  const show = flow((n: number) => n * 2, (n) => `<${n}>`);
  let length = 0, three = new Three(1), last = "";
  for (let i = 0; i < 1500; i++) {
    const a = new A(i), b = new B(i);
    length += a.tag().length + b.tag().length;
    if (b instanceof Base && !(a instanceof B)) length++;
    three = three.id > 1000 ? new Three(1) : three.next();
    new Own(String(i));
    last = tools.path.join("r", "..", show(i));
    if (i % 50 === 0) lock.run(() => { new Shared("s"); });
  }
  lines[id] = [id, length, three.id, Own.made, Own.last, last].join(" ");
}

const all = Array.from({ length: 8 }, (_, id) => go(() => work(id)));
for (const t of all) await t;
console.log(lines.join("\n"));
console.log(Shared.made, Shared.last);
