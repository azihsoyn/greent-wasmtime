// Typed state charts with guards and nested states, driven by timers, with a persisted log; and many machines simulated on several threads.
import { go, Mutex } from "greent:threads";
import { setTimeout as sleep } from "node:timers/promises";
import assert from "node:assert/strict";

type EventBase = { type: string };
type EventNamed<E extends EventBase, T extends E["type"]> = E extends { type: T } ? E : never;
type Action<C, E> = (ctx: Readonly<C>, event: E) => Partial<C> | void;
type Transition<C, E, S extends string> = { target?: S; guard?: (ctx: Readonly<C>, event: E) => boolean; actions?: Action<C, E> | readonly Action<C, E>[] };
type StateNode<C, Ev extends EventBase, S extends string> = {
  readonly on?: { readonly [T in Ev["type"]]?: S | Transition<C, EventNamed<Ev, T>, S> | readonly Transition<C, EventNamed<Ev, T>, S>[] };
  readonly entry?: Action<C, Ev>;
  readonly exit?: Action<C, Ev>;
  readonly after?: readonly [ms: number, target: S];
  readonly final?: true;
};
interface Config<C, Ev extends EventBase, S extends string> { readonly id: string; readonly initial: NoInfer<S>; readonly context: C; readonly states: Readonly<Record<S, StateNode<C, Ev, NoInfer<S>>>>; }
type Snapshot<C, S> = { readonly value: S; readonly context: Readonly<C>; readonly step: number };
type Listener<C, Ev, S> = (now: Snapshot<C, S>, event: Ev | null, before?: Snapshot<C, S>) => void;

const asList = <T>(x: T | readonly T[] | undefined): readonly T[] => (x === undefined ? [] : Array.isArray(x) ? x : [x as T]);

