import { go, Mutex } from "greent:threads";

declare const tag: unique symbol;
type Repr<T, E> = [kind: "Ok", value: T] | [kind: "Err", error: E];

class ResultImpl<T, E> {
  private repr: Repr<T, E>;
  declare readonly [tag]: [T, E];
  constructor(repr: Repr<T, E>) { this.repr = repr; }
  static ok(): Result<number, never>;
  static ok<T, E = never>(value: T): Result<T, E>;
  static ok<T, E = never>(value?: T): Result<number, E> | Result<T, E> {
    return arguments.length === 0
      ? (new ResultImpl<number, E>(["Ok", -1]) as Result<number, E>)
      : (new ResultImpl<T, E>(["Ok", value as T]) as Result<T, E>);
  }
  static err<T = never, E = unknown>(error: E): Result<T, E> {
    return new ResultImpl<T, E>(["Err", error]) as Result<T, E>;
  }
  get variant(): "Ok" | "Err" { return this.repr[0]; }
  get isOk() { return this.repr[0] === "Ok"; }
  get value(): T | never {
    if (this.repr[0] === "Err") throw new Error("no value");
    return this.repr[1];
  }
  get error(): E | never {
    if (this.repr[0] === "Ok") throw new Error("no error");
    return this.repr[1];
  }
  map<U>(f: (value: T) => U): Result<U, E> {
    return (this.repr[0] === "Ok" ? Result.ok(f(this.repr[1])) : this) as Result<U, E>;
  }
  toString(): string { return `${this.repr[0]}(${this.repr[1]})`; }
}
interface ResultConstructor { ok: typeof ResultImpl.ok; err: typeof ResultImpl.err }
interface Ok<T, E> extends Omit<ResultImpl<T, E>, "error"> { readonly variant: "Ok"; isOk: true; value: T }
interface Err<T, E> extends Omit<ResultImpl<T, E>, "value"> { readonly variant: "Err"; isOk: false; error: E }
const Result: ResultConstructor = ResultImpl as ResultConstructor;
type Result<T, E> = Ok<T, E> | Err<T, E>;
const ok = ResultImpl.ok;
const err = ResultImpl.err;

const lock = new Mutex();
const names = new Map<string, Name>();
class Name {
  text!: string;
  uses = 0;
  constructor(text: string) {
    const old = names.get(text);
    if (old) {
      old.uses++;
      return old;
    }
    this.text = text;
    names.set(text, this);
  }
}

const show = (x: unknown): string =>
  typeof x === "object" && x !== null && "toString" in x && typeof x["toString"] === "function" ? x.toString() : JSON.stringify(x);

const lines: string[] = new Array(8).fill("");
function work(id: number): void {
  let total = 0, failed = 0, shown = 0;
  for (let i = 0; i < 3000; i++) {
    const r = i % 7 === id % 7 ? err<number, string>("e" + (i % 3)) : ok<number, string>(i);
    const more = r.map((x) => x * 2);
    if (more.isOk) total += more.value;
    else failed += more.error.length;
    shown += show(more).length + show(i).length;
  }
  lock.run(() => { new Name("n" + (id % 3)); });
  lines[id] = [id, total, failed, shown, show(ok()), show(err({ id }).map(String))].join(" ");
}

const all = Array.from({ length: 8 }, (_, id) => go(() => work(id)));
for (const t of all) await t;
console.log(lines.join("\n"));
console.log([...names.values()].map((n) => n.text + ":" + n.uses).sort().join());
