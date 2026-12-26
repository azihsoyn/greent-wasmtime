// Text adventure: state machine with discriminated events, iterators, labels, getters.
type State = { room: "hall" | "cave"; bag: ReadonlySet<string>; hp: number }; type Ev = { type: "go"; to: State["room"] } | { type: "take"; what: string } | { type: "hit"; by?: number };
const step = (s: State, e: Ev): State => { switch (e.type) { case "go": return { ...s, room: e.to }; case "take": return { ...s, bag: new Set([...s.bag, e.what]) }; case "hit": return { ...s, hp: Math.max(0, s.hp - (e.by ?? 1)) }; } };
const evs: Ev[] = [{ type: "go", to: "cave" }, { type: "take", what: "lamp" }, { type: "hit" }, { type: "hit", by: 5 }]; const end = evs.reduce(step, { room: "hall", bag: new Set<string>(), hp: 5 }); console.log(end, end.bag.has("lamp"));
function* windows<T>(xs: Iterable<T>, n: number): Generator<T[]> { const buf: T[] = []; for (const x of xs) { buf.push(x); if (buf.length === n) { yield [...buf]; buf.shift(); } } }
console.log([...windows("abcd", 2)].map((w) => w.join("")), Array.from(windows([1, 2, 3, 4], 3), (w) => w.at(-1)));
outer: for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) { if (j === 2) continue outer; if (i === 2) break outer; console.log(i, j); }
class Temp { static #count = 0; static get count() { return Temp.#count; } #c: number; constructor(c: number) { this.#c = c; Temp.#count++; } get f() { return this.#c * 1.8 + 32; } set f(v: number) { this.#c = (v - 32) / 1.8; } toJSON() { return { c: this.#c }; } [Symbol.toPrimitive](hint: string) { return hint === "number" ? this.#c : `${this.#c}C`; } }
const t = new Temp(100); t.f = 50; console.log(t.f, JSON.stringify([t]), `${t}`, +t, Temp.count);
const date = new Date(Date.UTC(2024, 1, 29, 12)); date.setUTCFullYear(2025); console.log(date.toISOString(), new Intl.DateTimeFormat("en-US", { timeZone: "UTC", dateStyle: "medium" }).format(date));
