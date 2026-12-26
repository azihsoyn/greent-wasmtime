function rest(func) { return function () { return [this, func()].length; }; } console.log(rest(() => { console.log(w); var w = 1; return 5; })());
