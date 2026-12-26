function hash(b: Uint8Array): number { let h = 0; for (let i = 0; i < b.length; i++) h = (h * 31 + b[i]) | 0; return h; }
const parts: Buffer[] = [Buffer.from("one"), Buffer.from("74776f", "hex")];
const all: Buffer = Buffer.concat(parts);
console.log(hash(all), all.toString("latin1"), all.slice(1, 4).toString(), all.length);
const out = Buffer.alloc(8); let at = out.writeUInt16BE(513, 0); at = out.writeInt32LE(-5, at); console.log(at, out.toString("hex"), out.readInt32LE(2));
