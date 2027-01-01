// A file that a function requires first, whose classes set their prototypes.
function make() { return require("./mouse"); }
const M = make(), m = new M("m"); console.log(m.a, m.b, m instanceof M, m instanceof require("./ui"), Object.getPrototypeOf(M) === require("./ui"));
