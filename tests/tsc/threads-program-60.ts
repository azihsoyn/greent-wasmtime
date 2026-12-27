// Lines of a log are taken apart on several threads; some parts are missing.
import { go, Mutex, Channel } from "greent:threads";
type Entry = { level: string; user: string; ms: number };
const parse = (line: string) => {
  const [level, rest] = line.split(": ");
  const [, user, ms] = /^(\w+)(?: (\d+)ms)?$/.exec(rest ?? "") ?? [];
  return { level, user, ms };
};
const lines: string[] = [];
const words = ["info", "warn", "error"];
for (let i = 0; i < 3000; i++) lines.push(i % 11 === 0 ? "broken" : `${words[i % 3]}: u${i % 7}${i % 5 === 0 ? "" : ` ${i % 100}ms`}`);
const lock = new Mutex();
const byUser = new Map<string, number>();
let noTime = 0, broken = 0;
const work = new Channel<number>(4);
const done: Promise<number>[] = [];
for (let w = 0; w < 6; w++) done.push(go(async () => {
  let n = 0;
  for await (const from of work) {
    const own = new Map<string, number>();
    let missing = 0, bad = 0;
    for (let i = from; i < from + 100; i++) {
      const e = parse(lines[i]);
      if (e.user === undefined) { bad++; own.set(e.user, (own.get(e.user) ?? 0) + 1); continue; }
      if (e.ms === undefined) missing++;
      own.set(e.user, (own.get(e.user) ?? 0) + Number(e.ms ?? 0));
      n++;
    }
    lock.run(() => {
      for (const [k, v] of own) byUser.set(k, (byUser.get(k) ?? 0) + v);
      noTime += missing; broken += bad;
    });
  }
  return n;
}));
for (let from = 0; from < lines.length; from += 100) await work.send(from);
work.close();
console.log((await Promise.all(done)).reduce((a, b) => a + b, 0), noTime, broken);
console.log([...byUser].map(([k, v]) => `${k}=${v}`).sort().join(" "));
console.log(JSON.stringify(parse("info: u1")), parse("x"), lines[3000], byUser.has(lines[5000]));
