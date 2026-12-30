// The functions of `node:fs` that take a callback. They need a directory that
// holds only this file.
import * as fs from "node:fs";
import { promisify } from "node:util";

const step = <T>(start: (done: (value: T) => void) => void) => new Promise<T>((done) => start(done));

fs.readFile("none", "utf8", (e, text) => console.log(e?.message, text === undefined));
console.log("first");
await step<void>((done) => fs.writeFile("w.txt", "hi", (e) => (console.log(e), done())));
await step<void>((done) => fs.appendFile("w.txt", "!", (e) => (console.log(e), done())));
await step<void>((done) =>
  fs.readFile("w.txt", "utf8", (e, text) => {
    if (e) throw e;
    console.log(text);
    done();
  }));
await step<void>((done) => fs.readFile("w.txt", (e, bytes) => (console.log(e, bytes.length), done())));
await step<void>((done) => fs.stat("w.txt", (e, s) => (console.log(e, s.isFile(), s.size), done())));
await step<void>((done) => fs.mkdir("d/e", { recursive: true }, (e) => (console.log(e), done())));
await step<void>((done) => fs.readdir("d", (e, names) => (console.log(e, names), done())));
await step<void>((done) => fs.rm("d", { recursive: true }, (e) => (console.log(e), done())));
await step<void>((done) => fs.rename("w.txt", "v.txt", (e) => (console.log(e), done())));
await step<void>((done) => fs.access("w.txt", (e) => (console.log(e?.code), done())));
console.log(await promisify(fs.readFile)("v.txt", "utf8"));
await step<void>((done) => fs.unlink("v.txt", (e) => (console.log(e), done())));
