// Asks a nested worker for each square, and closes after "done".
const helper = new Worker("./multiply.ts", { type: "module" });
const pending: number[] = [];
helper.onmessage = (e: MessageEvent<number>) => postMessage(e.data);
self.onmessage = (e: MessageEvent<number | string>) => {
    if (e.data === "done") {
        helper.terminate();
        close();
        return;
    }
    helper.postMessage([e.data, e.data]);
};
