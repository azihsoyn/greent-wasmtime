class E extends Error {} const g = () => { E.count = 1; }; g(); console.log(E.count);
