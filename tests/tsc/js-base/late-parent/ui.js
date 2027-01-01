module.exports = UI; function UI(type) { this.type = type; } UI.prototype = Object.create(Event.prototype, { a: { value: 1 } });
