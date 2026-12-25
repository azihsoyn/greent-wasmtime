type Listener = (...args: any[]) => any;

class Entry {
  f: Listener;
  once: boolean;
  constructor(f: Listener, once: boolean) { this.f = f; this.once = once; }
}

export class EventEmitter {
  #all: Map<string, Entry[]> = new Map<string, Entry[]>();
  #most: number = 10;
  #add(name: string, f: Listener, once: boolean, first: boolean): this {
    if (typeof f !== "function") throw new TypeError("The \"listener\" argument must be of type function. Received " + __received(f));
    if (this.#all.has("newListener")) this.emit("newListener", name, f);
    const old = this.#all.get(name) ?? [], e = new Entry(f, once);
    // `emit` goes on with the array it started with.
    this.#all.set(name, first ? [e, ...old] : [...old, e]);
    return this;
  }
  on(name: string, f: Listener): this { return this.#add(name, f, false, false); }
  addListener(name: string, f: Listener): this { return this.#add(name, f, false, false); }
  prependListener(name: string, f: Listener): this { return this.#add(name, f, false, true); }
  once(name: string, f: Listener): this { return this.#add(name, f, true, false); }
  prependOnceListener(name: string, f: Listener): this { return this.#add(name, f, true, true); }
  off(name: string, f: Listener): this { return this.removeListener(name, f); }
  removeListener(name: string, f: Listener): this {
    const old = this.#all.get(name) ?? [];
    for (let i = old.length - 1; i >= 0; i--) {
      if (old[i].f !== f) continue;
      const left = old.filter((_, k) => k !== i);
      if (left.length === 0) this.#all.delete(name);
      else this.#all.set(name, left);
      if (this.#all.has("removeListener")) this.emit("removeListener", name, f);
      break;
    }
    return this;
  }
  removeAllListeners(name?: string): this {
    if (name === undefined) this.#all.clear();
    else this.#all.delete(name);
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
      if (e.once) this.removeListener(name, e.f);
      e.f(...args);
    }
    return true;
  }
  listenerCount(name: string): number { return (this.#all.get(name) ?? []).length; }
  listeners(name: string): Listener[] { return (this.#all.get(name) ?? []).map((e) => e.f); }
  eventNames(): string[] { return [...this.#all.keys()]; }
  setMaxListeners(n: number): this { this.#most = n; return this; }
  getMaxListeners(): number { return this.#most; }
}

function __received(x: unknown): string {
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

export default EventEmitter;
