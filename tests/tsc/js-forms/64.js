console.log("a1b2".replace(/\d/g, (m) => { if (m === "1") return; return "q"; }), "abc".replace("b", () => {}));
