import * as path from "node:path";
process.nextTick(() => console.log("n")); queueMicrotask(() => { console.log("m", path.sep); process.nextTick(() => console.log("n2")); queueMicrotask(() => console.log("m2")); });
