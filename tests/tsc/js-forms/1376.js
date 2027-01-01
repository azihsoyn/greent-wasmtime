class E extends Error {} const g = () => { E.code = "E1"; E.count = (E.count || 0) + 1; }; g(); g(); console.log(E.code, E.count, Object.entries(E));
