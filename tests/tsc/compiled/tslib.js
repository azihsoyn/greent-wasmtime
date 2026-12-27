"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.Dog = void 0;
var tslib_1 = require("tslib");
var util_1 = tslib_1.__importDefault(require("util"));
var Animal = /** @class */ (function () {
    function Animal(name) { this.name = name; }
    Animal.prototype.speak = function () { return "".concat(this.name, " makes a sound"); };
    return Animal;
}());
var Dog = /** @class */ (function (_super) {
    tslib_1.__extends(Dog, _super);
    function Dog(name, age) {
        if (age === void 0) { age = 1; }
        var _this = _super.call(this, name) || this;
        _this.age = age;
        return _this;
    }
    Dog.prototype.speak = function () { return "".concat(_super.prototype.speak.call(this), ": woof x").concat(this.age); };
    return Dog;
}(Animal));
exports.Dog = Dog;
var d = new Dog("Rex");
console.log(d.speak(), util_1.default.inspect(tslib_1.__assign(tslib_1.__assign({}, { a: 1 }), { b: 2 })));
var _a = { p: 1, q: 2, r: 3 }, p = _a.p, others = tslib_1.__rest(_a, ["p"]);
console.log(p, others);
