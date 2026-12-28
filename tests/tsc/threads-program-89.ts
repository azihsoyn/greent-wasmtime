// Shapes of several classes made and summed by threads, with a tuple of
// their promises, a pool behind a semaphore, and results that can be null.
import { go, Channel, Mutex } from "greent:threads";

abstract class Shape {
  readonly id: number;
  constructor(id: number) { this.id = id; }
  abstract area(): number;
  static total(xs: Shape[]): number { return xs.reduce((a, s) => a + s.area(), 0); }
  static describe(xs: Shape[]) { return `${this.name}:${xs.length}`; }
}
class Square extends Shape { area() { return (this.id % 7) ** 2; } }
class Rect extends Shape { area() { return (this.id % 5) * (this.id % 3); } }

const make = (from: number, n: number) => {
  const out: Shape[] = [];
  for (let i = from; i < from + n; i++) out.push(i % 2 ? new Square(i) : new Rect(i));
  return out;
};

type Found = Awaited<ReturnType<typeof find>>;
async function find(xs: readonly Shape[], area: number) {
  for (const x of xs) if (x.area() === area) return { id: x.id, area };
  return null;
}

async function main() {
  const parts = await Promise.all(Array.from({ length: 8 }, (_, t) => go(() => make(t * 5000, 5000))));
  const all = parts.reduce((a, b) => a.concat(b), [] as Shape[]);
  console.log(all.length, Shape.total(all), Square.describe(all));

  const sums = await Promise.all(parts.map((p) => go(() => Shape.total(p))));
  console.log(sums.join(" "), sums.reduce((a, b) => a + b));

  const jobs: [Promise<number>, Promise<string>, Promise<Found>] = [
    go(() => Shape.total(parts[0])),
    go(() => parts.map((p) => p[0].constructor.name).join(",")),
    go(() => find(parts[1], 36)),
  ];
  const [total, names, found] = await Promise.all(jobs);
  console.log(total + 1, names.length, found);
  const none: Found = await go(() => find(parts[2], -1));
  console.log(none, found?.id ?? 0);

  const words = new Channel<string>(16);
  const lock = new Mutex(), m = new Map<string, number>();
  const workers = Array.from({ length: 4 }, () => go(async () => {
    let n = 0;
    for (let r = await words.recv(); !r.done; r = await words.recv()) {
      const w = r.value.replace(/^(?<head>\w)(?<rest>\w*)$/, (...a) => {
        const g = a.at(-1) as { head: string; rest: string };
        return g.head.toUpperCase() + g.rest;
      });
      lock.run(() => { m.set(w, (m.get(w) ?? 0) + 1); });
      n++;
    }
    return n;
  }));
  for (let i = 0; i < 3000; i++) await words.send(["red", "green", "blue"][i % 3]);
  words.close();
  console.log((await Promise.all(workers)).reduce((a, b) => a + b));
  console.log([...m].sort(([a], [b]) => a < b ? -1 : 1));
}
await main();
