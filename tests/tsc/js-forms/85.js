function rest(func) { return function () { return func.call(this); }; } console.log(rest(() => { console.log(w); var w = 1; return 5; })());
