var _bind = Function.prototype.bind; function bd(fn, t) { return _bind.call(fn, t); } console.log(bd(function () { return this.q; }, { q: 4 })());
