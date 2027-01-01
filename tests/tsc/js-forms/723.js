const E=require("events"); const f=x=>x; console.log(typeof f(E), typeof f(E).once, f(E).name, Object.keys(f(E)).includes("once"));
