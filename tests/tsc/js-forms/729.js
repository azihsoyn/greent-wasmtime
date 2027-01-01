const E=require("events"); const x=E||{}; console.log(typeof x.once, new x() instanceof E, x===E, x===x.EventEmitter);
