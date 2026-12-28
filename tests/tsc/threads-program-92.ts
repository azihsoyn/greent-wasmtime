// A tree of tasks, of which only some have parts, priced by threads.
import { go, Channel } from "greent:threads";

interface Part { name: string; hours: number; parts?: Part[]; rate?: number }
const plan = {
  name: "house", hours: 0, parts: [
    { name: "walls", hours: 30, parts: [{ name: "bricks", hours: 12 }, { name: "paint", hours: 7, rate: 20 }] },
    { name: "roof", hours: 25, rate: 45 },
    { name: "garden", hours: 4 },
  ],
};
const cost = (p: Part, rate = 30): number => p.hours * (p.rate ?? rate) + (p.parts ?? []).reduce((a, q) => a + cost(q, p.rate ?? rate), 0);

abstract class Step { abstract readonly name: string; abstract run(...a: number[]): number; }
class Add extends Step { readonly name = "add"; run(a: number, b: number) { return a + b; } }
class Neg extends Step { readonly name = "neg"; run(a: number) { return -a; } }
class Max extends Step { readonly name = "max"; run(...a: number[]) { return Math.max(...a); } }
const steps: Step[] = [new Add(), new Neg(), new Max()];

const outcome = (n: number) => {
  if (n % 7 === 0) return { n, error: "seven" };
  return { n };
};

async function main() {
  const costs = await Promise.all(Array.from({ length: 8 }, (_, i) => go(() => {
    let sum = 0;
    for (let k = 0; k < 2000; k++) sum += cost(plan, 30 + i);
    return sum / 2000;
  })));
  console.log(costs);
  const out = new Channel<{ step: string; total: number; bad: number }>(4);
  for (const s of steps) go(async () => {
    let total = 0, bad = 0;
    for (let i = 0; i < 20000; i++) {
      total += s.run(i, 9999);
      if (outcome(i).error !== undefined) bad++;
    }
    await out.send({ step: s.name, total, bad });
  });
  const all = [];
  for (let i = 0; i < steps.length; i++) all.push((await out.recv()).value!);
  console.log(all.sort((a, b) => a.step.localeCompare(b.step)));
}
await main();
