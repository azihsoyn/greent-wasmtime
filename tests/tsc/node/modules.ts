// `timers/promises`, `querystring` and `util.parseArgs`.
import qs from "node:querystring";
import { setImmediate as soon, setInterval as every, setTimeout as sleep, scheduler } from "node:timers/promises";
import { parseArgs, stripVTControlCharacters } from "node:util";

console.log(await sleep(1, "a"), await soon(3), await sleep(1), await sleep(1, null));
let ticks = 0;
for await (const x of every(1, "tick")) {
  console.log(x);
  if (++ticks === 3) break;
}
await scheduler.wait(1);
const control = new AbortController();
setTimeout(() => control.abort(), 1);
try {
  await sleep(60000, null, { signal: control.signal });
} catch (e) {
  console.log((e as Error).name, (e as Error).message, (e as { code?: string }).code);
}

const nap = <T = void>(ms: number, v?: T) => new Promise<T>((r) => setTimeout(() => r(v as T), ms));
await nap<void>(1);
console.log(await nap(1, "x"), await Promise.all([nap(1, 1), nap(1, 2)]));

const q = qs.parse("a=1&b=x%20y&a=2&c&d=p+q&e=%zz");
console.log(q, Number(q.a), Number(q["c"]) + 1);
console.log(qs.stringify({ a: [1, "x y"], b: true, c: "é", d: null }), qs.escape("a&b"));

const options = {
  name: { type: "string", short: "n" },
  loud: { type: "boolean", short: "l" },
} as const;
const lines = ["-n -x", "--name -x", "--zz", "-z", "--name", "--loud=1", "p", "-ln5 -- q", "-n=3", "--no-loud"];
for (const allowPositionals of [false, true]) {
  for (const line of lines) {
    try {
      const { values, positionals } = parseArgs({ args: line.split(" "), options, allowPositionals });
      console.log(values, positionals);
    } catch (e) {
      console.log((e as { code?: string }).code, (e as Error).message);
    }
  }
}
const more = parseArgs({
  args: ["--tag", "a", "--tag=b", "--no-color", "p"],
  options: {
    tag: { type: "string", multiple: true },
    port: { type: "string", default: "80" },
    color: { type: "boolean" },
  },
  allowPositionals: true,
  allowNegative: true,
});
console.log(more.values.tag, Number(more.values.port) + 1, more.values.color, more.positionals);
console.log(stripVTControlCharacters("\u001B[31mred\u001B[0m \u001B[1;32mgreen\u001B[39m"));
