// Prototypes without a prototype.
function Table() {} Table.prototype = Object.create(null); const t = new Table(); console.log(t.__proto__, new Table().__proto__, !new Table().__proto__, Object.getPrototypeOf(t) === Table.prototype); if (!new Table().__proto__) console.log("none");
