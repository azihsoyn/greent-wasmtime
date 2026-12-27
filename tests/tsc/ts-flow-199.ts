// A small reactive store: signals, computed values, effects and batches.
type Dispose = () => void;
interface Source { readonly watchers: Set<Watcher> }
interface Watcher { sources: Set<Source>; notify(): void }
let active: Watcher | null = null;
let depth = 0;
const pending = new Set<Watcher>();
function track(s: Source): void { if (active) { s.watchers.add(active); active.sources.add(s); } }
function trigger(s: Source): void { for (const w of [...s.watchers]) depth > 0 ? pending.add(w) : w.notify(); }
function unlink(w: Watcher): void { for (const s of w.sources) s.watchers.delete(w); w.sources.clear(); }
class Signal<T> implements Source {
  readonly watchers = new Set<Watcher>();
  #value: T;
  constructor(value: T) { this.#value = value; }
  get value(): T { track(this); return this.#value; }
  set value(v: T) { if (Object.is(v, this.#value)) return; this.#value = v; trigger(this); }
  update(f: (v: T) => T): this { this.value = f(this.#value); return this; }
  peek() { return this.#value; }
}
class Computed<T> implements Source, Watcher {
  readonly watchers = new Set<Watcher>();
  sources = new Set<Source>();
  runs = 0;
  #dirty = true;
  #value?: T;
  #f: () => T;
  constructor(f: () => T) { this.#f = f; }
  notify() { if (!this.#dirty) { this.#dirty = true; trigger(this); } }
  get value(): T {
    track(this);
    if (this.#dirty) {
      unlink(this);
      const before = active;
      active = this;
      try { this.#value = this.#f(); this.runs++; this.#dirty = false; } finally { active = before; }
    }
    return this.#value!;
  }
}
function effect(f: () => void | Dispose): Dispose {
  let cleanup: void | Dispose;
  const w: Watcher = { sources: new Set(), notify() { run(); } };
  const run = () => { if (typeof cleanup === "function") cleanup(); unlink(w); const before = active; active = w; try { cleanup = f(); } finally { active = before; } };
  run();
  return () => { unlink(w); if (typeof cleanup === "function") cleanup(); };
}
function batch<T>(f: () => T): T {
  depth++;
  try { return f(); } finally { if (--depth === 0) { const all = [...pending]; pending.clear(); all.forEach((w) => w.notify()); } }
}
const log: string[] = [];
const first = new Signal("Ada"), last = new Signal("Lovelace"), age = new Signal<number | null>(null);
const full = new Computed(() => `${first.value} ${last.value}`);
const label = new Computed(() => (age.value === null ? full.value : `${full.value} (${age.value})`));
const stop = effect(() => { const text = label.value; log.push(`show ${text}`); return () => { log.push(`hide ${text}`); }; });
first.value = "Grace"; batch(() => { first.value = "Alan"; last.value = "Turing"; age.value = 41; }); age.update((a) => (a ?? 0) + 1); first.value = "Alan"; stop(); last.value = "x";
console.log(log.join("\n")); console.log(full.runs, label.runs, full.value, first.watchers.size, age.peek());
type Unwrap<T> = { [K in keyof T]: T[K] extends Signal<infer V> ? V : T[K] };
function snapshot<T extends Record<string, Signal<any> | string>>(o: T): Unwrap<T> { return Object.fromEntries(Object.entries(o).map(([k, v]) => [k, v instanceof Signal ? v.peek() : v])) as Unwrap<T>; }
console.log(snapshot({ first, last, kind: "person" }));
