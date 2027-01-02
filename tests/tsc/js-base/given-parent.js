const stream = require("stream");
var __extends = (this && this.__extends) || (function () {
    var extendStatics = function (d, b) {
        extendStatics = Object.setPrototypeOf || function (d, b) { for (var p in b) d[p] = b[p]; };
        return extendStatics(d, b);
    };
    return function (d, b) {
        extendStatics(d, b);
        function __() { this.constructor = d; }
        d.prototype = b === null ? Object.create(b) : (__.prototype = b.prototype, new __());
    };
})();
function init(c) { return { d: c.parseParam.delimiter }; }
var Converter = (function (_super) {
    __extends(Converter, _super);
    function Converter(param, options) {
        if (options === void 0) { options = {}; }
        var _this = _super.call(this, options) || this;
        _this.params = param; _this.runtime = init(_this);
        return _this;
    }
    Object.defineProperty(Converter.prototype, "parseParam", { get: function () { return this.params; }, enumerable: false, configurable: true });
    Converter.prototype._transform = function (c, e, cb) { this.push(String(c).toUpperCase()); cb(); };
    return Converter;
}(stream.Transform));
const c = new Converter({ delimiter: "," }); console.log(c.runtime.d, c.parseParam.delimiter); c.on("data", (d) => console.log(String(d))); c.write("abc"); c.end();
