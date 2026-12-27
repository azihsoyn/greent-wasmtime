// Reactive signals, a virtual DOM with components and hooks, a renderer to text, a typed router, and pages rendered on several threads.
import { go, Channel } from "greent:threads";

// ---- signals ----
type Cleanup = () => void;
interface Source { readonly watchers: Set<Computation<any>>; }
let active: Computation<any> | null = null;
let depth = 0;
const queue = new Set<Computation<any>>();

abstract class ReadableSignal<T> implements Source {
  readonly watchers = new Set<Computation<any>>();
  protected current!: T;
  get value(): T {
    if (active) {
      this.watchers.add(active);
      active.sources.add(this);
    }
    return this.current;
  }
  peek(): T { return this.current; }
  toString() { return `Signal(${this.current})`; }
}
class Signal<T> extends ReadableSignal<T> {
  #equal: (a: T, b: T) => boolean;
  constructor(value: T, { equal = Object.is }: { equal?: (a: T, b: T) => boolean } = {}) {
    super();
    this.current = value;
    this.#equal = equal;
  }
  override get value(): T { return super.value; }
  override set value(v: T) {
    if (this.#equal(this.current, v)) return;
    this.current = v;
    batch(() => { for (const w of [...this.watchers]) w.stale(); });
  }
  update(f: (v: T) => T): void { this.value = f(this.peek()); }
}
class Computation<T> extends ReadableSignal<T> {
  readonly sources = new Set<Source>();
  #run: () => T;
  #dirty = true;
  #effect: boolean;
  #cleanups: Cleanup[] = [];
  runs = 0;
  constructor(run: () => T, effect = false) { super(); this.#run = run; this.#effect = effect; if (effect) this.refresh(); }
  onCleanup(f: Cleanup) { this.#cleanups.push(f); }
  stale() {
    if (this.#dirty) return;
    this.#dirty = true;
    if (this.#effect) queue.add(this);
    else for (const w of [...this.watchers]) w.stale();
  }
  refresh() {
    if (!this.#dirty) return;
    this.stop();
    const before = active;
    active = this;
    try { this.current = this.#run(); this.runs++; this.#dirty = false; } finally { active = before; }
  }
  stop() {
    for (const s of this.sources) s.watchers.delete(this);
    this.sources.clear();
    for (const f of this.#cleanups.splice(0)) f();
  }
  override get value(): T { this.refresh(); return super.value; }
}
const batch = <T>(f: () => T): T => {
  depth++;
  try { return f(); } finally {
    if (--depth === 0) while (queue.size) { const [c] = queue; queue.delete(c!); c!.refresh(); }
  }
};
const signal = <T>(v: T, options?: { equal?: (a: T, b: T) => boolean }) => new Signal(v, options);
const computed = <T>(f: () => T) => new Computation(f);
const effect = (f: () => void | Cleanup): Cleanup => {
  const c = new Computation(() => { const r = f(); if (r) active?.onCleanup(r); }, true);
  return () => c.stop();
};

// ---- elements ----
type Child = VNode | string | number | boolean | null | undefined | Child[];
type Component<P extends object = {}> = (props: P & { children?: Child[] }, hooks: Hooks) => Child;
type Attrs = { [name: string]: string | number | boolean | Partial<Record<string, string | number>> | (() => void) | undefined; key?: string | number };
type VNode = { type: "element"; tag: string; attrs: Attrs; children: Child[] } | { type: "component"; render: Component<any>; props: object; children: Child[] } | { type: "fragment"; children: Child[] };

function h(tag: string, attrs?: Attrs | null, ...children: Child[]): VNode;
function h<P extends object>(tag: Component<P>, props: P, ...children: Child[]): VNode;
function h(tag: string | Component<any>, attrs?: Attrs | object | null, ...children: Child[]): VNode {
  return typeof tag === "string" ? { type: "element", tag, attrs: (attrs ?? {}) as Attrs, children } : { type: "component", render: tag, props: attrs ?? {}, children };
}
const fragment = (...children: Child[]): VNode => ({ type: "fragment", children });

class Hooks {
  #slots: unknown[] = [];
  #at = 0;
  readonly effects: Cleanup[] = [];
  state<S>(first: S | (() => S)): [S, (next: S | ((old: S) => S)) => void] {
    const i = this.#at++;
    if (i === this.#slots.length) this.#slots.push(typeof first === "function" ? (first as () => S)() : first);
    return [this.#slots[i] as S, (next) => { this.#slots[i] = typeof next === "function" ? (next as (old: S) => S)(this.#slots[i] as S) : next; }];
  }
  memo<T>(f: () => T, deps: readonly unknown[]): T {
    const i = this.#at++, old = this.#slots[i] as { deps: readonly unknown[]; value: T } | undefined;
    if (old && old.deps.length === deps.length && old.deps.every((d, k) => Object.is(d, deps[k]))) return old.value;
    const value = f();
    this.#slots[i] = { deps, value };
    return value;
  }
  reset() { this.#at = 0; return this; }
}

const escape = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const VOID = new Set(["br", "img", "input", "hr"]);
const kebab = (s: string) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
const attributes = (attrs: Attrs): string => {
  let out = "";
  for (const [name, v] of Object.entries(attrs)) {
    if (name === "key" || v === undefined || v === false || typeof v === "function") continue;
    if (v === true) out += ` ${name}`;
    else if (typeof v === "object") out += ` ${name}="${Object.entries(v).filter(([, x]) => x !== undefined).map(([k, x]) => `${kebab(k)}:${typeof x === "number" && x !== 0 ? `${x}px` : x}`).join(";")}"`;
    else out += ` ${name === "className" ? "class" : name}="${escape(String(v))}"`;
  }
  return out;
};
class Renderer {
  readonly #hooks = new Map<string, Hooks>();
  components = 0;
  render(node: Child, where = ""): string {
    if (node === null || node === undefined || typeof node === "boolean") return "";
    if (typeof node === "string") return escape(node);
    if (typeof node === "number") return `${node}`;
    if (Array.isArray(node)) return node.map((n, i) => this.render(n, `${where}/${this.#key(n) ?? i}`)).join("");
    switch (node.type) {
      case "fragment": return this.render(node.children, where);
      case "element": return VOID.has(node.tag) ? `<${node.tag}${attributes(node.attrs)}>` : `<${node.tag}${attributes(node.attrs)}>${this.render(node.children, `${where}/${node.tag}`)}</${node.tag}>`;
      case "component": {
        const at = `${where}/${node.render.name}`;
        let hooks = this.#hooks.get(at);
        if (!hooks) this.#hooks.set(at, (hooks = new Hooks()));
        this.components++;
        return this.render(node.render({ ...node.props, children: node.children }, hooks.reset()), at);
      }
    }
  }
  #key(n: Child): string | number | undefined { return n && typeof n === "object" && !Array.isArray(n) && n.type === "element" ? n.attrs.key : undefined; }
}

// ---- routes ----
type ParamsOf<S extends string> = S extends `${infer A}/${infer R}` ? ParamsOf<A> & ParamsOf<R> : S extends `:${infer N}` ? { [K in N]: string } : {};
type Page = (path: string) => VNode | undefined;
const route = <const S extends string>(pattern: S, page: Component<ParamsOf<S>>): Page => {
  const names: string[] = [];
  const re = new RegExp(`^${pattern.replace(/:(\w+)/g, (_, n: string) => { names.push(n); return "([^/]+)"; })}$`);
  return (path) => { const m = re.exec(path); return m ? h(page as Component<any>, Object.fromEntries(names.map((n, i) => [n, decodeURIComponent(m[i + 1]!)]))) : undefined; };
};

// ---- the application ----
type Todo = { id: number; text: string; done: boolean };
const Item: Component<{ todo: Todo; onToggle: (id: number) => void }> = ({ todo, onToggle }) =>
  h("li", { key: todo.id, className: todo.done ? "done" : undefined, onclick: () => onToggle(todo.id) }, h("input", { type: "checkbox", checked: todo.done }), " ", todo.text);
const Card: Component<{ title: string; width?: number }> = ({ title, width = 0, children }) => h("section", { style: { maxWidth: width || undefined, marginTop: 0, color: "red" } }, h("h2", null, title), children);
const Counter: Component<{ start: number }> = ({ start }) => h("b", null, start);
const Stateful: Component<{ by: number }> = ({ by }, hooks) => {
  const [n, setN] = hooks.state(() => 10);
  const [seen, setSeen] = hooks.state<number[]>([]);
  const total = hooks.memo(() => seen.reduce((a, b) => a + b, 0), [seen]);
  setN((x) => x + by);
  setSeen([...seen, n]);
  return fragment("n=", n, " total=", total);
};
const todos = signal<Todo[]>([{ id: 1, text: "write <code>", done: false }, { id: 2, text: 'say "hi" & go', done: true }]);
const filter = signal<"all" | "open" | "done">("all");
const shown = computed(() => { const f = filter.value; return f === "all" ? todos.value : todos.value.filter((t) => t.done === (f === "done")); });
const left = computed(() => todos.value.filter((t) => !t.done).length);
const toggle = (id: number) => todos.update((all) => all.map((t) => (t.id === id ? { ...t, done: !t.done } : t)));
const App: Component = () => h(Card, { title: `Todos (${left.value})`, width: 320 }, h("ul", null, shown.value.map((todo) => h(Item, { todo, onToggle: toggle }))), shown.value.length === 0 && h("p", {}, "none"), h("hr"));

const log: string[] = [];
const renderer = new Renderer();
const stop = effect(() => { log.push(renderer.render(h(App, {}))); return () => log.push("cleanup"); });
toggle(1);
batch(() => { filter.value = "done"; todos.update((all) => [...all, { id: 3, text: "new", done: false }]); toggle(2); });
filter.value = "done";
filter.value = "open";
stop();
filter.value = "all";
console.log(log.join("\n"));
console.log(shown.runs, left.runs, `${filter}`, shown.value.length, renderer.components);
const twice = new Renderer();
console.log([1, 2, 3].map((by) => twice.render(h(Stateful, { by }))), twice.render(h(Counter, { start: 4 })));

const pages: Page[] = [
  route("/", () => "home"),
  route("/users/:name", ({ name }) => h("h1", null, `Hello ${name}`)),
  route("/users/:name/posts/:post", ({ name, post }) => [h("h1", null, name), h("p", { "data-post": post }, "Post ", Number(post) + 1)]),
  route("/table/:n", ({ n }) => h("table", null, Array.from({ length: Number(n) }, (_, i) => h("tr", { key: i }, Array.from({ length: 3 }, (_, j) => h("td", null, i * j)))))),
];
const paths = ["/", "/users/J%C3%BCrgen", "/users/a/posts/41", "/table/2", "/none", ...Array.from({ length: 30 }, (_, i) => `/table/${i + 3}`)];
const jobs = new Channel<[number, string]>(4);
const results: string[] = new Array(paths.length).fill("");
const workers = Array.from({ length: 4 }, () => go(async () => {
  const mine = new Renderer();
  let n = 0;
  for await (const [i, p] of jobs) {
    const node = pages.reduce<VNode | undefined>((found, page) => found ?? page(p), undefined);
    results[i] = node ? mine.render(node) : `404 ${p}`;
    n++;
  }
  return n;
}));
for (const job of paths.entries()) await jobs.send(job);
jobs.close();
console.log((await Promise.all(workers)).reduce((a, b) => a + b), results.slice(0, 5), results.reduce((n, r) => n + r.length, 0));
