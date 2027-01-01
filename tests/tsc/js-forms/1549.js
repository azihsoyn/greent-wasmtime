const f = (_ref) => { var K = _ref.K; class Index { constructor() { this.d = [K, arguments.length]; } } return Index; }; const I = f({ K: 5 }); console.log(new I(3), new I());
