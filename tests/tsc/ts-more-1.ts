// A small dependency graph with topological sort, and a scheduler.
type Task = { id: string; deps: string[]; run: () => number | Promise<number> };
class Graph { #tasks = new Map<string, Task>(); add(t: Task): this { this.#tasks.set(t.id, t); return this; }
  order(): string[] { const seen = new Set<string>(), out: string[] = []; const visit = (id: string, path: string[]) => { if (path.includes(id)) throw new Error(`cycle: ${[...path, id].join(" -> ")}`); if (seen.has(id)) return; for (const d of this.#tasks.get(id)?.deps ?? []) visit(d, [...path, id]); seen.add(id); out.push(id); }; for (const id of this.#tasks.keys()) visit(id, []); return out; }
  async runAll(): Promise<Record<string, number>> { const res: Record<string, number> = {}; for (const id of this.order()) { const t = this.#tasks.get(id)!; res[id] = await t.run(); } return res; } }
const g = new Graph().add({ id: "c", deps: ["a", "b"], run: () => 3 }).add({ id: "a", deps: [], run: async () => 1 }).add({ id: "b", deps: ["a"], run: () => Promise.resolve(2) });
console.log(g.order()); g.runAll().then((r) => console.log(r, Object.values(r).reduce((a, b) => a + b, 0)));
try { new Graph().add({ id: "x", deps: ["y"], run: () => 0 }).add({ id: "y", deps: ["x"], run: () => 0 }).order(); } catch (e) { console.log((e as Error).message); }
