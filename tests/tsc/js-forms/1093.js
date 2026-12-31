var S = function S(x) { this.t = x; }; var selfn = S.prototype; selfn.text = function () { return this.t; }; selfn.selector = selfn.toString; console.log(new S("a").text(), typeof new S(1).selector);
