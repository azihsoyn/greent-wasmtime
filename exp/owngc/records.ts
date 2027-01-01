interface Row { id: number; name: string; tags: string[]; score: number }
function rows(n: number, s: number): Row[] {
  const out: Row[] = [];
  for (let i = 0; i < n; i++) out.push({ id: i, name: "user" + i, tags: ["a" + (i % 7), "b" + (i % 5)], score: (i * 7919 + s) % 1000 });
  return out;
}
let acc = 0;
for (let k = 0; k < 40; k++) {
  const r = rows(50000, k).filter((x) => x.score > 300).map((x) => ({ ...x, score: x.score * 2 }));
  r.sort((a, b) => a.score - b.score);
  acc += r.length + r[0].score + r[r.length - 1].name.length;
}
console.log(acc);
