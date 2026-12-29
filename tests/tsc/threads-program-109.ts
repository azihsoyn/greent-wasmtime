import { go, Mutex } from "greent:threads";

// A small library of streams, written as rxjs is.
interface Sink<T> { next: (value: T) => void; complete: () => void }
interface Operator<T, R> { (source: Flow<T>): Flow<R> }
type Input<T> = Flow<T> | ArrayLike<T> | Iterable<T>;
type TruthyOf<T> = T extends false | 0 | "" | null | undefined ? never : T;

class Flow<T> {
  private run?: (this: Flow<T>, sink: Sink<T>) => void;
  constructor(run?: (this: Flow<T>, sink: Sink<T>) => void) { if (run) this.run = run; }
  subscribe(next?: ((value: T) => void) | null, complete?: () => void): void {
    this.run?.({ next: next ?? (() => {}), complete: complete ?? (() => {}) });
  }
  pipe(): Flow<T>;
  pipe<A>(a: Operator<T, A>): Flow<A>;
  pipe<A, B>(a: Operator<T, A>, b: Operator<A, B>): Flow<B>;
  pipe<A, B, C>(a: Operator<T, A>, b: Operator<A, B>, c: Operator<B, C>): Flow<C>;
  pipe(...all: Operator<any, any>[]): Flow<any> { return all.reduce((s: Flow<any>, f) => f(s), this as Flow<any>); }
}

const iterates = (x: any): x is Iterable<any> => typeof x?.[Symbol.iterator] === "function";
function from<T>(input: Input<T>): Flow<T> {
  if (input instanceof Flow) return input;
  if (iterates(input)) return new Flow<T>((s) => { for (const v of input) s.next(v); s.complete(); });
  throw new TypeError("not a stream");
}
function map<T, R>(f: (value: T, index: number) => R): Operator<T, R> {
  return (source) => new Flow((s) => { let i = 0; source.subscribe((v) => s.next(f(v, i++)), () => s.complete()); });
}
function filter<T, S extends T>(f: (value: T, index: number) => value is S): Operator<T, S>;
function filter<T>(f: BooleanConstructor): Operator<T, TruthyOf<T>>;
function filter<T>(f: (value: T, index: number) => boolean): Operator<T, T>;
function filter<T>(f: (value: T, index: number) => boolean): Operator<T, T> {
  return (source) => new Flow((s) => { let i = 0; source.subscribe((v) => { if (f(v, i++)) s.next(v); }, () => s.complete()); });
}
function mergeMap<T, R>(f: (value: T) => Input<R>): Operator<T, R> {
  return (source) => new Flow((s) => { source.subscribe((v) => from(f(v)).subscribe((r) => s.next(r)), () => s.complete()); });
}
function toArray<T>(): Operator<T, T[]> {
  return (source) => new Flow((s) => { const all: T[] = []; source.subscribe((v) => { all.push(v); }, () => { s.next(all); s.complete(); }); });
}
function* upTo(n: number) { for (let i = 0; i < n; i++) yield i; }

const lock = new Mutex();
const sizes = new Map<number, number>();
const lines: string[] = new Array(8).fill("");

function work(id: number): void {
  let sum = 0, lists = 0, longest = "";
  for (let k = 0; k < 60; k++) {
    from(upTo(40)).pipe(
      map((n) => n * (id + 1) + k),
      filter((n) => n % 3 !== 0),
      mergeMap((n) => (n % 2 === 0 ? [n, n + 1] : new Set([n]))),
    ).subscribe((n) => { sum += n; });
    from("some words, given one by one").pipe(filter((c) => c !== " "), toArray()).subscribe((all) => {
      lists += all.length;
      const word = all.slice(0, k % 7).join("");
      if (word.length > longest.length) longest = word;
    });
    from(from([1, 2, 3])).pipe(map((v, i) => v * i)).subscribe((v) => { sum += v; });
    lock.run(() => { sizes.set(k, (sizes.get(k) ?? 0) + sum % 7); });
  }
  lines[id] = [id, sum, lists, longest].join(" ");
}

const all = Array.from({ length: 8 }, (_, id) => go(() => work(id)));
for (const t of all) await t;
console.log(lines.join("\n"));
console.log([...sizes.keys()].length, [...sizes.values()].reduce((a, b) => a + b, 0));
