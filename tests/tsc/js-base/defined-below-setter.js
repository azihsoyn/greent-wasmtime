const up = { set a(v) { console.log("set", v); } }, o = Object.create(up), all = { writable: true, enumerable: true, configurable: true };
Object.defineProperty(o, "a", { value: 1, ...all }); console.log(o.a, Object.keys(o)); const q = Object.create(up); q.a = 2; console.log(Object.keys(q));
class E extends Error { set a(v) { console.log("set", v); } } const e = new E("m"); Object.defineProperty(e, "a", { value: 3, ...all }); console.log(e.a); new E("n").a = 4;
