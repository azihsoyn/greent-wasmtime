// A store with typed actions, used by several threads, and objects that are filled field by field.
import { go, Mutex, Channel } from "greent:threads";
type State = { total: number; byName: Record<string, number>; log: string[] };
class Store<S, A extends Record<string, (s: S, arg: any) => S>> {
  #state: S; readonly #acts: A; readonly #lock = new Mutex(); #version = 0;
  constructor(state: S, acts: A) { this.#state = state; this.#acts = acts; }
  dispatch<K extends keyof A & string>(name: K, arg: Parameters<A[K]>[1]): number { return this.#lock.run(() => { this.#state = this.#acts[name](this.#state, arg); return ++this.#version; }); }
  read<R>(f: (s: S) => R): R { return this.#lock.run(() => f(this.#state)); }
}
const store = new Store({ total: 0, byName: {}, log: [] } as State, {
  add: (s, a: { name: string; n: number }) => ({ ...s, total: s.total + a.n, byName: { ...s.byName, [a.name]: (s.byName[a.name] ?? 0) + a.n } }),
  note: (s, line: string) => ({ ...s, log: [...s.log, line] }),
});
interface Report { worker: number; first: number; last: number; even: boolean; names: string[]; best: { name: string; n: number } }
const jobs = new Channel<number>(8);
const names = ["ann", "bob", "cy", "di"];
const reports = await (async () => {
  const running: Promise<Report>[] = [];
  for (let w = 0; w < 6; w++) running.push(go(async () => {
    const r = {} as Report;
    r.worker = w;
    r.names = [];
    for await (const job of jobs) {
      r.first ??= job;
      r.last = job;
      const name = names[job % names.length];
      if (!r.names.includes(name)) r.names.push(name);
      if (r.best === undefined || job % 97 > r.best.n) r.best = { name, n: job % 97 };
      store.dispatch("add", { name, n: job });
      if (job % 100 === 0) store.dispatch("note", `job ${job}`);
    }
    r.even = r.names.length % 2 === 0;
    return r;
  }));
  for (let i = 1; i <= 1200; i++) await jobs.send(i);
  jobs.close();
  return Promise.all(running);
})();
console.log(reports.map(r => r.worker), reports.every(r => r.first === undefined || r.first <= r.last), reports.every(r => Object.keys(r)[0] === "worker"));
console.log(store.read(s => s.total), Object.entries(store.read(s => s.byName)).sort((a, b) => (a[0] < b[0] ? -1 : 1)));
console.log(store.read(s => [...s.log].sort((a, b) => Number(a.slice(4)) - Number(b.slice(4))).join(",")), store.dispatch("note", "end"));
const picked = {} as { [K in "total" | "log"]: State[K] };
for (const k of ["log", "total"] as const) if (k === "log") picked[k] = store.read(s => s.log.slice(-1)); else picked[k] = store.read(s => s.total);
console.log(picked.total, picked.log, "total" in picked, Object.keys(picked).length);
