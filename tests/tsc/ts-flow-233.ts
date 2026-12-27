// A table of jobs whose types say what each takes and gives.
interface Job<I, O> { readonly name: string; readonly retries?: number; run(input: I, attempt: number): O | Promise<O> }
type Input<J> = J extends Job<infer I, any> ? I : never; type Output<J> = J extends Job<any, infer O> ? O : never;
const define = <T extends Record<string, Job<any, any>>>(jobs: T): T => jobs;
const jobs = define({ next: { name: "next", retries: 2, run: (n: number) => n + 1 }, size: { name: "size", run: async (s: string) => s.length }, sum: { name: "sum", run: ({ a, b }: { a: number; b: number }) => [a + b] } });
type Jobs = typeof jobs; const all: Jobs = jobs; console.log(all.next.run(1), await all.size.run("abc"), all.sum.run({ a: 1, b: 2 }));
const run = async <K extends keyof Jobs & string>(name: K, input: Input<Jobs[K]>): Promise<Output<Jobs[K]>> => { const job = jobs[name] as Job<Input<Jobs[K]>, Output<Jobs[K]>>; return job.run(input, 1); };
console.log((await run("next", 4)) + 1, (await run("size", "four")) * 2, (await run("sum", { a: 3, b: 4 }))[0]);
class Runner { readonly log: string[] = []; async each<K extends keyof Jobs & string>(name: K, inputs: readonly Input<Jobs[K]>[]): Promise<Output<Jobs[K]>[]> { this.log.push(`${name} x${inputs.length}`); return Promise.all(inputs.map((i) => run(name, i))); } }
const r = new Runner(); console.log(await r.each("next", [1, 2]), await r.each("size", ["a", "bc"]), r.log);
