import { go, Channel } from "greent:threads";

// Six green threads calculate with numbers of 256 bits and send them on.
const P = 2n ** 255n - 19n;
const ch = new Channel<bigint>(8);
for (let k = 1n; k <= 6n; k++) {
  go(() => {
    let x = k + 2n ** 200n;
    for (let i = 0; i < 20000; i++) x = (x * x + k) % P;
    ch.send(x);
  });
}
let sum = 0n, n = 0;
for await (const x of ch) {
  sum += x;
  if (++n === 6) break;
}
console.log(sum, sum.toString(16));
const all: bigint[] = [];
for (let k = 0; k < 4; k++) all.push(2n ** BigInt(60 + k * 30));
console.log(all.map((x) => x / 3n), all.reduce((a, b) => a | b).toString(2).length);
