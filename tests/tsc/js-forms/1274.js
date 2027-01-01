const w = require("worker_threads"); const o = [w][0]; console.log(o.isMainThread, o.threadId, typeof o.Worker, o.parentPort);
