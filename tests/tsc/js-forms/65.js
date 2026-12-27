console.log("a1b2".replace(/\d/g, (m) => null), "a1b2".replace(/\d/g, (m) => +m + 1), "aa".replaceAll("a", () => undefined));
