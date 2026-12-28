// A dependency-injected order service: containers with typed tokens, repositories, a result type, middleware, retries with abort signals, and orders placed from several threads.
import { go, Mutex } from "greent:threads";
import { setTimeout as sleep } from "node:timers/promises";
import { EventEmitter } from "node:events";

// ---- Results
type Ok<T> = { readonly ok: true; readonly value: T };
type Err<E> = { readonly ok: false; readonly error: E };
type Result<T, E = Error> = Ok<T> | Err<E>;
const Ok = <T>(value: T): Ok<T> => ({ ok: true, value });
const Err = <const E>(error: E): Err<E> => ({ ok: false, error });
const andThen = <T, U, E, F>(r: Result<T, E>, f: (value: T) => Result<U, F>): Result<U, E | F> => (r.ok ? f(r.value) : r);
const collect = <T, E>(all: Iterable<Result<T, E>>): Result<T[], E> => {
  const out: T[] = [];
  for (const r of all) { if (!r.ok) return r; out.push(r.value); }
  return Ok(out);
};

// ---- Branded values
declare const brand: unique symbol;
type Brand<T, B extends string> = T & { readonly [brand]: B };
type Sku = Brand<string, "Sku">;
type Cents = Brand<number, "Cents">;
type OrderId = Brand<`ord_${number}`, "OrderId">;
const Sku = { parse: (s: string): Result<Sku, { kind: "bad-sku"; sku: string }> => (/^[A-Z]{3}-\d{2}$/.test(s) ? Ok(s as Sku) : Err({ kind: "bad-sku", sku: s })) };
const cents = (n: number) => Math.round(n) as Cents;
const money = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" });

