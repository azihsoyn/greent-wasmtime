Object.defineProperty(exports, "__esModule", { value: true });
exports.E = exports.S = void 0;
var n = function () {};
var S = (function () { function S(d) { if (d) { this.d = d; } else { this.d = exports.E; } } S.prototype.g = function () { return this.d.closed; }; return S; }());
exports.S = S;
function de(e) { throw e; }
exports.E = { closed: true, next: n, error: de };
