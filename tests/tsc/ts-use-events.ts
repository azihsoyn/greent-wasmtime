// An inventory: discriminated events, reducers, reports.
type Event_ =
  | { kind: "added"; sku: string; qty: number; price: number }
  | { kind: "removed"; sku: string; qty: number }
  | { kind: "renamed"; sku: string; to: string };
interface Item { readonly sku: string; name: string; qty: number; price: number }
type State_ = Readonly<Record<string, Item>>;
const assertNever = (x: never): never => { throw new Error(`unexpected ${JSON.stringify(x)}`); };
function reduce(state: State_, e: Event_): State_ {
  switch (e.kind) {
    case "added": {
      const old = state[e.sku] ?? { sku: e.sku, name: e.sku, qty: 0, price: e.price };
      return { ...state, [e.sku]: { ...old, qty: old.qty + e.qty, price: e.price } };
    }
    case "removed": {
      const old = state[e.sku];
      if (!old || old.qty < e.qty) throw new RangeError(`not enough ${e.sku}`);
      if (old.qty === e.qty) { const { [e.sku]: _, ...rest } = state; return rest; }
      return { ...state, [e.sku]: { ...old, qty: old.qty - e.qty } };
    }
    case "renamed": return { ...state, [e.sku]: { ...state[e.sku], name: e.to } };
    default: return assertNever(e);
  }
}
const events: Event_[] = [
  { kind: "added", sku: "a", qty: 5, price: 2.5 }, { kind: "added", sku: "b", qty: 1, price: 10 },
  { kind: "removed", sku: "a", qty: 2 }, { kind: "renamed", sku: "a", to: "Apple" }, { kind: "removed", sku: "b", qty: 1 },
];
const end = events.reduce(reduce, {} as State_);
console.log(end, Object.keys(end));
try { reduce(end, { kind: "removed", sku: "z", qty: 1 }); } catch (e) { if (e instanceof RangeError) console.log(e.name, e.message); }
const total = Object.values(end).reduce((n, { qty, price }) => n + qty * price, 0);
console.log(total.toFixed(2), `${"sku".padEnd(6)}|${"qty".padStart(4)}`);
type Added = Extract<Event_, { kind: "added" }>;
const added = events.filter((e): e is Added => e.kind === "added");
console.log(added.map((e) => e.price), Math.max(...added.map((e) => e.qty)));
const counts = events.reduce<Partial<Record<Event_["kind"], number>>>((m, { kind }) => { m[kind] = (m[kind] ?? 0) + 1; return m; }, {});
console.log(counts);
