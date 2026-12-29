import { go, Mutex } from "greent:threads";

interface Waiting { status: "waiting"; tries: number }
interface Done { status: "done"; tries: number; value: number }
type State = Waiting | Done;
interface Context { key: number; signal: string }
interface Settings { stale?: number | "static"; label?: string }
interface Complete { stale: number | "static"; label: string }

class Job {
  #read = 0;
  state: State = { status: "waiting", tries: 0 };
  settings: Complete;
  constructor(readonly_: Settings | undefined, base: Settings) {
    this.settings = this.complete({ ...base, ...readonly_ });
    this.bindMethods();
  }
  protected bindMethods(): void {
    this.run = this.run.bind(this);
    this.isStale = this.isStale.bind(this);
  }
  complete(s: Settings): Complete {
    const all = { ...s };
    if (!all.label) all.label = "none";
    if (all.stale === undefined) all.stale = 3;
    return all as Complete;
  }
  isStale(age: number, limit: number | "static" = 2): boolean {
    if (limit === "static") return false;
    return age > limit;
  }
  context(key: number): Context {
    const add = (x: object) => {
      Object.defineProperties(x, {
        signal: { enumerable: true, get: () => { this.#read++; return "s" + key; } },
      });
    };
    const make = (): Context => {
      const c: Omit<Context, "signal"> = { key };
      add(c);
      return c as Context;
    };
    return make();
  }
  run(n: number): number {
    for (let i = 0; i < n; i++) {
      const c = this.context(i);
      const tries = this.state.tries + 1;
      if (i % 3 === 0) this.state = { ...this.state, tries };
      else this.state = { status: "done", tries, value: c.signal.length + c.key };
    }
    return this.#read;
  }
}

function tracked(s: State, seen: Set<string>): State {
  return new Proxy(s, { get: (t, key) => { seen.add(key as string); return Reflect.get(t, key); } });
}

const lines: string[] = [];
const lock = new Mutex();
const jobs = [];
for (let id = 0; id < 12; id++) {
  jobs.push(go(() => {
    const job = new Job(id % 2 ? { label: "job" + id } : undefined, id % 3 ? { stale: "static" } : {});
    const { run, isStale } = job;
    const read = run(300 + id);
    const seen = new Set<string>();
    const s = tracked(job.state, seen);
    const value = s.status === "done" ? s.value : -s.tries;
    const { label, stale } = job.settings;
    const line = [id, read, value, [...seen].join("+"), label, stale, isStale(3), isStale(3, stale)].join(" ");
    lock.run(() => { lines.push(line); });
  }));
}
for (const j of jobs) await j;
lines.sort((a, b) => parseInt(a) - parseInt(b));
console.log(lines.join("\n"));
