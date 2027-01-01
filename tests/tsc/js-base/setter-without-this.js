const up = { set a(v) { console.log("set", v); } }; const q = Object.create(up); q.a = 2; console.log(Object.keys(q)); const k = "a"; q[k] = 3; function f(x) { x.a = 4; } f(q); f(Object.create(up));
