// A bank of accounts with commands, events, snapshots and a projection.
type Money = number & { readonly __brand: "Money" };
const money = (n: number): Money => { if (!Number.isInteger(n) || n < 0) throw new RangeError(`bad amount ${n}`); return n as Money; };
type Event = | { type: "opened"; id: string; owner: string; at: number } | { type: "deposited"; id: string; amount: Money; at: number } | { type: "withdrawn"; id: string; amount: Money; at: number; note?: string } | { type: "closed"; id: string; at: number };
type EventOf<K extends Event["type"]> = Extract<Event, { type: K }>;
type Handlers<S> = { [K in Event["type"]]: (s: S, e: EventOf<K>) => S };
interface Account { id: string; owner: string; balance: number; open: boolean; history: string[] }
class DomainError extends Error { readonly code: string; constructor(code: string, message: string, options?: ErrorOptions) { super(message, options); this.code = code; this.name = new.target.name; } }
class Insufficient extends DomainError { readonly missing: number; constructor(missing: number) { super("E_FUNDS", `missing ${missing}`); this.missing = missing; } }
const evolve: Handlers<Account | undefined> = {
  opened: (_, e) => ({ id: e.id, owner: e.owner, balance: 0, open: true, history: [] }),
  deposited: (s, e) => s && { ...s, balance: s.balance + e.amount, history: [...s.history, `+${e.amount}`] },
  withdrawn: (s, e) => s && { ...s, balance: s.balance - e.amount, history: [...s.history, `-${e.amount}${e.note ? ` (${e.note})` : ""}`] },
  closed: s => s && { ...s, open: false },
};
const apply = (s: Account | undefined, e: Event): Account | undefined => (evolve[e.type] as (s: Account | undefined, e: Event) => Account | undefined)(s, e);
class Bank {
  readonly #events: Event[] = []; readonly #snapshots = new Map<string, { upto: number; state: Account }>(); #clock = 0; readonly #listeners = new Set<(e: Event) => void>();
  on(f: (e: Event) => void): () => boolean { this.#listeners.add(f); return () => this.#listeners.delete(f); }
  #emit<K extends Event["type"]>(type: K, rest: Omit<EventOf<K>, "type" | "at">): void { const e = { type, ...rest, at: ++this.#clock } as unknown as Event; this.#events.push(e); this.#listeners.forEach(f => f(e)); }
  load(id: string): Account { const snap = this.#snapshots.get(id); let s: Account | undefined = snap?.state; for (let i = snap?.upto ?? 0; i < this.#events.length; i++) if (this.#events[i].id === id) s = apply(s, this.#events[i]); if (!s) throw new DomainError("E_NONE", `no account ${id}`); return s; }
  open(owner: string): string { const id = `${owner.slice(0, 2).toUpperCase()}${(this.#events.length + 1).toString().padStart(3, "0")}`; this.#emit("opened", { id, owner }); return id; }
  deposit(id: string, n: number): this { this.#active(id); this.#emit("deposited", { id, amount: money(n) }); return this; }
  withdraw(id: string, n: number, note?: string): this { const a = this.#active(id); if (a.balance < n) throw new Insufficient(n - a.balance); this.#emit("withdrawn", { id, amount: money(n), note }); return this; }
  transfer(from: string, to: string, n: number): void { try { this.withdraw(from, n, `to ${to}`).deposit(to, n); } catch (e) { throw new DomainError("E_TRANSFER", `cannot move ${n}`, { cause: e }); } }
  close(id: string): void { this.#active(id); this.#emit("closed", { id }); }
  snapshot(id: string): void { this.#snapshots.set(id, { upto: this.#events.length, state: this.load(id) }); }
  #active(id: string): Account { const a = this.load(id); if (!a.open) throw new DomainError("E_CLOSED", `${id} is closed`); return a; }
  get size() { return this.#events.length; }
  *stream<K extends Event["type"]>(...types: K[]): Generator<EventOf<K>> { for (const e of this.#events) if ((types as string[]).includes(e.type)) yield e as EventOf<K>; }
}
const bank = new Bank(), totals: Partial<Record<Event["type"], number>> = {};
const off = bank.on(e => { totals[e.type] = (totals[e.type] ?? 0) + 1; });
const a = bank.open("alice"), b = bank.open("bob"); bank.deposit(a, 100).deposit(b, 20).withdraw(a, 30, "rent"); bank.snapshot(a); bank.transfer(a, b, 50);
console.log(bank.load(a), bank.load(b).history, totals);
const attempt = (f: () => void) => { try { f(); console.log("ok"); } catch (e) { if (e instanceof Insufficient) console.log(e.name, e.missing); else if (e instanceof DomainError) console.log(e.name, e.code, e.message, e.cause instanceof Insufficient ? e.cause.missing : e.cause); else console.log(String(e)); } };
attempt(() => bank.withdraw(a, 500)); attempt(() => bank.transfer(a, b, 500)); attempt(() => bank.deposit(a, 1.5)); attempt(() => bank.load("x")); bank.close(b); attempt(() => bank.deposit(b, 1)); console.log(off(), off(), bank.size);
for (const e of bank.stream("withdrawn", "closed")) console.log(e.type, e.at, "amount" in e ? e.amount : "-");
const byDay = Object.groupBy([...bank.stream("deposited")], e => (e.at % 2 ? "odd" : "even")); console.log(byDay.odd?.length, byDay.even?.map(e => e.amount));
