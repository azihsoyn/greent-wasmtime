import fs from "node:fs";
import * as ns from "node:path";
import { Readable, Transform, Writable } from "node:stream";

const rest = () => new Promise((done) => setTimeout(done, 5));

{ function comb(l) { const r = {}; for (const o of l) for (const k in o) r[k] = typeof o[k]; return r; } console.log(comb([{ a: 1 }, ns]).join); }
await rest();
{ console.log(typeof fs.realpathSync, fs.realpathSync("/") === "/"); }
await rest();
{ class O { objectMode = true; constructor(o) { Object.assign(this, o || {}); } } class T extends Transform { constructor(f) { super({ writableObjectMode: f.objectMode }); this.f = f; } _transform(r, e, cb) { this.push(Buffer.from(JSON.stringify(r))); cb(); } } const t = new T(new O({})); t.on("data", (d) => console.log(d.toString())); t.write({ a: 1 }); t.end([2]); }
await rest();
{ class O { constructor(o) { this.objectMode = true; Object.assign(this, o || {}); } } class T extends Transform { constructor(f) { const z = f.objectMode; console.log(z); super({ writableObjectMode: z }); } _transform(r, e, cb) { this.push(JSON.stringify(r)); cb(); } } const t = new T(new O({})); t.on("data", (d) => console.log(d.toString())); t.write({ a: 1 }); t.end([2]); }
await rest();
{ class O { constructor(o) { this.q = true; Object.assign(this, o || {}); } } class T extends Transform { constructor(f) { super({ writableObjectMode: f.q }); } _transform(r, e, cb) { this.push(JSON.stringify(r)); cb(); } } const t = new T(new O({})); console.log(t.writableObjectMode, t.readableObjectMode); t.on("data", (d) => console.log(d.toString())); t.write({ a: 1 }); t.end([2]); }
await rest();
{ class O { constructor(o) { this.q = true; Object.assign(this, o || {}); } } console.log(new O({})); class T extends Transform { constructor() { super({ writableObjectMode: true }); } _transform(r, e, cb) { this.push(JSON.stringify(r)); cb(); } } const t = new T(); console.log(t.writableObjectMode, t.readableObjectMode); t.on("data", (d) => console.log(d.toString())); t.write({ a: 1 }); t.end([2]); }
await rest();
{ const a = { z: 1 }; a["q"] = 3; const t = new Transform({ writableObjectMode: true, transform(r, e, cb) { this.push(JSON.stringify(r)); cb(); } }); t.on("data", (d) => console.log(d.toString())); t.write({ a: 1 }); t.end([2]); }
await rest();
{ const a = { z: 1 }; a["q"] = 3; const t = new Transform({ writableObjectMode: true, transform(r, e, cb) { this.push("x"); cb(); } }); t.on("data", (d) => console.log(d.toString())); t.end([2]); }
await rest();
{ const t = new Transform({ writableObjectMode: true, transform(r, e, cb) { this.push("x"); cb(); } }); t.on("data", (d) => console.log(d.toString())); t.end([2]); }
await rest();
{ class O { constructor(o) { Object.assign(this, o); } } console.log(new O({})); class T extends Transform { constructor() { super({ writableObjectMode: true }); } } const t = new T(); console.log(t.writableObjectMode, t.readableObjectMode); }
await rest();
{ const t = new Transform({ transform(r, e, cb) { this.push("x"); cb(); } }); t.on("data", (d) => console.log(d.toString())); t.end("a"); }
await rest();
{ const t = new Transform({ transform(r, e, cb) { this.push(r); cb(); }, flush(cb) { this.push("end"); cb(); } }); t.on("data", (d) => console.log(d.toString())); t.end("a"); }
await rest();
{ const t = new Transform({ transform: function (r, e, cb) { this.push(r); cb(); } }); t.on("data", (d) => console.log(d.toString())); t.end("a"); }
await rest();
{ const o = { transform(r, e, cb) { this.push(r); cb(); } }; const t = new Transform(o); t.on("data", (d) => console.log(d.toString())); t.end("a"); }
await rest();
{ let n = 0; const t = new Readable({ read() { this.push(n++ < 3 ? "a" + n : null); } }); t.on("data", (d) => console.log(d.toString())); }
await rest();
{ let n = 0; const t = new Readable({ read(size) { this.push(n++ < 3 ? "a" + n : null); } }); t.on("data", (d) => console.log(d.toString())); }
await rest();
{ let n = 0; const t = new Readable({ read() { t.push(n++ < 3 ? "a" + n : null); } }); t.on("data", (d) => console.log(d.toString())); }
await rest();
{ const t = new Readable({ read() { this.push("a"); this.push(null); } }); t.on("data", (d) => console.log(d.toString())); }
await rest();
{ const got = []; const t = new Writable({ write(c, e, cb) { got.push(c.toString()); cb(); }, final(cb) { console.log(got, this === t); cb(); } }); t.write("abc"); t.end("a"); }
await rest();
{ const o = { transform(r, e, cb) { console.log(this === t, this === o); cb(null, r); } }; const t = new Transform(o); t.on("data", (d) => console.log(d.toString())); t.end("a"); }
await rest();
{ for await (const c of Readable.from([new Uint8Array([1, 2]), 5])) console.log(c, typeof c, Object.prototype.toString.call(c)); }
await rest();
{ const run = async (f, resolve, args) => { const r = (async () => f(...args))(); resolve(r); try { await r; } catch {} }; const go = (f, resolve, args) => { new Promise((q) => { q(); }).then(run.bind(undefined, f, resolve, args)); }; console.log(await new Promise((r) => go((x, y) => x + y, r, [1, 2]))); }
await rest();
{ function f(it) { return new ReadableStream({ async pull(c) { c.close(); } }, new CountQueuingStrategy({ highWaterMark: 0 })); } console.log(typeof f); }
await rest();
{ async function* f(x) { const r = yield 1; return r + x; } async function* h(x) { const v = yield* f(x); return v; } const g = h(3); console.log(await g.next(), await g.next(4), await g.next()); }
await rest();
{ const o = { async *f(x) { yield 1; return x; } }; async function* h(x) { const v = yield* o["f"](x); console.log(v); yield* [1, 2]; } for await (const v of h(5)) console.log(v); }
await rest();
{ console.log(String(new Map()), `${new Set()}`, String(Promise.resolve(1)), "" + new WeakMap(), String(new WeakSet()), String((async function* () {})())); }
await rest();
{ const f = async (x) => { if (!("Buffer" in globalThis)) throw new Error("no"); return globalThis.Buffer.from(x); }; f("a").then((b) => console.log(b)); }
await rest();
{ console.log("Map" in globalThis, "window" in globalThis, "process" in globalThis, "Nope" in globalThis, "Promise" in globalThis); }
await rest();
{ const f = (x) => [typeof x.has, typeof x.get, typeof x.forEach, typeof x.then, typeof x.exec, typeof x.getTime, typeof x.next]; console.log(f(new Map()), f(new Set()), f(Promise.resolve()), f(/a/), f(new Date()), f([].values()), f({})); }
await rest();
