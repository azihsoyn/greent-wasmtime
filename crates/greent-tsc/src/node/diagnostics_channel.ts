import { AsyncLocalStorage } from "async_hooks";
import { __received } from "events";

type Heard = (message: any, name: any) => void;
type Bound = { store: AsyncLocalStorage<any>; by: ((data: any) => any) | undefined };

const checked = (f: unknown): void => {
  if (typeof f !== "function") throw new __TypeCode("The \"subscription\" argument must be of type function. Received " + __received(f));
};

export class Channel {
  name: any;
  #heard: Heard[] = [];
  #stores: Bound[] = [];
  constructor(name: any) { this.name = name; }
  get hasSubscribers(): boolean { return this.#heard.length > 0 || this.#stores.length > 0; }
  subscribe(f: Heard): void {
    checked(f);
    // `publish` goes on with the array it started with.
    this.#heard = [...this.#heard, f];
  }
  unsubscribe(f: Heard): boolean {
    const i = this.#heard.indexOf(f);
    if (i < 0) return false;
    this.#heard = this.#heard.filter((_, k) => k !== i);
    return true;
  }
  publish(message: any): void {
    for (const f of this.#heard) {
      try { f(message, this.name); } catch (e) { queueMicrotask(() => { throw e; }); }
    }
  }
  bindStore(store: AsyncLocalStorage<any>, by?: (data: any) => any): void {
    this.#stores = [...this.#stores.filter((b) => b.store !== store), { store, by }];
  }
  unbindStore(store: AsyncLocalStorage<any>): boolean {
    const left = this.#stores.filter((b) => b.store !== store), had = left.length < this.#stores.length;
    this.#stores = left;
    return had;
  }
  runStores(data: any, f: (...args: any[]) => any, self?: any, ...args: any[]): any {
    let run = (): any => {
      this.publish(data);
      __giveThis(f, self);
      return f(...args);
    };
    for (const b of this.#stores) {
      const next = run, by = b.by;
      run = (): any => b.store.run(by === undefined ? data : by(data), next);
    }
    return run();
  }
}

const all = new Map<any, Channel>();
export function channel(name: any): Channel {
  const old = all.get(name);
  if (old !== undefined) return old;
  if (typeof name !== "string" && typeof name !== "symbol") throw new __TypeCode("The \"channel\" argument must be one of type string or symbol. Received " + __received(name));
  const made = new Channel(name);
  all.set(name, made);
  return made;
}
export function subscribe(name: any, f: Heard): void { channel(name).subscribe(f); }
export function unsubscribe(name: any, f: Heard): boolean { return channel(name).unsubscribe(f); }
export function hasSubscribers(name: any): boolean {
  const c = all.get(name);
  return c !== undefined && c.hasSubscribers;
}

const EVENTS: string[] = ["start", "end", "asyncStart", "asyncEnd", "error"];
export class TracingChannel {
  start: Channel;
  end: Channel;
  asyncStart: Channel;
  asyncEnd: Channel;
  error: Channel;
  constructor(from: any) {
    const of = (name: string): Channel => typeof from === "string" ? channel("tracing:" + from + ":" + name) : from[name];
    this.start = of("start");
    this.end = of("end");
    this.asyncStart = of("asyncStart");
    this.asyncEnd = of("asyncEnd");
    this.error = of("error");
  }
  #all(): Channel[] { return [this.start, this.end, this.asyncStart, this.asyncEnd, this.error]; }
  get hasSubscribers(): boolean { return this.#all().some((c) => c.hasSubscribers); }
  subscribe(handlers: any): void {
    this.#all().forEach((c, i) => { const f: any = handlers[EVENTS[i]]; if (f !== undefined && f !== null) c.subscribe(f); });
  }
  unsubscribe(handlers: any): boolean {
    let done = true;
    this.#all().forEach((c, i) => { const f: any = handlers[EVENTS[i]]; if (f !== undefined && f !== null && !c.unsubscribe(f)) done = false; });
    return done;
  }
  traceSync(f: (...args: any[]) => any, context: any = {}, self?: any, ...args: any[]): any {
    if (!this.hasSubscribers) { __giveThis(f, self); return f(...args); }
    return this.start.runStores(context, (): any => {
      try {
        __giveThis(f, self);
        const result: any = f(...args);
        context.result = result;
        return result;
      } catch (e) {
        context.error = e;
        this.error.publish(context);
        throw e;
      } finally {
        this.end.publish(context);
      }
    });
  }
  tracePromise(f: (...args: any[]) => any, context: any = {}, self?: any, ...args: any[]): any {
    if (!this.hasSubscribers) { __giveThis(f, self); return f(...args); }
    const settled = (): void => { this.asyncStart.publish(context); this.asyncEnd.publish(context); };
    return this.start.runStores(context, (): any => {
      try {
        __giveThis(f, self);
        const made: Promise<any> = Promise.resolve(f(...args));
        return made.then((result: any): any => {
          context.result = result;
          settled();
          return result;
        }, (e: any): any => {
          context.error = e;
          this.error.publish(context);
          settled();
          throw e;
        });
      } catch (e) {
        context.error = e;
        this.error.publish(context);
        throw e;
      } finally {
        this.end.publish(context);
      }
    });
  }
  traceCallback(f: (...args: any[]) => any, position: number = -1, context: any = {}, self?: any, ...args: any[]): any {
    if (!this.hasSubscribers) { __giveThis(f, self); return f(...args); }
    const at = position < 0 ? args.length + position : position, callback: any = args[at];
    if (typeof callback !== "function") throw new __TypeCode("The \"callback\" argument must be of type function. Received " + __received(callback));
    args[at] = (e: any, result: any, ...more: any[]): any => {
      if (e) {
        context.error = e;
        this.error.publish(context);
      } else {
        context.result = result;
      }
      return this.asyncStart.runStores(context, (): any => {
        try { return callback(e, result, ...more); } finally { this.asyncEnd.publish(context); }
      });
    };
    return this.start.runStores(context, (): any => {
      try {
        __giveThis(f, self);
        return f(...args);
      } catch (e) {
        context.error = e;
        this.error.publish(context);
        throw e;
      } finally {
        this.end.publish(context);
      }
    });
  }
}
export function tracingChannel(from: any): TracingChannel { return new TracingChannel(from); }
