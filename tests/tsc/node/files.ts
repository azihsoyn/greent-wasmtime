// Files, paths and the process. Runs in a directory of its own, with the
// arguments `one two` and GREETING=hi, and exits with 3.
import fs, { readFileSync, writeFileSync, existsSync } from "node:fs";
import * as path from "path";
import { readFile } from "node:fs/promises";
const dir = "greent-fs-test";
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir + "/a/b", { recursive: true });
const file = path.join(dir, "a", "x.txt");
writeFileSync(file, "héllo\n日本 😀\n");
fs.appendFileSync(file, "more\n");
const text = readFileSync(file, "utf8");
console.log(text.length, text.split("\n"), readFileSync(file).length, readFileSync(file, { encoding: "utf-8" }) === text);
writeFileSync(dir + "/bin", new Uint8Array([0, 200, 255, 10]));
console.log([...readFileSync(dir + "/bin")], fs.statSync(dir + "/bin").size, fs.statSync(dir).isDirectory(), fs.statSync(file).isFile());
const raw = readFileSync(file); console.log(raw.toString() === text, `${raw}`.length, raw.toString("base64", 0, 6), raw.subarray(0, 4), Buffer.concat([raw, Buffer.from("!")]).length);
console.log(existsSync(file), existsSync(dir + "/none"), fs.readdirSync(dir).sort(), fs.readdirSync(dir + "/a").sort());
function attempt(f: () => void): void { try { f(); console.log("ok"); } catch (e) { console.log((e as Error).message, e instanceof Error); } }
attempt(() => { readFileSync(dir + "/none", "utf8"); });
attempt(() => { readFileSync(dir, "utf8"); });
attempt(() => fs.mkdirSync(dir + "/a"));
attempt(() => fs.rmdirSync(dir + "/a"));
attempt(() => fs.unlinkSync(dir + "/none"));
attempt(() => writeFileSync(file, "again", { flag: "wx" }));
fs.renameSync(file, dir + "/y.txt"); fs.copyFileSync(dir + "/y.txt", dir + "/z.txt");
console.log(fs.readdirSync(dir).sort(), readFileSync(dir + "/z.txt", "utf8").length);
const big: string[] = []; for (let i = 0; i < 200000; i++) big.push("line " + i);
writeFileSync(dir + "/big", big.join("\n")); const back = readFileSync(dir + "/big", "utf8").split("\n"); console.log(back.length, back[199999], fs.statSync(dir + "/big").size);
console.log((await readFile(dir + "/z.txt", "utf8")).length, (await readFile(dir + "/bin")).length);
try { await readFile(dir + "/none"); } catch (e) { console.log(String(e)); }
for (let i = 0; i < 300; i++) writeFileSync(`${dir}/a/file-with-a-long-name-${i}.txt`, "" + i);
console.log(fs.readdirSync(dir + "/a").length);
fs.rmSync(dir, { recursive: true }); console.log(existsSync(dir));
process.stdout.write("a"); console.log("b"); process.stdout.write("é\n");
console.log(process.env.GREETING ?? "none", process.argv.slice(2), typeof process.uptime());
console.log(path.basename("a/b.txt"), path.extname("x.tar.gz"), path.dirname("/a/b/c"), path.dirname("a"), path.normalize("/a/./b/../c/"), path.relative("/a/b/c", "/a/d"), path.resolve("/a", "../b"), path.isAbsolute("a"), path.join(), path.extname(".rc"), path.basename("/a/b/"), path.parse("/home/u/f.txt"), path.normalize("../../a/../b"));
if (process.argv.length > 3) process.exitCode = 3;
function fail(m: string): never { console.error(m); process.exit(4); }
if (process.argv.length > 4) fail("too many");
function need(x: number | undefined): number { if (x === undefined) fail("missing"); return x; }
console.log(need(2));
