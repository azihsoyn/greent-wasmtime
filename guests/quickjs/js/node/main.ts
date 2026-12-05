// node:worker_threads: workerData, parentPort, message/exit events, an error
// thrown while loading, terminate() and a nested worker. One line per check.
import { Worker, isMainThread, threadId } from "node:worker_threads";

print(`main ${isMainThread} ${threadId}`);

let terminated: Promise<number> | undefined;

function run(file: string, workerData?: unknown): Promise<string[]> {
    return new Promise((resolve) => {
        const log: string[] = [];
        const w = new Worker(file, { workerData });
        w.on("message", (m) => log.push(`message ${JSON.stringify(m)}`));
        w.on("error", (e: Error) => log.push(`error ${e.name}: ${e.message}`));
        w.on("exit", (code: number) => { log.push(`exit ${code}`); resolve(log); });
        if (file === "./spin.ts") w.once("message", () => { terminated = w.terminate(); });
    });
}

print((await run("./square.ts", { n: 7 })).join(" | "));
print((await run("./broken.ts")).join(" | "));
print((await run("./spin.ts")).join(" | "));
print(`terminated ${await terminated}`);
print((await run("./nested.ts", 3)).join(" | "));
