// Errors a worker does not catch reach the parent's onerror with the place
// they were thrown.
const top = new Worker("./throw-top.ts");
top.onerror = (e: ErrorEvent) => {
    print(`top: ${e.message} at ${e.filename}:${e.lineno}`);
    const inHandler = new Worker("./throw-in-handler.ts");
    inHandler.addEventListener("error", (e: ErrorEvent) => {
        print(`handler: ${e.message} at ${e.filename}:${e.lineno}`);
        inHandler.terminate();
    });
    inHandler.postMessage(1);
};
