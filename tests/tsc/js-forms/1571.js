function B() { this.b = 1; } B.prototype.constructor = Error; B.prototype.z = 1; const b = new B(); const f = (x) => x["%con" + "structor"]; console.log(typeof f(b));
