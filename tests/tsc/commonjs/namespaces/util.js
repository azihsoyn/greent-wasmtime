"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.kinds = exports.objects = exports.util = void 0;
var util;
(function (util) {
    util.same = (v) => v;
    util.toEnum = (items) => { const out = {}; for (const i of items) out[i] = i; return out; };
    function join(array, separator = " | ") { return array.map((v) => (typeof v === "string" ? `'${v}'` : v)).join(separator); }
    util.join = join;
})(util || (exports.util = util = {}));
var objects;
(function (objects) { objects.merge = (a, b) => { return { ...a, ...b }; }; })(objects = exports.objects || (exports.objects = {}));
exports.kinds = util.toEnum(["string", "nan"]);
