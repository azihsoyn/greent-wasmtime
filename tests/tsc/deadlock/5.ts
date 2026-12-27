import { Mutex, go } from "greent:threads";
const m = new Mutex();
await go(() => 1);
m.lock();
console.log("locked");
m.lock();
