// Threads that join, hash and compare the same strings at the same time.
import { go } from "greent:threads";
const part = (n: number): string => "0123456789abcdefghijklmnopqrstuvwxyz".repeat(3) + n;
let bad = 0;
for (let round = 0; round < 300; round++) {
  const texts: string[] = [];
  let t = part(round);
  for (let i = 0; i < 20; i++) { t = i % 2 ? t + part(i) : part(i) + t; texts.push(t); }
  const got = await Promise.all([0, 1, 2, 3, 4, 5].map((n) => go(() => {
    const m = new Map<string, number>();
    for (let i = 0; i < 20; i++) m.set(texts[(i * 7 + n) % 20], (i * 7 + n) % 20);
    let ok = m.size === 20, own = part(round);
    for (let i = 0; i < 20; i++) { own = i % 2 ? own + part(i) : part(i) + own; if (m.get(own) !== i || own !== texts[i]) ok = false; }
    return ok;
  })));
  if (got.includes(false)) bad++;
}
console.log("rounds that went wrong:", bad);
