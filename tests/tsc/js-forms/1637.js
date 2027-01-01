const m = new Map(); m.set("a", () => 3); m.get("a")["t" + "g"] = 7; console.log(m.get("a").tg, m.get("a")());
