import { go, Mutex } from "greent:threads";

type Key = string | number;
interface Item<K extends Key = Key> { key: K; start: number; end: number }

function memo<D extends ReadonlyArray<any>, R>(
  get: () => [...D],
  make: (...all: NoInfer<[...D]>) => R,
  opts: { key: false | string; first?: D },
) {
  let deps = opts.first ?? [];
  let result: R | undefined;
  let made = 0;
  function memoized(): R {
    const now = get();
    const changed = now.length !== deps.length || now.some((d: any, i: number) => deps[i] !== d);
    if (!changed) return result!;
    deps = now;
    made++;
    result = make(...now);
    return result;
  }
  memoized.made = () => made;
  return memoized;
}

const sizes = Object.freeze({
  UNIT: 8,
  round: (n: number) => Math.ceil(n / sizes.UNIT) * sizes.UNIT,
  all: (count: number, by = 3) => {
    const out = [];
    for (let i = 0; i < count; i++) out.push(sizes.round(i * by + 1));
    return out;
  },
  spans: (count: number) => {
    const out = [];
    let at = 0;
    for (const size of sizes.all(count)) {
      out.push({ start: at, end: at + size });
      at += size;
    }
    return out;
  },
});

class Layout {
  count: number;
  gap = 0;
  drawn = Infinity;
  constructor(count: number) { this.count = count; }
  total = (extra = this.gap) => {
    const all = this.items();
    const total = Math.max(this.end(all) + extra, 0);
    this.drawn = total;
    return total;
  };
  private end = (all: Item[]) => {
    let end: number;
    if (all.length === 0) end = 0;
    else end = all[all.length - 1].end;
    return end;
  };
  items = memo(
    () => [this.count, this.gap],
    (count, gap) => sizes.spans(count).map((s, i): Item => ({ key: i % 2 ? i : "k" + i, start: s.start + i * gap, end: s.end + i * gap })),
    { key: "items" },
  );
}

const lock = new Mutex();
const sums: number[] = new Array(8).fill(0);
const errors: string[] = new Array(8).fill("");
let runs = 0;

function work(id: number): void {
  let sum = 0;
  const layout = new Layout(id + 3);
  for (let k = 0; k < 400; k++) {
    layout.gap = k >> 2;
    sum += layout.total() + layout.total(1);
    sum += layout.items().filter((i) => typeof i.key === "string").length;
  }
  const made = layout.items.made();
  try {
    if (id % 2) throw new RangeError("at " + id);
    sum += made;
  } catch (e) {
    const err = e as Error;
    err.stack = "own " + err.name + ": " + err.message;
    errors[id] = err.stack + " " + Object.keys(err).length;
  }
  lock.run(() => { runs++; });
  sums[id] = sum;
}

const all = Array.from({ length: 8 }, (_, id) => go(() => work(id)));
for (const t of all) await t;
console.log(sums.join(), runs);
console.log(errors.join("|"));
