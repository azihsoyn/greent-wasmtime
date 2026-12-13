import { parentPort } from "node:worker_threads";
// Says it started, then stays until terminated.
parentPort!.on("message", () => {});
parentPort!.postMessage(0);
