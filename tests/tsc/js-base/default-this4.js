class P { then() {} resolve(v, o) { return [v, o]; } }
class F { value = 3; then() {} resolve(path, options, friendly, from, visited, last = true, context = new Map([[options, 1]])) { const p = new P(); try { const r = p.resolve(this.value, options, from, visited, last); return r; } catch (e) { throw e; } } }
const f = new F(); const o = [f, 1][0]; console.log(o.resolve("x", 1, 2, 3, 4, 5, undefined));
