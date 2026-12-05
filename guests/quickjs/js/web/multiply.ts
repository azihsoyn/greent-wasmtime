addEventListener("message", (e: MessageEvent<[number, number]>) => postMessage(e.data[0] * e.data[1]));
