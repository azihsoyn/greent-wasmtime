self.onmessage = (e: MessageEvent<SharedArrayBuffer>) => {
    Atomics.wait(new Int32Array(e.data), 0, 0);
    postMessage("woken");
};
