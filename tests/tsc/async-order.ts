// The order of jobs.
const log: string[] = [];
async function a1() { log.push("a1 start"); await a2(); log.push("a1 end"); }
async function a2() { log.push("a2"); }
log.push("script start");
setTimeout(() => log.push("timeout 0"), 0);
setTimeout(() => log.push("timeout 10"), 10);
setTimeout(() => log.push("timeout 5"), 5);
a1();
new Promise<void>((resolve) => { log.push("p1"); resolve(); log.push("p1 after"); })
  .then(() => { log.push("then1"); })
  .then(() => { log.push("then2"); });
queueMicrotask(() => log.push("micro"));
Promise.resolve(1).then((v) => Promise.resolve(v + 1)).then((v) => log.push("nested " + v));
Promise.resolve().then(() => log.push("a")).then(() => log.push("b")).then(() => log.push("c")).then(() => log.push("d")).then(() => log.push("e"));
async function ret() { return Promise.resolve("ret promise"); }
ret().then((v) => log.push(v));
async function retAwait() { return await Promise.resolve("ret await"); }
retAwait().then((v) => log.push(v));
Promise.reject(new Error("x")).catch((e) => log.push("caught " + e.message)).finally(() => log.push("finally")).then(() => log.push("after finally"));
log.push("script end");
setTimeout(() => { for (const l of log) console.log(l); }, 30);
