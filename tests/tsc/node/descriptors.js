// Files by their descriptors. They need a directory of their own.
const fs = require("fs");
fs.writeFileSync("a.txt", "abc");
{ const p = "ku.tmp"; const fd = fs.openSync(p, "w+"); console.log(typeof fd, fs.writeSync(fd, "hello world"), fs.writeSync(fd, Buffer.from("XY"), 0, 2, 3)); const b = Buffer.alloc(20); console.log(fs.readSync(fd, b, 0, 5, 0), b.toString("latin1", 0, 5), fs.readSync(fd, b, { position: 6 }), b.subarray(0, 5).toString()); console.log(fs.fstatSync(fd).size, fs.fstatSync(fd).isFile()); fs.ftruncateSync(fd, 4); fs.fsyncSync(fd); fs.closeSync(fd); console.log(fs.readFileSync(p, "utf8")); fs.unlinkSync(p); }
{ const p = "ku.tmp"; fs.open(p, "w", (e, fd) => { console.log(e); fs.write(fd, "abc", (e, n, s) => { console.log(e, n, s); fs.write(fd, Buffer.from("defg"), 1, 2, null, (e, n, b) => { console.log(e, n, b); fs.close(fd, (e) => { console.log(e, fs.readFileSync(p, "utf8")); fs.open(p, (e, fd) => { fs.read(fd, Buffer.alloc(4), 0, 4, 1, (e, n, b) => { console.log(e, n, b.toString()); fs.fstat(fd, (e, s) => { console.log(s.size); fs.closeSync(fd); fs.unlinkSync(p); }); }); }); }); }); }); }); }
{ const o = (e) => ({ encoding: e }); console.log(typeof fs.readFileSync("a.txt", { encoding: "utf8" }), typeof fs.readFileSync("a.txt", o("utf8")), Buffer.isBuffer(fs.readFileSync("a.txt", o(undefined)))); }
{ const o = (e) => ({ encoding: e }); console.log(Buffer.isBuffer(fs.readFileSync("a.txt", o(null))), typeof fs.readFileSync("a.txt", o("utf8")), Buffer.isBuffer(fs.readFileSync("a.txt", o(undefined)))); }
{ const o = (e) => ({ encoding: e }); console.log(Buffer.isBuffer(fs.readFileSync("a.txt", o(null)))); }
{ const o = (e) => ({ encoding: e }); console.log(Buffer.isBuffer(fs.readFileSync("a.txt", o(null))), typeof fs.readFileSync("a.txt", o("utf8"))); }
{ const o = (e) => ({ encoding: e }); console.log(typeof fs.readFileSync("a.txt", o("utf8")), Buffer.isBuffer(fs.readFileSync("a.txt", { encoding: null }))); }
