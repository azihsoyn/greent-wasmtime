function kind(o, n) { return typeof o[n]; }
const m = new Map([["a", 1]]); for (const n of ["get", "has", "size", "zip"]) console.log(n, kind(m, n), n in m);
console.log(m["ge" + "t"]("a"));
const d = new Date(5); for (const n of ["getTime", "zip"]) console.log(typeof d[n]);
