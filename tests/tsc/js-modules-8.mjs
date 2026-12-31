import * as s from "node:stream";
import E from "node:events";
{ const o={E}; console.log(typeof o.E, typeof o.E.once, typeof s.Readable); }
{ async function* g() { try { yield 1; yield 2; } finally { console.log("end"); } } (async () => { const x = g(); const { return: r, throw: t } = x; console.log(await x.next()); x.return = (v) => { console.log("own"); return r.call(x, v); }; for await (const v of x) { console.log(v); break; } console.log(await r.call(x, 3)); })(); }
{ async function* g() { yield 1; yield 2; } (async () => { const x = g(); const old = x.next; x.next = () => { console.log("n"); return old.call(x); }; for await (const v of x) console.log(v); console.log(await x.next()); })(); }
{ class K{constructor(v){this.v=v}*[Symbol.iterator](){return this.v}} async function*V(e){return yield*await e} (async()=>{const g=V(Promise.resolve(new K(4)));console.log(await g.next())})(); }
{ class K{constructor(v){this.v=v}*[Symbol.iterator](){yield 1;return this.v}} async function*V(e){return yield*e} async function*W(){const v=yield*V(new K(4));return v*2} (async()=>{const g=W();console.log(await g.next(),await g.next())})(); }
{ function*g(){yield 1;return Promise.resolve(7)} async function*h(){const v=yield*g();return v} (async()=>{const it=h();console.log(await it.next(),await it.next())})(); }
