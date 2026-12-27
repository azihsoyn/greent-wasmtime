// Streams of files, `readline` and `process.stdin`.
import { accessSync, createReadStream, existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { access } from "node:fs/promises";
import { createInterface } from "node:readline";
import { createInterface as ask } from "node:readline/promises";

const dir = mkdtempSync("./in-");
const path = dir + "/a.txt";
console.log(dir.length, existsSync(dir));
// Parts end inside of characters.
writeFileSync(path, "é".repeat(50000) + "x" + "あ".repeat(50000) + "\r\ntwo\n\nlast");
accessSync(path);
await access(path);
let text = "";
for await (const part of createReadStream(path, "utf8")) text += part;
console.log(text.length, text.slice(50000, 50003), text.includes("\uFFFD"));

const sizes: number[] = [];
for await (const line of createInterface({ input: createReadStream(path), crlfDelay: Infinity })) sizes.push(line.length);
console.log(sizes);

await new Promise<void>((done) => {
  let n = 0;
  const from = createReadStream(path);
  from.on("data", (part) => { n += part.length; });
  from.on("end", () => console.log("end", n));
  from.on("close", () => done());
});
try {
  accessSync(path + ".no");
} catch (e) {
  console.log((e as { code?: string }).code);
}
rmSync(dir, { recursive: true });
console.log(existsSync(dir));

const user = ask({ input: process.stdin, output: process.stdout });
const name = await user.question("name? ");
console.log(name.toUpperCase());
user.close();
