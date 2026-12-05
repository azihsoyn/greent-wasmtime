// N workers written in TypeScript square numbers; the sum is checked.
import * as os from "qjs:os";

type Job = { n: number };
type Result = { n: number; square: number };

const N: number = +scriptArgs[1];
let sum = 0, done = 0;
for (let i = 1; i <= N; i++) {
    const w = new os.Worker("./square.ts");
    w.onmessage = (e: { data: Result }) => {
        sum += e.data.square;
        w.onmessage = null;
        if (++done === N) print(`sum ${sum} (expected ${(N * (N + 1) * (2 * N + 1)) / 6})`);
    };
    w.postMessage({ n: i } satisfies Job);
}
