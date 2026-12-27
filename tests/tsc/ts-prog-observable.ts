// Observables, dependency injection, a text diff and a scheduler.
type Unsub = () => void;
interface Observer<T> { next: (v: T) => void; error?: (e: Error) => void; complete?: () => void }
class Observable<T> {
  constructor(sub: (o: Required<Observer<T>>) => Unsub | void) { this.sub = sub; }
  private readonly sub: (o: Required<Observer<T>>) => Unsub | void;
  subscribe(o: Observer<T> | ((v: T) => void)): Unsub {
    const full: Required<Observer<T>> = { error: (e) => { throw e; }, complete: () => {}, ...(typeof o === "function" ? { next: o } : o) };
    return this.sub(full) ?? (() => {});
  }
  pipe<A>(a: (s: Observable<T>) => Observable<A>): Observable<A> { return a(this); }
  static of<U>(...vs: U[]): Observable<U> { return new Observable<U>((o) => { vs.forEach((v) => o.next(v)); o.complete(); }); }
}
const map = <A, B>(f: (a: A) => B) => (s: Observable<A>) => new Observable<B>((o) => s.subscribe({ ...o, next: (v) => o.next(f(v)) }));
const filter = <A>(f: (a: A) => boolean) => (s: Observable<A>) => new Observable<A>((o) => s.subscribe({ ...o, next: (v) => { if (f(v)) o.next(v); } }));
const got: string[] = [];
Observable.of(1, 2, 3, 4).pipe(filter((n) => n % 2 === 0)).pipe(map((n) => `n${n}`)).subscribe({ next: (v) => got.push(v), complete: () => got.push("done") });
console.log(got);
class Container {
  private made = new Map<string, unknown>();
  private factories = new Map<string, (c: Container) => unknown>();
  register<T>(name: string, f: (c: Container) => T): this { this.factories.set(name, f); return this; }
  resolve<T>(name: string): T {
    if (!this.made.has(name)) { const f = this.factories.get(name); if (!f) throw new Error(`no ${name}`); this.made.set(name, f(this)); }
    return this.made.get(name) as T;
  }
}
interface Clock { now(): number } interface Logger { log(m: string): void; lines: string[] }
const c = new Container().register<Clock>("clock", () => { let t = 0; return { now: () => ++t }; }).register<Logger>("logger", (c) => { const clock = c.resolve<Clock>("clock"); const lines: string[] = []; return { lines, log: (m) => { lines.push(`${clock.now()} ${m}`); } }; });
c.resolve<Logger>("logger").log("a"); c.resolve<Logger>("logger").log("b"); console.log(c.resolve<Logger>("logger").lines);
try { c.resolve("nope"); } catch (e) { console.log(String(e)); }
function diff(a: string[], b: string[]): string[] {
  const lcs = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--) lcs[i][j] = a[i] === b[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
  const out: string[] = []; let i = 0, j = 0;
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) { out.push(" " + a[i]); i++; j++; }
    else if (j < b.length && (i === a.length || lcs[i][j + 1] >= lcs[i + 1][j])) out.push("+" + b[j++]);
    else out.push("-" + a[i++]);
  }
  return out;
}
console.log(diff("a b c d".split(" "), "a x c d e".split(" ")).join("\n"));
class Scheduler { #q: { at: number; run: () => void; id: number }[] = []; #now = 0; #id = 0;
  after(ms: number, run: () => void) { const id = ++this.#id; this.#q.push({ at: this.#now + ms, run, id }); this.#q.sort((a, b) => a.at - b.at || a.id - b.id); return id; }
  cancel(id: number) { const i = this.#q.findIndex((t) => t.id === id); return i >= 0 && this.#q.splice(i, 1).length === 1; }
  advance(ms: number) { const end = this.#now + ms; while (this.#q[0]?.at <= end) { const t = this.#q.shift()!; this.#now = t.at; t.run(); } this.#now = end; } }
const s = new Scheduler(); const ran: string[] = []; s.after(5, () => ran.push("5")); const x = s.after(3, () => ran.push("3")); s.after(1, () => { ran.push("1"); s.after(1, () => ran.push("1+1")); }); console.log(s.cancel(x), s.cancel(99)); s.advance(4); console.log(ran); s.advance(4); console.log(ran);