class Machine<C extends object, Ev extends EventBase, S extends string> {
  readonly config: Config<C, Ev, S>;
  #now: Snapshot<C, S>;
  readonly #listeners = new Set<Listener<C, Ev, S>>();
  readonly #queue: Ev[] = [];
  #busy = false;
  #timer: ReturnType<typeof setTimeout> | undefined;
  constructor(config: Config<C, Ev, S>, from?: Snapshot<C, S>) {
    this.config = config;
    this.#now = from ?? { value: config.initial, context: { ...config.context }, step: 0 };
    if (!from) this.#enter(null as unknown as Ev);
    this.#arm();
  }
  get snapshot() { return this.#now; }
  get done(): boolean { return this.config.states[this.#now.value].final ?? false; }
  can(type: Ev["type"]): boolean { return this.config.states[this.#now.value].on?.[type] !== undefined; }
  subscribe(f: Listener<C, Ev, S>): Disposable { this.#listeners.add(f); return { [Symbol.dispose]: () => void this.#listeners.delete(f) }; }
  send(event: Ev): this {
    this.#queue.push(event);
    if (this.#busy) return this;
    this.#busy = true;
    try { for (let e; (e = this.#queue.shift()); ) this.#step(e); } finally { this.#busy = false; }
    return this;
  }
  #assign(change: Partial<C> | void) { if (change) this.#now = { ...this.#now, context: { ...this.#now.context, ...change } }; }
  #enter(event: Ev) { this.#assign(this.config.states[this.#now.value].entry?.(this.#now.context, event)); }
  #arm() {
    clearTimeout(this.#timer);
    const after = this.config.states[this.#now.value].after;
    if (after) { const [ms, target] = after; this.#timer = setTimeout(() => { const before = this.#now; this.#go(target, null); this.#tell(null, before); }, ms); }
  }
  #go(target: S, event: Ev | null) {
    this.#assign(this.config.states[this.#now.value].exit?.(this.#now.context, event as Ev));
    this.#now = { ...this.#now, value: target };
    this.#enter(event as Ev);
    this.#arm();
  }
  #tell(event: Ev | null, before: Snapshot<C, S>) { this.#now = { ...this.#now, step: this.#now.step + 1 }; for (const f of this.#listeners) f(this.#now, event, before); }
  #step(event: Ev) {
    const found = this.config.states[this.#now.value].on?.[event.type as Ev["type"]];
    const before = this.#now;
    const all = (typeof found === "string" ? [{ target: found }] : asList(found)) as readonly Transition<C, Ev, S>[];
    const t = all.find(({ guard }) => guard?.(this.#now.context, event) ?? true);
    if (!t) return;
    for (const a of asList(t.actions)) this.#assign(a(this.#now.context, event));
    if (t.target !== undefined) this.#go(t.target, event);
    this.#tell(event, before);
  }
}
const machine = <Ev extends EventBase>() => <C extends object, const S extends string>(config: Config<C, Ev, S>) => ({ start: (from?: Snapshot<C, S>) => new Machine(config, from), config });

type DoorEvent = { type: "open" } | { type: "close" } | { type: "lock"; code: string } | { type: "unlock"; code: string } | { type: "kick"; force: number };
const door = machine<DoorEvent>()({
  id: "door",
  initial: "closed",
  context: { code: null as string | null, tries: 0, opened: 0, log: [] as string[] },
  states: {
    closed: { entry: ({ log }) => ({ log: [...log, "click"] }), on: { open: { target: "open", actions: ({ opened }) => ({ opened: opened + 1 }) }, lock: { target: "locked", actions: (_, { code }) => ({ code }) } } },
    open: { on: { close: "closed", kick: { actions: ({ log }, e) => ({ log: log.concat(`thud ${e.force}`) }) } } },
    locked: {
      on: {
        unlock: [
          { guard: ({ code }, e) => e.code === code, target: "closed", actions: [() => ({ tries: 0 }), () => ({ code: null })] },
          { guard: ({ tries }) => tries >= 2, target: "alarm" },
          { actions: ({ tries }) => ({ tries: tries + 1 }) },
        ],
        kick: { guard: (_, { force }) => force > 9000, target: "broken" },
      },
    },
    alarm: { after: [20, "locked"], exit: () => ({ tries: 0 }) },
    broken: { final: true, entry: ({ log }) => ({ log: [...log, "crash"] }) },
  },
});
const d = door.start();
const seen: string[] = [];
{
  using _ = d.subscribe((now, e, before) => { seen.push(`${before?.value}-${e?.type ?? "after"}->${now.value}`); });
  d.send({ type: "open" }).send({ type: "kick", force: 3 }).send({ type: "close" }).send({ type: "lock", code: "1234" });
  for (const code of ["0", "1", "2", "3"]) d.send({ type: "unlock", code });
  assert.equal(d.snapshot.value, "alarm");
  await sleep(60);
  d.send({ type: "unlock", code: "1234" });
}
d.send({ type: "open" });
console.log(seen, d.snapshot, d.can("close"), d.can("unlock"), d.done);
const saved = JSON.parse(JSON.stringify(d.snapshot)) as typeof d.snapshot;
const restored = door.start(saved);
restored.send({ type: "close" }).send({ type: "lock", code: "x" }).send({ type: "kick", force: 1 }).send({ type: "kick", force: 9001 }).send({ type: "open" });
console.log(restored.snapshot, restored.done, d.snapshot.value);
assert.deepEqual(saved, d.snapshot);
assert.throws(() => assert.equal(restored.snapshot.value as string, "open"), { name: "AssertionError" });

// Lifts that serve calls, each machine on one thread.
type LiftEvent = { type: "call"; floor: number } | { type: "tick" };
const lift = machine<LiftEvent>()({
  id: "lift",
  initial: "idle",
  context: { at: 0, stops: [] as number[], moved: 0, served: 0 },
  states: {
    idle: { on: { call: { target: "moving", actions: (c, { floor }) => ({ stops: [...c.stops, floor] }) } } },
    moving: {
      on: {
        call: { actions: ({ stops }, e) => (stops.includes(e.floor) ? undefined : { stops: [...stops, e.floor].sort((a, b) => a - b) }) },
        tick: [
          { guard: ({ at, stops }) => stops.includes(at), target: "doors", actions: ({ at, stops, served }) => ({ stops: stops.filter((s) => s !== at), served: served + 1 }) },
          { actions: ({ at, stops, moved }) => ({ at: at + Math.sign(stops[0]! - at), moved: moved + 1 }) },
        ],
      },
    },
    doors: { on: { call: { actions: (c, { floor }) => ({ stops: [...new Set([...c.stops, floor])] }) }, tick: [{ guard: (c) => c.stops.length > 0, target: "moving" }, { target: "idle" }] } },
  },
});
const totals: Record<(typeof lift)["config"]["initial"], number> = { idle: 0, moving: 0, doors: 0 };
const guard = new Mutex();
const run = (seed: number) => {
  const m = lift.start(), next = () => (seed = (seed * 48271) % 2147483647);
  const visits: Partial<Record<keyof typeof totals, number>> = {};
  using _ = m.subscribe(({ value }) => { visits[value] = (visits[value] ?? 0) + 1; });
  for (let i = 0; i < 400; i++) m.send(next() % 5 === 0 ? { type: "call", floor: next() % 12 } : { type: "tick" });
  guard.run(() => { for (const [k, n] of Object.entries(visits) as [keyof typeof totals, number][]) totals[k] += n; });
  return m.snapshot;
};
const ends = await Promise.all(Array.from({ length: 40 }, (_, i) => go(() => run(i + 1))));
console.log(ends[0], ends.reduce((n, e) => n + e.context.served, 0), ends.reduce((n, e) => n + e.context.moved, 0), totals);
console.log(Object.groupBy(ends.map((e) => e.value), (v) => v).idle?.length, Math.max(...ends.map((e) => e.step)));
