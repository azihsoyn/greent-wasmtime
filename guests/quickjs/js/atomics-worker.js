import * as os from "qjs:os";
const parent = os.Worker.parent;
parent.onmessage = (e) => {
    const { a, N, M } = e.data;
    parent.onmessage = null;
    if (M === 0) { // the waiter
        for (let d; (d = Atomics.load(a, 1)) < N;) Atomics.wait(a, 1, d);
        parent.postMessage(Atomics.load(a, 0));
        return;
    }
    for (let i = 0; i < M; i++) Atomics.add(a, 0, 1);
    Atomics.add(a, 1, 1);
    Atomics.notify(a, 1);
};
