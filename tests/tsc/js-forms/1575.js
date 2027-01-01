function B() { this.b = 1; } B.prototype.constructor = Map; B.prototype.z = 1; const b = new B(); console.log(b.constructor.name, b.constructor === Map);
