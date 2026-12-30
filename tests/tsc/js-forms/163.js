function P() {} P.prototype.k = 5; P.prototype["j"] = 6; const x = new P(); console.log(x["k"], x["j"], x.j);
