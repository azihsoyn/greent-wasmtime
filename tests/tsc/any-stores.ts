// Stores in fields, elements and records that are `any`, and `delete`.
interface N { v: number; next?: N; tags: string[] }
const n: N = { v: 1, tags: ["a"] };
const x: any = n;
x.v = 2.5; x.tags.push("b"); x.tags[0] = "c"; x.next = { v: 3, tags: [] };
console.log(n.v, n.tags, n.next!.v);
const nums: number[] = [1, 2, 3]; const y: any = nums;
y.push(4); y[0] = 10; y[1]++; y.length = 3;
console.log(nums, y.splice(0, 1), nums);
y.unshift(0.5); y.fill(7, 1); console.log(nums, y.shift(), y.flatMap((q: any) => [q, q]));
const d: any = JSON.parse('{"list":[{"id":1,"n":"x"},{"id":2,"n":"y"}],"t":{"u":null}}');
for (const e of d.list) e.id *= 10;
d.t.u = d.list.map((e: any) => e.id + e.n);
d.count = d.list.length;
console.log(JSON.stringify(d));
let t: any = 5; t = "s"; t = { q: 1 }; t.q++; t.r = t.q; console.log(t.q, t.r);
{
const o: O = { b: "x", a: 1 }; const x: any = o;
delete x.a; console.log("a" in x, o.a, Object.keys(x)); x.a = 4; console.log(o.a, Object.keys(x));
const r: any = JSON.parse('{"p":1,"q":2}'); delete r.p; delete r["zz"]; console.log(r, "p" in r);
for (const k in r) console.log(k, r[k]);
const list: any[] = [1, "a", null, [2, 3], { k: 1 }];
for (const e of list) console.log(typeof e, e?.length, e?.k);
list.push((n: any) => n + 1); console.log(list[5](4), list.map((e) => typeof e).join());
console.log(sum([1, 2, 3]), sum([..."ab"]));
const cfg: any = {}; cfg.x = {}; cfg.x.y = []; cfg.x.y.push({ z: 1 }); cfg.x.y[0].w = 2; cfg["n" + 1] = 3;
console.log(JSON.stringify(cfg));
const cb: { f: any } = { f: (a: string) => a.length }; console.log(cb.f("four"));
let i = 0; const arr: any = [0, 0, 0]; arr[i++] = 5; arr[i++] += 7; console.log(arr, i);
const nested: any = { a: { b: { c: 1 } } }; nested.a.b.c = nested.a.b.c + 1; nested.a.b.d ??= 9; console.log(JSON.stringify(nested));
}
interface O { b: string; a?: number }
function sum(xs: any): any { let t: any = 0; for (const v of xs) t += v; return t; }
