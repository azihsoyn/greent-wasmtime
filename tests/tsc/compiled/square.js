"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
exports.count = void 0;
const shape_1 = __importDefault(require("./shape"));
exports.count = 0;
class Square extends shape_1.default {
    constructor(a) { super("square"); this.a = a; exports.count++; }
    size() { return this.a * this.a; }
}
exports.default = Square;
