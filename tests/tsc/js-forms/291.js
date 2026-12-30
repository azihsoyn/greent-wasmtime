function P() { } P.prototype.m = function () { }; const f = (o) => "m" in o; console.log(f(new P()), f({}));
