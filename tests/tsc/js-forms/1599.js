class Q {} const mk = () => { Object.defineProperty(Q, "name", { value: "Z" }); return Q; }; console.log(mk().name);
