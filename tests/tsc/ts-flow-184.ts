// An event-sourced bank with commands, projections and undo.
type Money = number & { __money: true };
const money = (n: number): Money => (Math.round(n * 100) / 100) as Money;
type Event =
  | { type: "opened"; id: string; owner: string; at: Date }
  | { type: "deposited"; id: string; amount: Money; at: Date }
  | { type: "withdrawn"; id: string; amount: Money; at: Date }
  | { type: "transferred"; from: string; to: string; amount: Money; at: Date };
type Handler<S> = { [K in Event["type"]]?: (s: S, e: Extract<Event, { type: K }>) => S };
function projection<S>(initial: S, handlers: Handler<S>) {
  return (events: readonly Event[]): S => events.reduce((s, e) => { const h = handlers[e.type] as ((s: S, e: Event) => S) | undefined; return h ? h(s, e) : s; }, initial);
}
class DomainError extends Error { override name = "DomainError"; code: string; constructor(code: string, message: string) { super(message); this.code = code; } }
const balances = projection<ReadonlyMap<string, number>>(new Map(), {
  opened: (s, e) => new Map(s).set(e.id, 0),
  deposited: (s, e) => new Map(s).set(e.id, s.get(e.id)! + e.amount),
  withdrawn: (s, e) => new Map(s).set(e.id, s.get(e.id)! - e.amount),
  transferred: (s, e) => new Map(s).set(e.from, s.get(e.from)! - e.amount).set(e.to, s.get(e.to)! + e.amount),
});
const owners = projection({} as Record<string, string>, { opened: (s, { id, owner }) => ({ ...s, [id]: owner }) });
class Bank {
  #events: Event[] = []; #undone: Event[] = []; #clock = 0;
  get events(): readonly Event[] { return this.#events; }
  #record(...e: Event[]) { this.#events.push(...e); this.#undone.length = 0; return this; }
  #now() { return new Date(Date.UTC(2026, 0, 1, this.#clock++)); }
  #need(id: string) { const b = balances(this.#events).get(id); if (b === undefined) throw new DomainError("missing", `no account ${id}`); return b; }
  open(id: string, owner: string) { if (balances(this.#events).has(id)) throw new DomainError("exists", `account ${id} exists`); return this.#record({ type: "opened", id, owner, at: this.#now() }); }
  deposit(id: string, n: number) { this.#need(id); return this.#record({ type: "deposited", id, amount: money(n), at: this.#now() }); }
  transfer(from: string, to: string, n: number) { if (this.#need(from) < n) throw new DomainError("funds", `${from} has only ${this.#need(from).toFixed(2)}`); this.#need(to); return this.#record({ type: "transferred", from, to, amount: money(n), at: this.#now() }); }
  undo() { const e = this.#events.pop(); if (e) this.#undone.push(e); return e?.type; }
  redo() { const e = this.#undone.pop(); if (e) this.#events.push(e); return e?.type ?? null; }
}
const bank = new Bank().open("a", "Ann").open("b", "Bob").deposit("a", 100.456).transfer("a", "b", 30.1);
console.log(balances(bank.events), owners(bank.events));
const attempt = <T,>(f: () => T): { ok: true; value: T } | { ok: false; error: string } => { try { return { ok: true, value: f() }; } catch (e) { if (e instanceof DomainError) return { ok: false, error: `${e.code}: ${e.message}` }; throw e; } };
console.log([() => bank.transfer("b", "a", 1000), () => bank.deposit("z", 1), () => bank.open("a", "x")].map((f) => attempt(f)).map((r) => (r.ok ? "ok" : r.error)));
console.log(bank.undo(), balances(bank.events).get("b"), bank.redo(), bank.redo(), balances(bank.events).get("b"));
const byDay = Object.groupBy(bank.events, (e) => e.at.toISOString().slice(0, 13));
console.log(Object.keys(byDay), byDay["2026-01-01T02"]?.map((e) => e.type), JSON.stringify(bank.events.at(-1)));
const total = bank.events.filter((e): e is Extract<Event, { amount: Money }> => "amount" in e).reduce((n, e) => n + e.amount, 0);
console.log(total.toFixed(2), new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" }).format(total));
