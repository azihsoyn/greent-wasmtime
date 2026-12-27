const g = () => 2; Object.defineProperty(g, "v", { value: 5 }); const fs = [g]; console.log(fs[0].v, Object.keys(fs[0]));
