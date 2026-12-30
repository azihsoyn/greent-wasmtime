import { O_CREAT, O_WRONLY } from "constants";
import { a, b } from "./js-forms/later.js";

const rest = () => new Promise((done) => setTimeout(done, 5));

console.log(b, a(), a(), O_WRONLY, typeof O_CREAT);
{ function* g() {} function f() {} async function h() {} console.log(g.constructor.name, f.constructor.name, h.constructor.name, (() => 1).constructor === Function); }
await rest();
