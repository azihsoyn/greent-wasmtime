class F { value = 3; then() {} resolve(path, a, b, c, d, e = true, context = new Map([[a, b]])) { const g = () => this.value; return [typeof this, g(), this.value, context.size]; } }
const f = new F(); const o = [f, 1][0]; console.log(f.resolve("x")); console.log(o.resolve("x", 1, 2, 3, 4, 5, undefined));
