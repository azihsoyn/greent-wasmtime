function init(at) { const start = at(after); return start; function after(c) { return c === 0 ? "end" : start; } } console.log(init((a) => a)(0));
