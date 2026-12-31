const c = Intl.Collator("generic", { sensitivity: "base" }); console.log(c.compare("a", "A"), c.compare("a", "\u00e1"), c.compare("a", "b"));
