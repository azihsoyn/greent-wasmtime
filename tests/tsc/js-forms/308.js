const go = () => { const f = (a, b) => a + b; let n = 0; for (let k = 0; k < 3; k++) { const args = [k, 1]; n += f.apply(null, args); } return n; }; console.log(go());
