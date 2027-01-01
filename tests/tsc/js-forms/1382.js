class E extends Error {} const g = () => { E.code = "E1"; }; g(); console.log(new E("x").message);
