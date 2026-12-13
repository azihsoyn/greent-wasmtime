// Shared structs (SharedStructType): every worker writes a node of its own
// into one root struct and links it back to the root, while allocating
// garbage so that the shared heap is collected; the main thread then reads
// what the workers wrote.
// usage: shared-struct.js [workers] [garbage per worker]
const W = +(scriptArgs[1] ?? 8);
const GARBAGE = +(scriptArgs[2] ?? 200000);
const Root = new SharedStructType(Array.from({ length: W }, (_, i) => "w" + i).concat(["label"]));

const root = new Root();
root.label = "root é 🎉";
let fails = 0;
const check = (ok, what) => { if (!ok) { fails++; console.log("FAIL", what); } };

check(root.w0 === undefined, "a new field is undefined");
check(root.label === "root é 🎉", "string round trip");
check(Object.isExtensible(root) === false, "not extensible");
try { root.w0 = Symbol("s"); check(false, "a symbol is refused"); } catch (e) { check(e instanceof TypeError, "a symbol is refused"); }
try { root.w0 = {}; check(false, "a plain object is refused"); } catch (e) { check(e instanceof TypeError, "a plain object is refused"); }

let done = 0;
for (let i = 0; i < W; i++) {
  const w = new Worker("./shared-struct-worker.js");
  w.onmessage = (e) => {
    check(e.data === "done", "worker reply");
    w.terminate();
    if (++done < W) return;
    for (let j = 0; j < W; j++) {
      const n = root["w" + j];
      check(n !== undefined && n === root["w" + j], `w${j} is one object`);
      check(n.value === j, `w${j}.value`);
      check(n.label === "node " + j + " ✓", `w${j}.label`);
      check(n.root === root, `w${j}.root is the root`);
      check(n.big === 2 ** 40 + j && n.half === j + 0.5 && Object.is(n.neg, -0), `w${j} numbers`);
      check(n.nothing === null && n.yes === true, `w${j} specials`);
    }
    console.log(fails === 0 ? `ok ${W} workers` : `${fails} failures`);
  };
  w.postMessage({ root, i, garbage: GARBAGE });
}
