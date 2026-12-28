import { Channel, Mutex, go } from "greent:threads";
import { PassThrough, Readable, Writable, finished } from "node:stream";

// Handlers with a `this` of their own, run by workers, and their logs.
interface Context { readonly worker: number; steps: string[]; note(text: string): void }
type Handler<A, R> = (this: Context, arg: A) => R | Promise<R>;
type Handlers = { sum: Handler<number[], number>; words: Handler<string, string[]>; wait: Handler<number, string> };

const handlers: Handlers = {
  sum(xs) { this.note(`sum ${xs.length}`); return xs.reduce((a, b) => a + b, 0); },
  words: function (text) { this.note(`words ${text.length}`); return text.split(" ").filter((w) => w !== ""); },
  async wait(ms) { this.note(`wait ${ms}`); await new Promise((r) => setTimeout(r, ms)); return `waited ${ms}`; },
};

const context = (worker: number): Context => ({ worker, steps: [], note(text) { this.steps.push(text); } });

type Job = { id: number; kind: "sum"; arg: number[] } | { id: number; kind: "words"; arg: string } | { id: number; kind: "wait"; arg: number };
const jobs = new Channel<Job>(4);
const answers = new Channel<{ id: number; text: string }>(4);
const steps: string[] = [];
const lock = new Mutex();

const run = async (c: Context, j: Job): Promise<string> => {
  switch (j.kind) {
    case "sum": return String(await handlers.sum.call(c, j.arg));
    case "words": return (await handlers.words.apply(c, [j.arg])).join("|");
    case "wait": return handlers.wait.bind(c)(j.arg);
  }
};

const workers = 4;
const ends = new Channel<number>(workers);
for (let w = 0; w < workers; w++) {
  go(async () => {
    const c = context(w);
    while (true) {
      const { value: j, done } = await jobs.recv();
      if (done) break;
      await answers.send({ id: j.id, text: await run(c, j) });
    }
    lock.run(() => { steps.push(...c.steps); });
    await ends.send(w);
  });
}

go(async () => {
  for (let i = 0; i < 24; i++) {
    const id = i;
    if (i % 3 === 0) await jobs.send({ id, kind: "sum", arg: Array.from({ length: i + 1 }, (_, k) => k) });
    else if (i % 3 === 1) await jobs.send({ id, kind: "words", arg: `w${i}  x y${i}` });
    else await jobs.send({ id, kind: "wait", arg: i % 4 });
  }
  jobs.close();
});

const got: string[] = [];
for (let i = 0; i < 24; i++) {
  const { value } = await answers.recv();
  if (value) got[value.id] = value.text;
}
for (let w = 0; w < workers; w++) await ends.recv();
console.log(got.join(";"));
console.log(steps.length, [...new Set(steps)].sort().slice(0, 6));

// One stream through several others.
const lines: string[] = [];
const out = new Writable({ write(chunk, _encoding, next) { lines.push(String(chunk)); next(); } });
finished(Readable.from(got.slice(0, 5)).pipe(new PassThrough()).pipe(out), (e) => console.log(e, lines));
