const u = require("util"); class A { [u.inspect.custom]() { return "I!"; } } console.log(new A(), [new A()]);
