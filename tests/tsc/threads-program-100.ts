// Streams in the style of rxjs in several threads: generic classes and
// operators whose types do not say everything, iterators that are closed when
// a loop is left early, and guards of generic types.
import { go, Mutex } from "greent:threads";

interface Observer<T> { next: (v: T) => void; complete: () => void }
interface Operator<T, R> { call(to: Observer<R>, source: Stream<T>): void }
type Input<T> = Stream<T> | ArrayLike<T> | Iterable<T>;

function isStream(x: any): x is Stream<any> { return x instanceof Stream; }
const isList = <T>(x: any): x is ArrayLike<T> => x && typeof x.length === "number" && typeof x !== "function";

class Stream<T> {
  source: Stream<any> | undefined;
  operator: Operator<any, T> | undefined;
  private readonly start?: (to: Observer<T>) => void;
  constructor(start?: (to: Observer<T>) => void) { if (start) this.start = start; }
  lift<R>(operator?: Operator<T, R>): Stream<R> {
    const s = new Stream<R>();
    s.source = this;
    s.operator = operator;
    return s;
  }
  subscribe(next: (v: T) => void): void;
  subscribe(to?: Partial<Observer<T>>): void;
  subscribe(a?: ((v: T) => void) | Partial<Observer<T>>): void {
    const to: Observer<T> = typeof a === "function" ? { next: a, complete() {} } : { next: a?.next ?? (() => {}), complete: a?.complete ?? (() => {}) };
    if (this.operator) this.operator.call(to, this.source!);
    else this.start?.(to);
  }
  pipe<A>(a: (s: Stream<T>) => Stream<A>): Stream<A>;
  pipe<A, B>(a: (s: Stream<T>) => Stream<A>, b: (s: Stream<A>) => Stream<B>): Stream<B>;
  pipe(...all: ((s: Stream<any>) => Stream<any>)[]): Stream<any> { return all.reduce((s, f) => f(s), this as Stream<any>); }
}

function from<T>(x: Input<T>): Stream<T> {
  if (isStream(x)) return x;
  if (isList(x)) return new Stream<T>((to) => { for (let i = 0; i < x.length; i++) to.next(x[i]); to.complete(); });
  return new Stream<T>((to) => { for (const v of x) to.next(v); to.complete(); });
}
function map<T, R>(f: (v: T) => R): (s: Stream<T>) => Stream<R> {
  return (s) => s.lift(function (this: Observer<R>, source: Stream<T>) {
    source.subscribe({ next: (v) => this.next(f(v)), complete: () => this.complete() });
  });
}
function scan<V, A>(f: (acc: A, v: V) => A, seed?: A): (s: Stream<V>) => Stream<A> {
  let has = arguments.length >= 2;
  return (s) => new Stream<A>((to) => {
    let state: any = seed;
    s.subscribe({ next: (v) => { state = has ? f(state, v) : v; has = true; to.next(state); }, complete: () => to.complete() });
  });
}
const project = map;

class Range implements Iterable<number> {
  private readonly end: number;
  private readonly closed: (at: number) => void;
  constructor(end: number, closed: (at: number) => void) { this.end = end; this.closed = closed; }
  [Symbol.iterator](): Iterator<number> {
    let i = 0;
    return {
      next: () => i < this.end ? { value: i++, done: false } : { value: undefined, done: true },
      return: () => { this.closed(i); return { value: undefined, done: true }; },
    };
  }
}

const lock = new Mutex();
const closed: number[] = [];
let total = 0;

async function work(id: number): Promise<string> {
  let mine = 0;
  let sum = 0;
  for (let round = 0; round < 40; round++) {
    from<number>(new Range(50, () => {})).pipe(project((x) => x * id), scan((a: number, x) => a + x, 0)).subscribe((v) => { sum = v; });
    for (const x of new Range(100, (at) => { mine += at; })) if (x === id + round) break;
    let last = "";
    from<string>(["a", "b", "c"]).pipe(scan((a: string, x) => a + x)).subscribe({ next: (v) => { last = v; }, complete: () => { sum += last.length; } });
  }
  await lock.run(() => {
    total += sum;
    closed.push(mine);
  });
  return `${id}: ${sum} ${mine}`;
}

const jobs = Array.from({ length: 12 }, (_, i) => go(() => work(i)));
for (const j of jobs) console.log(await j);
closed.sort((a, b) => a - b);
console.log(total, closed.join(" "));
