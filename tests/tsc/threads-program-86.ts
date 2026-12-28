import { Channel, Mutex, go } from "greent:threads";

// A typed client whose calls a pool of workers answers: the proxy turns each
// method into a message.
interface Service {
  add(a: number, b: number): Promise<number>;
  upper(text: string): Promise<string>;
  range(from: number, to: number): Promise<number[]>;
}
interface Request { id: number; method: string; args: unknown[] }
interface Reply { id: number; value?: unknown; error?: string }

const requests = new Channel<Request>(8);
const replies = new Channel<Reply>(8);

const service: Service = {
  async add(a, b) { return a + b; },
  async upper(text) { if (text === "") throw new RangeError("no text"); return text.toUpperCase(); },
  async range(from, to) { return Array.from({ length: to - from }, (_, i) => from + i); },
};

const run = async (r: Request): Promise<unknown> => {
  switch (r.method) {
    case "add": return service.add(r.args[0] as number, r.args[1] as number);
    case "upper": return service.upper(r.args[0] as string);
    case "range": return service.range(r.args[0] as number, r.args[1] as number);
    default: throw new TypeError(`no method ${r.method}`);
  }
};

const handled: Record<string, number> = {};
const lock = new Mutex();
for (let w = 0; w < 4; w++) {
  go(async () => {
    // Counts that start at 0.
    const counts = new Proxy({} as Record<string, number>, { get: (t, k: string) => t[k] ?? 0 });
    while (true) {
      const { value: r, done } = await requests.recv();
      if (done) break;
      counts[r.method]++;
      try { await replies.send({ id: r.id, value: await run(r) }); } catch (e) { await replies.send({ id: r.id, error: (e as Error).message }); }
    }
    lock.run(() => { for (const [k, n] of Object.entries(counts)) handled[k] = (handled[k] ?? 0) + n; });
    replies.send({ id: -1 });
  });
}

const waiting = new Map<number, { resolve: (v: any) => void; reject: (e: Error) => void }>();
let next = 0;
const client = new Proxy({} as Service, {
  get: (_target, method) => (...args: unknown[]) => new Promise((resolve, reject) => {
    const id = next++;
    waiting.set(id, { resolve, reject });
    requests.send({ id, method: String(method), args });
  }),
});

const listen = async (): Promise<void> => {
  let left = 4;
  while (left > 0) {
    const { value } = await replies.recv();
    if (!value || value.id < 0) { left--; continue; }
    const w = waiting.get(value.id)!;
    waiting.delete(value.id);
    if (value.error !== undefined) w.reject(new Error(value.error)); else w.resolve(value.value);
  }
};
const listening = listen();

const sums = await Promise.all(Array.from({ length: 20 }, (_, i) => client.add(i, i * 2)));
console.log(sums.reduce((a, b) => a + b, 0));
console.log(await client.upper("abc"), (await client.range(3, 7)).map((x) => x * 2));
try { await client.upper(""); } catch (e) { console.log((e as Error).message); }
requests.close();
await listening;
console.log(Object.entries(handled).sort(([a], [b]) => a.localeCompare(b)), waiting.size);
