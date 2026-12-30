const t = { a: new Map([["x", 1]]), b: "k" }; const pick = (k) => t[k]; const s = new Set(pick("a").keys()); s.add("z"); console.log([...s], s.has("x"), new Set([...pick("a").keys(), "q"]).size);
