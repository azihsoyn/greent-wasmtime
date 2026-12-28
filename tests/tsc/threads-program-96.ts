// Threads that copy hash states with `new (this.constructor as any)()`, keep
// results with a memoized function and fill maps from narrower arrays.
import { go, Mutex } from "greent:threads";

abstract class State {
  abstract get(): number[];
  abstract copy(to?: State): State;
  abstract add(x: number): void;
  sum(): number {
    let s = 0;
    for (const x of this.get()) s = (s * 31 + x) | 0;
    return s;
  }
}
class Two extends State {
  a = 1;
  b = 2;
  get(): [number, number] {
    const { a, b } = this;
    return [a, b];
  }
  set(a: number, b: number): void { this.a = a; this.b = b; }
  copy(to?: Two): Two {
    (to ||= new (this.constructor as any)() as Two).set(...this.get());
    return to;
  }
  add(x: number): void { this.a = (this.a + x) | 0; this.b = (this.b ^ this.a) | 0; }
}
class Three extends Two {
  n = 0;
  add(x: number): void { super.add(x * 3); this.n++; }
}

type Memo<F extends (...a: any[]) => any> = { clear: () => void; (...a: Parameters<F>): ReturnType<F> };
function memo<F extends (...a: any[]) => any>(f: F): Memo<F> {
  let last: { args: Parameters<F>; value: ReturnType<F> } | null = null;
  function g(...args: Parameters<F>): ReturnType<F> {
    if (last && last.args[0] === args[0]) return last.value;
    const value = f(...args);
    last = { args, value };
    return value;
  }
  g.clear = function clear() { last = null; };
  return g;
}

type Value = string | { value: number };
const all = new Map<number, Value>();
const lock = new Mutex();

async function work(id: number): Promise<[number, number, boolean]> {
  let calls = 0, sum = 0;
  const square = memo((x: number) => { calls++; return x * x; });
  const own: [number, string][] = [];
  let state: State = id % 2 ? new Three() : new Two();
  for (let i = 0; i < 2000; i++) {
    state.add(square(i >> 1) + id);
    if (i % 100 === 0) { state = state.copy(); square.clear(); }
    if (i % 500 === 0) own.push([id * 10000 + i, "v" + i]);
    sum = (sum + state.sum()) | 0;
  }
  const wide: Map<number, Value> = new Map(own);
  wide.set(-id - 1, { value: calls });
  await lock.run(() => { for (const [k, v] of wide) all.set(k, v); });
  return [sum, calls, state instanceof Three];
}

const done = await Promise.all(Array.from({ length: 6 }, (_, id) => go(() => work(id))));
console.log(done);
console.log([...all].sort((x, y) => x[0] - y[0]).slice(0, 12), all.size);
