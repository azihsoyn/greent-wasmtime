// An event-sourced bank: commands, events, projections, a saga, snapshots, optimistic concurrency, and accounts handled on several threads.
import { go, Mutex, Channel } from "greent:threads";
import { createHash } from "node:crypto";
import { EventEmitter } from "node:events";

declare const brand: unique symbol;
type Brand<T, B extends string> = T & { readonly [brand]: B };
type AccountId = Brand<string, "AccountId">;
type Cents = Brand<number, "Cents">;
const accountId = (s: string): AccountId => { if (!/^acc-\d+$/.test(s)) throw new TypeError(`bad account id: ${s}`); return s as AccountId; };
const cents = (n: number): Cents => { if (!Number.isSafeInteger(n)) throw new RangeError(`bad amount: ${n}`); return n as Cents; };
const money = (c: Cents) => new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" }).format(c / 100);

interface EventMap {
  opened: { owner: string; at: string };
  deposited: { amount: Cents; note?: string };
  withdrawn: { amount: Cents; note?: string };
  held: { transfer: string; amount: Cents };
  released: { transfer: string };
  closed: Record<never, never>;
}
type EventName = keyof EventMap;
type DomainEvent = { [K in EventName]: { readonly type: K; readonly data: Readonly<EventMap[K]>; readonly version: number } }[EventName];
type EventOf<K extends EventName> = Extract<DomainEvent, { type: K }>;
type Draft = { [K in EventName]: { type: K; data: EventMap[K] } }[EventName];
const draft = <K extends EventName>(type: K, data: EventMap[K]) => ({ type, data }) as Extract<Draft, { type: K }>;

type AccountState = { status: "new" | "open" | "closed"; owner: string; balance: number; holds: ReadonlyMap<string, number>; version: number };
const initial: AccountState = Object.freeze({ status: "new", owner: "", balance: 0, holds: new Map(), version: 0 });
type Reducers = { [K in EventName]: (s: AccountState, d: Readonly<EventMap[K]>) => Partial<AccountState> };
const reducers: Reducers = {
  opened: (_, { owner }) => ({ status: "open", owner }),
  deposited: ({ balance }, { amount }) => ({ balance: balance + amount }),
  withdrawn: ({ balance }, { amount }) => ({ balance: balance - amount }),
  held: ({ holds, balance }, { transfer, amount }) => ({ holds: new Map(holds).set(transfer, amount), balance: balance - amount }),
  released: ({ holds }, { transfer }) => { const next = new Map(holds); next.delete(transfer); return { holds: next }; },
  closed: () => ({ status: "closed" }),
};
function apply<K extends EventName>(s: AccountState, e: { type: K; data: Readonly<EventMap[K]>; version: number }): AccountState {
  return { ...s, ...reducers[e.type](s, e.data), version: e.version };
}

abstract class DomainError extends Error {
  abstract readonly code: string;
  toJSON() { return { code: this.code, message: this.message }; }
}
class Conflict extends DomainError { readonly code = "conflict"; readonly expected: number; constructor(expected: number, actual: number) { super(`expected version ${expected}, found ${actual}`); this.expected = expected; } }
class Refused extends DomainError { readonly code; constructor(reason: "funds" | "closed" | "unknown", message: string) { super(message); this.code = `refused/${reason}` as const; } }

