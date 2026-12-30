const c = new Uint8Array([1]); if (globalThis.Buffer?.isBuffer(c)) console.log("b"); else console.log("no", globalThis.Buffer?.isBuffer(Buffer.from("a")));
