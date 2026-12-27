import { go } from "greent:threads";
const own = Symbol("made");
console.log(await go(() => { const o = {}; o[own] = 1; return Object.getOwnPropertySymbols(o)[0] === own; }));
