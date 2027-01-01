class H { constructor(d) { this.d = d; } toString(o) { return "H" + this.d; } }
class I { toString(o) { let s = ""; for (const k of Object.keys(this)) for (const h of this[k]) s += H.prototype.toString.call(h, o); return s; } }
function str(x, o) { if (x.d) return H.prototype.toString.call(x, o); return I.prototype.toString.call(x, o); }
const i = new I(); i.sha = [new H(1)];
console.log(String(i), `${i}`, "" + i, i.toString(), str(i), str(new H(3)), String(new H(2)));
