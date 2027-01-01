const o = { get "~s"() { return this.k; }, set "~s"(v) { this.k = v; }, k: 4 }; o["~s"] = 5; console.log(o["~s"], o);