// ---- The container
class Token<T> { declare readonly _type: T; readonly name: string; constructor(name: string) { this.name = name; } }
type Resolve = <T>(token: Token<T>) => T;
type Scope = "single" | "each";
class Container {
  readonly #makers = new Map<Token<unknown>, { make: (get: Resolve) => unknown; scope: Scope }>();
  readonly #made = new Map<Token<unknown>, unknown>();
  readonly #path: string[] = [];
  readonly #parent?: Container;
  constructor(parent?: Container) { this.#parent = parent; }
  provide<T>(token: Token<T>, make: (get: Resolve) => T, scope: Scope = "single"): this { this.#makers.set(token, { make, scope }); return this; }
  readonly get: Resolve = <T>(token: Token<T>): T => {
    if (this.#made.has(token)) return this.#made.get(token) as T;
    const maker = this.#makers.get(token);
    if (!maker) { if (this.#parent) return this.#parent.get(token); throw new Error(`nothing provides ${token.name}`); }
    if (this.#path.includes(token.name)) throw new Error(`a cycle: ${[...this.#path, token.name].join(" -> ")}`);
    this.#path.push(token.name);
    try {
      const value = maker.make(this.get) as T;
      if (maker.scope === "single") this.#made.set(token, value);
      return value;
    } finally { this.#path.pop(); }
  };
  child(): Container { return new Container(this); }
}

// ---- The domain
interface Product { sku: Sku; title: string; price: Cents; stock: number }
interface Line { sku: Sku; quantity: number }
interface Order { id: OrderId; customer: string; lines: Line[]; total: Cents; status: "placed" | "paid" | "failed" }
type PlaceError = { kind: "bad-sku"; sku: string } | { kind: "unknown"; sku: Sku } | { kind: "short"; sku: Sku; wanted: number; left: number } | { kind: "empty" };
interface Repository<K, V> { find(key: K): V | undefined; save(value: V): void; all(): IterableIterator<V> }
class MemoryRepository<K, V> implements Repository<K, V> {
  protected readonly items = new Map<K, V>();
  readonly #key: (value: V) => K;
  constructor(key: (value: V) => K, initial: Iterable<V> = []) { this.#key = key; for (const v of initial) this.save(v); }
  find(key: K) { return this.items.get(key); }
  save(value: V) { this.items.set(this.#key(value), value); }
  all() { return this.items.values(); }
}
class Orders extends MemoryRepository<OrderId, Order> {
  #next = 1;
  constructor() { super((o) => o.id); }
  newId(): OrderId { return `ord_${this.#next++}` as OrderId; }
  get revenue(): Cents { return cents(this.all().filter((o) => o.status === "paid").reduce((n, o) => n + o.total, 0)); }
  static compare = (a: Order, b: Order) => b.total - a.total || a.customer.localeCompare(b.customer);
}
interface Discount { readonly name: string; apply(total: Cents, lines: readonly Line[]): Cents }
abstract class PercentOff implements Discount {
  abstract readonly name: string;
  protected abstract percent(total: Cents, lines: readonly Line[]): number;
  apply(total: Cents, lines: readonly Line[]) { return cents(total * (1 - this.percent(total, lines) / 100)); }
}
class Bulk extends PercentOff { readonly name = "bulk"; protected percent(_: Cents, lines: readonly Line[]) { return lines.some((l) => l.quantity >= 10) ? 15 : 0; } }
class Big extends PercentOff { override readonly name = "big"; readonly #from: number; constructor(from: number) { super(); this.#from = from; } protected percent(total: Cents) { return total >= this.#from ? 5 : 0; } }

interface Payment { charge(order: Order, signal: AbortSignal): Promise<{ receipt: string }> }
class Declined extends Error { static { this.prototype.name = "Declined"; } readonly retry: boolean; constructor(message: string, retry: boolean) { super(message); this.retry = retry; } }

const CATALOG = new Token<MemoryRepository<Sku, Product>>("catalog"), ORDERS = new Token<Orders>("orders"), DISCOUNTS = new Token<readonly Discount[]>("discounts");
const PAYMENT = new Token<Payment>("payment"), EVENTS = new Token<EventEmitter>("events"), SHOP = new Token<Shop>("shop"), LOOP_A = new Token<number>("a"), LOOP_B = new Token<number>("b");

async function retry<T>(work: (signal: AbortSignal, attempt: number) => Promise<T>, { times = 3, limit = 50, wait = (n: number) => n }: { times?: number; limit?: number; wait?: (attempt: number) => number } = {}): Promise<T> {
  for (let attempt = 1; ; attempt++) {
    const stop = new AbortController(), timer = setTimeout(() => stop.abort(new Error(`no answer in ${limit}`)), limit);
    try { return await work(stop.signal, attempt); } catch (e) {
      const again = !(e instanceof Declined) || e.retry;
      if (!again || attempt >= times) throw new Error(`gave up after ${attempt}`, { cause: e });
      await sleep(wait(attempt));
    } finally { clearTimeout(timer); }
  }
}

class Shop {
  readonly #catalog; readonly #orders; readonly #discounts; readonly #payment; readonly #events;
  constructor(catalog: MemoryRepository<Sku, Product>, orders: Orders, discounts: readonly Discount[], payment: Payment, events: EventEmitter) {
    this.#catalog = catalog; this.#orders = orders; this.#discounts = discounts; this.#payment = payment; this.#events = events;
  }
  place(customer: string, wanted: Record<string, number>): Result<Order, PlaceError> {
    const entries = Object.entries(wanted);
    if (!entries.length) return Err({ kind: "empty" });
    const lines = collect(entries.map(([s, quantity]) => andThen(Sku.parse(s), (sku): Result<Line & { product: Product }, PlaceError> => {
      const product = this.#catalog.find(sku);
      if (!product) return Err({ kind: "unknown", sku });
      const short = product.stock < quantity;
      return short ? Err({ kind: "short", sku, wanted: quantity, left: product.stock }) : Ok({ sku, quantity, product });
    })));
    return andThen(lines, (all) => {
      for (const { product, quantity } of all) this.#catalog.save({ ...product, stock: product.stock - quantity });
      const full = cents(all.reduce((n, l) => n + l.product.price * l.quantity, 0)), plain = all.map(({ product: _, ...line }) => line);
      const total = this.#discounts.reduce((t, d) => { const next = d.apply(t, plain); if (next !== t) this.#events.emit("discount", customer, d.name, t - next); return next; }, full);
      const order: Order = { id: this.#orders.newId(), customer, lines: plain, total, status: "placed" };
      this.#orders.save(order);
      this.#events.emit("placed", order);
      return Ok(order);
    });
  }
  async pay(id: OrderId): Promise<Order> {
    const order = this.#orders.find(id) ?? (() => { throw new RangeError(`no order ${id}`); })();
    try {
      const { receipt } = await retry((signal) => this.#payment.charge(order, signal));
      this.#events.emit("paid", order.id, receipt);
      order.status = "paid";
    } catch (e) {
      order.status = "failed";
      const cause = e instanceof Error ? e.cause : undefined;
      this.#events.emit("failed", order.id, cause instanceof Error ? `${cause.name}: ${cause.message}` : String(e));
      for (const { sku, quantity } of order.lines) { const p = this.#catalog.find(sku); if (p) this.#catalog.save({ ...p, stock: p.stock + quantity }); }
    }
    return order;
  }
}

const seed = (): Product[] => [["ABC-01", "Lamp", 1999, 20], ["ABC-02", "Desk", 25000, 3], ["XYZ-10", "Pen", 120, 500]].map(([sku, title, price, stock]) => ({ sku: sku as Sku, title: String(title), price: cents(Number(price)), stock: +stock! }));
const app = new Container()
  .provide(CATALOG, () => new MemoryRepository<Sku, Product>((p) => p.sku, seed()))
  .provide(ORDERS, () => new Orders())
  .provide(DISCOUNTS, () => [new Bulk(), new Big(20000)])
  .provide(EVENTS, () => new EventEmitter())
  .provide(SHOP, (get) => new Shop(get(CATALOG), get(ORDERS), get(DISCOUNTS), get(PAYMENT), get(EVENTS)))
  .provide(LOOP_A, (get) => get(LOOP_B) + 1)
  .provide(LOOP_B, (get) => get(LOOP_A) + 1);
try { app.get(SHOP); } catch (e) { console.log((e as Error).message); }
try { app.get(LOOP_A); } catch (e) { console.log((e as Error).message); }
app.provide(PAYMENT, () => {
  const seen = new Map<string, number>();
  return {
    async charge({ id, customer, total }, signal) {
      const n = (seen.get(id) ?? 0) + 1;
      seen.set(id, n);
      if (customer === "slow" && n === 1) await new Promise((_, no) => signal.addEventListener("abort", () => no(signal.reason), { once: true }));
      if (customer === "flaky" && n < 3) throw new Declined(`try ${n}`, true);
      if (customer === "poor") throw new Declined("no funds", false);
      if (customer === "down") throw new TypeError("offline");
      return { receipt: `r-${id}-${n}-${money.format(total / 100)}` };
    },
  };
});
const shop = app.get(SHOP), log: string[] = [];
app.get(EVENTS)
  .on("discount", (who: string, name: string, off: number) => log.push(`${who} saves ${money.format(off / 100)} (${name})`))
  .on("placed", (o: Order) => log.push(`${o.id} ${o.customer} ${money.format(o.total / 100)}`))
  .on("paid", (id: OrderId, receipt: string) => log.push(`${id} paid ${receipt}`))
  .on("failed", (id: OrderId, why: string) => log.push(`${id} failed ${why}`));
const explain = (e: PlaceError): string => {
  switch (e.kind) {
    case "bad-sku": return `${e.sku} is no sku`;
    case "unknown": return `${e.sku} is not sold`;
    case "short": return `${e.wanted} of ${e.sku}, ${e.left} left`;
    case "empty": return "nothing ordered";
    default: { const never: never = e; return never; }
  }
};
for (const [who, wanted] of [["ann", { "ABC-01": 2, "XYZ-10": 10 }], ["slow", { "ABC-02": 1 }], ["flaky", { "XYZ-10": 1 }], ["poor", { "ABC-02": 2 }], ["down", { "ABC-01": 1 }], ["bob", { "ABC-02": 9 }], ["bob", { nope: 1 }], ["bob", { "QQQ-99": 1 }], ["bob", {}]] as [string, Record<string, number>][]) {
  const r = shop.place(who, wanted);
  if (!r.ok) { log.push(`${who}: ${explain(r.error)}`); continue; }
  const { status } = await shop.pay(r.value.id);
  log.push(`${who} -> ${status}`);
}
console.log(log.join("\n"));
console.log([...app.get(CATALOG).all()].map((p) => `${p.title}:${p.stock}`), money.format(app.get(ORDERS).revenue / 100), [...app.get(ORDERS).all()].toSorted(Orders.compare).map((o) => o.customer));
await shop.pay("ord_99" as OrderId).catch((e: unknown) => console.log(e instanceof RangeError, (e as Error).message));

// Many buyers at once, for one stock.
const door = new Mutex(), scope = app.child();
scope.provide(CATALOG, () => new MemoryRepository<Sku, Product>((p) => p.sku, seed())).provide(ORDERS, () => new Orders()).provide(EVENTS, () => new EventEmitter())
  .provide(SHOP, (get) => new Shop(get(CATALOG), get(ORDERS), [], get(PAYMENT), get(EVENTS)));
const many = scope.get(SHOP);
const tally = await Promise.all(Array.from({ length: 5 }, (_, t) => go(() => {
  let placed = 0, refused = 0;
  for (let i = 0; i < 40; i++) door.run(() => { const r = many.place(`t${t}`, { "XYZ-10": 1 + ((i * 7) % 5) }); if (r.ok) placed += r.value.lines[0]!.quantity; else if (r.error.kind === "short") refused++; });
  return { placed, refused };
})));
const sold = tally.reduce((n, t) => n + t.placed, 0), left = scope.get(CATALOG).find("XYZ-10" as Sku)?.stock;
console.log(sold + (left ?? NaN), left! < 5, tally.every((t) => t.placed > 0), scope.get(ORDERS) !== app.get(ORDERS));
