function R(o) { this.r = 1; } R.prototype.read = function () { return "x"; }; console.log(new R({}).read()); if (R) { R.Writable = 5; } console.log(R.Writable);
