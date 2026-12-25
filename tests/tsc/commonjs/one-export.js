// A module whose only export is also its `default`, and an object of exports
// with a `default` of its own.
var _text = _interopRequireDefault(require("./one/text"));
var text = require("./one/text");
var formats = require("./one/formats");
function _interopRequireDefault(obj) { return obj && obj.__esModule ? obj : { default: obj }; }

console.log((0, _text.default)(5), text([1, 2]), text(null) === "", text.default("x"));
var options = {};
options.format = formats["default"];
console.log(options.format, formats.formatters[options.format]("v"));
