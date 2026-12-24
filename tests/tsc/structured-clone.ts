interface Node1 { v: number; next: Node1 | null; tags: string[]; }
const a: Node1 = { v: 1, next: null, tags: ["x", "y"] }; a.next = a;
const b = structuredClone(a); b.v = 2; b.tags.push("z"); console.log(a, b, b.next === b, b === a);
const m = new Map<string, { n: number }[]>([["k", [{ n: 1 }]]]); const m2 = structuredClone(m); m2.get("k")![0].n = 9; m2.set("q", []); console.log(m, m2);
const shared = [1, 2, 3]; const o = structuredClone({ p: shared, q: shared, d: new Date(5), s: new Set([1, 2]) }); console.log(o, o.p === o.q, o.p === shared);
o.p.push(4); console.log(o.q, shared);
const k = { id: 1 }; const mk = new Map<object, string>([[k, "a"]]); const c2 = structuredClone({ k, mk }); console.log(c2.mk.get(c2.k), c2.mk.get(k));
const t = new Uint8Array([1, 2, 3]); const t2 = structuredClone(t); t2[0] = 9; console.log(t, t2);
const buf = new ArrayBuffer(8); const v1 = new Int32Array(buf), v2 = new Int32Array(buf, 4); const w = structuredClone({ v1, v2 }); w.v2[0] = 7; console.log(w.v1, v1);
console.log(structuredClone(5), structuredClone("s"), structuredClone([1, [2]] as [number, number[]]));
const any: unknown = JSON.parse('{"a":[1,{"b":2}],"c":null}'); console.log(structuredClone(any));
const er = structuredClone(new TypeError("bad")); console.log(er instanceof TypeError, er.message, er.name);
try { structuredClone({ f: () => 1 }); } catch (e) { console.log((e as Error).name, e instanceof Error); }
const sab = new Int32Array(new SharedArrayBuffer(8)); const sc = structuredClone(sab); sc[0] = 3; console.log(sab[0]);
const grid = structuredClone(Array.from({ length: 2000 }, () => new Array<number>(20).fill(0))); grid[0][0] = 1; console.log(grid[1][0], grid.length);
