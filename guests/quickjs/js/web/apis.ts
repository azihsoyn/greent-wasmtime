const original = { a: [1, 2], m: new Map([[1, "x"]]), d: new Date(0) };
const copy = structuredClone(original);
console.log("structuredClone", copy !== original, copy.a !== original.a, JSON.stringify(copy.a), copy.m.get(1), copy.d.getTime());
const w = new Worker("./named.ts", { type: "module", name: "helper" });
w.onmessage = (e) => { console.log("worker", e.data); w.terminate(); };
