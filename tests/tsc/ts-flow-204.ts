// A typed event log: branded ids, a reducer, projections and a tiny query builder.
declare const brand: unique symbol; type Brand<T, B extends string> = T & { readonly [brand]: B }; type UserId = Brand<string, "User">; type OrderId = Brand<number, "Order">;
const userId = (s: string) => { if (!/^u\d+$/.test(s)) throw new TypeError(`bad user id ${JSON.stringify(s)}`); return s as UserId; }; const orderId = (n: number) => n as OrderId;
interface Events { userAdded: { id: UserId; name: string; email?: string }; ordered: { order: OrderId; by: UserId; lines: readonly { sku: string; qty: number; price: number }[] }; paid: { order: OrderId; amount: number; at: Date }; cancelled: { order: OrderId; reason: string | null } }
type EventOf<K extends keyof Events = keyof Events> = { [P in K]: { readonly type: P; readonly seq: number } & Events[P] }[K];
class Log { #all: EventOf[] = []; #subs: Partial<{ [K in keyof Events]: ((e: EventOf<K>) => void)[] }> = {};
  emit<K extends keyof Events>(type: K, data: Events[K]): EventOf<K> { const e = { type, seq: this.#all.length + 1, ...data } as unknown as EventOf<K>; this.#all.push(e as EventOf); this.#subs[type]?.forEach((f) => f(e)); return e; }
  on<K extends keyof Events>(type: K, f: (e: EventOf<K>) => void): () => void { const list = (this.#subs[type] ??= []) as ((e: EventOf<K>) => void)[]; list.push(f); return () => { const i = list.indexOf(f); if (i >= 0) list.splice(i, 1); }; }
  fold<S>(init: S, f: (s: S, e: EventOf) => S): S { return this.#all.reduce(f, init); }
  *[Symbol.iterator](): IterableIterator<EventOf> { yield* this.#all; }
}
type Status = "open" | "paid" | "cancelled"; interface Order { id: OrderId; by: UserId; total: number; due: number; status: Status; notes: string[] }
interface State { users: ReadonlyMap<UserId, string>; orders: ReadonlyMap<OrderId, Order> }
const update = <K, V>(m: ReadonlyMap<K, V>, k: K, f: (v: V) => V): ReadonlyMap<K, V> => { const old = m.get(k); if (old === undefined) throw new Error(`missing ${String(k)}`); return new Map([...m, [k, f(old)]]); };
function reduce(s: State, e: EventOf): State {
  switch (e.type) {
    case "userAdded": return { ...s, users: new Map(s.users).set(e.id, e.email ? `${e.name} <${e.email}>` : e.name) };
    case "ordered": { const total = e.lines.reduce((t, { qty, price }) => t + qty * price, 0); return { ...s, orders: new Map(s.orders).set(e.order, { id: e.order, by: e.by, total, due: total, status: "open", notes: [] }) }; }
    case "paid": return { ...s, orders: update(s.orders, e.order, (o) => { const due = Math.round((o.due - e.amount) * 100) / 100; return { ...o, due, status: due <= 0 ? "paid" : o.status, notes: [...o.notes, `${e.at.toISOString().slice(0, 10)}: ${e.amount.toFixed(2)}`] }; }) };
    case "cancelled": return { ...s, orders: update(s.orders, e.order, (o) => ({ ...o, status: "cancelled", notes: o.notes.concat(e.reason ?? "no reason") })) };
    default: { const never: never = e; return never; }
  }
}
class Query<T, R = T> { private readonly rows: Iterable<T>; private readonly steps: ((rows: any) => any)[];
  private constructor(rows: Iterable<T>, steps: ((rows: any) => any)[] = []) { this.rows = rows; this.steps = steps; }
  static from<T>(rows: Iterable<T>) { return new Query<T>(rows); }
  private then<U>(f: (rows: R[]) => U[]): Query<T, U> { return new Query<T, U>(this.rows, [...this.steps, f]); }
  where(f: (r: R) => boolean) { return this.then((rows) => rows.filter(f)); } select<U>(f: (r: R) => U) { return this.then((rows) => rows.map(f)); }
  orderBy<K extends keyof R>(k: K, dir: 1 | -1 = 1) { return this.then((rows) => rows.slice().sort((a, b) => (a[k] < b[k] ? -dir : a[k] > b[k] ? dir : 0))); }
  groupBy<K extends string | number>(f: (r: R) => K) { return this.then((rows) => { const m = new Map<K, R[]>(); for (const r of rows) { const k = f(r), g = m.get(k); g ? g.push(r) : m.set(k, [r]); } return [...m]; }); }
  run(): R[] { return this.steps.reduce((rows, f) => f(rows), [...this.rows] as any); } first() { return this.run()[0] as R | undefined; }
}
const log = new Log(); const seen: string[] = []; const off = log.on("paid", ({ order, amount }) => { seen.push(`#${order} ${amount}`); });
const ann = userId("u1"), bob = userId("u2"); log.emit("userAdded", { id: ann, name: "Ann", email: "a@x.org" }); log.emit("userAdded", { id: bob, name: "Bob" });
log.emit("ordered", { order: orderId(7), by: ann, lines: [{ sku: "pen", qty: 3, price: 1.5 }, { sku: "ink", qty: 1, price: 7.25 }] }); log.emit("ordered", { order: orderId(8), by: bob, lines: [] }); log.emit("ordered", { order: orderId(9), by: ann, lines: [{ sku: "pad", qty: 2, price: 4 }] });
const paid = log.emit("paid", { order: orderId(7), amount: 10, at: new Date(Date.UTC(2024, 4, 6)) }); log.emit("paid", { order: orderId(7), amount: 1.75, at: new Date(Date.UTC(2024, 4, 7)) }); off(); log.emit("paid", { order: orderId(9), amount: 1, at: new Date(0) }); log.emit("cancelled", { order: orderId(8), reason: null });
const state = log.fold<State>({ users: new Map(), orders: new Map() }, reduce); console.log(state); console.log(seen, paid.seq, paid.type);
console.log(Query.from(state.orders.values()).where((o) => o.status !== "cancelled").orderBy("total", -1).select(({ id, due, by }) => ({ id, due, by: state.users.get(by) })).run());
console.log(Query.from(log).groupBy((e) => e.type).select(([k, es]) => `${k}:${es.length}`).run().join(" "), Query.from([3, 1, 2]).where((n) => n > 5).first());
try { userId("x"); } catch (e) { console.log((e as Error).message); } try { reduce(state, { type: "paid", seq: 0, order: orderId(1), amount: 1, at: new Date(0) }); } catch (e) { console.log(String(e)); }
