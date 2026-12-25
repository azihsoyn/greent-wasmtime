let o = {}; o.a ??= 1; o.b ||= 2; o.a &&= 3; console.log(o, delete o.a, o);
{ const e = new TypeError("x"); console.log(e.stack.split("\n")[0], typeof e.stack, Object.keys(e)); try { null.x; } catch (e) { console.log(e.stack.split("\n").length > 1); } }
const util = require("util"); const sleep = util.promisify((ms, cb) => setTimeout(() => cb(null, ms), ms)); sleep(20).then(x => console.log("slept", x)); util.promisify(cb => cb(new Error("no")))().catch(e => console.log(e.message));
setTimeout(() => { console.log("t"); process.nextTick(() => console.log("t-n")); Promise.resolve().then(() => console.log("t-m")); }, 1);  process.nextTick((a, b) => { console.log("n", a, b); process.nextTick(() => console.log("n2")); queueMicrotask(() => console.log("m2")); }, 1, "x"); queueMicrotask(() => { console.log("m"); process.nextTick(() => console.log("m-n")); queueMicrotask(() => console.log("m3")); });
console.log(Reflect.ownKeys({ a: 1 }));
console.log(Reflect.has({ a: 1 }, "a"));
console.log(Reflect.get({ a: 5 }, "a"));
console.log(Reflect.apply(Math.max, null, [1, 4]));
class P { constructor(a, b) { this.a = a + b; } } console.log(Reflect.construct(P, [1, 2]));
