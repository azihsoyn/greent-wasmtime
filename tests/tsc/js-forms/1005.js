class D extends Date {} const l = [new D(5), new Date(6)]; for (const d of l) console.log(+d, d - 1, d > 4, Number(d), d * 2, Math.max(d, 1));
