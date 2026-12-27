const a = new Int32Array(new SharedArrayBuffer(16));
console.log(Atomics.waitAsync(a, 0, 5));
console.log(Atomics.waitAsync(a, 0, 0, 0));
const r = Atomics.waitAsync(a, 0, 0, 20); console.log(r.async, r.value instanceof Promise);
const s = Atomics.waitAsync(a, 1, 0), t = Atomics.waitAsync(a, 1, 0);
s.value.then((x) => console.log("s", x)); t.value.then((x) => console.log("t", x));
console.log(Atomics.notify(a, 1, 1), Atomics.notify(a, 1), Atomics.notify(a, 1));
Promise.resolve().then(() => console.log("job"));
setTimeout(() => console.log("later", r), 60); r.value.then((x) => console.log("r", x));
