import "node:worker_threads";
const x: number = 1;
throw new TypeError(`broken ${x}`);
