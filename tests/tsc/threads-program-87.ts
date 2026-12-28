import { AsyncLocalStorage } from "node:async_hooks";
import { createHash } from "node:crypto";
import { crc32, deflateRawSync, gunzipSync, gzipSync, inflateRawSync } from "node:zlib";
import { Channel, Mutex, go } from "greent:threads";

// Compresses the parts of a text on several threads, as `pigz` does, and
// joins them to one file. What each job says is marked with its number.
const words = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta"];
let state = 7;
const random = (): number => (state = (state * 48271) % 2147483647) / 2147483647;
const text = Buffer.from(Array.from({ length: 40000 }, () => words[Math.floor(random() ** 2 * words.length)]).join(" "));

interface Job { id: number; part: Buffer }
interface Done { id: number; packed: Buffer; raw: number; crc: number }

const context = new AsyncLocalStorage<{ job: number; steps: string[] }>();
const note = (what: string): void => { context.getStore()?.steps.push(what); };
const compress = async (part: Buffer): Promise<Buffer> => {
  note("begin");
  await null;
  const packed = gzipSync(part, { level: 9 });
  note("packed");
  await new Promise((r) => setTimeout(r, 1));
  if (!gunzipSync(packed).equals(part)) throw new Error("not the same");
  note("checked");
  return packed;
};

const jobs = new Channel<Job>(4), done = new Channel<Done>(4), lock = new Mutex();
const steps = new Map<number, string[]>();
for (let w = 0; w < 4; w++) {
  go(async () => {
    while (true) {
      const { value: job, done: end } = await jobs.recv();
      if (end) break;
      const own = { job: job.id, steps: [] as string[] };
      const packed = await context.run(own, () => compress(job.part));
      lock.run(() => { steps.set(own.job, own.steps); });
      await done.send({ id: job.id, packed, raw: job.part.length, crc: crc32(job.part) });
    }
  });
}

const size = 16384, count = Math.ceil(text.length / size);
go(async () => {
  for (let i = 0; i < count; i++) await jobs.send({ id: i, part: text.subarray(i * size, (i + 1) * size) });
  jobs.close();
});

const parts: Done[] = [];
for (let i = 0; i < count; i++) {
  const { value } = await done.recv();
  if (value) parts[value.id] = value;
}
const file = Buffer.concat(parts.map((p) => p.packed)), back = gunzipSync(file);
console.log(count, back.equals(text), file.length < text.length / 3);
console.log(createHash("sha256").update(back).digest("hex"));
console.log(parts.map((p) => p.crc.toString(16)).slice(0, 3), parts.reduce((n, p) => n + p.raw, 0));
console.log(steps.size, [...steps.values()].every((s) => s.join() === "begin,packed,checked"), context.getStore());
console.log(inflateRawSync(deflateRawSync("raw")).toString());
