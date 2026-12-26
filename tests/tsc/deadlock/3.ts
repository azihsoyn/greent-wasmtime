import { go, Mutex } from "greent:threads";
const m = new Mutex(), n = new Mutex();
let ready = 0;
await Promise.all([
  go(() => { m.lock(); new Mutex().run(() => { ready++; }); const end = performance.now() + 30; while (performance.now() < end) {} n.lock(); }),
  go(() => { n.lock(); const end = performance.now() + 30; while (performance.now() < end) {} m.lock(); }),
]);