class EventStore {
  readonly #streams = new Map<AccountId, DomainEvent[]>();
  readonly #snapshots = new Map<AccountId, AccountState>();
  readonly bus = new EventEmitter<{ [K in EventName]: [id: AccountId, event: EventOf<K>] } & { any: [AccountId, DomainEvent] }>();
  replayed = 0;
  append(id: AccountId, expected: number, drafts: readonly Draft[]): DomainEvent[] {
    const stream = this.#streams.get(id) ?? [];
    if (stream.length !== expected) throw new Conflict(expected, stream.length);
    const events = drafts.map((d, i) => ({ ...d, version: expected + i + 1 }) as DomainEvent);
    this.#streams.set(id, stream.concat(events));
    for (const e of events) this.bus.emit("any", id, e);
    return events;
  }
  load(id: AccountId): AccountState {
    let state = this.#snapshots.get(id) ?? initial;
    for (const e of this.#streams.get(id)?.slice(state.version) ?? []) { state = apply(state, e); this.replayed++; }
    if (state.version - (this.#snapshots.get(id)?.version ?? 0) >= 5) this.#snapshots.set(id, state);
    return state;
  }
  *all(): IterableIterator<[AccountId, DomainEvent]> { for (const [id, events] of this.#streams) for (const e of events) yield [id, e]; }
}

type Commands = {
  open: { owner: string };
  deposit: { amount: number; note?: string };
  withdraw: { amount: number; note?: string };
  hold: { transfer: string; amount: number };
  settle: { transfer: string; back: boolean };
  close: {};
};
type Handler<C extends keyof Commands> = (s: AccountState, c: Commands[C]) => Draft | Draft[];
const mustBeOpen = (s: AccountState) => { if (s.status !== "open") throw new Refused(s.status === "new" ? "unknown" : "closed", `account is ${s.status}`); };
const handlers: { [C in keyof Commands]: Handler<C> } = {
  open: (s, { owner }) => { if (s.status !== "new") throw new Refused("closed", "already opened"); return draft("opened", { owner, at: new Date(0).toISOString() }); },
  deposit: (s, { amount, ...rest }) => { mustBeOpen(s); return draft("deposited", { amount: cents(amount), ...rest }); },
  withdraw(s, { amount, note }) {
    mustBeOpen(s);
    if (s.balance < amount) throw new Refused("funds", `${money(cents(s.balance))} is less than ${money(cents(amount))}`);
    return { type: "withdrawn", data: { amount: cents(amount), ...(note && { note }) } };
  },
  hold: (s, { transfer, amount }) => { mustBeOpen(s); if (s.balance < amount) throw new Refused("funds", "cannot hold"); return draft("held", { transfer, amount: cents(amount) }); },
  settle: (s, { transfer, back }) => {
    const amount = s.holds.get(transfer);
    if (amount === undefined) return [];
    return back ? [draft("released", { transfer }), draft("deposited", { amount: cents(amount), note: `undo ${transfer}` })] : [draft("released", { transfer })];
  },
  close: (s) => { mustBeOpen(s); return s.balance ? [draft("withdrawn", { amount: cents(s.balance), note: "payout" }), draft("closed", {})] : draft("closed", {}); },
};
type Result<T, E = DomainError> = { ok: true; value: T } | { ok: false; error: E };
class Bank {
  readonly store: EventStore;
  constructor(store = new EventStore()) { this.store = store; }
  execute<C extends keyof Commands>(id: AccountId, name: C, command: Commands[C], expected?: number): Result<AccountState> {
    try {
      const state = this.store.load(id);
      if (expected !== undefined && expected !== state.version) throw new Conflict(expected, state.version);
      const out = handlers[name](state, command);
      const events = this.store.append(id, state.version, Array.isArray(out) ? out : [out]);
      return { ok: true, value: events.reduce<AccountState>((s, e) => apply(s, e), state) };
    } catch (error) {
      if (error instanceof DomainError) return { ok: false, error };
      throw error;
    }
  }
  transfer(from: AccountId, to: AccountId, amount: number, key = `${from}>${to}:${amount}`): string {
    const held = this.execute(from, "hold", { transfer: key, amount });
    if (!held.ok) return held.error.code;
    const paid = this.execute(to, "deposit", { amount, note: key });
    this.execute(from, "settle", { transfer: key, back: !paid.ok });
    return paid.ok ? "done" : `undone (${paid.error.code})`;
  }
}

const bank = new Bank();
const [ann, bob, cat] = ["acc-1", "acc-2", "acc-3"].map(accountId) as [AccountId, AccountId, AccountId];
const seen: Partial<Record<EventName, number>> = {};
bank.store.bus.on("any", (_, { type }) => { seen[type] = (seen[type] ?? 0) + 1; });
bank.store.bus.on("any", (id, e) => { if (e.type === "deposited" && e.data.amount > 50_000) console.log(`large deposit to ${id}: ${money(e.data.amount)}`); });
const show = (r: Result<AccountState>) => console.log(r.ok ? { ...r.value, holds: r.value.holds.size } : JSON.stringify(r.error));
show(bank.execute(ann, "open", { owner: "Ann" }));
show(bank.execute(bob, "open", { owner: "Bob" }));
show(bank.execute(ann, "deposit", { amount: 123_456, note: "salary" }));
show(bank.execute(ann, "withdraw", { amount: 999_999 }));
show(bank.execute(ann, "deposit", { amount: 1 }, 1));
show(bank.execute(cat, "deposit", { amount: 5 }));
console.log(bank.transfer(ann, bob, 23_456), bank.transfer(bob, cat, 100), bank.transfer(bob, ann, 1_000_000));
show(bank.execute(bob, "withdraw", { amount: 456, note: "cash" }));
show(bank.execute(bob, "close", {}));
show(bank.execute(bob, "deposit", { amount: 1 }));
try { bank.execute(ann, "deposit", { amount: 0.5 }); } catch (e) { console.log(e instanceof RangeError, String(e)); }
try { accountId("x"); } catch (e) { console.log((e as Error).name, (e as Error).message); }
console.log(seen, bank.store.replayed);
for (const [id, { type, data, version }] of bank.store.all()) if ("note" in data) console.log(id, version, type, data.note, money(data.amount));

class Projection<S extends object> {
  private state: S;
  private readonly on: { [K in EventName]?: (s: S, e: EventOf<K>, id: AccountId) => void };
  constructor(state: S, on: Projection<S>["on"]) { this.state = state; this.on = on; }
  feed(events: Iterable<[AccountId, DomainEvent]>): Readonly<S> {
    for (const [id, e] of events) (this.on[e.type] as ((s: S, e: DomainEvent, id: AccountId) => void) | undefined)?.(this.state, e, id);
    return this.state;
  }
}
const totals = new Projection({ in: 0, out: 0, owners: [] as string[] }, {
  opened: (s, e) => { s.owners.push(e.data.owner); },
  deposited: (s, { data: { amount } }) => { s.in += amount; },
  withdrawn: (s, e) => { s.out += e.data.amount; },
});
console.log(totals.feed(bank.store.all()));

// Every account belongs to one thread; transfers between them go through a mutex with both.
const shared = new Bank(), lock = new Mutex();
const ids = Array.from({ length: 8 }, (_, i) => accountId(`acc-${i + 10}`));
ids.forEach((id, i) => { shared.execute(id, "open", { owner: `owner ${i}` }); shared.execute(id, "deposit", { amount: 10_000 }); });
type Job = { kind: "transfer"; from: number; to: number; amount: number } | { kind: "audit"; id: number };
const jobs = new Channel<Job>(16);
const digests = new Map<number, string>();
const workers = Array.from({ length: 4 }, () => go(async () => {
  const outcome = { done: 0, refused: 0, audits: 0 };
  for await (const job of jobs) {
    switch (job.kind) {
      case "transfer": { const r = lock.run(() => shared.transfer(ids[job.from]!, ids[job.to]!, job.amount, crypto.randomUUID())); outcome[r === "done" ? "done" : "refused"]++; break; }
      case "audit": { const text = JSON.stringify({ id: ids[job.id], n: job.id ** 3 }); const digest = createHash("sha256").update(text).digest("hex").slice(0, 8); lock.run(() => digests.set(job.id, digest)); outcome.audits++; }
    }
  }
  return outcome;
}));
for (let i = 0; i < 200; i++) await jobs.send(i % 10 === 9 ? { kind: "audit", id: i } : { kind: "transfer", from: i % 8, to: (i * 3 + 1) % 8 === i % 8 ? (i + 1) % 8 : (i * 3 + 1) % 8, amount: 10 + (i % 5) });
jobs.close();
const sum = (await Promise.all(workers)).reduce((a, b) => ({ done: a.done + b.done, refused: a.refused + b.refused, audits: a.audits + b.audits }));
console.log(sum, [...digests].sort(([a], [b]) => a - b).slice(0, 3));
console.log(ids.reduce((n, id) => n + shared.store.load(id).balance, 0), ids.map((id) => shared.store.load(id).balance), ids.every((id) => shared.store.load(id).holds.size === 0));
