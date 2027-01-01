var UI = require("./ui"); function Mouse(type) { UI.call(this, type); } Mouse.prototype = Object.create(UI.prototype, { b: { value: 2 } }); Object.setPrototypeOf(Mouse, UI); module.exports = Mouse;
