const Junk = new SharedStructType(["next"]);
onmessage = (e) => {
  let keep = null;
  for (let k = 0; k < e.data; k++) {
    const g = new Junk();
    g.next = keep;
    if (k % 1000 === 0) keep = g;
  }
  postMessage(0);
};
