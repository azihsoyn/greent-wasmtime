const zlib = require("zlib"), util = require("util");
function Inf(o) { if (!(this instanceof Inf)) return new Inf(o); zlib.Inflate.call(this, o); this._offset = this._offset === undefined ? 5 : this._offset; this.name = "mine"; }
util.inherits(Inf, zlib.Inflate); Inf.prototype.hi = function () { return this.name + this._offset; };
const z = zlib.deflateSync(Buffer.from("hello hello hello")); const i = new Inf(); console.log(i.hi(), i instanceof zlib.Inflate, i instanceof Inf);
const parts = []; i.on("data", (d) => parts.push(d)).on("end", () => console.log(Buffer.concat(parts).toString())); i.end(z);
class Up extends zlib.Gzip { constructor() { super({ level: 9 }); this.n = 0; } _transform(c, e, d) { this.n += c.length; super._transform(c, e, d); } } const u = new Up(), out = []; u.on("data", (d) => out.push(d)).on("end", () => console.log(u.n, zlib.gunzipSync(Buffer.concat(out)).toString())); u.end("abc");
