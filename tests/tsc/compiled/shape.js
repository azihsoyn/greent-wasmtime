"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.origin = exports.Shape = void 0;
exports.area = area;
class Shape {
    constructor(name) { this.name = name; }
    size() { return 0; }
    toString() { return `${this.name}(${this.size()})`; }
}
exports.Shape = Shape;
exports.origin = { x: 0, y: 0 };
function area(s) { return s.size() + exports.origin.x; }
exports.default = Shape;
