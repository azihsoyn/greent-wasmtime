// The same in JavaScript, also in variables that hold other arrays too.
function sum(xs) { let s = 0n; for (let i = 0; i < xs.length; i++) s += xs[i]; return s; }
console.log(sum(new BigInt64Array([1n, 2n])), sum([3n, 4n]));
const o = { t: new BigUint64Array(2) };
o.t[1] = 3n; o.t[1] <<= 62n;
console.log(o, JSON.stringify([...o.t].map(String)));
function put(xs, i, v) { xs[i] = v; return xs; }
console.log(put(new BigInt64Array(2), 1, 5n), put([1n], 0, 2n), put(new Uint8Array(2), 1, "7"));
for (const f of [() => put(new BigInt64Array(2), 1, 5), () => { const a = new BigInt64Array(1); a[0] = 5; }]) {
  try { f(); } catch (e) { console.log(e.name, e.message); }
}
const a = new BigInt64Array(2);
console.log(a[7], a[0]--, a[0], a["length"], a.keys().next());
console.log(typeof BigInt64Array, typeof BigUint64Array);
