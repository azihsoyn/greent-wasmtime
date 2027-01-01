const f = (_ref) => { var K = _ref.K; function Index() { this.d = [K, arguments.length]; } Index.prototype.z = 1; return Index; }; const I = f({ K: 5 }); console.log(new I(3), new I());
