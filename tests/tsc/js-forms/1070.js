class A { static s = 1; } const reg = new Map(); function add(c) { reg.set(c.name, c); c.reg = reg; } add(A); console.log(reg.get("A") === A, A.reg === reg, reg.get("A").s);
