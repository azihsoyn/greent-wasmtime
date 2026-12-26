class B { n = 0; click = (by: number) => this.click2(by); click2(by: number) { return this.n += by; } } const b = new B(); const { click } = b; click(1); console.log(click(2), b);
