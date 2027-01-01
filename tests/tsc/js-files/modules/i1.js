import C from "./c.js"; const mk = () => { Object.defineProperty(C, "name", { value: "Z" }); return C; }; const K = mk(); console.log(K.name, new K(2).re);
