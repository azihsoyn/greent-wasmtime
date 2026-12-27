"use strict";
// A task scheduler with a dependency graph, a heap and an event log.
class Heap {
  constructor(less) { this.items = []; this.less = less; }
  get size() { return this.items.length; }
  push(x) { const a = this.items; a.push(x); let i = a.length - 1; while (i > 0) { const p = (i - 1) >> 1; if (!this.less(a[i], a[p])) break; [a[i], a[p]] = [a[p], a[i]]; i = p; } return this; }
  pop() { const a = this.items; if (!a.length) return undefined; const top = a[0], last = a.pop(); if (a.length) { a[0] = last; let i = 0; for (;;) { let m = i; const l = 2 * i + 1, r = l + 1; if (l < a.length && this.less(a[l], a[m])) m = l; if (r < a.length && this.less(a[r], a[m])) m = r; if (m === i) break; [a[i], a[m]] = [a[m], a[i]]; i = m; } } return top; }
  *[Symbol.iterator]() { yield* this.items; }
}
const Status = Object.freeze({ READY: "ready", BLOCKED: "blocked", DONE: "done" });
class Task {
  static #next = 1;
  #deps = new Set();
  constructor({ name, cost = 1, priority = 0, deps = [] }) { this.id = Task.#next++; this.name = name; this.cost = cost; this.priority = priority; for (const d of deps) this.#deps.add(d); this.status = this.#deps.size ? Status.BLOCKED : Status.READY; }
  finish(name) { this.#deps.delete(name); if (!this.#deps.size && this.status === Status.BLOCKED) { this.status = Status.READY; return true; } return false; }
  get blockedBy() { return [...this.#deps].sort(); }
  toJSON() { const { id, name, status } = this; return { id, name, status, blockedBy: this.blockedBy }; }
}
class CycleError extends Error { constructor(path) { super(`cycle: ${path.join(" -> ")}`); this.name = "CycleError"; this.path = path; } }
function order(graph) { const seen = {}, out = []; const visit = (n, path) => { if (seen[n] === 2) return; if (seen[n] === 1) throw new CycleError([...path.slice(path.indexOf(n)), n]); seen[n] = 1; for (const d of graph[n] ?? []) visit(d, [...path, n]); seen[n] = 2; out.push(n); }; Object.keys(graph).forEach((n) => visit(n, [])); return out; }
class Scheduler {
  constructor(specs) { this.tasks = new Map(specs.map((s) => [s.name, new Task(s)])); this.heap = new Heap((a, b) => a.priority !== b.priority ? a.priority > b.priority : a.id < b.id); this.log = []; this.listeners = {}; for (const t of this.tasks.values()) if (t.status === Status.READY) this.heap.push(t); }
  on(type, f) { (this.listeners[type] ||= []).push(f); return this; }
  emit(type, ...args) { this.log.push({ type, args: args.map(String) }); this.listeners[type]?.forEach((f) => f.apply(this, args)); }
  run() { let clock = 0; while (this.heap.size) { const t = this.heap.pop(); clock += t.cost; t.status = Status.DONE; this.emit("done", t.name, clock); for (const o of this.tasks.values()) if (o.finish(t.name)) { this.heap.push(o); this.emit("ready", o.name); } } const left = [...this.tasks.values()].filter((t) => t.status !== Status.DONE); if (left.length) this.emit("stuck", left.map((t) => t.name).join()); return clock; }
}
const specs = [{ name: "fetch", cost: 3 }, { name: "parse", deps: ["fetch"], priority: 2 }, { name: "lint", deps: ["parse"] }, { name: "types", cost: 5, deps: ["parse"], priority: 1 }, { name: "bundle", deps: ["types", "lint"], cost: 2 }, { name: "docs", priority: -1 }];
const s = new Scheduler(specs); let events = 0; s.on("done", function (name, at) { events++; console.log(`${String(at).padStart(3)} ${name.padEnd(8, ".")} left=${this.heap.size}`); }).on("ready", () => events++);
console.log("total", s.run(), "events", events); console.log(JSON.stringify([...s.tasks.values()][4]), s.log.length);
const graph = Object.fromEntries(specs.map(({ name, deps = [] }) => [name, deps])); console.log(order(graph).join(" "));
try { order({ a: ["b"], b: ["c"], c: ["a"] }); } catch (e) { if (!(e instanceof CycleError)) throw e; console.log(e.name, e.message, e.path.length); }
const summary = s.log.reduce((acc, { type }) => ({ ...acc, [type]: (acc[type] ?? 0) + 1 }), {}); console.log(summary, Object.entries(summary).sort(([, a], [, b]) => b - a)[0]);
