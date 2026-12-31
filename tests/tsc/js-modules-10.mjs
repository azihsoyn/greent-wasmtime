// A transform stream made by a function, and a class with the prototype of
// `Promise`.
import stream from "node:stream";
import util from "node:util";
await new Promise((done) => { const T = function (o = {}, h) { this.o = o; this.h = h; stream.Transform.call(this, { objectMode: true }); return this; }; util.inherits(T, stream.Transform); T.prototype._transform = function (c, _, cb) { cb(null, this.h(c)); }; const t = new T({}, (x) => x * 2); t.on("data", (d) => console.log(d)); t.write(1); t.write(2); t.end(); t.on("close", done); });
class P { #p = Promise.resolve(3); then(a, b) { return this.#p.then(a, b); } } Object.setPrototypeOf(P.prototype, Promise.prototype); const p = new P(); console.log(p instanceof Promise, p instanceof P, await p);
