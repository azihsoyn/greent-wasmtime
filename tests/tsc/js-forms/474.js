function call(fn, t) { return fn.call(t); } console.log(call(function () { return this.q; }, { q: 4 }));
