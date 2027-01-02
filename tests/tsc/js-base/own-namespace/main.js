import * as N from "./part.mjs"; import { minpath } from "./paths.mjs"; import u from "./umd.js";
console.log(N.a, N.missing === undefined, N.missing ? 1 : 2, minpath.join("a", "b"), minpath.sep, u(1, 2), u.validate(3, 4), u.Integer.type);
