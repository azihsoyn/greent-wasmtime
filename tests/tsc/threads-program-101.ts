// Signals in the style of a published package in several threads: classes that
// are declared and made with prototypes, functions joined with `&`, defaults
// with empty members and maps without types.
import { go, Mutex } from "greent:threads";

declare class Signal<T = any> {
  _value: unknown;
  _seen: number;
  _listeners: ((v: T) => void)[];
  _done?(this: Signal<T>): void;
  constructor(value?: T, options?: { done?: (this: Signal<T>) => void });
  peek(): T;
  end(): number;
  subscribe: ((f: (v: T) => void) => () => void) & ((to: { next: (v: T) => void }) => () => void);
  get value(): T;
  set value(v: T);
}
function Signal(this: Signal, value?: unknown, options?: { done?: () => void }) {
  this._value = value;
  this._seen = 0;
  this._listeners = [];
  this._done = options?.done;
  this.subscribe = (to: ((v: any) => void) | { next: (v: any) => void }) => {
    const f = typeof to === "function" ? to : (v: any) => to.next(v);
    this._listeners.push(f);
    return () => { this._listeners = this._listeners.filter((g) => g !== f); };
  };
}
Signal.prototype.peek = function () { return this._value; };
Signal.prototype.end = function () { this._done?.call(this); return this._seen; };
Object.defineProperty(Signal.prototype, "value", {
  get(this: Signal) { this._seen++; return this._value; },
  set(this: Signal, v) { this._value = v; for (const f of this._listeners) f(v); },
});

declare class Computed<T = any> extends Signal<T> {
  _fn: () => T;
  constructor(fn: () => T);
  get value(): T;
}
function Computed(this: Computed, fn: () => unknown) {
  Signal.call(this, undefined);
  this._fn = fn;
}
Computed.prototype = new Signal() as Computed;
Computed.prototype.peek = function () { return this._fn(); };
Object.defineProperty(Computed.prototype, "value", { get(this: Computed) { this._seen++; return this._fn(); } });

const defaults = { tags: [], limits: {}, step: 1 };
interface Options { tags: string[]; limits: Record<string, number>; step: number }
declare namespace Options { type Given = Partial<Options> }

function count(words: string[]): Map<string, number> {
  const all = new Map();
  for (const w of words) all.set(w, (all.get(w) ?? 0) + 1);
  return all;
}

function job(n: number): string {
  const given: Options.Given = n % 2 ? { step: n } : { tags: ["t" + n] };
  const options: Options = { ...defaults, ...given };
  const s = new Signal(n, { done: () => log.push("done " + n) });
  const log: string[] = [];
  const twice = new Computed(() => s.value * 2);
  const stop = s.subscribe((v) => log.push("f" + v));
  s.subscribe({ next: (v) => log.push("n" + v) });
  for (let i = 0; i < 200; i++) {
    s.value = s.value + options.step;
    if (i === 1) stop();
  }
  const words = count(log.map((l) => l[0]));
  s.end();
  return [n, s.peek(), twice.value, twice.peek(), words.get("f"), words.get("n"), log.at(-1), options.tags.join()].join(" ");
}

const lock = new Mutex();
let steps = 0;
const jobs = Array.from({ length: 12 }, (_, i) => go(async () => { const line = job(i); await lock.run(() => { steps += line.length; }); return line; }));
for (const j of jobs) console.log(await j);
console.log(steps);
