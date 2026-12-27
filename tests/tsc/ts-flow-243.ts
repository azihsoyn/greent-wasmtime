// A virtual DOM: elements, keyed children, a diff that gives patches, components with hooks.
type Props = Record<string, string | number | boolean | (() => void) | undefined>;
type Child = VNode | string;
interface VNode { tag: string; props: Props; children: Child[]; key?: string | number }
type Component<P> = (props: P & { children?: Child[] }) => VNode;
function h(tag: string, props: Props | null, ...children: (Child | number | null | false | Child[])[]): VNode;
function h<P>(tag: Component<P>, props: P, ...children: (Child | number | null | false | Child[])[]): VNode;
function h(tag: string | Component<any>, props: any, ...children: (Child | number | null | false | Child[])[]): VNode {
  const kids: Child[] = [];
  for (const c of children.flat()) if (c !== null && c !== false) kids.push(typeof c === "number" ? String(c) : c);
  if (typeof tag === "function") return tag({ ...props, children: kids });
  const { key, ...rest } = props ?? {};
  return key === undefined ? { tag, props: rest, children: kids } : { tag, props: rest, children: kids, key };
}
const html = (n: Child, depth = 0): string => {
  const pad = "  ".repeat(depth);
  if (typeof n === "string") return pad + n.replace(/[<&]/g, c => (c === "<" ? "&lt;" : "&amp;"));
  const attrs = Object.entries(n.props).filter(([, v]) => v !== undefined && v !== false && typeof v !== "function").map(([k, v]) => (v === true ? ` ${k}` : ` ${k}="${v}"`)).join("");
  return n.children.length ? `${pad}<${n.tag}${attrs}>\n${n.children.map(c => html(c, depth + 1)).join("\n")}\n${pad}</${n.tag}>` : `${pad}<${n.tag}${attrs}/>`;
};
type Patch = { op: "replace"; at: string; to: Child } | { op: "props"; at: string; set: Props; remove: string[] } | { op: "insert"; at: string; node: Child } | { op: "remove"; at: string } | { op: "move"; at: string; from: number; to: number };
function diff(a: Child, b: Child, at = "0", out: Patch[] = []): Patch[] {
  if (typeof a === "string" || typeof b === "string" || a.tag !== b.tag) { if (a !== b) out.push({ op: "replace", at, to: b }); return out; }
  const set: Props = {}, remove: string[] = [];
  for (const k of new Set([...Object.keys(a.props), ...Object.keys(b.props)])) { if (!(k in b.props)) remove.push(k); else if (a.props[k] !== b.props[k]) set[k] = b.props[k]; }
  if (Object.keys(set).length || remove.length) out.push({ op: "props", at, set, remove });
  const keyed = new Map<string | number, [number, VNode]>();
  a.children.forEach((c, i) => { if (typeof c !== "string" && c.key !== undefined) keyed.set(c.key, [i, c]); });
  const used = new Set<string | number>();
  b.children.forEach((c, i) => {
    const path = `${at}.${i}`;
    if (typeof c !== "string" && c.key !== undefined) { const old = keyed.get(c.key); if (!old) { out.push({ op: "insert", at: path, node: c }); return; } used.add(c.key); if (old[0] !== i) out.push({ op: "move", at, from: old[0], to: i }); diff(old[1], c, path, out); return; }
    const o = a.children[i];
    if (o === undefined) out.push({ op: "insert", at: path, node: c }); else diff(o, c, path, out);
  });
  a.children.forEach((c, i) => { if (typeof c !== "string" && c.key !== undefined ? !used.has(c.key) : i >= b.children.length) out.push({ op: "remove", at: `${at}.${i}` }); });
  return out;
}
let slots: unknown[] = [], at = 0;
function useState<S>(init: S | (() => S)): [S, (next: S | ((s: S) => S)) => void] { const i = at++; if (i >= slots.length) slots.push(typeof init === "function" ? (init as () => S)() : init); return [slots[i] as S, next => { slots[i] = typeof next === "function" ? (next as (s: S) => S)(slots[i] as S) : next; }]; }
const Item: Component<{ id: number; label: string; done?: boolean }> = ({ id, label, done = false }) => h("li", { key: id, class: done ? "done" : undefined }, label, done && h("b", null, "ok"));
const api = {} as { add: (s: string) => void; toggle: (id: number) => void; rename: (s: string) => void };
type Todo = { id: number; label: string; done: boolean };
const App: Component<{ title: string }> = ({ title, children }) => { const [todos, setTodos] = useState<Todo[]>([]); const [name, setName] = useState(() => title); api.add = s => setTodos(ts => [...ts, { id: ts.length + 1, label: s, done: false }]); api.toggle = id => setTodos(ts => ts.map(t => (t.id === id ? { ...t, done: !t.done } : t)).sort((a, b) => Number(a.done) - Number(b.done))); api.rename = setName; return h("div", { id: "app", hidden: todos.length === 0, onclick: () => {} }, h("h1", null, name, " (", todos.length, ")"), h("ul", null, todos.map(t => h(Item, t))), children ?? []); };
const render = () => { at = 0; return h(App, { title: "Todo <1>" }, "foot & er"); };
let tree = render(); console.log(html(tree));
const step = (f: () => void) => { f(); const next = render(); for (const p of diff(tree, next)) console.log(p.op, p.at, p.op === "props" ? JSON.stringify([p.set, p.remove]) : p.op === "move" ? `${p.from}->${p.to}` : p.op === "remove" ? "" : html(p.op === "insert" ? p.node : p.to).replace(/\s*\n\s*/g, "")); tree = next; console.log("--"); };
step(() => api.add("milk")); step(() => { api.add("eggs"); api.add("tea"); }); step(() => api.toggle(1)); step(() => api.rename("Done"));
console.log(html(tree));
