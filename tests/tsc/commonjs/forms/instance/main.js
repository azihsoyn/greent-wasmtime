const p=require("./a");
const {Cmd}=require("./a");
console.log(p.n, new p.Cmd().n, new Cmd().n, p.program===p);
