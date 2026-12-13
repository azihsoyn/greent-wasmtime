const Node = new SharedStructType(["value", "label", "root", "big", "half", "neg", "nothing", "yes"]);
onmessage = (e) => {
  const { root, i, garbage } = e.data;
  const n = new Node();
  n.value = i;
  n.label = "node " + i + " ✓";
  n.root = root;
  n.big = 2 ** 40 + i;
  n.half = i + 0.5;
  n.neg = -0;
  n.nothing = null;
  n.yes = true;
  root["w" + i] = n;
  // Garbage, kept only briefly, so that the shared heap is collected.
  let keep = new Node();
  for (let k = 0; k < garbage; k++) {
    const g = new Node();
    g.value = k;
    g.root = keep;
    if (k % 1000 === 0) keep = g;
  }
  postMessage("done");
};
