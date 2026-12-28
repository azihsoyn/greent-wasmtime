import * as fs from "node:fs";
import { createReadStream, createWriteStream, readFileSync, writeFileSync } from "node:fs";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";

const upper = (): Transform => new Transform({ transform(c, _e, cb) { cb(null, String(c).toUpperCase()); } });

writeFileSync("a.txt", "one\ntwo\n");
await pipeline(createReadStream("a.txt"), upper(), createWriteStream("b.txt"));
console.log(readFileSync("b.txt", "utf8"));

const more = createWriteStream("b.txt", { flags: "a" });
more.on("open", (fd) => console.log("open", typeof fd));
more.on("finish", () => console.log("finish", more.bytesWritten));
await new Promise<void>((done) => { more.on("close", () => done()); more.write("th"); more.end("ree\n"); });
let text = "";
for await (const part of fs.createReadStream("b.txt", { encoding: "utf8" })) text += part;
console.log(text.split("\n"));

const none = createReadStream("none.txt");
none.on("error", (e: NodeJS.ErrnoException) => console.log(e.code, e.message));
await new Promise<void>((done) => none.on("close", () => { console.log("close", none.destroyed); done(); }));

// What the program is given.
process.stdin.pipe(upper()).pipe(process.stdout);
await new Promise<void>((done) => process.stdin.on("end", () => setTimeout(done, 20)));
await pipeline(Readable.from(["last\n"]), process.stdout);
console.log("after");
