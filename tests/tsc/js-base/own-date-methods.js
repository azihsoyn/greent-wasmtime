const d = new Date(0); d.foo = 1; console.log(d.foo);
d.getTime = () => 5; console.log(d.getTime(), +d);
function f(x) { x.getHours = function () { return 42; }; return x; } const e = f(new Date(0)); console.log(e.getHours(), e.getMinutes());
{ function set(d, p, v) { d["set" + p](v); } const d = new Date(0); set(d, "Hours", "14"); set(d, "FullYear", "2017"); set(d, "Minutes", 3); d.setSeconds("7"); const s = JSON.parse('"9"'); d.setMilliseconds(s); d.setMonth(s, "2"); d.setHours(null); console.log(d.toISOString(), d.setTime("5"), new Date(s * 1).getTime(), d.setDate("x")); }
const g = new Date(0); g.setHours("14"); d.setMonth("3", "2"); d.setMinutes(null); d.setSeconds(undefined); console.log(g.getTime()); const k = new Date(5); e.setMilliseconds("7"); e.setUTCDate(true); console.log(e.toISOString());
