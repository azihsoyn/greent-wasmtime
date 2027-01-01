// A method `fill` without arguments.
{ class P { constructor() { this.buf = undefined; } fill() { this.buf = new Int32Array(4); for (let i = 0; i < 4; i++) this.buf[i] = i * i; let s = 0; for (let i = 0; i < this.buf.length; i++) s += this.buf[i]; return s; } } console.log(new P().fill()); }
