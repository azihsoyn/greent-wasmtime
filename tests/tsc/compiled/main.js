"use strict";
// What `tsc` writes for a program of several files.
var __awaiter = (this && this.__awaiter) || function (thisArg, _arguments, P, generator) {
    function adopt(value) { return value instanceof P ? value : new P(function (resolve) { resolve(value); }); }
    return new (P || (P = Promise))(function (resolve, reject) {
        function fulfilled(value) { try { step(generator.next(value)); } catch (e) { reject(e); } }
        function rejected(value) { try { step(generator["throw"](value)); } catch (e) { reject(e); } }
        function step(result) { result.done ? resolve(result.value) : adopt(result.value).then(fulfilled, rejected); }
        step((generator = generator.apply(thisArg, _arguments || [])).next());
    });
};
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
exports.main = main;
const path_1 = __importDefault(require("path"));
const square_1 = __importDefault(require("./square"));
const index_1 = require("./index");
function sum(shapes) {
    return __awaiter(this, void 0, void 0, function* () {
        let all = 0;
        for (const s of shapes)
            all += yield Promise.resolve((0, index_1.area)(s));
        return all;
    });
}
function main() {
    return __awaiter(this, arguments, void 0, function* (n = 2) {
        const shapes = [new square_1.default(n), new index_1.Square(3), new index_1.Shape("none")];
        console.log(shapes.map(s => `${s}`).join(", "), yield sum(shapes));
        console.log(shapes[1] instanceof index_1.Shape, path_1.default.basename("/a/b.txt"), index_1.count, index_1.origin);
    });
}
main().then(() => console.log("done"));
