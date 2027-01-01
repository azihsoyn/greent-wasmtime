const Q = require("stream"); var J = () => { class B extends Q.Transform { go() { return 1; } } return B; }; const A = J(); console.log(new A().go());
