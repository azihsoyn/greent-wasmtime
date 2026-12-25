// `node:worker_threads`. `modules.rs` gives `new Worker` the number of its
// file, and each file for a worker has its own copy of this module.
export { Worker, MessagePort, MessageChannel };
export const threadId: number = __self.id;
export const isMainThread: boolean = threadId === 0;
export const parentPort: MessagePort | null = __self.port;
export const workerData: any = __self.data;
export function receiveMessageOnPort(port: MessagePort): { message: any } | undefined { return __receiveMessageOnPort(port); }
