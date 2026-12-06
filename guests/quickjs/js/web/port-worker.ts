self.onmessage = (e: MessageEvent<{ port: MessagePort }>) => {
    const port = e.data.port;
    port.onmessage = (m) => port.postMessage(`${m.data} back, from ${self.name || "a worker"}`);
};
