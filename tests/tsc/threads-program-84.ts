import { Channel, Mutex, go } from "greent:threads";
import { Readable, Transform, Writable, type TransformCallback } from "node:stream";
import { pipeline } from "node:stream/promises";

// Each thread runs a pipeline of streams of its own; the results are joined.
interface Row { id: number; name: string; score: number }

class Split extends Transform {
  #rest = "";
  constructor() { super({ readableObjectMode: true }); }
  override _transform(chunk: Buffer, _encoding: BufferEncoding, done: TransformCallback): void {
    const lines = (this.#rest + chunk.toString()).split("\n");
    this.#rest = lines.pop() ?? "";
    for (const line of lines) this.push(line);
    done();
  }
  override _flush(done: TransformCallback): void {
    if (this.#rest !== "") this.push(this.#rest);
    done();
  }
}

const parse = (): Transform => new Transform({
  objectMode: true,
  transform(line: string, _encoding, done) {
    const [id, name, score] = line.split(",");
    if (name === undefined || score === undefined) { done(new Error(`bad line: ${line}`)); return; }
    this.push({ id: Number(id), name, score: Number(score) } satisfies Row);
    done();
  },
});

function* source(part: number, count: number): Generator<string> {
  let text = "";
  for (let i = 0; i < count; i++) {
    text += `${part * 1000 + i},n${(i * 7 + part) % 5},${(i * 31 + part * 17) % 101}\n`;
    // Chunks that end in the middle of a line.
    if (text.length > 50) { yield text.slice(0, 41); text = text.slice(41); }
  }
  yield text;
}

const totals = new Map<string, { n: number; sum: number }>();
const lock = new Mutex();
const done = new Channel<string>(8);

for (let part = 0; part < 6; part++) {
  go(async () => {
    const own = new Map<string, { n: number; sum: number }>();
    let rows = 0;
    const add = new Writable({
      objectMode: true,
      highWaterMark: 4,
      write(row: Row, _encoding, next) {
        rows++;
        const t = own.get(row.name) ?? { n: 0, sum: 0 };
        own.set(row.name, { n: t.n + 1, sum: t.sum + row.score });
        next();
      },
    });
    await pipeline(Readable.from(source(part, 200 + part)), new Split(), parse(), add);
    lock.run(() => {
      for (const [name, { n, sum }] of own) {
        const t = totals.get(name);
        if (t === undefined) totals.set(name, { n, sum }); else { t.n += n; t.sum += sum; }
      }
    });
    done.send(`${part}: ${rows}`);
  });
}

const said: string[] = [];
for (let i = 0; i < 6; i++) said.push((await done.recv()).value!);
console.log(said.sort());
console.log([...totals].sort(([a], [b]) => a.localeCompare(b)).map(([name, { n, sum }]) => `${name} ${n} ${sum}`));

go(async () => {
  try {
    await pipeline(Readable.from(["1,a,2\n", "oops\n"]), new Split(), parse(), new Writable({ objectMode: true, write(_row, _encoding, next) { next(); } }));
    done.send("no error");
  } catch (e) { done.send((e as Error).message); }
});
console.log((await done.recv()).value);
