const m = new Map<string, number>();
let total = 0;
for (let i = 0; i < 3000000; i++) {
  const k = "key" + (i % 200000);
  m.set(k, (m.get(k) ?? 0) + 1);
  total += k.length;
}
console.log(m.size, total);
