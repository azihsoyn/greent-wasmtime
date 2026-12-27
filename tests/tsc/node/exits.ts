// `process.on`, events with types, colors and tables.
import { EventEmitter } from "node:events";
import process from "node:process";
import { styleText } from "node:util";

class Job extends EventEmitter<{ done: [number]; log: [string, number] }> {
  run() {
    this.emit("log", "abc", 1);
    this.emit("done", 5);
  }
}
const job = new Job();
job.on("done", (n) => console.log(n + 1));
job.once("log", (s, n) => console.log(s.length + n));
job.run();
job.run();
const plain = new EventEmitter<{ x: [] }>();
plain.on("x", () => console.log("x"));
console.log(plain.emit("x"), plain.listenerCount("x"));

console.log(JSON.stringify(styleText(["bold", "red"], "p", { validateStream: false })), styleText("red", "x"));
console.table([{ a: 1, b: "x" }, { a: 22, b: "yy" }], ["b"]);

process.on("SIGINT", () => console.log("never"));
process.once("beforeExit", (code) => console.log("before", code));
process.on("exit", (code) => {
  console.log("exit", code, process.exitCode);
  process.exitCode = 0;
});
process.exitCode = 3;
setTimeout(() => console.log("timer"), 1);
console.log("end of the file");
