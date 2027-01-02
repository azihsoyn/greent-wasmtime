type Listener = (...args: any[]) => any;

class Entry {
  f: Listener;
  once: boolean;
  constructor(f: Listener, once: boolean) { this.f = f; this.once = once; }
}

export class EventEmitter {
  // `(await import("events")).default`
  static get default(): any { return EventEmitter; }
  #all: Map<string, Entry[]> = new Map<string, Entry[]>();
  #most: number = 10;
  #add(name: string, f: Listener, once: boolean, first: boolean): this {
    if (typeof f !== "function") throw new __TypeCode("The \"listener\" argument must be of type function. Received " + __received(f));
    if (this.#all.has("newListener")) this.emit("newListener", name, f);
    const old = this.#all.get(name) ?? [], e = new Entry(f, once || this.#once === f);
    // `emit` goes on with the array it started with.
    this.#all.set(name, first ? [e, ...old] : [...old, e]);
    return this;
  }
  on(name: string, f: Listener): this { return this.#add(name, f, false, false); }
  addListener(name: string, f: Listener): this { return this.#add(name, f, false, false); }
  prependListener(name: string, f: Listener): this { return this.#add(name, f, false, true); }
  // What `once` adds with a class's own `on`, and the one that is taken away.
  #once: Listener | null = null;
  #spent: Entry | null = null;
  once(name: string, f: Listener): this {
    if (typeof f !== "function") return this.#add(name, f, true, false);
    const before = this.#once;
    this.#once = f;
    try { this.on(name, f); } finally { this.#once = before; }
    return this;
  }
  prependOnceListener(name: string, f: Listener): this {
    if (typeof f !== "function") return this.#add(name, f, true, true);
    const before = this.#once;
    this.#once = f;
    try { this.prependListener(name, f); } finally { this.#once = before; }
    return this;
  }
  // The same function in Node: a class that has its own of one keeps the other.
  off(name: string, f: Listener): this { return this.#remove(name, f); }
  removeListener(name: string, f: Listener): this { return this.#remove(name, f); }
  #remove(name: string, f: Listener): this {
    const old = this.#all.get(name) ?? [];
    for (let i = old.length - 1; i >= 0; i--) {
      if (this.#spent !== null && this.#spent.f === f ? old[i] !== this.#spent : old[i].f !== f) continue;
      const left = old.filter((_, k) => k !== i);
      if (left.length === 0) this.#all.delete(name);
      else this.#all.set(name, left);
      if (this.#all.has("removeListener")) this.emit("removeListener", name, f);
      break;
    }
    return this;
  }
  removeAllListeners(...names: any[]): this {
    if (!this.#all.has("removeListener")) {
      if (names.length === 0) this.#all.clear();
      else this.#all.delete(__text(names[0]));
      return this;
    }
    if (names.length === 0) {
      for (const n of this.eventNames()) if (n !== "removeListener") this.removeAllListeners(n);
      this.removeAllListeners("removeListener");
      this.#all.clear();
      return this;
    }
    const name = __text(names[0]);
    for (const e of [...(this.#all.get(name) ?? [])].reverse()) this.removeListener(name, e.f);
    return this;
  }
  emit(name: string, ...args: any[]): boolean {
    const all = this.#all.get(name);
    if (all === undefined) {
      if (name === "error") {
        const e: unknown = args.length > 0 ? args[0] : undefined;
        if (e instanceof Error) throw e;
        throw new Error("Unhandled error. (" + (typeof e === "string" ? "'" + e + "'" : __inspect(e)) + ")");
      }
      return false;
    }
    for (const e of all) {
      if (e.once) {
        this.#spent = e;
        this.removeListener(name, e.f);
        this.#spent = null;
      }
      // Not as a method of `e`.
      const f = e.f;
      __giveThis(f, this);
      f(...args);
    }
    return true;
  }
  listenerCount(name: string, f?: Listener | null): number {
    const all = this.#all.get(name) ?? [];
    return f === undefined || f === null ? all.length : all.filter((e) => e.f === f).length;
  }
  listeners(name: string): Listener[] { return (this.#all.get(name) ?? []).map((e) => e.f); }
  // What `once` was given is in a function that takes itself away.
  rawListeners(name: string): Listener[] {
    return (this.#all.get(name) ?? []).map((e): Listener => {
      if (!e.once) return e.f;
      const f: any = (...args: any[]): any => { if (!(this.#all.get(name) ?? []).includes(e)) return undefined; this.#spent = e; this.removeListener(name, e.f); this.#spent = null; const g = e.f; __giveThis(g, this); return g(...args); };
      f.listener = e.f;
      return f;
    });
  }
  // Symbols come last.
  eventNames(): string[] {
    const all = [...this.#all.keys()];
    return [...all.filter((n) => typeof n !== "symbol"), ...all.filter((n) => typeof n === "symbol")];
  }
  setMaxListeners(n: number): this { this.#most = n; return this; }
  getMaxListeners(): number { return this.#most; }
}

export function __received(x: unknown): string {
  return x === undefined || x === null ? "" + x : "type " + typeof x + " (" + __inspect(x) + ")";
}

class Waiting {
  #of: EventEmitter;
  #name: string;
  #settle: (e: unknown, args: any[]) => void;
  #failed: Listener;
  #done: Listener;
  constructor(of: EventEmitter, name: string, settle: (e: unknown, args: any[]) => void) {
    this.#of = of;
    this.#name = name;
    this.#settle = settle;
    this.#failed = (...args: any[]): any => this.#end(args[0], []);
    this.#done = (...args: any[]): any => this.#end(undefined, args);
    of.once(name, this.#done);
    if (name !== "error") of.once("error", this.#failed);
  }
  #end(e: unknown, args: any[]): void {
    this.#of.removeListener(this.#name, this.#done);
    this.#of.removeListener("error", this.#failed);
    this.#settle(e, args);
  }
}

export function once(of: EventEmitter, name: string): Promise<any[]> {
  return new Promise<any[]>((resolve, reject) => {
    new Waiting(of, name, (e, args) => { if (e !== undefined) reject(e); else resolve(args); });
  });
}

// `for await (const args of on(e, "data", { signal }))`
class Arriving {
  #of: EventEmitter;
  #name: string;
  #came: any[][] = [];
  #wanted: { resolve: (r: IteratorResult<any[], any>) => void; reject: (e: unknown) => void }[] = [];
  #error: unknown = undefined;
  #ended: boolean = false;
  #take: Listener;
  #failed: Listener;
  constructor(of: EventEmitter, name: string, options?: { signal?: AbortSignal; close?: string[] }) {
    this.#of = of;
    this.#name = name;
    this.#take = (...args: any[]): any => {
      const w = this.#wanted.shift();
      if (w !== undefined) w.resolve({ value: args, done: false }); else this.#came.push(args);
    };
    this.#failed = (...args: any[]): any => { this.#fail(args[0]); };
    of.on(name, this.#take);
    if (name !== "error") of.on("error", this.#failed);
    for (const c of options?.close ?? []) of.once(c, () => { this.#end(); });
    const signal = options?.signal;
    if (signal === undefined) return;
    const stop = (): void => {
      const e = new Error("The operation was aborted", { cause: signal.reason });
      e.name = "AbortError";
      this.#fail(e);
    };
    if (signal.aborted) stop(); else signal.addEventListener("abort", stop, { once: true });
  }
  #leave(): void {
    this.#ended = true;
    this.#of.removeListener(this.#name, this.#take);
    this.#of.removeListener("error", this.#failed);
  }
  #end(): void {
    this.#leave();
    for (const w of this.#wanted.splice(0)) w.resolve({ value: undefined, done: true });
  }
  #fail(e: unknown): void {
    const w = this.#wanted.shift();
    if (w !== undefined) w.reject(e); else this.#error = e;
    this.#end();
  }
  next(): Promise<IteratorResult<any[], any>> {
    if (this.#came.length > 0) return Promise.resolve<IteratorResult<any[], any>>({ value: this.#came.shift()!, done: false });
    if (this.#error !== undefined) {
      const e = this.#error;
      this.#error = undefined;
      return Promise.reject(e);
    }
    if (this.#ended) return Promise.resolve<IteratorResult<any[], any>>({ value: undefined, done: true });
    return new Promise<IteratorResult<any[], any>>((resolve, reject) => { this.#wanted.push({ resolve, reject }); });
  }
  stop(): void { this.#end(); }
}

export async function* on(of: EventEmitter, name: string, options?: { signal?: AbortSignal; close?: string[] }): AsyncGenerator<any[], void, unknown> {
  const all = new Arriving(of, name, options);
  try {
    while (true) {
      const r = await all.next();
      if (r.done) return;
      yield r.value;
    }
  } finally {
    all.stop();
  }
}

export default EventEmitter;
