var A = class { constructor(x) { this.x = x; } static s = 4; }; var B = A; var C = class extends B { constructor() { super(3); } }; console.log(new C().x, B.s, C.s, B === A);
