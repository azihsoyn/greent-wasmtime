const f = (x) => x; const h = new Proxy(f, { get(t, k) { return k === "zz" ? 7 : t[k]; } }); console.log(h.zz, h(3), typeof h);
