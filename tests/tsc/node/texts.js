const fs = require("fs");
const sum = (b) => { let h = 7; for (let i = 0; i < b.length; i++) h = (h * 31 + (typeof b === "string" ? b.charCodeAt(i) : b[i])) >>> 0; return b.length + ":" + h; };
const make = (n, at, c) => { let s = ""; const part = "abcdefghijklmnopqrstuvwxyz0123456789\n"; while (s.length < n) s += part; s = s.slice(0, n); return at < 0 ? s : s.slice(0, at) + c + s.slice(at); };
for (const n of [0, 1, 7, 8, 9, 15, 16, 17, 1000]) for (const [at, c] of [[-1, ""], [0, "é"], [n >> 1, "\u3042"], [n, "\ud83d\ude00"], [n >> 1, "\ud83d"], [n, "\udc00x"]]) {
  const s = make(n, at, c); fs.writeFileSync("t.tmp", s); const a = fs.readFileSync("t.tmp", "utf8"), b = fs.readFileSync("t.tmp"); console.log(n, at, sum(a), sum(b), a === s, b.toString() === a);
  fs.writeFileSync("t.tmp", b); fs.appendFileSync("t.tmp", "é" + s); console.log(sum(fs.readFileSync("t.tmp", "utf8")), sum(fs.readFileSync("t.tmp")));
}
for (const n of [1048575, 1048576, 1048577, 1048584, 3000001]) for (const [at, c] of [[-1, ""], [5, "é"], [1048575, "\u3042"], [n, "\ud83d\ude00"]]) { const s = make(n, at, c); fs.writeFileSync("t.tmp", s); const a = fs.readFileSync("t.tmp", "utf8"); console.log(n, at, sum(a), sum(fs.readFileSync("t.tmp")), a === s); }
const raw = Buffer.from([0xff, 0x41, 0x80, 0xc3, 0x28, 0xe3, 0x81]); fs.writeFileSync("t.tmp", raw); console.log(sum(fs.readFileSync("t.tmp", "utf8")), sum(fs.readFileSync("t.tmp"))); process.stdout.write("out é\n"); process.stdout.write("plain\n"); fs.unlinkSync("t.tmp"); try { fs.readFileSync("t.tmp", "utf8"); } catch (e) { console.log(e.message); }
