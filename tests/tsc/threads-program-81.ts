import { Channel, Mutex, go } from "greent:threads";

// Schemas that check rows on several threads, and a typed event log.
type Schema<T> = { parse(x: unknown): T };
type Infer<S> = S extends Schema<infer T> ? T : never;
const text: Schema<string> = { parse: (x) => { if (typeof x !== "string") throw new TypeError(`not a string: ${x}`); return x; } };
const int: Schema<number> = { parse: (x) => { const n = Number(x); if (!Number.isInteger(n)) throw new TypeError(`not an integer: ${x}`); return n; } };
const list = <T>(of: Schema<T>): Schema<T[]> => ({ parse: (x) => (Array.isArray(x) ? x : [x]).map((v) => of.parse(v)) });
const object = <T extends Record<string, unknown>>(fields: { [K in keyof T]: Schema<T[K]> }): Schema<T> => ({
  parse(x) {
    const from = x as Record<string, unknown>;
    const to = {} as T;
    for (const k in fields) to[k] = fields[k].parse(from[k]);
    return to;
  },
});
const row = object({ id: int, name: text, tags: list(text) });
type Row = Infer<typeof row>;

const settle = async <T extends unknown[]>(...jobs: { [K in keyof T]: () => T[K] | Promise<T[K]> }): Promise<T> =>
  (await Promise.all(jobs.map((j) => go(async () => j())))) as T;

const [count, label, big] = await settle(() => 3, async () => "three", () => 2n ** 70n);
console.log(count + 1, label.toUpperCase(), big);

const input: unknown[] = Array.from({ length: 40 }, (_, i) => ({ id: i % 9 === 8 ? "x" + i : String(i), name: "n" + (i % 4), tags: i % 2 ? "odd" : ["even", "e" + i] }));
const jobs = new Channel<readonly [number, unknown]>(4);
const good = new Map<number, Row>();
const bad: (readonly [number, string])[] = [];
const lock = new Mutex();
const workers = Array.from({ length: 4 }, () => go(async () => {
  let done = 0;
  for (let r = await jobs.recv(); !r.done; r = await jobs.recv()) {
    const [i, x] = r.value;
    try {
      const v = row.parse(x);
      await lock.run(async () => { good.set(i, v); });
    } catch (e) {
      const why = e instanceof TypeError ? e.message : String(e);
      await lock.run(async () => { bad.push([i, why] as const); });
    }
    done++;
  }
  return done;
}));
for (const [i, x] of input.entries()) await jobs.send([i, x] as const);
jobs.close();
console.log((await Promise.all(workers)).reduce((a, b) => a + b, 0), good.size, bad.length);
console.log(bad.sort(([a], [b]) => a - b).map((p) => p.join(": ")));
const rows = [...good.entries()].sort(([a], [b]) => a - b).map(([, r]) => r);
const byName = Object.groupBy(rows, (r) => r.name);
for (const [name, rs] of Object.entries(byName)) console.log(name, rs!.map((r) => r.id).join(), rs!.flatMap((r) => r.tags).length);
const byCount = Object.groupBy(rows, (r) => r.tags.length);
console.log(Object.keys(byCount), byCount[1]?.[0]);

// Each thread encodes and decodes with functions that are values.
const codecs = { uri: [encodeURIComponent, decodeURIComponent], b64: [btoa, atob] } satisfies Record<string, [(s: string) => string, (s: string) => string]>;
const words = ["a b", "c&d=e", "100%", "x/y?z"];
const coded = await Promise.all(Object.entries(codecs).map(([name, [enc, dec]]) => go(async () => [name, words.map(enc), words.map((w) => dec(enc(w)) === w).every(Boolean)] as const)));
for (const [name, out, same] of coded) console.log(name, out, same);
console.log((await Promise.all(words.map((w, i) => go(async () => [w.length, i] as const)))).flat().map(String).join(""));
