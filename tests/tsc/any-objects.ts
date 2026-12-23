// Methods, getters and setters of class instances that are `any`.
class P { x: number; y: number; constructor(x: number, y: number) { this.x = x; this.y = y; }
  add(o: P): P { return new P(this.x + o.x, this.y + o.y); }
  scale(k: number): P { return new P(this.x * k, this.y * k); }
  name(): string { return "P" + this.x; }
  get sum(): number { return this.x + this.y; }
  set both(v: number) { this.x = v; this.y = v; } }
class Q extends P { name(): string { return "Q" + super.name(); } }
const p: any = new P(1, 2), q: any = new Q(3, 4);
console.log(p.name(), q.name(), p.add(q).x, p.scale(3).y, q.sum);
p.x = 10; p.y += 5; p.x++;
console.log(p.x, p.y, p.sum);
p.both = 7;
console.log(p.x, p.y);
const m: any = new Map<string, number>();
m.set("a", 1); m.set("b", 2);
console.log(m.get("a"), m.has("z"), m.size);
try { p.nothing(); } catch (e) { console.log(e instanceof TypeError); }
class A { static make(): any { return new A(); } n = 1; inc(by: number = 1): this { this.n += by; return this; } }
{
const a: any = JSON.parse('{"x":1,"y":2}');
const r: Record<string, number> = { ...a, z: 3 };
console.log(r.x + r.z, Object.keys(r).join());
const all = { ...a, more: "s" }; console.log(all.more, all.x);
const o = A.make(); console.log(o.inc().inc(5).n);
const s: any = new Set([1, 2]); s.add(3); s.delete(1); console.log(s.size, s.has(2), [...s]);
s.forEach((v: any) => console.log(v));
const d: any = new Date(0); console.log(d.getTime(), d.toISOString());
const re: any = /a(b)/; console.log(re.test("xab"), re.exec("ab")[1]);
const e: any = new Error("no"); console.log(e.message, String(e), e instanceof Error);
}
{ const u: any = new Uint8Array([5, 6]); console.log(u[1], u.length, u[2]); const m: any = "ab".match(/a(b)/); console.log(m.length, m[1], m.index); }
