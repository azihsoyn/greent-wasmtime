// A reactive store: signals, computed values, effects, batching.
type Listener = () => void; let active: Listener | null = null; let depth = 0; const queue = new Set<Listener>();
interface Signal<T> { get value(): T; set value(v: T); peek(): T }
function signal<T>(v: T): Signal<T> { const subs = new Set<Listener>(); return { get value() { if (active) subs.add(active); return v; }, set value(n) { if (Object.is(n, v)) return; v = n; for (const s of subs) queue.add(s); flush(); }, peek: () => v }; }
function flush() { if (depth) return; const all = [...queue]; queue.clear(); for (const f of all) f(); }
function effect(f: () => void) { const run = () => { const before = active; active = run; try { f(); } finally { active = before; } }; run(); }
function computed<T>(f: () => T): { readonly value: T } { const s = signal(f()); effect(() => { s.value = f(); }); return { get value() { return s.value; } }; }
const batch = <T,>(f: () => T): T => { depth++; try { return f(); } finally { depth--; flush(); } };
const a = signal(1), b = signal(2); const sum = computed(() => a.value + b.value); const log: string[] = [];
effect(() => { log.push(`sum ${sum.value}`); }); a.value = 5; a.value = 5; batch(() => { a.value = 1; b.value = 10; }); console.log(log, sum.value, a.peek());
b.value++; console.log(sum.value, log.length);
