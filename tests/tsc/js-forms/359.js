const o = { f: [].slice, t: "".trim }; console.log(typeof o.f, typeof o.t, o.f.call([1, 2], 1));
