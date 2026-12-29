import { go, Mutex } from "greent:threads";

class Refused extends Error {
  constructor(m = "refused", o?: ErrorOptions) { super(m, o); this.name = "Refused"; }
}
interface Settings { retries?: number; label?: string; errors: { Err: typeof Refused } }
const defaults: Settings = { retries: 3, label: "default", errors: { Err: Refused } };

class Jobs {
  log: string[] = [];
  onStart(id: number) { this.log.push("start " + id); return 1; }
  onStop(id: number) { this.log.push("stop " + id); return 2; }
  fire(name: string, id: number): number {
    const f = (this as any)["on" + name];
    return typeof f === "function" ? f.call(this, id) : 0;
  }
}

const lock = new Mutex();
const shared: Settings[] = [];
const lines: string[] = new Array(8).fill("");

function work(id: number): void {
  const jobs = new Jobs();
  let there = 0, given = 0, fired = 0, refused = 0;
  for (let i = 0; i < 2000; i++) {
    const own: Partial<Settings> = i % 3 === 0 ? {} : i % 3 === 1 ? { retries: undefined } : { retries: i, label: undefined };
    const all = { ...defaults, ...own };
    if ("retries" in own) there++;
    if (all.retries === undefined) given++;
    if ("label" in own) delete own.label;
    there += Object.keys(own).length;
    fired += jobs.fire(["Start", "Stop", "None"][i % 3], i);
    try {
      if (i % 5 === id % 5) throw new all.errors.Err("job " + i, { cause: id });
    } catch (e) {
      if (e instanceof defaults.errors.Err && e.cause === id) refused++;
    }
    if (i === id) lock.run(() => { shared.push(all); });
  }
  lines[id] = [id, there, given, fired, refused, jobs.log.length, jobs.log[id]].join(" ");
}

const all = Array.from({ length: 8 }, (_, id) => go(() => work(id)));
for (const t of all) await t;
console.log(lines.join("\n"));
console.log(shared.map((s) => JSON.stringify([s.retries, s.label, "label" in s, "retries" in s])).sort().join("\n"));
