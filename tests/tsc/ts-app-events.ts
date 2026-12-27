// A small event store with projections.
type Event =
  | { kind: "opened"; id: string; owner: string }
  | { kind: "deposited"; id: string; amount: number }
  | { kind: "withdrawn"; id: string; amount: number }
  | { kind: "closed"; id: string };
type EventOf<K extends Event["kind"]> = Extract<Event, { kind: K }>;
interface Account { owner: string; balance: number; open: boolean }
class InsufficientFunds extends Error {
  constructor(public_: string, needed: number) { super(`${public_} needs ${needed}`); this.name = "InsufficientFunds"; }
}
const handlers: { [K in Event["kind"]]: (s: Map<string, Account>, e: EventOf<K>) => void } = {
  opened: (s, e) => { s.set(e.id, { owner: e.owner, balance: 0, open: true }); },
  deposited: (s, e) => { s.get(e.id)!.balance += e.amount; },
  withdrawn: (s, e) => {
    const a = s.get(e.id);
    if (!a) throw new Error("no account " + e.id);
    if (a.balance < e.amount) throw new InsufficientFunds(e.id, e.amount - a.balance);
    a.balance -= e.amount;
  },
  closed: (s, e) => { const a = s.get(e.id); if (a) a.open = false; },
};
class Store {
  private log: Event[] = [];
  readonly state = new Map<string, Account>();
  private listeners = new Set<(e: Event) => void>();
  apply(e: Event): this {
    switch (e.kind) {
      case "opened": handlers.opened(this.state, e); break;
      case "deposited": handlers.deposited(this.state, e); break;
      case "withdrawn": handlers.withdrawn(this.state, e); break;
      case "closed": handlers.closed(this.state, e); break;
      default: { const never: never = e; throw new Error(String(never)); }
    }
    this.log.push(e);
    for (const l of this.listeners) l(e);
    return this;
  }
  on(l: (e: Event) => void): () => void { this.listeners.add(l); return () => { this.listeners.delete(l); }; }
  *history(id?: string): Generator<Event> { for (const e of this.log) if (id === undefined || e.id === id) yield e; }
  get size() { return this.log.length; }
}
const store = new Store();
const seen: string[] = [];
const off = store.on(({ kind, id }) => seen.push(`${kind}:${id}`));
store.apply({ kind: "opened", id: "a", owner: "Ann" }).apply({ kind: "deposited", id: "a", amount: 50 });
off();
store.apply({ kind: "opened", id: "b", owner: "Bob" });
try { store.apply({ kind: "withdrawn", id: "a", amount: 80 }); } catch (e) {
  if (e instanceof InsufficientFunds) console.log(e.name, e.message, e instanceof Error, `${e}`);
}
store.apply({ kind: "withdrawn", id: "a", amount: 20 }).apply({ kind: "closed", id: "b" });
console.log(seen, store.size, [...store.history("a")].map((e) => e.kind));
console.log(Object.fromEntries(store.state));
const totals = [...store.state.values()].reduce<Record<string, number>>((acc, { owner, balance }) => ({ ...acc, [owner]: balance }), {});
console.log(totals, JSON.stringify([...store.state], null, 1).length);
