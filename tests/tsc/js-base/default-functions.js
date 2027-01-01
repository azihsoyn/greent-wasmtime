function mk() { const o = {}; o["tok"] = function (s, f) { s = String(s || ""); for (let i = 0; i < s.length; i++) f(s, i); return arguments.length; }; return o; }
const { tok } = mk();
class T { constructor(s, t) { this.set(s, t); } set(s = "", t = () => {}) { const r = t(s, (a, b) => { console.log("t", a, b); }); console.log(r); } }
new T("ab", tok); new T("ab");
const o = { set(s = "", t = () => {}) { const r = t(s, (a, b) => { console.log("o", a, b); }); console.log(r); } }; o.set("ab", tok);
