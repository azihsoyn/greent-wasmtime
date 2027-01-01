function A() {} A.prototype.then = function (f) { f(5); }; (async () => { console.log(await new A()); })();
