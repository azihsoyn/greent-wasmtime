// Folders of `node:fs` with options: entries, and the folders below.
import * as fs from "node:fs";
import { readdir } from "node:fs/promises";

const sort = (xs: string[]) => xs.sort();
fs.mkdirSync("top/in/deep", { recursive: true });
fs.writeFileSync("top/a.txt", "one");
fs.writeFileSync("top/in/b.txt", "two!");
fs.writeFileSync("top/in/deep/c.txt", "");
console.log(sort(fs.readdirSync("top")), sort(fs.readdirSync("top", "utf8")));
console.log(sort(fs.readdirSync("top", { recursive: true })));
for (const e of fs.readdirSync("top", { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
  console.log(e.name, e.isDirectory(), e.isFile(), e.isSymbolicLink(), e.parentPath);
}
console.log(sort(fs.readdirSync("top", { withFileTypes: true, recursive: true }).map((e) => e.parentPath + "/" + e.name)));
const folders = (await readdir("top", { withFileTypes: true })).filter((e) => e.isDirectory());
console.log(folders.map((e) => e.name), sort(await readdir("top/in")));
fs.copyFileSync("top/a.txt", "top/copy.txt", fs.constants.COPYFILE_EXCL);
try {
  fs.copyFileSync("top/a.txt", "top/copy.txt", fs.constants.COPYFILE_EXCL);
} catch (e: any) {
  console.log(e.code);
}
console.log(fs.readFileSync("top/copy.txt", "utf8"));
fs.readdir("top", { withFileTypes: true }, (error, all) => {
  console.log(error, sort(all.map((e) => e.name)));
  fs.stat("top/in/b.txt", {}, (error, s) => console.log(error, s.size, s.isFile()));
});
