// `BigInt64Array`, `BigUint64Array` and the BigInts of `DataView`.
const a = new BigInt64Array(3);
a[0] = 5n; a[1] = -1n; a[2] = 2n ** 63n;
console.log(a, a[0] + a[1], a[2], a.length);
const u = new BigUint64Array([1n, -1n, 2n ** 64n + 3n]);
u[0] += 4n; u[0]++;
console.log(u[0]++, ++u[0], u[1] >> 60n, u, [...u], u.join("-"), u.reduce((x, y) => x ^ y, 0n), (u[2] = -2n), u[2]);
const b = new ArrayBuffer(16), s = new BigInt64Array(b), w = new Int32Array(b);
w[0] = -1; w[1] = 1; w[3] = -2147483648;
console.log(s, s.buffer === b, s.byteLength, s.subarray(1), new BigUint64Array(b));
const m = new Int32Array(4), n = new BigInt64Array(m.buffer, 8, 1);
for (const x of [-9007199254740993n, 9007199254740991n, -9007199254740992n, 4294967296n, -4294967296n, -1n, 0n]) { n[0] = x; console.log(m, n[0], n[0] === x); }
console.log(n.indexOf(0n), n.includes(3n), n.at(-1), n.at(4));
const l = BigInt64Array.from([5n, -3n, 9n, -100000000000000000n]);
console.log(l.sort(), l.map((x) => x * 2n), l.filter((x) => x > 0n), l.find((x) => x > 5n), l.toSorted((x, y) => (x < y ? 1 : -1)), l.with(0, 1n), BigUint64Array.of(1n, 2n), l.fill(7n, 2), l.reverse());
const d = new DataView(new ArrayBuffer(16));
d.setBigInt64(0, -2n); d.setBigUint64(8, 1n << 63n, true);
console.log(d.getBigInt64(0), d.getBigUint64(0), d.getBigInt64(8, true), d.getBigUint64(8, true), d.getUint8(7), d.getBigInt64(0, true));
for (const x of new BigInt64Array(2)) console.log(x);
console.log(ArrayBuffer.isView(a), a instanceof BigInt64Array, Object.keys(a), structuredClone(a), `${a}`, BigInt64Array.BYTES_PER_ELEMENT);
const c = new BigInt64Array(new SharedArrayBuffer(16));
console.log(Atomics.add(c, 0, 5n), Atomics.sub(c, 0, 6n), Atomics.load(c, 0), c[0], Atomics.compareExchange(c, 0, -1n, 12n), Atomics.exchange(c, 0, 3n), Atomics.or(c, 0, 4n), Atomics.and(c, 0, 6n), Atomics.xor(c, 0, 1n), Atomics.store(c, 1, 2n ** 65n), c, Atomics.wait(c, 0, 1n), Atomics.wait(c, 0, 7n, 2), Atomics.notify(c, 0));
