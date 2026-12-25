import { P, scale, conf } from "./js/lib.mjs";
const p = new P(1); p.v = "changed"; console.log(p.v, p.twice(), scale("3"), scale(2), conf.k); conf.k = "z"; console.log(conf.k); console.log(new P(4).twice());
import { total, Box } from "./js/typed.ts"; const b = new Box(2); b.put(3); console.log(b.get(), total([1, 2, 3]), total([]));
function f(a, i) { return a[i]; } console.log(f([1], 5), "3" * 2);
