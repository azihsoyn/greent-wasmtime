import * as os from "qjs:os";

const parent = os.Worker.parent;
parent.onmessage = (e: { data: { n: number } }): void => {
    const n = e.data.n as number;
    parent.postMessage({ n, square: n * n });
    parent.onmessage = null;
};
