const m = new Map(); m.set("a", () => 3); m.get("a").tag = 7; console.log(m.get("a").tag, m.get("a")());
