"use strict";

Object.defineProperty(exports, "__esModule", { value: true });
exports.same = same;
exports.loose = void 0;
var _base = _interopRequireDefault(require("./base"));
function _interopRequireDefault(obj) { return obj && obj.__esModule ? obj : { "default": obj }; }
var loose = new _base["default"]();
exports.loose = loose;
loose.equals = function (a, b) { return a == b; };
function same(a, b) { return [loose.run(a, b), new _base["default"]().run(a, b)]; }
