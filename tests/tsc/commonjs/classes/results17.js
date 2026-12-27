class R { constructor(r, o) { if (r instanceof R) { if (r.o === !!o) { return r; } else { return new R(r.raw, o); } } this.raw = r; this.o = !!o; if (r === "z") return this; this.n = 1; } show() { return this.raw + this.o + this.n; } } const a = new R("a");
console.log(new R(a) === a, new R(a, true).show(), new R("z").show(), Object.keys(a), JSON.stringify(a));
