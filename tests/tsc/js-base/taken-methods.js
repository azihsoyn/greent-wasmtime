function S(x) { this.t = x; } S.prototype.sel = Object.prototype.toString; S.prototype.v = S.prototype.valueOf; console.log(new S(1).sel()); console.log(new S(2).v().t);
