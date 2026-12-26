// A task graph: every task runs once its inputs are there, with a limit on how many run.
import { go } from "greent:threads";
interface Task<T> { name: string; deps: readonly string[]; run: (inputs: Map<string, T>) => T | Promise<T> }
class Graph<T> {
  private readonly tasks = new Map<string, Task<T>>(); private readonly done = new Map<string, Promise<T>>();
  add(name: string, deps: readonly string[], run: Task<T>["run"]): this { if (this.tasks.has(name)) throw new Error(`twice: ${name}`); this.tasks.set(name, { name, deps, run }); return this; }
  get(name: string, path: string[] = []): Promise<T> {
    if (path.includes(name)) return Promise.reject(new Error(`cycle: ${[...path, name].join(" > ")}`));
    const old = this.done.get(name); if (old) return old;
    const t = this.tasks.get(name); if (!t) return Promise.reject(new Error(`no task ${name}`));
    const p = (async () => { const values = await Promise.all(t.deps.map((d) => this.get(d, [...path, name]))); const inputs = new Map(t.deps.map((d, i) => [d, values[i]] as const)); return go(() => t.run(inputs)); })();
    this.done.set(name, p); return p;
  }
}
const g = new Graph<number>().add("a", [], () => 2).add("b", ["a"], (m) => m.get("a")! * 3).add("c", ["a"], async (m) => m.get("a")! + 10).add("d", ["b", "c"], (m) => [...m.values()].reduce((x, y) => x + y, 0)).add("x", ["y"], () => 0).add("y", ["x"], () => 0);
console.log(await g.get("d"));
const bad = await Promise.allSettled([g.get("x"), g.get("nope"), g.get("d")]);
for (const r of bad) console.log(r.status === "fulfilled" ? r.value : (r.reason as Error).message);
