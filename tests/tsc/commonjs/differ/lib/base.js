"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports["default"] = Diff;
function Diff() {}
Diff.prototype = { equals: function equals(a, b) { return a === b; }, run: function run(a, b) { return this.equals(a, b); } };
