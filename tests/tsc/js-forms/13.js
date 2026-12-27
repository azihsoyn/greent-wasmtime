const c = 31; const d = c === 39 ? undefined : c; console.log(d);
function f(m) { if (!console[m]) m = "log"; console[m].apply(console, [m, 1]); } f("log"); f("zz"); console.log("error".length);
