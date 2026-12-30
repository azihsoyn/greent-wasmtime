const f = function (x) { return "q" + x; }; f.toString = () => "spec"; console.log(String(f), f.toString(), f(1), f);
