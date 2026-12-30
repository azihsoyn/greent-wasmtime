function bind(fn, t) { return fn.bind(t); } console.log(bind(function () { return this.q; }, { q: 4 })());
