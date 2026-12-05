import { parentPort, workerData, isMainThread, threadId } from "node:worker_threads";

parentPort!.postMessage({ square: workerData.n * workerData.n, isMainThread, threadId });
