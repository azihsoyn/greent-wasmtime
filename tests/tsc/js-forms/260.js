const o = { f(a) { return [this.k, a]; }, k: 1 }; const args = (n) => n ? [n] : undefined; console.log(o.f.apply(o, args(0)), o.f.apply(o, args(2)), o.f.apply({ k: 3 }));
