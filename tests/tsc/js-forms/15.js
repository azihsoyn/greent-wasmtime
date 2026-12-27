let c = 31; if (c > 40) c = 2; let d; d = c === 39 ? undefined : c; console.log(d);
var h = globalThis.Hx; function f(m) { console[m].apply(console, [1]); } f("log"); globalThis.Hx = 5; console.log(globalThis.Hx, h);
