(function webpackUniversalModuleDefinition(root, factory) {
	if(typeof exports === 'object' && typeof module === 'object')
		module.exports = factory();
	else if(typeof define === 'function' && define.amd)
		define([], factory);
	else
		root["bundle"] = factory();
})(this, function() {
return (function(modules) {
	var installedModules = {};
	function __webpack_require__(moduleId) {
		if(installedModules[moduleId])
			return installedModules[moduleId].exports;
		var module = installedModules[moduleId] = { exports: {}, id: moduleId, loaded: false };
		modules[moduleId].call(module.exports, module, module.exports, __webpack_require__);
		module.loaded = true;
		return module.exports;
	}
	__webpack_require__.m = modules;
	__webpack_require__.c = installedModules;
	__webpack_require__.p = "";
	return __webpack_require__(0);
})([
/* 0 */
function(module, exports, __webpack_require__) {
	"use strict";
	var shapes_1 = __webpack_require__(1);
	var __extends = (this && this.__extends) || (function () {
		var set = Object.setPrototypeOf || function (d, b) { d.__proto__ = b; };
		return function (d, b) {
			set(d, b);
			function __() { this.constructor = d; }
			d.prototype = b === null ? Object.create(b) : (__.prototype = b.prototype, new __());
		};
	})();
	function twice(x) { return x * 2; }
	var Square = (function (_super) {
		__extends(Square, _super);
		function Square(side) { return _super.call(this, "square", side) || this; }
		Square.prototype.area = function () { return twice(_super.prototype.area.call(this)); };
		return Square;
	}(shapes_1.Shape));
	exports.Square = Square;
	exports.count = function () { return shapes_1.made(); };
},
/* 1 */
function(module, exports) {
	"use strict";
	var made = 0;
	var Shape = (function () {
		function Shape(name, side) { this.name = name; this.side = side; made++; }
		Shape.prototype.area = function () { return this.side * this.side / 2; };
		return Shape;
	}());
	exports.Shape = Shape;
	exports.made = function () { return made; };
}
])
});
;
