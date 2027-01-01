let made = 0;
module.exports = L;
const tag = [1, 2].length;
function L(x) { this.x = x; made++; }
L.prototype = Object.create(Object.prototype, { twice: { value: function () { return this.x * tag; } }, n: { get: function () { return made; } } });
L.prototype.more = function () { return "more"; };
