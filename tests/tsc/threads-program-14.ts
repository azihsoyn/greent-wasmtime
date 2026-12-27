// An event-sourced store: commands on threads, a versioned log, projections and snapshots.
import { go, Mutex } from "greent:threads";
type Event = { kind: "opened"; id: string; owner: string } | { kind: "moved"; from: string; to: string; amount: number } | { kind: "closed"; id: string };
type Stored = Event & { readonly seq: number };
interface Projection<S> { readonly name: string; init(): S; apply: { [K in Event["kind"]]?: (s: S, e: Extract<Event, { kind: K }>) => S } }
class Log { #events: Stored[] = []; #lock = new Mutex(); append(...es: Event[]): number { return this.#lock.run(() => { for (const e of es) this.#events.push({ ...e, seq: this.#events.length + 1 }); return this.#events.length; }); } read(from = 0): readonly Stored[] { return this.#lock.run(() => this.#events.slice(from)); } }
const project = <S,>(p: Projection<S>, es: readonly Stored[], start?: S): S => es.reduce((s, e) => { const f = p.apply[e.kind] as ((s: S, e: Event) => S) | undefined; return f ? f(s, e) : s; }, start ?? p.init());
const balances: Projection<Map<string, number>> = { name: "balances", init: () => new Map(), apply: { opened: (s, e) => s.set(e.id, 100), moved: (s, e) => s.set(e.from, (s.get(e.from) ?? 0) - e.amount).set(e.to, (s.get(e.to) ?? 0) + e.amount), closed: (s, e) => { s.delete(e.id); return s; } } };
const owners: Projection<{ [owner: string]: string[] }> = { name: "owners", init: () => ({}), apply: { opened: (s, { owner, id }) => ({ ...s, [owner]: [...(s[owner] ?? []), id] }) } };
const log = new Log(); log.append(...["a", "b", "c", "d"].map((id, i): Event => ({ kind: "opened", id, owner: i % 2 ? "bob" : "ann" })));
await Promise.all(Array.from({ length: 6 }, (_, t) => go(() => { for (let i = 0; i < 10; i++) log.append({ kind: "moved", from: "abcd"[(t + i) % 4], to: "abcd"[(t + i + 1) % 4], amount: (i % 3) + 1 }); }))); log.append({ kind: "closed", id: "d" });
const [b, o] = await Promise.all([go(() => project(balances, log.read())), go(() => project(owners, log.read()))]); console.log([...b].sort(([x], [y]) => x.localeCompare(y)), o, log.read().length);
const snap = project(balances, log.read().slice(0, 4)); console.log(project(balances, log.read(4), snap).size, log.read().every((e, i) => e.seq === i + 1));
