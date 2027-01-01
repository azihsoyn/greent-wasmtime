class E extends Error {} const g = () => { E.code = "E1"; }; g(); console.log(E.code, new E("x").message);
