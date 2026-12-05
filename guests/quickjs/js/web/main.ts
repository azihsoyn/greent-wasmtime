// The Web Worker API: a worker that squares numbers through a nested worker,
// with addEventListener on both sides. The process ends by itself when the
// workers end, without clearing any handler.
const w = new Worker("./square.ts", { type: "module" });
const results: number[] = [];
w.addEventListener("message", (e: MessageEvent<number>) => {
    results.push(e.data);
    if (results.length === 3) {
        print(`squares ${results.join(" ")}`);
        w.postMessage("done");
    }
});
for (const n of [2, 3, 4]) w.postMessage(n);
