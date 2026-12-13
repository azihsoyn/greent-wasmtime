const Garbage = new SharedStructType(["next"]);
onmessage = (e) => {
  const { s, n, garbage } = e.data;
  let keep = null;
  for (let k = 0; k < n; k++) {
    Atomics.Mutex.lock(s.mutex, () => {
      s.locked = s.locked + 1;
      if (k % 1000 === 0) s.text = s.text + "x";
    });
    for (;;) {
      const old = Atomics.load(s, "cas");
      if (Atomics.compareExchange(s, "cas", old, old + 1) === old) break;
    }
    for (let j = 0; j < garbage; j++) {
      const g = new Garbage();
      g.next = keep;
      if (j === 0 && k % 100 === 0) keep = g;
    }
  }
  Atomics.Mutex.lock(s.mutex, () => {
    s.done = s.done + 1;
    Atomics.Condition.notify(s.cond);
  });
};
