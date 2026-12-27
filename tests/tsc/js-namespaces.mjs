// A namespace inside a namespace.
import * as all from "./js/outer-parts.mjs";
import { parts } from "./js/outer-parts.mjs";
console.log(all.parts.eq(1), parts.eq(2), all.k, new all.parts.Box().v, all.parts.unit + parts.unit);
