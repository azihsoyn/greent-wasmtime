class Bad extends Error { code: number; constructor(m: string, code: number) { super(m); this.code = code; } }
const wait = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
async function fails(n: number): Promise<number> { await wait(1); if (n > 1) throw new Bad("bad " + n, n); return n; }
async function tries() {
  for (let i = 0; i < 4; i++) {
    try { console.log("ok", await fails(i)); }
    catch (e) { if (e instanceof Bad) { console.log(e.message, e.code); await wait(1); console.log("waited in catch"); } }
    finally { await wait(1); console.log("finally", i); }
  }
  return "end";
}
async function early(xs: number[]) {
  try { for (const x of xs) { if (x > 1) return "found " + (await fails(1)) + x; await wait(1); } }
  finally { console.log("leaving"); }
  return "none";
}
class Service {
  cache = new Map<string, number>();
  calls = 0;
  async get(key: string): Promise<number> {
    const hit = this.cache.get(key);
    if (hit !== undefined) return hit;
    this.calls++;
    await wait(1);
    const v = key.length;
    this.cache.set(key, v);
    return v;
  }
  static async make() { await wait(1); return new Service(); }
  sum = async (...keys: string[]) => { let s = 0; for (const k of keys) s += await this.get(k); return s; };
}
async function main() {
  console.log(await tries());
  console.log(await early([1, 2, 3]), await early([0]));
  const s = await Service.make();
  console.log(await s.sum("a", "bb", "a", "ccc"), s.calls);
  const [n, t, b] = await Promise.all([fails(1), Promise.resolve("two"), true]);
  console.log(n + 1, t.length, b);
  console.log(await Promise.all([1, 2, 3].map(async (x) => { await wait(4 - x); return x * x; })));
  console.log(await Promise.allSettled([fails(0), fails(2)]).then((rs) => rs.map((r) => r.status === "fulfilled" ? r.value : (r.reason as Error).message)));
  console.log(await Promise.race([wait(20).then(() => "slow"), wait(1).then(() => "fast")]));
  console.log(await Promise.any([fails(5), fails(1)]));
  try { await Promise.any([fails(5)]); } catch (e) { console.log((e as Error).name, (e as Error).message); }
  try { await Promise.all([fails(1), fails(3)]); } catch (e) { console.log((e as Error).message); }
  const x = (await fails(1)) + (await fails(0)) * 2 + [await fails(1), 5][1];
  console.log(x, (await fails(0)) || (await fails(1)), (await fails(1)) ? await fails(0) : -1, `${await fails(1)}!`);
  console.log(await 5, await null, await wait(1));
  const o = { a: await fails(1), b: { c: await fails(0) } };
  console.log(o);
  let i = 0;
  while ((await fails(i % 2)) < 1 || i < 3) i++;
  do { i--; } while (i > 0 && (await fails(1)) === 1);
  for (let j = 0; j < (await fails(1)) + 1; j++) console.log("j", j);
  console.log(i);
}
main().catch((e) => console.log("main failed", e)).then(() => console.log("over"));
