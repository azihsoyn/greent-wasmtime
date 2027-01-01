function B() { this.b = 1; } B.prototype.constructor = Map; B.prototype.z = 1; const b = new B(); function f(x) { return x.constructor; } console.log(f(b).name);
