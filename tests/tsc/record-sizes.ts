// Records below, at and above the size where they become hash tables.
for (const n of [0, 1, 7, 8, 9, 40]) {
  const r: Record<string, number> = {};
  for (let i = 0; i < n; i++) r["k" + i] = i;
  r["k0"] = -1;
  for (const k of ["k3", "none", "k8"]) delete r[k];
  r["k3"] = 33;
  console.log(n, Object.keys(r).join(), r["k3"], r["k7"], "k8" in r, "k0" in r);
  const copy = { ...r, extra: 1 };
  console.log(JSON.stringify(copy).length, Object.values(copy).reduce((a, b) => a + b, 0));
  let sum = 0;
  for (const k in copy) { sum += copy[k]; delete copy[k]; }
  console.log(sum, Object.keys(copy).length, structuredClone(r)["k3"]);
}
const mixed: Record<string, string> = { b: "1", 10: "2", a: "3", 2: "4" };
console.log(mixed, Object.entries(mixed));
const o: any = {};
for (let i = 0; i < 12; i++) { o["p" + i] = i; if (i % 3 === 0) delete o["p" + (i - 1)]; }
console.log(o, o.p11, o.p2);
interface P { x: number; y?: string }
const list: any[] = [{ x: 1 } as P, { x: 2, y: "q", w: 0 }, { x: 3, y: "z" } as P, JSON.parse('{"x":4}')];
for (const e of list) { e.y = "set" + e.x; console.log(e.x, e.y); }
