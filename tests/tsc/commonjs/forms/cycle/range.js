class Range { constructor(s){this.c=new Comp(s)} show(){return "R"+this.c.show()} static is(x){return x instanceof Range} } module.exports = Range;
const Comp = require("./comp");
